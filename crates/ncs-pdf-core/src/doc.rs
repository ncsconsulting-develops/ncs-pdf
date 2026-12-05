// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Operaciones sobre un documento MuPDF. Todo esto corre en el hilo del motor.

use crate::{DocInfo, EngineError, OutlineItem, PageSize, RectPt, RenderedPage, SearchHit};
use mupdf::{Colorspace, ImageFormat, Matrix};
use mupdf::pdf::{PdfDocument, Permission};
use mupdf::MetadataName;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) struct Doc {
    pub(crate) pdf: PdfDocument,
    pub(crate) bytes: Arc<Vec<u8>>,
    pub(crate) path: PathBuf,
    pub(crate) locked: bool,
    /// Contraseña con la que se abrió (solo en memoria): hace falta para rehacer copias del original cifrado.
    pub(crate) contrasena: Option<String>,
    info: Option<DocInfo>,
    /// Lugares de firma por página (`None`: todavía no se detectaron). Un documento abierto no cambia: la caché
    /// vale mientras viva (al guardar firmado, la pestaña vuelve a abrir el archivo con otro `DocId`).
    lugares: Vec<Option<Vec<crate::LugarFirma>>>,
}

/// ¿Parece un PDF? La cabecera `%PDF-` puede venir tras basura en los primeros 1024 bytes.
fn parece_pdf(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(1024)].windows(5).any(|w| w == b"%PDF-")
}

impl Doc {
    /// Lee el archivo entero a memoria: si después se borra o se mueve, el documento sigue funcionando.
    pub(crate) fn abrir(path: &Path) -> Result<Doc, EngineError> {
        let bytes = std::fs::read(path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => EngineError::NotFound,
            _ => EngineError::Internal(e.to_string()),
        })?;
        if !parece_pdf(&bytes) {
            return Err(EngineError::NotAPdf);
        }
        let pdf = PdfDocument::from_bytes(&bytes).map_err(|e| EngineError::Corrupt(e.to_string()))?;
        let locked = pdf.needs_password().map_err(|e| EngineError::Corrupt(e.to_string()))?;
        let mut doc = Doc { pdf, bytes: Arc::new(bytes), path: path.to_path_buf(), locked, contrasena: None, info: None, lugares: Vec::new() };
        if !locked {
            // Un PDF sin páginas legibles también cuenta como dañado.
            let info = doc.info()?;
            if info.page_count == 0 {
                return Err(EngineError::Corrupt("sin páginas".into()));
            }
        }
        Ok(doc)
    }

    pub(crate) fn desbloquear(&mut self, contrasena: &str) -> Result<bool, EngineError> {
        if !self.locked {
            return Ok(true);
        }
        let ok = self.pdf.authenticate(contrasena)?;
        if ok {
            self.locked = false;
            self.contrasena = Some(contrasena.to_owned());
        }
        Ok(ok)
    }

    pub(crate) fn info(&mut self) -> Result<DocInfo, EngineError> {
        if self.locked {
            return Err(EngineError::Locked);
        }
        if let Some(info) = &self.info {
            return Ok(info.clone());
        }
        let n = self.pdf.page_count().map_err(|e| EngineError::Corrupt(e.to_string()))?.max(0) as u32;
        let mut pages = Vec::with_capacity(n as usize);
        let mut anotaciones = false;
        for i in 0..n {
            let r = self.pdf.load_page(i as i32).and_then(|p| p.bounds());
            let r = r.map_err(|e| EngineError::Corrupt(e.to_string()))?;
            let (rotacion, con_annots) = self.datos_pagina(i);
            anotaciones |= con_annots;
            pages.push(PageSize { width: r.x1 - r.x0, height: r.y1 - r.y0, rotacion });
        }
        let title = self.pdf.metadata(MetadataName::Title).ok().filter(|t| !t.trim().is_empty());
        let (firmado, firmas_digitales) = campos_de_firma(&self.pdf);
        let cifrado = self.pdf.trailer().ok().and_then(|t| t.get_dict("Encrypt").ok().flatten()).is_some();
        let (permite_editar, permite_anotar) = permisos(&self.pdf);
        let permite_imprimir = permite_imprimir(&self.pdf);
        let docmdp = docmdp(&self.pdf);
        let info = DocInfo {
            page_count: n,
            pages,
            title,
            path: self.path.clone(),
            firmado,
            anotaciones,
            cifrado,
            firmas_digitales,
            permite_editar,
            permite_anotar,
            permite_imprimir,
            docmdp,
        };
        self.info = Some(info.clone());
        Ok(info)
    }

    /// `/Rotate` normalizado y si la página tiene `/Annots` no vacío (en una sola carga de la página).
    fn datos_pagina(&self, i: u32) -> (i32, bool) {
        let Ok(p) = self.pdf.load_pdf_page(i as i32) else { return (0, false) };
        let rot = p.rotation().map(|r| r.rem_euclid(360) / 90 * 90).unwrap_or(0);
        let annots = p.object().get_dict("Annots").ok().flatten().is_some_and(|a| a.len().unwrap_or(0) > 0);
        (rot, annots)
    }

    /// Dibuja una página (base 0) a `escala` píxeles por punto, ya acotada por el llamador.
    pub(crate) fn dibujar(&mut self, pagina: u32, escala: f32) -> Result<RenderedPage, EngineError> {
        let count = self.info()?.page_count;
        if pagina >= count {
            return Err(EngineError::PageOutOfRange { page: pagina, count });
        }
        let page = self.pdf.load_page(pagina as i32)?;
        let b = page.bounds()?;
        let area = ((b.x1 - b.x0) * (b.y1 - b.y0)).max(1.0) as f64;
        let tope = (crate::MAX_PIXELES as f64 / area).sqrt() as f32 * 0.999;
        let escala = escala.min(tope);
        let pix = page.to_pixmap(&Matrix::new_scale(escala, escala), &Colorspace::device_rgb(), false, true)?;
        let mut png = Vec::new();
        pix.write_to(&mut png, ImageFormat::PNG)?;
        // Al escribir, el Vec crece de a saltos: sin esto reserva hasta el doble y la caché ocupa más que su tope.
        png.shrink_to_fit();
        Ok(RenderedPage { width: pix.width(), height: pix.height(), png })
    }

    /// Comprueba que el documento esté abierto (sin contraseña pendiente) y que exista la página (base 0).
    pub(crate) fn comprobar_pagina(&mut self, pagina: u32) -> Result<(), EngineError> {
        let count = self.info()?.page_count;
        if pagina >= count {
            return Err(EngineError::PageOutOfRange { page: pagina, count });
        }
        Ok(())
    }

    /// Busca `consulta` en todas las páginas (máx. `MAX_RESULTADOS` en total).
    pub(crate) fn buscar(&mut self, consulta: &str) -> Result<Vec<SearchHit>, EngineError> {
        let consulta = consulta.trim();
        let count = self.info()?.page_count;
        let mut hits = Vec::new();
        if consulta.is_empty() {
            return Ok(hits);
        }
        let mut quedan = MAX_RESULTADOS;
        for i in 0..count {
            if quedan == 0 {
                break;
            }
            let quads = self.pdf.load_page(i as i32)?.search(consulta, quedan)?;
            if quads.is_empty() {
                continue;
            }
            let rects: Vec<RectPt> = quads
                .iter()
                .map(|q| {
                    let xs = [q.ul.x, q.ur.x, q.ll.x, q.lr.x];
                    let ys = [q.ul.y, q.ur.y, q.ll.y, q.lr.y];
                    RectPt {
                        x0: xs.iter().cloned().fold(f32::MAX, f32::min),
                        y0: ys.iter().cloned().fold(f32::MAX, f32::min),
                        x1: xs.iter().cloned().fold(f32::MIN, f32::max),
                        y1: ys.iter().cloned().fold(f32::MIN, f32::max),
                    }
                })
                .collect();
            quedan = quedan.saturating_sub(rects.len() as u32);
            hits.push(SearchHit { page: i, rects });
        }
        Ok(hits)
    }

    /// Lugares de firma de las páginas `[desde, hasta)` (lo que pase del final se ignora). Cada página se analiza
    /// una sola vez.
    pub(crate) fn lugares(&mut self, desde: u32, hasta: u32) -> Result<Vec<crate::LugarFirma>, EngineError> {
        if self.locked {
            return Err(EngineError::Locked);
        }
        let n = self.info()?.page_count;
        if self.lugares.len() != n as usize {
            self.lugares = vec![None; n as usize];
        }
        let mut out = Vec::new();
        for i in desde.min(n)..hasta.min(n) {
            let ls = match &self.lugares[i as usize] {
                Some(ls) => ls.clone(),
                None => {
                    let ls = crate::lugares::detectar_pagina(&self.pdf, i);
                    self.lugares[i as usize] = Some(ls.clone());
                    ls
                }
            };
            out.extend(ls);
        }
        Ok(out)
    }

    pub(crate) fn indice(&mut self) -> Result<Vec<OutlineItem>, EngineError> {
        if self.locked {
            return Err(EngineError::Locked);
        }
        fn convertir(o: &mupdf::Outline) -> OutlineItem {
            OutlineItem {
                title: o.title.clone(),
                page: o.dest.as_ref().map(|d| d.loc.page_number),
                children: o.down.iter().map(convertir).collect(),
            }
        }
        Ok(self.pdf.outlines()?.iter().map(convertir).collect())
    }
}

/// Restricciones del autor: (¿deja modificar?, ¿deja anotar?), según `/P` de `/Encrypt`. Sin cifrar, todo.
/// El envoltorio de MuPDF no dice si se abrió con la contraseña de propietario (que levanta las restricciones):
/// se respetan igual.
pub(crate) fn permisos(pdf: &PdfDocument) -> (bool, bool) {
    match bits_p(pdf) {
        Some(p) => (p & Permission::MODIFY.bits() != 0, p & Permission::ANNOTATE.bits() != 0),
        None => (true, true),
    }
}

/// ¿El autor deja copiar el contenido (`/P` con el bit de copiar)? Sin cifrar, sí.
pub(crate) fn permite_copiar(pdf: &PdfDocument) -> bool {
    bits_p(pdf).is_none_or(|p| p & Permission::COPY.bits() != 0)
}

/// ¿El autor deja imprimir (`/P` con el bit de imprimir)? Sin cifrar, sí.
pub(crate) fn permite_imprimir(pdf: &PdfDocument) -> bool {
    bits_p(pdf).is_none_or(|p| p & Permission::PRINT.bits() != 0)
}

/// `/P` de `/Encrypt`, si el PDF está cifrado.
fn bits_p(pdf: &PdfDocument) -> Option<u32> {
    pdf.trailer()
        .ok()
        .and_then(|t| t.get_dict("Encrypt").ok().flatten())
        .and_then(|e| e.get_dict("P").ok().flatten())
        .and_then(|p| p.as_int().ok())
        .map(|p| p as u32)
}

/// `P` de la certificación DocMDP (`/Perms /DocMDP` → `/Reference` con `/TransformMethod /DocMDP`); 2 si no lo dice.
/// La única fuente: la usan la interfaz (`info.docmdp`), la firma visual, la digital y la edición.
pub(crate) fn docmdp(pdf: &PdfDocument) -> Option<i32> {
    let firma = pdf.catalog().ok()?.get_dict("Perms").ok()??.get_dict("DocMDP").ok()??;
    let refs = firma.get_dict("Reference").ok().flatten();
    let n = refs.as_ref().map(|r| r.len().unwrap_or(0)).unwrap_or(0);
    for i in 0..n as i32 {
        let Some(r) = refs.as_ref().and_then(|r| r.get_array(i).ok().flatten()) else { continue };
        let metodo = r.get_dict("TransformMethod").ok().flatten().and_then(|m| m.as_name().ok());
        if metodo.as_deref() != Some(b"DocMDP".as_slice()) {
            continue;
        }
        let p = r
            .get_dict("TransformParams")
            .ok()
            .flatten()
            .and_then(|t| t.get_dict("P").ok().flatten())
            .and_then(|p| p.as_int().ok())
            .unwrap_or(2);
        return Some(p);
    }
    // Una entrada /DocMDP sin referencia legible: certificado igual (lo más prudente, sin cambios de contenido).
    Some(2)
}

/// ¿El AcroForm tiene algún campo `/FT /Sig`, y alguno ya firmado (con `/V`)? Recorre `/Kids` en profundidad,
/// con `/FT` y `/V` heredables. Ante cualquier error, `false`: es para avisar y elegir cómo guardar.
pub(crate) fn campos_de_firma(pdf: &PdfDocument) -> (bool, bool) {
    fn recorrer(campo: &mupdf::pdf::PdfObject, ft: bool, v: bool, prof: u32, out: &mut (bool, bool)) {
        if prof > 32 {
            return;
        }
        let ft = match campo.get_dict("FT").ok().flatten() {
            Some(x) => x.as_name().ok().is_some_and(|n| n == b"Sig"),
            None => ft,
        };
        let v = v || campo.get_dict("V").ok().flatten().is_some_and(|x| x.is_dict().unwrap_or(false));
        let kids = campo.get_dict("Kids").ok().flatten();
        let n = kids.as_ref().map(|k| k.len().unwrap_or(0)).unwrap_or(0);
        if ft {
            out.0 = true;
            out.1 |= v;
        }
        if let Some(kids) = kids {
            for i in 0..n as i32 {
                if let Ok(Some(k)) = kids.get_array(i) {
                    recorrer(&k, ft, v, prof + 1, out);
                }
            }
        }
    }
    let mut out = (false, false);
    let campos = pdf
        .catalog()
        .ok()
        .and_then(|c| c.get_dict("AcroForm").ok().flatten())
        .and_then(|f| f.get_dict("Fields").ok().flatten());
    if let Some(campos) = campos {
        for i in 0..campos.len().unwrap_or(0) as i32 {
            if let Ok(Some(c)) = campos.get_array(i) {
                recorrer(&c, false, false, 0, &mut out);
            }
        }
    }
    out
}

/// Tope de resultados de una búsqueda.
pub(crate) const MAX_RESULTADOS: u32 = 1000;

#[cfg(test)]
mod tests {
    use super::*;

    /// El PNG de una página no reserva de más: la caché lo cuenta por lo reservado (`cache::peso`).
    #[test]
    fn png_sin_memoria_de_sobra() {
        let pdf = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>endobj\n\
4 0 obj<</Length 44>>stream\nBT /F1 24 Tf 72 720 Td (Hola mundo) Tj ET\nendstream endobj\n\
5 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n";
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("a.pdf");
        std::fs::write(&ruta, pdf).unwrap();
        let mut doc = Doc::abrir(&ruta).unwrap();
        let p = doc.dibujar(0, 2.0).unwrap();
        assert!(p.png.starts_with(b"\x89PNG"));
        assert_eq!(p.png.capacity(), p.png.len());
    }
}
