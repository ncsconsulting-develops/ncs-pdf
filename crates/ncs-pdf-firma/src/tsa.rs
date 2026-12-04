// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Sello de tiempo RFC 3161 sobre el valor de una firma (PAdES B-T).

use crate::cms::{leer, CmsLeido, OID_SHA256};
use crate::red::Red;
use crate::verificar::firma_cms_valida;
use crate::ErrorFirma;
use der::asn1::{Any, Int, OctetString};
use der::{Decode, Encode};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use spki::AlgorithmIdentifier;
use x509_tsp::{MessageImprint, TimeStampReq, TimeStampResp, TspVersion, TstInfo};

/// Pide a la TSA de `url` un sello para `firma` y devuelve el token (ContentInfo DER) ya comprobado.
pub fn sellar(red: &dyn Red, url: &str, firma: &[u8]) -> Result<Vec<u8>, ErrorFirma> {
    let resumen = Sha256::digest(firma).to_vec();
    // Nonce de 8 bytes, positivo y sin ceros delante (DER mínimo: si no, hay TSA que rechazan el pedido).
    let mut nonce = [0u8; 8];
    OsRng.fill_bytes(&mut nonce);
    nonce[0] = (nonce[0] & 0x7F) | 0x01;
    let pedido = TimeStampReq {
        version: TspVersion::V1,
        message_imprint: MessageImprint {
            hash_algorithm: AlgorithmIdentifier { oid: OID_SHA256, parameters: Some(Any::null()) },
            hashed_message: OctetString::new(resumen.clone())?,
        },
        req_policy: None,
        nonce: Some(Int::new(&nonce)?),
        cert_req: true,
        extensions: None,
    };
    let respuesta = red.post(url, "application/timestamp-query", &pedido.to_der()?)?;
    let r = TimeStampResp::from_der(&respuesta).map_err(|e| ErrorFirma::SelloInvalido(format!("respuesta ilegible: {e}")))?;
    let estado = r.status.status as u8;
    if estado > 1 {
        let texto = r.status.status_string.as_ref().map(|s| format!("{s:?}")).unwrap_or_default();
        return Err(ErrorFirma::SelloInvalido(format!("la TSA rechazó el pedido ({estado}) {texto}")));
    }
    let token = r.time_stamp_token.ok_or_else(|| ErrorFirma::SelloInvalido("sin token".into()))?.to_der()?;
    let (leido, tst) = leer_token(&token)?;
    if tst.message_imprint.hashed_message.as_bytes() != resumen.as_slice() {
        return Err(ErrorFirma::SelloInvalido("el sello no corresponde a la firma".into()));
    }
    if tst.nonce.as_ref().map(|n| n.as_bytes()) != Some(Int::new(&nonce)?.as_bytes()) {
        return Err(ErrorFirma::SelloInvalido("nonce distinto".into()));
    }
    if !leido.firmante.as_deref().is_some_and(es_de_sellado) {
        return Err(ErrorFirma::SelloInvalido("el certificado de la TSA no es de sellado de tiempo".into()));
    }
    let contenido = leido.contenido.clone().unwrap_or_default();
    if !firma_cms_valida(&leido, &contenido)? {
        return Err(ErrorFirma::SelloInvalido("la firma de la TSA no es válida".into()));
    }
    Ok(token)
}

/// Lee un token de sello: el CMS y su TSTInfo.
pub fn leer_token(token: &[u8]) -> Result<(CmsLeido, TstInfo), ErrorFirma> {
    let leido = leer(token).map_err(|e| ErrorFirma::SelloInvalido(e.to_string()))?;
    let contenido = leido.contenido.clone().ok_or_else(|| ErrorFirma::SelloInvalido("sin TSTInfo".into()))?;
    let tst = TstInfo::from_der(&contenido).map_err(|e| ErrorFirma::SelloInvalido(e.to_string()))?;
    Ok((leido, tst))
}

/// Hora del sello (ISO 8601, UTC).
pub fn hora(tst: &TstInfo) -> String {
    let d = tst.gen_time.to_date_time();
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", d.year(), d.month(), d.day(), d.hour(), d.minutes(), d.seconds())
}

const OID_TIME_STAMPING: der::oid::ObjectIdentifier = der::oid::ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.3.8");

/// ¿El certificado es de una TSA (uso extendido «timeStamping»)?
pub fn es_de_sellado(cert: &[u8]) -> bool {
    x509_cert::Certificate::from_der(cert)
        .ok()
        .and_then(|c| c.tbs_certificate.get::<x509_cert::ext::pkix::ExtendedKeyUsage>().ok().flatten())
        .is_some_and(|(_, eku)| eku.0.contains(&OID_TIME_STAMPING))
}
