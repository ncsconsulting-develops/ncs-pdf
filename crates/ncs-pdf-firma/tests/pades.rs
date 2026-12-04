// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! PAdES de punta a punta, validado con herramientas independientes (pdfsig, qpdf y pyHanko, si están).

mod common;

use ncs_pdf_core::{AparienciaFirma, CampoDigital, DocId, Engine, RectPt};
use ncs_pdf_firma::pades::{firmar_documento, Aviso, Nivel, OpcionesFirma};
use ncs_pdf_firma::p12::ArchivoP12;
use ncs_pdf_firma::red::{Red, RedHttp, SinRed};
use ncs_pdf_firma::verificar::{verificar, Confianza, Integridad};
use ncs_pdf_firma::ErrorFirma;
use zeroize::Zeroizing;

fn abrir(bytes: &[u8], contrasena: Option<&str>) -> (Engine, DocId, tempfile::TempDir) {
    let d = tempfile::tempdir().unwrap();
    let ruta = d.path().join("doc.pdf");
    std::fs::write(&ruta, bytes).unwrap();
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    if let Some(c) = contrasena {
        assert!(m.unlock(id, c).unwrap());
    }
    (m, id, d)
}

fn p12(pki: &common::Pki, hoja: &str) -> ArchivoP12 {
    ArchivoP12::abrir(&pki.p12(hoja, "aes"), &Zeroizing::new(common::CLAVE_P12.into())).unwrap()
}

fn opciones(tsa: Option<String>, ltv: bool) -> OpcionesFirma {
    OpcionesFirma { tsa, ltv, campo: CampoDigital::default(), reserva: None }
}

/// Verifica con NCS PDF (abriendo el resultado de nuevo).
fn verificar_bytes(pki: &common::Pki, bytes: &[u8], contrasena: Option<&str>) -> Vec<ncs_pdf_firma::verificar::EstadoFirma> {
    let (m, id, _d) = abrir(bytes, contrasena);
    let crudas = m.firmas_crudas(id).unwrap();
    verificar(bytes, &crudas, m.dss_cantidades(id).unwrap(), &[pki.cert("raiz")])
}

fn comprobar_validadores(v: &common::Validacion, firmas: usize) {
    if let Some(t) = &v.pdfsig {
        assert_eq!(t.matches("Signature is Valid").count(), firmas, "pdfsig:\n{t}");
        assert!(t.contains("ETSI.CAdES.detached"), "pdfsig:\n{t}");
    }
    if let Some((ok, t)) = &v.qpdf {
        assert!(ok, "qpdf:\n{t}");
    }
    if let Some((ok, t)) = &v.pyhanko {
        assert!(ok, "pyHanko:\n{t}");
        assert_eq!(t.matches("The signature is judged VALID").count(), firmas, "pyHanko:\n{t}");
        assert!(!t.contains("INVALID") && !t.contains("not trusted"), "pyHanko:\n{t}");
    }
}

#[test]
fn b_b_rsa() {
    let Some(pki) = common::pki_o_saltear("b_b_rsa") else { return };
    for hoja in ["rsa2048", "rsa3072"] {
        let (m, id, _d) = abrir(&common::pdf_simple("Contrato B-B", false), None);
        let r = firmar_documento(&m, id, &mut p12(pki, hoja), &SinRed, opciones(None, false)).unwrap();
        assert_eq!(r.nivel, Nivel::BB);
        assert!(r.avisos.is_empty());
        let e = &verificar_bytes(pki, &r.bytes, None)[0];
        assert_eq!(e.integridad, Integridad::Intacta);
        assert!(e.cubre_todo);
        assert_eq!(e.nivel.as_deref(), Some("B-B"));
        assert_eq!(e.confianza, Confianza::Confiable);
        let v = common::validar(pki, &format!("b-b-{hoja}"), &r.bytes, None, &["validate", "--no-revocation-check"]);
        comprobar_validadores(&v, 1);
        if let Some(t) = &v.pdfsig {
            assert!(t.contains("Total document signed"), "{t}");
        }
    }
}

#[test]
fn b_b_ecdsa() {
    let Some(pki) = common::pki_o_saltear("b_b_ecdsa") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Contrato ECDSA", false), None);
    let r = firmar_documento(&m, id, &mut p12(pki, "ec256"), &SinRed, opciones(None, false)).unwrap();
    assert_eq!(verificar_bytes(pki, &r.bytes, None)[0].integridad, Integridad::Intacta);
    comprobar_validadores(&common::validar(pki, "b-b-ecdsa", &r.bytes, None, &["validate", "--no-revocation-check"]), 1);
}

#[test]
fn b_t_con_tsa_local() {
    let Some(pki) = common::pki_o_saltear("b_t") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Contrato B-T", false), None);
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &RedHttp::default(), opciones(Some(pki.url("tsa")), false)).unwrap();
    assert_eq!(r.nivel, Nivel::BT);
    let e = &verificar_bytes(pki, &r.bytes, None)[0];
    assert_eq!(e.sello_valido, Some(true));
    assert_eq!(e.sello_confiable, Some(true));
    assert!(e.hora_sello.is_some());
    // Sin la raíz de prueba como ancla, la TSA no es de confianza y su hora no se usa.
    let (m2, id2, _d2) = abrir(&r.bytes, None);
    let sin = &verificar(&r.bytes, &m2.firmas_crudas(id2).unwrap(), (0, 0, 0), &[])[0];
    assert_eq!(sin.sello_confiable, Some(false));
    assert_eq!(e.nivel.as_deref(), Some("B-T"));
    let v = common::validar(pki, "b-t", &r.bytes, None, &["validate", "--no-revocation-check"]);
    comprobar_validadores(&v, 1);
    if let Some((_, t)) = &v.pyhanko {
        assert!(t.to_lowercase().contains("timestamp"), "{t}");
    }
}

#[test]
fn b_lt_con_ocsp_local() {
    let Some(pki) = common::pki_o_saltear("b_lt") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Contrato B-LT", false), None);
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &RedHttp::default(), opciones(Some(pki.url("tsa")), true)).unwrap();
    assert_eq!(r.nivel, Nivel::BLt, "{:?}", r.avisos);
    assert!(r.avisos.is_empty(), "{:?}", r.avisos);
    let e = &verificar_bytes(pki, &r.bytes, None)[0];
    assert_eq!(e.nivel.as_deref(), Some("B-LT"));
    assert_eq!(e.validacion_despues, 1);
    assert_eq!(e.otros_cambios_despues, 0);
    // pyHanko AdES (exige información de revocación; valida con la que trae el archivo).
    let v = common::validar(pki, "b-lt", &r.bytes, None, &["validate", "--no-revocation-check"]);
    comprobar_validadores(&v, 1);
    // El /DSS alcanza para validar el firmante y la TSA sin red, con revocación obligatoria (pyhanko-certvalidator).
    if let Some(t) = common::validar_dss(pki, "b-lt") {
        assert!(t.contains("DSS OK"), "{t}");
        assert_eq!(t.matches("válido sin red").count(), 2, "{t}");
    }
}

#[test]
fn dos_firmas_seguidas_validas() {
    let Some(pki) = common::pki_o_saltear("dos_firmas") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Contrato con dos firmas", false), None);
    let uno = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &SinRed, opciones(None, false)).unwrap();
    let (m2, id2, _d2) = abrir(&uno.bytes, None);
    let dos = firmar_documento(&m2, id2, &mut p12(pki, "ec256"), &SinRed, opciones(None, false)).unwrap();
    assert!(dos.bytes.starts_with(&uno.bytes));
    let es = verificar_bytes(pki, &dos.bytes, None);
    assert_eq!(es.len(), 2);
    assert!(es.iter().all(|e| e.integridad == Integridad::Intacta));
    let primera = es.iter().find(|e| !e.cubre_todo).expect("la primera ya no cubre todo");
    assert_eq!(primera.firmas_despues, 1);
    assert_eq!(primera.otros_cambios_despues, 0);
    comprobar_validadores(&common::validar(pki, "dos-firmas", &dos.bytes, None, &["validate", "--no-revocation-check"]), 2);
}

#[test]
fn firma_sobre_xref_en_flujo() {
    let Some(pki) = common::pki_o_saltear("xref_en_flujo") else { return };
    let Some(original) = common::con_qpdf(&common::pdf_simple("Contrato comprimido", false), &["--object-streams=generate"]) else { return };
    assert!(String::from_utf8_lossy(&original).contains("/XRef"));
    let (m, id, _d) = abrir(&original, None);
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &SinRed, opciones(None, false)).unwrap();
    assert!(r.bytes.starts_with(&original));
    assert_eq!(verificar_bytes(pki, &r.bytes, None)[0].integridad, Integridad::Intacta);
    comprobar_validadores(&common::validar(pki, "xref-en-flujo", &r.bytes, None, &["validate", "--no-revocation-check"]), 1);
}

#[test]
fn firma_cifrado_valida() {
    let Some(pki) = common::pki_o_saltear("cifrado") else { return };
    let Some(original) = common::con_qpdf(&common::pdf_simple("Contrato cifrado", false), &["--encrypt", "abc", "propietario", "256", "--"]) else { return };
    let (m, id, _d) = abrir(&original, Some("abc"));
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &SinRed, opciones(None, false)).unwrap();
    assert_eq!(verificar_bytes(pki, &r.bytes, Some("abc"))[0].integridad, Integridad::Intacta);
    comprobar_validadores(&common::validar(pki, "cifrado", &r.bytes, Some("abc"), &["validate", "--no-revocation-check"]), 1);
}

#[test]
fn visible_en_campo_detectado() {
    let Some(pki) = common::pki_o_saltear("visible") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Contrato con campo", true), None);
    let campo = CampoDigital {
        nombre_campo: Some("Firma cliente".into()),
        apariencia: Some(AparienciaFirma {
            pagina: 0,
            rect: RectPt { x0: 300.0, y0: 692.0, x1: 500.0, y1: 742.0 },
            imagen: None,
            lineas: vec!["Firmado digitalmente por José Pérez Prueba".into(), "2026-12-04 12:00 UTC".into()],
        }),
    };
    let op = OpcionesFirma { tsa: None, ltv: false, campo, reserva: None };
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &SinRed, op).unwrap();
    let e = &verificar_bytes(pki, &r.bytes, None)[0];
    assert_eq!(e.campo, "Firma cliente");
    assert!(e.visible);
    comprobar_validadores(&common::validar(pki, "visible", &r.bytes, None, &["validate", "--no-revocation-check"]), 1);
}

#[test]
fn reserva_chica_se_reintenta() {
    let Some(pki) = common::pki_o_saltear("reserva") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Reserva", false), None);
    let op = OpcionesFirma { reserva: Some(64), ..opciones(None, false) };
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &SinRed, op).unwrap();
    assert_eq!(verificar_bytes(pki, &r.bytes, None)[0].integridad, Integridad::Intacta);
}

/// Red que solo deja pasar la TSA.
struct SoloTsa(RedHttp);
impl Red for SoloTsa {
    fn post(&self, url: &str, tipo: &str, cuerpo: &[u8]) -> Result<Vec<u8>, ErrorFirma> {
        if url.ends_with("/tsa") { self.0.post(url, tipo, cuerpo) } else { Err(ErrorFirma::Red("caído".into())) }
    }
    fn get(&self, _: &str) -> Result<Vec<u8>, ErrorFirma> {
        Err(ErrorFirma::Red("caído".into()))
    }
}

#[test]
fn ltv_falla_queda_b_t_con_aviso() {
    let Some(pki) = common::pki_o_saltear("ltv_falla") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("LTV caído", false), None);
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &SoloTsa(RedHttp::default()), opciones(Some(pki.url("tsa")), true)).unwrap();
    assert_eq!(r.nivel, Nivel::BT);
    assert!(r.avisos.iter().any(|a| matches!(a, Aviso::LtvIncompleto(_))), "{:?}", r.avisos);
    assert_eq!(verificar_bytes(pki, &r.bytes, None)[0].integridad, Integridad::Intacta);
}

#[test]
fn tsa_caida_queda_b_b_con_aviso() {
    let Some(pki) = common::pki_o_saltear("tsa_caida_bb") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("TSA caída", false), None);
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &SinRed, opciones(Some(pki.url("tsa")), false)).unwrap();
    assert_eq!(r.nivel, Nivel::BB);
    assert!(matches!(r.avisos.as_slice(), [Aviso::TsaFallo(_)]), "{:?}", r.avisos);
}

/// Red que hace fallar la prueba si alguien la usa.
struct Prohibida;
impl Red for Prohibida {
    fn post(&self, url: &str, _: &str, _: &[u8]) -> Result<Vec<u8>, ErrorFirma> {
        panic!("se intentó usar la red: {url}")
    }
    fn get(&self, url: &str) -> Result<Vec<u8>, ErrorFirma> {
        panic!("se intentó usar la red: {url}")
    }
}

#[test]
fn sin_tsa_no_toca_la_red() {
    let Some(pki) = common::pki_o_saltear("sin_red") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Sin red", false), None);
    for tsa in [None, Some("   ".to_string())] {
        let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &Prohibida, opciones(tsa, false)).unwrap();
        assert_eq!(r.nivel, Nivel::BB);
    }
}

#[test]
fn byte_cambiado_es_alterada() {
    let Some(pki) = common::pki_o_saltear("alterada") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Contrato original", false), None);
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &SinRed, opciones(None, false)).unwrap();
    let mut b = r.bytes.clone();
    let i = b.windows(8).position(|w| w == b"original").unwrap();
    b[i] = b'O';
    assert_eq!(verificar_bytes(pki, &b, None)[0].integridad, Integridad::Alterada);
}

#[test]
fn sin_ancla_no_es_confiable() {
    let Some(pki) = common::pki_o_saltear("no_confiable") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Contrato", false), None);
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &SinRed, opciones(None, false)).unwrap();
    let (m2, id2, _d2) = abrir(&r.bytes, None);
    let e = &verificar(&r.bytes, &m2.firmas_crudas(id2).unwrap(), (0, 0, 0), &[])[0];
    assert_eq!(e.integridad, Integridad::Intacta);
    assert!(matches!(e.confianza, Confianza::NoConfiable(_)), "{:?}", e.confianza);
}

#[test]
fn bytes_agregados_sin_eof_son_un_cambio() {
    let Some(pki) = common::pki_o_saltear("agregados") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Contrato", false), None);
    let r = firmar_documento(&m, id, &mut p12(pki, "rsa2048"), &SinRed, opciones(None, false)).unwrap();
    let mut b = r.bytes.clone();
    b.extend_from_slice(b"\n1 0 obj\n<</Type/Catalog/Pages 2 0 R/OpenAction 9 0 R>>\nendobj\n");
    let e = &verificar(&b, &m.firmas_crudas_de_bytes(r.bytes.clone()).unwrap(), (0, 0, 0), &[pki.cert("raiz")])[0];
    assert_eq!(e.integridad, Integridad::Intacta);
    assert!(!e.cubre_todo);
    assert_eq!(e.otros_cambios_despues, 1);
}

#[test]
fn certificado_revocado_no_se_firma() {
    let Some(pki) = common::pki_o_saltear("revocado") else { return };
    let (m, id, _d) = abrir(&common::pdf_simple("Contrato", false), None);
    let r = firmar_documento(&m, id, &mut p12(pki, "revocado"), &RedHttp::default(), opciones(Some(pki.url("tsa")), true));
    assert!(matches!(r, Err(ErrorFirma::Revocado(_))), "{:?}", r.map(|x| x.nivel));
}
