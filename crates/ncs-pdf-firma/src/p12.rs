// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Archivo .p12/.pfx (PKCS#12) con contraseña: cifrado clásico (3DES/RC2, Windows u OpenSSL `-legacy`) y moderno
//! (PBES2 con AES). La contraseña no se guarda; la clave vive en memoria mientras dure la firma y se borra al
//! soltarla (`RsaPrivateKey` y las claves de curva elíptica se borran solas; los bytes PKCS#8, con `Zeroizing`).

use crate::firmante::{algoritmo_de, ordenar_cadena, AlgoritmoClave, Firmante};
use crate::ErrorFirma;
use der::Decode;
use p12_keystore::Pkcs12Archive;
use signature::hazmat::PrehashSigner;
use spki::EncodePublicKey;
use zeroize::Zeroizing;

enum Clave {
    Rsa(Box<rsa::RsaPrivateKey>),
    P256(p256::ecdsa::SigningKey),
    P384(p384::ecdsa::SigningKey),
}

pub struct ArchivoP12 {
    certificado: Vec<u8>,
    cadena: Vec<Vec<u8>>,
    algoritmo: AlgoritmoClave,
    clave: Clave,
}

fn error_p12(e: p12_keystore::error::Error) -> ErrorFirma {
    use p12_keystore::error::Error as E;
    match e {
        E::MacError(_) | E::UnpadError | E::InvalidPrivateKey | E::InvalidData => ErrorFirma::Contrasena,
        E::DerError(_) | E::InvalidVersion | E::UnsupportedContentType => ErrorFirma::Formato("no es un archivo .p12/.pfx".into()),
        E::UnsupportedEncryptionScheme | E::UnsupportedMacAlgorithm => ErrorFirma::Algoritmo("cifrado del .p12".into()),
        otro => ErrorFirma::Formato(otro.to_string()),
    }
}

impl ArchivoP12 {
    pub fn abrir(bytes: &[u8], contrasena: &Zeroizing<String>) -> Result<ArchivoP12, ErrorFirma> {
        let archivo = Pkcs12Archive::from_pkcs12(bytes, contrasena.as_str()).map_err(error_p12)?;
        let certs: Vec<Vec<u8>> = archivo.certs.iter().map(|c| c.cert.as_der().to_vec()).collect();
        // La clave y su certificado: el que tiene la misma clave pública.
        for bolsa in &archivo.keys {
            let pkcs8 = Zeroizing::new(bolsa.key.as_der().to_vec());
            let Ok((clave, publica)) = cargar_clave(&pkcs8) else { continue };
            let Some(cert) = certs.iter().find(|c| clave_publica(c).is_some_and(|p| p == publica)) else { continue };
            return Ok(ArchivoP12 {
                certificado: cert.clone(),
                cadena: ordenar_cadena(cert, &certs),
                algoritmo: algoritmo_de(cert)?,
                clave,
            });
        }
        Err(ErrorFirma::SinClave)
    }
}

/// Clave pública (SubjectPublicKeyInfo DER) de un certificado.
fn clave_publica(cert: &[u8]) -> Option<Vec<u8>> {
    let c = x509_cert::Certificate::from_der(cert).ok()?;
    der::Encode::to_der(&c.tbs_certificate.subject_public_key_info).ok()
}

fn cargar_clave(pkcs8: &[u8]) -> Result<(Clave, Vec<u8>), ErrorFirma> {
    use rsa::pkcs8::DecodePrivateKey;
    let err = |e: &dyn std::fmt::Display| ErrorFirma::Formato(e.to_string());
    if let Ok(k) = rsa::RsaPrivateKey::from_pkcs8_der(pkcs8) {
        let publica = k.to_public_key().to_public_key_der().map_err(|e| err(&e))?.to_vec();
        return Ok((Clave::Rsa(Box::new(k)), publica));
    }
    if let Ok(k) = p256::SecretKey::from_pkcs8_der(pkcs8) {
        let publica = k.public_key().to_public_key_der().map_err(|e| err(&e))?.to_vec();
        return Ok((Clave::P256(k.into()), publica));
    }
    if let Ok(k) = p384::SecretKey::from_pkcs8_der(pkcs8) {
        let publica = k.public_key().to_public_key_der().map_err(|e| err(&e))?.to_vec();
        return Ok((Clave::P384(k.into()), publica));
    }
    Err(ErrorFirma::Algoritmo("tipo de clave".into()))
}

impl Firmante for ArchivoP12 {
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
        let e = |e: signature::Error| ErrorFirma::Interno(e.to_string());
        match &self.clave {
            Clave::Rsa(k) => {
                let s = rsa::pkcs1v15::SigningKey::<sha2::Sha256>::new(k.as_ref().clone());
                let firma: rsa::pkcs1v15::Signature = s.sign_prehash(resumen).map_err(e)?;
                Ok(Box::<[u8]>::from(firma).into_vec())
            }
            Clave::P256(k) => {
                let firma: p256::ecdsa::Signature = k.sign_prehash(resumen).map_err(e)?;
                Ok(firma.to_der().as_bytes().to_vec())
            }
            Clave::P384(k) => {
                let firma: p384::ecdsa::Signature = k.sign_prehash(resumen).map_err(e)?;
                Ok(firma.to_der().as_bytes().to_vec())
            }
        }
    }
}
