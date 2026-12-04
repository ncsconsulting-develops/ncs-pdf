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
    /// `Some(true)` si la TSA del sello es de confianza para este equipo y su certificado es de sellado de tiempo.
    /// Solo entonces la hora del sello se usa para validar el certificado del firmante.
    pub sello_confiable: Option<bool>,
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

/// Firma de un objeto X.509 (certificado, CRL, respuesta OCSP): `datos` firmados con el algoritmo `alg` (que dice
/// también el resumen) por la clave del certificado `firmante`.
pub(crate) fn firma_x509_valida(firmante: &[u8], alg: ObjectIdentifier, datos: &[u8], firma: &[u8]) -> bool {
    let resumen_oid = match alg {
        a if a == cms::OID_SHA256_RSA || a == cms::OID_ECDSA_SHA256 => cms::OID_SHA256,
        a if a == cms::OID_SHA384_RSA || a == cms::OID_ECDSA_SHA384 => cms::OID_SHA384,
        a if a == cms::OID_SHA512_RSA || a == cms::OID_ECDSA_SHA512 => cms::OID_SHA512,
        a if a == cms::OID_SHA1_RSA => cms::OID_SHA1,
        _ => return false,
    };
    let Ok(r) = resumir(resumen_oid, &[datos]) else { return false };
    verificar_firma(firmante, alg, resumen_oid, &r, firma).unwrap_or(false)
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
    // Bytes agregados sin `%%EOF` también son un cambio.
    if bytes.get(inicio..).is_some_and(|r| r.iter().any(|c| !c.is_ascii_whitespace())) {
        out.push((inicio, bytes.len()));
    }
    out
}

/// Nombres (`/Algo`) de un texto PDF.
fn nombres(t: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if t[i] == b'/' {
            let j = t[i + 1..].iter().position(|c| !(c.is_ascii_alphanumeric() || *c == b'.' || *c == b'_' || *c == b'-')).map_or(t.len(), |p| i + 1 + p);
            out.push(&t[i + 1..j]);
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// Diccionario de un objeto sin el valor de `/DSS` y sin espacios (para comparar dos versiones del catálogo).
fn sin_dss(d: &[u8]) -> Vec<u8> {
    let t: Vec<u8> = d.iter().copied().filter(|c| !c.is_ascii_whitespace()).collect();
    match t.windows(4).position(|w| w == b"/DSS") {
        Some(i) => {
            // `/DSS N 0 R` (sin espacios: `/DSSN0R`) o un diccionario directo `/DSS<<…>>`.
            let resto = &t[i + 4..];
            let fin = if resto.starts_with(b"<<") {
                let mut prof = 0i32;
                let mut k = 0;
                while k + 1 < resto.len() {
                    if &resto[k..k + 2] == b"<<" {
                        prof += 1;
                        k += 2;
                    } else if &resto[k..k + 2] == b">>" {
                        prof -= 1;
                        k += 2;
                        if prof == 0 {
                            break;
                        }
                    } else {
                        k += 1;
                    }
                }
                k
            } else {
                resto.iter().position(|c| *c == b'R').map_or(0, |p| p + 1)
            };
            [&t[..i], &resto[fin..]].concat()
        }
        None => t,
    }
}

/// Objetos (número, cuerpo hasta `endobj` o `stream`) definidos en un tramo del archivo.
fn objetos(t: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(p) = t[i..].windows(4).position(|w| w == b" obj").map(|p| p + i) {
        // Número y generación antes de « obj».
        let antes = &t[..p];
        let fin_gen = antes.len();
        let ini_gen = antes.iter().rposition(|c| !c.is_ascii_digit()).map_or(0, |x| x + 1);
        let ini_num = antes[..ini_gen.saturating_sub(1)].iter().rposition(|c| !c.is_ascii_digit()).map_or(0, |x| x + 1);
        let num = std::str::from_utf8(&antes[ini_num..ini_gen.saturating_sub(1)]).ok().and_then(|n| n.parse().ok());
        let cuerpo_ini = p + 4;
        let resto = &t[cuerpo_ini..];
        let fin = [resto.windows(6).position(|w| w == b"stream"), resto.windows(6).position(|w| w == b"endobj")]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(resto.len());
        if let (Some(n), true) = (num, ini_gen < fin_gen) {
            out.push((n, &resto[..fin]));
        }
        let siguiente = resto.windows(6).position(|w| w == b"endobj").map_or(t.len(), |e| cuerpo_ini + e + 6);
        if siguiente <= i {
            break;
        }
        i = siguiente;
    }
    out
}

/// ¿La actualización `t` solo agrega datos de validación? Se aceptan: diccionarios `/DSS` y `/VRI`, flujos con los
/// certificados, OCSP y CRL (solo `/Length`, `/Filter`…), el flujo de referencias cruzadas y el catálogo, que tiene
/// que ser igual al anterior salvo `/DSS`. Cualquier otra cosa (páginas, anotaciones, flujos de objetos…) es otro
/// cambio.
fn solo_validacion(t: &[u8], anterior: &[u8]) -> bool {
    const PERMITIDOS: &[&[u8]] = &[
        b"Type", b"DSS", b"VRI", b"Certs", b"OCSPs", b"CRLs", b"Cert", b"CRL", b"OCSP", b"TU", b"TS", b"Length", b"Filter",
        b"FlateDecode", b"DecodeParms",
    ];
    const XREF: &[&[u8]] = &[b"Type", b"XRef", b"Size", b"Index", b"Prev", b"W", b"Root", b"Info", b"ID", b"Length", b"Filter", b"FlateDecode", b"DecodeParms", b"Columns", b"Predictor", b"Encrypt"];
    let objs = objetos(t);
    if objs.is_empty() || !t.windows(4).any(|w| w == b"/DSS") {
        return false;
    }
    let previos = objetos(anterior);
    for (num, cuerpo) in objs {
        let ns = nombres(cuerpo);
        // Un número que ya existía reemplaza ese objeto: solo vale si antes era un diccionario `/DSS` o `/VRI` (los
        // flujos y todo lo demás no se reemplazan al agregar datos de validación).
        let previo = previos.iter().rev().find(|(n, _)| *n == num).map(|(_, c)| *c);
        let reemplazo_ok = previo.is_none_or(|p| {
            let ns = nombres(p);
            (ns.contains(&&b"DSS"[..]) || ns.contains(&&b"VRI"[..])) && ns.iter().all(|n| PERMITIDOS.contains(n))
        });
        if ns.iter().all(|n| PERMITIDOS.contains(n)) && reemplazo_ok {
            continue;
        }
        if ns.contains(&&b"XRef"[..]) && ns.iter().all(|n| XREF.contains(n)) {
            continue;
        }
        if ns.contains(&&b"Catalog"[..]) {
            if previo.is_some_and(|p| sin_dss(p) == sin_dss(cuerpo)) {
                continue;
            }
        }
        return false;
    }
    true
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
        sello_confiable: None,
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
            if solo_validacion(&bytes[ini..f], &bytes[..ini]) {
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
    // `adbe.pkcs7.sha1` firma un resumen SHA-1 encapsulado (formato antiguo): no se interpreta, queda ilegible en vez
    // de marcarse alterada.
    let valida = if c.sub_filter == "adbe.pkcs7.sha1" {
        None
    } else if c.sello_documento {
        crate::tsa::leer_token(&c.contents).ok().and_then(|(l, tst)| {
            let r = resumir(tst.message_imprint.hash_algorithm.oid, &tramos).ok()?;
            let ok = r.as_slice() == tst.message_imprint.hashed_message.as_bytes()
                && firma_cms_valida(&l, l.contenido.as_deref().unwrap_or_default()).ok()?;
            e.hora_sello = Some(crate::tsa::hora(&tst));
            Some(ok)
        })
    } else {
        // El atributo `signing-certificate-v2` tiene que nombrar al certificado que firmó, y el contenido ser id-data.
        let ess_ok = match (&leido.ess, &leido.firmante) {
            (Some((alg, h)), Some(f)) => resumir(*alg, &[f]).map(|r| &r == h).unwrap_or(false),
            _ => true,
        };
        let tipo_ok = leido.content_type.is_none_or(|t| t == cms::OID_DATA);
        firma_cms_valida_tramos(&leido, &tramos).ok().map(|v| v && ess_ok && tipo_ok)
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
                // ¿Quién sella? Un certificado de sellado de tiempo de confianza, a la hora del sello.
                let tsa = l.firmante.clone()?;
                let mut pool = l.certificados.clone();
                pool.extend(leido.certificados.iter().cloned());
                let cadena = ordenar_cadena(&tsa, &pool);
                let cuando = unix_de_iso(&crate::tsa::hora(&tst));
                let confiable = crate::tsa::es_de_sellado(&tsa)
                    && crate::plataforma::evaluar_confianza(&tsa, &cadena, anclas_extra, cuando) == Confianza::Confiable;
                e.sello_confiable = Some(confiable);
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
        // La hora del sello solo cuenta si la TSA es de confianza; si no, se valida a la hora actual.
        let cuando = e.hora_sello.as_deref().filter(|_| e.sello_confiable == Some(true)).and_then(unix_de_iso);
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
    fn solo_validacion_detecta_cambios() {
        let anterior = b"1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n";
        let dss = b"1 0 obj\n<</Type/Catalog/Pages 2 0 R/DSS 9 0 R>>\nendobj\n9 0 obj\n<</Type/DSS/Certs[10 0 R]>>\nendobj\n10 0 obj\n<</Length 3>>\nstream\nabc\nendstream\nendobj\nxref\ntrailer\n<</Root 1 0 R>>";
        assert!(solo_validacion(dss, anterior));
        // El catálogo cambia otra cosa (otras páginas): no es solo validación.
        let otro = b"1 0 obj\n<</Type/Catalog/Pages 5 0 R/DSS 9 0 R>>\nendobj\n9 0 obj\n<</Type/DSS>>\nendobj\n";
        assert!(!solo_validacion(otro, anterior));
        // Una página o un flujo de contenido nuevo junto al /DSS.
        let pagina = b"9 0 obj\n<</Type/DSS>>\nendobj\n4 0 obj\n<</Type/Page/Contents 11 0 R>>\nendobj\n";
        assert!(!solo_validacion(pagina, anterior));
        // Un flujo que reemplaza el contenido de una página (objeto que ya existía), con «/DSS» en un comentario.
        let anterior2 = b"1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n5 0 obj\n<</Length 3>>\nstream\nq Q\nendstream\nendobj\n4 0 obj\n<</Type/Page/Contents 5 0 R>>\nendobj\n";
        let comentario = b"% /DSS\n5 0 obj\n<</Length 9>>\nstream\n0 0 m 1 1 l\nendstream\nendobj\n";
        assert!(!solo_validacion(comentario, anterior2));
        let objstm = b"9 0 obj\n<</Type/ObjStm/N 2/First 5/Length 9>>\nstream\n\nendstream\nendobj /DSS";
        assert!(!solo_validacion(objstm, anterior));
    }

    #[test]
    fn agregado_sin_eof_cuenta() {
        let b = b"%PDF uno %%EOF\n basura sin fin";
        assert_eq!(revisiones_despues(b, 15).len(), 1);
    }

    #[test]
    fn revisiones() {
        let b = b"%PDF uno %%EOF\n dos %%EOF\n\n tres %%EOF";
        let r = revisiones_despues(b, 15);
        assert_eq!(r.len(), 2);
    }
}
