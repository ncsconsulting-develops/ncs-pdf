// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Escritor de Word (.docx) propio, a partir del texto estructurado de MuPDF (el mismo que usan la búsqueda y la
//! edición). Reemplaza al escritor DOCX de MuPDF, que perdía las imágenes y el texto que les sigue en la página.
//!
//! Por página, en el orden de los bloques de MuPDF: cada bloque de texto es un párrafo (sus líneas unidas con un
//! espacio, corridas por tramos de igual letra, tamaño, color, negrita y cursiva) y cada imagen va en línea como PNG,
//! con su tamaño en la página (achicada a lo que cabe entre los márgenes). Entre páginas, un salto de página. La
//! maquetación es aproximada: no hay columnas, tablas ni posiciones absolutas.

use crate::imagen::{a_rgba, MAX_PIXELES_ENTRADA};
use crate::EngineError;
use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use mupdf::text_page::TextBlockType;
use mupdf::{Colorspace, Image, ImageFormat, Page, Pixmap, TextBlock, TextChar, TextPageFlags};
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

const SALTO_DE_PAGINA: &str = "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>";

/// Documento de Word armado página por página.
pub(crate) struct Documento {
    titulo: String,
    cuerpo: String,
    /// PNG de `word/media/imagenN.png` (N desde 1).
    imagenes: Vec<Vec<u8>>,
    paginas: u32,
    /// Tamaño de la hoja (la de la primera página), en vigésimos de punto.
    hoja: (i64, i64),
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
        Documento { titulo: titulo.to_string(), cuerpo: String::new(), imagenes: Vec::new(), paginas: 0, hoja: HOJAS[0] }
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
            let mut l: Vec<(Estilo, char)> = linea.chars().filter_map(|c| c.char().map(|ch| (estilo(&c), ch))).collect();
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
        let Some(png) = bloque.image().and_then(|img| png_de(&img)) else { return };
        // Lo que cabe entre los márgenes de la hoja.
        let (util_w, util_h) = ((self.hoja.0 - 2 * MARGEN) as f64 / 20.0, (self.hoja.1 - 2 * MARGEN) as f64 / 20.0);
        let f = (util_w / w).min(util_h / h).min(1.0);
        let emu = |v: f64| ((v * f * EMU_POR_PT).round() as i64).max(1);
        let (cx, cy) = (emu(w), emu(h));
        self.imagenes.push(png);
        let n = self.imagenes.len();
        let _ = write!(
            self.cuerpo,
            "<w:p><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/>\
             <wp:docPr id=\"{n}\" name=\"Imagen {n}\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
             <pic:pic><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"imagen{n}.png\"/><pic:cNvPicPr/></pic:nvPicPr>\
             <pic:blipFill><a:blip r:embed=\"rIdImagen{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
             <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>\
             </pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"
        );
    }

    /// El .docx (ZIP).
    pub(crate) fn escribir(&self) -> Result<Vec<u8>, EngineError> {
        const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
        let tipos = format!(
            "{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
             <Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/>\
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
        for n in 1..=self.imagenes.len() {
            let _ = write!(
                rels_doc,
                "<Relationship Id=\"rIdImagen{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/imagen{n}.png\"/>"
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
        for (k, png) in self.imagenes.iter().enumerate() {
            entradas.push((format!("word/media/imagen{}.png", k + 1), png));
        }
        zip(&entradas)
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

fn estilo(c: &TextChar) -> Estilo {
    let (fuente, negrita, cursiva) = match c.font() {
        Some(f) => {
            // `Font::name` entra en pánico si el nombre no es UTF-8 (puede pasar en un PDF raro): sin nombre, entonces.
            let nombre = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f.name().to_string())).unwrap_or_default();
            let negrita = f.is_bold() || nombre.contains("Bold");
            let cursiva = f.is_italic() || nombre.contains("Italic") || nombre.contains("Oblique");
            (nombre_de_letra(&nombre), negrita, cursiva)
        }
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

/// PNG de una imagen del PDF; `None` si no se puede (se deja afuera, el resto del documento sigue).
fn png_de(img: &Image) -> Option<Vec<u8>> {
    if img.width() as u64 * img.height() as u64 > MAX_PIXELES_ENTRADA {
        return None;
    }
    let pix = img.to_pixmap().ok()?;
    let directo = !pix.alpha() && pix.color_space().is_some_and(|c| c.is_rgb() || c.is_gray());
    let pix = if directo { pix } else { a_rgb_sobre_blanco(&pix)? };
    let mut png = Vec::new();
    pix.write_to(&mut png, ImageFormat::PNG).ok()?;
    Some(png)
}

/// Cualquier pixmap (CMYK, con alfa…) a RGB sin alfa, sobre fondo blanco.
fn a_rgb_sobre_blanco(pix: &Pixmap) -> Option<Pixmap> {
    let rgba = a_rgba(pix).ok()?;
    let mut sal = Pixmap::new_with_w_h(&Colorspace::device_rgb(), rgba.ancho as i32, rgba.alto as i32, false).ok()?;
    let paso = sal.stride() as usize;
    let s = sal.samples_mut();
    for y in 0..rgba.alto as usize {
        for x in 0..rgba.ancho as usize {
            let o = &rgba.px[(y * rgba.ancho as usize + x) * 4..][..4];
            let a = o[3] as u32;
            let sobre = |v: u8| ((v as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
            s[y * paso + x * 3..][..3].copy_from_slice(&[sobre(o[0]), sobre(o[1]), sobre(o[2])]);
        }
    }
    Some(sal)
}

/// ZIP sin descriptores de datos (cabeceras locales y directorio central con los mismos datos). Los PNG van sin
/// comprimir (ya lo están); el resto, con deflate.
fn zip(entradas: &[(String, &[u8])]) -> Result<Vec<u8>, EngineError> {
    let grande = || EngineError::Escritura("el documento de Word pasa de 4 GB (no se admite)".into());
    if entradas.len() > u16::MAX as usize {
        return Err(grande());
    }
    let mut sal = Vec::new();
    let mut central = Vec::new();
    for (nombre, datos) in entradas {
        let mut crc = Crc::new();
        crc.update(datos);
        let guardar = nombre.ends_with(".png");
        let comp = if guardar {
            datos.to_vec()
        } else {
            let mut z = DeflateEncoder::new(Vec::new(), Compression::default());
            z.write_all(datos).and_then(|()| z.finish()).map_err(|e| EngineError::Escritura(e.to_string()))?
        };
        let pos = u32::try_from(sal.len()).map_err(|_| grande())?;
        let (largo, comprimido) = (u32::try_from(datos.len()).map_err(|_| grande())?, comp.len() as u32);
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
        cabecera(&mut sal, false);
        sal.extend_from_slice(nombre.as_bytes());
        sal.extend_from_slice(&comp);
        cabecera(&mut central, true);
        central.extend_from_slice(&[0; 6]); // sin comentario, disco 0, atributos internos
        central.extend_from_slice(&(0o100644u32 << 16).to_le_bytes());
        central.extend_from_slice(&pos.to_le_bytes());
        central.extend_from_slice(nombre.as_bytes());
    }
    let ini = u32::try_from(sal.len()).map_err(|_| grande())?;
    let largo_central = u32::try_from(central.len()).map_err(|_| grande())?;
    sal.extend_from_slice(&central);
    sal.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    sal.extend_from_slice(&(entradas.len() as u16).to_le_bytes());
    sal.extend_from_slice(&(entradas.len() as u16).to_le_bytes());
    sal.extend_from_slice(&largo_central.to_le_bytes());
    sal.extend_from_slice(&ini.to_le_bytes());
    sal.extend_from_slice(&[0, 0]);
    Ok(sal)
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
        let z = Documento::new("").escribir().unwrap();
        assert_eq!(&z[..4], b"PK\x03\x04");
        assert_eq!(&z[z.len() - 22..z.len() - 18], b"PK\x05\x06");
    }

    #[test]
    fn imagen_cmyk_con_alfa_a_png() {
        let mut pix = Pixmap::new_with_w_h(&Colorspace::device_cmyk(), 3, 2, true).unwrap();
        pix.samples_mut().fill(255);
        let img = Image::from_pixmap(&pix).unwrap();
        let png = png_de(&img).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
