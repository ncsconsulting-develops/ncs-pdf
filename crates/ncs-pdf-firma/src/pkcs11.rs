// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Token USB o tarjeta con su biblioteca PKCS#11 (la del fabricante: SafeNet, ePass, Bit4id, OpenSC…). El PIN se
//! pide cada vez y no se guarda (`AuthPin` lo borra de la memoria al soltarlo); la clave no sale del token.

use crate::firmante::{algoritmo_de, digest_info_sha256, ecdsa_crudo_a_der, hex, info_certificado, ordenar_cadena, AlgoritmoClave, Firmante, InfoCertificado};
use crate::ErrorFirma;
use cryptoki::context::{CInitializeArgs, CInitializeFlags, Pkcs11};
use cryptoki::error::{Error as ErrorP11, RvError};
use cryptoki::mechanism::Mechanism;
use cryptoki::object::{Attribute, AttributeType, ObjectClass, ObjectHandle};
use cryptoki::session::{Session, UserType};
use cryptoki::slot::Slot;
use cryptoki::types::AuthPin;
use serde::Serialize;
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

/// Rutas habituales de bibliotecas PKCS#11 de este sistema (solo las que existen).
pub fn bibliotecas_habituales() -> Vec<PathBuf> {
    candidatas(std::env::consts::OS, &|v| std::env::var_os(v)).into_iter().filter(|p| p.is_file()).collect()
}

/// Rutas habituales de bibliotecas PKCS#11 en `so` (`macos`, `windows` o `linux`), existan o no. Puro: `entorno`
/// da las variables (en Windows, `SystemRoot` y `ProgramFiles`).
pub fn candidatas(so: &str, entorno: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Vec<PathBuf> {
    match so {
        "macos" => [
            "/usr/local/lib/libeTPkcs11.dylib",                                      // SafeNet eToken
            "/Library/Frameworks/eToken.framework/Versions/Current/libeToken.dylib", // SafeNet (antiguo)
            "/usr/local/lib/libIDPrimePKCS11.dylib",                                 // Thales IDPrime
            "/usr/local/lib/libcastle.1.0.0.dylib",                                  // ePass2003
            "/usr/local/lib/libbit4ipki.dylib",                                      // Bit4id
            "/usr/local/lib/libbit4xpki.dylib",                                      // Bit4id
            "/usr/local/lib/libykcs11.dylib",                                        // YubiKey
            "/opt/homebrew/lib/libykcs11.dylib",
            "/Library/OpenSC/lib/opensc-pkcs11.so", // OpenSC
            "/opt/homebrew/lib/opensc-pkcs11.so",
            "/usr/local/lib/opensc-pkcs11.so",
        ]
        .iter()
        .map(PathBuf::from)
        .collect(),
        "windows" => {
            let mut v = Vec::new();
            let sistema = entorno("SystemRoot").filter(|s| !s.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
            let system32 = sistema.join("System32");
            for dll in [
                "eTPKCS11.dll",          // SafeNet eToken
                "IDPrimePKCS1164.dll",   // Thales IDPrime
                "ShuttleCsp11_3003.dll", // ePass2003
                "bit4ipki.dll",          // Bit4id
                "bit4xpki.dll",          // Bit4id
                "opensc-pkcs11.dll",     // OpenSC
            ] {
                v.push(system32.join(dll));
            }
            if let Some(pf) = entorno("ProgramFiles").filter(|s| !s.is_empty()).map(PathBuf::from) {
                v.push(pf.join("OpenSC Project").join("OpenSC").join("pkcs11").join("opensc-pkcs11.dll"));
                v.push(pf.join("Yubico").join("Yubico PIV Tool").join("bin").join("libykcs11.dll"));
            }
            v
        }
        "linux" => [
            "/usr/lib/libeTPkcs11.so",                // SafeNet eToken
            "/usr/lib/libIDPrimePKCS11.so",           // Thales IDPrime
            "/usr/lib/libcastle.so.1.0.0",            // ePass2003
            "/usr/lib/libbit4ipki.so",                // Bit4id
            "/usr/lib/libbit4xpki.so",                // Bit4id
            "/usr/lib/x86_64-linux-gnu/libykcs11.so", // YubiKey
            "/usr/lib64/libykcs11.so",
            "/usr/lib/x86_64-linux-gnu/opensc-pkcs11.so", // OpenSC (Debian, Ubuntu)
            "/usr/lib/x86_64-linux-gnu/pkcs11/opensc-pkcs11.so",
            "/usr/lib/aarch64-linux-gnu/libykcs11.so", // Linux ARM64
            "/usr/lib/aarch64-linux-gnu/opensc-pkcs11.so",
            "/usr/lib/aarch64-linux-gnu/pkcs11/opensc-pkcs11.so",
            "/usr/lib64/opensc-pkcs11.so", // OpenSC (Fedora)
            "/usr/lib64/pkcs11/opensc-pkcs11.so",
            "/usr/lib/opensc-pkcs11.so",
        ]
        .iter()
        .map(PathBuf::from)
        .collect(),
        _ => Vec::new(),
    }
}

fn error(e: ErrorP11) -> ErrorFirma {
    match e {
        ErrorP11::Pkcs11(RvError::PinIncorrect | RvError::PinInvalid | RvError::PinLenRange, _) => ErrorFirma::Pin,
        ErrorP11::Pkcs11(RvError::PinLocked, _) => ErrorFirma::PinBloqueado,
        ErrorP11::LibraryLoading(e) => ErrorFirma::Dispositivo(format!("no se pudo cargar la biblioteca: {e}")),
        otro => ErrorFirma::Dispositivo(otro.to_string()),
    }
}

/// Bibliotecas ya cargadas e inicializadas. Se cargan una vez por proceso y no se finalizan: varias bibliotecas de
/// tokens (y SoftHSM) fallan si se inicializan de nuevo después de `C_Finalize` en el mismo proceso.
static CARGADAS: std::sync::Mutex<Vec<(PathBuf, Pkcs11)>> = std::sync::Mutex::new(Vec::new());

/// Contexto PKCS#11 de la biblioteca `modulo` (cargada una sola vez).
pub fn contexto(modulo: &Path) -> Result<Pkcs11, ErrorFirma> {
    if !modulo.is_file() {
        return Err(ErrorFirma::Dispositivo(format!("no existe {}", modulo.display())));
    }
    let mut cargadas = CARGADAS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, c)) = cargadas.iter().find(|(p, _)| p == modulo) {
        return Ok(c.clone());
    }
    let ctx = Pkcs11::new(modulo).map_err(error)?;
    match ctx.initialize(CInitializeArgs::new(CInitializeFlags::OS_LOCKING_OK)) {
        Ok(()) | Err(ErrorP11::Pkcs11(RvError::CryptokiAlreadyInitialized, _)) => {}
        Err(e) => return Err(error(e)),
    }
    cargadas.push((modulo.to_path_buf(), ctx.clone()));
    Ok(ctx)
}

fn cargar(modulo: &Path) -> Result<Pkcs11, ErrorFirma> {
    contexto(modulo)
}

fn entrar(s: &Session, pin: &AuthPin) -> Result<(), ErrorFirma> {
    match s.login(UserType::User, Some(pin)) {
        Ok(()) | Err(ErrorP11::Pkcs11(RvError::UserAlreadyLoggedIn, _)) => Ok(()),
        Err(e) => Err(error(e)),
    }
}

fn pin(p: &Zeroizing<String>) -> AuthPin {
    AuthPin::from(p.as_str().to_owned())
}

/// Certificados (DER) del token, con su `CKA_ID`.
fn certs_de(s: &Session) -> Result<Vec<(Vec<u8>, Vec<u8>)>, ErrorFirma> {
    let mut out = Vec::new();
    for h in s.find_objects(&[Attribute::Class(ObjectClass::CERTIFICATE)]).map_err(error)? {
        let attrs = s.get_attributes(h, &[AttributeType::Value, AttributeType::Id]).map_err(error)?;
        let mut valor = None;
        let mut id = Vec::new();
        for a in attrs {
            match a {
                Attribute::Value(v) => valor = Some(v),
                Attribute::Id(i) => id = i,
                _ => {}
            }
        }
        if let Some(v) = valor {
            out.push((v, id));
        }
    }
    Ok(out)
}

fn clave_privada(s: &Session, id: &[u8]) -> Result<Option<ObjectHandle>, ErrorFirma> {
    Ok(s.find_objects(&[Attribute::Class(ObjectClass::PRIVATE_KEY), Attribute::Id(id.to_vec())]).map_err(error)?.into_iter().next())
}

/// Un certificado con clave privada en un token.
#[derive(Debug, Clone, Serialize)]
pub struct CertToken {
    pub ranura: u64,
    /// Nombre del token.
    pub token: String,
    /// `CKA_ID` en hexadecimal.
    pub id: String,
    pub info: InfoCertificado,
}

/// Un token conectado (ranura con un token inicializado).
#[derive(Debug, Clone, Serialize)]
pub struct Token {
    pub ranura: u64,
    pub nombre: String,
}

/// Tokens conectados, sin iniciar sesión (no gasta intentos de PIN).
pub fn tokens(modulo: &Path) -> Result<Vec<Token>, ErrorFirma> {
    let ctx = cargar(modulo)?;
    let mut out = Vec::new();
    for ranura in ctx.get_slots_with_token().map_err(error)? {
        // Ranuras con un token sin inicializar (o que el módulo no reconoce) se saltan.
        let Ok(info) = ctx.get_token_info(ranura) else { continue };
        if info.token_initialized() {
            out.push(Token { ranura: ranura.id(), nombre: info.label().trim().to_string() });
        }
    }
    Ok(out)
}

/// Certificados con clave privada del token de la ranura `ranura`. El PIN se prueba solo en ese token: probarlo
/// en todos gastaría intentos (y podría bloquear) los otros.
pub fn certificados(modulo: &Path, ranura: u64, pin_usuario: &Zeroizing<String>) -> Result<Vec<CertToken>, ErrorFirma> {
    let ctx = cargar(modulo)?;
    let slot = Slot::try_from(ranura).map_err(error)?;
    let token = ctx.get_token_info(slot).map(|t| t.label().trim().to_string()).unwrap_or_default();
    let s = ctx.open_ro_session(slot).map_err(error)?;
    entrar(&s, &pin(pin_usuario))?;
    let mut out = Vec::new();
    for (der, id) in certs_de(&s)? {
        let Ok(info) = info_certificado(&der) else { continue };
        // Sin CKA_ID no se puede saber cuál clave es la suya.
        if id.is_empty() || !info.uso_firma || algoritmo_de(&der).is_err() || clave_privada(&s, &id)?.is_none() {
            continue;
        }
        out.push(CertToken { ranura, token: token.clone(), id: hex(&id), info });
    }
    let _ = s.logout();
    Ok(out)
}

pub struct TokenPkcs11 {
    sesion: Session,
    clave: ObjectHandle,
    pin: AuthPin,
    siempre_pin: bool,
    certificado: Vec<u8>,
    cadena: Vec<Vec<u8>>,
    algoritmo: AlgoritmoClave,
    _ctx: Pkcs11,
}

impl TokenPkcs11 {
    pub fn abrir(modulo: &Path, ranura: u64, id_hex: &str, pin_usuario: &Zeroizing<String>) -> Result<TokenPkcs11, ErrorFirma> {
        let ctx = cargar(modulo)?;
        let slot = Slot::try_from(ranura).map_err(error)?;
        let sesion = ctx.open_ro_session(slot).map_err(error)?;
        let p = pin(pin_usuario);
        entrar(&sesion, &p)?;
        let certs = certs_de(&sesion)?;
        let (certificado, id) = certs.iter().find(|(_, id)| !id.is_empty() && hex(id) == id_hex).cloned().ok_or(ErrorFirma::SinClave)?;
        let clave = clave_privada(&sesion, &id)?.ok_or(ErrorFirma::SinClave)?;
        let siempre_pin = sesion
            .get_attributes(clave, &[AttributeType::AlwaysAuthenticate])
            .ok()
            .and_then(|a| a.into_iter().find_map(|x| if let Attribute::AlwaysAuthenticate(b) = x { Some(b) } else { None }))
            .unwrap_or(false);
        let mut pool: Vec<Vec<u8>> = certs.into_iter().map(|(d, _)| d).collect();
        pool.extend(crate::plataforma::cadena_conocida(&certificado));
        let cadena = ordenar_cadena(&certificado, &pool);
        let algoritmo = algoritmo_de(&certificado)?;
        Ok(TokenPkcs11 { sesion, clave, pin: p, siempre_pin, certificado, cadena, algoritmo, _ctx: ctx })
    }
}

impl Firmante for TokenPkcs11 {
    fn certificado(&self) -> &[u8] {
        &self.certificado
    }
    fn cadena(&self) -> &[Vec<u8>] {
        &self.cadena
    }
    fn algoritmo(&self) -> AlgoritmoClave {
        self.algoritmo
    }
    fn firmar_resumen(&mut self, resumen: &[u8; 32]) -> Result<Vec<u8>, ErrorFirma> {
        let (mecanismo, datos) = match self.algoritmo {
            AlgoritmoClave::Rsa => (Mechanism::RsaPkcs, digest_info_sha256(resumen)),
            AlgoritmoClave::EcP256 | AlgoritmoClave::EcP384 => (Mechanism::Ecdsa, resumen.to_vec()),
        };
        if self.siempre_pin {
            self.sesion.login(UserType::ContextSpecific, Some(&self.pin)).map_err(error)?;
        }
        let firma = self.sesion.sign(&mecanismo, self.clave, &datos).map_err(error)?;
        match self.algoritmo {
            AlgoritmoClave::Rsa => Ok(firma),
            _ => ecdsa_crudo_a_der(&firma),
        }
    }
}

impl Drop for TokenPkcs11 {
    fn drop(&mut self) {
        let _ = self.sesion.logout();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn textos(v: Vec<PathBuf>) -> Vec<String> {
        v.iter().map(|p| p.to_string_lossy().replace('\\', "/")).collect()
    }

    #[test]
    fn candidatas_segun_el_sistema() {
        let mac = textos(candidatas("macos", &|_| None));
        assert!(mac.iter().all(|p| p.ends_with(".dylib") || p.ends_with(".so")), "{mac:?}");

        let entorno = |v: &str| match v {
            "SystemRoot" => Some(r"D:\WINDOWS".into()),
            "ProgramFiles" => Some(r"D:\Program Files".into()),
            _ => None,
        };
        let win = textos(candidatas("windows", &entorno));
        assert!(win.iter().all(|p| p.starts_with("D:/") && p.ends_with(".dll")), "{win:?}");
        assert!(win.contains(&"D:/WINDOWS/System32/eTPKCS11.dll".to_string()));
        assert!(win.contains(&"D:/Program Files/OpenSC Project/OpenSC/pkcs11/opensc-pkcs11.dll".to_string()));
        // Sin variables: System32 de C:, sin Archivos de programa.
        let sin = textos(candidatas("windows", &|_| None));
        assert!(sin.iter().all(|p| p.starts_with("C:/Windows/System32/")), "{sin:?}");

        let linux = textos(candidatas("linux", &|_| None));
        assert!(linux.iter().all(|p| p.starts_with('/') && p.contains(".so")), "{linux:?}");
        assert!(!linux.iter().any(|p| p.ends_with(".dylib")));

        assert!(candidatas("freebsd", &|_| None).is_empty());
    }
}
