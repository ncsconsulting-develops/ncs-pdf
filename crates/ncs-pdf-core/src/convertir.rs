// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Conversión de un PDF a Word, texto e imágenes. No pasa por el hilo del motor: el contexto de MuPDF es por hilo,
//! así que cada función abre su propia copia desde los bytes de la [`Fuente`], en el hilo que la llama. El documento
//! abierto nunca se toca y cada archivo se escribe de forma atómica: cancelar o fallar no deja nada a medias.

use crate::componer::escribir_atomico;
use crate::doc::permite_copiar;
use crate::{EngineError, FormatoImagen, Fuente, OpcionesImagenes, MAX_PIXELES};
use mupdf::pdf::{Encryption, PdfDocument, PdfWriteOptions};
use mupdf::{Buffer, Document, Image};
use mupdf::{Colorspace, DocumentWriter, Matrix, TextPageFlags};
use std::path::{Path, PathBuf};

/// `(hecho, total)`; devolver `false` cancela la conversión.
pub type Avance<'a> = &'a mut dyn FnMut(u32, u32) -> bool;

const PPP_MIN: u32 = 36;
const PPP_MAX: u32 = 600;
const CALIDAD_JPG: u8 = 90;

/// Abre la copia propia y la desbloquea con la contraseña de la fuente (`Locked` si no abre).
fn abrir(f: &Fuente) -> Result<PdfDocument, EngineError> {
    let mut pdf = PdfDocument::from_bytes(&f.bytes).map_err(|e| EngineError::Corrupt(e.to_string()))?;
    if pdf.needs_password()? {
        match &f.contrasena {
            Some(c) if pdf.authenticate(c)? => {}
            _ => return Err(EngineError::Locked),
        }
    }
    Ok(pdf)
}

/// Abre la copia y exige el permiso de copiar (Word y texto sacan el contenido; las imágenes, como imprimir, no).
fn abrir_para_copiar(f: &Fuente) -> Result<PdfDocument, EngineError> {
    let pdf = abrir(f)?;
    if !permite_copiar(&pdf) {
        return Err(EngineError::Restringido);
    }
    Ok(pdf)
}

fn total_paginas(pdf: &PdfDocument) -> Result<u32, EngineError> {
    Ok(pdf.page_count()?.max(0) as u32)
}

/// Convierte a Word. Escribe en `.<destino>.ncs-tmp` (misma carpeta) y recién al final lo renombra al destino.
pub fn a_word(f: &Fuente, destino: &Path, avance: Avance) -> Result<(), EngineError> {
    let pdf = abrir_para_copiar(f)?;
    let total = total_paginas(&pdf)?;
    if total == 0 {
        return Err(EngineError::SinPaginas);
    }
    let nombre = destino.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "salida".into());
    let carpeta = destino.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let temporal = carpeta.join(format!(".{nombre}.ncs-tmp"));
    let r = escribir_word(&pdf, total, &temporal, avance).and_then(|()| {
        std::fs::rename(&temporal, destino).map_err(|e| EngineError::Escritura(e.to_string()))
    });
    if r.is_err() {
        let _ = std::fs::remove_file(&temporal);
    }
    r
}

fn escribir_word(pdf: &PdfDocument, total: u32, temporal: &Path, avance: Avance) -> Result<(), EngineError> {
    let ruta = temporal.to_str().ok_or_else(|| EngineError::Escritura("la ruta no es UTF-8".into()))?;
    let mut escritor = DocumentWriter::new(ruta, "docx", "").map_err(|e| EngineError::Escritura(e.to_string()))?;
    if !avance(0, total) {
        return Err(EngineError::Cancelado);
    }
    for i in 0..total {
        let pagina = pdf.load_page(i as i32)?;
        let dev = escritor.begin_page(pagina.bounds()?)?;
        pagina.run(&dev, &Matrix::IDENTITY)?;
        escritor.end_page(dev)?;
        if !avance(i + 1, total) {
            return Err(EngineError::Cancelado);
        }
    }
    // El .docx se termina de escribir al soltar el escritor.
    drop(escritor);
    let crudo = std::fs::read(temporal).map_err(|e| EngineError::Escritura(e.to_string()))?;
    std::fs::write(temporal, crate::docx::reparar(&crudo)?).map_err(|e| EngineError::Escritura(e.to_string()))
}

/// Convierte a texto UTF-8, una página tras otra separadas por un salto de página (`\u{000C}`, como `pdftotext`).
/// Devuelve los caracteres escritos sin contar espacios: 0 = el PDF no tiene texto (probablemente escaneado).
pub fn a_texto(f: &Fuente, destino: &Path, avance: Avance) -> Result<usize, EngineError> {
    let pdf = abrir_para_copiar(f)?;
    let total = total_paginas(&pdf)?;
    if total == 0 {
        return Err(EngineError::SinPaginas);
    }
    if !avance(0, total) {
        return Err(EngineError::Cancelado);
    }
    let mut salida = String::new();
    for i in 0..total {
        if i > 0 {
            salida.push('\u{000C}');
        }
        let texto = pdf.load_page(i as i32)?.to_text_page(TextPageFlags::empty())?.to_text()?;
        salida.push_str(&texto);
        if !avance(i + 1, total) {
            return Err(EngineError::Cancelado);
        }
    }
    escribir_atomico(destino, salida.as_bytes())?;
    Ok(salida.chars().filter(|c| !c.is_whitespace()).count())
}

/// Nombres de archivo de las imágenes: `<base>-<n>.<ext>` con `n` desde 1, con ceros a la izquierda según los dígitos
/// de `total`. `paginas` es base 0; vacío = todas.
pub fn nombres_imagenes(base: &str, paginas: &[u32], total: u32, formato: FormatoImagen) -> Vec<String> {
    let ancho = total.max(1).to_string().len();
    let ext = match formato {
        FormatoImagen::Png => "png",
        FormatoImagen::Jpg => "jpg",
    };
    let nombre = |p: u32| format!("{base}-{:0ancho$}.{ext}", p + 1);
    if paginas.is_empty() {
        (0..total).map(nombre).collect()
    } else {
        paginas.iter().map(|&p| nombre(p)).collect()
    }
}

/// Pasa páginas a imágenes, como se ven en pantalla (con anotaciones, sin transparencia). Devuelve las rutas escritas.
/// Si se cancela o algo falla, borra las ya escritas de esta tanda.
pub fn a_imagenes(f: &Fuente, o: &OpcionesImagenes, avance: Avance) -> Result<Vec<PathBuf>, EngineError> {
    let pdf = abrir(f)?;
    let count = total_paginas(&pdf)?;
    let paginas: Vec<u32> = if o.paginas.is_empty() { (0..count).collect() } else { o.paginas.clone() };
    if let Some(&p) = paginas.iter().find(|&&p| p >= count) {
        return Err(EngineError::PageOutOfRange { page: p, count });
    }
    if paginas.is_empty() {
        return Err(EngineError::SinPaginas);
    }
    let nombres = nombres_imagenes(&o.base, &paginas, count, o.formato);
    let total = paginas.len() as u32;
    let mut escritas: Vec<PathBuf> = Vec::new();
    let r = (|| {
        if !avance(0, total) {
            return Err(EngineError::Cancelado);
        }
        for (k, (&p, nombre)) in paginas.iter().zip(&nombres).enumerate() {
            let ruta = o.carpeta.join(nombre);
            let bytes = pagina_a_imagen(&pdf, p, o.ppp, o.formato)?;
            escribir_atomico(&ruta, &bytes)?;
            escritas.push(ruta);
            if !avance(k as u32 + 1, total) {
                return Err(EngineError::Cancelado);
            }
        }
        Ok(())
    })();
    match r {
        Ok(()) => Ok(escritas),
        Err(e) => {
            for ruta in &escritas {
                let _ = std::fs::remove_file(ruta);
            }
            Err(e)
        }
    }
}

fn pagina_a_imagen(pdf: &PdfDocument, pagina: u32, ppp: u32, formato: FormatoImagen) -> Result<Vec<u8>, EngineError> {
    let page = pdf.load_page(pagina as i32)?;
    let b = page.bounds()?;
    let area = ((b.x1 - b.x0) * (b.y1 - b.y0)).max(1.0) as f64;
    let tope = (MAX_PIXELES as f64 / area).sqrt() as f32 * 0.999;
    let escala = (ppp.clamp(PPP_MIN, PPP_MAX) as f32 / 72.0).min(tope);
    let pix = page.to_pixmap(&Matrix::new_scale(escala, escala), &Colorspace::device_rgb(), false, true)?;
    let mut salida = Vec::new();
    match formato {
        FormatoImagen::Png => {
            pix.write_to(&mut salida, mupdf::ImageFormat::PNG)?;
        }
        FormatoImagen::Jpg => {
            let (w, h) = (pix.width() as usize, pix.height() as usize);
            let (n, paso) = (pix.n() as usize, pix.stride() as usize);
            let muestras = pix.samples();
            // Sin alfa son 3 componentes por píxel, pero el pixmap puede traer relleno al final de cada fila.
            let mut rgb = Vec::with_capacity(w * h * 3);
            for y in 0..h {
                rgb.extend_from_slice(&muestras[y * paso..y * paso + w * n.min(3)]);
            }
            let w16 = u16::try_from(w).map_err(|_| EngineError::ImagenGrande)?;
            let h16 = u16::try_from(h).map_err(|_| EngineError::ImagenGrande)?;
            jpeg_encoder::Encoder::new(&mut salida, CALIDAD_JPG)
                .encode(&rgb, w16, h16, jpeg_encoder::ColorType::Rgb)
                .map_err(|e| EngineError::Internal(e.to_string()))?;
        }
    }
    Ok(salida)
}

/// Lado máximo de una página PDF, en puntos (límite de Acrobat y de la especificación: 200 pulgadas).
const LADO_MAX_PT: f32 = 14400.0;
/// Resolución que MuPDF supone para una imagen que no declara ninguna.
const PPP_SUPUESTOS: f32 = 96.0;

/// Imágenes (PNG, JPG, TIFF) a un solo PDF, una página por imagen (un TIFF de varias páginas aporta una por cada
/// una). Devuelve las páginas escritas; `avance` cuenta archivos.
///
/// El formato se reconoce por el contenido, no por la extensión; lo que no es imagen (o no se puede abrir) da
/// `FormatoNoAdmitido(nombre)`. La página mide lo que la imagen dice a su resolución (`pHYs` en PNG, JFIF/EXIF en
/// JPG, `XResolution` en TIFF); **sin resolución declarada, MuPDF supone 96 ppp** (0,75 pt por píxel: una imagen de
/// 800 px mide 600 pt). MuPDF no aplica la orientación EXIF al armar el PDF: se lee acá y se dibuja la imagen con la
/// matriz que corresponde, así una foto de teléfono sale derecha. Si un lado pasa de 14400 pt se reduce todo en la
/// misma proporción. Se escribe de forma atómica al final: cancelar o fallar no deja destino ni temporales.
///
/// Las páginas se arman a mano (imagen + flujo de contenido) y no con `Document::convert_to_pdf`: ese camino dejó
/// objetos ya liberados en el documento resultante y corrompía el montón al soltarlo cuando el proceso tenía más
/// hilos con contexto de MuPDF (las pruebas, o los hilos de las conversiones de la app).
pub fn imagenes_a_pdf(rutas: &[PathBuf], destino: &Path, avance: Avance) -> Result<u32, EngineError> {
    let total = rutas.len() as u32;
    if !avance(0, total) {
        return Err(EngineError::Cancelado);
    }
    let mut nuevo = PdfDocument::new();
    for (k, ruta) in rutas.iter().enumerate() {
        let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = std::fs::read(ruta).map_err(|e| EngineError::Escritura(format!("{nombre}: {e}")))?;
        let no_admitido = || EngineError::FormatoNoAdmitido(nombre.clone());
        if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
            agregar_tiff(&mut nuevo, &bytes, &nombre).map_err(|e| mapear(e, &no_admitido))?;
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            let o = if bytes[0] == 0xFF { orientacion_exif(&bytes) } else { 1 };
            let img = Image::from_bytes(&bytes).map_err(|_| no_admitido())?;
            agregar_imagen(&mut nuevo, &img, o)?;
        } else {
            return Err(no_admitido());
        }
        if !avance(k as u32 + 1, total) {
            return Err(EngineError::Cancelado);
        }
    }
    let paginas = total_paginas(&nuevo)?;
    let mut opciones = PdfWriteOptions::default();
    opciones.set_garbage_level(1);
    opciones.set_encryption(Encryption::None);
    let mut bytes = Vec::new();
    nuevo.write_to_with_options(&mut bytes, opciones)?;
    escribir_atomico(destino, &bytes)?;
    Ok(paginas)
}

/// Un error de MuPDF al abrir el archivo es «formato no admitido»; los demás se dejan como están.
fn mapear(e: EngineError, no_admitido: &dyn Fn() -> EngineError) -> EngineError {
    match e {
        EngineError::Corrupt(_) => no_admitido(),
        otro => otro,
    }
}

/// Agrega una página con `img` ocupando toda la hoja, girada según la orientación EXIF `o` (1–8).
fn agregar_imagen(nuevo: &mut PdfDocument, img: &Image, o: u16) -> Result<(), EngineError> {
    let (xr, yr) = img.resolution();
    let xr = if xr > 0 { xr as f32 } else { PPP_SUPUESTOS };
    let yr = if yr > 0 { yr as f32 } else { PPP_SUPUESTOS };
    let (mut iw, mut ih) = (img.width().max(1) as f32 * 72.0 / xr, img.height().max(1) as f32 * 72.0 / yr);
    // Sin pasar de 14400 pt de lado (con la orientación ya aplicada, el lado mayor es el mismo).
    let f = (LADO_MAX_PT / iw.max(ih)).min(1.0);
    (iw, ih) = (iw * f, ih * f);
    let (pw, ph) = if o >= 5 { (ih, iw) } else { (iw, ih) };
    // Matriz de la imagen (cuadrado unidad, origen abajo a la izquierda) a la hoja, por orientación EXIF.
    let m: [f32; 6] = match o {
        2 => [-iw, 0.0, 0.0, ih, iw, 0.0],
        3 => [-iw, 0.0, 0.0, -ih, iw, ih],
        4 => [iw, 0.0, 0.0, -ih, 0.0, ih],
        5 => [0.0, -iw, -ih, 0.0, ih, iw],
        6 => [0.0, -iw, ih, 0.0, 0.0, iw],
        7 => [0.0, iw, ih, 0.0, 0.0, 0.0],
        8 => [0.0, iw, -ih, 0.0, ih, 0.0],
        _ => [iw, 0.0, 0.0, ih, 0.0, 0.0],
    };
    poner_pagina(nuevo, img, m, pw, ph)
}

/// Agrega una página por cada cuadro del TIFF, dibujado a un píxel por píxel de la imagen (o a 300 ppp si no se
/// puede leer su tamaño) y puesto con la resolución que declara.
fn agregar_tiff(nuevo: &mut PdfDocument, bytes: &[u8], nombre: &str) -> Result<(), EngineError> {
    let doc = Document::from_bytes(bytes, nombre).map_err(|e| EngineError::Corrupt(e.to_string()))?;
    let cuadros = doc.page_count().map_err(|e| EngineError::Corrupt(e.to_string()))?;
    let medidas = medidas_tiff(bytes);
    for i in 0..cuadros {
        let pagina = doc.load_page(i).map_err(|e| EngineError::Corrupt(e.to_string()))?;
        let b = pagina.bounds()?;
        let (w_pt, h_pt) = ((b.x1 - b.x0).max(1.0), (b.y1 - b.y0).max(1.0));
        let mut escala = match medidas.get(i as usize) {
            Some(&(pw, _)) if pw > 0 => pw as f32 / w_pt,
            _ => 300.0 / 72.0,
        };
        let tope = (MAX_PIXELES as f64 / (w_pt as f64 * h_pt as f64)).sqrt() as f32 * 0.999;
        escala = escala.min(tope);
        let pix = pagina.to_pixmap(&Matrix::new_scale(escala, escala), &Colorspace::device_rgb(), false, true)?;
        let img = Image::from_pixmap(&pix)?;
        // La página mide lo que el cuadro dice a su resolución (los puntos que ya dio MuPDF).
        let f = (LADO_MAX_PT / w_pt.max(h_pt)).min(1.0);
        poner_pagina(nuevo, &img, [w_pt * f, 0.0, 0.0, h_pt * f, 0.0, 0.0], w_pt * f, h_pt * f)?;
    }
    Ok(())
}

/// Página de `pw`×`ph` pt con `img` dibujada con la matriz `m` (cuadrado unidad → hoja).
fn poner_pagina(nuevo: &mut PdfDocument, img: &Image, m: [f32; 6], pw: f32, ph: f32) -> Result<(), EngineError> {
    let xobj = nuevo.add_image(img)?;
    let contenido = format!("q {} {} {} {} {} {} cm /Im Do Q\n", m[0], m[1], m[2], m[3], m[4], m[5]);
    let flujo = nuevo.add_stream(&Buffer::from_bytes(contenido.as_bytes())?, None, false)?;
    let pagina = nuevo.new_object_from_str(&format!(
        "<< /Type /Page /MediaBox [0 0 {pw} {ph}] /Resources << /XObject << /Im {} 0 R >> >> /Contents {} 0 R >>",
        xobj.as_indirect()?,
        flujo.as_indirect()?
    ))?;
    let pagina = nuevo.add_object(&pagina)?;
    let n = total_paginas(nuevo)? as i32;
    nuevo.insert_page(n, &pagina)?;
    Ok(())
}

/// Orientación EXIF (1–8) de un JPG; 1 si no la declara o el segmento está dañado.
fn orientacion_exif(b: &[u8]) -> u16 {
    let mut i = 2;
    while i + 4 <= b.len() && b[i] == 0xFF {
        let marca = b[i + 1];
        if marca == 0xDA || marca == 0xD9 {
            break; // empieza la imagen: ya no hay más segmentos de datos
        }
        let largo = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if largo < 2 {
            break; // longitud imposible: archivo dañado
        }
        let fin = (i + 2 + largo).min(b.len());
        if marca == 0xE1 && b[i + 4..fin].starts_with(b"Exif\0\0") {
            return orientacion_en_tiff(&b[i + 10..fin]).unwrap_or(1);
        }
        i += 2 + largo;
    }
    1
}

/// Lectores de enteros de 16 y 32 bits según el orden de bytes del TIFF.
type Lectores = (fn([u8; 2]) -> u16, fn([u8; 4]) -> u32);

/// Etiqueta `Orientation` (0x0112) del primer IFD de un bloque TIFF.
fn orientacion_en_tiff(t: &[u8]) -> Option<u16> {
    let (u16_en, u32_en): Lectores = match t.get(..2)? {
        b"II" => (u16::from_le_bytes, u32::from_le_bytes),
        b"MM" => (u16::from_be_bytes, u32::from_be_bytes),
        _ => return None,
    };
    let leer16 = |p: usize| Some(u16_en(t.get(p..p + 2)?.try_into().ok()?));
    let ifd = u32_en(t.get(4..8)?.try_into().ok()?) as usize;
    let n = leer16(ifd)? as usize;
    for k in 0..n {
        let e = ifd + 2 + k * 12;
        if leer16(e)? == 0x0112 {
            let o = leer16(e + 8)?;
            return (1..=8).contains(&o).then_some(o);
        }
    }
    None
}

/// `(ancho, alto)` en píxeles de cada cuadro de un TIFF (cadena de IFD); lo que no se pueda leer queda corto.
fn medidas_tiff(t: &[u8]) -> Vec<(u32, u32)> {
    let (u16_en, u32_en): Lectores = match t.get(..2) {
        Some(b"II") => (u16::from_le_bytes, u32::from_le_bytes),
        Some(b"MM") => (u16::from_be_bytes, u32::from_be_bytes),
        _ => return Vec::new(),
    };
    let leer16 = |p: usize| t.get(p..p + 2).and_then(|x| x.try_into().ok()).map(u16_en);
    let leer32 = |p: usize| t.get(p..p + 4).and_then(|x| x.try_into().ok()).map(u32_en);
    let mut salida = Vec::new();
    let mut ifd = leer32(4).unwrap_or(0) as usize;
    while ifd != 0 && salida.len() < 4096 {
        let Some(n) = leer16(ifd) else { break };
        let (mut w, mut h) = (0, 0);
        for k in 0..n as usize {
            let e = ifd + 2 + k * 12;
            let (Some(etiqueta), Some(tipo)) = (leer16(e), leer16(e + 2)) else { break };
            let valor = if tipo == 3 { leer16(e + 8).map(u32::from) } else { leer32(e + 8) };
            match (etiqueta, valor) {
                (256, Some(v)) => w = v,
                (257, Some(v)) => h = v,
                _ => {}
            }
        }
        salida.push((w, h));
        ifd = leer32(ifd + 2 + n as usize * 12).unwrap_or(0) as usize;
    }
    salida
}
