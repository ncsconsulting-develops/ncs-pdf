// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! El trait [`Firmante`]: de dónde sale la clave. Cada origen lo implementa:
//!
//! - [`crate::p12::ArchivoP12`]: archivo .p12/.pfx con contraseña (la clave vive en memoria, se borra al soltarla).
//! - `LlaveroMac` (`plataforma::macos`): la clave no sale del Llavero; macOS pide permiso.
//! - [`crate::pkcs11::TokenPkcs11`]: token USB o tarjeta con su biblioteca PKCS#11; el PIN se pide cada vez.
//! - **Futuro**: un servicio de firma en línea sería otro `impl Firmante` que manda el resumen (nunca el documento)
//!   y recibe la firma; el resto (CMS, PAdES, verificación) no cambia.

use crate::ErrorFirma;
use der::asn1::{Ia5StringRef, PrintableStringRef, Utf8StringRef};
use der::{Decode, Encode};
use serde::Serialize;
use sha2::{Digest, Sha256};
use x509_cert::Certificate;

/// Tipo de clave del firmante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AlgoritmoClave {
    Rsa,
    EcP256,
    EcP384,
}

/// Origen de una clave de firma.
pub trait Firmante: Send {
    /// Certificado del firmante (DER).
    fn certificado(&self) -> &[u8];
    /// Certificados intermedios (y la raíz, si se tiene), en orden desde el emisor del firmante (DER).
    fn cadena(&self) -> &[Vec<u8>];
    fn algoritmo(&self) -> AlgoritmoClave;
    /// Firma un resumen SHA-256: RSA PKCS#1 v1.5 o ECDSA codificada en DER.
    fn firmar_resumen(&mut self, resumen: &[u8; 32]) -> Result<Vec<u8>, ErrorFirma>;
}

/// Datos de un certificado para mostrar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InfoCertificado {
    /// Nombre común (CN) del titular, o el nombre completo si no tiene.
    pub nombre: String,
    pub emisor: String,
    /// RUT u otro número de serie del titular (atributo `serialNumber`), si lo trae.
    pub identificador: Option<String>,
    pub serie: String,
    /// Validez en ISO 8601 (UTC).
    pub desde: String,
    pub hasta: String,
    /// SHA-256 del certificado, hexadecimal en minúsculas.
    pub huella: String,
    /// `true` si el uso de la clave permite firmar (o no lo restringe).
    pub uso_firma: bool,
}

/// Texto de un atributo de nombre (UTF8String, PrintableString o IA5String).
fn texto_atributo(v: &der::Any) -> String {
    if let Ok(s) = v.decode_as::<Utf8StringRef<'_>>() {
        return s.as_str().to_string();
    }
    if let Ok(s) = v.decode_as::<PrintableStringRef<'_>>() {
        return s.as_str().to_string();
    }
    if let Ok(s) = v.decode_as::<Ia5StringRef<'_>>() {
        return s.as_str().to_string();
    }
    String::from_utf8_lossy(v.value()).into_owned()
}

/// Primer valor del atributo `oid` en un nombre X.500.
pub(crate) fn atributo(nombre: &x509_cert::name::Name, oid: der::oid::ObjectIdentifier) -> Option<String> {
    nombre.0.iter().flat_map(|rdn| rdn.0.iter()).find(|a| a.oid == oid).map(|a| texto_atributo(&a.value))
}

const OID_CN: der::oid::ObjectIdentifier = der::oid::ObjectIdentifier::new_unwrap("2.5.4.3");
const OID_SERIAL: der::oid::ObjectIdentifier = der::oid::ObjectIdentifier::new_unwrap("2.5.4.5");
const OID_O: der::oid::ObjectIdentifier = der::oid::ObjectIdentifier::new_unwrap("2.5.4.10");

/// Nombre para mostrar: el CN, o la organización, o el nombre completo.
pub(crate) fn nombre_corto(n: &x509_cert::name::Name) -> String {
    atributo(n, OID_CN).or_else(|| atributo(n, OID_O)).unwrap_or_else(|| n.to_string())
}

pub(crate) fn iso(t: &x509_cert::time::Time) -> String {
    let d = t.to_date_time();
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", d.year(), d.month(), d.day(), d.hour(), d.minutes(), d.seconds())
}

pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn info_certificado(der: &[u8]) -> Result<InfoCertificado, ErrorFirma> {
    let c = Certificate::from_der(der)?;
    let tbs = &c.tbs_certificate;
    let uso_firma = match tbs.get::<x509_cert::ext::pkix::KeyUsage>() {
        Ok(Some((_, ku))) => {
            ku.0.contains(x509_cert::ext::pkix::KeyUsages::DigitalSignature)
                || ku.0.contains(x509_cert::ext::pkix::KeyUsages::NonRepudiation)
        }
        _ => true,
    };
    Ok(InfoCertificado {
        nombre: nombre_corto(&tbs.subject),
        emisor: nombre_corto(&tbs.issuer),
        identificador: atributo(&tbs.subject, OID_SERIAL),
        serie: hex(tbs.serial_number.as_bytes()),
        desde: iso(&tbs.validity.not_before),
        hasta: iso(&tbs.validity.not_after),
        huella: hex(&Sha256::digest(der)),
        uso_firma,
    })
}

const OID_RSA: der::oid::ObjectIdentifier = der::oid::ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.1");
const OID_EC: der::oid::ObjectIdentifier = der::oid::ObjectIdentifier::new_unwrap("1.2.840.10045.2.1");
const OID_P256: der::oid::ObjectIdentifier = der::oid::ObjectIdentifier::new_unwrap("1.2.840.10045.3.1.7");
const OID_P384: der::oid::ObjectIdentifier = der::oid::ObjectIdentifier::new_unwrap("1.3.132.0.34");

/// Tipo de clave pública del certificado.
pub fn algoritmo_de(der: &[u8]) -> Result<AlgoritmoClave, ErrorFirma> {
    let c = Certificate::from_der(der)?;
    let spki = &c.tbs_certificate.subject_public_key_info;
    if spki.algorithm.oid == OID_RSA {
        return Ok(AlgoritmoClave::Rsa);
    }
    if spki.algorithm.oid == OID_EC {
        let curva = spki.algorithm.parameters.as_ref().and_then(|p| p.decode_as::<der::oid::ObjectIdentifier>().ok());
        return match curva {
            Some(o) if o == OID_P256 => Ok(AlgoritmoClave::EcP256),
            Some(o) if o == OID_P384 => Ok(AlgoritmoClave::EcP384),
            o => Err(ErrorFirma::Algoritmo(format!("curva {o:?}"))),
        };
    }
    Err(ErrorFirma::Algoritmo(spki.algorithm.oid.to_string()))
}

/// Ordena la cadena del certificado `hoja` con los certificados de `pool` (de cualquier orden, con extras):
/// emisor de la hoja, emisor de ese, … hasta la raíz o hasta que falte uno. Sin la hoja ni repetidos.
pub fn ordenar_cadena(hoja: &[u8], pool: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let Ok(mut actual) = Certificate::from_der(hoja) else { return out };
    for _ in 0..10 {
        let tbs = &actual.tbs_certificate;
        if tbs.issuer == tbs.subject {
            break;
        }
        let emisor = pool.iter().find(|d| {
            d.as_slice() != hoja
                && !out.contains(d)
                && Certificate::from_der(d).is_ok_and(|c| c.tbs_certificate.subject == tbs.issuer)
        });
        match emisor {
            Some(d) => {
                out.push(d.clone());
                match Certificate::from_der(d) {
                    Ok(c) => actual = c,
                    Err(_) => break,
                }
            }
            None => break,
        }
    }
    out
}

/// `DigestInfo` de un resumen SHA-256 (lo que firma RSA PKCS#1 v1.5 «crudo», p. ej. con `CKM_RSA_PKCS`).
pub fn digest_info_sha256(resumen: &[u8; 32]) -> Vec<u8> {
    let mut v = vec![0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05, 0x00, 0x04, 0x20];
    v.extend_from_slice(resumen);
    v
}

/// Firma ECDSA cruda (r ‖ s, como la da PKCS#11) a DER.
pub fn ecdsa_crudo_a_der(crudo: &[u8]) -> Result<Vec<u8>, ErrorFirma> {
    if crudo.is_empty() || crudo.len() % 2 != 0 {
        return Err(ErrorFirma::Formato("firma ECDSA".into()));
    }
    let (r, s) = crudo.split_at(crudo.len() / 2);
    let entero = |x: &[u8]| -> Result<Vec<u8>, ErrorFirma> {
        Ok(der::asn1::UintRef::new(x)?.to_der()?)
    };
    let mut cuerpo = entero(r)?;
    cuerpo.extend(entero(s)?);
    let mut out = vec![0x30];
    let n = cuerpo.len();
    if n < 0x80 {
        out.push(n as u8);
    } else {
        out.extend_from_slice(&[0x81, n as u8]);
    }
    out.extend(cuerpo);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_info() {
        let d = digest_info_sha256(&[7; 32]);
        assert_eq!(d.len(), 51);
        assert_eq!(&d[19..], &[7; 32]);
    }

    #[test]
    fn ecdsa_a_der() {
        let der = ecdsa_crudo_a_der(&[[0x80; 32], [0x01; 32]].concat()).unwrap();
        // r con el bit alto prendido lleva un 0 delante.
        assert_eq!(&der[..4], &[0x30, 0x45, 0x02, 0x21]);
        assert_eq!(der[4], 0);
        let sig = p256::ecdsa::Signature::from_der(&der).unwrap();
        assert_eq!(sig.r().to_bytes()[..], [0x80; 32]);
    }
}
