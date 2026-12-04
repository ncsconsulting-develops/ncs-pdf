// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Texto alternativo de PDF etiquetados en una página tapada o editada.
//!
//! El texto alternativo (`/ActualText`, `/Alt`, `/E`) repite o describe lo que se ve, y los extractores de texto lo
//! prefieren al texto de la página: si queda, lo tapado sigue en el archivo. La redacción de MuPDF solo lo corrige en
//! el árbol de estructura y con un error (escribe el `/ActualText` recortado en `/Alt` y deja el original), y no toca
//! el que está escrito en el contenido. Saber qué parte del contenido marcado cae bajo una tapa pide seguir la
//! posición de cada carácter; en cambio se quita de **toda** la página: del contenido (diccionarios de `BDC`/`DP`),
//! de `/Properties` y de los elementos de estructura con contenido en ella (y sus ancestros). Las otras páginas
//! conservan el suyo. Es una pérdida de accesibilidad en la página modificada, a cambio de no filtrar lo borrado.

use crate::error::EngineError;
use mupdf::pdf::{PdfDocument, PdfObject};
use mupdf::Buffer;
use std::collections::HashSet;

/// Las claves de texto alternativo.
const CLAVES: [&str; 3] = ["ActualText", "Alt", "E"];

/// Quita el texto alternativo de la página `p` (después de redactarla).
pub(crate) fn limpiar_pagina(pdf: &mut PdfDocument, p: u32) -> Result<(), EngineError> {
    let mut pagina = pdf.find_page(p as i32)?;
    limpiar_contenido_de(pdf, &mut pagina)?;
    if let Some(recursos) = pagina.get_dict_inheritable("Resources")?
        && let Some(props) = recursos.get_dict("Properties")?
        && props.is_dict()?
    {
        for i in 0..props.dict_len()? as i32 {
            if let Some(mut v) = props.get_dict_val(i)?
                && v.is_dict()?
            {
                quitar_claves(&mut v)?;
            }
        }
    }
    limpiar_estructura(pdf, &pagina)
}

fn quitar_claves(o: &mut PdfObject) -> Result<(), EngineError> {
    for k in CLAVES {
        if o.get_dict(k)?.is_some() {
            o.dict_delete(k)?;
        }
    }
    Ok(())
}

/// Reescribe el contenido de la página sin texto alternativo, en un flujo nuevo (el viejo podría estar compartido).
fn limpiar_contenido_de(pdf: &mut PdfDocument, pagina: &mut PdfObject) -> Result<(), EngineError> {
    let Some(c) = pagina.get_dict("Contents")? else { return Ok(()) };
    let mut todo = Vec::new();
    if c.is_array()? {
        for i in 0..c.len()? as i32 {
            if let Some(x) = c.get_array(i)?
                && x.is_stream()?
            {
                todo.extend_from_slice(&x.read_stream()?);
                todo.push(b'\n');
            }
        }
    } else if c.is_stream()? {
        todo = c.read_stream()?;
    }
    if let Some(limpio) = limpiar_contenido(&todo) {
        let nuevo = pdf.add_stream(&Buffer::from_bytes(&limpio)?, None, false)?;
        pagina.dict_put("Contents", nuevo)?;
    }
    Ok(())
}

/// Los elementos de estructura con contenido en la página (por `/StructParents` y por las anotaciones con
/// `/StructParent`) y sus ancestros, sin texto alternativo.
fn limpiar_estructura(pdf: &PdfDocument, pagina: &PdfObject) -> Result<(), EngineError> {
    let Some(raiz) = pdf.catalog()?.get_dict("StructTreeRoot")? else { return Ok(()) };
    let Some(arbol) = raiz.get_dict("ParentTree")? else { return Ok(()) };
    let mut claves = Vec::new();
    if let Some(n) = pagina.get_dict("StructParents")? {
        claves.push(n.as_int()?);
    }
    if let Some(anots) = pagina.get_dict("Annots")?
        && anots.is_array()?
    {
        for i in 0..anots.len()? as i32 {
            if let Some(a) = anots.get_array(i)?
                && a.is_dict()?
                && let Some(n) = a.get_dict("StructParent")?
            {
                claves.push(n.as_int()?);
            }
        }
    }
    let mut vistos = HashSet::new();
    for k in claves {
        let Some(v) = buscar_numero(&arbol, k, 0)? else { continue };
        if v.is_array()? {
            for i in 0..v.len()? as i32 {
                if let Some(e) = v.get_array(i)? {
                    limpiar_con_ancestros(e, &mut vistos)?;
                }
            }
        } else {
            limpiar_con_ancestros(v, &mut vistos)?;
        }
    }
    Ok(())
}

fn limpiar_con_ancestros(mut e: PdfObject, vistos: &mut HashSet<i32>) -> Result<(), EngineError> {
    for _ in 0..64 {
        if !e.is_dict()? {
            return Ok(());
        }
        if e.is_indirect()? && !vistos.insert(e.as_indirect()?) {
            return Ok(());
        }
        if e.get_dict("Type")?.map(|t| t.as_name().unwrap_or_default()).as_deref() == Some(b"StructTreeRoot".as_slice()) {
            return Ok(());
        }
        quitar_claves(&mut e)?;
        match e.get_dict("P")? {
            Some(p) => e = p,
            None => return Ok(()),
        }
    }
    Ok(())
}

/// El valor de la clave `n` en un árbol de números (`/Nums` y `/Kids`).
fn buscar_numero(nodo: &PdfObject, n: i32, prof: u32) -> Result<Option<PdfObject>, EngineError> {
    if prof > 32 || !nodo.is_dict()? {
        return Ok(None);
    }
    if let Some(nums) = nodo.get_dict("Nums")?
        && nums.is_array()?
    {
        let len = nums.len()? as i32;
        let mut i = 0;
        while i + 1 < len {
            if let Some(k) = nums.get_array(i)?
                && k.as_int()? == n
            {
                return Ok(nums.get_array(i + 1)?);
            }
            i += 2;
        }
    }
    if let Some(hijos) = nodo.get_dict("Kids")?
        && hijos.is_array()?
    {
        for i in 0..hijos.len()? as i32 {
            if let Some(h) = hijos.get_array(i)?
                && let Some(v) = buscar_numero(&h, n, prof + 1)?
            {
                return Ok(Some(v));
            }
        }
    }
    Ok(None)
}

// ── Contenido ──────────────────────────────────────────────────────────────────────────────────────────────

fn espacio(b: u8) -> bool {
    matches!(b, 0 | 9 | 10 | 12 | 13 | 32)
}

fn delimitador(b: u8) -> bool {
    matches!(b, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

/// El contenido sin texto alternativo en los diccionarios de propiedades (`<< … >> BDC` y `DP`), o `None` si no
/// había nada que quitar (o el contenido no se pudo leer: queda como está).
pub(crate) fn limpiar_contenido(c: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(c.len());
    let mut cambio = false;
    let mut i = 0;
    while i < c.len() {
        let b = c[i];
        if b == b'%' {
            let fin = fin_de_linea(c, i);
            out.extend_from_slice(&c[i..fin]);
            i = fin;
        } else if b == b'(' {
            let fin = fin_literal(c, i)?;
            out.extend_from_slice(&c[i..fin]);
            i = fin;
        } else if b == b'<' && c.get(i + 1) == Some(&b'<') {
            let (fin, limpio, quitado) = diccionario(c, i)?;
            out.extend_from_slice(&limpio);
            cambio |= quitado;
            i = fin;
        } else if b == b'<' {
            let fin = c[i..].iter().position(|&x| x == b'>')? + i + 1;
            out.extend_from_slice(&c[i..fin]);
            i = fin;
        } else if espacio(b) || delimitador(b) {
            out.push(b);
            i += 1;
        } else {
            let fin = fin_palabra(c, i);
            out.extend_from_slice(&c[i..fin]);
            if &c[i..fin] == b"ID" {
                // Imagen en línea: datos binarios hasta `EI` entre espacios.
                let datos = fin + 1;
                let mut j = datos;
                loop {
                    if j + 2 > c.len() {
                        return None;
                    }
                    if espacio(c[j - 1]) && &c[j..j + 2] == b"EI" && c.get(j + 2).is_none_or(|&x| espacio(x) || delimitador(x)) {
                        break;
                    }
                    j += 1;
                }
                out.extend_from_slice(&c[fin..j]);
                i = j;
            } else {
                i = fin;
            }
        }
    }
    cambio.then_some(out)
}

fn fin_de_linea(c: &[u8], i: usize) -> usize {
    c[i..].iter().position(|&x| x == b'\n' || x == b'\r').map_or(c.len(), |p| i + p)
}

fn fin_palabra(c: &[u8], i: usize) -> usize {
    c[i..].iter().position(|&x| espacio(x) || delimitador(x)).map_or(c.len(), |p| i + p).max(i + 1)
}

/// Fin (exclusivo) de la cadena literal que empieza en `i` (`(`).
fn fin_literal(c: &[u8], i: usize) -> Option<usize> {
    let mut prof = 0;
    let mut j = i;
    while j < c.len() {
        match c[j] {
            b'\\' => j += 1,
            b'(' => prof += 1,
            b')' => {
                prof -= 1;
                if prof == 0 {
                    return Some(j + 1);
                }
            }
            _ => {}
        }
        j += 1;
    }
    None
}

/// Fin (exclusivo) del objeto que empieza en `i` (sin espacios antes).
fn fin_objeto(c: &[u8], i: usize) -> Option<usize> {
    match *c.get(i)? {
        b'(' => fin_literal(c, i),
        b'<' if c.get(i + 1) == Some(&b'<') => diccionario(c, i).map(|(f, _, _)| f),
        b'<' => Some(c[i..].iter().position(|&x| x == b'>')? + i + 1),
        b'[' => {
            let mut j = i + 1;
            loop {
                j = saltar_espacios(c, j);
                match *c.get(j)? {
                    b']' => return Some(j + 1),
                    _ => j = fin_objeto(c, j)?,
                }
            }
        }
        b'/' => Some(fin_palabra(c, i + 1)),
        b if delimitador(b) => None,
        _ => Some(fin_palabra(c, i)),
    }
}

fn saltar_espacios(c: &[u8], mut j: usize) -> usize {
    loop {
        while j < c.len() && espacio(c[j]) {
            j += 1;
        }
        if j < c.len() && c[j] == b'%' {
            j = fin_de_linea(c, j);
        } else {
            return j;
        }
    }
}

/// El diccionario que empieza en `i` (`<<`): (fin exclusivo, el diccionario sin texto alternativo, ¿se quitó algo?).
fn diccionario(c: &[u8], i: usize) -> Option<(usize, Vec<u8>, bool)> {
    let mut out = b"<<".to_vec();
    let mut quitado = false;
    let mut j = i + 2;
    loop {
        let k = saltar_espacios(c, j);
        out.extend_from_slice(&c[j..k]);
        j = k;
        if c.get(j..j + 2)? == b">>" {
            out.extend_from_slice(b">>");
            return Some((j + 2, out, quitado));
        }
        if c[j] != b'/' {
            return None;
        }
        let fin_clave = fin_palabra(c, j + 1);
        let clave = &c[j + 1..fin_clave];
        let v = saltar_espacios(c, fin_clave);
        let fin_valor = fin_objeto(c, v)?;
        if CLAVES.iter().any(|k| k.as_bytes() == clave) {
            quitado = true;
            out.push(b' ');
        } else {
            out.extend_from_slice(&c[j..fin_valor]);
        }
        j = fin_valor;
    }
}

#[cfg(test)]
mod pruebas {
    use super::limpiar_contenido;

    fn limpio(c: &str) -> String {
        String::from_utf8(limpiar_contenido(c.as_bytes()).expect("cambia")).unwrap()
    }

    #[test]
    fn quita_texto_alternativo_de_las_propiedades() {
        let c = "/Span <</MCID 3 /ActualText (a (b) \\) c) /Lang (es)>> BDC (x) Tj EMC /P <</Alt <FEFF0041> /E [/a (b)]>> DP";
        let l = limpio(c);
        assert!(!l.contains("ActualText") && !l.contains("Alt") && !l.contains("/E"), "{l}");
        assert!(l.contains("/MCID 3") && l.contains("/Lang (es)") && l.contains("(x) Tj EMC"), "{l}");
    }

    #[test]
    fn sin_texto_alternativo_no_cambia() {
        assert!(limpiar_contenido(b"/P <</MCID 1>> BDC BT (<</Alt (no)>>) Tj ET EMC % <</Alt (c)>>\n").is_none());
    }

    #[test]
    fn imagen_en_linea_no_se_lee_como_contenido() {
        let c = b"BI /W 2 /H 1 /BPC 8 /CS /G ID <<\x01 EI /Span <</ActualText (s)>> BDC EMC";
        let l = limpiar_contenido(c).unwrap();
        assert!(l.starts_with(b"BI /W 2 /H 1 /BPC 8 /CS /G ID <<\x01 EI"));
        assert!(!l.windows(10).any(|w| w == b"ActualText"));
    }
}
