// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

mod common;

use common::*;
use ncs_pdf_core::{DocId, Engine, EngineError, PaginaRef};
use std::path::Path;

fn r(doc: DocId, page: u32, rotacion: i32) -> PaginaRef {
    PaginaRef { doc, page, rotacion }
}

/// Abre `ruta` con un motor nuevo y devuelve, por palabra, la página donde aparece (o `None`).
fn donde(ruta: &Path, palabras: &[&str]) -> (u32, Vec<Option<u32>>) {
    let m = Engine::start();
    let a = m.open(ruta).unwrap();
    assert!(!a.locked);
    let n = m.info(a.id).unwrap().page_count;
    let pos = palabras.iter().map(|p| m.search(a.id, p).unwrap().first().map(|h| h.page)).collect();
    (n, pos)
}

fn abrir(m: &Engine, ruta: &Path) -> DocId {
    m.open(ruta).unwrap().id
}

#[test]
fn componer_reordena_y_borra() {
    let (d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["uno", "dos", "tres"]));
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    let salida = d.path().join("salida.pdf");
    m.componer(vec![r(id, 2, 0), r(id, 0, 0)], salida.clone()).unwrap();
    let (n, pos) = donde(&salida, &["tres", "uno", "dos"]);
    assert_eq!(n, 2);
    assert_eq!(pos, vec![Some(0), Some(1), None]);
}

#[test]
fn componer_junta_dos_documentos() {
    let (d, ra) = escribir_tmp("a.pdf", &pdf_con_texto(&["alfa", "beta"]));
    let rb = d.path().join("b.pdf");
    std::fs::write(&rb, pdf_con_texto(&["gamma"])).unwrap();
    let m = Engine::start();
    let (a, b) = (abrir(&m, &ra), abrir(&m, &rb));
    let salida = d.path().join("junto.pdf");
    m.componer(vec![r(a, 0, 0), r(b, 0, 0), r(a, 1, 0)], salida.clone()).unwrap();
    let (n, pos) = donde(&salida, &["alfa", "gamma", "beta"]);
    assert_eq!(n, 3);
    assert_eq!(pos, vec![Some(0), Some(1), Some(2)]);
}

fn rotacion_final(original: i32, extra: i32) -> (i32, f32, f32) {
    let (d, ruta) = escribir_tmp("rot.pdf", &pdf_rotado(original));
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    let salida = d.path().join("salida.pdf");
    m.componer(vec![r(id, 0, extra)], salida.clone()).unwrap();
    let m2 = Engine::start();
    let id2 = abrir(&m2, &salida);
    let p = m2.info(id2).unwrap().pages[0];
    (p.rotacion, p.width, p.height)
}

#[test]
fn rotacion_se_suma_a_la_original() {
    let (rot, w, h) = rotacion_final(90, 90);
    assert_eq!(rot, 180);
    assert!((w - 595.0).abs() < 0.5 && (h - 842.0).abs() < 0.5, "{w}×{h}");
    assert_eq!(rotacion_final(90, -90).0, 0);
    assert_eq!(rotacion_final(180, 270).0, 90);
}

#[test]
fn info_informa_rotacion_original() {
    let (_d, ruta) = escribir_tmp("rot.pdf", &pdf_rotado(270));
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    assert_eq!(m.info(id).unwrap().pages[0].rotacion, 270);
}

#[test]
fn componer_sobre_el_original() {
    let (_d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["uno", "dos"]));
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    m.componer(vec![r(id, 1, 0)], ruta.clone()).unwrap();
    let (n, pos) = donde(&ruta, &["dos"]);
    assert_eq!((n, pos), (1, vec![Some(0)]));
    assert!(m.render(id, 1, 1.0).is_ok(), "el documento abierto sigue intacto en memoria");
}

#[test]
fn escritura_fallida_no_deja_rastro() {
    let (d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["uno"]));
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    let res = m.componer(vec![r(id, 0, 0)], d.path().join("no-existe").join("x.pdf"));
    assert!(matches!(res, Err(EngineError::Escritura(_))), "{res:?}");

    let solo_lectura = d.path().join("solo-lectura");
    std::fs::create_dir(&solo_lectura).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&solo_lectura, std::fs::Permissions::from_mode(0o555)).unwrap();
    let res = m.componer(vec![r(id, 0, 0)], solo_lectura.join("x.pdf"));
    let vacia = std::fs::read_dir(&solo_lectura).unwrap().count() == 0;
    std::fs::set_permissions(&solo_lectura, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(res, Err(EngineError::Escritura(_))), "{res:?}");
    assert!(vacia, "no deben quedar temporales");
}

#[test]
fn escritura_fallida_no_toca_el_destino_existente() {
    // El destino existe pero es una carpeta: rename falla y la carpeta queda como estaba, sin temporales al lado.
    let (d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["uno"]));
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    let destino = d.path().join("destino.pdf");
    std::fs::create_dir(&destino).unwrap();
    std::fs::write(destino.join("dentro.txt"), b"x").unwrap();
    let res = m.componer(vec![r(id, 0, 0)], destino.clone());
    assert!(matches!(res, Err(EngineError::Escritura(_))), "{res:?}");
    assert!(destino.join("dentro.txt").exists());
    let nombres: Vec<_> = std::fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(nombres.len(), 2, "{nombres:?}");
}

#[test]
fn componer_vacio_es_error() {
    let d = tempfile::tempdir().unwrap();
    let m = Engine::start();
    let res = m.componer(vec![], d.path().join("x.pdf"));
    assert!(matches!(res, Err(EngineError::SinPaginas)), "{res:?}");
}

#[test]
fn componer_con_doc_cerrado() {
    let d = tempfile::tempdir().unwrap();
    let m = Engine::start();
    let destino = d.path().join("x.pdf");
    let res = m.componer(vec![r(DocId(999), 0, 0)], destino.clone());
    assert!(matches!(res, Err(EngineError::NoSuchDoc)), "{res:?}");
    assert!(!destino.exists());
}

#[test]
fn componer_pagina_fuera_de_rango() {
    let (d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["uno", "dos"]));
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    let res = m.componer(vec![r(id, 9, 0)], d.path().join("x.pdf"));
    assert!(matches!(res, Err(EngineError::PageOutOfRange { page: 9, count: 2 })), "{res:?}");
}

#[test]
fn componer_desde_cifrado_sale_sin_contrasena() {
    let (d, ruta) = escribir_tmp("c.pdf", &pdf_cifrado("secreto", "user"));
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    assert!(m.unlock(id, "user").unwrap());
    let salida = d.path().join("salida.pdf");
    m.componer(vec![r(id, 0, 0)], salida.clone()).unwrap();
    let (n, pos) = donde(&salida, &["secreto"]);
    assert_eq!((n, pos), (1, vec![Some(0)]));
}

#[test]
fn componer_bloqueado_es_error() {
    let (d, ruta) = escribir_tmp("c.pdf", &pdf_cifrado("secreto", "user"));
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    let res = m.componer(vec![r(id, 0, 0)], d.path().join("x.pdf"));
    assert!(matches!(res, Err(EngineError::Locked)), "{res:?}");
}

#[test]
fn detecta_campos_de_firma() {
    let (d, ruta) = escribir_tmp("f.pdf", &pdf_con_campo_firma());
    let otra = d.path().join("t.pdf");
    std::fs::write(&otra, pdf_con_texto(&["x"])).unwrap();
    let m = Engine::start();
    let (f, t) = (abrir(&m, &ruta), abrir(&m, &otra));
    assert!(m.info(f).unwrap().firmado);
    assert!(!m.info(t).unwrap().firmado);
}

#[test]
fn ruta_con_acentos_y_espacios() {
    let (d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["uno"]));
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    let carpeta = d.path().join("Contratos firmados");
    std::fs::create_dir(&carpeta).unwrap();
    let salida = carpeta.join("contraseña ñ.pdf");
    m.componer(vec![r(id, 0, 0)], salida.clone()).unwrap();
    assert_eq!(donde(&salida, &["uno"]).0, 1);
}

#[test]
#[ignore]
fn perf_juntar_1000_paginas() {
    let textos: Vec<String> = (0..500).map(|i| format!("p{i}")).collect();
    let refs: Vec<&str> = textos.iter().map(String::as_str).collect();
    let (d, ra) = escribir_tmp("a.pdf", &pdf_con_texto(&refs));
    let rb = d.path().join("b.pdf");
    std::fs::write(&rb, pdf_con_texto(&refs)).unwrap();
    let m = Engine::start();
    let (a, b) = (abrir(&m, &ra), abrir(&m, &rb));
    let mut receta: Vec<PaginaRef> = (0..500).map(|i| r(a, i, 0)).collect();
    receta.extend((0..500).map(|i| r(b, i, 90)));
    let t = std::time::Instant::now();
    m.componer(receta, d.path().join("mil.pdf")).unwrap();
    let ms = t.elapsed().as_millis();
    println!("juntar 1000 páginas: {ms} ms");
    assert!(ms < 5000);
}

/// Muestras para revisar con otro lector (Vista Previa, Adobe): `NCS_PDF_ORIGEN=<pdf> NCS_PDF_SALIDA=<carpeta>
/// cargo test -p ncs-pdf-core --test componer muestras -- --ignored`.
#[test]
#[ignore]
fn muestras_para_verificar_a_mano() {
    let origen = std::env::var("NCS_PDF_ORIGEN").expect("NCS_PDF_ORIGEN");
    let salida = std::path::PathBuf::from(std::env::var("NCS_PDF_SALIDA").expect("NCS_PDF_SALIDA"));
    let m = Engine::start();
    let id = abrir(&m, Path::new(&origen));
    let n = m.info(id).unwrap().page_count;
    let otro = abrir(&m, Path::new(&origen));
    let mut junto: Vec<PaginaRef> = (0..n).map(|i| r(id, i, 0)).collect();
    junto.extend((0..n).map(|i| r(otro, i, 0)));
    m.componer(junto, salida.join("juntado.pdf")).unwrap();
    m.componer(vec![r(id, 0, 90), r(id, 1, 180), r(id, 2, -90)], salida.join("rotado.pdf")).unwrap();
    m.componer((0..10.min(n)).rev().map(|i| r(id, i, 0)).collect(), salida.join("diez-al-reves.pdf")).unwrap();
}

#[test]
fn componer_no_duplica_recursos_compartidos() {
    // 20 páginas que comparten un recurso de ~200 KB: la copia no debe repetirlo por página.
    let bytes = pdf_con_recurso_compartido(20, 200);
    let (d, ruta) = escribir_tmp("compartido.pdf", &bytes);
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    let salida = d.path().join("salida.pdf");
    m.componer((0..20).rev().map(|i| r(id, i, 0)).collect(), salida.clone()).unwrap();
    let tam = std::fs::metadata(&salida).unwrap().len();
    assert!(tam < 2 * bytes.len() as u64, "salida {tam} bytes vs original {}", bytes.len());
    // Y juntar el mismo documento abierto dos veces tampoco multiplica por página.
    let otro = abrir(&m, &ruta);
    let junto = d.path().join("junto.pdf");
    let mut receta: Vec<PaginaRef> = (0..20).map(|i| r(id, i, 0)).collect();
    receta.extend((0..20).map(|i| r(otro, i, 90)));
    m.componer(receta, junto.clone()).unwrap();
    let tam = std::fs::metadata(&junto).unwrap().len();
    assert!(tam < 3 * bytes.len() as u64, "junto {tam} bytes vs original {}", bytes.len());
    let (n, pos) = donde(&junto, &["p0", "p19"]);
    assert_eq!(n, 40);
    assert_eq!(pos, vec![Some(0), Some(19)]);
}

#[test]
fn detecta_anotaciones() {
    let (d, ruta) = escribir_tmp("n.pdf", &pdf_con_anotacion());
    let otra = d.path().join("t.pdf");
    std::fs::write(&otra, pdf_con_texto(&["x"])).unwrap();
    let m = Engine::start();
    let (a, t) = (abrir(&m, &ruta), abrir(&m, &otra));
    assert!(m.info(a).unwrap().anotaciones);
    assert!(!m.info(t).unwrap().anotaciones);
}

#[test]
fn guardar_copia_es_identica_y_atomica() {
    let original = pdf_con_anotacion();
    let (d, ruta) = escribir_tmp("n.pdf", &original);
    let m = Engine::start();
    let id = abrir(&m, &ruta);
    let copia = d.path().join("copia.pdf");
    m.guardar_copia(id, copia.clone()).unwrap();
    assert_eq!(std::fs::read(&copia).unwrap(), original, "copia byte a byte: conserva anotaciones, formularios y firmas");
    let res = m.guardar_copia(id, d.path().join("no-existe").join("x.pdf"));
    assert!(matches!(res, Err(EngineError::Escritura(_))), "{res:?}");
    assert!(matches!(m.guardar_copia(DocId(999), copia), Err(EngineError::NoSuchDoc)));
}
