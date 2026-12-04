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
