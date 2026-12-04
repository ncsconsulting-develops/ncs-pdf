// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

mod common;

use common::*;
use ncs_pdf_core::{DocId, Engine, EngineError, Estampa, ModoFirma, RectPt, TextoFecha};
use std::path::{Path, PathBuf};

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> RectPt {
    RectPt { x0, y0, x1, y1 }
}

fn abrir(ruta: &Path) -> (Engine, DocId) {
    let m = Engine::start();
    let id = m.open(ruta).unwrap().id;
    (m, id)
}

fn comprobar_qpdf(ruta: &Path) {
    match qpdf_check(ruta) {
        Some((ok, texto)) => assert!(ok, "qpdf --check falló:\n{texto}"),
        None => eprintln!("aviso: qpdf no está instalado; se omite la comprobación estructural"),
    }
}

/// Firma (200 × 80 px, negra) en (100, 300)–(300, 380) de la página 0, con la fecha debajo.
fn firmar_simple(bytes: &[u8]) -> (tempfile::TempDir, PathBuf, Result<ModoFirma, EngineError>) {
    let (d, ruta) = escribir_tmp("contrato.pdf", bytes);
    let (m, id) = abrir(&ruta);
    let salida = d.path().join("contrato-firmado.pdf");
    let r = m.estampar(
        id,
        vec![png_prueba(200, 80, 0)],
        vec![Estampa { pagina: 0, rect: rect(100.0, 300.0, 300.0, 380.0), imagen: 0, rotacion: 0.0 }],
        vec![TextoFecha { pagina: 0, x: 100.0, y: 395.0, tamano: 10.0, texto: "4 de diciembre de 2026".into() }],
        salida.clone(),
    );
    (d, salida, r)
}

#[test]
fn estampa_en_contenido() {
    let (_d, salida, r) = firmar_simple(&pdf_para_firmar());
    assert_eq!(r.unwrap(), ModoFirma::Contenido);
    let bytes = std::fs::read(&salida).unwrap();
    assert_eq!(contar(&bytes, b"/Stamp"), 0, "no debe haber sellos: va en el contenido");
    let (m, id) = abrir(&salida);
    assert!(!m.info(id).unwrap().anotaciones);
    let img = pixeles(&m, id, 0);
    assert!(oscuro(&img, 110, 310, 290, 370) > 0.95, "la firma debe verse en su lugar");
    assert!(oscuro(&img, 310, 300, 330, 380) < 0.01, "a la derecha no hay firma");
    assert!(oscuro(&img, 100, 270, 300, 295) < 0.01, "arriba no hay firma");
    comprobar_qpdf(&salida);
}

#[test]
fn fecha_es_texto_real() {
    let (_d, salida, r) = firmar_simple(&pdf_para_firmar());
    r.unwrap();
    let (m, id) = abrir(&salida);
    let hits = m.search(id, "diciembre").unwrap();
    assert_eq!(hits.len(), 1);
    let h = hits[0].rects[0];
    assert!(h.x0 > 100.0 && h.x0 < 140.0 && h.y1 > 388.0 && h.y1 < 400.0, "{h:?}");
}

#[test]
fn imagen_una_sola_vez() {
    let contar_imagenes = |paginas: u32| {
        let (d, ruta) = escribir_tmp("tres.pdf", &pdf_tres_hojas());
        let (m, id) = abrir(&ruta);
        let salida = d.path().join("s.pdf");
        let estampas = (0..paginas).map(|p| Estampa { pagina: p, rect: rect(50.0, 50.0, 150.0, 90.0), imagen: 0, rotacion: 0.0 }).collect();
        m.estampar(id, vec![png_prueba(100, 40, 4)], estampas, vec![], salida.clone()).unwrap();
        let b = std::fs::read(&salida).unwrap();
        comprobar_qpdf(&salida);
        contar(&b, b"/Subtype/Image") + contar(&b, b"/Subtype /Image")
    };
    let una = contar_imagenes(1);
    assert!(una >= 1);
    assert_eq!(contar_imagenes(3), una, "la imagen se incrusta una sola vez aunque se use en 3 páginas");
}

#[test]
fn estampa_en_pagina_rotada_y_desplazada() {
    let bytes = pdf_una_pagina(
        "BT /F1 12 Tf 100 700 Td (rotada) Tj ET",
        "/Rotate 90 /MediaBox [50 50 645 892]",
        "",
        &[],
    );
    let (d, ruta) = escribir_tmp("rotada.pdf", &bytes);
    let (m, id) = abrir(&ruta);
    let p = m.info(id).unwrap().pages[0];
    assert_eq!((p.width.round(), p.height.round()), (842.0, 595.0));
    let salida = d.path().join("s.pdf");
    m.estampar(
        id,
        vec![png_prueba(200, 80, 0)],
        vec![Estampa { pagina: 0, rect: rect(400.0, 200.0, 600.0, 280.0), imagen: 0, rotacion: 0.0 }],
        vec![TextoFecha { pagina: 0, x: 400.0, y: 300.0, tamano: 12.0, texto: "04-12-2026".into() }],
        salida.clone(),
    )
    .unwrap();
    let (m2, id2) = abrir(&salida);
    let img = pixeles(&m2, id2, 0);
    assert_eq!((img.0, img.1), (842, 595));
    assert!(oscuro(&img, 404, 204, 596, 276) > 0.95, "la firma en su lugar");
    assert!(oscuro(&img, 404, 180, 596, 196) < 0.01 && oscuro(&img, 606, 204, 640, 276) < 0.01, "y no fuera");
    let h = m2.search(id2, "04-12-2026").unwrap()[0].rects[0];
    assert!(h.x1 - h.x0 > h.y1 - h.y0, "la fecha sale horizontal: {h:?}");
    assert!((h.x0 - 400.0).abs() < 3.0, "{h:?}");
    comprobar_qpdf(&salida);
}

#[test]
fn contenido_desbalanceado_no_deforma_firma() {
    // El contenido original deja un `cm` sin cerrar: la firma no debe heredarlo.
    let bytes = pdf_una_pagina("2 0 0 2 0 0 cm BT /F1 12 Tf 10 10 Td (grande) Tj ET", "", "", &[]);
    let (_d, salida, r) = firmar_simple(&bytes);
    r.unwrap();
    let (m, id) = abrir(&salida);
    let img = pixeles(&m, id, 0);
    assert!(oscuro(&img, 110, 310, 290, 370) > 0.95);
    assert!(oscuro(&img, 310, 300, 400, 380) < 0.01);
}

#[test]
fn firmado_guarda_incremental_sin_tocar_bytes() {
    let original = pdf_con_campos_de_firma("");
    let (_d, salida, r) = firmar_simple(&original);
    assert_eq!(r.unwrap(), ModoFirma::Incremental);
    let bytes = std::fs::read(&salida).unwrap();
    assert!(bytes.len() > original.len());
    assert!(bytes.starts_with(&original), "los bytes firmados quedan intactos");
    assert!(contar(&bytes[original.len()..], b"/Stamp") >= 1);
    let (m, id) = abrir(&salida);
    assert!(m.info(id).unwrap().firmas_digitales);
    let img = pixeles(&m, id, 0);
    assert!(oscuro(&img, 110, 310, 290, 370) > 0.95, "el sello se ve");
    // La fecha va en su propio sello (la búsqueda de MuPDF no mira las anotaciones): se comprueba que se ve.
    assert!(oscuro(&img, 100, 386, 200, 397) > 0.05, "la fecha también");
    assert!(oscuro(&img, 100, 400, 200, 420) < 0.01);
    comprobar_qpdf(&salida);
}

#[test]
fn firmar_cifrado_conserva_contrasena() {
    let (d, ruta) = escribir_tmp("c.pdf", &pdf_cifrado("secreto", "user"));
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    assert!(m.unlock(id, "user").unwrap());
    let salida = d.path().join("s.pdf");
    m.estampar(id, vec![png_prueba(20, 10, 0)], vec![Estampa { pagina: 0, rect: rect(10.0, 10.0, 50.0, 30.0), imagen: 0, rotacion: 0.0 }], vec![], salida.clone())
        .unwrap();
    let m2 = Engine::start();
    let a = m2.open(&salida).unwrap();
    assert!(a.locked, "la copia sigue pidiendo contraseña");
    assert!(m2.unlock(a.id, "user").unwrap());
    assert_eq!(m2.search(a.id, "secreto").unwrap().len(), 1);
}

#[test]
fn firmar_sobre_el_original() {
    let (_d, ruta) = escribir_tmp("a.pdf", &pdf_para_firmar());
    let (m, id) = abrir(&ruta);
    m.estampar(id, vec![png_prueba(20, 10, 0)], vec![Estampa { pagina: 0, rect: rect(10.0, 10.0, 50.0, 30.0), imagen: 0, rotacion: 0.0 }], vec![], ruta.clone())
        .unwrap();
    assert!(m.render(id, 0, 1.0).is_ok(), "el documento abierto sigue funcionando");
    let (m2, id2) = abrir(&ruta);
    assert!(oscuro(&pixeles(&m2, id2, 0), 12, 12, 48, 28) > 0.95);
}

#[test]
fn errores() {
    let (d, ruta) = escribir_tmp("a.pdf", &pdf_para_firmar());
    let (m, id) = abrir(&ruta);
    let salida = d.path().join("s.pdf");
    let e = |r: RectPt, p: u32| vec![Estampa { pagina: p, rect: r, imagen: 0, rotacion: 0.0 }];
    assert!(matches!(
        m.estampar(id, vec![b"no".to_vec()], e(rect(0.0, 0.0, 10.0, 10.0), 0), vec![], salida.clone()),
        Err(EngineError::Corrupt(_))
    ));
    assert!(matches!(
        m.estampar(id, vec![png_prueba(2, 2, 0)], e(rect(0.0, 0.0, 10.0, 10.0), 5), vec![], salida.clone()),
        Err(EngineError::PageOutOfRange { page: 5, count: 1 })
    ));
    assert!(matches!(m.estampar(id, vec![], vec![], vec![], salida.clone()), Err(EngineError::SinPaginas)));
    assert!(!salida.exists(), "ningún error deja un archivo");
}

/// Muestras para abrir a mano (Vista Previa, Acrobat): `cargo test -p ncs-pdf-core --test estampar -- --ignored`.
/// Quedan en `~/ncs-build/ncs-pdf/muestras-etapa3/`.
#[test]
#[ignore]
fn muestras_para_verificar_a_mano() {
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join("ncs-build/ncs-pdf/muestras-etapa3");
    std::fs::create_dir_all(&dir).unwrap();
    for (nombre, bytes) in [
        ("contrato", pdf_para_firmar()),
        ("ya-firmado", pdf_con_campos_de_firma("")),
        ("rotado", pdf_con_campos_de_firma("/Rotate 90")),
    ] {
        let origen = dir.join(format!("{nombre}.pdf"));
        std::fs::write(&origen, &bytes).unwrap();
        let (m, id) = abrir(&origen);
        let lugares = m.lugares_firma(id).unwrap();
        let estampas: Vec<_> = lugares.iter().map(|l| Estampa { pagina: l.pagina, rect: l.rect, imagen: 0, rotacion: 0.0 }).collect();
        let textos = lugares
            .iter()
            .map(|l| TextoFecha { pagina: l.pagina, x: l.rect.x0, y: l.rect.y1 + 12.0, tamano: 9.0, texto: "4 de diciembre de 2026".into() })
            .collect();
        let salida = dir.join(format!("{nombre}-firmado.pdf"));
        let modo = m.estampar(id, vec![png_prueba(300, 100, 10)], estampas, textos, salida.clone()).unwrap();
        comprobar_qpdf(&salida);
        println!("{}: {} lugares, {modo:?}", salida.display(), lugares.len());
    }
}

#[test]
fn recursos_heredados_indirectos_y_compartidos() {
    // `/Resources` indirecto en el árbol de páginas (heredado y compartido por 2 páginas) y `/Contents` en arreglo.
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 2 /Kids [4 0 R 6 0 R] /Resources 3 0 R /MediaBox [0 0 595 842] >>",
        "<< /Font << /F1 8 0 R >> /XObject << /NcsFirma0 9 0 R >> >>",
        "<< /Type /Page /Parent 2 0 R /Contents [5 0 R] >>",
        "<< /Length 34 >>\nstream\nBT /F1 12 Tf 72 720 Td (uno) Tj ET\nendstream",
        "<< /Type /Page /Parent 2 0 R /Contents 7 0 R >>",
        "<< /Length 34 >>\nstream\nBT /F1 12 Tf 72 720 Td (dos) Tj ET\nendstream",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream",
    ];
    let mut pdf = b"%PDF-1.7\n".to_vec();
    let mut offs = vec![];
    for (i, o) in objs.iter().enumerate() {
        offs.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let x = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());

    let (d, ruta) = escribir_tmp("h.pdf", &pdf);
    let (m, id) = abrir(&ruta);
    let salida = d.path().join("s.pdf");
    m.estampar(id, vec![png_prueba(20, 10, 0)], vec![Estampa { pagina: 0, rect: rect(100.0, 300.0, 300.0, 380.0), imagen: 0, rotacion: 0.0 }], vec![], salida.clone())
        .unwrap();
    comprobar_qpdf(&salida);
    let (m2, id2) = abrir(&salida);
    assert!(oscuro(&pixeles(&m2, id2, 0), 110, 310, 290, 370) > 0.95, "la firma, aunque ya existía un recurso con ese nombre");
    assert!(oscuro(&pixeles(&m2, id2, 1), 110, 310, 290, 370) < 0.01, "la otra página comparte los recursos y no cambia");
    assert_eq!(m2.search(id2, "uno").unwrap().len(), 1);
    assert_eq!(m2.search(id2, "dos").unwrap().len(), 1);
}

/// PDF certificado (firma de certificación DocMDP con `/P p`), con su campo firmado.
fn pdf_certificado(p: i32) -> Vec<u8> {
    let sig = format!(
        "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached /ByteRange [0 10 20 30] /Contents <3082> \
         /Reference [<< /Type /SigRef /TransformMethod /DocMDP /TransformParams << /Type /TransformParams /P {p} /V /1.2 >> >>] >>"
    );
    pdf_una_pagina(
        "BT /F1 12 Tf 72 720 Td (Certificado) Tj ET",
        "/Annots [6 0 R]",
        "/AcroForm << /Fields [6 0 R] /SigFlags 3 >> /Perms << /DocMDP 7 0 R >> ",
        &["<< /FT /Sig /T (Cert) /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /P 4 0 R /F 132 /V 7 0 R >>", &sig],
    )
}

#[test]
fn certificado_sin_cambios_permitidos_es_error() {
    for p in [1, 2] {
        let (_d, salida, r) = firmar_simple(&pdf_certificado(p));
        assert_eq!(r, Err(EngineError::Certificado), "P={p}");
        assert!(!salida.exists());
    }
    // P=3 permite anotaciones: se firma como sello incremental.
    let (_d, _s, r) = firmar_simple(&pdf_certificado(3));
    assert_eq!(r.unwrap(), ModoFirma::Incremental);
}

#[test]
fn contenido_quita_derechos_de_reader() {
    // /Perms /UR3 (funciones extendidas de Reader) deja de valer si cambia el contenido: Adobe avisa un error.
    let bytes = pdf_una_pagina("BT /F1 12 Tf 72 720 Td (formulario) Tj ET", "", "/Perms << /UR3 6 0 R >> ", &["<< /Type /Sig /Filter /Adobe.PPKLite /Reference [] >>"]);
    let (_d, salida, r) = firmar_simple(&bytes);
    assert_eq!(r.unwrap(), ModoFirma::Contenido);
    assert_eq!(contar(&std::fs::read(&salida).unwrap(), b"UR3"), 0);
}

/// Firma visual de un PDF cualquiera en sus lugares detectados, para verificar a mano (p. ej. con `pdfsig` un PDF
/// con una firma digital real): `NCS_ENTRADA=a.pdf NCS_SALIDA=b.pdf cargo test -p ncs-pdf-core --test estampar
/// -- --ignored archivo_externo`.
#[test]
#[ignore]
fn archivo_externo() {
    let (Ok(entrada), Ok(salida)) = (std::env::var("NCS_ENTRADA"), std::env::var("NCS_SALIDA")) else { return };
    let (m, id) = abrir(Path::new(&entrada));
    let lugares = m.lugares_firma(id).unwrap();
    assert!(!lugares.is_empty(), "sin lugares detectados");
    let estampas = lugares.iter().map(|l| Estampa { pagina: l.pagina, rect: l.rect, imagen: 0, rotacion: 0.0 }).collect();
    let modo = m.estampar(id, vec![png_prueba(300, 100, 10)], estampas, vec![], PathBuf::from(&salida)).unwrap();
    comprobar_qpdf(Path::new(&salida));
    println!("{salida}: {} lugares, {modo:?}", lugares.len());
}

/// Firma girada `grados` (horario, como se ve) en (100, 300)–(300, 380) de la página 0; devuelve la página
/// dibujada de la copia. La imagen es negra a la izquierda y transparente a la derecha.
fn firmar_girada(bytes: &[u8], grados: f32) -> (tempfile::TempDir, PathBuf, ModoFirma, (u32, u32, Vec<u8>)) {
    let (d, ruta) = escribir_tmp("contrato.pdf", bytes);
    let (m, id) = abrir(&ruta);
    let salida = d.path().join("contrato-firmado.pdf");
    let modo = m
        .estampar(
            id,
            vec![png_mitad(200, 80)],
            vec![Estampa { pagina: 0, rect: rect(100.0, 300.0, 300.0, 380.0), imagen: 0, rotacion: grados }],
            vec![],
            salida.clone(),
        )
        .unwrap();
    let (m2, id2) = abrir(&salida);
    let img = pixeles(&m2, id2, 0);
    (d, salida, modo, img)
}

#[test]
fn firma_girada_90_en_contenido() {
    // Centro (200, 340). Girada 90° a la derecha ocupa x 160–240, y 240–440; la mitad izquierda (negra) queda arriba.
    let (_d, salida, modo, img) = firmar_girada(&pdf_para_firmar(), 90.0);
    assert_eq!(modo, ModoFirma::Contenido);
    assert!(oscuro(&img, 165, 245, 235, 335) > 0.95, "la mitad negra arriba");
    assert!(oscuro(&img, 165, 345, 235, 435) < 0.01, "la mitad transparente abajo");
    assert!(oscuro(&img, 105, 305, 155, 375) < 0.01, "ya no está donde estaba sin girar");
    comprobar_qpdf(&salida);
}

#[test]
fn firma_girada_en_sello_y_en_pagina_rotada() {
    // Como sello (PDF ya firmado digitalmente), girada −90: la mitad negra queda abajo.
    let (_d, salida, modo, img) = firmar_girada(&pdf_con_campos_de_firma(""), -90.0);
    assert_eq!(modo, ModoFirma::Incremental);
    assert!(oscuro(&img, 165, 345, 235, 435) > 0.95, "la mitad negra abajo");
    assert!(oscuro(&img, 165, 245, 235, 335) < 0.01);
    comprobar_qpdf(&salida);
    // En una página con /Rotate 90 se ve igual que en una derecha.
    let rotada = pdf_una_pagina("BT /F1 12 Tf 100 700 Td (rotada) Tj ET", "/Rotate 90", "", &[]);
    let (_d, salida, _, img) = firmar_girada(&rotada, 90.0);
    assert!(oscuro(&img, 165, 245, 235, 335) > 0.95);
    assert!(oscuro(&img, 165, 345, 235, 435) < 0.01);
    comprobar_qpdf(&salida);
}

#[test]
fn firma_girada_libre_y_sello_con_su_caja() {
    // 45°: el sello debe tener una caja que contenga toda la firma girada (si no, el lector la recorta).
    let (_d, salida, _, img) = firmar_girada(&pdf_con_campos_de_firma(""), 45.0);
    // Centro (200, 340); la esquina superior izquierda (100, 300) girada 45° va a (157.6, 241.7) aprox.
    assert!(oscuro(&img, 150, 236, 166, 250) > 0.3, "la punta de arriba se ve (no está recortada)");
    assert!(oscuro(&img, 195, 335, 205, 345) > 0.5 || oscuro(&img, 180, 320, 200, 340) > 0.5, "el centro");
    let bytes = std::fs::read(&salida).unwrap();
    assert!(contar(&bytes, b"/Stamp") >= 1);
    comprobar_qpdf(&salida);
}

/// Muestras de las mejoras de la etapa 3 para abrir a mano: firmas giradas (0, 90, 30°) en el contenido y como
/// sellos, e iniciales en todas las hojas. Con `NCS_PDF_LARGO=<pdf>` mide además cuánto tarda la detección de
/// lugares (una página y todo el documento). En `~/ncs-build/ncs-pdf-mejoras-muestras/`:
/// `cargo test -p ncs-pdf-core --test estampar -- --ignored muestras_mejoras --nocapture`.
#[test]
#[ignore]
fn muestras_mejoras() {
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join("ncs-build/ncs-pdf-mejoras-muestras");
    std::fs::create_dir_all(&dir).unwrap();
    let tres = pdf_varias_paginas(&[CONTENIDO_CONTRATO, "BT /F1 12 Tf 72 700 Td (hoja 2) Tj ET", "BT /F1 12 Tf 72 700 Td (hoja 3) Tj ET"]);
    for (nombre, bytes) in [("contrato", tres), ("ya-firmado", pdf_con_campos_de_firma("")), ("rotado", pdf_con_campos_de_firma("/Rotate 90"))] {
        let origen = dir.join(format!("{nombre}.pdf"));
        std::fs::write(&origen, &bytes).unwrap();
        let (m, id) = abrir(&origen);
        let info = m.info(id).unwrap();
        let mut estampas: Vec<_> = [0.0, 90.0, 30.0]
            .iter()
            .enumerate()
            .map(|(k, g)| Estampa { pagina: 0, rect: rect(80.0 + 150.0 * k as f32, 420.0, 200.0 + 150.0 * k as f32, 460.0), imagen: 0, rotacion: *g })
            .collect();
        for (p, t) in info.pages.iter().enumerate() {
            estampas.push(Estampa { pagina: p as u32, rect: rect(t.width - 98.0, t.height - 63.0, t.width - 28.0, t.height - 28.0), imagen: 1, rotacion: 0.0 });
        }
        let salida = dir.join(format!("{nombre}-firmado.pdf"));
        let modo = m.estampar(id, vec![png_mitad(300, 100), png_prueba(200, 100, 10)], estampas, vec![], salida.clone()).unwrap();
        comprobar_qpdf(&salida);
        let id2 = m.open(&salida).unwrap().id;
        println!("{}: {modo:?}, lugares antes {} y después {}", salida.display(), m.lugares_firma(id).unwrap().len(), m.lugares_firma(id2).unwrap().len());
    }
    if let Ok(largo) = std::env::var("NCS_PDF_LARGO") {
        let (m, id) = abrir(Path::new(&largo));
        let t = std::time::Instant::now();
        let una = m.lugares_firma_paginas(id, 0, 4).unwrap();
        let primeras = t.elapsed();
        let todas = m.lugares_firma(id).unwrap();
        println!("{largo}: 4 páginas en {primeras:?} ({} lugares); todas en {:?} ({} lugares)", una.len(), t.elapsed(), todas.len());
        for l in &todas {
            println!("  p{} {:?} «{}» {:?}", l.pagina + 1, l.tipo, l.etiqueta, l.rect);
        }
    }
}

/// Regresión (prueba de humo, etapa 7): la imagen de la firma se guardaba sin comprimir (1600 × 600 px RGBA →
/// ~3,8 MB en cada copia firmada), en el contenido y en el guardado incremental.
#[test]
fn imagen_de_firma_comprimida() {
    for (original, modo) in [(pdf_para_firmar(), ModoFirma::Contenido), (pdf_con_campos_de_firma(""), ModoFirma::Incremental)] {
        let (d, ruta) = escribir_tmp("c.pdf", &original);
        let (m, id) = abrir(&ruta);
        let salida = d.path().join("s.pdf");
        let estampa = Estampa { pagina: 0, rect: rect(100.0, 300.0, 300.0, 380.0), imagen: 0, rotacion: 0.0 };
        assert_eq!(m.estampar(id, vec![png_prueba(1600, 600, 10)], vec![estampa], vec![], salida.clone()).unwrap(), modo);
        let largo = std::fs::metadata(&salida).unwrap().len() as usize - original.len();
        assert!(largo < 200 * 1024, "{modo:?}: {largo} bytes agregados: la imagen va sin comprimir");
        let (m2, id2) = abrir(&salida);
        assert!(oscuro(&pixeles(&m2, id2, 0), 110, 310, 290, 370) > 0.9, "{modo:?}: la firma se ve");
        comprobar_qpdf(&salida);
    }
}
