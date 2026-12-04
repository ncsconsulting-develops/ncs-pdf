// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Firma PAdES de punta a punta: el motor prepara la actualización incremental, el firmante firma, la TSA sella
//! (B-T, si hay URL) y, con LTV, se agrega un `/DSS` con la revocación de la cadena (B-LT) en otra actualización.

use crate::cms;
use crate::firmante::{info_certificado, ordenar_cadena, Firmante};
use crate::ltv::{recolectar, Revocacion};
use crate::red::Red;
use crate::{tsa, ErrorFirma};
use ncs_pdf_core::{completar_firma, CampoDigital, DocId, Engine, EngineError};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Nivel {
    #[serde(rename = "B-B")]
    BB,
    #[serde(rename = "B-T")]
    BT,
    #[serde(rename = "B-LT")]
    BLt,
}

/// Algo que el usuario tiene que saber del resultado (la firma igual se hizo).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "tipo", content = "detalle")]
pub enum Aviso {
    /// Se pidió sello de tiempo y la TSA falló: la firma quedó sin sello (B-B).
    TsaFallo(String),
    /// LTV sin sello de tiempo: los datos de validación se agregaron, pero el nivel queda en B-B.
    LtvSinSello,
    /// No se consiguió la revocación de estos certificados.
    LtvIncompleto(Vec<String>),
    /// La revocación dice que estos certificados de la TSA están revocados (si es el del firmante, no se firma).
    Revocado(Vec<String>),
}

pub struct OpcionesFirma {
    /// URL de la TSA; `None` o vacía = sin sello (y sin red).
    pub tsa: Option<String>,
    /// Buscar OCSP/CRL y agregar el `/DSS`.
    pub ltv: bool,
    pub campo: CampoDigital,
    /// Bytes a reservar para el CMS (`None` = calculado). Sirve para probar el reintento.
    pub reserva: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Firmado {
    pub bytes: Vec<u8>,
    pub nivel: Nivel,
    pub avisos: Vec<Aviso>,
}

/// Fecha PDF en UTC (`D:AAAAMMDDhhmmssZ`) de un instante UNIX.
pub fn fecha_pdf(unix: u64) -> String {
    let dias = (unix / 86400) as i64;
    let s = unix % 86400;
    // Fecha civil desde días (Howard Hinnant).
    let z = dias + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("D:{y:04}{m:02}{d:02}{:02}{:02}{:02}Z", s / 3600, (s % 3600) / 60, s % 60)
}

fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Bytes reservados para el CMS: certificados, la firma y, con sello, el token de la TSA (con su cadena).
fn reserva_inicial(f: &dyn Firmante, con_sello: bool) -> usize {
    let certs: usize = f.certificado().len() + f.cadena().iter().map(|c| c.len()).sum::<usize>();
    4096 + certs + 1024 + if con_sello { 32768 } else { 0 }
}

/// Firma el documento abierto `id`. No escribe nada en disco: devuelve los bytes.
pub fn firmar_documento(motor: &Engine, id: DocId, f: &mut dyn Firmante, red: &dyn Red, op: OpcionesFirma) -> Result<Firmado, ErrorFirma> {
    let info = info_certificado(f.certificado())?;
    let tsa = op.tsa.as_deref().map(str::trim).filter(|u| !u.is_empty());
    let mut avisos = Vec::new();
    let mut reserva = op.reserva.unwrap_or_else(|| reserva_inicial(f, tsa.is_some()));
    let cuando = fecha_pdf(ahora());
    let mut intento = 0;
    let (mut bytes, token) = loop {
        let mut p = motor.preparar_firma(id, op.campo.clone(), info.nombre.clone(), cuando.clone(), reserva)?;
        let resumen: [u8; 32] = {
            let mut h = Sha256::new();
            for t in p.tramos() {
                h.update(t);
            }
            h.finalize().into()
        };
        let mut c = cms::armar(f, &resumen)?;
        let mut token = None;
        if let Some(url) = tsa {
            match tsa::sellar(red, url, c.firma()) {
                Ok(t) => {
                    c.agregar_sello(&t)?;
                    token = Some(t);
                }
                Err(e) => {
                    avisos.retain(|a| !matches!(a, Aviso::TsaFallo(_)));
                    avisos.push(Aviso::TsaFallo(e.to_string()));
                }
            }
        }
        let der = c.a_der()?;
        match completar_firma(&mut p, &der) {
            Ok(()) => break (p.bytes, token),
            Err(EngineError::ReservaChica) if intento == 0 => {
                intento += 1;
                reserva = der.len() * 2 + 4096;
            }
            Err(e) => return Err(e.into()),
        }
    };
    let mut nivel = if token.is_some() { Nivel::BT } else { Nivel::BB };

    if op.ltv {
        let mut cadena = vec![f.certificado().to_vec()];
        cadena.extend(f.cadena().iter().cloned());
        let mut rev = recolectar(red, &cadena);
        // Un certificado del firmante revocado: no se escribe nada (la firma no valdría).
        if !rev.revocados.is_empty() {
            return Err(ErrorFirma::Revocado(rev.revocados));
        }
        if let Some(t) = &token
            && let Ok(l) = cms::leer(t)
            && let Some(tsa_cert) = &l.firmante
        {
            let mut c = vec![tsa_cert.clone()];
            c.extend(ordenar_cadena(tsa_cert, &l.certificados));
            unir(&mut rev, recolectar(red, &c));
        }
        if !rev.revocados.is_empty() {
            avisos.push(Aviso::Revocado(rev.revocados.clone()));
        }
        if !rev.completa() {
            avisos.push(Aviso::LtvIncompleto(rev.faltan.clone()));
        }
        if token.is_none() {
            avisos.push(Aviso::LtvSinSello);
        }
        if !rev.ocsps.is_empty() || !rev.crls.is_empty() {
            let contrasena = motor.contrasena(id)?;
            bytes = motor.agregar_dss(bytes, contrasena, rev.certs, rev.ocsps, rev.crls)?;
            if token.is_some() && rev.faltan.is_empty() && rev.revocados.is_empty() {
                nivel = Nivel::BLt;
            }
        }
    }
    Ok(Firmado { bytes, nivel, avisos })
}

fn unir(a: &mut Revocacion, b: Revocacion) {
    for c in b.certs {
        if !a.certs.contains(&c) {
            a.certs.push(c);
        }
    }
    for o in b.ocsps {
        if !a.ocsps.contains(&o) {
            a.ocsps.push(o);
        }
    }
    for c in b.crls {
        if !a.crls.contains(&c) {
            a.crls.push(c);
        }
    }
    for f in b.faltan {
        if !a.faltan.contains(&f) {
            a.faltan.push(f);
        }
    }
    a.revocados.extend(b.revocados);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fechas() {
        assert_eq!(fecha_pdf(0), "D:19700101000000Z");
        assert_eq!(fecha_pdf(1796385600), "D:20261204120000Z");
        assert_eq!(fecha_pdf(951782400), "D:20000229000000Z");
    }
}
