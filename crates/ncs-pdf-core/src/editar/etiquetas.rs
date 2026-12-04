// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Texto alternativo de PDF etiquetados en una página tapada o editada.
//!
//! El texto alternativo (`/ActualText`, `/Alt`, `/E`) repite o describe lo que se ve, y los extractores de texto lo
//! prefieren al texto de la página: si queda, lo tapado sigue en el archivo. La redacción de MuPDF solo lo corrige en
//! el árbol de estructura y con un error (escribe el `/ActualText` recortado en `/Alt` y deja el original), y no toca
//! el que está escrito en el contenido. Saber qué parte del contenido marcado cae bajo una tapa pide seguir la
//! posición de cada carácter; en cambio se quita de **toda** la página: del contenido (diccionarios de `BDC`/`DP`),
//! de `/Properties` y de los elementos de estructura con contenido en ella (y sus ancestros). Es una pérdida de
//! accesibilidad en la página modificada, a cambio de no filtrar lo borrado; también puede alcanzar a otras páginas
//! si comparten esas propiedades o un elemento ancestro (una sección, una tabla). Si el contenido no se puede leer y
//! podría tener texto alternativo, la edición falla (no se guarda una copia que quizá lo repita).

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
    let limpio = limpiar_contenido(&todo).map_err(|()| {
        EngineError::Corrupt(
            "no se pudo leer el contenido de una página tapada o editada para quitarle el texto alternativo (podría repetir lo borrado)".into(),
        )
    })?;
    if let Some(limpio) = limpio {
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
        let Some(v) = buscar_numero(&arbol, k, 0, &mut HashSet::new())? else { continue };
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

/// El valor de la clave `n` en un árbol de números (`/Nums` y `/Kids`). Cada nodo se visita una vez (un árbol
/// dañado o malicioso puede apuntar a sí mismo) y se saltan las ramas cuyos `/Limits` no incluyen `n`.
fn buscar_numero(nodo: &PdfObject, n: i32, prof: u32, vistos: &mut HashSet<i32>) -> Result<Option<PdfObject>, EngineError> {
    if prof > 32 || !nodo.is_dict()? {
        return Ok(None);
    }
    if nodo.is_indirect()? && !vistos.insert(nodo.as_indirect()?) {
        return Ok(None);
    }
    if let Some(lim) = nodo.get_dict("Limits")?
        && lim.is_array()?
        && lim.len()? == 2
        && let (Some(a), Some(b)) = (lim.get_array(0)?, lim.get_array(1)?)
        && (n < a.as_int()? || n > b.as_int()?)
    {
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
                && let Some(v) = buscar_numero(&h, n, prof + 1, vistos)?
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

/// El contenido sin texto alternativo en los diccionarios de propiedades (`<< … >> BDC` y `DP`): `Ok(None)` si no
/// había nada que quitar; `Err` si no se pudo leer y podría tener texto alternativo (falla cerrado: no se guarda una
/// copia que quizá repita lo borrado).
pub(crate) fn limpiar_contenido(c: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    match limpiar(c) {
        Some(r) => Ok(r),
        // Sin ninguna de las claves (ni nombres con `#`, que podrían escribirlas escapadas) no hay nada que filtrar.
        None if !contiene(c, b"ActualText") && !contiene(c, b"Alt") && !contiene(c, b"/E") && !c.contains(&b'#') => Ok(None),
        None => Err(()),
    }
}

fn contiene(c: &[u8], aguja: &[u8]) -> bool {
    c.windows(aguja.len()).any(|w| w == aguja)
}

/// `limpiar_contenido`, con `None` si el contenido no se pudo leer.
fn limpiar(c: &[u8]) -> Option<Option<Vec<u8>>> {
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
        } else if b == b'/' {
            let fin = fin_nombre(c, i);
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
    Some(cambio.then_some(out))
}

/// Fin (exclusivo) del nombre que empieza en `i` (`/`); puede ser vacío.
fn fin_nombre(c: &[u8], i: usize) -> usize {
    c[i + 1..].iter().position(|&x| espacio(x) || delimitador(x)).map_or(c.len(), |p| i + 1 + p)
}

/// Los bytes de un nombre (sin `/`) con los escapes `#xx` resueltos.
fn nombre(n: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(n.len());
    let mut i = 0;
    while i < n.len() {
        if n[i] == b'#'
            && let Some(h) = n.get(i + 1..i + 3)
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(h).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(n[i]);
            i += 1;
        }
    }
    out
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
        b'/' => Some(fin_nombre(c, i)),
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
        let fin_clave = fin_nombre(c, j);
        let clave = nombre(&c[j + 1..fin_clave]);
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
        String::from_utf8(limpiar_contenido(c.as_bytes()).expect("se lee").expect("cambia")).unwrap()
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
        assert_eq!(limpiar_contenido(b"/P <</MCID 1>> BDC BT (<</Alt (no)>>) Tj ET EMC % <</Alt (c)>>\n"), Ok(None));
    }

    #[test]
    fn imagen_en_linea_no_se_lee_como_contenido() {
        let c = b"BI /W 2 /H 1 /BPC 8 /CS /G ID <<\x01 EI /Span <</ActualText (s)>> BDC EMC";
        let l = limpiar_contenido(c).unwrap().unwrap();
        assert!(l.starts_with(b"BI /W 2 /H 1 /BPC 8 /CS /G ID <<\x01 EI"));
        assert!(!l.windows(10).any(|w| w == b"ActualText"));
    }

    #[test]
    fn nombre_id_no_es_imagen_en_linea() {
        let l = limpio("/Span <</ActualText (s)>> BDC /ID gs EMC");
        assert_eq!(l, "/Span << >> BDC /ID gs EMC");
    }

    #[test]
    fn claves_escritas_con_escapes() {
        let l = limpio("/Span <</Actual#54ext (s) /MCID 2>> BDC EMC");
        assert!(!l.contains("Actual") && l.contains("/MCID 2"), "{l}");
    }

    #[test]
    fn ilegible_con_texto_alternativo_falla_cerrado() {
        assert_eq!(limpiar_contenido(b"/Span <</ActualText (s>> BDC EMC"), Err(()));
        assert_eq!(limpiar_contenido(b"/Span <</ActualText {x}>> BDC EMC"), Err(()));
        assert_eq!(limpiar_contenido(b"/P <</Alt (s)>> BDC BI /W 1 ID xx"), Err(()));
    }

    #[test]
    fn ilegible_sin_texto_alternativo_no_cambia() {
        assert_eq!(limpiar_contenido(b"BT (abc Tj ET"), Ok(None));
    }
}
