// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Arreglos al .docx que escribe MuPDF para que lo abran los lectores estrictos (LibreOffice 26.8 no lo abre tal cual):
//! se rehace el ZIP (MuPDF pone el bit 3 en las cabeceras locales con tamaños en cero y un descriptor de datos, pero el
//! directorio central dice que no hay) y se corrige `word/document.xml`: `w:sz` con decimales (`48.000000`, el
//! esquema pide enteros) y `<w:br/>` escrito dentro de `<w:t>` (no es válido: se parte el texto).

use crate::EngineError;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use std::io::{Read, Write};

fn mal(m: &str) -> EngineError {
    EngineError::Escritura(format!("el .docx generado no es un ZIP válido: {m}"))
}

fn u16_en(b: &[u8], i: usize) -> Result<usize, EngineError> {
    b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize).ok_or_else(|| mal("cortado"))
}

fn u32_en(b: &[u8], i: usize) -> Result<usize, EngineError> {
    b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize).ok_or_else(|| mal("cortado"))
}

struct Entrada {
    nombre: Vec<u8>,
    datos: Vec<u8>,
}

/// Lee todas las entradas guiándose por el directorio central (que sí trae los tamaños).
fn leer(zip: &[u8]) -> Result<Vec<Entrada>, EngineError> {
    let fin = (0..=zip.len().saturating_sub(22)).rev().find(|&i| zip[i..].starts_with(b"PK\x05\x06")).ok_or_else(|| mal("sin fin de directorio"))?;
    let cuantas = u16_en(zip, fin + 10)?;
    let mut c = u32_en(zip, fin + 16)?;
    let mut v = Vec::with_capacity(cuantas);
    for _ in 0..cuantas {
        if zip.get(c..c + 4) != Some(b"PK\x01\x02") {
            return Err(mal("directorio central dañado"));
        }
        let metodo = u16_en(zip, c + 10)?;
        let comprimido = u32_en(zip, c + 20)?;
        let (n, e, k) = (u16_en(zip, c + 28)?, u16_en(zip, c + 30)?, u16_en(zip, c + 32)?);
        let local = u32_en(zip, c + 42)?;
        let nombre = zip.get(c + 46..c + 46 + n).ok_or_else(|| mal("cortado"))?.to_vec();
        c += 46 + n + e + k;
        if zip.get(local..local + 4) != Some(b"PK\x03\x04") {
            return Err(mal("cabecera local dañada"));
        }
        let ini = local + 30 + u16_en(zip, local + 26)? + u16_en(zip, local + 28)?;
        let crudo = zip.get(ini..ini + comprimido).ok_or_else(|| mal("datos cortados"))?;
        let datos = match metodo {
            0 => crudo.to_vec(),
            8 => {
                let mut d = Vec::new();
                DeflateDecoder::new(crudo).read_to_end(&mut d).map_err(|e| mal(&e.to_string()))?;
                d
            }
            _ => return Err(mal("compresión desconocida")),
        };
        v.push(Entrada { nombre, datos });
    }
    Ok(v)
}

fn escribir(entradas: &[Entrada]) -> Result<Vec<u8>, EngineError> {
    let mut sal = Vec::new();
    let mut central = Vec::new();
    for e in entradas {
        let mut crc = Crc::new();
        crc.update(&e.datos);
        let mut z = DeflateEncoder::new(Vec::new(), Compression::default());
        z.write_all(&e.datos).map_err(|x| mal(&x.to_string()))?;
        let comp = z.finish().map_err(|x| mal(&x.to_string()))?;
        let pos = sal.len() as u32;
        let cabecera = |sal: &mut Vec<u8>, central: bool| {
            if central {
                sal.extend_from_slice(b"PK\x01\x02\x14\x03\x14\x00");
            } else {
                sal.extend_from_slice(b"PK\x03\x04\x14\x00");
            }
            sal.extend_from_slice(&[0, 0, 8, 0, 0, 0, 0x21, 0]); // sin bits, deflate, hora 00:00, fecha 1980-01-01
            sal.extend_from_slice(&crc.sum().to_le_bytes());
            sal.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            sal.extend_from_slice(&(e.datos.len() as u32).to_le_bytes());
            sal.extend_from_slice(&(e.nombre.len() as u16).to_le_bytes());
            sal.extend_from_slice(&[0, 0]);
        };
        cabecera(&mut sal, false);
        sal.extend_from_slice(&e.nombre);
        sal.extend_from_slice(&comp);
        cabecera(&mut central, true);
        central.extend_from_slice(&[0; 6]); // sin comentario, disco 0, atributos internos
        central.extend_from_slice(&0o100644u32.wrapping_shl(16).to_le_bytes());
        central.extend_from_slice(&pos.to_le_bytes());
        central.extend_from_slice(&e.nombre);
    }
    let ini = sal.len() as u32;
    sal.extend_from_slice(&central);
    sal.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    sal.extend_from_slice(&(entradas.len() as u16).to_le_bytes());
    sal.extend_from_slice(&(entradas.len() as u16).to_le_bytes());
    sal.extend_from_slice(&(central.len() as u32).to_le_bytes());
    sal.extend_from_slice(&ini.to_le_bytes());
    sal.extend_from_slice(&[0, 0]);
    Ok(sal)
}

/// `w:sz` y `w:szCs` con entero (medios puntos).
fn tamanos_enteros(xml: &str) -> String {
    let mut sal = String::with_capacity(xml.len());
    let mut resto = xml;
    while let Some(i) = resto.find("w:val=\"") {
        let (antes, desde) = resto.split_at(i + 7);
        sal.push_str(antes);
        let fin = desde.find('"').unwrap_or(desde.len());
        let valor = &desde[..fin];
        let etiqueta = antes.rfind('<').map(|k| &antes[k..]).unwrap_or("");
        let es_tamano = etiqueta.starts_with("<w:sz ") || etiqueta.starts_with("<w:szCs ");
        match valor.parse::<f64>() {
            Ok(n) if es_tamano && valor.contains('.') => sal.push_str(&format!("{}", n.round() as i64)),
            _ => sal.push_str(valor),
        }
        resto = &desde[fin..];
    }
    sal.push_str(resto);
    sal
}

/// `<w:t …>a<w:br/>b</w:t>` → `<w:t …>a</w:t><w:br/><w:t …>b</w:t>`.
fn saltos_fuera_del_texto(xml: &str) -> String {
    let mut sal = String::with_capacity(xml.len());
    let mut resto = xml;
    loop {
        let abre = ["<w:t>", "<w:t "].iter().filter_map(|p| resto.find(p)).min();
        let Some(i) = abre else { break };
        let Some(fin_etiqueta) = resto[i..].find('>').map(|k| i + k + 1) else { break };
        let Some(cierre) = resto[fin_etiqueta..].find("</w:t>").map(|k| fin_etiqueta + k) else { break };
        let etiqueta = &resto[i..fin_etiqueta];
        sal.push_str(&resto[..fin_etiqueta]);
        sal.push_str(&resto[fin_etiqueta..cierre].replace("<w:br/>", &format!("</w:t><w:br/>{etiqueta}")));
        resto = &resto[cierre..];
        sal.push_str("</w:t>");
        resto = &resto[6..];
    }
    sal.push_str(resto);
    sal
}

/// Una imagen de `word/media/` que no está en un formato de imagen.
fn inservible(nombre: &[u8]) -> bool {
    let n = String::from_utf8_lossy(nombre).to_lowercase();
    n.starts_with("word/media/") && !["png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff"].iter().any(|e| n.ends_with(&format!(".{e}")))
}

/// Quita de las relaciones las que apuntan a una de esas imágenes (`vacias`) y devuelve los `Id` quitados.
fn quitar_relaciones(xml: &str, vacias: &[String]) -> (String, Vec<String>) {
    let mut sal = String::with_capacity(xml.len());
    let mut ids = Vec::new();
    let mut resto = xml;
    while let Some(i) = resto.find("<Relationship ") {
        let Some(k) = resto[i..].find("/>").map(|k| i + k + 2) else { break };
        let rel = &resto[i..k];
        let atributo = |n: &str| rel.split(&format!("{n}=\"")).nth(1).and_then(|t| t.split('"').next()).unwrap_or("").to_string();
        let objetivo = atributo("Target");
        if rel.contains("/image\"") && vacias.iter().any(|v| objetivo.ends_with(v.as_str())) {
            ids.push(atributo("Id"));
            sal.push_str(&resto[..i]);
        } else {
            sal.push_str(&resto[..k]);
        }
        resto = &resto[k..];
    }
    sal.push_str(resto);
    (sal, ids)
}

/// Quita los `<w:drawing>…</w:drawing>` que usan alguna de esas imágenes (por `Id` de relación).
fn quitar_dibujos(xml: &str, ids: &[String]) -> String {
    let mut sal = String::with_capacity(xml.len());
    let mut resto = xml;
    while let Some(i) = resto.find("<w:drawing") {
        let Some(k) = resto[i..].find("</w:drawing>").map(|k| i + k + 12) else { break };
        let dibujo = &resto[i..k];
        sal.push_str(&resto[..i]);
        if !ids.iter().any(|id| dibujo.contains(&format!("r:embed=\"{id}\""))) {
            sal.push_str(dibujo);
        }
        resto = &resto[k..];
    }
    sal.push_str(resto);
    sal
}

/// Rehace el .docx de MuPDF.
pub(crate) fn reparar(zip: &[u8]) -> Result<Vec<u8>, EngineError> {
    let mut entradas = leer(zip)?;
    // MuPDF escribe las imágenes como muestras en bruto (`word/media/imagenN.flate` o `.raw`, que ningún lector abre),
    // con dibujos sin tamaño: se quitan. Las que sí son de un formato de imagen (p. ej. un JPG) se dejan.
    let vacias: Vec<String> = entradas
        .iter()
        .filter(|e| inservible(&e.nombre))
        .map(|e| String::from_utf8_lossy(&e.nombre["word/".len()..]).into_owned())
        .collect();
    let mut ids = Vec::new();
    for e in &mut entradas {
        if e.nombre == b"word/_rels/document.xml.rels" && !vacias.is_empty() {
            let xml = String::from_utf8(std::mem::take(&mut e.datos)).map_err(|_| mal("document.xml.rels no es UTF-8"))?;
            let (nuevo, quitados) = quitar_relaciones(&xml, &vacias);
            e.datos = nuevo.into_bytes();
            ids = quitados;
        }
    }
    for e in &mut entradas {
        if e.nombre == b"word/document.xml" {
            let xml = String::from_utf8(std::mem::take(&mut e.datos)).map_err(|_| mal("document.xml no es UTF-8"))?;
            e.datos = saltos_fuera_del_texto(&tamanos_enteros(&quitar_dibujos(&xml, &ids))).into_bytes();
        }
    }
    entradas.retain(|e| !inservible(&e.nombre));
    escribir(&entradas)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tamanos() {
        assert_eq!(tamanos_enteros("<w:sz w:val=\"48.000000\"/><w:szCs w:val=\"21.500000\"/><w:b w:val=\"1.5\"/>"), "<w:sz w:val=\"48\"/><w:szCs w:val=\"22\"/><w:b w:val=\"1.5\"/>");
    }

    #[test]
    fn saltos() {
        assert_eq!(
            saltos_fuera_del_texto("<w:r><w:t xml:space=\"preserve\">a <w:br/>b <w:br/></w:t></w:r><w:tbl/>"),
            "<w:r><w:t xml:space=\"preserve\">a </w:t><w:br/><w:t xml:space=\"preserve\">b </w:t><w:br/><w:t xml:space=\"preserve\"></w:t></w:r><w:tbl/>"
        );
    }
}
