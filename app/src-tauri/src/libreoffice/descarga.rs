// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Bajar LibreOffice (solo cuando el usuario lo acepta) y dejarlo instalado en la carpeta de datos de la app.
//! Se fija la versión, el tamaño y la suma SHA-256, y después de copiar el `.app` se exige que lo haya firmado
//! The Document Foundation. Si algo no coincide, no queda nada instalado.

use crate::convertir::ErrorConversion;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Un paquete de LibreOffice fijado.
pub struct Paquete {
    pub version: &'static str,
    pub url: &'static str,
    pub tamano: u64,
    pub sha256: &'static str,
}

/// Equipo firmante de The Document Foundation.
pub const EQUIPO_TDF: &str = "7P5S3ZLCN7";

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
static PAQUETE: Paquete = Paquete {
    version: "26.8.3.1",
    url: "https://downloadarchive.documentfoundation.org/libreoffice/old/26.8.3.1/mac/aarch64/LibreOffice_26.8.3.1_MacOS_aarch64.dmg",
    tamano: 300_731_117,
    sha256: "66524a2350123ab7dfd48c76be86f3e8e371fb2e2acb606cd0e734e9aa455454",
};

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
static PAQUETE: Paquete = Paquete {
    version: "26.8.3.1",
    url: "https://downloadarchive.documentfoundation.org/libreoffice/old/26.8.3.1/mac/x86_64/LibreOffice_26.8.3.1_MacOS_x86-64.dmg",
    tamano: 309_964_250,
    sha256: "b9d0061af6f447c2aa3a866a11a77d66e56fe1b7cbd7020442ade7a92a3a6f6b",
};

/// El paquete de esta arquitectura; `None` fuera de macOS.
pub fn paquete() -> Option<&'static Paquete> {
    #[cfg(all(target_os = "macos", any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        Some(&PAQUETE)
    }
    #[cfg(not(all(target_os = "macos", any(target_arch = "aarch64", target_arch = "x86_64"))))]
    {
        None
    }
}

/// `solo_https`: la app siempre `true` (también rechaza redirecciones a http); `false` solo lo usan las pruebas locales.
fn agente(solo_https: bool) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    // Sin tiempo global (son 300 MB); sí de conexión y de cada lectura.
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .https_only(solo_https)
        .http_status_as_error(true)
        .user_agent("NCS PDF")
        .tls_config(tls)
        .build()
        .into()
}

fn parte_de(destino: &Path) -> PathBuf {
    let mut n = destino.as_os_str().to_owned();
    n.push(".part");
    PathBuf::from(n)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Baja `url` a `destino`: escribe en `<destino>.part`, corta si llegan más bytes que `tamano`, compara tamaño y
/// SHA-256 y recién ahí renombra. `avance(hecho, total)` devuelve `false` para cancelar. Ante cualquier error o
/// cancelación borra el `.part`.
pub fn bajar(url: &str, tamano: u64, sha256: &str, destino: &Path, avance: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), ErrorConversion> {
    bajar_con(true, url, tamano, sha256, destino, avance)
}

fn bajar_con(solo_https: bool, url: &str, tamano: u64, sha256: &str, destino: &Path, avance: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), ErrorConversion> {
    let parte = parte_de(destino);
    let r = bajar_a(solo_https, url, tamano, sha256, &parte, avance).and_then(|()| std::fs::rename(&parte, destino).map_err(|e| ErrorConversion::Descarga(e.to_string())));
    if r.is_err() {
        let _ = std::fs::remove_file(&parte);
    }
    r
}

fn bajar_a(solo_https: bool, url: &str, tamano: u64, sha256: &str, parte: &Path, avance: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), ErrorConversion> {
    let malo = |e: &dyn std::fmt::Display| ErrorConversion::Descarga(e.to_string());
    let respuesta = agente(solo_https).get(url).call().map_err(|e| malo(&e))?;
    let mut lector = respuesta.into_body().into_reader();
    let mut archivo = std::fs::File::create(parte).map_err(|e| malo(&e))?;
    let mut suma = Sha256::new();
    let mut hecho: u64 = 0;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = lector.read(&mut buf).map_err(|e| malo(&e))?;
        if n == 0 {
            break;
        }
        hecho += n as u64;
        if hecho > tamano {
            return Err(ErrorConversion::Descarga("llegaron más bytes de los esperados".into()));
        }
        suma.update(&buf[..n]);
        archivo.write_all(&buf[..n]).map_err(|e| malo(&e))?;
        if !avance(hecho, tamano) {
            return Err(ErrorConversion::Cancelado);
        }
    }
    archivo.flush().map_err(|e| malo(&e))?;
    drop(archivo);
    if hecho != tamano {
        return Err(ErrorConversion::Verificacion(format!("tamaño distinto: {hecho} en vez de {tamano}")));
    }
    if !hex(&suma.finalize()).eq_ignore_ascii_case(sha256) {
        return Err(ErrorConversion::Verificacion("la suma SHA-256 no coincide".into()));
    }
    Ok(())
}

/// Instala `LibreOffice.app` del `.dmg` en `<datos>/libreoffice/` si y solo si la firma es del equipo `equipo`.
/// El `.dmg` se borra siempre.
pub fn instalar(dmg: &Path, datos: &Path, equipo: &str) -> Result<PathBuf, ErrorConversion> {
    let r = instalar_desde(dmg, datos, equipo);
    let _ = std::fs::remove_file(dmg);
    r
}

#[cfg(not(target_os = "macos"))]
fn instalar_desde(_dmg: &Path, _datos: &Path, _equipo: &str) -> Result<PathBuf, ErrorConversion> {
    Err(ErrorConversion::NoDisponible)
}

#[cfg(target_os = "macos")]
fn instalar_desde(dmg: &Path, datos: &Path, equipo: &str) -> Result<PathBuf, ErrorConversion> {
    use std::process::Command;
    let fallo = |e: &dyn std::fmt::Display| ErrorConversion::Verificacion(e.to_string());
    let montaje = super::carpeta_temporal("ncs-pdf-dmg").map_err(|e| fallo(&e))?;
    let provisorio = datos.join("libreoffice.tmp");
    let final_ = datos.join("libreoffice");
    let _ = std::fs::remove_dir_all(&provisorio);
    std::fs::create_dir_all(&provisorio).map_err(|e| fallo(&e))?;

    let montar = Command::new("hdiutil").args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"]).arg(&montaje).arg(dmg).output();
    let r = match montar {
        Ok(o) if o.status.success() => {
            let copia = Command::new("ditto").arg(montaje.join("LibreOffice.app")).arg(provisorio.join("LibreOffice.app")).output();
            // Siempre se desmonta, pase lo que pase con la copia.
            let ok = Command::new("hdiutil").arg("detach").arg(&montaje).output().map(|o| o.status.success()).unwrap_or(false);
            if !ok {
                let _ = Command::new("hdiutil").args(["detach", "-force"]).arg(&montaje).output();
            }
            match copia {
                Ok(c) if c.status.success() => comprobar_firma(&provisorio.join("LibreOffice.app"), equipo),
                Ok(c) => Err(ErrorConversion::Verificacion(format!("no se pudo copiar LibreOffice: {}", String::from_utf8_lossy(&c.stderr).trim()))),
                Err(e) => Err(fallo(&e)),
            }
        }
        Ok(o) => Err(ErrorConversion::Verificacion(format!("no se pudo abrir el paquete: {}", String::from_utf8_lossy(&o.stderr).trim()))),
        Err(e) => Err(fallo(&e)),
    };
    let _ = std::fs::remove_dir_all(&montaje);
    match r {
        Ok(()) => {
            let _ = std::fs::remove_dir_all(&final_);
            match std::fs::rename(&provisorio, &final_) {
                Ok(()) => Ok(final_),
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&provisorio);
                    Err(fallo(&e))
                }
            }
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&provisorio);
            Err(e)
        }
    }
}

#[cfg(target_os = "macos")]
fn comprobar_firma(app: &Path, equipo: &str) -> Result<(), ErrorConversion> {
    use std::process::Command;
    // Requisito designado: cadena de Apple y hoja con OU del equipo; así un certificado propio con ese OU no pasa.
    let requisito = format!("-R=anchor apple generic and certificate leaf[subject.OU] = \"{equipo}\"");
    let v = Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(requisito).arg(app).output().map_err(|e| ErrorConversion::Verificacion(e.to_string()))?;
    if !v.status.success() {
        return Err(ErrorConversion::Verificacion(format!("la firma no es válida: {}", String::from_utf8_lossy(&v.stderr).trim())));
    }
    let d = Command::new("codesign").arg("-dv").arg(app).output().map_err(|e| ErrorConversion::Verificacion(e.to_string()))?;
    // codesign escribe el detalle por la salida de error.
    let texto = String::from_utf8_lossy(&d.stderr);
    if texto.lines().any(|l| l.trim() == format!("TeamIdentifier={equipo}")) {
        Ok(())
    } else {
        Err(ErrorConversion::Verificacion("el paquete no está firmado por The Document Foundation".into()))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::net::TcpListener;

    fn sha(bytes: &[u8]) -> String {
        hex(&Sha256::digest(bytes))
    }

    /// Sirve `cuerpo` una vez en 127.0.0.1 y devuelve la URL.
    fn servidor(cuerpo: Vec<u8>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let puerto = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = l.accept() {
                let mut pedido = Vec::new();
                let mut b = [0u8; 1];
                while !pedido.ends_with(b"\r\n\r\n") {
                    if s.read(&mut b).unwrap_or(0) == 0 {
                        break;
                    }
                    pedido.push(b[0]);
                }
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", cuerpo.len()).as_bytes());
                for trozo in cuerpo.chunks(16 * 1024) {
                    if s.write_all(trozo).is_err() {
                        break;
                    }
                }
            }
        });
        format!("http://127.0.0.1:{puerto}/x.dmg")
    }

    /// Las pruebas bajan de 127.0.0.1 por http; la app nunca.
    fn bajar_local(url: &str, tamano: u64, sha256: &str, destino: &Path, avance: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), ErrorConversion> {
        bajar_con(false, url, tamano, sha256, destino, avance)
    }

    #[test]
    fn produccion_rechaza_http() {
        let d = tempfile::tempdir().unwrap();
        let bytes = datos(10_000);
        let url = servidor(bytes.clone());
        let destino = d.path().join("a.dmg");
        let r = bajar(&url, bytes.len() as u64, &sha(&bytes), &destino, &mut |_, _| true);
        assert!(matches!(r, Err(ErrorConversion::Descarga(_))), "{r:?}");
        assert!(!destino.exists() && !parte_de(&destino).exists());
    }

    fn datos(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i % 251) as u8).collect()
    }

    #[test]
    fn baja_y_verifica() {
        let d = tempfile::tempdir().unwrap();
        let bytes = datos(300_000);
        let url = servidor(bytes.clone());
        let destino = d.path().join("a.dmg");
        let mut ultimo = (0, 0);
        bajar_local(&url, bytes.len() as u64, &sha(&bytes), &destino, &mut |h, t| {
            ultimo = (h, t);
            true
        })
        .unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), bytes);
        assert!(!parte_de(&destino).exists());
        assert_eq!(ultimo, (bytes.len() as u64, bytes.len() as u64));
    }

    #[test]
    fn suma_distinta_no_instala() {
        let d = tempfile::tempdir().unwrap();
        let bytes = datos(50_000);
        let url = servidor(bytes.clone());
        let destino = d.path().join("a.dmg");
        let r = bajar_local(&url, bytes.len() as u64, &sha(b"otra cosa"), &destino, &mut |_, _| true);
        assert!(matches!(r, Err(ErrorConversion::Verificacion(_))), "{r:?}");
        assert!(!destino.exists() && !parte_de(&destino).exists());
    }

    #[test]
    fn mas_bytes_que_lo_esperado() {
        let d = tempfile::tempdir().unwrap();
        let bytes = datos(100_000);
        let url = servidor([bytes.clone(), bytes.clone()].concat());
        let destino = d.path().join("a.dmg");
        let r = bajar_local(&url, bytes.len() as u64, &sha(&bytes), &destino, &mut |_, _| true);
        assert!(matches!(r, Err(ErrorConversion::Descarga(_))), "{r:?}");
        assert!(!destino.exists() && !parte_de(&destino).exists());
    }

    #[test]
    fn cancelar_descarga() {
        let d = tempfile::tempdir().unwrap();
        let bytes = datos(1_000_000);
        let url = servidor(bytes.clone());
        let destino = d.path().join("a.dmg");
        let r = bajar_local(&url, bytes.len() as u64, &sha(&bytes), &destino, &mut |h, t| h < t / 2);
        assert!(matches!(r, Err(ErrorConversion::Cancelado)), "{r:?}");
        assert!(!destino.exists() && !parte_de(&destino).exists());
    }

    #[test]
    fn paquete_fijado() {
        let p = paquete();
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            let p = p.unwrap();
            assert_eq!(p.version, "26.8.3.1");
            assert_eq!(p.url, "https://downloadarchive.documentfoundation.org/libreoffice/old/26.8.3.1/mac/aarch64/LibreOffice_26.8.3.1_MacOS_aarch64.dmg");
            assert_eq!(p.tamano, 300_731_117);
            assert_eq!(p.sha256, "66524a2350123ab7dfd48c76be86f3e8e371fb2e2acb606cd0e734e9aa455454");
        }
        #[cfg(not(target_os = "macos"))]
        assert!(p.is_none());
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        assert_eq!(p.unwrap().tamano, 309_964_250);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn app_sin_firma_de_tdf_se_rechaza() {
        use std::process::Command;
        let d = tempfile::tempdir().unwrap();
        let fuente = d.path().join("fuente");
        let app = fuente.join("LibreOffice.app/Contents");
        std::fs::create_dir_all(app.join("MacOS")).unwrap();
        std::fs::write(
            app.join("Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleExecutable</key><string>soffice</string><key>CFBundleIdentifier</key><string>test.falso</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>
"#,
        )
        .unwrap();
        std::fs::write(app.join("MacOS/soffice"), "#!/bin/sh\nexit 0\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(app.join("MacOS/soffice"), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let f = Command::new("codesign").args(["-s", "-", "--force", "--deep"]).arg(fuente.join("LibreOffice.app")).output().unwrap();
        assert!(f.status.success(), "{}", String::from_utf8_lossy(&f.stderr));
        let dmg = d.path().join("lo.dmg");
        let c = Command::new("hdiutil").args(["create", "-srcfolder"]).arg(&fuente).args(["-format", "UDZO", "-volname", "NCSPRUEBA"]).arg(&dmg).output().unwrap();
        assert!(c.status.success(), "{}", String::from_utf8_lossy(&c.stderr));
        let datos = d.path().join("datos");
        std::fs::create_dir_all(&datos).unwrap();
        let r = instalar(&dmg, &datos, EQUIPO_TDF);
        assert!(matches!(r, Err(ErrorConversion::Verificacion(_))), "{r:?}");
        assert!(!datos.join("libreoffice").exists() && !datos.join("libreoffice.tmp").exists());
        assert!(!dmg.exists());
        let info = Command::new("hdiutil").arg("info").output().unwrap();
        assert!(!String::from_utf8_lossy(&info.stdout).contains("NCSPRUEBA"), "volumen sigue montado");
    }

    /// Descarga 300 MB: se corre a mano con `cargo test -p ncs-pdf-app descarga_real -- --ignored`.
    #[test]
    #[ignore]
    fn descarga_real() {
        let p = paquete().expect("solo en macOS");
        let d = tempfile::tempdir().unwrap();
        let dmg = d.path().join("LibreOffice.dmg");
        bajar(p.url, p.tamano, p.sha256, &dmg, &mut |_, _| true).unwrap();
        instalar(&dmg, d.path(), EQUIPO_TDF).unwrap();
        assert!(super::super::ubicar(d.path(), Path::new("/no")).is_some());
    }
}
