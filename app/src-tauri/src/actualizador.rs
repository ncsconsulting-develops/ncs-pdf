// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Pruebas del actualizador: la clave pública configurada es la del proyecto y una firma ajena no pasa.
//!
//! La verificación es la misma que hace `tauri-plugin-updater` (base64 → `minisign-verify`).
//! La clave privada del proyecto nunca se lee acá: se le pasa la ruta y la contraseña (del Llavero) al proceso de
//! `tauri signer sign` por variables de entorno, y su salida no se muestra.

use base64::Engine as _;
use minisign_verify::{PublicKey, Signature};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use zeroize::Zeroizing;

const CONF: &str = include_str!("../tauri.conf.json");
const ID_CLAVE: &str = "minisign public key: 0A7D7A123A0ADD9F";
const ENDPOINT: &str = "https://github.com/ncsconsulting-develops/ncs-pdf/releases/latest/download/latest.json";

fn conf() -> serde_json::Value {
    serde_json::from_str(CONF).expect("tauri.conf.json válido")
}

fn pubkey_configurada() -> String {
    conf()["plugins"]["updater"]["pubkey"].as_str().expect("plugins.updater.pubkey").to_owned()
}

fn b64(s: &str) -> String {
    let bytes = base64::engine::general_purpose::STANDARD.decode(s.trim()).expect("base64");
    String::from_utf8(bytes).expect("utf-8")
}

/// Verifica `datos` con la firma de un `.sig` de Tauri (base64 de la firma minisign) y una pubkey (base64).
fn verifica(datos: &[u8], sig_b64: &str, pubkey_b64: &str) -> bool {
    let clave = PublicKey::decode(&b64(pubkey_b64)).expect("pubkey");
    let firma = Signature::decode(&b64(sig_b64)).expect("firma");
    clave.verify(datos, &firma, true).is_ok()
}

fn cli_tauri() -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../node_modules/.bin/tauri");
    p.exists().then_some(p)
}

/// `tauri signer` sin heredar claves del entorno; la salida no se muestra.
fn signer(cli: &Path) -> Command {
    let mut c = Command::new(cli);
    c.arg("signer")
        .env_remove("TAURI_SIGNING_PRIVATE_KEY")
        .env_remove("TAURI_SIGNING_PRIVATE_KEY_PATH")
        .env_remove("TAURI_SIGNING_PRIVATE_KEY_PASSWORD")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}

#[test]
fn pubkey_es_la_del_proyecto() {
    let pk = pubkey_configurada();
    assert!(b64(&pk).contains(ID_CLAVE), "la pubkey no es la del proyecto");
    PublicKey::decode(&b64(&pk)).expect("pubkey minisign válida");
    let c = conf();
    assert_eq!(c["plugins"]["updater"]["endpoints"], serde_json::json!([ENDPOINT]));
    assert_eq!(c["bundle"]["createUpdaterArtifacts"], serde_json::json!(true));
}

#[test]
fn firma_ajena_se_rechaza() {
    let Some(cli) = cli_tauri() else {
        eprintln!("AVISO: falta app/node_modules/.bin/tauri (npm ci); se salta firma_ajena_se_rechaza");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let archivo = dir.path().join("NCS-PDF_prueba.app.tar.gz");
    std::fs::write(&archivo, b"contenido de prueba del actualizador").unwrap();
    let datos = std::fs::read(&archivo).unwrap();
    let sig = dir.path().join("NCS-PDF_prueba.app.tar.gz.sig");

    // Una clave generada acá (descartable) firma; la pubkey del proyecto la rechaza.
    let clave = dir.path().join("ajena.key");
    let ok = signer(&cli)
        .args(["generate", "--ci", "-p", "descartable", "-w"])
        .arg(&clave)
        .status()
        .unwrap();
    assert!(ok.success(), "tauri signer generate");
    let ok = signer(&cli)
        .args(["sign", "-p", "descartable", "-f"])
        .arg(&clave)
        .arg(&archivo)
        .status()
        .unwrap();
    assert!(ok.success(), "tauri signer sign (clave ajena)");
    let firma = std::fs::read_to_string(&sig).unwrap();
    let pub_ajena = std::fs::read_to_string(dir.path().join("ajena.key.pub")).unwrap();
    assert!(verifica(&datos, &firma, &pub_ajena), "la firma ajena es válida con su propia clave");
    assert!(!verifica(&datos, &firma, &pubkey_configurada()), "una firma ajena no debe verificar");
    // Se borra para volver a firmar.
    std::fs::remove_file(&sig).unwrap();

    // Con la clave del proyecto (solo si está en esta máquina) sí verifica.
    let Some(home) = std::env::var_os("HOME") else { return };
    let privada = Path::new(&home).join(".config/ncs-pdf/actualizador.key");
    if !privada.exists() {
        eprintln!("AVISO: la clave del actualizador no está en esta máquina; se salta la mitad con la clave del proyecto");
        return;
    }
    let salida = Command::new("security")
        .args(["find-generic-password", "-a", "ncs-pdf", "-s", "NCS PDF actualizador", "-w"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .unwrap();
    if !salida.status.success() {
        eprintln!("AVISO: no se pudo leer la contraseña del Llavero; se salta la mitad con la clave del proyecto");
        return;
    }
    let contrasena = Zeroizing::new(String::from_utf8(salida.stdout).unwrap().trim_end_matches('\n').to_owned());
    let ok = signer(&cli)
        .arg("sign")
        .arg(&archivo)
        .env("TAURI_SIGNING_PRIVATE_KEY_PATH", &privada)
        .env("TAURI_SIGNING_PRIVATE_KEY_PASSWORD", contrasena.as_str())
        .status()
        .unwrap();
    drop(contrasena);
    assert!(ok.success(), "tauri signer sign (clave del proyecto)");
    let firma = std::fs::read_to_string(&sig).unwrap();
    assert!(verifica(&datos, &firma, &pubkey_configurada()), "la firma del proyecto debe verificar");
    assert!(!verifica(b"otro contenido", &firma, &pubkey_configurada()), "con otro contenido no verifica");

    // Si ya se empaquetó, el artefacto del actualizador también verifica.
    if let Some(destino) = std::env::var_os("CARGO_TARGET_DIR") {
        let carpeta = Path::new(&destino).join("release/bundle/actualizacion");
        for e in std::fs::read_dir(&carpeta).into_iter().flatten().flatten() {
            let p = e.path();
            if p.to_string_lossy().ends_with(".app.tar.gz") {
                let firma = std::fs::read_to_string(p.with_extension("gz.sig")).unwrap();
                assert!(verifica(&std::fs::read(&p).unwrap(), &firma, &pubkey_configurada()), "{}", p.display());
                eprintln!("verificado con la pubkey del proyecto: {}", p.display());
            }
        }
    }
}
