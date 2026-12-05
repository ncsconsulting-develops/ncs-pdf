// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Lectura para editar: bloques de texto, estilo dominante, fondo, selección y permisos del documento.

mod common;

use common::*;
use ncs_pdf_core::{Alineacion, BloqueTexto, DocId, Engine, Familia, RectPt};

fn abrir(bytes: &[u8]) -> (tempfile::TempDir, Engine, DocId) {
    let (d, ruta) = escribir_tmp("x.pdf", bytes);
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    (d, m, id)
}

fn bloques(bytes: &[u8]) -> Vec<BloqueTexto> {
    let (_d, m, id) = abrir(bytes);
    m.bloques_texto(id, 0).unwrap()
}

/// El bloque que empieza con `inicio`.
fn bloque<'a>(bs: &'a [BloqueTexto], inicio: &str) -> &'a BloqueTexto {
    bs.iter().find(|b| b.texto.starts_with(inicio)).unwrap_or_else(|| panic!("sin bloque «{inicio}»: {bs:#?}"))
}

fn dentro(r: &RectPt, de: &RectPt) -> bool {
    r.x0 >= de.x0 - 0.01 && r.y0 >= de.y0 - 0.01 && r.x1 <= de.x1 + 0.01 && r.y1 <= de.y1 + 0.01
}

#[test]
fn bloques_de_parrafo() {
    // Párrafo 1: la primera línea es la más ancha (llega al borde: se cortó sola) → se une con espacio.
    // Párrafo 2: la primera línea es corta (no llega al borde: salto puesto a mano) → se une con `\n`.
    let contenido = "BT /F1 12 Tf 72 730 Td (Primera linea del parrafo que es bastante larga) Tj 0 -14 Td (y sigue) Tj ET \
BT /F1 12 Tf 72 500 Td (Hola) Tj 0 -14 Td (Una linea mucho mas larga que la anterior) Tj ET";
    let bs = bloques(&pdf_una_pagina(contenido, "", "", &[]));
    assert_eq!(bs.len(), 2, "{bs:#?}");
    let a = bloque(&bs, "Primera");
    assert_eq!(a.texto, "Primera linea del parrafo que es bastante larga y sigue");
    assert_eq!(a.lineas.len(), 2);
    assert_eq!(a.lineas[1].texto, "y sigue");
    assert!((a.lineas[0].base - 112.0).abs() < 0.5, "{:?}", a.lineas[0]);
    assert!((a.lineas[1].base - 126.0).abs() < 0.5, "{:?}", a.lineas[1]);
    assert!((a.interlineado - 14.0).abs() < 0.1, "{}", a.interlineado);
    assert!((a.rect.x0 - 72.0).abs() < 1.0 && a.rect.y0 < 112.0 && a.rect.y1 > 126.0, "{:?}", a.rect);
    assert!(a.lineas.iter().all(|l| dentro(&l.rect, &a.rect)));
    assert_eq!(a.alineacion, Alineacion::Izquierda);
    assert_eq!(a.pagina, 0);
    let b = bloque(&bs, "Hola");
    assert_eq!(b.texto, "Hola\nUna linea mucho mas larga que la anterior");
    // Los índices identifican cada bloque.
    assert_ne!(a.indice, b.indice);
}

#[test]
fn estilo_dominante() {
    // Casi todo en Helvetica-Bold 14 rojo; una palabra en Helvetica 10 negro.
    let contenido = "BT /F2 14 Tf 1 0 0 rg 72 730 Td (Texto en negrita roja que domina) Tj /F1 10 Tf 0 g ( poco) Tj ET";
    let bytes = pdf_una_pagina_fuentes(
        contenido,
        "/F1 3 0 R /F2 6 0 R",
        "",
        &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"],
    );
    let bs = bloques(&bytes);
    assert_eq!(bs.len(), 1, "{bs:#?}");
    let b = &bs[0];
    assert_eq!(b.texto, "Texto en negrita roja que domina poco");
    assert!((b.tamano - 14.0).abs() < 0.1, "{}", b.tamano);
    assert_eq!(b.color, [255, 0, 0]);
    assert_eq!(b.fuente, "Helvetica-Bold");
    assert_eq!(b.familia, Familia::Helvetica);
    assert!(b.negrita && !b.cursiva);
    assert!((b.interlineado - 14.0 * 1.2).abs() < 0.1, "{}", b.interlineado);
    // La Helvetica sin incrustar, en WinAnsi, se puede reutilizar: tiene todo el español.
    let d = b.disponibles.as_deref().expect("reutilizable");
    for c in "AZaz09 áéíóúñüÑ¿¡€".chars() {
        assert!(d.contains(c), "falta {c}");
    }
    assert_eq!(b.fondo, [255, 255, 255]);
}

#[test]
fn girada_da_bloques_horizontales() {
    // Página con /Rotate 90: el texto horizontal en el PDF se ve vertical (no se ofrece); el escrito hacia arriba
    // en el PDF se ve horizontal.
    let contenido = "BT /F1 12 Tf 72 700 Td (se ve vertical) Tj ET BT /F1 12 Tf 0 1 -1 0 300 100 Tm (horizontal en la vista) Tj ET";
    let bs = bloques(&pdf_una_pagina(contenido, "/Rotate 90 ", "", &[]));
    assert_eq!(bs.len(), 1, "{bs:#?}");
    let b = &bs[0];
    assert_eq!(b.texto, "horizontal en la vista");
    assert!(b.rect.x1 - b.rect.x0 > 3.0 * (b.rect.y1 - b.rect.y0), "{:?}", b.rect);
    // Vista: 842 de ancho × 595 de alto. El origen (300, 100) del PDF queda en (100, 300) de la vista.
    assert!(b.rect.x1 <= 842.0 && b.rect.y1 <= 595.0);
    assert!((b.rect.x0 - 100.0).abs() < 1.5, "{:?}", b.rect);
    assert!((b.lineas[0].base - 300.0).abs() < 0.5, "{:?}", b.lineas[0]);
}

#[test]
fn fondo_gris() {
    // Rectángulo gris de 50..350 × 600..750 (PDF) = vista y 92..242, con texto encima.
    let contenido = "0.5 g 50 600 300 150 re f 0 g BT /F1 12 Tf 72 700 Td (Sobre gris) Tj ET";
    let (_d, m, id) = abrir(&pdf_una_pagina(contenido, "", "", &[]));
    let bs = m.bloques_texto(id, 0).unwrap();
    assert_eq!(bs.len(), 1);
    let gris = bs[0].fondo;
    assert!(gris.iter().all(|&c| (126..=129).contains(&c)) && gris[0] == gris[1] && gris[1] == gris[2], "{gris:?}");
    // Fuera del rectángulo gris, blanco.
    let blanco = m.color_fondo(id, 0, RectPt { x0: 400.0, y0: 400.0, x1: 500.0, y1: 450.0 }).unwrap();
    assert_eq!(blanco, [255, 255, 255]);
    // Un rectángulo que cae dentro del gris.
    let g = m.color_fondo(id, 0, RectPt { x0: 100.0, y0: 150.0, x1: 200.0, y1: 200.0 }).unwrap();
    assert_eq!(g, gris);
}

#[test]
fn seleccion_da_cuadrilateros() {
    // Línea base en y = 842 − 730 = 112 (vista), desde x = 72.
    let contenido = "BT /F1 12 Tf 72 730 Td (Hola mundo cruel) Tj ET BT /F1 12 Tf 72 600 Td (Otra cosa) Tj ET";
    let (_d, m, id) = abrir(&pdf_una_pagina(contenido, "", "", &[]));
    let qs = m.seleccion_texto(id, 0, (70.0, 108.0), (500.0, 108.0)).unwrap();
    assert!(!qs.is_empty());
    for q in &qs {
        // [x0,y0 arriba izq., x1,y1 arriba der., x2,y2 abajo izq., x3,y3 abajo der.]
        assert!(q[1] >= 95.0 && q[5] <= 116.0 && q[1] < q[5], "{q:?}");
        assert!(q[2] > q[0]);
    }
    let x0 = qs.iter().map(|q| q[0]).fold(f32::MAX, f32::min);
    assert!((x0 - 72.0).abs() < 1.5, "{qs:?}");
    // La otra línea (y vista ≈ 242) no entra.
    assert!(qs.iter().all(|q| q[5] < 200.0));
    // Sin texto entre los puntos: nada.
    assert!(m.seleccion_texto(id, 0, (300.0, 700.0), (400.0, 720.0)).unwrap().is_empty());
}

#[test]
fn seleccion_de_dos_lineas() {
    // Líneas base en y = 112 y 126 (vista), desde x = 72; Helvetica 12.
    let contenido = "BT /F1 12 Tf 72 730 Td (Primera linea de texto) Tj 0 -14 Td (Segunda linea de texto) Tj ET";
    let (_d, m, id) = abrir(&pdf_una_pagina(contenido, "", "", &[]));
    let bs = m.bloques_texto(id, 0).unwrap();
    let (l1, l2) = (bs[0].lineas[0].rect, bs[0].lineas[1].rect);
    // Desde la mitad de la línea 1 hasta la mitad de la 2, y al revés: lo mismo.
    for (a, b) in [((150.0, 108.0), (120.0, 122.0)), ((120.0, 122.0), (150.0, 108.0))] {
        let qs = m.seleccion_texto(id, 0, a, b).unwrap();
        assert_eq!(qs.len(), 2, "{qs:?}");
        let (q1, q2) = (qs[0], qs[1]);
        // Línea 1: del carácter en x = 150 al final de la línea.
        assert!(q1[0] > 140.0 && q1[0] <= 150.0, "{q1:?}");
        assert!((q1[2] - l1.x1).abs() < 0.5, "{q1:?} {l1:?}");
        assert!(q1[1] < 112.0 && q1[5] > 108.0);
        // Línea 2: del principio al carácter en x = 120.
        assert!((q2[0] - l2.x0).abs() < 0.5, "{q2:?} {l2:?}");
        assert!(q2[2] >= 120.0 && q2[2] < 130.0, "{q2:?}");
        assert!(q2[1] < 126.0 && q2[5] > 122.0);
    }
}

#[test]
fn fondo_lejos_o_invalido_no_cuelga() {
    let (_d, m, id) = abrir(&pdf_una_pagina("BT /F1 12 Tf 72 730 Td (Hola) Tj ET", "", "", &[]));
    let inicio = std::time::Instant::now();
    let lejos = RectPt { x0: 1.0e8, y0: 1.0e8, x1: 1.0e8 + 100.0, y1: 1.0e8 + 50.0 };
    assert_eq!(m.color_fondo(id, 0, lejos).unwrap(), [255, 255, 255]);
    let enorme = RectPt { x0: -1.0e9, y0: -1.0e9, x1: 1.0e9, y1: 1.0e9 };
    assert_eq!(m.color_fondo(id, 0, enorme).unwrap(), [255, 255, 255]);
    let nan = RectPt { x0: f32::NAN, y0: 0.0, x1: 10.0, y1: f32::INFINITY };
    assert_eq!(m.color_fondo(id, 0, nan).unwrap(), [255, 255, 255]);
    assert!(inicio.elapsed().as_secs() < 5);
}

#[test]
fn permisos_en_info() {
    // Sin cifrar y sin certificar: todo permitido.
    let (_d, m, id) = abrir(&pdf_con_texto(&["libre"]));
    let info = m.info(id).unwrap();
    assert!(info.permite_editar && info.permite_anotar && info.permite_imprimir);
    assert_eq!(info.docmdp, None);

    // Contraseña de propietario que solo deja imprimir y copiar.
    use mupdf::pdf::{Encryption, PdfDocument, PdfWriteOptions, Permission};
    let doc = PdfDocument::from_bytes(&pdf_con_texto(&["restringido"])).unwrap();
    let mut o = PdfWriteOptions::default();
    o.set_encryption(Encryption::Aes256).set_owner_password("propietario").set_permissions(Permission::PRINT | Permission::COPY);
    let mut restringido = Vec::new();
    doc.write_to_with_options(&mut restringido, o).unwrap();
    let (_d, m, id) = abrir(&restringido);
    let info = m.info(id).unwrap();
    assert!(!info.permite_editar && !info.permite_anotar && info.permite_imprimir, "{info:?}");

    // Deja anotar pero no modificar.
    let doc = PdfDocument::from_bytes(&pdf_con_texto(&["anotable"])).unwrap();
    let mut o = PdfWriteOptions::default();
    o.set_encryption(Encryption::Aes256).set_owner_password("propietario").set_permissions(Permission::PRINT | Permission::ANNOTATE);
    let mut anotable = Vec::new();
    doc.write_to_with_options(&mut anotable, o).unwrap();
    let (_d, m, id) = abrir(&anotable);
    let info = m.info(id).unwrap();
    assert!(!info.permite_editar && info.permite_anotar, "{info:?}");

    // No deja imprimir.
    let doc = PdfDocument::from_bytes(&pdf_con_texto(&["sin imprimir"])).unwrap();
    let mut o = PdfWriteOptions::default();
    o.set_encryption(Encryption::Aes256).set_owner_password("propietario").set_permissions(Permission::COPY);
    let mut sin_imprimir = Vec::new();
    doc.write_to_with_options(&mut sin_imprimir, o).unwrap();
    let (_d, m, id) = abrir(&sin_imprimir);
    assert!(!m.info(id).unwrap().permite_imprimir);

    // Certificado con DocMDP P=1.
    let certificado = pdf_una_pagina(
        "BT /F1 12 Tf 72 720 Td (certificado) Tj ET",
        "",
        "/Perms << /DocMDP 6 0 R >> ",
        &["<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /ByteRange [0 10 20 30] /Contents <3082000000> /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams << /Type /TransformParams /P 1 /V /1.2 >> >> ] >>"],
    );
    let (_d, m, id) = abrir(&certificado);
    assert_eq!(m.info(id).unwrap().docmdp, Some(1));
    // Sin /P en los parámetros: vale 2.
    let por_defecto = pdf_una_pagina(
        "BT /F1 12 Tf 72 720 Td (certificado) Tj ET",
        "",
        "/Perms << /DocMDP 6 0 R >> ",
        &["<< /Type /Sig /Reference [ << /TransformMethod /DocMDP /TransformParams << /Type /TransformParams >> >> ] >>"],
    );
    let (_d, m, id) = abrir(&por_defecto);
    assert_eq!(m.info(id).unwrap().docmdp, Some(2));
}
