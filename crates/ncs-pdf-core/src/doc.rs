// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Operaciones sobre un documento MuPDF. Todo esto corre en el hilo del motor.

use crate::{DocInfo, EngineError, PageSize, RenderedPage};
use mupdf::{Colorspace, ImageFormat, Matrix};
use mupdf::pdf::PdfDocument;
use mupdf::MetadataName;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) struct Doc {
    pub(crate) pdf: PdfDocument,
    pub(crate) bytes: Arc<Vec<u8>>,
    pub(crate) path: PathBuf,
    pub(crate) locked: bool,
    info: Option<DocInfo>,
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
        let mut doc = Doc { pdf, bytes: Arc::new(bytes), path: path.to_path_buf(), locked, info: None };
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
        for i in 0..n {
            let r = self.pdf.load_page(i as i32).and_then(|p| p.bounds());
            let r = r.map_err(|e| EngineError::Corrupt(e.to_string()))?;
            pages.push(PageSize { width: r.x1 - r.x0, height: r.y1 - r.y0 });
        }
        let title = self.pdf.metadata(MetadataName::Title).ok().filter(|t| !t.trim().is_empty());
        let info = DocInfo { page_count: n, pages, title, path: self.path.clone() };
        self.info = Some(info.clone());
        Ok(info)
    }

    /// Dibuja una página (base 0) a `escala` píxeles por punto, ya acotada por el llamador.
    pub(crate) fn dibujar(&mut self, pagina: u32, escala: f32) -> Result<RenderedPage, EngineError> {
        let count = self.info()?.page_count;
        if pagina >= count {
            return Err(EngineError::PageOutOfRange { page: pagina, count });
        }
        let page = self.pdf.load_page(pagina as i32)?;
        let pix = page.to_pixmap(&Matrix::new_scale(escala, escala), &Colorspace::device_rgb(), false, true)?;
        let mut png = Vec::new();
        pix.write_to(&mut png, ImageFormat::PNG)?;
        Ok(RenderedPage { width: pix.width(), height: pix.height(), png })
    }
}
