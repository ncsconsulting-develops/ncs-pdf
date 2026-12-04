// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

mod common;

use ncs_pdf_firma::p12::ArchivoP12;
use ncs_pdf_firma::{info_certificado, AlgoritmoClave, ErrorFirma, Firmante};
use zeroize::Zeroizing;

fn clave(s: &str) -> Zeroizing<String> {
    Zeroizing::new(s.to_string())
}

#[test]
fn p12_aes() {
    let Some(pki) = common::pki_o_saltear("p12_aes") else { return };
    let f = ArchivoP12::abrir(&pki.p12("rsa2048", "aes"), &clave(common::CLAVE_P12)).unwrap();
    assert_eq!(f.algoritmo(), AlgoritmoClave::Rsa);
    assert_eq!(f.certificado(), pki.cert("rsa2048"));
}

#[test]
fn p12_legacy() {
    let Some(pki) = common::pki_o_saltear("p12_legacy") else { return };
    let f = ArchivoP12::abrir(&pki.p12("rsa3072", "3des"), &clave(common::CLAVE_P12)).unwrap();
    assert_eq!(f.certificado(), pki.cert("rsa3072"));
}

#[test]
fn p12_ecdsa() {
    let Some(pki) = common::pki_o_saltear("p12_ecdsa") else { return };
    let f = ArchivoP12::abrir(&pki.p12("ec256", "aes"), &clave(common::CLAVE_P12)).unwrap();
    assert_eq!(f.algoritmo(), AlgoritmoClave::EcP256);
}

#[test]
fn p12_contrasena_erronea() {
    let Some(pki) = common::pki_o_saltear("p12_contrasena_erronea") else { return };
    for tipo in ["aes", "3des"] {
        let r = ArchivoP12::abrir(&pki.p12("rsa2048", tipo), &clave("otra"));
        assert_eq!(r.err(), Some(ErrorFirma::Contrasena), "{tipo}");
    }
}

#[test]
fn p12_no_es_p12() {
    let r = ArchivoP12::abrir(b"hola", &clave("x"));
    assert!(matches!(r.err(), Some(ErrorFirma::Formato(_))));
}

#[test]
fn cadena_ordenada() {
    let Some(pki) = common::pki_o_saltear("cadena_ordenada") else { return };
    let f = ArchivoP12::abrir(&pki.p12("rsa2048", "aes"), &clave(common::CLAVE_P12)).unwrap();
    assert_eq!(f.cadena(), &[pki.cert("inter"), pki.cert("raiz")]);
}

#[test]
fn info_de_certificado() {
    let Some(pki) = common::pki_o_saltear("info_de_certificado") else { return };
    let i = info_certificado(&pki.cert("rsa2048")).unwrap();
    assert_eq!(i.nombre, "José Pérez Prueba");
    assert_eq!(i.emisor, "Intermedia de prueba NCS");
    assert_eq!(i.identificador.as_deref(), Some("11111111-1"));
    assert!(i.uso_firma);
    assert_eq!(i.huella.len(), 64);
    assert!(!info_certificado(&pki.cert("inter")).unwrap().uso_firma);
}
