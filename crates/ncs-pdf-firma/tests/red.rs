// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Sello de tiempo y revocación contra el servidor local de prueba (127.0.0.1).

mod common;

use ncs_pdf_firma::ltv::recolectar;
use ncs_pdf_firma::red::{Red, RedHttp, SinRed};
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

/// Un intermediario que altera el último byte (la firma) de las respuestas OCSP y, si se pide, de las CRL.
struct Alterada {
    crl_tambien: bool,
}
impl ncs_pdf_firma::red::Red for Alterada {
    fn post(&self, url: &str, tipo: &str, cuerpo: &[u8]) -> Result<Vec<u8>, ErrorFirma> {
        let mut r = RedHttp::default().post(url, tipo, cuerpo)?;
        if url.ends_with("/ocsp") {
            let n = r.len() - 1;
            r[n] ^= 0xFF;
        }
        Ok(r)
    }
    fn get(&self, url: &str) -> Result<Vec<u8>, ErrorFirma> {
        let mut r = RedHttp::default().get(url)?;
        if self.crl_tambien {
            let n = r.len() - 1;
            r[n] ^= 0xFF;
        }
        Ok(r)
    }
}

#[test]
fn ocsp_o_crl_alterados_no_se_aceptan() {
    let Some(pki) = common::pki_o_saltear("alterados") else { return };
    let cadena = vec![pki.cert("rsa2048"), pki.cert("inter"), pki.cert("raiz")];
    // OCSP con la firma rota: se usa la CRL (válida) en su lugar.
    let r = recolectar(&Alterada { crl_tambien: false }, &cadena);
    assert!(r.completa(), "{:?}", r.faltan);
    assert_eq!(r.ocsps.len(), 0);
    assert_eq!(r.crls.len(), 2);
    // Todo alterado: falta la información de los dos.
    let r = recolectar(&Alterada { crl_tambien: true }, &cadena);
    assert_eq!(r.faltan.len(), 2);
    assert!(r.ocsps.is_empty() && r.crls.is_empty());
}

/// Deja la PKI de prueba en `~/ncs-build/ncs-pdf/muestras-etapa4/pki` y el servidor local andando un rato
/// (`NCS_PKI_SEGUNDOS`, por omisión 120) para revisar a mano con pyHanko u otras herramientas.
#[test]
#[ignore]
fn pki_para_revisar_a_mano() {
    let Some(pki) = common::pki() else { return };
    let destino = common::muestras().join("pki");
    let _ = std::fs::remove_dir_all(&destino);
    std::fs::create_dir_all(&destino).unwrap();
    for e in std::fs::read_dir(&pki.dir).unwrap().flatten() {
        if e.path().is_file() {
            std::fs::copy(e.path(), destino.join(e.file_name())).unwrap();
        }
    }
    println!("PKI en {} · servidor en {}", destino.display(), pki.url(""));
    let s: u64 = std::env::var("NCS_PKI_SEGUNDOS").ok().and_then(|s| s.parse().ok()).unwrap_or(120);
    std::thread::sleep(std::time::Duration::from_secs(s));
}
