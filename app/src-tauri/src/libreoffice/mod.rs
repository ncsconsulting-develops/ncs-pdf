// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! LibreOffice sin ventana: dónde está y cómo convertir un documento de oficina a PDF.

pub mod descarga;

use crate::convertir::ErrorConversion;
use ncs_pdf_core::{escribir_atomico, Engine, EngineError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
const RUTA_SOFFICE: &str = "LibreOffice.app/Contents/MacOS/soffice";

/// Dónde está `soffice` y de dónde sale: el de `<aplicaciones>` (en la app, `/Applications`) y, si no, el que
/// NCS PDF bajó a `<datos>/libreoffice/`. Origen: `"aplicaciones"` o `"descargado"`.
#[cfg(not(target_os = "macos"))]
pub fn ubicar(_datos: &Path, _aplicaciones: &Path) -> Option<(PathBuf, &'static str)> {
    None
}

#[cfg(target_os = "macos")]
pub fn ubicar(datos: &Path, aplicaciones: &Path) -> Option<(PathBuf, &'static str)> {
    let global = aplicaciones.join(RUTA_SOFFICE);
    if global.is_file() {
        return Some((global, "aplicaciones"));
    }
    let bajado = datos.join("libreoffice").join(RUTA_SOFFICE);
    bajado.is_file().then_some((bajado, "descargado"))
}

/// URL `file://` con los bytes no seguros escapados (la ruta típica tiene «Application Support»).
fn url_de_archivo(ruta: &Path) -> String {
    let mut s = String::from("file://");
    for b in ruta.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => s.push(b as char),
            _ => s.push_str(&format!("%{b:02X}")),
        }
    }
    s
}

/// Crea el perfil de LibreOffice (persistente: la primera vez tarda) con la búsqueda de actualizaciones apagada.
fn preparar_perfil(perfil: &Path) -> std::io::Result<()> {
    let usuario = perfil.join("user");
    std::fs::create_dir_all(&usuario)?;
    let xcu = usuario.join("registrymodifications.xcu");
    if !xcu.exists() {
        std::fs::write(
            xcu,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
<item oor:path="/org.openoffice.Office.Jobs/Jobs/org.openoffice.Office.Jobs:Job['UpdateCheck']/Arguments"><prop oor:name="AutoCheckEnabled" oor:op="fuse"><value>false</value></prop></item>
</oor:items>
"#,
        )?;
    }
    Ok(())
}

/// Carpeta temporal propia, única por proceso y momento.
pub fn carpeta_temporal(prefijo: &str) -> std::io::Result<PathBuf> {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("{prefijo}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Mata el proceso (y su grupo, por si `soffice` lanzó otros) y lo espera: no queda ninguno colgado.
fn matar(hijo: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill").arg("-KILL").arg("--").arg(format!("-{}", hijo.id())).stderr(Stdio::null()).status();
    }
    let _ = hijo.kill();
    let _ = hijo.wait();
}

/// Convierte `entrada` (documento de oficina) a PDF en `destino`. Espera hasta `limite` o hasta que `cancelar` sea
/// verdadero; en ambos casos mata a LibreOffice. El PDF se comprueba con el motor y se escribe de forma atómica; el
/// temporal se borra siempre.
pub fn a_pdf(soffice: &Path, perfil: &Path, entrada: &Path, destino: &Path, limite: Duration, cancelar: &AtomicBool) -> Result<(), ErrorConversion> {
    let temporal = carpeta_temporal("ncs-pdf-lo").map_err(|e| ErrorConversion::LibreOffice(e.to_string()))?;
    let r = convertir(soffice, perfil, entrada, destino, limite, cancelar, &temporal);
    let _ = std::fs::remove_dir_all(&temporal);
    r
}

fn convertir(soffice: &Path, perfil: &Path, entrada: &Path, destino: &Path, limite: Duration, cancelar: &AtomicBool, temporal: &Path) -> Result<(), ErrorConversion> {
    preparar_perfil(perfil).map_err(|e| ErrorConversion::LibreOffice(format!("no se pudo preparar el perfil: {e}")))?;
    let mut orden = Command::new(soffice);
    orden
        .args(["--headless", "--norestore", "--nologo", "--nodefault"])
        .arg(format!("-env:UserInstallation={}", url_de_archivo(perfil)))
        .args(["--convert-to", "pdf", "--outdir"])
        .arg(temporal)
        .arg(entrada)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut orden, 0);
    let mut hijo = orden.spawn().map_err(|e| ErrorConversion::LibreOffice(format!("no se pudo iniciar LibreOffice: {e}")))?;
    let inicio = Instant::now();
    let estado = loop {
        if cancelar.load(Ordering::SeqCst) {
            matar(&mut hijo);
            return Err(ErrorConversion::Cancelado);
        }
        match hijo.try_wait() {
            Ok(Some(e)) => break e,
            Ok(None) => {}
            Err(e) => {
                matar(&mut hijo);
                return Err(ErrorConversion::LibreOffice(e.to_string()));
            }
        }
        if inicio.elapsed() >= limite {
            matar(&mut hijo);
            return Err(ErrorConversion::TiempoAgotado);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let salida = temporal.join(Path::new(entrada.file_name().unwrap_or_default()).with_extension("pdf"));
    if !salida.is_file() {
        return Err(ErrorConversion::LibreOffice(format!("LibreOffice terminó ({estado}) sin generar el PDF")));
    }
    let bytes = std::fs::read(&salida).map_err(|e| ErrorConversion::LibreOffice(e.to_string()))?;
    comprobar_pdf(&salida)?;
    escribir_atomico(destino, &bytes)?;
    Ok(())
}

/// Que el PDF de LibreOffice abre con el motor (y se cierra enseguida).
fn comprobar_pdf(ruta: &Path) -> Result<(), ErrorConversion> {
    let motor = Engine::start();
    match motor.open(ruta) {
        Ok(a) => {
            motor.close(a.id);
            Ok(())
        }
        Err(e) => Err(ErrorConversion::LibreOffice(format!("el PDF generado no abre: {e}"))),
    }
}

impl From<EngineError> for ErrorConversion {
    fn from(e: EngineError) -> Self {
        match e {
            EngineError::Cancelado => ErrorConversion::Cancelado,
            otro => ErrorConversion::Motor(otro),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::convertir::ErrorConversion;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    #[cfg(unix)]
    fn falso(dir: &std::path::Path, cuerpo: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let ruta = dir.join("soffice");
        std::fs::write(&ruta, format!("#!/bin/sh\n{cuerpo}\n")).unwrap();
        std::fs::set_permissions(&ruta, std::fs::Permissions::from_mode(0o755)).unwrap();
        ruta
    }

    #[cfg(unix)]
    fn existe_proceso(pid: &str) -> bool {
        std::process::Command::new("kill").args(["-0", pid]).stderr(std::process::Stdio::null()).status().unwrap().success()
    }

    #[cfg(unix)]
    #[test]
    fn soffice_colgado_se_corta() {
        let d = tempfile::tempdir().unwrap();
        let pidf = d.path().join("pid");
        let s = falso(d.path(), &format!("echo $$ > '{}'\nexec sleep 30", pidf.display()));
        let entrada = d.path().join("a.docx");
        std::fs::write(&entrada, b"x").unwrap();
        let t = Instant::now();
        let r = a_pdf(&s, &d.path().join("perfil"), &entrada, &d.path().join("s.pdf"), Duration::from_secs(1), &AtomicBool::new(false));
        assert!(matches!(r, Err(ErrorConversion::TiempoAgotado)), "{r:?}");
        assert!(t.elapsed() < Duration::from_secs(3));
        let pid = std::fs::read_to_string(&pidf).unwrap().trim().to_string();
        assert!(!existe_proceso(&pid));
        assert!(!d.path().join("s.pdf").exists());
    }

    #[cfg(unix)]
    #[test]
    fn soffice_cancelado_se_corta() {
        let d = tempfile::tempdir().unwrap();
        let s = falso(d.path(), "exec sleep 30");
        let entrada = d.path().join("a.docx");
        std::fs::write(&entrada, b"x").unwrap();
        let t = Instant::now();
        let r = a_pdf(&s, &d.path().join("perfil"), &entrada, &d.path().join("s.pdf"), Duration::from_secs(60), &AtomicBool::new(true));
        assert!(matches!(r, Err(ErrorConversion::Cancelado)), "{r:?}");
        assert!(t.elapsed() < Duration::from_secs(3));
    }

    #[cfg(unix)]
    #[test]
    fn soffice_sin_salida() {
        let d = tempfile::tempdir().unwrap();
        let s = falso(d.path(), "exit 0");
        let entrada = d.path().join("a.docx");
        std::fs::write(&entrada, b"x").unwrap();
        let r = a_pdf(&s, &d.path().join("perfil"), &entrada, &d.path().join("s.pdf"), Duration::from_secs(10), &AtomicBool::new(false));
        assert!(matches!(r, Err(ErrorConversion::LibreOffice(_))), "{r:?}");
        assert!(!d.path().join("s.pdf").exists());
    }

    #[cfg(unix)]
    #[test]
    fn perfil_apaga_actualizaciones_y_url_escapada() {
        let d = tempfile::tempdir().unwrap();
        let argf = d.path().join("args");
        let s = falso(d.path(), &format!("echo \"$@\" > '{}'\nexit 0", argf.display()));
        let entrada = d.path().join("a.docx");
        std::fs::write(&entrada, b"x").unwrap();
        let perfil = d.path().join("con espacio");
        let _ = a_pdf(&s, &perfil, &entrada, &d.path().join("s.pdf"), Duration::from_secs(10), &AtomicBool::new(false));
        let xcu = std::fs::read_to_string(perfil.join("user/registrymodifications.xcu")).unwrap();
        assert!(xcu.contains("AutoCheckEnabled") && xcu.contains("false"));
        let args = std::fs::read_to_string(&argf).unwrap();
        assert!(args.contains("con%20espacio") && args.contains("--headless") && args.contains("--convert-to pdf"), "{args}");
    }

    #[test]
    fn ubicar_prefiere_aplicaciones() {
        let d = tempfile::tempdir().unwrap();
        let datos = d.path().join("datos");
        let apps = d.path().join("apps");
        let ruta = |r: &std::path::Path| r.join("LibreOffice.app/Contents/MacOS/soffice");
        let bajado = ruta(&datos.join("libreoffice"));
        std::fs::create_dir_all(bajado.parent().unwrap()).unwrap();
        std::fs::write(&bajado, b"").unwrap();
        // Solo el descargado.
        assert_eq!(ubicar(&datos, &apps), Some((bajado.clone(), "descargado")));
        let global = ruta(&apps);
        std::fs::create_dir_all(global.parent().unwrap()).unwrap();
        std::fs::write(&global, b"").unwrap();
        assert_eq!(ubicar(&datos, &apps), Some((global, "aplicaciones")));
        assert_eq!(ubicar(&d.path().join("nada"), &d.path().join("nada")), None);
    }

    #[test]
    fn docx_real_a_pdf() {
        let apps = std::path::Path::new("/Applications");
        let Some((soffice, _)) = ubicar(std::path::Path::new("/no-existe"), apps) else {
            eprintln!("AVISO: sin LibreOffice en /Applications, se salta docx_real_a_pdf");
            return;
        };
        let d = tempfile::tempdir().unwrap();
        let entrada = d.path().join("carta.rtf");
        std::fs::write(&entrada, b"{\\rtf1\\ansi Hola NCS}").unwrap();
        let destino = d.path().join("carta.pdf");
        a_pdf(&soffice, &d.path().join("perfil"), &entrada, &destino, Duration::from_secs(120), &AtomicBool::new(false)).unwrap();
        let m = ncs_pdf_core::Engine::start();
        let doc = m.open(&destino).unwrap();
        let texto = m.search(doc.id, "Hola NCS").unwrap();
        assert!(!texto.is_empty());
    }
}
