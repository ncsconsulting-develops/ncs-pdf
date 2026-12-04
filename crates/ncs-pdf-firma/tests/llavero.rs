// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Firma con el Llavero de macOS, con un llavero temporal creado por la prueba (nunca el del usuario).
#![cfg(target_os = "macos")]

mod common;

use ncs_pdf_firma::plataforma::macos::{identidades, LlaveroMac};
use ncs_pdf_firma::{cms, Firmante};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::process::Command;

const CLAVE_LLAVERO: &str = "llavero-de-prueba";

fn security(args: &[&str]) -> (bool, String) {
    let o = Command::new("/usr/bin/security").args(args).output().unwrap();
    (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

/// Llavero temporal con la identidad `hoja`; se borra (y se restaura la lista de búsqueda) al soltarlo.
struct LlaveroTemporal {
    ruta: PathBuf,
    lista: String,
    _dir: tempfile::TempDir,
}

impl Drop for LlaveroTemporal {
    fn drop(&mut self) {
        let _ = security(&["delete-keychain", self.ruta.to_str().unwrap()]);
        restaurar_lista(&self.lista);
    }
}

fn lista_usuario() -> String {
    security(&["list-keychains", "-d", "user"]).1
}

fn restaurar_lista(antes: &str) {
    if lista_usuario() != antes {
        let rutas: Vec<String> = antes.lines().map(|l| l.trim().trim_matches('"').to_string()).filter(|l| !l.is_empty()).collect();
        let mut args = vec!["list-keychains", "-d", "user", "-s"];
        args.extend(rutas.iter().map(|s| s.as_str()));
        let _ = security(&args);
    }
}

/// Crear llaveros toca la lista de búsqueda del usuario (y se restaura): de a uno por vez.
static UNO_A_LA_VEZ: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn llavero(pki: &common::Pki, hoja: &str) -> Option<LlaveroTemporal> {
    let guardia = UNO_A_LA_VEZ.lock().unwrap_or_else(|e| e.into_inner());
    let lista = lista_usuario();
    let dir = tempfile::tempdir().unwrap();
    let ruta = dir.path().join("ncs-prueba.keychain-db");
    let r = ruta.to_str().unwrap();
    let (ok, t) = security(&["create-keychain", "-p", CLAVE_LLAVERO, r]);
    let kc = LlaveroTemporal { ruta: ruta.clone(), lista, _dir: dir };
    restaurar_lista(&kc.lista);
    drop(guardia); // create-keychain la agrega a la lista de búsqueda: se deja como estaba
    if !ok {
        eprintln!("no se pudo crear el llavero: {t}");
        return None;
    }
    assert!(security(&["unlock-keychain", "-p", CLAVE_LLAVERO, r]).0);
    let p12 = pki.ruta(&format!("{hoja}-3des.p12"));
    let (ok, t) = security(&["import", p12.to_str().unwrap(), "-k", r, "-P", common::CLAVE_P12, "-A"]);
    assert!(ok, "import: {t}");
    let (ok, t) = security(&["set-key-partition-list", "-S", "apple-tool:,apple:,unsigned:", "-s", "-k", CLAVE_LLAVERO, r]);
    assert!(ok, "partition list: {t}");
    Some(kc)
}

#[test]
fn llavero_temporal_firma() {
    let Some(pki) = common::pki_o_saltear("llavero") else { return };
    for hoja in ["rsa2048", "ec256"] {
        let Some(kc) = llavero(pki, hoja) else { return };
        let rutas = [kc.ruta.clone()];
        let ids = identidades(Some(&rutas)).unwrap();
        assert_eq!(ids.len(), 1, "{ids:?}");
        assert_eq!(ids[0].info.huella, ncs_pdf_firma::info_certificado(&pki.cert(hoja)).unwrap().huella);
        let mut f = LlaveroMac::abrir(&ids[0].huella, Some(&rutas)).unwrap();
        assert_eq!(f.certificado(), pki.cert(hoja));
        let datos = b"documento firmado con el Llavero";
        let resumen: [u8; 32] = Sha256::digest(datos).into();
        let der = cms::armar(&mut f, &resumen).unwrap().a_der().unwrap();
        common::openssl_verifica(pki, &der, datos).unwrap_or_else(|e| panic!("{hoja}: {e}"));
        drop(kc);
    }
}

#[test]
fn huella_desconocida_es_sin_clave() {
    let Some(pki) = common::pki_o_saltear("llavero_sin_clave") else { return };
    let Some(kc) = llavero(pki, "rsa3072") else { return };
    let r = LlaveroMac::abrir(&"0".repeat(64), Some(&[kc.ruta.clone()]));
    assert_eq!(r.err(), Some(ncs_pdf_firma::ErrorFirma::SinClave));
}
