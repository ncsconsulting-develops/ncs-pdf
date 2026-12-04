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

/// Firma `bytes` con una imagen negra en cada `rects` (vista, página 0) y devuelve los lugares de la copia.
fn lugares_despues_de_firmar(bytes: &[u8], rects: &[ncs_pdf_core::RectPt]) -> (Vec<LugarFirma>, ncs_pdf_core::ModoFirma) {
    let (d, ruta) = escribir_tmp("contrato.pdf", bytes);
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    let salida = d.path().join("contrato-firmado.pdf");
    let estampas = rects.iter().map(|r| ncs_pdf_core::Estampa { pagina: 0, rect: *r, imagen: 0, rotacion: 0.0 }).collect();
    let modo = m.estampar(id, vec![png_prueba(200, 80, 4)], estampas, vec![], salida.clone()).unwrap();
    let id2 = m.open(&salida).unwrap().id;
    (m.lugares_firma(id2).unwrap(), modo)
}

/// La firma como la coloca la app en un lugar: la más grande que cabe, apoyada abajo (proporción 2,5).
fn encajada(r: &ncs_pdf_core::RectPt) -> ncs_pdf_core::RectPt {
    let (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
    let ancho = w.min(h * 2.5);
    let alto = ancho / 2.5;
    ncs_pdf_core::RectPt { x0: r.x0 + (w - ancho) / 2.0, y0: r.y1 - alto, x1: r.x0 + (w + ancho) / 2.0, y1: r.y1 }
}

#[test]
fn copia_firmada_no_vuelve_a_marcar_el_lugar() {
    // La salida `-firmado.pdf` de la app: la firma va en el contenido, sobre el lugar de la línea.
    let antes = lugares(&pdf_para_firmar());
    assert_eq!(antes.len(), 3);
    let linea = antes.iter().find(|l| l.etiqueta == "Firma del trabajador").unwrap();
    let (despues, modo) = lugares_despues_de_firmar(&pdf_para_firmar(), &[encajada(&linea.rect)]);
    assert_eq!(modo, ncs_pdf_core::ModoFirma::Contenido);
    assert_eq!(despues.len(), 2, "{despues:#?}");
    assert!(despues.iter().all(|l| l.etiqueta != "Firma del trabajador"), "{despues:#?}");
}

#[test]
fn sellos_sobre_el_lugar_lo_ocupan() {
    // PDF ya firmado digitalmente: la firma visual va como sello (anotación /Stamp con la imagen).
    let bytes = pdf_una_pagina(
        CONTENIDO_CONTRATO,
        "/Annots [6 0 R]",
        "/AcroForm << /Fields [6 0 R] /SigFlags 3 >> ",
        &[
            "<< /FT /Sig /T (Previa) /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /P 4 0 R /F 132 /V 7 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached /ByteRange [0 10 20 30] /Contents <3082000000> >>",
        ],
    );
    let antes = lugares(&bytes);
    assert_eq!(antes.len(), 3, "{antes:#?}");
    let rects: Vec<_> = antes.iter().filter(|l| l.tipo != TipoLugar::Texto).map(|l| encajada(&l.rect)).collect();
    let (despues, modo) = lugares_despues_de_firmar(&bytes, &rects);
    assert_eq!(modo, ncs_pdf_core::ModoFirma::Incremental);
    assert_eq!(despues.len(), 1, "solo queda «p.p.»: {despues:#?}");
    assert_eq!(despues[0].tipo, TipoLugar::Texto);
}

#[test]
fn sello_sin_imagen_y_campo_firmado_visualmente_ocupan() {
    // Un sello vectorial (sin imagen) sobre la línea y una imagen dibujada sobre un campo de firma vacío.
    let c = format!(
        "{CONTENIDO_CONTRATO} q 200 0 0 50 300 100 cm BI /W 2 /H 1 /CS /G /BPC 8 /F /AHx ID 0000> EI Q"
    );
    let bytes = pdf_una_pagina(
        &c,
        "/Annots [6 0 R 7 0 R]",
        "/AcroForm << /Fields [7 0 R] >> ",
        &[
            "<< /Type /Annot /Subtype /Stamp /Rect [72 642 220 690] /Name /Approved /P 4 0 R >>",
            "<< /FT /Sig /T (Cliente) /Type /Annot /Subtype /Widget /Rect [300 100 500 150] /P 4 0 R /F 4 >>",
        ],
    );
    let ls = lugares(&bytes);
    assert!(ls.iter().all(|l| l.tipo != TipoLugar::Campo), "el campo ya tiene una firma encima: {ls:#?}");
    assert!(ls.iter().all(|l| l.etiqueta != "Firma del trabajador"), "{ls:#?}");
    assert_eq!(ls.len(), 2, "{ls:#?}");
}

#[test]
fn escaneo_de_fondo_no_tapa_los_lugares() {
    // Una imagen que cubre toda la hoja (un escaneo con texto encima) no cuenta como firma.
    let c = format!("q 595 0 0 842 0 0 cm BI /W 2 /H 2 /CS /G /BPC 8 /F /AHx ID f0f0f0f0> EI Q {CONTENIDO_CONTRATO}");
    assert_eq!(lugares(&pdf_una_pagina(&c, "", "", &[])).len(), 3);
}

fn lineas(ls: &[LugarFirma]) -> Vec<&LugarFirma> {
    ls.iter().filter(|l| l.tipo == TipoLugar::Linea).collect()
}

#[test]
fn trazo_con_nombre_debajo_es_lugar() {
    // Línea dibujada (no guiones de texto) con «Firma del trabajador» debajo.
    let c = "0.5 w 72 300 m 252 300 l S BT /F1 10 Tf 72 286 Td (Firma del trabajador) Tj ET";
    let ls = lugares(&pdf_una_pagina(c, "", "", &[]));
    let l = lineas(&ls);
    assert_eq!(l.len(), 1, "{ls:#?}");
    assert!((l[0].rect.x0 - 72.0).abs() < 2.0 && (l[0].rect.x1 - 252.0).abs() < 2.0, "{:?}", l[0].rect);
    assert!((l[0].rect.y1 - 542.0).abs() < 2.0, "apoyado en la línea (842 − 300): {:?}", l[0].rect);
    assert_eq!(l[0].etiqueta, "Firma del trabajador");
}

#[test]
fn trazo_despues_de_etiqueta_y_rectangulo_fino() {
    // «Firma:» y una línea dibujada a continuación; y un rectángulo relleno muy fino (como dibuja Word) con un RUT
    // debajo. Las dos en una hoja con la página rotada no: aquí derechas.
    let c = "BT /F1 12 Tf 330 500 Td (Firma:) Tj ET 1 w 370 498 m 520 498 l S \
             72 200 180 0.8 re f BT /F1 10 Tf 72 188 Td (RUT: 12.345.678-9) Tj ET";
    let ls = lugares(&pdf_una_pagina(c, "", "", &[]));
    let l = lineas(&ls);
    assert_eq!(l.len(), 2, "{ls:#?}");
    assert!(l.iter().any(|x| (x.rect.x0 - 370.0).abs() < 2.0 && x.etiqueta == "Firma"), "{l:#?}");
    assert!(l.iter().any(|x| (x.rect.x0 - 72.0).abs() < 2.0 && (x.rect.y1 - 642.0).abs() < 2.5), "{l:#?}");
    assert_eq!(ls.len(), 2, "«Firma:» no da además un lugar de texto: {ls:#?}");
}

#[test]
fn trazos_que_no_son_lugares() {
    let c = [
        // Tabla: bordes con líneas verticales y una fila de encabezado con «Nombre» y «RUT».
        "0.5 w 72 600 280 100 re S 72 650 m 352 650 l S 212 600 m 212 700 l S",
        "BT /F1 10 Tf 80 660 Td (Nombre) Tj ET BT /F1 10 Tf 220 660 Td (RUT) Tj ET",
        "BT /F1 10 Tf 80 610 Td (Juan Perez Soto) Tj ET BT /F1 10 Tf 220 610 Td (12.345.678-9) Tj ET",
        // Recuadro de cuatro líneas sueltas con un nombre adentro: no hay texto encima, pero los bordes lo delatan.
        "380 760 m 540 760 l S 380 700 m 540 700 l S 380 700 m 380 760 l S 540 700 m 540 760 l S",
        "BT /F1 10 Tf 385 745 Td (Ana Maria Rojas) Tj ET",
        // Título subrayado con un nombre propio debajo.
        "BT /F1 14 Tf 72 560 Td (Datos del Empleador) Tj ET 72 557 m 230 557 l S",
        "BT /F1 10 Tf 72 540 Td (Comercial Los Andes) Tj ET",
        // Regla larga de lado a lado con una etiqueta debajo (la etiqueta sí es un lugar de texto).
        "50 400 m 545 400 l S BT /F1 10 Tf 72 388 Td (Firmado por) Tj ET",
        // Separador corto con un párrafo justo encima y un título de cláusula debajo.
        "BT /F1 10 Tf 72 320 Td (y las partes lo aceptan en todas sus partes.) Tj ET 72 310 m 272 310 l S",
        "BT /F1 10 Tf 72 295 Td (Clausula Segunda) Tj ET",
        // Campos de datos con línea dibujada: «Nombre: ___» y «RUT: ___» no son lugares de firma.
        "BT /F1 12 Tf 72 150 Td (Nombre:) Tj ET 125 148 m 320 148 l S",
        "BT /F1 12 Tf 72 125 Td (RUT:) Tj ET 110 123 m 320 123 l S",
        // Dos líneas iguales muy juntas (renglones de un formulario) con un nombre debajo.
        "330 250 m 520 250 l S 330 230 m 520 230 l S BT /F1 10 Tf 330 218 Td (Ana Maria Rojas) Tj ET",
    ]
    .join(" ");
    let ls = lugares(&pdf_una_pagina(&c, "", "", &[]));
    assert!(lineas(&ls).is_empty(), "{ls:#?}");
    // Solo la etiqueta «Firmado por» (encima de ella, sin línea).
    assert_eq!(ls.len(), 1, "{ls:#?}");
    assert_eq!(ls[0].tipo, TipoLugar::Texto);
}

#[test]
fn trazo_en_pagina_rotada() {
    // Página con /Rotate 90: la línea horizontal del PDF se ve vertical; una línea que se ve horizontal es
    // vertical en el PDF. Se detecta la que se ve horizontal, con su nombre debajo (en la vista).
    // En la vista (842 × 595), un punto PDF (x, y) queda en (y, x).
    let c = "1 w 300 100 m 300 280 l S BT /F1 10 Tf 0 1 -1 0 314 100 Tm (Juan Perez Soto) Tj ET";
    let ls = lugares(&pdf_una_pagina(c, "/Rotate 90", "", &[]));
    let l = lineas(&ls);
    assert_eq!(l.len(), 1, "{ls:#?}");
    assert!((l[0].rect.y1 - 300.0).abs() < 2.0 && (l[0].rect.x0 - 100.0).abs() < 2.0, "{:?}", l[0].rect);
}

#[test]
fn bloque_de_firma_con_lineas_alineadas() {
    // «Firma / Nombre / RUT / Fecha» con las líneas dibujadas en la misma columna, a 20 pt: solo la de «Firma».
    let c = "BT /F1 11 Tf 72 400 Td (Firma:) Tj ET 150 398 m 350 398 l S \
             BT /F1 11 Tf 72 380 Td (Nombre:) Tj ET 150 378 m 350 378 l S \
             BT /F1 11 Tf 72 360 Td (RUT:) Tj ET 150 358 m 350 358 l S \
             BT /F1 11 Tf 72 340 Td (Fecha:) Tj ET 150 338 m 350 338 l S";
    let ls = lugares(&pdf_una_pagina(c, "", "", &[]));
    assert_eq!(ls.len(), 1, "{ls:#?}");
    assert_eq!(ls[0].tipo, TipoLugar::Linea);
    assert!((ls[0].rect.x0 - 150.0).abs() < 2.0 && (ls[0].rect.y1 - 444.0).abs() < 2.0, "{:?}", ls[0].rect);
}

#[test]
fn imagenes_chicas_no_tapan_lugares() {
    // Una imagen de 1 pt de alto sobre la línea (una regla hecha con imagen) y un ícono de 8 pt dentro del lugar.
    let c = format!(
        "{CONTENIDO_CONTRATO} q 147 0 0 1 72 642 cm BI /W 1 /H 1 /CS /G /BPC 8 /F /AHx ID 00> EI Q \
         q 8 0 0 8 120 660 cm BI /W 1 /H 1 /CS /G /BPC 8 /F /AHx ID 00> EI Q"
    );
    assert_eq!(lugares(&pdf_una_pagina(&c, "", "", &[])).len(), 3);
}
