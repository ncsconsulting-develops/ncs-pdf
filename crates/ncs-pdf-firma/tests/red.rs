// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Sello de tiempo y revocación contra el servidor local de prueba (127.0.0.1).

mod common;

use ncs_pdf_firma::ltv::recolectar;
use ncs_pdf_firma::red::{RedHttp, SinRed};
use ncs_pdf_firma::tsa::{hora, leer_token, sellar};
use ncs_pdf_firma::ErrorFirma;

#[test]
fn tsa_local_da_token() {
    let Some(pki) = common::pki_o_saltear("tsa_local_da_token") else { return };
    let token = sellar(&RedHttp::default(), &pki.url("tsa"), b"valor de una firma").unwrap();
    let (leido, tst) = leer_token(&token).unwrap();
    assert_eq!(leido.firmante.as_deref(), Some(pki.cert("tsa").as_slice()));
    assert!(hora(&tst).starts_with("20"));
}

#[test]
fn tsa_caida_es_error_claro() {
    let Some(_pki) = common::pki_o_saltear("tsa_caida") else { return };
    let libre = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let r = sellar(&RedHttp::default(), &format!("http://127.0.0.1:{libre}/tsa"), b"x");
    assert!(matches!(r, Err(ErrorFirma::Red(_))), "{r:?}");
}

#[test]
fn tsa_basura_es_error() {
    let Some(pki) = common::pki_o_saltear("tsa_basura") else { return };
    let r = sellar(&RedHttp::default(), &pki.url("basura"), b"x");
    assert!(matches!(r, Err(ErrorFirma::SelloInvalido(_))), "{r:?}");
}

#[test]
fn sin_red_no_conecta() {
    assert!(matches!(sellar(&SinRed, "http://127.0.0.1:1/tsa", b"x"), Err(ErrorFirma::Red(_))));
    assert!(matches!(sellar(&RedHttp::default(), "file:///etc/passwd", b"x"), Err(ErrorFirma::Red(_))));
}

#[test]
fn ocsp_y_crl_locales() {
    let Some(pki) = common::pki_o_saltear("ocsp_y_crl_locales") else { return };
    let cadena = vec![pki.cert("rsa2048"), pki.cert("inter"), pki.cert("raiz")];
    let r = recolectar(&RedHttp::default(), &cadena);
    assert!(r.completa(), "faltan: {:?}", r.faltan);
    // La hoja por OCSP; la intermedia (sin OCSP) por la CRL de la raíz.
    assert_eq!(r.ocsps.len(), 1);
    assert_eq!(r.crls.len(), 1);
    assert!(r.revocados.is_empty());
    assert!(r.certs.contains(&pki.cert("ocsp")), "el certificado del respondedor también va");
}

#[test]
fn ltv_sin_respuesta_avisa() {
    let Some(pki) = common::pki_o_saltear("ltv_sin_respuesta") else { return };
    let cadena = vec![pki.cert("rsa2048"), pki.cert("inter"), pki.cert("raiz")];
    let r = recolectar(&SinRed, &cadena);
    assert!(!r.completa());
    assert_eq!(r.faltan.len(), 2);
    assert_eq!(r.certs.len(), 3);
}
