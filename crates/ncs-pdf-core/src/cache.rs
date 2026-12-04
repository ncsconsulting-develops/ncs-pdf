// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Caché de páginas dibujadas, acotada por bytes (no por cantidad de entradas).

use crate::{DocId, RenderedPage};
use lru::LruCache;
use std::sync::Arc;

/// Tope de memoria de la caché de páginas (se suma al store de MuPDF, de 256 MB, y a la caché del WebView).
pub const CACHE_MAX_BYTES: usize = 128 * 1024 * 1024;

/// (documento, página, escala × 100 redondeada).
pub(crate) type Clave = (DocId, u32, u32);

pub(crate) fn clave(id: DocId, pagina: u32, escala: f32) -> Clave {
    (id, pagina, (escala * 100.0).round() as u32)
}

/// Memoria que ocupa una página guardada: la reservada por el PNG (puede ser más que su largo).
fn peso(p: &RenderedPage) -> usize {
    p.png.capacity()
}

pub(crate) struct Cache {
    lru: LruCache<Clave, Arc<RenderedPage>>,
    max_bytes: usize,
    usados: usize,
}

impl Cache {
    pub(crate) fn new(max_bytes: usize) -> Cache {
        Cache { lru: LruCache::unbounded(), max_bytes, usados: 0 }
    }

    pub(crate) fn get(&mut self, k: &Clave) -> Option<Arc<RenderedPage>> {
        self.lru.get(k).cloned()
    }

    pub(crate) fn put(&mut self, k: Clave, v: Arc<RenderedPage>) {
        let tam = peso(&v);
        if tam > self.max_bytes {
            return;
        }
        if let Some(viejo) = self.lru.put(k, v) {
            self.usados -= peso(&viejo);
        }
        self.usados += tam;
        while self.usados > self.max_bytes {
            match self.lru.pop_lru() {
                Some((_, salio)) => self.usados -= peso(&salio),
                None => break,
            }
        }
    }

    pub(crate) fn quitar_doc(&mut self, id: DocId) {
        let claves: Vec<Clave> = self.lru.iter().filter(|(k, _)| k.0 == id).map(|(k, _)| *k).collect();
        for k in claves {
            if let Some(v) = self.lru.pop(&k) {
                self.usados -= peso(&v);
            }
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn bytes_usados(&self) -> usize {
        self.usados
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pagina(bytes: usize) -> Arc<RenderedPage> {
        Arc::new(RenderedPage { width: 1, height: 1, png: vec![0; bytes] })
    }

    #[test]
    fn cache_is_bounded() {
        let mut c = Cache::new(10_000);
        for i in 0..5 {
            c.put(clave(DocId(1), i, 1.0), pagina(4_000));
        }
        assert!(c.bytes_usados() <= 10_000);
        assert!(c.get(&clave(DocId(1), 0, 1.0)).is_none(), "la más vieja debió salir");
        assert!(c.get(&clave(DocId(1), 4, 1.0)).is_some());
    }

    #[test]
    fn quitar_doc_libera_sus_paginas() {
        let mut c = Cache::new(100_000);
        c.put(clave(DocId(1), 0, 1.0), pagina(1_000));
        c.put(clave(DocId(2), 0, 1.0), pagina(1_000));
        c.quitar_doc(DocId(1));
        assert_eq!(c.bytes_usados(), 1_000);
        assert!(c.get(&clave(DocId(2), 0, 1.0)).is_some());
    }

    #[test]
    fn cuenta_la_memoria_reservada_no_el_largo() {
        let mut c = Cache::new(100_000);
        let mut png = Vec::with_capacity(4_000);
        png.extend_from_slice(&[0; 1_000]);
        c.put(clave(DocId(1), 0, 1.0), Arc::new(RenderedPage { width: 1, height: 1, png }));
        assert_eq!(c.bytes_usados(), 4_000);
        c.quitar_doc(DocId(1));
        assert_eq!(c.bytes_usados(), 0);
    }

    #[test]
    fn tope_de_128_mb() {
        // Con 256 MB, recorrer un PDF de 500 páginas llegaba a ~920 MB de RSS solo en el motor.
        assert_eq!(CACHE_MAX_BYTES, 128 * 1024 * 1024);
    }

    #[test]
    fn pagina_mas_grande_que_el_tope_no_se_guarda() {
        let mut c = Cache::new(500);
        c.put(clave(DocId(1), 0, 1.0), pagina(1_000));
        assert_eq!(c.bytes_usados(), 0);
    }
}
