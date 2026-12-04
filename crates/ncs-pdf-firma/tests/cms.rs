// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

mod common;

use ncs_pdf_firma::cms;
use ncs_pdf_firma::p12::ArchivoP12;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

fn firmar(pki: &common::Pki, hoja: &str, datos: &[u8]) -> Vec<u8> {
    let mut f = ArchivoP12::abrir(&pki.p12(hoja, "aes"), &Zeroizing::new(common::CLAVE_P12.into())).unwrap();
    let resumen: [u8; 32] = Sha256::digest(datos).into();
    cms::armar(&mut f, &resumen).unwrap().a_der().unwrap()
}

#[test]
fn cms_rsa_verifica_con_openssl() {
    let Some(pki) = common::pki_o_saltear("cms_rsa") else { return };
    let datos = b"contenido del documento";
    for hoja in ["rsa2048", "rsa3072"] {
        let der = firmar(pki, hoja, datos);
        common::openssl_verifica(pki, &der, datos).unwrap_or_else(|e| panic!("{hoja}: {e}"));
        assert!(common::openssl_verifica(pki, &der, b"otro contenido").is_err());
    }
}

#[test]
fn cms_ecdsa_verifica_con_openssl() {
    let Some(pki) = common::pki_o_saltear("cms_ecdsa") else { return };
    let datos = b"contenido";
    let der = firmar(pki, "ec256", datos);
    common::openssl_verifica(pki, &der, datos).unwrap();
}

#[test]
fn cms_sin_signing_time_y_con_signing_certificate_v2() {
    let Some(pki) = common::pki_o_saltear("cms_atributos") else { return };
    let der = firmar(pki, "rsa2048", b"x");
    let leido = cms::leer(&der).unwrap();
    assert!(!leido.tiene_signing_time);
    assert!(leido.tiene_signing_certificate);
    assert_eq!(leido.firmante.as_deref(), Some(pki.cert("rsa2048").as_slice()));
    assert_eq!(leido.certificados.len(), 3);
    assert_eq!(leido.resumen_mensaje.as_deref(), Some(&Sha256::digest(b"x")[..]));
    let texto = common::asn1(pki, &der);
    assert!(texto.contains("id-smime-aa-signingCertificateV2") || texto.contains("1.2.840.113549.1.9.16.2.47"), "{texto}");
    assert!(!texto.contains("signingTime"));
}
