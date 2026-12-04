// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Preparación de la actualización de una firma digital (sin criptografía: un CMS falso alcanza).

mod common;

use ncs_pdf_core::{completar_firma, AparienciaFirma, CampoDigital, Engine, EngineError, FirmaPreparada, RectPt};

const CUANDO: &str = "D:20261204120000Z";
/// Un «CMS» falso: una SEQUENCE DER con relleno.
const CMS_FALSO: [u8; 8] = [0x30, 0x06, 0x02, 0x01, 0x01, 0x04, 0x01, 0xAA];

fn abrir(bytes: &[u8]) -> (Engine, ncs_pdf_core::DocId, tempfile::TempDir) {
    let (dir, ruta) = common::escribir_tmp("doc.pdf", bytes);
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    (m, id, dir)
}

/// Prepara, completa con el CMS falso y devuelve el resultado.
fn firmar_falso(m: &Engine, id: ncs_pdf_core::DocId, campo: CampoDigital) -> (FirmaPreparada, Vec<u8>) {
    let mut p = m.preparar_firma(id, campo, "José Pérez".into(), CUANDO.into(), 4096).unwrap();
    let antes = p.clone();
    completar_firma(&mut p, &CMS_FALSO).unwrap();
    (antes, p.bytes)
}

fn comprobar_qpdf(bytes: &[u8]) {
    let (_d, ruta) = common::escribir_tmp("firmado.pdf", bytes);
    if let Some((ok, texto)) = common::qpdf_check(&ruta) {
        assert!(ok, "qpdf --check: {texto}");
    }
}

fn comprobar_qpdf_con_contrasena(bytes: &[u8], contrasena: &str) {
    let (_d, ruta) = common::escribir_tmp("firmado.pdf", bytes);
    let Some(qpdf) = ["/opt/homebrew/bin/qpdf", "/usr/local/bin/qpdf"].into_iter().find(|p| std::path::Path::new(p).exists()) else { return };
    let out = std::process::Command::new(qpdf).arg(format!("--password={contrasena}")).arg("--check").arg(&ruta).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stdout));
}

#[test]
fn prepara_invisible() {
    let original = common::pdf_para_firmar();
    let (m, id, _d) = abrir(&original);
    let (p, firmado) = firmar_falso(&m, id, CampoDigital::default());
    assert!(firmado.starts_with(&original));
    let [a, b, c, d] = p.byte_range;
    assert_eq!(a, 0);
    assert_eq!(firmado[b as usize], b'<');
    assert_eq!(firmado[c as usize - 1], b'>');
    assert_eq!(c + d, firmado.len() as u64);
    assert_eq!(p.contents, (b as usize + 1, c as usize - 1));
    assert_eq!(p.capacidad(), 4096);
    // El ByteRange escrito es el calculado.
    let texto = String::from_utf8_lossy(&firmado[original.len()..]).to_string();
    assert!(texto.contains(&format!("/ByteRange[0 {b} {c} {d}")), "{texto}");
    assert!(texto.contains("/SubFilter/ETSI.CAdES.detached"));

    let crudas = m.firmas_crudas_de_bytes(firmado.clone()).unwrap();
    assert_eq!(crudas.len(), 1);
    assert_eq!(crudas[0].contents, CMS_FALSO);
    assert_eq!(crudas[0].byte_range, vec![a, b, c, d]);
    assert_eq!(crudas[0].nombre.as_deref(), Some("José Pérez"));
    assert_eq!(crudas[0].m.as_deref(), Some(CUANDO));
    assert!(!crudas[0].visible);
    comprobar_qpdf(&firmado);
}

#[test]
fn prepara_visible_con_imagen_y_texto() {
    let original = common::pdf_para_firmar();
    let (m, id, _d) = abrir(&original);
    let rect = RectPt { x0: 300.0, y0: 500.0, x1: 500.0, y1: 600.0 };
    let campo = CampoDigital {
        nombre_campo: None,
        apariencia: Some(AparienciaFirma {
            pagina: 0,
            rect,
            imagen: Some(common::png_prueba(120, 60, 0)),
            lineas: vec!["Firmado digitalmente por José Pérez".into(), "4-12-2026 12:00".into()],
        }),
    };
    let (_p, firmado) = firmar_falso(&m, id, campo);
    let (_d2, ruta) = common::escribir_tmp("v.pdf", &firmado);
    let m2 = Engine::start();
    let id2 = m2.open(&ruta).unwrap().id;
    let img = common::pixeles(&m2, id2, 0);
    // La imagen va arriba (zona central del rect, fuera de la banda de texto) y fuera del rect, blanco.
    assert!(common::oscuro(&img, 360, 510, 440, 560) > 0.5, "imagen");
    assert!(common::oscuro(&img, 520, 500, 580, 600) < 0.01, "fuera");
    // El texto, en la banda de abajo del rect.
    assert!(common::oscuro(&img, 300, 575, 500, 600) > 0.02, "texto");
    let crudas = m2.firmas_crudas(id2).unwrap();
    assert!(crudas[0].visible);
    assert_eq!(crudas[0].pagina, Some(0));
    comprobar_qpdf(&firmado);
}

#[test]
fn pagina_rotada_apariencia_derecha() {
    let original = common::pdf_rotado(90);
    let (m, id, _d) = abrir(&original);
    let rect = RectPt { x0: 100.0, y0: 100.0, x1: 400.0, y1: 160.0 };
    let campo = CampoDigital {
        nombre_campo: None,
        apariencia: Some(AparienciaFirma { pagina: 0, rect, imagen: None, lineas: vec!["Firmado digitalmente por Ana".into()] }),
    };
    let (_p, firmado) = firmar_falso(&m, id, campo);
    let (_d2, ruta) = common::escribir_tmp("r.pdf", &firmado);
    let m2 = Engine::start();
    let id2 = m2.open(&ruta).unwrap().id;
    let img = common::pixeles(&m2, id2, 0);
    assert_eq!((img.0, img.1), (842, 595));
    // El texto ocupa el ancho del rect en una franja baja: horizontal en la vista.
    assert!(common::oscuro(&img, 100, 100, 400, 160) > 0.003, "texto dentro");
    let filas_con_tinta = (100..160).filter(|y| common::oscuro(&img, 100, *y, 400, y + 1) > 0.0).count();
    let cols_con_tinta = (100..400).filter(|x| common::oscuro(&img, *x, 100, x + 1, 160) > 0.0).count();
    assert!(cols_con_tinta > filas_con_tinta * 3, "horizontal: {cols_con_tinta} columnas, {filas_con_tinta} filas");
}

#[test]
fn usa_campo_existente() {
    let original = common::pdf_con_campos_de_firma("");
    let (m, id, _d) = abrir(&original);
    let campo = CampoDigital { nombre_campo: Some("Firma cliente".into()), apariencia: None };
    let (_p, firmado) = firmar_falso(&m, id, campo);
    let crudas = m.firmas_crudas_de_bytes(firmado.clone()).unwrap();
    let nombres: Vec<_> = crudas.iter().map(|c| c.campo.as_str()).collect();
    assert!(nombres.contains(&"Firma cliente"), "{nombres:?}");
    // No se creó otro campo: siguen siendo dos widgets de firma.
    let texto = String::from_utf8_lossy(&firmado[original.len()..]).to_string();
    assert!(!texto.contains("/T(Firma 1)"), "{texto}");
    comprobar_qpdf(&firmado);
}

#[test]
fn campo_inexistente_es_error() {
    let (m, id, _d) = abrir(&common::pdf_con_campos_de_firma(""));
    let campo = CampoDigital { nombre_campo: Some("Firma empresa".into()), apariencia: None }; // ya firmado
    let r = m.preparar_firma(id, campo, "x".into(), CUANDO.into(), 4096);
    assert_eq!(r.unwrap_err(), EngineError::CampoFirma);
}

#[test]
fn prepara_cifrado_sin_cifrar_contents() {
    let original = common::pdf_cifrado("Hola", "abc");
    let (m, id, _d) = abrir(&original);
    assert!(m.unlock(id, "abc").unwrap());
    let (_p, firmado) = firmar_falso(&m, id, CampoDigital::default());
    assert!(firmado.starts_with(&original));
    // El CMS va tal cual (sin cifrar) en el archivo.
    let hex: String = CMS_FALSO.iter().map(|b| format!("{b:02X}")).collect();
    assert!(String::from_utf8_lossy(&firmado).contains(&format!("<{hex}000")));
    let (_d2, ruta) = common::escribir_tmp("c.pdf", &firmado);
    let m2 = Engine::start();
    let id2 = m2.open(&ruta).unwrap().id;
    assert!(m2.unlock(id2, "abc").unwrap());
    let crudas = m2.firmas_crudas(id2).unwrap();
    assert_eq!(crudas[0].contents, CMS_FALSO);
    assert_eq!(crudas[0].nombre.as_deref(), Some("José Pérez"));
    comprobar_qpdf_con_contrasena(&firmado, "abc");
}

#[test]
fn segunda_firma_conserva_primera() {
    let original = common::pdf_para_firmar();
    let (m, id, _d) = abrir(&original);
    let (p1, uno) = firmar_falso(&m, id, CampoDigital::default());
    let (m2, id2, _d2) = abrir(&uno);
    let (_p2, dos) = firmar_falso(&m2, id2, CampoDigital::default());
    assert!(dos.starts_with(&uno));
    let crudas = m2.firmas_crudas_de_bytes(dos.clone()).unwrap();
    assert_eq!(crudas.len(), 2);
    let primera = crudas.iter().find(|c| c.byte_range == p1.byte_range.to_vec()).expect("la primera sigue igual");
    assert_ne!(primera.campo, crudas.iter().find(|c| c.byte_range != p1.byte_range.to_vec()).unwrap().campo);
    comprobar_qpdf(&dos);
}

#[test]
fn certificado_p1_es_error() {
    let original = common::pdf_una_pagina(
        "BT /F1 12 Tf 72 720 Td (Certificado) Tj ET",
        "",
        "/Perms << /DocMDP 6 0 R >> ",
        &["<< /Type /Sig /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 1 /V /1.2 >> >>] >>"],
    );
    let (m, id, _d) = abrir(&original);
    let r = m.preparar_firma(id, CampoDigital::default(), "x".into(), CUANDO.into(), 4096);
    assert_eq!(r.unwrap_err(), EngineError::Certificado);
}

#[test]
fn certificado_p2_sin_campo_es_error() {
    let original = common::pdf_una_pagina(
        "BT /F1 12 Tf 72 720 Td (Certificado) Tj ET",
        "",
        "/Perms << /DocMDP 6 0 R >> ",
        &["<< /Type /Sig /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 2 /V /1.2 >> >>] >>"],
    );
    let (m, id, _d) = abrir(&original);
    assert_eq!(m.preparar_firma(id, CampoDigital::default(), "x".into(), CUANDO.into(), 4096).unwrap_err(), EngineError::CertificadoSoloCampos);
}

#[test]
fn reserva_chica_es_error() {
    let (m, id, _d) = abrir(&common::pdf_para_firmar());
    let mut p = m.preparar_firma(id, CampoDigital::default(), "x".into(), CUANDO.into(), 4).unwrap();
    assert_eq!(completar_firma(&mut p, &CMS_FALSO).unwrap_err(), EngineError::ReservaChica);
}

#[test]
fn dss_incremental() {
    let original = common::pdf_para_firmar();
    let (m, id, _d) = abrir(&original);
    let (_p, firmado) = firmar_falso(&m, id, CampoDigital::default());
    let con_dss = m.agregar_dss(firmado.clone(), None, vec![vec![0x30, 1, 2]], vec![vec![0x30, 3, 4]], vec![vec![0x30, 5, 6]]).unwrap();
    assert!(con_dss.starts_with(&firmado));
    let texto = String::from_utf8_lossy(&con_dss[firmado.len()..]).to_string();
    assert!(texto.contains("/DSS"), "{texto}");
    assert!(texto.contains("/Certs") && texto.contains("/OCSPs") && texto.contains("/CRLs"), "{texto}");
    // Un segundo DSS se une al primero.
    let mas = m.agregar_dss(con_dss.clone(), None, vec![vec![0x30, 7, 8]], vec![], vec![]).unwrap();
    let (_d3, ruta) = common::escribir_tmp("dss.pdf", &mas);
    let m3 = Engine::start();
    let id3 = m3.open(&ruta).unwrap().id;
    assert_eq!(m3.dss_cantidades(id3).unwrap(), (2, 1, 1));
    comprobar_qpdf(&mas);
}

/// Firma envuelta: lo que hay entre los dos tramos del `/ByteRange` debe ser exactamente `<hex>` (si no, alguien pudo
/// esconder bytes junto al CMS) y coincidir con `/Contents`.
#[test]
fn contenido_envuelto_no_se_acepta() {
    let original = common::pdf_para_firmar();
    let (m, id, _d) = abrir(&original);
    let (p, firmado) = firmar_falso(&m, id, CampoDigital::default());
    let [_, b, c, _] = p.byte_range.map(|x| x as usize);
    // Un carácter que no es hexadecimal en el relleno.
    let mut malo = firmado.clone();
    malo[c - 10] = b'Z';
    assert!(m.firmas_crudas_de_bytes(malo).unwrap()[0].contents.is_empty());
    // El hueco no empieza en `<`.
    let mut malo = firmado.clone();
    malo.swap(b, b + 1);
    assert!(m.firmas_crudas_de_bytes(malo).unwrap()[0].contents.is_empty());
    // Distinto de `/Contents` del diccionario: se cambia un dígito del relleno por otro dígito.
    let mut malo = firmado.clone();
    malo[c - 10] = b'1';
    // (el diccionario y el hueco son los mismos bytes en un archivo así: siguen iguales, se acepta)
    assert_eq!(m.firmas_crudas_de_bytes(malo).unwrap()[0].contents, CMS_FALSO);
}

/// Un campo dentro de otro (nombres con punto, como los formularios de LiveCycle) se firma por su nombre completo,
/// que es el que dan los lugares detectados.
#[test]
fn campo_anidado_por_nombre_completo() {
    let original = common::pdf_una_pagina(
        "BT /F1 12 Tf 72 720 Td (Formulario) Tj ET",
        "/Annots [7 0 R]",
        "/AcroForm << /Fields [6 0 R] /SigFlags 3 >> ",
        &[
            "<< /T (form1[0]) /Kids [7 0 R] >>",
            "<< /FT /Sig /T (Firma1[0]) /Parent 6 0 R /Type /Annot /Subtype /Widget /Rect [300 100 500 150] /P 4 0 R /F 4 >>",
        ],
    );
    let (m, id, _d) = abrir(&original);
    let lugares = m.lugares_firma(id).unwrap();
    assert_eq!(lugares[0].campo.as_deref(), Some("form1[0].Firma1[0]"));
    let campo = CampoDigital { nombre_campo: lugares[0].campo.clone(), apariencia: None };
    let (_p, firmado) = firmar_falso(&m, id, campo);
    let crudas = m.firmas_crudas_de_bytes(firmado.clone()).unwrap();
    assert_eq!(crudas.len(), 1);
    assert_eq!(crudas[0].campo, "form1[0].Firma1[0]");
    comprobar_qpdf(&firmado);
}

/// DocMDP P=2 (solo llenar formularios y firmar): se firma en un campo existente, no se agregan campos nuevos.
#[test]
fn certificado_p2_solo_en_campo_existente() {
    let original = common::pdf_una_pagina(
        "BT /F1 12 Tf 72 720 Td (Certificado) Tj ET",
        "/Annots [7 0 R]",
        "/Perms << /DocMDP 6 0 R >> /AcroForm << /Fields [7 0 R] >> ",
        &[
            "<< /Type /Sig /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 2 /V /1.2 >> >>] >>",
            "<< /FT /Sig /T (Firma cliente) /Type /Annot /Subtype /Widget /Rect [300 100 500 150] /P 4 0 R /F 4 >>",
        ],
    );
    let (m, id, _d) = abrir(&original);
    let r = m.preparar_firma(id, CampoDigital::default(), "x".into(), CUANDO.into(), 4096);
    assert_eq!(r.unwrap_err(), EngineError::CertificadoSoloCampos);
    let campo = CampoDigital { nombre_campo: Some("Firma cliente".into()), apariencia: None };
    let (_p, firmado) = firmar_falso(&m, id, campo);
    // En el campo existente también queda /SigFlags 3.
    let texto = String::from_utf8_lossy(&firmado[original.len()..]).to_string();
    assert!(texto.contains("/SigFlags 3"), "{texto}");
}

/// Regresión (prueba de humo, etapa 7): la imagen de la apariencia se guardaba sin comprimir (1600 × 600 px RGBA →
/// ~3,8 MB en la actualización).
#[test]
fn imagen_de_apariencia_comprimida() {
    let original = common::pdf_para_firmar();
    let (m, id, _d) = abrir(&original);
    let campo = CampoDigital {
        nombre_campo: None,
        apariencia: Some(AparienciaFirma {
            pagina: 0,
            rect: RectPt { x0: 300.0, y0: 500.0, x1: 500.0, y1: 600.0 },
            imagen: Some(common::png_prueba(1600, 600, 10)),
            lineas: vec!["Firmado digitalmente por José Pérez".into()],
        }),
    };
    let (_p, firmado) = firmar_falso(&m, id, campo);
    let agregado = firmado.len() - original.len();
    assert!(agregado < 200 * 1024, "{agregado} bytes agregados: la imagen va sin comprimir");
    let (_d2, ruta) = common::escribir_tmp("v.pdf", &firmado);
    let m2 = Engine::start();
    let id2 = m2.open(&ruta).unwrap().id;
    assert!(common::oscuro(&common::pixeles(&m2, id2, 0), 360, 510, 440, 560) > 0.5, "imagen");
    assert_eq!(m2.firmas_crudas(id2).unwrap()[0].contents, CMS_FALSO);
    comprobar_qpdf(&firmado);
}
