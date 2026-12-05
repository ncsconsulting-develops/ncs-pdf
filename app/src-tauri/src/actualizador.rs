// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Pruebas del actualizador: la clave pública configurada es la del proyecto y una firma ajena no pasa.
//!
//! La verificación es la misma que hace `tauri-plugin-updater` (base64 → `minisign-verify`).
//! La clave privada del proyecto nunca se lee acá: se le pasa la ruta y la contraseña (del Llavero) al proceso de
//! `tauri signer sign` por variables de entorno, y su salida no se muestra.
//!
//! La mitad que firma con la clave del proyecto corre solo con `NCS_PDF_PROBAR_CLAVE=1` (así un `cargo test` común
//! no pide la contraseña al Llavero). `NCS_PDF_ARTEFACTOS=<carpeta>` verifica los artefactos (`.app.tar.gz`, `.exe`, `.AppImage`) recién firmados
//! con la pubkey configurada. `scripts/empaquetar.sh` pone las dos después de compilar.

use base64::Engine as _;
use minisign_verify::{PublicKey, Signature};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use zeroize::Zeroizing;

const CONF: &str = include_str!("../tauri.conf.json");
const ID_CLAVE: &str = "minisign public key: 0A7D7A123A0ADD9F";
/// Primero la última release de GitHub; si no responde, la copia en el sitio (mismo latest.json, urls del sitio).
const ENDPOINTS: [&str; 2] = [
    "https://github.com/ncsconsulting-develops/ncs-pdf/releases/latest/download/latest.json",
    "https://www.ncsconsulting.cl/descargas/pdf/latest.json",
];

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
    // En Windows npm deja `tauri.cmd` (el `tauri` sin extensión es un script de sh).
    let nombre = if cfg!(windows) { "tauri.cmd" } else { "tauri" };
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../node_modules/.bin").join(nombre);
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

/// `NCS_PDF_PROBAR_CLAVE=1`: firmar con la clave del proyecto en las pruebas.
fn probar_clave_del_proyecto(valor: Option<&std::ffi::OsStr>) -> bool {
    valor.is_some_and(|v| v == "1")
}

/// Los artefactos del actualizador (`*.app.tar.gz`) de una carpeta, ordenados.
fn artefactos(carpeta: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(carpeta)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.to_string_lossy();
            n.ends_with(".app.tar.gz") || n.ends_with(".exe") || n.ends_with(".AppImage")
        })
        .collect();
    v.sort();
    v
}

#[test]
fn la_clave_del_proyecto_se_prueba_solo_si_se_pide() {
    use std::ffi::OsStr;
    assert!(probar_clave_del_proyecto(Some(OsStr::new("1"))));
    assert!(!probar_clave_del_proyecto(None));
    assert!(!probar_clave_del_proyecto(Some(OsStr::new(""))));
    assert!(!probar_clave_del_proyecto(Some(OsStr::new("0"))));
}

#[test]
fn artefactos_de_la_carpeta_pedida() {
    let dir = tempfile::tempdir().unwrap();
    assert!(artefactos(dir.path()).is_empty());
    std::fs::write(dir.path().join("NCS-PDF_0.1.0_aarch64.app.tar.gz"), b"x").unwrap();
    std::fs::write(dir.path().join("NCS-PDF_0.1.0_aarch64.app.tar.gz.sig"), b"x").unwrap();
    std::fs::write(dir.path().join("latest.json"), b"{}").unwrap();
    assert_eq!(artefactos(dir.path()), vec![dir.path().join("NCS-PDF_0.1.0_aarch64.app.tar.gz")]);
    std::fs::write(dir.path().join("NCS-PDF_0.1.0_x64-setup.exe"), b"x").unwrap();
    std::fs::write(dir.path().join("NCS-PDF_0.1.0_amd64.AppImage"), b"x").unwrap();
    assert_eq!(artefactos(dir.path()).len(), 3);
}

#[test]
fn pubkey_es_la_del_proyecto() {
    let pk = pubkey_configurada();
    assert!(b64(&pk).contains(ID_CLAVE), "la pubkey no es la del proyecto");
    PublicKey::decode(&b64(&pk)).expect("pubkey minisign válida");
    let c = conf();
    assert_eq!(c["plugins"]["updater"]["endpoints"], serde_json::json!(ENDPOINTS));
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

    // Con la clave del proyecto sí verifica (solo con NCS_PDF_PROBAR_CLAVE=1 y la clave en esta máquina).
    if !probar_clave_del_proyecto(std::env::var_os("NCS_PDF_PROBAR_CLAVE").as_deref()) {
        eprintln!("AVISO: sin NCS_PDF_PROBAR_CLAVE=1 se salta la mitad con la clave del proyecto");
        return;
    }
    let Some(home) = std::env::var_os("HOME") else { return };
    let privada = Path::new(&home).join(".config/ncs-pdf/actualizador.key");
    assert!(privada.exists(), "NCS_PDF_PROBAR_CLAVE=1 pero la clave del actualizador no está en esta máquina");
    let salida = Command::new("security")
        .args(["find-generic-password", "-a", "ncs-pdf", "-s", "NCS PDF actualizador", "-w"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .unwrap();
    assert!(salida.status.success(), "no se pudo leer la contraseña del Llavero");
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
}

/// Después de empaquetar: los artefactos del actualizador de `NCS_PDF_ARTEFACTOS` verifican con la pubkey.
#[test]
fn artefactos_empaquetados_verifican() {
    let Some(carpeta) = std::env::var_os("NCS_PDF_ARTEFACTOS") else {
        eprintln!("AVISO: sin NCS_PDF_ARTEFACTOS se salta la verificación de lo empaquetado");
        return;
    };
    let lista = artefactos(Path::new(&carpeta));
    assert!(!lista.is_empty(), "no hay artefactos del actualizador en {}", Path::new(&carpeta).display());
    for p in lista {
        let firma = std::fs::read_to_string(format!("{}.sig", p.display())).unwrap();
        assert!(verifica(&std::fs::read(&p).unwrap(), &firma, &pubkey_configurada()), "{}", p.display());
        eprintln!("verificado con la pubkey del proyecto: {}", p.display());
    }
}
