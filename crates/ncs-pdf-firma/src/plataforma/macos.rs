// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! macOS: confianza con `SecTrust` (certificados raíz del sistema y del Llavero) y firma con el Llavero.

use crate::verificar::Confianza;
use core_foundation::date::CFDate;
use security_framework::certificate::SecCertificate;
use security_framework::policy::SecPolicy;
use security_framework::trust::SecTrust;

pub fn evaluar_confianza(hoja: &[u8], cadena: &[Vec<u8>], anclas_extra: &[Vec<u8>], cuando: Option<i64>) -> Confianza {
    let certs: Vec<SecCertificate> = std::iter::once(hoja)
        .chain(cadena.iter().map(|c| c.as_slice()))
        .filter_map(|d| SecCertificate::from_der(d).ok())
        .collect();
    if certs.is_empty() {
        return Confianza::NoComprobada;
    }
    let politica = SecPolicy::create_x509();
    let Ok(mut trust) = SecTrust::create_with_certificates(&certs, &[politica]) else { return Confianza::NoComprobada };
    let _ = trust.set_network_fetch_allowed(false);
    if !anclas_extra.is_empty() {
        let anclas: Vec<SecCertificate> = anclas_extra.iter().filter_map(|d| SecCertificate::from_der(d).ok()).collect();
        let _ = trust.set_anchor_certificates(&anclas);
        let _ = trust.set_trust_anchor_certificates_only(false);
    }
    if let Some(t) = cuando {
        // CFAbsoluteTime: segundos desde el 1-1-2001.
        let _ = trust.set_trust_verify_date(&CFDate::new((t - 978_307_200) as f64));
    }
    match trust.evaluate_with_error() {
        Ok(()) => Confianza::Confiable,
        Err(e) => Confianza::NoConfiable(e.description().to_string()),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Llavero: identidades (certificado + clave privada) y firma. La clave privada nunca sale del Llavero: se le pide
// que firme el resumen y macOS muestra su propio permiso.

use crate::firmante::{algoritmo_de, info_certificado, AlgoritmoClave, Firmante, InfoCertificado};
use crate::ErrorFirma;
use security_framework::identity::SecIdentity;
use security_framework::item::{ItemClass, ItemSearchOptions, Limit, Reference, SearchResult};
use security_framework::key::Algorithm;
use security_framework::os::macos::keychain::SecKeychain;
use serde::Serialize;
use std::path::PathBuf;

/// Una identidad del Llavero que sirve para firmar.
#[derive(Debug, Clone, Serialize)]
pub struct IdentidadLlavero {
    /// Huella SHA-256 del certificado (identifica la identidad entre llamadas).
    pub huella: String,
    pub info: InfoCertificado,
}

fn identidades_crudas(llaveros: Option<&[PathBuf]>) -> Result<Vec<SecIdentity>, ErrorFirma> {
    let mut op = ItemSearchOptions::new();
    op.class(ItemClass::identity()).load_refs(true).limit(Limit::All);
    let abiertos: Vec<SecKeychain>;
    if let Some(rutas) = llaveros {
        abiertos = rutas.iter().map(SecKeychain::open).collect::<Result<_, _>>().map_err(|e| ErrorFirma::Dispositivo(e.to_string()))?;
        op.keychains(&abiertos);
    }
    let resultados = match op.search() {
        Ok(r) => r,
        // Sin identidades, el Llavero responde «no encontrado».
        Err(e) if e.code() == -25300 => return Ok(vec![]),
        Err(e) => return Err(ErrorFirma::Dispositivo(e.to_string())),
    };
    Ok(resultados
        .into_iter()
        .filter_map(|r| match r {
            SearchResult::Ref(Reference::Identity(i)) => Some(i),
            _ => None,
        })
        .collect())
}

/// Identidades con certificados que permiten firmar (RSA o ECDSA P-256/P-384). `llaveros`: solo esos archivos
/// (para pruebas); `None` = la lista de búsqueda del usuario.
pub fn identidades(llaveros: Option<&[PathBuf]>) -> Result<Vec<IdentidadLlavero>, ErrorFirma> {
    let mut out: Vec<IdentidadLlavero> = Vec::new();
    for i in identidades_crudas(llaveros)? {
        let Ok(cert) = i.certificate() else { continue };
        let der = cert.to_der();
        let Ok(info) = info_certificado(&der) else { continue };
        if !info.uso_firma || algoritmo_de(&der).is_err() || out.iter().any(|x| x.huella == info.huella) {
            continue;
        }
        out.push(IdentidadLlavero { huella: info.huella.clone(), info });
    }
    Ok(out)
}

pub struct LlaveroMac {
    identidad: SecIdentity,
    certificado: Vec<u8>,
    cadena: Vec<Vec<u8>>,
    algoritmo: AlgoritmoClave,
}

impl LlaveroMac {
    pub fn abrir(huella: &str, llaveros: Option<&[PathBuf]>) -> Result<LlaveroMac, ErrorFirma> {
        for i in identidades_crudas(llaveros)? {
            let Ok(cert) = i.certificate() else { continue };
            let der = cert.to_der();
            if crate::firmante::hex(&<sha2::Sha256 as sha2::Digest>::digest(&der)) != huella {
                continue;
            }
            let algoritmo = algoritmo_de(&der)?;
            let mut pool = cadena_del_sistema(&cert);
            pool.extend(certificados(llaveros));
            let cadena = crate::firmante::ordenar_cadena(&der, &pool);
            return Ok(LlaveroMac { cadena, certificado: der, identidad: i, algoritmo });
        }
        Err(ErrorFirma::SinClave)
    }
}

/// Certificados guardados en los llaveros (para completar la cadena con intermedios importados con el .p12).
fn certificados(llaveros: Option<&[PathBuf]>) -> Vec<Vec<u8>> {
    let mut op = ItemSearchOptions::new();
    op.class(ItemClass::certificate()).load_refs(true).limit(Limit::All);
    let abiertos: Vec<SecKeychain>;
    if let Some(rutas) = llaveros {
        abiertos = rutas.iter().filter_map(|r| SecKeychain::open(r).ok()).collect();
        op.keychains(&abiertos);
    }
    op.search()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|r| match r {
            SearchResult::Ref(Reference::Certificate(c)) => Some(c.to_der()),
            _ => None,
        })
        .collect()
}

/// Emisores del certificado que conoce el sistema (Llavero y raíces), sin el propio certificado y sin red.
fn cadena_del_sistema(cert: &SecCertificate) -> Vec<Vec<u8>> {
    let Ok(mut t) = SecTrust::create_with_certificates(std::slice::from_ref(cert), &[SecPolicy::create_x509()]) else { return vec![] };
    let _ = t.set_network_fetch_allowed(false);
    let _ = t.evaluate_with_error();
    t.chain().into_iter().skip(1).map(|c| c.to_der()).collect()
}

impl Firmante for LlaveroMac {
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
        let clave = self.identidad.private_key().map_err(|e| ErrorFirma::Dispositivo(e.to_string()))?;
        let alg = match self.algoritmo {
            AlgoritmoClave::Rsa => Algorithm::RSASignatureDigestPKCS1v15SHA256,
            AlgoritmoClave::EcP256 | AlgoritmoClave::EcP384 => Algorithm::ECDSASignatureDigestX962SHA256,
        };
        clave.create_signature(alg, resumen).map_err(|e| {
            // errSecUserCanceled (-128) o errSecAuthFailed (-25293): el usuario no dio permiso.
            if matches!(e.code(), -128 | -25293) { ErrorFirma::Cancelado } else { ErrorFirma::Dispositivo(e.description().to_string()) }
        })
    }
}

pub fn cadena_conocida(cert: &[u8]) -> Vec<Vec<u8>> {
    SecCertificate::from_der(cert).map(|c| cadena_del_sistema(&c)).unwrap_or_default()
}
