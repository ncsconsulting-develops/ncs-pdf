// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Token PKCS#11 con SoftHSM2 (`brew install softhsm`), en una carpeta temporal. Si no está, se saltea.

mod common;

use ncs_pdf_firma::pkcs11::{certificados, tokens, TokenPkcs11};
use ncs_pdf_firma::{cms, ErrorFirma, Firmante};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::process::Command;
use zeroize::Zeroizing;

const PIN: &str = "123456";

fn softhsm() -> Option<(PathBuf, PathBuf)> {
    let util = common::herramienta(&["/opt/homebrew/bin/softhsm2-util", "/usr/local/bin/softhsm2-util"])?;
    // Homebrew en /opt/homebrew es solo arm64: un proceso x86_64 (pruebas de Mac Intel con Rosetta) no puede cargarla.
    let libs: &[&str] = if cfg!(target_arch = "x86_64") {
        &["/usr/local/lib/softhsm/libsofthsm2.so"]
    } else {
        &["/opt/homebrew/lib/softhsm/libsofthsm2.so", "/usr/local/lib/softhsm/libsofthsm2.so"]
    };
    let lib = common::herramienta(libs)?;
    Some((util, lib))
}

/// Token temporal con las claves de prueba (`rsa2048` con id a1b2, `ec256` con id c3d4) y sus certificados,
/// armado una vez por proceso (SoftHSM lee `SOFTHSM2_CONF` al inicializarse y la biblioteca no se reinicia).
fn token(pki: &common::Pki) -> Option<PathBuf> {
    static TOKEN: std::sync::OnceLock<Option<(tempfile::TempDir, PathBuf)>> = std::sync::OnceLock::new();
    TOKEN.get_or_init(|| armar_token(pki)).as_ref().map(|(_, lib)| lib.clone())
}

fn armar_token(pki: &common::Pki) -> Option<(tempfile::TempDir, PathBuf)> {
    let (util, lib) = softhsm()?;
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("tokens")).unwrap();
    let conf = dir.path().join("softhsm2.conf");
    std::fs::write(&conf, format!("directories.tokendir = {}\nobjectstore.backend = file\nlog.level = ERROR\n", dir.path().join("tokens").display())).unwrap();
    // SAFETY: se hace una sola vez, antes de cargar la biblioteca, desde la única prueba que la arma.
    unsafe { std::env::set_var("SOFTHSM2_CONF", &conf) };
    let correr = |args: &[&str]| {
        let o = Command::new(&util).args(args).env("SOFTHSM2_CONF", &conf).output().unwrap();
        assert!(o.status.success(), "softhsm2-util {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    };
    correr(&["--init-token", "--free", "--label", "NCS prueba", "--so-pin", "654321", "--pin", PIN]);
    for (hoja, id) in [("rsa2048", "a1b2"), ("ec256", "c3d4")] {
        // Clave en PKCS#8 sin cifrar (es la de prueba).
        let pk8 = dir.path().join(format!("{hoja}.pem"));
        let o = Command::new(&pki.openssl).args(["pkcs8", "-topk8", "-nocrypt", "-in"]).arg(pki.ruta(&format!("{hoja}.key"))).arg("-out").arg(&pk8).output().unwrap();
        assert!(o.status.success());
        correr(&["--import", pk8.to_str().unwrap(), "--token", "NCS prueba", "--label", hoja, "--id", id, "--pin", PIN]);
    }
    // Certificados: los crea la prueba con cryptoki (softhsm2-util solo importa claves).
    use cryptoki::object::{Attribute, CertificateType, ObjectClass};
    use cryptoki::session::UserType;
    use der::{Decode, Encode};
    let ctx = ncs_pdf_firma::pkcs11::contexto(&lib).unwrap();
    let slot = ctx.get_slots_with_token().unwrap()[0];
    let s = ctx.open_rw_session(slot).unwrap();
    s.login(UserType::User, Some(&cryptoki::types::AuthPin::from(PIN.to_string()))).unwrap();
    for (der, id) in [(pki.cert("rsa2048"), vec![0xa1, 0xb2]), (pki.cert("ec256"), vec![0xc3, 0xd4]), (pki.cert("inter"), vec![0x01])] {
        let sujeto = x509_cert::Certificate::from_der(&der).unwrap().tbs_certificate.subject.to_der().unwrap();
        s.create_object(&[
            Attribute::Class(ObjectClass::CERTIFICATE),
            Attribute::CertificateType(CertificateType::X_509),
            Attribute::Token(true),
            Attribute::Id(id),
            Attribute::Subject(sujeto),
            Attribute::Value(der),
        ])
        .unwrap();
    }
    let _ = s.logout();
    Some((dir, lib))
}

static UNO_A_LA_VEZ: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn softhsm_firma() {
    let _g = UNO_A_LA_VEZ.lock().unwrap_or_else(|e| e.into_inner());
    let Some(pki) = common::pki_o_saltear("softhsm") else { return };
    let Some(lib) = token(pki) else {
        eprintln!("softhsm_firma: SoftHSM2 no está instalado, se saltea");
        return;
    };
    let pin = Zeroizing::new(PIN.to_string());
    let ts = tokens(&lib).unwrap();
    assert_eq!(ts.len(), 1, "{ts:?}");
    assert_eq!(ts[0].nombre, "NCS prueba");
    let certs = certificados(&lib, ts[0].ranura, &pin).unwrap();
    assert_eq!(certs.len(), 2, "{certs:?}");
    for (hoja, id) in [("rsa2048", "a1b2"), ("ec256", "c3d4")] {
        let c = certs.iter().find(|c| c.id == id).unwrap();
        assert_eq!(c.token, "NCS prueba");
        let mut f = TokenPkcs11::abrir(&lib, c.ranura, &c.id, &pin).unwrap();
        assert_eq!(f.certificado(), pki.cert(hoja));
        assert_eq!(f.cadena().first(), Some(&pki.cert("inter")));
        let datos = b"documento firmado con un token";
        let resumen: [u8; 32] = Sha256::digest(datos).into();
        let der = cms::armar(&mut f, &resumen).unwrap().a_der().unwrap();
        common::openssl_verifica(pki, &der, datos).unwrap_or_else(|e| panic!("{hoja}: {e}"));
    }
}

#[test]
fn pin_erroneo_es_error_pin() {
    let _g = UNO_A_LA_VEZ.lock().unwrap_or_else(|e| e.into_inner());
    let Some(pki) = common::pki_o_saltear("softhsm_pin") else { return };
    let Some(lib) = token(pki) else { return };
    let ranura = tokens(&lib).unwrap()[0].ranura;
    let r = certificados(&lib, ranura, &Zeroizing::new("000000".into()));
    assert_eq!(r.err(), Some(ErrorFirma::Pin));
}

#[test]
fn biblioteca_inexistente_es_error_claro() {
    let r = tokens(std::path::Path::new("/no/existe.dylib"));
    assert!(matches!(r, Err(ErrorFirma::Dispositivo(_))));
}
