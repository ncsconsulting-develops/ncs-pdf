// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

mod common;

use common::*;
use ncs_pdf_core::Engine;

fn abrir(bytes: &[u8]) -> (tempfile::TempDir, Engine, ncs_pdf_core::DocId) {
    let (d, ruta) = escribir_tmp("b.pdf", bytes);
    let motor = Engine::start();
    let id = motor.open(&ruta).unwrap().id;
    (d, motor, id)
}

#[test]
fn search_finds_page_and_rect() {
    let (_d, m, id) = abrir(&pdf_con_texto(&["alfa", "beta firma", "gamma"]));
    let hits = m.search(id, "firma").unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].page, 1);
    assert!(!hits[0].rects.is_empty());
    let r = &hits[0].rects[0];
    assert!(r.x1 > r.x0 && r.y1 > r.y0);
    // Origen arriba-izquierda: el texto está a 72 pt de la base de una página de 842 → y ≈ 100–130.
    assert!(r.y0 > 80.0 && r.y1 < 140.0, "{r:?}");
}

#[test]
fn search_accents_and_case() {
    let (_d, m, id) = abrir(&pdf_con_texto(&["Contraseña del contrato", "FIRMA"]));
    let h = m.search(id, "contraseña").unwrap();
    assert_eq!(h.iter().map(|h| h.page).collect::<Vec<_>>(), vec![0]);
    let h = m.search(id, "CONTRASEÑA").unwrap();
    assert_eq!(h.iter().map(|h| h.page).collect::<Vec<_>>(), vec![0]);
    let h = m.search(id, "firma").unwrap();
    assert_eq!(h.iter().map(|h| h.page).collect::<Vec<_>>(), vec![1]);
}

#[test]
fn search_empty_query_is_empty() {
    let (_d, m, id) = abrir(&pdf_con_texto(&["algo"]));
    assert!(m.search(id, "").unwrap().is_empty());
    assert!(m.search(id, "   ").unwrap().is_empty());
}

#[test]
fn outline_tree() {
    let (_d, m, id) = abrir(&pdf_con_indice());
    let o = m.outline(id).unwrap();
    assert_eq!(o.len(), 2);
    assert_eq!((o[0].title.as_str(), o[0].page), ("Uno", Some(0)));
    assert_eq!((o[1].title.as_str(), o[1].page), ("Dos", Some(1)));
    assert_eq!(o[1].children.len(), 1);
    assert_eq!((o[1].children[0].title.as_str(), o[1].children[0].page), ("Dos.a", Some(1)));
}

#[test]
fn outline_none_is_empty() {
    let (_d, m, id) = abrir(&pdf_con_texto(&["a"]));
    assert!(m.outline(id).unwrap().is_empty());
}
