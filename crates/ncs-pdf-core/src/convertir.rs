// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Conversión de un PDF a Word, texto e imágenes. No pasa por el hilo del motor: el contexto de MuPDF es por hilo,
//! así que cada función abre su propia copia desde los bytes de la [`Fuente`], en el hilo que la llama. El documento
//! abierto nunca se toca y cada archivo se escribe de forma atómica: cancelar o fallar no deja nada a medias.

use crate::componer::escribir_atomico;
use crate::doc::permite_copiar;
use crate::{EngineError, FormatoImagen, Fuente, OpcionesImagenes, MAX_PIXELES};
use mupdf::pdf::PdfDocument;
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
    Ok(())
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
