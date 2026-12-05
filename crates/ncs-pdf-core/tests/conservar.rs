// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Organizar conserva anotaciones, formularios, enlaces e índice, y no deja restos de las páginas quitadas.

mod common;

use common::*;
use mupdf::pdf::{PdfDocument, PdfObject};
use mupdf::Document;
use ncs_pdf_core::{DocId, Engine, PaginaRef};
use std::path::Path;

fn r(doc: DocId, page: u32) -> PaginaRef {
    PaginaRef { doc, page, rotacion: 0 }
}

fn contiene(bytes: &[u8], texto: &str) -> bool {
    bytes.windows(texto.len()).any(|w| w == texto.as_bytes())
}

/// Nombres (`/T`) de los campos del formulario, en orden.
fn campos(pdf: &PdfDocument) -> Vec<String> {
    let Some(form) = pdf.catalog().unwrap().get_dict("AcroForm").unwrap() else { return vec![] };
    let Some(fields) = form.get_dict("Fields").unwrap() else { return vec![] };
    (0..fields.len().unwrap() as i32)
        .map(|i| fields.get_array(i).unwrap().unwrap().get_dict("T").unwrap().unwrap().as_string().unwrap())
        .collect()
}

fn annots(pdf: &PdfDocument, pagina: i32) -> Vec<PdfObject> {
    let p = pdf.find_page(pagina).unwrap();
    match p.get_dict("Annots").unwrap() {
        Some(a) => (0..a.len().unwrap() as i32).map(|i| a.get_array(i).unwrap().unwrap()).collect(),
        None => vec![],
    }
}

/// Índice como (título, página) en preorden.
fn indice(ruta: &Path) -> Vec<(String, Option<u32>)> {
    let doc = Document::open(ruta.to_str().unwrap()).unwrap();
    fn plano(o: &[mupdf::Outline], v: &mut Vec<(String, Option<u32>)>) {
        for x in o {
            v.push((x.title.clone(), x.dest.map(|d| d.loc.page_number)));
            plano(&x.down, v);
        }
    }
    let mut v = vec![];
    plano(&doc.outlines().unwrap(), &mut v);
    v
}

/// Páginas de destino de los enlaces internos de una página.
fn destinos_de_enlaces(ruta: &Path, pagina: i32) -> Vec<u32> {
    let doc = Document::open(ruta.to_str().unwrap()).unwrap();
    let mut v: Vec<u32> =
        doc.load_page(pagina).unwrap().links().unwrap().filter_map(|l| l.dest.map(|d| d.loc.page_number)).collect();
    v.sort();
    v
}

#[test]
fn extraer_conserva_anotaciones_y_formulario_de_la_pagina() {
    let (d, ruta) = escribir_tmp("completo.pdf", &pdf_completo());
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    let salida = d.path().join("p1.pdf");
    m.componer(vec![r(id, 0)], salida.clone()).unwrap();
    let pdf = PdfDocument::open(salida.to_str().unwrap()).unwrap();
    assert_eq!(pdf.page_count().unwrap(), 1);
    assert_eq!(campos(&pdf), vec!["campo1"]);
    // Quedan la nota y el campo; los dos enlaces apuntaban a páginas que no están.
    let a = annots(&pdf, 0);
    let tipos: Vec<String> =
        a.iter().map(|x| String::from_utf8(x.get_dict("Subtype").unwrap().unwrap().as_name().unwrap()).unwrap()).collect();
    assert_eq!(tipos, vec!["Text", "Widget"]);
    assert_eq!(indice(&salida), vec![("Cap1".to_string(), Some(0))]);
}

#[test]
fn extraer_no_deja_restos_de_las_paginas_quitadas() {
    let (d, ruta) = escribir_tmp("completo.pdf", &pdf_completo());
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    let salida = d.path().join("p1.pdf");
    m.componer(vec![r(id, 0)], salida.clone()).unwrap();
    let bytes = std::fs::read(&salida).unwrap();
    assert!(contiene(&bytes, "nota-uno") && contiene(&bytes, "valor-uno"), "lo de la página 1 está");
    for resto in ["dos-secreto", "secreto-campo", "(tres)"] {
        assert!(!contiene(&bytes, resto), "quedó «{resto}» de una página quitada");
    }
    let pdf = PdfDocument::open(salida.to_str().unwrap()).unwrap();
    let cat = pdf.catalog().unwrap();
    for clave in ["StructTreeRoot", "PageLabels", "OpenAction"] {
        assert!(cat.get_dict(clave).unwrap().is_none(), "quedó /{clave}");
    }
}

#[test]
fn reordenar_conserva_indice_y_enlaces() {
    let (d, ruta) = escribir_tmp("completo.pdf", &pdf_completo());
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    let salida = d.path().join("reordenado.pdf");
    m.componer(vec![r(id, 2), r(id, 0), r(id, 1)], salida.clone()).unwrap();
    assert_eq!(
        indice(&salida),
        vec![("Cap1".into(), Some(1)), ("Cap2".into(), Some(2)), ("Cap3".into(), Some(0))]
    );
    // En la página «uno» (ahora la 1): el enlace a «n2» (vieja p1 → nueva 2) y el GoTo a la vieja p2 (→ 0).
    assert_eq!(destinos_de_enlaces(&salida, 1), vec![0, 2]);
    let pdf = PdfDocument::open(salida.to_str().unwrap()).unwrap();
    assert_eq!(campos(&pdf), vec!["campo1", "campo2"]);
    assert!(pdf.catalog().unwrap().get_dict("OpenAction").unwrap().is_some(), "la página de apertura sigue");
}

#[test]
fn juntar_conserva_formularios_indices_y_anotaciones_de_cada_origen() {
    let (d, ruta) = escribir_tmp("completo.pdf", &pdf_completo());
    let m = Engine::start();
    let (a, b) = (m.open(&ruta).unwrap().id, m.open(&ruta).unwrap().id);
    let salida = d.path().join("junto.pdf");
    m.componer(vec![r(a, 0), r(b, 1)], salida.clone()).unwrap();
    let pdf = PdfDocument::open(salida.to_str().unwrap()).unwrap();
    assert_eq!(pdf.page_count().unwrap(), 2);
    assert_eq!(campos(&pdf), vec!["campo1", "campo2"]);
    assert_eq!(annots(&pdf, 0).len(), 2, "nota + campo1 (los enlaces apuntaban fuera)");
    assert_eq!(annots(&pdf, 1).len(), 1, "campo2");
    // Cada anotación apunta (/P) a su página nueva.
    for pagina in 0..2 {
        let num = pdf.find_page(pagina).unwrap().as_indirect().unwrap();
        for an in annots(&pdf, pagina) {
            assert_eq!(an.get_dict("P").unwrap().unwrap().as_indirect().unwrap(), num);
        }
    }
    assert_eq!(indice(&salida), vec![("Cap1".into(), Some(0)), ("Cap2".into(), Some(1))]);
    let bytes = std::fs::read(&salida).unwrap();
    assert!(!contiene(&bytes, "(tres)"), "no se cuela la página 3");
}

#[test]
fn juntar_dos_documentos_enlace_entre_paginas_del_mismo_origen() {
    let (d, ruta) = escribir_tmp("completo.pdf", &pdf_completo());
    let otra = d.path().join("otra.pdf");
    std::fs::write(&otra, pdf_con_texto(&["x"])).unwrap();
    let m = Engine::start();
    let (a, x) = (m.open(&ruta).unwrap().id, m.open(&otra).unwrap().id);
    let salida = d.path().join("junto.pdf");
    // x, luego p2 y p0 de «completo»: el GoTo de p0 a p2 sigue funcionando (p2 queda en la posición 1).
    m.componer(vec![r(x, 0), r(a, 2), r(a, 0)], salida.clone()).unwrap();
    assert_eq!(destinos_de_enlaces(&salida, 2), vec![1]);
}

#[test]
fn copia_de_un_pdf_con_contrasena_la_conserva() {
    let (d, ruta) = escribir_tmp("c.pdf", &pdf_cifrado("secreto", "user"));
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    assert!(m.unlock(id, "user").unwrap());
    let salida = d.path().join("copia.pdf");
    m.componer(vec![r(id, 0)], salida.clone()).unwrap();
    let m2 = Engine::start();
    let abierto = m2.open(&salida).unwrap();
    assert!(abierto.locked, "la copia de un solo documento sigue pidiendo contraseña");
    assert!(m2.unlock(abierto.id, "user").unwrap());
}

#[test]
fn juntar_con_un_pdf_con_contrasena_sale_sin_contrasena() {
    let (d, ruta) = escribir_tmp("c.pdf", &pdf_cifrado("secreto", "user"));
    let otra = d.path().join("t.pdf");
    std::fs::write(&otra, pdf_con_texto(&["x"])).unwrap();
    let m = Engine::start();
    let c = m.open(&ruta).unwrap().id;
    assert!(m.unlock(c, "user").unwrap());
    let t = m.open(&otra).unwrap().id;
    let salida = d.path().join("junto.pdf");
    m.componer(vec![r(c, 0), r(t, 0)], salida.clone()).unwrap();
    assert!(!Engine::start().open(&salida).unwrap().locked);
}

// Permisos Unix y enlaces simbólicos: solo en Unix.
#[cfg(unix)]
#[test]
fn reemplazar_conserva_permisos_y_sigue_enlaces_simbolicos() {
    use std::os::unix::fs::PermissionsExt;
    let (d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["uno", "dos"]));
    std::fs::set_permissions(&ruta, std::fs::Permissions::from_mode(0o600)).unwrap();
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    m.componer(vec![r(id, 1)], ruta.clone()).unwrap();
    assert_eq!(std::fs::metadata(&ruta).unwrap().permissions().mode() & 0o777, 0o600);

    let enlace = d.path().join("enlace.pdf");
    std::os::unix::fs::symlink(&ruta, &enlace).unwrap();
    m.componer(vec![r(id, 0)], enlace.clone()).unwrap();
    assert!(std::fs::symlink_metadata(&enlace).unwrap().file_type().is_symlink(), "el enlace sigue siendo enlace");
    let m2 = Engine::start();
    let real = m2.open(&ruta).unwrap().id;
    assert_eq!(m2.search(real, "uno").unwrap().first().map(|h| h.page), Some(0), "se escribió en el destino real");
}

fn subtipos(pdf: &PdfDocument, pagina: i32) -> Vec<String> {
    annots(pdf, pagina)
        .iter()
        .map(|x| String::from_utf8(x.get_dict("Subtype").unwrap().unwrap().as_name().unwrap()).unwrap())
        .collect()
}

#[test]
fn extraer_no_filtra_por_next_p_xfa_ni_adjuntos() {
    let (d, ruta) = escribir_tmp("trampas.pdf", &pdf_trampas());
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    let salida = d.path().join("p0.pdf");
    m.componer(vec![r(id, 0)], salida.clone()).unwrap();
    let bytes = std::fs::read(&salida).unwrap();
    assert!(contiene(&bytes, "guardar"));
    for resto in ["secreto-p1", "xfa-secreto", "adjunto-secreto"] {
        assert!(!contiene(&bytes, resto), "quedó «{resto}»");
    }
    let pdf = PdfDocument::open(salida.to_str().unwrap()).unwrap();
    let cat = pdf.catalog().unwrap();
    assert!(cat.get_dict("Perms").unwrap().is_none(), "/Perms (UR3) hace fallar a Adobe Reader");
    assert!(cat.get_dict("AcroForm").unwrap().unwrap().get_dict("XFA").unwrap().is_none());
    // El botón «ir» sigue (sin su acción a la página quitada); la nota sigue, ahora con /P a su página.
    assert_eq!(campos(&pdf), vec!["ir"]);
    let tipos = subtipos(&pdf, 0);
    assert!(tipos.contains(&"Widget".to_string()) && tipos.contains(&"Text".to_string()), "{tipos:?}");
    let num = pdf.find_page(0).unwrap().as_indirect().unwrap();
    for a in annots(&pdf, 0) {
        assert_eq!(a.get_dict("P").unwrap().unwrap().as_indirect().unwrap(), num);
    }
    // La acción de apertura directa con nombre pasó a explícita.
    let accion = cat.get_dict("OpenAction").unwrap().expect("se conserva: apunta a la página que queda");
    assert!(accion.get_dict("D").unwrap().unwrap().is_array().unwrap());
}

#[test]
fn reordenar_sin_quitar_paginas_conserva_los_adjuntos() {
    let (d, ruta) = escribir_tmp("trampas.pdf", &pdf_trampas());
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    let salida = d.path().join("todo.pdf");
    m.componer(vec![r(id, 1), r(id, 0)], salida.clone()).unwrap();
    assert!(contiene(&std::fs::read(&salida).unwrap(), "adjunto-secreto"));
}

#[test]
fn juntar_el_mismo_formulario_dos_veces_renombra_los_campos() {
    let (d, ruta) = escribir_tmp("completo.pdf", &pdf_completo());
    let m = Engine::start();
    let (a, b) = (m.open(&ruta).unwrap().id, m.open(&ruta).unwrap().id);
    let salida = d.path().join("dos.pdf");
    m.componer(vec![r(a, 0), r(b, 0)], salida.clone()).unwrap();
    let pdf = PdfDocument::open(salida.to_str().unwrap()).unwrap();
    assert_eq!(campos(&pdf), vec!["campo1", "campo1 (2)"]);
}

#[test]
fn juntar_une_las_fuentes_de_los_formularios() {
    let (d, ruta) = escribir_tmp("a.pdf", &pdf_con_dr("Helv"));
    let otra = d.path().join("b.pdf");
    std::fs::write(&otra, pdf_con_dr("ZaDb")).unwrap();
    let m = Engine::start();
    let (a, b) = (m.open(&ruta).unwrap().id, m.open(&otra).unwrap().id);
    let salida = d.path().join("junto.pdf");
    m.componer(vec![r(a, 0), r(b, 0)], salida.clone()).unwrap();
    let pdf = PdfDocument::open(salida.to_str().unwrap()).unwrap();
    let fuentes = pdf.catalog().unwrap().get_dict("AcroForm").unwrap().unwrap().get_dict("DR").unwrap().unwrap().get_dict("Font").unwrap().unwrap();
    assert!(fuentes.get_dict("Helv").unwrap().is_some() && fuentes.get_dict("ZaDb").unwrap().is_some());
}

#[test]
fn pagina_repetida_conserva_sus_enlaces() {
    let (d, ruta) = escribir_tmp("completo.pdf", &pdf_completo());
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    let salida = d.path().join("rep.pdf");
    m.componer(vec![r(id, 0), r(id, 2), r(id, 0)], salida.clone()).unwrap();
    let pdf = PdfDocument::open(salida.to_str().unwrap()).unwrap();
    assert_eq!(pdf.page_count().unwrap(), 3);
    // La copia (pos. 2) de «uno»: su GoTo a la vieja p2 va a la posición 1.
    assert_eq!(destinos_de_enlaces(&salida, 2), vec![1]);
    // El campo aparece una vez (en la primera aparición); la copia no lleva widgets huérfanos.
    assert_eq!(campos(&pdf), vec!["campo1"]);
    assert!(!subtipos(&pdf, 2).contains(&"Widget".to_string()));
}

#[test]
fn paginas_que_comparten_objeto_rotan_por_separado() {
    let (d, ruta) = escribir_tmp("compartida.pdf", &pdf_pagina_compartida());
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    let salida = d.path().join("rot.pdf");
    m.componer(vec![PaginaRef { doc: id, page: 0, rotacion: 90 }, r(id, 1)], salida.clone()).unwrap();
    let m2 = Engine::start();
    let s = m2.open(&salida).unwrap().id;
    let info = m2.info(s).unwrap();
    assert_eq!((info.pages[0].rotacion, info.pages[1].rotacion), (90, 0));
}

#[test]
fn pdf_con_restricciones_sin_contrasena_de_apertura_cuenta_como_cifrado() {
    let (_d, ruta) = escribir_tmp("prop.pdf", &pdf_solo_propietario());
    let m = Engine::start();
    let a = m.open(&ruta).unwrap();
    assert!(!a.locked);
    assert!(m.info(a.id).unwrap().cifrado);
}
