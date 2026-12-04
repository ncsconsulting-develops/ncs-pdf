// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! CMS `SignedData` separado (CAdES) para PAdES (ETSI EN 319 142-1, perfil básico):
//!
//! - Atributos firmados: `content-type` (id-data), `message-digest` (SHA-256 del documento) y
//!   `signing-certificate-v2` (SHA-256 del certificado del firmante con su emisor y número de serie). Sin
//!   `signing-time`: en PAdES la hora declarada va en `/M` del diccionario de firma.
//! - Certificados: el del firmante y su cadena.
//! - Atributo sin firmar opcional: `signature-time-stamp` (RFC 3161) sobre el valor de la firma (B-T).

use crate::firmante::{AlgoritmoClave, Firmante};
use crate::ErrorFirma;
use cms::cert::{CertificateChoices, IssuerAndSerialNumber};
use cms::content_info::{CmsVersion, ContentInfo};
use cms::signed_data::{CertificateSet, EncapsulatedContentInfo, SignedData, SignerIdentifier, SignerInfo, SignerInfos};
use der::asn1::{Any, ObjectIdentifier, OctetString, SetOfVec};
use der::{Decode, Encode, Sequence};
use sha2::{Digest, Sha256};
use spki::AlgorithmIdentifierOwned;
use x509_cert::attr::Attribute;
use x509_cert::ext::pkix::name::GeneralName;
use x509_cert::serial_number::SerialNumber;
use x509_cert::Certificate;

pub const OID_DATA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.1");
pub const OID_SIGNED_DATA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.2");
pub const OID_CONTENT_TYPE: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.3");
pub const OID_MESSAGE_DIGEST: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.4");
pub const OID_SIGNING_TIME: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.5");
pub const OID_SIGNING_CERT_V2: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.47");
pub const OID_SIGNING_CERT: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.12");
pub const OID_TIMESTAMP_TOKEN: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.14");
pub const OID_SHA1: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.14.3.2.26");
pub const OID_SHA256: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.1");
pub const OID_SHA384: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.2");
pub const OID_SHA512: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.3");
pub const OID_RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.1");
pub const OID_SHA256_RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.11");
pub const OID_SHA384_RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.12");
pub const OID_SHA512_RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.13");
pub const OID_SHA1_RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.5");
pub const OID_ECDSA_SHA256: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.4.3.2");
pub const OID_ECDSA_SHA384: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.4.3.3");
pub const OID_ECDSA_SHA512: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.4.3.4");

/// `IssuerSerial` (RFC 5035).
#[derive(Clone, Debug, Sequence)]
struct IssuerSerial {
    issuer: Vec<GeneralName>,
    serial_number: SerialNumber,
}

/// `ESSCertIDv2` con el algoritmo por omisión (SHA-256), que en DER no se escribe.
#[derive(Clone, Debug, Sequence)]
struct EssCertIdV2 {
    cert_hash: OctetString,
    issuer_serial: IssuerSerial,
}

#[derive(Clone, Debug, Sequence)]
struct SigningCertificateV2 {
    certs: Vec<EssCertIdV2>,
}

/// `ESSCertIDv2` tal como puede venir de otros programas (con el algoritmo escrito o no).
#[derive(Clone, Debug, Sequence)]
struct EssCertIdV2Leido {
    #[asn1(optional = "true")]
    hash_algorithm: Option<AlgorithmIdentifierOwned>,
    cert_hash: OctetString,
    #[asn1(optional = "true")]
    issuer_serial: Option<Any>,
}

#[derive(Clone, Debug, Sequence)]
struct SigningCertificateV2Leido {
    certs: Vec<EssCertIdV2Leido>,
    #[asn1(optional = "true")]
    policies: Option<Any>,
}

fn alg(oid: ObjectIdentifier, nulo: bool) -> AlgorithmIdentifierOwned {
    AlgorithmIdentifierOwned { oid, parameters: if nulo { Some(Any::null()) } else { None } }
}

fn atributo(oid: ObjectIdentifier, valor: Any) -> Result<Attribute, ErrorFirma> {
    let mut values = SetOfVec::new();
    values.insert(valor)?;
    Ok(Attribute { oid, values })
}

/// Un `SignedData` armado y firmado, al que todavía se le puede agregar el sello de tiempo.
pub struct Cms {
    datos: SignedData,
}

impl Cms {
    /// Valor de la firma (lo que sella la TSA).
    pub fn firma(&self) -> &[u8] {
        self.datos.signer_infos.0.get(0).map(|s| s.signature.as_bytes()).unwrap_or_default()
    }

    /// Agrega el token de sello de tiempo (un `ContentInfo` DER) como atributo sin firmar.
    pub fn agregar_sello(&mut self, token: &[u8]) -> Result<(), ErrorFirma> {
        let valor = Any::from_der(token)?;
        let mut infos: Vec<SignerInfo> = self.datos.signer_infos.0.iter().cloned().collect();
        let si = infos.first_mut().ok_or_else(|| ErrorFirma::Interno("sin SignerInfo".into()))?;
        let mut attrs = si.unsigned_attrs.clone().unwrap_or_default();
        attrs.insert(atributo(OID_TIMESTAMP_TOKEN, valor)?)?;
        si.unsigned_attrs = Some(attrs);
        self.datos.signer_infos = SignerInfos(SetOfVec::try_from(infos)?);
        Ok(())
    }

    /// `ContentInfo` DER, listo para `/Contents`.
    pub fn a_der(&self) -> Result<Vec<u8>, ErrorFirma> {
        let ci = ContentInfo { content_type: OID_SIGNED_DATA, content: Any::encode_from(&self.datos)? };
        Ok(ci.to_der()?)
    }
}

/// Arma y firma el CMS para un documento cuyo resumen SHA-256 es `resumen`.
pub fn armar(f: &mut dyn Firmante, resumen: &[u8; 32]) -> Result<Cms, ErrorFirma> {
    let cert = Certificate::from_der(f.certificado())?;
    let tbs = &cert.tbs_certificate;

    let ess = SigningCertificateV2 {
        certs: vec![EssCertIdV2 {
            cert_hash: OctetString::new(Sha256::digest(f.certificado()).to_vec())?,
            issuer_serial: IssuerSerial {
                issuer: vec![GeneralName::DirectoryName(tbs.issuer.clone())],
                serial_number: tbs.serial_number.clone(),
            },
        }],
    };
    let mut firmados = SetOfVec::new();
    firmados.insert(atributo(OID_CONTENT_TYPE, Any::encode_from(&OID_DATA)?)?)?;
    firmados.insert(atributo(OID_MESSAGE_DIGEST, Any::encode_from(&OctetString::new(resumen.to_vec())?)?)?)?;
    firmados.insert(atributo(OID_SIGNING_CERT_V2, Any::encode_from(&ess)?)?)?;

    // Se firma la codificación DER del SET OF (etiqueta 0x31), no la del [0] implícito.
    let a_firmar = firmados.to_der()?;
    let resumen_attrs: [u8; 32] = Sha256::digest(&a_firmar).into();
    let firma = f.firmar_resumen(&resumen_attrs)?;
    let algoritmo_firma = match f.algoritmo() {
        AlgoritmoClave::Rsa => alg(OID_SHA256_RSA, true),
        AlgoritmoClave::EcP256 | AlgoritmoClave::EcP384 => alg(OID_ECDSA_SHA256, false),
    };

    let si = SignerInfo {
        version: CmsVersion::V1,
        sid: SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
            issuer: tbs.issuer.clone(),
            serial_number: tbs.serial_number.clone(),
        }),
        digest_alg: alg(OID_SHA256, false),
        signed_attrs: Some(firmados),
        signature_algorithm: algoritmo_firma,
        signature: OctetString::new(firma)?,
        unsigned_attrs: None,
    };
    let mut certs = SetOfVec::new();
    certs.insert(CertificateChoices::Certificate(cert.clone()))?;
    for d in f.cadena() {
        let c = Certificate::from_der(d)?;
        if !certs.iter().any(|x| matches!(x, CertificateChoices::Certificate(y) if *y == c)) {
            certs.insert(CertificateChoices::Certificate(c))?;
        }
    }
    let mut digests = SetOfVec::new();
    digests.insert(alg(OID_SHA256, false))?;
    let mut infos = SetOfVec::new();
    infos.insert(si)?;
    Ok(Cms {
        datos: SignedData {
            version: CmsVersion::V1,
            digest_algorithms: digests,
            encap_content_info: EncapsulatedContentInfo { econtent_type: OID_DATA, econtent: None },
            certificates: Some(CertificateSet(certs)),
            crls: None,
            signer_infos: SignerInfos(infos),
        },
    })
}

/// Lo que importa de un CMS firmado, para verificarlo.
#[derive(Debug, Clone)]
pub struct CmsLeido {
    /// Todos los certificados que trae (DER).
    pub certificados: Vec<Vec<u8>>,
    /// Certificado del firmante (DER), si está entre los que trae.
    pub firmante: Option<Vec<u8>>,
    pub algoritmo_resumen: ObjectIdentifier,
    pub algoritmo_firma: ObjectIdentifier,
    /// DER del SET OF de atributos firmados (lo que se firmó), si hay.
    pub atributos_firmados: Option<Vec<u8>>,
    pub resumen_mensaje: Option<Vec<u8>>,
    pub tiene_signing_time: bool,
    pub tiene_signing_certificate: bool,
    /// (algoritmo, resumen) del certificado del firmante según `signing-certificate-v2`, si lo trae.
    pub ess: Option<(ObjectIdentifier, Vec<u8>)>,
    /// Valor del atributo `content-type`, si lo trae.
    pub content_type: Option<ObjectIdentifier>,
    pub firma: Vec<u8>,
    /// Token de sello de tiempo (ContentInfo DER), si hay.
    pub sello: Option<Vec<u8>>,
    /// Tipo de contenido encapsulado (id-data en firmas de PDF; TSTInfo en sellos).
    pub tipo_contenido: ObjectIdentifier,
    /// Contenido encapsulado (en los tokens de sello de tiempo, el TSTInfo DER).
    pub contenido: Option<Vec<u8>>,
}

pub fn leer(der: &[u8]) -> Result<CmsLeido, ErrorFirma> {
    let ci = ContentInfo::from_der(der)?;
    if ci.content_type != OID_SIGNED_DATA {
        return Err(ErrorFirma::Formato("no es un SignedData".into()));
    }
    let sd: SignedData = ci.content.decode_as()?;
    let certs: Vec<Certificate> = sd
        .certificates
        .as_ref()
        .map(|c| c.0.iter().filter_map(|x| if let CertificateChoices::Certificate(c) = x { Some(c.clone()) } else { None }).collect())
        .unwrap_or_default();
    let si = sd.signer_infos.0.get(0).ok_or_else(|| ErrorFirma::Formato("sin firmante".into()))?;
    let firmante = certs.iter().find(|c| match &si.sid {
        SignerIdentifier::IssuerAndSerialNumber(ias) => {
            c.tbs_certificate.issuer == ias.issuer && c.tbs_certificate.serial_number == ias.serial_number
        }
        SignerIdentifier::SubjectKeyIdentifier(ski) => c
            .tbs_certificate
            .get::<x509_cert::ext::pkix::SubjectKeyIdentifier>()
            .ok()
            .flatten()
            .is_some_and(|(_, k)| k.0 == ski.0),
    });
    let buscar = |oid: ObjectIdentifier| si.signed_attrs.as_ref().and_then(|a| a.iter().find(|x| x.oid == oid));
    let resumen_mensaje = buscar(OID_MESSAGE_DIGEST)
        .and_then(|a| a.values.get(0))
        .and_then(|v| v.decode_as::<OctetString>().ok())
        .map(|o| o.as_bytes().to_vec());
    let sello = si
        .unsigned_attrs
        .as_ref()
        .and_then(|a| a.iter().find(|x| x.oid == OID_TIMESTAMP_TOKEN))
        .and_then(|a| a.values.get(0))
        .and_then(|v| v.to_der().ok());
    Ok(CmsLeido {
        certificados: certs.iter().filter_map(|c| c.to_der().ok()).collect(),
        firmante: firmante.and_then(|c| c.to_der().ok()),
        algoritmo_resumen: si.digest_alg.oid,
        algoritmo_firma: si.signature_algorithm.oid,
        // Los bytes exactos que se firmaron; si no se pueden leer crudos (BER), una codificación nueva.
        atributos_firmados: si
            .signed_attrs
            .as_ref()
            .and_then(|a| crate::der_crudo::atributos_firmados(der).or_else(|| a.to_der().ok())),
        resumen_mensaje,
        tiene_signing_time: buscar(OID_SIGNING_TIME).is_some(),
        tiene_signing_certificate: buscar(OID_SIGNING_CERT_V2).is_some() || buscar(OID_SIGNING_CERT).is_some(),
        ess: buscar(OID_SIGNING_CERT_V2)
            .and_then(|a| a.values.get(0))
            .and_then(|v| v.decode_as::<SigningCertificateV2Leido>().ok())
            .and_then(|s| s.certs.into_iter().next())
            .map(|c| (c.hash_algorithm.map(|h| h.oid).unwrap_or(OID_SHA256), c.cert_hash.as_bytes().to_vec())),
        content_type: buscar(OID_CONTENT_TYPE).and_then(|a| a.values.get(0)).and_then(|v| v.decode_as::<ObjectIdentifier>().ok()),
        firma: si.signature.as_bytes().to_vec(),
        sello,
        tipo_contenido: sd.encap_content_info.econtent_type,
        contenido: sd
            .encap_content_info
            .econtent
            .as_ref()
            .and_then(|e| e.decode_as::<OctetString>().ok())
            .map(|o| o.as_bytes().to_vec()),
    })
}
