// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Arma un PDF nuevo a partir de una receta de páginas y lo escribe de forma atómica.
//! Los documentos de origen solo se leen: nunca cambian en memoria.

use crate::engine::Estado;
use crate::{EngineError, PaginaRef};
use crate::DocId;
use mupdf::pdf::{PdfDocument, PdfGraftMap};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Lo que se copia de cada página (como `pdf_graft_page` de MuPDF). Sin `/Annots`: los enlaces y anotaciones
/// apuntan a la página y al árbol del original; se pierden en la copia (decisión de la etapa 2).
const CLAVES_PAGINA: &[&str] = &["Contents", "Resources", "MediaBox", "CropBox", "BleedBox", "TrimBox", "ArtBox", "UserUnit"];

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
    // Un mapa de copia por documento de origen: los recursos compartidos (fuentes, imágenes) se copian una
    // sola vez aunque los usen muchas páginas. Copiar página por página con mapas nuevos los repetiría.
    let mut mapas: HashMap<DocId, PdfGraftMap> = HashMap::new();
    for p in paginas {
        let doc = estado.doc(p.doc)?;
        let rot = (doc.rotacion_original(p.page) + p.rotacion).rem_euclid(360) / 90 * 90;
        let mapa = match mapas.entry(p.doc) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => e.insert(nuevo.new_graft_map()?),
        };
        let origen = doc.pdf.find_page(p.page as i32)?;
        let mut pagina = nuevo.new_dict()?;
        pagina.dict_put("Type", nuevo.new_name("Page")?)?;
        for clave in CLAVES_PAGINA {
            if let Some(valor) = origen.get_dict_inheritable(*clave)? {
                if !valor.is_null()? {
                    pagina.dict_put(*clave, mapa.graft_object(&valor)?)?;
                }
            }
        }
        pagina.dict_put("Rotate", nuevo.new_int(rot)?)?;
        let referencia = nuevo.add_object(&pagina)?;
        let al_final = nuevo.page_count()?;
        nuevo.insert_page(al_final, &referencia)?;
    }
    let mut bytes = Vec::new();
    nuevo.write_to(&mut bytes)?;
    escribir_atomico(destino, &bytes)
}

/// Escribe en un temporal de la misma carpeta y lo renombra sobre `destino`. Si algo falla, borra el temporal
/// y el destino queda como estaba.
pub(crate) fn escribir_atomico(destino: &Path, bytes: &[u8]) -> Result<(), EngineError> {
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
