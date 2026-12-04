// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! La única puerta a la red de la firma digital. Solo se usa para la TSA que el usuario configuró y, si activó LTV,
//! para los OCSP y CRL que indican los certificados. Nunca se manda el documento: a la TSA va un resumen SHA-256 de
//! la firma; al OCSP, el número de serie del certificado.

use crate::ErrorFirma;
use std::io::Read;
use std::time::Duration;

/// Tope de lo que se acepta de un servidor (una CRL grande puede tener varios MB).
const MAX_RESPUESTA: u64 = 20 * 1024 * 1024;

pub trait Red: Send + Sync {
    fn post(&self, url: &str, tipo: &str, cuerpo: &[u8]) -> Result<Vec<u8>, ErrorFirma>;
    fn get(&self, url: &str) -> Result<Vec<u8>, ErrorFirma>;
}

/// HTTP y HTTPS con el TLS y los certificados raíz del sistema.
pub struct RedHttp {
    agente: ureq::Agent,
}

impl Default for RedHttp {
    fn default() -> Self {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
        let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(true)
            .user_agent("NCS PDF")
            .tls_config(tls)
            .build();
        RedHttp { agente: config.into() }
    }
}

fn comprobar_url(url: &str) -> Result<(), ErrorFirma> {
    let u = url.to_ascii_lowercase();
    if u.starts_with("http://") || u.starts_with("https://") {
        Ok(())
    } else {
        Err(ErrorFirma::Red(format!("dirección no válida: {url}")))
    }
}

fn leer(r: ureq::http::Response<ureq::Body>) -> Result<Vec<u8>, ErrorFirma> {
    let mut v = Vec::new();
    r.into_body().into_reader().take(MAX_RESPUESTA).read_to_end(&mut v).map_err(|e| ErrorFirma::Red(e.to_string()))?;
    Ok(v)
}

impl Red for RedHttp {
    fn post(&self, url: &str, tipo: &str, cuerpo: &[u8]) -> Result<Vec<u8>, ErrorFirma> {
        comprobar_url(url)?;
        let r = self.agente.post(url).header("Content-Type", tipo).send(cuerpo).map_err(|e| ErrorFirma::Red(e.to_string()))?;
        leer(r)
    }
    fn get(&self, url: &str) -> Result<Vec<u8>, ErrorFirma> {
        comprobar_url(url)?;
        let r = self.agente.get(url).call().map_err(|e| ErrorFirma::Red(e.to_string()))?;
        leer(r)
    }
}

/// Sin red: cualquier intento es un error. Es la que se usa cuando el usuario no configuró TSA ni LTV.
pub struct SinRed;

impl Red for SinRed {
    fn post(&self, url: &str, _: &str, _: &[u8]) -> Result<Vec<u8>, ErrorFirma> {
        Err(ErrorFirma::Red(format!("conexión no permitida: {url}")))
    }
    fn get(&self, url: &str) -> Result<Vec<u8>, ErrorFirma> {
        Err(ErrorFirma::Red(format!("conexión no permitida: {url}")))
    }
}
