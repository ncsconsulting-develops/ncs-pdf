// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

mod common;

use common::*;
use ncs_pdf_core::{Engine, EngineError};

#[test]
fn open_reports_pages_and_sizes() {
    let (_d, ruta) = escribir_tmp("tres.pdf", &pdf_con_texto(&["a", "b", "c"]));
    let motor = Engine::start();
    let abierto = motor.open(&ruta).unwrap();
    assert!(!abierto.locked);
    let info = motor.info(abierto.id).unwrap();
    assert_eq!(info.page_count, 3);
    assert_eq!(info.pages.len(), 3);
    assert!((info.pages[0].width - 595.0).abs() < 0.5);
    assert!((info.pages[0].height - 842.0).abs() < 0.5);
    assert_eq!(info.path, ruta);
}

#[test]
fn open_missing_is_not_found() {
    let motor = Engine::start();
    let r = motor.open(std::path::Path::new("/no/existe/nada.pdf"));
    assert!(matches!(r, Err(EngineError::NotFound)), "{r:?}");
}

#[test]
fn open_not_a_pdf() {
    let (_d, ruta) = escribir_tmp("texto.pdf", b"hola, esto no es un PDF");
    let motor = Engine::start();
    let r = motor.open(&ruta);
    assert!(matches!(r, Err(EngineError::NotAPdf) | Err(EngineError::Corrupt(_))), "{r:?}");
}

#[test]
fn open_truncated_is_corrupt() {
    let completo = pdf_con_texto(&["uno", "dos", "tres", "cuatro"]);
    let (_d, ruta) = escribir_tmp("cortado.pdf", &completo[..completo.len() * 4 / 10]);
    let motor = Engine::start();
    match motor.open(&ruta) {
        Err(EngineError::Corrupt(_)) | Err(EngineError::NotAPdf) => {}
        Ok(a) => assert!(motor.info(a.id).unwrap().page_count >= 1),
        Err(e) => panic!("error inesperado: {e:?}"),
    }
    // El motor sigue respondiendo.
    let (_d2, otra) = escribir_tmp("bien.pdf", &pdf_con_texto(&["ok"]));
    assert!(motor.open(&otra).is_ok());
}

#[test]
fn unlock_wrong_then_right() {
    let (_d, ruta) = escribir_tmp("cifrado.pdf", &pdf_cifrado("secreto", "clave1"));
    let motor = Engine::start();
    let a = motor.open(&ruta).unwrap();
    assert!(a.locked);
    assert!(matches!(motor.info(a.id), Err(EngineError::Locked)));
    assert!(!motor.unlock(a.id, "mala").unwrap());
    assert!(motor.unlock(a.id, "clave1").unwrap());
    assert_eq!(motor.info(a.id).unwrap().page_count, 1);
}

#[test]
fn render_after_file_deleted() {
    let (_d, ruta) = escribir_tmp("borrar.pdf", &pdf_con_texto(&["a", "b"]));
    let motor = Engine::start();
    let a = motor.open(&ruta).unwrap();
    std::fs::remove_file(&ruta).unwrap();
    assert_eq!(motor.info(a.id).unwrap().page_count, 2);
    assert!(motor.render(a.id, 1, 1.0).is_ok());
}

#[test]
fn open_path_with_accents_and_spaces() {
    let (_d, ruta) = escribir_tmp("NCS CONSULTING/contraseña firmada.pdf", &pdf_con_texto(&["hola"]));
    let motor = Engine::start();
    assert!(motor.open(&ruta).is_ok());
}

#[test]
fn close_then_info_is_no_such_doc() {
    let (_d, ruta) = escribir_tmp("x.pdf", &pdf_con_texto(&["a"]));
    let motor = Engine::start();
    let a = motor.open(&ruta).unwrap();
    motor.close(a.id);
    assert!(matches!(motor.info(a.id), Err(EngineError::NoSuchDoc)));
}

#[test]
fn engine_is_send_sync() {
    fn f<T: Send + Sync + Clone>() {}
    f::<Engine>();
}

#[test]
fn bytes_returns_original() {
    let original = pdf_con_texto(&["imprimir"]);
    let (_d, ruta) = escribir_tmp("i.pdf", &original);
    let motor = Engine::start();
    let a = motor.open(&ruta).unwrap();
    std::fs::remove_file(&ruta).unwrap();
    assert_eq!(*motor.bytes(a.id).unwrap(), original);
    assert!(matches!(motor.bytes(ncs_pdf_core::DocId(999)), Err(EngineError::NoSuchDoc)));
}
