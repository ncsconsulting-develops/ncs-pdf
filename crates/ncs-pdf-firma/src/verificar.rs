// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Verificación de las firmas digitales de un PDF: integridad (¿cambió lo firmado?), firma criptográfica,
//! sello de tiempo, qué cambió después (más firmas, datos de validación u otros cambios), confianza en la cadena
//! (contra los certificados raíz del sistema) y nivel PAdES estimado.

use crate::cms::{self, CmsLeido};
use crate::firmante::{info_certificado, ordenar_cadena, InfoCertificado};
use crate::ErrorFirma;
use der::asn1::ObjectIdentifier;
use der::Decode;
use ncs_pdf_core::FirmaCruda;
use serde::Serialize;
use sha2::Digest;
use signature::hazmat::PrehashVerifier;
use spki::DecodePublicKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Integridad {
    /// Lo firmado no cambió y la firma corresponde al certificado.
    Intacta,
    /// Lo firmado cambió o la firma no corresponde.
    Alterada,
    /// No se pudo leer la firma (formato dañado o no soportado).
    Ilegible,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "estado", content = "detalle", rename_all = "snake_case")]
pub enum Confianza {
    /// La cadena llega a un certificado raíz de confianza del sistema.
    Confiable,
    NoConfiable(String),
    /// No se pudo comprobar (otra plataforma, o firma ilegible).
    NoComprobada,
}

#[derive(Debug, Clone, Serialize)]
pub struct EstadoFirma {
    pub campo: String,
    pub firmante: Option<InfoCertificado>,
    /// `/Name` del diccionario de firma (lo que declaró el programa que firmó).
    pub nombre_declarado: Option<String>,
    /// `/M` en ISO 8601 (hora del computador del firmante, no comprobada).
    pub hora_declarada: Option<String>,
    /// Hora del sello de tiempo (ISO 8601, UTC), si tiene uno válido.
    pub hora_sello: Option<String>,
    /// `Some(false)` si trae un sello que no corresponde o no es válido.
    pub sello_valido: Option<bool>,
    pub integridad: Integridad,
    /// La firma cubre todo el archivo (nada se agregó después).
    pub cubre_todo: bool,
    /// Firmas agregadas después de esta.
    pub firmas_despues: u32,
    /// Actualizaciones posteriores que solo agregan datos de validación (`/DSS`).
    pub validacion_despues: u32,
    /// Otras actualizaciones posteriores (anotaciones, formularios, cambios de contenido…).
    pub otros_cambios_despues: u32,
    pub confianza: Confianza,
    /// Nivel PAdES estimado (`B-B`, `B-T`, `B-LT`) o `None` si no es PAdES (p. ej. `adbe.pkcs7.detached`).
    pub nivel: Option<String>,
    pub sub_filter: String,
    pub pagina: Option<u32>,
    pub visible: bool,
    /// Sello de tiempo del documento (no es la firma de una persona).
    pub sello_documento: bool,
}

/// Resumen con el algoritmo `oid` de los tramos.
fn resumir(oid: ObjectIdentifier, tramos: &[&[u8]]) -> Result<Vec<u8>, ErrorFirma> {
    fn con<D: Digest>(tramos: &[&[u8]]) -> Vec<u8> {
        let mut d = D::new();
        for t in tramos {
            d.update(t);
        }
        d.finalize().to_vec()
    }
    Ok(match oid {
        o if o == cms::OID_SHA256 => con::<sha2::Sha256>(tramos),
        o if o == cms::OID_SHA384 => con::<sha2::Sha384>(tramos),
        o if o == cms::OID_SHA512 => con::<sha2::Sha512>(tramos),
        o if o == cms::OID_SHA1 => con::<sha1::Sha1>(tramos),
        o => return Err(ErrorFirma::Algoritmo(format!("resumen {o}"))),
    })
}

/// ¿La firma del CMS es válida para un contenido cuyos bytes son `contenido`? (con atributos firmados: comprueba
/// `message-digest` y la firma sobre los atributos; sin ellos, la firma sobre el contenido).
pub fn firma_cms_valida(leido: &CmsLeido, contenido: &[u8]) -> Result<bool, ErrorFirma> {
    firma_cms_valida_tramos(leido, &[contenido])
}

pub(crate) fn firma_cms_valida_tramos(leido: &CmsLeido, tramos: &[&[u8]]) -> Result<bool, ErrorFirma> {
    let resumen_doc = resumir(leido.algoritmo_resumen, tramos)?;
    let firmado = match (&leido.atributos_firmados, &leido.resumen_mensaje) {
        (Some(attrs), Some(md)) => {
            if md.as_slice() != resumen_doc.as_slice() {
                return Ok(false);
            }
            resumir(leido.algoritmo_resumen, &[attrs])?
        }
        (Some(_), None) => return Ok(false),
        (None, _) => resumen_doc,
    };
    let cert = leido.firmante.as_ref().ok_or_else(|| ErrorFirma::Formato("sin certificado del firmante".into()))?;
    verificar_firma(cert, leido.algoritmo_firma, leido.algoritmo_resumen, &firmado, &leido.firma)
}

/// Verifica una firma (RSA PKCS#1 v1.5 o ECDSA P-256/P-384) sobre un resumen ya calculado.
fn verificar_firma(cert: &[u8], alg_firma: ObjectIdentifier, alg_resumen: ObjectIdentifier, resumen: &[u8], firma: &[u8]) -> Result<bool, ErrorFirma> {
    let c = x509_cert::Certificate::from_der(cert)?;
    let spki = der::Encode::to_der(&c.tbs_certificate.subject_public_key_info)?;
    let es_rsa = [cms::OID_RSA, cms::OID_SHA256_RSA, cms::OID_SHA384_RSA, cms::OID_SHA512_RSA, cms::OID_SHA1_RSA].contains(&alg_firma);
    let es_ec = [cms::OID_ECDSA_SHA256, cms::OID_ECDSA_SHA384, cms::OID_ECDSA_SHA512].contains(&alg_firma)
        || alg_firma == ObjectIdentifier::new_unwrap("1.2.840.10045.2.1");
    if es_rsa {
        let k = rsa::RsaPublicKey::from_public_key_der(&spki).map_err(|e| ErrorFirma::Formato(e.to_string()))?;
        let esquema = match alg_resumen {
            o if o == cms::OID_SHA256 => rsa::Pkcs1v15Sign::new::<sha2::Sha256>(),
            o if o == cms::OID_SHA384 => rsa::Pkcs1v15Sign::new::<sha2::Sha384>(),
            o if o == cms::OID_SHA512 => rsa::Pkcs1v15Sign::new::<sha2::Sha512>(),
            o if o == cms::OID_SHA1 => rsa::Pkcs1v15Sign::new::<sha1::Sha1>(),
            o => return Err(ErrorFirma::Algoritmo(format!("resumen {o}"))),
        };
        return Ok(k.verify(esquema, resumen, firma).is_ok());
    }
    if es_ec {
        if let Ok(k) = p256::ecdsa::VerifyingKey::from_public_key_der(&spki) {
            let Ok(s) = p256::ecdsa::Signature::from_der(firma) else { return Ok(false) };
            return Ok(k.verify_prehash(resumen, &s).is_ok());
        }
        if let Ok(k) = p384::ecdsa::VerifyingKey::from_public_key_der(&spki) {
            let Ok(s) = p384::ecdsa::Signature::from_der(firma) else { return Ok(false) };
            return Ok(k.verify_prehash(resumen, &s).is_ok());
        }
        return Err(ErrorFirma::Algoritmo("curva".into()));
    }
    Err(ErrorFirma::Algoritmo(format!("firma {alg_firma}")))
}

/// `D:20261204120000-03'00'` → `2026-12-04T12:00:00-03:00` (lo que se pueda leer).
pub fn fecha_pdf_a_iso(m: &str) -> Option<String> {
    let s = m.trim().strip_prefix("D:").unwrap_or(m.trim());
    let dig: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if dig.len() < 8 {
        return None;
    }
    let p = |i: usize, n: usize, def: &str| dig.get(i..i + n).unwrap_or(def).to_string();
    let resto = &s[dig.len()..];
    let zona = match resto.chars().next() {
        Some('Z') => "Z".to_string(),
        Some(c @ ('+' | '-')) => {
            let n: String = resto[1..].chars().filter(|c| c.is_ascii_digit()).collect();
            format!("{c}{}:{}", n.get(0..2).unwrap_or("00"), n.get(2..4).unwrap_or("00"))
        }
        _ => String::new(),
    };
    Some(format!("{}-{}-{}T{}:{}:{}{zona}", p(0, 4, "0000"), p(4, 2, "01"), p(6, 2, "01"), p(8, 2, "00"), p(10, 2, "00"), p(12, 2, "00")))
}

/// Segundos UNIX de una fecha ISO hecha por [`crate::tsa::hora`] (UTC).
fn unix_de_iso(iso: &str) -> Option<i64> {
    let n = |a: usize, b: usize| iso.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, s) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    // Días desde 1970 (algoritmo de Howard Hinnant).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if mo > 2 { mo - 3 } else { mo + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let dias = era * 146097 + doe - 719468;
    Some(dias * 86400 + h * 3600 + mi * 60 + s)
}

fn contar(b: &[u8], aguja: &[u8]) -> usize {
    b.windows(aguja.len()).filter(|w| *w == aguja).count()
}

/// Revisiones (actualizaciones) que empiezan después de `desde`: sus tramos `[inicio, fin)`.
fn revisiones_despues(bytes: &[u8], desde: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut inicio = desde;
    let mut i = desde;
    while i + 5 <= bytes.len() {
        if &bytes[i..i + 5] == b"%%EOF" {
            let fin = i + 5;
            if bytes[inicio..i].iter().any(|c| !c.is_ascii_whitespace()) {
                out.push((inicio, fin));
            }
            inicio = fin;
            i = fin;
        } else {
            i += 1;
        }
    }
    out
}

/// Verifica todas las firmas. `dss` = (certificados, OCSP, CRL) del `/DSS`; `anclas_extra`: raíces de confianza
/// además de las del sistema (para pruebas).
pub fn verificar(bytes: &[u8], crudas: &[FirmaCruda], dss: (usize, usize, usize), anclas_extra: &[Vec<u8>]) -> Vec<EstadoFirma> {
    let fines: Vec<u64> = crudas.iter().filter(|c| c.byte_range.len() == 4).map(|c| c.byte_range[2] + c.byte_range[3]).collect();
    crudas.iter().map(|c| una(bytes, c, &fines, dss, anclas_extra)).collect()
}

fn una(bytes: &[u8], c: &FirmaCruda, fines: &[u64], dss: (usize, usize, usize), anclas_extra: &[Vec<u8>]) -> EstadoFirma {
    let mut e = EstadoFirma {
        campo: c.campo.clone(),
        firmante: None,
        nombre_declarado: c.nombre.clone(),
        hora_declarada: c.m.as_deref().and_then(fecha_pdf_a_iso),
        hora_sello: None,
        sello_valido: None,
        integridad: Integridad::Ilegible,
        cubre_todo: false,
        firmas_despues: 0,
        validacion_despues: 0,
        otros_cambios_despues: 0,
        confianza: Confianza::NoComprobada,
        nivel: None,
        sub_filter: c.sub_filter.clone(),
        pagina: c.pagina,
        visible: c.visible,
        sello_documento: c.sello_documento,
    };
    let br = &c.byte_range;
    let len = bytes.len() as u64;
    if br.len() != 4 || br[0] != 0 || br[1] > br[2] || br[2] + br[3] > len {
        return e;
    }
    let fin = br[2] + br[3];
    e.cubre_todo = fin == len;
    for (ini, f) in revisiones_despues(bytes, fin as usize) {
        // El fin de una firma puede incluir el salto de línea que sigue a `%%EOF`.
        let blancos = bytes[f..].iter().take_while(|c| c.is_ascii_whitespace()).count();
        if fines.iter().any(|x| *x > ini as u64 && *x <= (f + blancos) as u64) {
            e.firmas_despues += 1;
        } else {
            let t = &bytes[ini..f];
            if contar(t, b"/DSS") > 0 && contar(t, b"/Type/Page") + contar(t, b"/Type /Page") == 0 {
                e.validacion_despues += 1;
            } else {
                e.otros_cambios_despues += 1;
            }
        }
    }
    let Ok(leido) = cms::leer(&c.contents) else { return e };
    if let Some(f) = &leido.firmante {
        e.firmante = info_certificado(f).ok();
    }
    let tramos = [&bytes[0..br[1] as usize], &bytes[br[2] as usize..fin as usize]];
    // Los sellos de documento (RFC 3161 sobre el archivo) llevan un TSTInfo, no id-data.
    let valida = if c.sello_documento {
        crate::tsa::leer_token(&c.contents).ok().and_then(|(l, tst)| {
            let r = resumir(tst.message_imprint.hash_algorithm.oid, &tramos).ok()?;
            let ok = r.as_slice() == tst.message_imprint.hashed_message.as_bytes()
                && firma_cms_valida(&l, l.contenido.as_deref().unwrap_or_default()).ok()?;
            e.hora_sello = Some(crate::tsa::hora(&tst));
            Some(ok)
        })
    } else {
        firma_cms_valida_tramos(&leido, &tramos).ok()
    };
    e.integridad = match valida {
        Some(true) => Integridad::Intacta,
        Some(false) => Integridad::Alterada,
        None => Integridad::Ilegible,
    };
    // Sello de tiempo de la firma: sobre el valor de la firma.
    if let Some(token) = &leido.sello {
        let ok = crate::tsa::leer_token(token).ok().and_then(|(l, tst)| {
            let r = resumir(tst.message_imprint.hash_algorithm.oid, &[&leido.firma]).ok()?;
            let ok = r.as_slice() == tst.message_imprint.hashed_message.as_bytes()
                && firma_cms_valida(&l, l.contenido.as_deref().unwrap_or_default()).ok()?;
            if ok {
                e.hora_sello = Some(crate::tsa::hora(&tst));
            }
            Some(ok)
        });
        e.sello_valido = Some(ok == Some(true));
    }
    let pades = c.sub_filter == "ETSI.CAdES.detached" && leido.tiene_signing_certificate && !leido.tiene_signing_time;
    if pades && e.integridad == Integridad::Intacta {
        let lt = dss.1 + dss.2 > 0;
        e.nivel = Some(match (e.sello_valido == Some(true), lt) {
            (true, true) => "B-LT",
            (true, false) => "B-T",
            _ => "B-B",
        }
        .to_string());
    }
    if let Some(f) = &leido.firmante {
        let cadena = ordenar_cadena(f, &leido.certificados);
        let cuando = e.hora_sello.as_deref().and_then(unix_de_iso);
        e.confianza = crate::plataforma::evaluar_confianza(f, &cadena, anclas_extra, cuando);
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fechas_pdf() {
        assert_eq!(fecha_pdf_a_iso("D:20261204120000Z").as_deref(), Some("2026-12-04T12:00:00Z"));
        assert_eq!(fecha_pdf_a_iso("D:20261204093015-03'00'").as_deref(), Some("2026-12-04T09:30:15-03:00"));
        assert_eq!(fecha_pdf_a_iso("D:2026").as_deref(), None);
    }

    #[test]
    fn unix() {
        assert_eq!(unix_de_iso("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix_de_iso("2026-12-04T12:00:00Z"), Some(1796385600));
    }

    #[test]
    fn revisiones() {
        let b = b"%PDF uno %%EOF\n dos %%EOF\n\n tres %%EOF";
        let r = revisiones_despues(b, 15);
        assert_eq!(r.len(), 2);
    }
}
