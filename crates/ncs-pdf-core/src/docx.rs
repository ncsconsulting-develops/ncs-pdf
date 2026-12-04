// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Escritor de Word (.docx) propio, a partir del texto estructurado de MuPDF (el mismo que usan la búsqueda y la
//! edición). Reemplaza al escritor DOCX de MuPDF, que perdía las imágenes y el texto que les sigue en la página.
//!
//! Por página, en el orden de los bloques de MuPDF: cada bloque de texto es un párrafo (sus líneas unidas con un
//! espacio, corridas por tramos de igual letra, tamaño, color, negrita y cursiva) y cada imagen va en línea con su
//! tamaño en la página (achicada a lo que cabe entre los márgenes). Entre páginas, un salto de página. La
//! maquetación es aproximada: no hay columnas, tablas ni posiciones absolutas.
//!
//! Memoria (un escaneo de 200 páginas es un caso normal): cada imagen se decodifica de a una, se reduce a 200 ppp a
//! su tamaño en la hoja (nunca se agranda) y se guarda comprimida: JPG (calidad 85) si pasa de un megapíxel, PNG si
//! es chica (logos, dibujos de línea, que el JPG ensucia). El ZIP se escribe directo al archivo, sin copiar las
//! imágenes otra vez.

use crate::imagen::MAX_PIXELES_ENTRADA;
use crate::EngineError;
use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use mupdf::text_page::TextBlockType;
use mupdf::{ColorParams, Colorspace, Device, Font, Image, ImageFormat, Matrix, Page, Pixmap, TextBlock, TextChar, TextPageFlags};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write;

/// EMU (unidad de DrawingML) por punto.
const EMU_POR_PT: f64 = 12700.0;
/// Márgenes de la sección: media pulgada, en vigésimos de punto.
const MARGEN: i64 = 720;
/// Lados admitidos de la hoja en Word, en vigésimos de punto (de 2 a 22 pulgadas).
const LADO_MIN: i64 = 2880;
const LADO_MAX: i64 = 31680;
/// Hojas comunes (vigésimos de punto, vertical): si la página está a menos de 1 pt, se usa la medida exacta.
const HOJAS: [(i64, i64); 3] = [(11906, 16838), (12240, 15840), (12240, 20160)]; // A4, carta, oficio (legal)
/// Tamaño de letra en medios puntos: el que se usa si MuPDF no da uno válido, y los límites de Word.
const MEDIOS_PTS_POR_OMISION: u32 = 22;
const MEDIOS_PTS_MAX: f32 = 3276.0;

/// Resolución máxima de una imagen a su tamaño en la hoja.
const PPP_IMAGEN: f64 = 200.0;
/// Desde cuántos píxeles (ya reducida) una imagen va como JPG.
const PIXELES_JPG: u64 = 1_000_000;
const CALIDAD_JPG: u8 = 85;

const SALTO_DE_PAGINA: &str = "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>";

/// Documento de Word armado página por página.
pub(crate) struct Documento {
    titulo: String,
    cuerpo: String,
    /// `word/media/imagenN.<ext>` (N desde 1): (bytes, extensión `png` o `jpg`).
    imagenes: Vec<(Vec<u8>, &'static str)>,
    paginas: u32,
    /// Tamaño de la hoja (la de la primera página), en vigésimos de punto.
    hoja: (i64, i64),
    letras: Letras,
}

/// Nombre, negrita y cursiva de cada letra del documento, calculados una sola vez por letra (no por carácter).
///
/// La clave es la identidad de la letra en MuPDF (su puntero, que el `Debug` de `Font` muestra); el valor guarda
/// también la `Font`, para que su referencia la mantenga viva y el puntero no se reutilice para otra letra.
#[derive(Default)]
struct Letras(HashMap<String, (Font, String, bool, bool)>);

impl Letras {
    fn de(&mut self, f: Font) -> (String, bool, bool) {
        let clave = format!("{f:?}");
        if let Some((_, nombre, negrita, cursiva)) = self.0.get(&clave) {
            return (nombre.clone(), *negrita, *cursiva);
        }
        // `Font::name` entra en pánico si el nombre no es UTF-8 (puede pasar en un PDF raro): sin nombre, entonces.
        // Al calcularse una vez por letra, el aviso del pánico sale a lo sumo una vez por letra.
        let nombre = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f.name().to_string())).unwrap_or_default();
        let negrita = f.is_bold() || nombre.contains("Bold");
        let cursiva = f.is_italic() || nombre.contains("Italic") || nombre.contains("Oblique");
        let corto = nombre_de_letra(&nombre);
        self.0.insert(clave, (f, corto.clone(), negrita, cursiva));
        (corto, negrita, cursiva)
    }
}

#[derive(Clone, PartialEq)]
struct Estilo {
    fuente: String,
    medios_pts: u32,
    /// `0xRRGGBB`; 0 = negro (no se escribe).
    color: u32,
    negrita: bool,
    cursiva: bool,
}

impl Documento {
    pub(crate) fn new(titulo: &str) -> Self {
        Documento {
            titulo: titulo.to_string(),
            cuerpo: String::new(),
            imagenes: Vec::new(),
            paginas: 0,
            hoja: HOJAS[0],
            letras: Letras::default(),
        }
    }

    pub(crate) fn agregar_pagina(&mut self, pagina: &Page) -> Result<(), EngineError> {
        if self.paginas == 0 {
            let b = pagina.bounds()?;
            self.hoja = hoja(b.x1 - b.x0, b.y1 - b.y0);
        } else {
            self.cuerpo.push_str(SALTO_DE_PAGINA);
        }
        self.paginas += 1;
        let texto = pagina.to_text_page(TextPageFlags::PRESERVE_IMAGES | TextPageFlags::PRESERVE_WHITESPACE)?;
        for bloque in texto.blocks() {
            match bloque.r#type() {
                TextBlockType::Text => self.parrafo(&bloque),
                TextBlockType::Image => self.imagen(&bloque),
                _ => {}
            }
        }
        Ok(())
    }

    fn parrafo(&mut self, bloque: &TextBlock) {
        let mut letras: Vec<(Estilo, char)> = Vec::new();
        for linea in bloque.lines() {
            let mut l: Vec<(Estilo, char)> = linea.chars().filter_map(|c| c.char().map(|ch| (estilo(&mut self.letras, &c), ch))).collect();
            let (Some(&(_, primera)), Some((e, ultima))) = (l.first(), letras.last()) else {
                letras.append(&mut l);
                continue;
            };
            if *ultima == '-' && primera.is_lowercase() {
                letras.pop(); // palabra cortada con guion: se une
            } else if !ultima.is_whitespace() && !primera.is_whitespace() {
                letras.push((e.clone(), ' '));
            }
            letras.append(&mut l);
        }
        if letras.iter().all(|(_, c)| c.is_whitespace()) {
            return;
        }
        self.cuerpo.push_str("<w:p>");
        let mut i = 0;
        while i < letras.len() {
            let e = &letras[i].0;
            let fin = letras[i..].iter().position(|(o, _)| o != e).map_or(letras.len(), |k| i + k);
            let texto: String = letras[i..fin].iter().map(|(_, c)| *c).collect();
            corrida(&mut self.cuerpo, e, &texto);
            i = fin;
        }
        self.cuerpo.push_str("</w:p>");
    }

    fn imagen(&mut self, bloque: &TextBlock) {
        let b = bloque.bounds();
        let (w, h) = ((b.x1 - b.x0) as f64, (b.y1 - b.y0) as f64);
        if !(w.is_finite() && h.is_finite()) || w < 0.5 || h < 0.5 {
            return; // no se ve
        }
        // Lo que cabe entre los márgenes de la hoja.
        let (util_w, util_h) = ((self.hoja.0 - 2 * MARGEN) as f64 / 20.0, (self.hoja.1 - 2 * MARGEN) as f64 / 20.0);
        let f = (util_w / w).min(util_h / h).min(1.0);
        let Some((datos, ext)) = bloque.image().and_then(|img| media_de(&img, w * f, h * f)) else { return };
        let emu = |v: f64| ((v * f * EMU_POR_PT).round() as i64).max(1);
        let (cx, cy) = (emu(w), emu(h));
        self.imagenes.push((datos, ext));
        let n = self.imagenes.len();
        let _ = write!(
            self.cuerpo,
            "<w:p><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/>\
             <wp:docPr id=\"{n}\" name=\"Imagen {n}\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
             <pic:pic><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"imagen{n}.{ext}\"/><pic:cNvPicPr/></pic:nvPicPr>\
             <pic:blipFill><a:blip r:embed=\"rIdImagen{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
             <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>\
             </pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"
        );
    }

    /// Escribe el .docx (ZIP) en `salida`.
    pub(crate) fn escribir(&self, salida: &mut dyn Write) -> Result<(), EngineError> {
        const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
        let tipos = format!(
            "{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
             <Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpg\" ContentType=\"image/jpeg\"/>\
             <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
             <Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>"
        );
        let rels = format!(
            "{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
             <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\
             </Relationships>"
        );
        let mut rels_doc = format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
        for (k, (_, ext)) in self.imagenes.iter().enumerate() {
            let n = k + 1;
            let _ = write!(
                rels_doc,
                "<Relationship Id=\"rIdImagen{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/imagen{n}.{ext}\"/>"
            );
        }
        rels_doc.push_str("</Relationships>");
        let (w, h) = self.hoja;
        let orientacion = if w > h { " w:orient=\"landscape\"" } else { "" };
        let cuerpo = if self.cuerpo.is_empty() { "<w:p/>" } else { &self.cuerpo };
        let documento = format!(
            "{XML}<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
             xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
             xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
             xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
             xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><w:body>{cuerpo}\
             <w:sectPr><w:pgSz w:w=\"{w}\" w:h=\"{h}\"{orientacion}/><w:pgMar w:top=\"{MARGEN}\" w:right=\"{MARGEN}\" \
             w:bottom=\"{MARGEN}\" w:left=\"{MARGEN}\" w:header=\"{MARGEN}\" w:footer=\"{MARGEN}\" w:gutter=\"0\"/></w:sectPr>\
             </w:body></w:document>"
        );
        let core = format!(
            "{XML}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title></cp:coreProperties>",
            escapar(&self.titulo)
        );
        let mut entradas: Vec<(String, &[u8])> = vec![
            ("[Content_Types].xml".into(), tipos.as_bytes()),
            ("_rels/.rels".into(), rels.as_bytes()),
            ("word/document.xml".into(), documento.as_bytes()),
            ("word/_rels/document.xml.rels".into(), rels_doc.as_bytes()),
            ("docProps/core.xml".into(), core.as_bytes()),
        ];
        for (k, (datos, ext)) in self.imagenes.iter().enumerate() {
            entradas.push((format!("word/media/imagen{}.{ext}", k + 1), datos));
        }
        zip(&entradas, salida)
    }
}

/// Hoja de `w`×`h` pt en vigésimos de punto, con la medida exacta de A4, carta u oficio si está a menos de 1 pt.
fn hoja(w: f32, h: f32) -> (i64, i64) {
    let tw = |v: f32| if v.is_finite() { (v as f64 * 20.0).round() as i64 } else { 0 };
    let (mut a, mut b) = (tw(w), tw(h));
    for (x, y) in HOJAS {
        if (a - x).abs() <= 20 && (b - y).abs() <= 20 {
            (a, b) = (x, y);
        } else if (a - y).abs() <= 20 && (b - x).abs() <= 20 {
            (a, b) = (y, x);
        }
    }
    (a.clamp(LADO_MIN, LADO_MAX), b.clamp(LADO_MIN, LADO_MAX))
}

fn estilo(letras: &mut Letras, c: &TextChar) -> Estilo {
    let (fuente, negrita, cursiva) = match c.font() {
        Some(f) => letras.de(f),
        None => (String::new(), false, false),
    };
    let t = c.size() * 2.0;
    let medios_pts = if t.is_finite() { t.round().clamp(2.0, MEDIOS_PTS_MAX) as u32 } else { MEDIOS_PTS_POR_OMISION };
    Estilo { fuente, medios_pts, color: c.argb() & 0xFF_FFFF, negrita, cursiva }
}

/// Nombre de la letra sin el prefijo de subconjunto (`ABCDEF+`) ni el sufijo de estilo (`-Bold`, `,Italic`…).
fn nombre_de_letra(nombre: &str) -> String {
    let b = nombre.as_bytes();
    let sin_prefijo = if b.len() > 7 && b[6] == b'+' && b[..6].iter().all(u8::is_ascii_uppercase) { &nombre[7..] } else { nombre };
    sin_prefijo.split([',', '-']).next().unwrap_or("").trim().to_string()
}

/// Una corrida (`w:r`); las tabulaciones van como `w:tab`.
fn corrida(xml: &mut String, e: &Estilo, texto: &str) {
    xml.push_str("<w:r><w:rPr>");
    if !e.fuente.is_empty() {
        let f = escapar(&e.fuente);
        let _ = write!(xml, "<w:rFonts w:ascii=\"{f}\" w:hAnsi=\"{f}\" w:cs=\"{f}\"/>");
    }
    if e.negrita {
        xml.push_str("<w:b/>");
    }
    if e.cursiva {
        xml.push_str("<w:i/>");
    }
    if e.color != 0 {
        let _ = write!(xml, "<w:color w:val=\"{:06X}\"/>", e.color);
    }
    let _ = write!(xml, "<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/></w:rPr>", e.medios_pts);
    for (k, trozo) in texto.split('\t').enumerate() {
        if k > 0 {
            xml.push_str("<w:tab/>");
        }
        if !trozo.is_empty() {
            let _ = write!(xml, "<w:t xml:space=\"preserve\">{}</w:t>", escapar(trozo));
        }
    }
    xml.push_str("</w:r>");
}

/// Escape XML; los caracteres que XML 1.0 no admite se quitan y los saltos de línea pasan a espacio.
fn escapar(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\n' | '\r' => s.push(' '),
            '\t' => s.push('\t'),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => s.push(c),
        }
    }
    s
}

/// La imagen del PDF lista para el .docx, para mostrarse a `w`×`h` pt: (bytes, extensión). `None` si no se puede
/// (se deja afuera; el resto del documento sigue).
///
/// MuPDF la dibuja directo al tamaño final (a lo sumo 200 ppp en la hoja, nunca más píxeles que los que tiene) sobre
/// fondo blanco, en gris o RGB: así se resuelven de una vez la reducción, el CMYK y la transparencia, y un JPG grande
/// se decodifica ya reducido.
fn media_de(img: &Image, w: f64, h: f64) -> Option<(Vec<u8>, &'static str)> {
    if img.width() as u64 * img.height() as u64 > MAX_PIXELES_ENTRADA {
        return None;
    }
    let tope = |pt: f64, px: u32| ((pt / 72.0 * PPP_IMAGEN).ceil().max(1.0) as u32).min(px.max(1));
    let (pw, ph) = (tope(w, img.width()), tope(h, img.height()));
    // Sin espacio de color es una máscara de esténcil (`/ImageMask`: firmas escaneadas, sellos, logos de 1 bit): se
    // pinta en negro sobre blanco (el texto estructurado de MuPDF no guarda el color con que se rellenó).
    let cs_img = img.color_space();
    let gris = cs_img.as_ref().is_none_or(|c| c.is_gray() && img.mask().is_none());
    let cs = if gris { Colorspace::device_gray() } else { Colorspace::device_rgb() };
    let mut pix = Pixmap::new_with_w_h(&cs, pw as i32, ph as i32, false).ok()?;
    pix.clear_with(255).ok()?;
    {
        let dev = Device::from_pixmap(&pix).ok()?;
        let ctm = Matrix::new_scale(pw as f32, ph as f32);
        if cs_img.is_some() {
            dev.fill_image(img, &ctm, 1.0, ColorParams::default()).ok()?;
        } else {
            dev.fill_image_mask(img, &ctm, &Colorspace::device_gray(), &[0.0], 1.0, ColorParams::default()).ok()?;
        }
    } // soltar el dispositivo lo cierra
    if pw as u64 * ph as u64 > PIXELES_JPG
        && let (Ok(w16), Ok(h16)) = (u16::try_from(pw), u16::try_from(ph))
    {
        let n = pix.n() as usize;
        let (paso, fila) = (pix.stride() as usize, pw as usize * n);
        let s = pix.samples();
        let mut px = Vec::with_capacity(fila * ph as usize);
        for y in 0..ph as usize {
            px.extend_from_slice(s.get(y * paso..y * paso + fila)?);
        }
        let color = if n == 1 { jpeg_encoder::ColorType::Luma } else { jpeg_encoder::ColorType::Rgb };
        let mut jpg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpg, CALIDAD_JPG).encode(&px, w16, h16, color).ok()?;
        return Some((jpg, "jpg"));
    }
    let mut png = Vec::new();
    pix.write_to(&mut png, ImageFormat::PNG).ok()?;
    Some((png, "png"))
}

/// Escribe en `w` un ZIP sin descriptores de datos (cabeceras locales y directorio central con los mismos datos).
/// Las imágenes van sin comprimir (ya lo están) y sin copiarlas; el resto, con deflate.
fn zip(entradas: &[(String, &[u8])], w: &mut dyn Write) -> Result<(), EngineError> {
    let grande = || EngineError::Escritura("el documento de Word pasa de 4 GB (no se admite)".into());
    let es = |e: std::io::Error| EngineError::Escritura(e.to_string());
    if entradas.len() > u16::MAX as usize {
        return Err(EngineError::Escritura(format!(
            "el documento de Word tendría más de {} imágenes (no se admite)",
            u16::MAX as usize - 5
        )));
    }
    let mut pos: u64 = 0;
    let mut central = Vec::new();
    for (nombre, datos) in entradas {
        let mut crc = Crc::new();
        crc.update(datos);
        let guardar = nombre.ends_with(".png") || nombre.ends_with(".jpg");
        let comp: Cow<[u8]> = if guardar {
            Cow::Borrowed(datos)
        } else {
            let mut z = DeflateEncoder::new(Vec::new(), Compression::default());
            Cow::Owned(z.write_all(datos).and_then(|()| z.finish()).map_err(es)?)
        };
        let inicio = u32::try_from(pos).map_err(|_| grande())?;
        let largo = u32::try_from(datos.len()).map_err(|_| grande())?;
        let comprimido = u32::try_from(comp.len()).map_err(|_| grande())?;
        let metodo: u8 = if guardar { 0 } else { 8 };
        let cabecera = |sal: &mut Vec<u8>, central: bool| {
            if central {
                sal.extend_from_slice(b"PK\x01\x02\x14\x03\x14\x00");
            } else {
                sal.extend_from_slice(b"PK\x03\x04\x14\x00");
            }
            sal.extend_from_slice(&[0, 0, metodo, 0, 0, 0, 0x21, 0]); // sin bits, método, hora 00:00, fecha 1980-01-01
            sal.extend_from_slice(&crc.sum().to_le_bytes());
            sal.extend_from_slice(&comprimido.to_le_bytes());
            sal.extend_from_slice(&largo.to_le_bytes());
            sal.extend_from_slice(&(nombre.len() as u16).to_le_bytes());
            sal.extend_from_slice(&[0, 0]);
        };
        let mut local = Vec::with_capacity(30 + nombre.len());
        cabecera(&mut local, false);
        local.extend_from_slice(nombre.as_bytes());
        w.write_all(&local).map_err(es)?;
        w.write_all(&comp).map_err(es)?;
        pos += (local.len() + comp.len()) as u64;
        cabecera(&mut central, true);
        central.extend_from_slice(&[0; 6]); // sin comentario, disco 0, atributos internos
        central.extend_from_slice(&(0o100644u32 << 16).to_le_bytes());
        central.extend_from_slice(&inicio.to_le_bytes());
        central.extend_from_slice(nombre.as_bytes());
    }
    let ini = u32::try_from(pos).map_err(|_| grande())?;
    let largo_central = u32::try_from(central.len()).map_err(|_| grande())?;
    u32::try_from(pos + central.len() as u64).map_err(|_| grande())?;
    let mut fin = Vec::with_capacity(22);
    fin.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    fin.extend_from_slice(&(entradas.len() as u16).to_le_bytes());
    fin.extend_from_slice(&(entradas.len() as u16).to_le_bytes());
    fin.extend_from_slice(&largo_central.to_le_bytes());
    fin.extend_from_slice(&ini.to_le_bytes());
    fin.extend_from_slice(&[0, 0]);
    w.write_all(&central).and_then(|()| w.write_all(&fin)).map_err(es)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_de_letra() {
        assert_eq!(nombre_de_letra("ABCDEF+TimesNewRomanPS-BoldMT"), "TimesNewRomanPS");
        assert_eq!(nombre_de_letra("Arial,BoldItalic"), "Arial");
        assert_eq!(nombre_de_letra("Times-Italic"), "Times");
        assert_eq!(nombre_de_letra("Abcdef+Letra"), "Abcdef+Letra");
        assert_eq!(nombre_de_letra(""), "");
    }

    #[test]
    fn letras_una_vez_por_letra() {
        let mut letras = Letras::default();
        assert_eq!(letras.de(Font::new("Times-Bold").unwrap()), ("Times".to_string(), true, false));
        assert_eq!(letras.de(Font::new("Courier-Oblique").unwrap()), ("Courier".to_string(), false, true));
        assert_eq!(letras.0.len(), 2);
    }

    #[test]
    fn escape_xml() {
        assert_eq!(escapar("a<b>&\"c\u{1}\u{FFFF}\nd"), "a&lt;b&gt;&amp;&quot;c d");
    }

    #[test]
    fn hojas() {
        assert_eq!(hoja(595.0, 842.0), (11906, 16838));
        assert_eq!(hoja(842.0, 595.0), (16838, 11906));
        assert_eq!(hoja(612.0, 792.0), (12240, 15840));
        assert_eq!(hoja(500.0, 500.0), (10000, 10000));
        assert_eq!(hoja(14400.0, 1.0), (LADO_MAX, LADO_MIN));
        assert_eq!(hoja(f32::NAN, 100.0), (LADO_MIN, LADO_MIN));
    }

    #[test]
    fn documento_vacio_es_valido() {
        let mut z = Vec::new();
        Documento::new("").escribir(&mut z).unwrap();
        assert_eq!(&z[..4], b"PK\x03\x04");
        assert_eq!(&z[z.len() - 22..z.len() - 18], b"PK\x05\x06");
    }

    #[test]
    fn imagen_cmyk_con_alfa_a_png() {
        let mut pix = Pixmap::new_with_w_h(&Colorspace::device_cmyk(), 3, 2, true).unwrap();
        pix.samples_mut().fill(255);
        let img = Image::from_pixmap(&pix).unwrap();
        let (png, ext) = media_de(&img, 3.0, 2.0).unwrap();
        assert_eq!((&png[..8], ext), (&b"\x89PNG\r\n\x1a\n"[..], "png"));
    }

    #[test]
    fn imagen_sale_derecha_y_reducida() {
        // 40 × 20 px: fila de arriba negra, el resto blanco; a 7,2 × 3,6 pt (200 ppp → 20 × 10 px).
        let mut pix = Pixmap::new_with_w_h(&Colorspace::device_gray(), 40, 20, false).unwrap();
        let paso = pix.stride() as usize;
        pix.samples_mut().iter_mut().enumerate().for_each(|(i, v)| *v = if i < paso * 2 { 0 } else { 255 });
        let img = Image::from_pixmap(&pix).unwrap();
        let (png, ext) = media_de(&img, 7.2, 3.6).unwrap();
        assert_eq!(ext, "png");
        let otra = Image::from_bytes(&png).unwrap();
        assert_eq!((otra.width(), otra.height()), (20, 10));
        let p = otra.to_pixmap().unwrap();
        let s = p.samples();
        assert!(s[0] < 64, "arriba debe quedar oscuro: {}", s[0]);
        assert!(s[p.stride() as usize * 9] > 200, "abajo, claro");
    }

    #[test]
    fn imagen_grande_va_en_jpg_reducida() {
        // 3000 × 2000 px a 600 × 400 pt: a 200 ppp son 1667 × 1112 px (más de un megapíxel) → JPG.
        let mut pix = Pixmap::new_with_w_h(&Colorspace::device_rgb(), 3000, 2000, false).unwrap();
        pix.samples_mut().iter_mut().enumerate().for_each(|(i, v)| *v = (i % 251) as u8);
        let img = Image::from_pixmap(&pix).unwrap();
        let (jpg, ext) = media_de(&img, 600.0, 400.0).unwrap();
        assert_eq!((&jpg[..3], ext), (&[0xFF, 0xD8, 0xFF][..], "jpg"));
        // A 100 × 66 pt es chica: PNG de 278 × 184 px.
        let (png, ext) = media_de(&img, 100.0, 66.0).unwrap();
        assert_eq!(ext, "png");
        assert_eq!((u32::from_be_bytes(png[16..20].try_into().unwrap()), u32::from_be_bytes(png[20..24].try_into().unwrap())), (278, 184));
    }
}
