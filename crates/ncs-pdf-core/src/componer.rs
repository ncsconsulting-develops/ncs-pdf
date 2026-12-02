// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Arma un PDF nuevo a partir de una receta de páginas y lo escribe de forma atómica.
//! Los documentos de origen solo se leen: nunca cambian en memoria.

use crate::engine::Estado;
use crate::{EngineError, PaginaRef};
use mupdf::pdf::{InsertPdfOptions, InsertPosition, PdfDocument};
use std::io::Write;
use std::path::{Path, PathBuf};

pub(crate) fn componer(estado: &mut Estado, paginas: &[PaginaRef], destino: &Path) -> Result<(), EngineError> {
    if paginas.is_empty() {
        return Err(EngineError::SinPaginas);
    }
    // Validar todo antes de crear nada.
    for p in paginas {
        let doc = estado.doc(p.doc)?;
        if doc.locked {
            return Err(EngineError::Locked);
        }
        let count = doc.info()?.page_count;
        if p.page >= count {
            return Err(EngineError::PageOutOfRange { page: p.page, count });
        }
    }
    let mut nuevo = PdfDocument::new();
    for p in paginas {
        let doc = estado.doc(p.doc)?;
        let rot = (doc.rotacion_original(p.page) + p.rotacion).rem_euclid(360) / 90 * 90;
        let opciones = InsertPdfOptions {
            source_pages: vec![p.page as usize].into(),
            target: InsertPosition::Append,
            rotate: Some(rot),
            ..Default::default()
        };
        nuevo.insert_pdf(&doc.pdf, opciones)?;
    }
    let mut bytes = Vec::new();
    nuevo.write_to(&mut bytes)?;
    escribir_atomico(destino, &bytes)
}

/// Escribe en un temporal de la misma carpeta y lo renombra sobre `destino`. Si algo falla, borra el temporal
/// y el destino queda como estaba.
fn escribir_atomico(destino: &Path, bytes: &[u8]) -> Result<(), EngineError> {
    let carpeta = destino.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let nombre = destino.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "salida".into());
    let tmp: PathBuf = carpeta.join(format!(".{nombre}.ncs-pdf-{}.tmp", std::process::id()));
    let resultado = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, destino)
    })();
    resultado.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        EngineError::Escritura(e.to_string())
    })
}
