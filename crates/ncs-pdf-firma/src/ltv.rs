// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Información de revocación para PAdES B-LT: por cada certificado de la cadena (salvo la raíz), una respuesta
//! OCSP (dirección en la extensión AIA) o, si no hay o falla, la CRL (dirección en CRLDP). Todo va al `/DSS`.

use crate::cms::OID_SHA1;
use crate::red::Red;
use crate::ErrorFirma;
use der::asn1::{Ia5String, OctetString};
use der::{Decode, Encode};
use sha1::{Digest, Sha1};
use spki::AlgorithmIdentifierOwned;
use x509_cert::ext::pkix::name::{DistributionPointName, GeneralName};
use x509_cert::ext::pkix::{AuthorityInfoAccessSyntax, CrlDistributionPoints};
use x509_cert::Certificate;
use x509_ocsp::{BasicOcspResponse, CertId, CertStatus, OcspRequest, OcspResponse, OcspResponseStatus, Request, TbsRequest, Version};

const OID_OCSP: der::oid::ObjectIdentifier = der::oid::ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.48.1");
const OID_OCSP_BASIC: der::oid::ObjectIdentifier = der::oid::ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.48.1.1");

#[derive(Debug, Clone, Default)]
pub struct Revocacion {
    pub certs: Vec<Vec<u8>>,
    /// Respuestas OCSP completas (`OCSPResponse` DER), como pide el `/DSS`.
    pub ocsps: Vec<Vec<u8>>,
    pub crls: Vec<Vec<u8>>,
    /// Certificados para los que no se consiguió información (nombre para mostrar).
    pub faltan: Vec<String>,
    /// Certificados revocados (nombre para mostrar).
    pub revocados: Vec<String>,
}

impl Revocacion {
    pub fn completa(&self) -> bool {
        self.faltan.is_empty()
    }
}

/// Recolecta la revocación de `cadena` (hoja primero, después sus emisores en orden).
pub fn recolectar(red: &dyn Red, cadena: &[Vec<u8>]) -> Revocacion {
    let mut r = Revocacion::default();
    let certs: Vec<Certificate> = cadena.iter().filter_map(|d| Certificate::from_der(d).ok()).collect();
    for d in cadena {
        if !r.certs.contains(d) {
            r.certs.push(d.clone());
        }
    }
    for c in &certs {
        let tbs = &c.tbs_certificate;
        if tbs.subject == tbs.issuer {
            continue; // raíz
        }
        let nombre = crate::firmante::nombre_corto(&tbs.subject);
        let Some(emisor) = certs.iter().find(|e| e.tbs_certificate.subject == tbs.issuer) else {
            r.faltan.push(nombre);
            continue;
        };
        match ocsp(red, c, emisor) {
            Ok((resp, revocado, extra)) => {
                r.ocsps.push(resp);
                for x in extra {
                    if !r.certs.contains(&x) {
                        r.certs.push(x);
                    }
                }
                if revocado {
                    r.revocados.push(nombre);
                }
                continue;
            }
            Err(_) => {}
        }
        match crl(red, c) {
            Ok((lista, revocado)) => {
                if !r.crls.contains(&lista) {
                    r.crls.push(lista);
                }
                if revocado {
                    r.revocados.push(nombre);
                }
            }
            Err(_) => r.faltan.push(nombre),
        }
    }
    r
}

fn urls_aia(c: &Certificate) -> Vec<String> {
    let Ok(Some((_, aia))) = c.tbs_certificate.get::<AuthorityInfoAccessSyntax>() else { return vec![] };
    aia.0
        .iter()
        .filter(|a| a.access_method == OID_OCSP)
        .filter_map(|a| match &a.access_location {
            GeneralName::UniformResourceIdentifier(u) => Some(u.to_string()),
            _ => None,
        })
        .collect()
}

fn urls_crl(c: &Certificate) -> Vec<String> {
    let Ok(Some((_, dps))) = c.tbs_certificate.get::<CrlDistributionPoints>() else { return vec![] };
    let mut out = Vec::new();
    for dp in dps.0 {
        if let Some(DistributionPointName::FullName(nombres)) = dp.distribution_point {
            for n in nombres {
                if let GeneralName::UniformResourceIdentifier(u) = n {
                    out.push(Ia5String::to_string(&u));
                }
            }
        }
    }
    out
}

fn cert_id(c: &Certificate, emisor: &Certificate) -> Result<CertId, ErrorFirma> {
    let nombre = emisor.tbs_certificate.subject.to_der()?;
    let clave = emisor.tbs_certificate.subject_public_key_info.subject_public_key.raw_bytes();
    Ok(CertId {
        hash_algorithm: AlgorithmIdentifierOwned { oid: OID_SHA1, parameters: Some(der::asn1::Any::null()) },
        issuer_name_hash: OctetString::new(Sha1::digest(&nombre).to_vec())?,
        issuer_key_hash: OctetString::new(Sha1::digest(clave).to_vec())?,
        serial_number: c.tbs_certificate.serial_number.clone(),
    })
}

/// Pide el estado de `c` por OCSP. Devuelve la respuesta, si está revocado y los certificados que trae.
fn ocsp(red: &dyn Red, c: &Certificate, emisor: &Certificate) -> Result<(Vec<u8>, bool, Vec<Vec<u8>>), ErrorFirma> {
    let id = cert_id(c, emisor)?;
    let pedido = OcspRequest {
        tbs_request: TbsRequest {
            version: Version::V1,
            requestor_name: None,
            request_list: vec![Request { req_cert: id.clone(), single_request_extensions: None }],
            request_extensions: None,
        },
        optional_signature: None,
    };
    let cuerpo = pedido.to_der()?;
    let mut ultimo = ErrorFirma::Red("sin dirección OCSP".into());
    for url in urls_aia(c) {
        match red.post(&url, "application/ocsp-request", &cuerpo) {
            Ok(resp) => match leer_ocsp(&resp, &id) {
                Ok((revocado, certs)) => return Ok((resp, revocado, certs)),
                Err(e) => ultimo = e,
            },
            Err(e) => ultimo = e,
        }
    }
    Err(ultimo)
}

/// Comprueba una respuesta OCSP: estado exitoso, respuesta básica con nuestro certificado.
fn leer_ocsp(der: &[u8], id: &CertId) -> Result<(bool, Vec<Vec<u8>>), ErrorFirma> {
    let r = OcspResponse::from_der(der)?;
    if r.response_status != OcspResponseStatus::Successful {
        return Err(ErrorFirma::Red(format!("OCSP: {:?}", r.response_status)));
    }
    let bytes = r.response_bytes.ok_or_else(|| ErrorFirma::Red("OCSP sin respuesta".into()))?;
    if bytes.response_type != OID_OCSP_BASIC {
        return Err(ErrorFirma::Red("OCSP de tipo desconocido".into()));
    }
    let basica = BasicOcspResponse::from_der(bytes.response.as_bytes())?;
    let una = basica
        .tbs_response_data
        .responses
        .iter()
        .find(|s| s.cert_id.serial_number == id.serial_number && s.cert_id.issuer_key_hash == id.issuer_key_hash)
        .ok_or_else(|| ErrorFirma::Red("OCSP no responde por el certificado".into()))?;
    let revocado = match &una.cert_status {
        CertStatus::Good(_) => false,
        CertStatus::Revoked(_) => true,
        CertStatus::Unknown(_) => return Err(ErrorFirma::Red("OCSP: estado desconocido".into())),
    };
    let certs = basica.certs.unwrap_or_default().iter().filter_map(|c| c.to_der().ok()).collect();
    Ok((revocado, certs))
}

/// Baja la CRL de `c` y dice si está revocado.
fn crl(red: &dyn Red, c: &Certificate) -> Result<(Vec<u8>, bool), ErrorFirma> {
    let mut ultimo = ErrorFirma::Red("sin dirección de CRL".into());
    for url in urls_crl(c) {
        match red.get(&url) {
            Ok(d) => match x509_cert::crl::CertificateList::from_der(&d) {
                Ok(lista) => {
                    let revocado = lista
                        .tbs_cert_list
                        .revoked_certificates
                        .as_ref()
                        .is_some_and(|r| r.iter().any(|x| x.serial_number == c.tbs_certificate.serial_number));
                    return Ok((d, revocado));
                }
                Err(e) => ultimo = ErrorFirma::Red(format!("CRL ilegible: {e}")),
            },
            Err(e) => ultimo = e,
        }
    }
    Err(ultimo)
}
