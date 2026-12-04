// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Firma digital con certificado y verificación: ajustes (sin secretos) y comandos.
//!
//! La contraseña del .p12 y el PIN del token llegan por IPC, se pasan a `Zeroizing` y se borran al terminar; nunca
//! se guardan. Sin URL de TSA ni LTV, la firma usa `SinRed`: no hay forma de que se conecte a nada.

use crate::firmas::Biblioteca;
use ncs_pdf_core::{escribir_atomico, AparienciaFirma, CampoDigital, DocId, Engine, RectPt};
use ncs_pdf_firma::pades::{firmar_documento, Aviso, Nivel, OpcionesFirma};
use ncs_pdf_firma::red::{Red, RedHttp, SinRed};
use ncs_pdf_firma::verificar::{verificar, EstadoFirma};
use ncs_pdf_firma::{ErrorFirma, Firmante, InfoCertificado};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::State;
use zeroize::Zeroizing;

/// Ajustes de la firma digital, en `ajustes-firma.json`. Sin contraseñas ni PIN.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AjustesFirma {
    /// URL de la autoridad de sello de tiempo (TSA). Vacía = sin sello y sin red.
    pub tsa: String,
    /// Buscar OCSP/CRL de los certificados y agregarlos al documento (B-LT). Usa la red.
    pub ltv: bool,
    /// Biblioteca PKCS#11 del token elegida por el usuario.
    pub pkcs11: String,
}

pub struct Ajustes {
    ruta: PathBuf,
}

impl Ajustes {
    pub fn new(ruta: PathBuf) -> Ajustes {
        Ajustes { ruta }
    }

    /// Lee los ajustes; si el archivo no existe o está dañado, los de por defecto (sin red).
    pub fn leer(&self) -> AjustesFirma {
        std::fs::read(&self.ruta).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn guardar(&self, a: &AjustesFirma) -> Result<(), ErrorFirma> {
        let tsa = a.tsa.trim();
        if !tsa.is_empty() && !(tsa.starts_with("http://") || tsa.starts_with("https://")) {
            return Err(ErrorFirma::Red(format!("dirección no válida: {tsa}")));
        }
        if let Some(d) = self.ruta.parent() {
            std::fs::create_dir_all(d).map_err(|e| ErrorFirma::Interno(e.to_string()))?;
        }
        let limpio = AjustesFirma { tsa: tsa.to_string(), ..a.clone() };
        let json = serde_json::to_vec_pretty(&limpio).map_err(|e| ErrorFirma::Interno(e.to_string()))?;
        escribir_atomico(&self.ruta, &json).map_err(ErrorFirma::Motor)
    }
}

/// De dónde sale la clave para firmar.
#[derive(Deserialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Origen {
    P12 { ruta: String, contrasena: String },
    Llavero { huella: String },
    Token { modulo: String, ranura: u64, id: String, pin: String },
}

/// Apariencia visible pedida por la interfaz: una firma de la biblioteca (opcional) y líneas de texto en `rect`.
#[derive(Deserialize)]
pub struct AparienciaUi {
    pub pagina: u32,
    pub rect: RectPt,
    pub firma: Option<String>,
    #[serde(default)]
    pub lineas: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ResultadoFirma {
    pub nivel: Nivel,
    pub avisos: Vec<Aviso>,
    pub firmante: InfoCertificado,
}

fn abrir_firmante(origen: Origen) -> Result<Box<dyn Firmante>, ErrorFirma> {
    match origen {
        Origen::P12 { ruta, contrasena } => {
            let contrasena = Zeroizing::new(contrasena);
            let bytes = Zeroizing::new(std::fs::read(&ruta).map_err(|e| ErrorFirma::Formato(e.to_string()))?);
            Ok(Box::new(ncs_pdf_firma::p12::ArchivoP12::abrir(&bytes, &contrasena)?))
        }
        #[cfg(target_os = "macos")]
        Origen::Llavero { huella } => Ok(Box::new(ncs_pdf_firma::plataforma::macos::LlaveroMac::abrir(&huella, None)?)),
        #[cfg(not(target_os = "macos"))]
        Origen::Llavero { .. } => Err(ErrorFirma::Dispositivo("el Llavero solo existe en macOS".into())),
        Origen::Token { modulo, ranura, id, pin } => {
            let pin = Zeroizing::new(pin);
            Ok(Box::new(ncs_pdf_firma::pkcs11::TokenPkcs11::abrir(Path::new(&modulo), ranura, &id, &pin)?))
        }
    }
}

/// Red según los ajustes: solo si hay TSA o LTV.
fn red_para(a: &AjustesFirma) -> Box<dyn Red> {
    if a.tsa.trim().is_empty() && !a.ltv { Box::new(SinRed) } else { Box::new(RedHttp::default()) }
}

async fn en_hilo<R: Send + 'static>(f: impl FnOnce() -> Result<R, ErrorFirma> + Send + 'static) -> Result<R, ErrorFirma> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| ErrorFirma::Interno(e.to_string()))?
}

/// Firma `id` y escribe el resultado en `destino` (atómico). Lo usa el comando y las pruebas.
pub fn firmar_y_guardar(
    motor: &Engine,
    id: DocId,
    firmante: &mut dyn Firmante,
    ajustes: &AjustesFirma,
    campo: CampoDigital,
    destino: &Path,
) -> Result<ResultadoFirma, ErrorFirma> {
    let info = ncs_pdf_firma::info_certificado(firmante.certificado())?;
    let red = red_para(ajustes);
    let tsa = Some(ajustes.tsa.trim().to_string()).filter(|t| !t.is_empty());
    let r = firmar_documento(motor, id, firmante, red.as_ref(), OpcionesFirma { tsa, ltv: ajustes.ltv, campo, reserva: None })?;
    escribir_atomico(destino, &r.bytes)?;
    Ok(ResultadoFirma { nivel: r.nivel, avisos: r.avisos, firmante: info })
}

#[tauri::command]
pub fn firma_ajustes(ajustes: State<'_, Ajustes>) -> AjustesFirma {
    ajustes.leer()
}

#[tauri::command]
pub fn firma_guardar_ajustes(ajustes: State<'_, Ajustes>, nuevos: AjustesFirma) -> Result<AjustesFirma, ErrorFirma> {
    ajustes.guardar(&nuevos)?;
    Ok(ajustes.leer())
}

/// Abre un .p12/.pfx con su contraseña y devuelve los datos del certificado (la clave se suelta enseguida).
#[tauri::command]
pub async fn certificado_p12(ruta: String, contrasena: String) -> Result<InfoCertificado, ErrorFirma> {
    en_hilo(move || {
        let f = abrir_firmante(Origen::P12 { ruta, contrasena })?;
        ncs_pdf_firma::info_certificado(f.certificado())
    })
    .await
}

#[tauri::command]
pub async fn llavero_identidades() -> Result<Vec<serde_json::Value>, ErrorFirma> {
    en_hilo(|| {
        #[cfg(target_os = "macos")]
        {
            let ids = ncs_pdf_firma::plataforma::macos::identidades(None)?;
            Ok(ids.into_iter().filter_map(|i| serde_json::to_value(i).ok()).collect())
        }
        #[cfg(not(target_os = "macos"))]
        Ok(Vec::new())
    })
    .await
}

#[tauri::command]
pub fn pkcs11_bibliotecas() -> Vec<String> {
    ncs_pdf_firma::pkcs11::bibliotecas_habituales().into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

/// Tokens conectados (sin pedir el PIN).
#[tauri::command]
pub async fn pkcs11_tokens(modulo: String) -> Result<Vec<ncs_pdf_firma::pkcs11::Token>, ErrorFirma> {
    en_hilo(move || ncs_pdf_firma::pkcs11::tokens(Path::new(&modulo))).await
}

/// Certificados del token elegido; el PIN se prueba solo en ese token.
#[tauri::command]
pub async fn pkcs11_certificados(modulo: String, ranura: u64, pin: String) -> Result<Vec<ncs_pdf_firma::pkcs11::CertToken>, ErrorFirma> {
    en_hilo(move || {
        let pin = Zeroizing::new(pin);
        ncs_pdf_firma::pkcs11::certificados(Path::new(&modulo), ranura, &pin)
    })
    .await
}

/// Firma con certificado el documento `id` y guarda la copia en `destino`. `campo`: nombre de un campo de firma
/// vacío del PDF (o ninguno: se crea uno). Sin `apariencia`, la firma es invisible.
#[tauri::command]
pub async fn firmar_digital(
    motor: State<'_, Engine>,
    firmas: State<'_, Biblioteca>,
    ajustes: State<'_, Ajustes>,
    id: DocId,
    origen: Origen,
    campo: Option<String>,
    apariencia: Option<AparienciaUi>,
    destino: String,
) -> Result<ResultadoFirma, ErrorFirma> {
    let apariencia = match apariencia {
        Some(a) => Some(AparienciaFirma {
            pagina: a.pagina,
            rect: a.rect,
            imagen: match a.firma {
                Some(f) => Some(firmas.png(&f).map_err(ErrorFirma::Motor)?),
                None => None,
            },
            lineas: a.lineas,
        }),
        None => None,
    };
    let campo = CampoDigital { nombre_campo: campo, apariencia };
    let a = ajustes.leer();
    let motor = motor.inner().clone();
    en_hilo(move || {
        let mut f = abrir_firmante(origen)?;
        firmar_y_guardar(&motor, id, f.as_mut(), &a, campo, Path::new(&destino))
    })
    .await
}

/// Estado de las firmas digitales del documento abierto. Nunca usa la red.
#[tauri::command]
pub async fn verificar_firmas(motor: State<'_, Engine>, id: DocId) -> Result<Vec<EstadoFirma>, ErrorFirma> {
    let motor = motor.inner().clone();
    en_hilo(move || {
        let crudas = motor.firmas_crudas(id)?;
        let bytes = motor.bytes(id)?;
        let dss = motor.dss_cantidades(id)?;
        Ok(verificar(&bytes, &crudas, dss, &[]))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ajustes_por_defecto_sin_red() {
        let d = tempfile::tempdir().unwrap();
        let a = Ajustes::new(d.path().join("ajustes-firma.json")).leer();
        assert_eq!(a, AjustesFirma::default());
        assert!(a.tsa.is_empty() && !a.ltv);
        assert!(red_para(&a).post("http://127.0.0.1:1/", "x", b"").is_err());
    }

    #[test]
    fn ajustes_danados_son_por_defecto() {
        let d = tempfile::tempdir().unwrap();
        let ruta = d.path().join("ajustes-firma.json");
        std::fs::write(&ruta, b"{no es json").unwrap();
        assert_eq!(Ajustes::new(ruta).leer(), AjustesFirma::default());
    }

    #[test]
    fn ajustes_se_guardan_y_validan() {
        let d = tempfile::tempdir().unwrap();
        let aj = Ajustes::new(d.path().join("sub").join("ajustes-firma.json"));
        let a = AjustesFirma { tsa: "  https://tsa.ejemplo.cl/tsr ".into(), ltv: true, pkcs11: "/x.dylib".into() };
        aj.guardar(&a).unwrap();
        assert_eq!(aj.leer().tsa, "https://tsa.ejemplo.cl/tsr");
        assert!(aj.guardar(&AjustesFirma { tsa: "file:///etc".into(), ..a }).is_err());
    }

    #[test]
    fn ajustes_no_guardan_secretos() {
        let texto = serde_json::to_string(&AjustesFirma::default()).unwrap();
        for prohibido in ["contrasena", "pin\"", "password"] {
            assert!(!texto.contains(prohibido), "{texto}");
        }
    }

    #[test]
    fn origen_desde_json() {
        let o: Origen = serde_json::from_str(r#"{"tipo":"token","modulo":"/m.so","ranura":1,"id":"a1","pin":"1234"}"#).unwrap();
        assert!(matches!(o, Origen::Token { ranura: 1, .. }));
        let o: Origen = serde_json::from_str(r#"{"tipo":"llavero","huella":"ab"}"#).unwrap();
        assert!(matches!(o, Origen::Llavero { .. }));
    }

    /// De punta a punta con un .p12 hecho con openssl (si está): la copia queda firmada y se verifica.
    #[test]
    fn firmar_p12_de_punta_a_punta() {
        let Some(openssl) = ["/opt/homebrew/bin/openssl", "/usr/local/bin/openssl"].into_iter().find(|p| Path::new(p).exists()) else { return };
        let d = tempfile::tempdir().unwrap();
        let correr = |args: &[&str]| assert!(std::process::Command::new(openssl).args(args).current_dir(d.path()).status().unwrap().success());
        correr(&["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", "k.pem", "-out", "c.pem", "-days", "2", "-subj", "/CN=Prueba app"]);
        correr(&["pkcs12", "-export", "-inkey", "k.pem", "-in", "c.pem", "-out", "f.p12", "-passout", "pass:clave"]);
        let pdf = d.path().join("doc.pdf");
        std::fs::write(&pdf, crate::pruebas::pdf_minimo()).unwrap();
        let m = Engine::start();
        let id = m.open(&pdf).unwrap().id;
        let mut f = abrir_firmante(Origen::P12 { ruta: d.path().join("f.p12").to_string_lossy().into(), contrasena: "clave".into() }).unwrap();
        let destino = d.path().join("doc-firmado.pdf");
        let r = firmar_y_guardar(&m, id, f.as_mut(), &AjustesFirma::default(), CampoDigital::default(), &destino).unwrap();
        assert_eq!(r.nivel, Nivel::BB);
        assert_eq!(r.firmante.nombre, "Prueba app");
        let id2 = m.open(&destino).unwrap().id;
        let bytes = m.bytes(id2).unwrap();
        let e = verificar(&bytes, &m.firmas_crudas(id2).unwrap(), (0, 0, 0), &[]);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].integridad, ncs_pdf_firma::verificar::Integridad::Intacta);
        assert!(m.info(id2).unwrap().firmas_digitales);
    }
}
