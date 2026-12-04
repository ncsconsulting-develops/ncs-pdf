// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

mod common;

use common::*;
use ncs_pdf_core::{Engine, LugarFirma, TipoLugar};

fn lugares(bytes: &[u8]) -> Vec<LugarFirma> {
    let (_d, ruta) = escribir_tmp("x.pdf", bytes);
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    m.lugares_firma(id).unwrap()
}

/// Lugares cuyo rect contiene el punto (x, y) en coordenadas de vista.
fn en<'a>(ls: &'a [LugarFirma], x: f32, y: f32) -> Vec<&'a LugarFirma> {
    ls.iter().filter(|l| l.rect.x0 <= x && x <= l.rect.x1 && l.rect.y0 <= y && y <= l.rect.y1).collect()
}

#[test]
fn detecta_linea_sobre_firma_y_rut() {
    let ls = lugares(&pdf_para_firmar());
    // Los guiones están en y = 842 − 642 = 200 (vista), desde x = 72, ~147 pt de ancho.
    let l: Vec<_> = ls.iter().filter(|l| l.tipo == TipoLugar::Linea && (l.rect.x0 - 72.0).abs() < 3.0).collect();
    assert_eq!(l.len(), 1, "{ls:#?}");
    assert!((l[0].rect.y1 - 200.0).abs() < 4.0, "{:?}", l[0].rect);
    assert!((l[0].rect.x1 - l[0].rect.x0 - 146.8).abs() < 3.0, "{:?}", l[0].rect);
    assert!(l[0].rect.y1 - l[0].rect.y0 >= 30.0);
    assert_eq!(l[0].etiqueta, "Firma del trabajador");
}

#[test]
fn detecta_etiqueta_con_guiones_en_la_misma_linea() {
    let ls = lugares(&pdf_para_firmar());
    let l: Vec<_> = ls.iter().filter(|l| l.rect.x0 > 300.0 && (l.rect.y1 - 200.0).abs() < 5.0).collect();
    assert_eq!(l.len(), 1, "{ls:#?}");
    assert_eq!(l[0].tipo, TipoLugar::Linea);
    // Sobre los guiones, no sobre la palabra «Firma:» (que termina cerca de x = 366).
    assert!(l[0].rect.x0 > 360.0, "{:?}", l[0].rect);
}

#[test]
fn detecta_pp() {
    let ls = lugares(&pdf_para_firmar());
    let pp: Vec<_> = ls.iter().filter(|l| l.tipo == TipoLugar::Texto).collect();
    assert_eq!(pp.len(), 1, "{ls:#?}");
    // Encima de «p.p.», que está en y = 842 − 400 = 442.
    assert!(pp[0].rect.y1 < 442.0 && pp[0].rect.y1 > 420.0, "{:?}", pp[0].rect);
    assert!(pp[0].etiqueta.starts_with("p.p."));
}

#[test]
fn no_detecta_parrafos_ni_lineas_sin_identificar() {
    let ls = lugares(&pdf_para_firmar());
    // Párrafo en y = 542; «Observaciones: ____» en y = 642.
    assert!(en(&ls, 150.0, 538.0).is_empty(), "{ls:#?}");
    assert!(ls.iter().all(|l| l.rect.y1 < 600.0), "{ls:#?}");
    assert_eq!(ls.len(), 3, "{ls:#?}");
}

#[test]
fn sin_repetidos() {
    let ls = lugares(&pdf_para_firmar());
    for (i, a) in ls.iter().enumerate() {
        for b in &ls[i + 1..] {
            let cruzan = a.rect.x0 < b.rect.x1 && b.rect.x0 < a.rect.x1 && a.rect.y0 < b.rect.y1 && b.rect.y0 < a.rect.y1;
            assert!(!cruzan, "{a:?} y {b:?}");
        }
    }
}

#[test]
fn detecta_campo_vacio_no_firmado() {
    let ls = lugares(&pdf_con_campos_de_firma(""));
    let campos: Vec<_> = ls.iter().filter(|l| l.tipo == TipoLugar::Campo).collect();
    assert_eq!(campos.len(), 1, "{ls:#?}");
    let r = campos[0].rect;
    assert!((r.x0 - 300.0).abs() < 0.5 && (r.x1 - 500.0).abs() < 0.5, "{r:?}");
    assert!((r.y0 - (842.0 - 150.0)).abs() < 0.5 && (r.y1 - (842.0 - 100.0)).abs() < 0.5, "{r:?}");
    assert_eq!(campos[0].etiqueta, "Firma cliente");
}

#[test]
fn lugares_en_pagina_rotada() {
    let ls = lugares(&pdf_con_campos_de_firma("/Rotate 90"));
    let campos: Vec<_> = ls.iter().filter(|l| l.tipo == TipoLugar::Campo).collect();
    assert_eq!(campos.len(), 1);
    let r = campos[0].rect;
    // La página vista mide 842 × 595: el campo (50 × 200 en PDF) queda de 50 de ancho y 200 de alto.
    assert!(r.x0 >= 0.0 && r.x1 <= 842.0 && r.y0 >= 0.0 && r.y1 <= 595.0, "{r:?}");
    assert!((r.x1 - r.x0 - 50.0).abs() < 0.5 && (r.y1 - r.y0 - 200.0).abs() < 0.5, "{r:?}");
}

#[test]
fn firmas_digitales_en_info() {
    for (bytes, esperado) in [(pdf_con_campos_de_firma(""), true), (pdf_con_campo_firma(), false), (pdf_para_firmar(), false)] {
        let (_d, ruta) = escribir_tmp("x.pdf", &bytes);
        let m = Engine::start();
        let id = m.open(&ruta).unwrap().id;
        assert_eq!(m.info(id).unwrap().firmas_digitales, esperado);
    }
}

#[test]
fn dos_lineas_en_la_misma_altura() {
    // Empleador y trabajador lado a lado: dos líneas en la misma línea de texto, cada una con su nombre debajo.
    let c = "BT /F1 12 Tf 72 300 Td (__________________) Tj 258 0 Td (__________________) Tj ET \
             BT /F1 10 Tf 72 286 Td (Juan P\\351rez Soto) Tj 258 0 Td (RUT 76.543.210-K) Tj ET";
    let ls = lugares(&pdf_una_pagina(c, "", "", &[]));
    let lineas: Vec<_> = ls.iter().filter(|l| l.tipo == TipoLugar::Linea).collect();
    assert_eq!(lineas.len(), 2, "{ls:#?}");
    assert!((lineas[0].rect.x0 - 72.0).abs() < 2.0 && (lineas[1].rect.x0 - 330.0).abs() < 2.0, "{lineas:#?}");
}

#[test]
fn campos_de_datos_no_son_lugares_de_firma() {
    // Un formulario con «Nombre: ___», «RUT: ___» y «Dirección: ___» apilados: ninguno es un lugar de firma.
    // «Firma: ____ Fecha: ____» en una sola línea: el lugar va en los guiones de la firma, no en los de la fecha.
    let c = "BT /F1 12 Tf 72 700 Td (Direccion: ____________________) Tj ET \
             BT /F1 12 Tf 72 680 Td (Nombre: ______________________) Tj ET \
             BT /F1 12 Tf 72 660 Td (RUT: _________________________) Tj ET \
             BT /F1 12 Tf 72 500 Td (Firma: __________ Fecha: ____________________) Tj ET";
    let ls = lugares(&pdf_una_pagina(c, "", "", &[]));
    assert_eq!(ls.len(), 1, "{ls:#?}");
    // La racha de la firma empieza cerca de x = 72 + ancho(«Firma: ») ≈ 108 y termina antes de «Fecha».
    assert!(ls[0].rect.x0 < 130.0, "{:?}", ls[0].rect);
}

#[test]
fn lugares_por_rango_de_paginas() {
    // Tres hojas: la 1 y la 3 con lugares; la 2 sin nada. Pedir un rango devuelve solo esas páginas,
    // igual que la detección completa (la caché por página no cambia el resultado).
    let bytes = pdf_varias_paginas(&[CONTENIDO_CONTRATO, "BT /F1 12 Tf 72 700 Td (nada) Tj ET", CONTENIDO_CONTRATO]);
    let (_d, ruta) = escribir_tmp("x.pdf", &bytes);
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    let tercera = m.lugares_firma_paginas(id, 2, 3).unwrap();
    assert_eq!(tercera.len(), 3, "{tercera:#?}");
    assert!(tercera.iter().all(|l| l.pagina == 2));
    assert!(m.lugares_firma_paginas(id, 1, 2).unwrap().is_empty());
    assert!(m.lugares_firma_paginas(id, 7, 9).unwrap().is_empty(), "fuera de rango: vacío, sin error");
    let todos = m.lugares_firma(id).unwrap();
    assert_eq!(todos.len(), 6);
    let de_tercera: Vec<_> = todos.iter().filter(|l| l.pagina == 2).map(|l| l.rect).collect();
    assert_eq!(de_tercera, tercera.iter().map(|l| l.rect).collect::<Vec<_>>());
    let primera = m.lugares_firma_paginas(id, 0, 1).unwrap();
    assert_eq!(primera.iter().map(|l| l.rect).collect::<Vec<_>>(), todos.iter().filter(|l| l.pagina == 0).map(|l| l.rect).collect::<Vec<_>>());
}
