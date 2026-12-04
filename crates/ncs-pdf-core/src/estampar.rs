// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Firma visual: escribe una copia del documento con las imágenes de firma (y la fecha) colocadas.
//!
//! - **Sin firmas digitales**: cada imagen se agrega una vez como XObject y cada página la dibuja en un flujo de
//!   contenido nuevo. El contenido original queda entre `q` y `Q`, así un estado gráfico sin cerrar no deforma la
//!   firma. El resultado es parte de la página: cualquier lector la ve igual y no se quita como un comentario.
//! - **Con firmas digitales**: el contenido no se toca. Cada firma (y cada fecha) es una anotación `/Stamp` con su
//!   apariencia, en un guardado incremental: los bytes firmados quedan intactos y las firmas anteriores, válidas.
//!
//! Las posiciones llegan en coordenadas de vista y se llevan al espacio PDF con la inversa de `ctm` de la página.

use crate::componer::escribir_atomico;
use crate::doc::campos_de_firma;
use crate::engine::Estado;
use crate::geometria::{num, Mat};
use crate::{DocId, EngineError, Estampa, ModoFirma, RectPt, TextoFecha};
use mupdf::pdf::{PdfDocument, PdfObject, PdfWriteOptions};
use mupdf::{Buffer, Image};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Prefijo de los nombres de recursos que agrega NCS PDF.
const PREFIJO: &str = "NcsFirma";
pub(crate) const FUENTE: &str = "NcsHelv";

pub(crate) fn estampar(
    estado: &mut Estado,
    id: DocId,
    imagenes: &[Vec<u8>],
    estampas: &[Estampa],
    textos: &[TextoFecha],
    destino: &Path,
) -> Result<ModoFirma, EngineError> {
    if estampas.is_empty() && textos.is_empty() {
        return Err(EngineError::SinPaginas);
    }
    let doc = estado.doc(id)?;
    if doc.locked {
        return Err(EngineError::Locked);
    }
    let count = doc.info()?.page_count;
    for p in estampas.iter().map(|e| e.pagina).chain(textos.iter().map(|t| t.pagina)) {
        if p >= count {
            return Err(EngineError::PageOutOfRange { page: p, count });
        }
    }
    if let Some(e) = estampas.iter().find(|e| e.imagen >= imagenes.len()) {
        return Err(EngineError::Internal(format!("imagen {} inexistente", e.imagen)));
    }

    // Una copia privada: el documento abierto no cambia.
    let mut pdf = PdfDocument::from_bytes(&doc.bytes).map_err(|e| EngineError::Corrupt(e.to_string()))?;
    if let Some(c) = &doc.contrasena {
        pdf.authenticate(c)?;
    }
    let (_, firmas_digitales) = campos_de_firma(&pdf);
    // Un PDF certificado que no admite anotaciones (DocMDP P=1 o P=2) quedaría con la certificación rota.
    if matches!(permiso_docmdp(&pdf), Some(1 | 2)) {
        return Err(EngineError::Certificado);
    }

    // Cada imagen usada se incrusta una sola vez.
    let usadas: BTreeSet<usize> = estampas.iter().map(|e| e.imagen).collect();
    let mut xobjetos: BTreeMap<usize, PdfObject> = BTreeMap::new();
    for i in usadas {
        let img = Image::from_bytes(&imagenes[i]).map_err(|e| EngineError::Corrupt(format!("imagen de firma: {e}")))?;
        xobjetos.insert(i, pdf.add_image(&img)?);
    }
    let fuente = if textos.is_empty() {
        None
    } else {
        let f = pdf.new_object_from_str("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")?;
        Some(pdf.add_object(&f)?)
    };

    let paginas: BTreeSet<u32> = estampas.iter().map(|e| e.pagina).chain(textos.iter().map(|t| t.pagina)).collect();
    let modo = if firmas_digitales { ModoFirma::Incremental } else { ModoFirma::Contenido };
    for p in paginas {
        let de_pagina: Vec<&Estampa> = estampas.iter().filter(|e| e.pagina == p).collect();
        let textos_pagina: Vec<&TextoFecha> = textos.iter().filter(|t| t.pagina == p).collect();
        let inv = Mat::from(pdf.load_pdf_page(p as i32)?.ctm()?)
            .inv()
            .ok_or_else(|| EngineError::Corrupt("página sin tamaño".into()))?;
        let mut pagina = pdf.find_page(p as i32)?;
        match modo {
            ModoFirma::Contenido => en_contenido(&mut pdf, &mut pagina, &inv, &de_pagina, &textos_pagina, &xobjetos, fuente.as_ref())?,
            ModoFirma::Incremental => como_sellos(&mut pdf, &mut pagina, &inv, &de_pagina, &textos_pagina, &xobjetos, fuente.as_ref())?,
        }
    }

    let mut opciones = PdfWriteOptions::default();
    match modo {
        ModoFirma::Contenido => {
            // Los derechos extendidos de Reader (/Perms /UR3) dejan de valer al cambiar el contenido, y Adobe Reader
            // mostraría un error: se quitan (como al organizar).
            pdf.catalog()?.dict_delete("Perms")?;
            opciones.set_garbage_level(1);
        }
        ModoFirma::Incremental => {
            if !pdf.can_be_saved_incrementally() {
                return Err(EngineError::Corrupt("el PDF está dañado y no admite un guardado incremental".into()));
            }
            opciones.set_incremental(true);
        }
    }
    let mut bytes = Vec::new();
    pdf.write_to_with_options(&mut bytes, opciones)?;
    escribir_atomico(destino, &bytes)?;
    Ok(modo)
}

/// `/P` de la firma de certificación (DocMDP) del documento, si tiene una. Sin `/P` vale 2 (PDF 32000-1 §12.8.2.2).
pub(crate) fn permiso_docmdp(pdf: &PdfDocument) -> Option<i32> {
    let sig = pdf.catalog().ok()?.get_dict("Perms").ok()??.get_dict("DocMDP").ok()??;
    let refs = sig.get_dict("Reference").ok()??;
    for i in 0..refs.len().ok()? as i32 {
        let r = refs.get_array(i).ok()??;
        let metodo = r.get_dict("TransformMethod").ok()?.and_then(|m| m.as_name().ok());
        if metodo.as_deref() == Some(b"DocMDP".as_slice()) {
            let p = r.get_dict("TransformParams").ok()?.and_then(|t| t.get_dict("P").ok().flatten()).and_then(|p| p.as_int().ok());
            return Some(p.unwrap_or(2));
        }
    }
    Some(2)
}

/// Matriz que dibuja la imagen (cuadrado unidad) en `r` (vista), girada `grados` (horario, como se ve) alrededor de
/// su centro, en el espacio PDF.
pub(crate) fn matriz_imagen(r: &RectPt, grados: f32, inv: &Mat) -> Mat {
    Mat::new(r.x1 - r.x0, 0.0, 0.0, -(r.y1 - r.y0), r.x0, r.y1).mul(&giro((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0, grados)).mul(inv)
}

/// Giro de `grados` alrededor de (cx, cy) en la vista (y hacia abajo: un ángulo positivo gira a la derecha).
fn giro(cx: f32, cy: f32, grados: f32) -> Mat {
    let g = if grados.is_finite() { grados.rem_euclid(360.0) } else { 0.0 };
    if g == 0.0 {
        return Mat::new(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
    }
    // Los múltiplos de 90 salen exactos (sin 6e-17 en el contenido).
    let (sen, cos) = match g {
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        _ => g.to_radians().sin_cos(),
    };
    Mat::new(1.0, 0.0, 0.0, 1.0, -cx, -cy).mul(&Mat::new(cos, sen, -sen, cos, 0.0, 0.0)).mul(&Mat::new(1.0, 0.0, 0.0, 1.0, cx, cy))
}

/// Caja (en el espacio PDF) que contiene la imagen de la estampa, girada.
fn caja_estampa(e: &Estampa, inv: &Mat) -> RectPt {
    matriz_imagen(&e.rect, e.rotacion, inv).rect(&RectPt { x0: 0.0, y0: 0.0, x1: 1.0, y1: 1.0 })
}

/// Matriz de texto (con el tamaño incluido) para escribir desde (x, y) en la vista, horizontal.
pub(crate) fn matriz_texto(t: &TextoFecha, inv: &Mat) -> Mat {
    Mat::new(t.tamano, 0.0, 0.0, -t.tamano, t.x, t.y).mul(inv)
}

/// Operadores que dibujan las firmas y las fechas. `nombres[i]` es el nombre del XObject de la imagen `i`.
fn operadores(inv: &Mat, estampas: &[&Estampa], textos: &[&TextoFecha], nombres: &BTreeMap<usize, String>, fuente: &str) -> String {
    let mut ops = String::new();
    for e in estampas {
        ops.push_str(&format!("q {} cm /{} Do Q\n", matriz_imagen(&e.rect, e.rotacion, inv).pdf(), nombres[&e.imagen]));
    }
    for t in textos {
        ops.push_str(&format!("q 0 g BT /{fuente} 1 Tf {} Tm {} Tj ET Q\n", matriz_texto(t, inv).pdf(), cadena_winansi(&t.texto)));
    }
    ops
}

/// Cadena literal PDF en WinAnsi (sirve para el español). Lo que WinAnsi no tiene sale como «?».
pub(crate) fn cadena_winansi(texto: &str) -> String {
    let mut out = String::from("(");
    for c in texto.chars() {
        match c {
            '(' | ')' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if (' '..='~').contains(&c) => out.push(c),
            c if (0xA0..=0xFF).contains(&(c as u32)) => out.push_str(&format!("\\{:03o}", c as u32)),
            _ => out.push('?'),
        }
    }
    out.push(')');
    out
}

/// Un nombre libre en el diccionario `dic` que empieza con `base`.
fn nombre_libre(dic: Option<&PdfObject>, base: &str) -> Result<String, EngineError> {
    let mut nombre = base.to_string();
    let mut k = 2;
    while let Some(d) = dic {
        if d.get_dict(nombre.as_str())?.is_none() {
            break;
        }
        nombre = format!("{base}_{k}");
        k += 1;
    }
    Ok(nombre)
}

fn en_contenido(
    pdf: &mut PdfDocument,
    pagina: &mut PdfObject,
    inv: &Mat,
    estampas: &[&Estampa],
    textos: &[&TextoFecha],
    xobjetos: &BTreeMap<usize, PdfObject>,
    fuente: Option<&PdfObject>,
) -> Result<(), EngineError> {
    let mut recursos = recursos_propios(pdf, pagina)?;
    let mut nombres = BTreeMap::new();
    for e in estampas {
        if nombres.contains_key(&e.imagen) {
            continue;
        }
        let nombre = agregar_recurso(pdf, &mut recursos, "XObject", &format!("{PREFIJO}{}", e.imagen), &xobjetos[&e.imagen])?;
        nombres.insert(e.imagen, nombre);
    }
    let mut nombre_fuente = FUENTE.to_string();
    if let Some(f) = fuente.filter(|_| !textos.is_empty()) {
        nombre_fuente = agregar_recurso(pdf, &mut recursos, "Font", FUENTE, f)?;
    }
    pagina.dict_put("Resources", recursos)?;
    agregar_contenido(pdf, pagina, &operadores(inv, estampas, textos, &nombres, &nombre_fuente))
}

/// Recursos propios de la página, para agregarle cosas: pueden venir heredados o compartidos con otras páginas, así
/// que se copian. Se guardan con `pagina.dict_put("Resources", …)`.
pub(crate) fn recursos_propios(pdf: &PdfDocument, pagina: &PdfObject) -> Result<PdfObject, EngineError> {
    Ok(match pagina.get_dict_inheritable("Resources")? {
        Some(r) => r.copy_dict()?,
        None => pdf.new_dict()?,
    })
}

/// Agrega `objeto` a `recursos[tipo]` (`Font`, `XObject`…) con un nombre libre que empieza con `base`, y lo devuelve.
/// El subdiccionario se copia (puede estar compartido).
pub(crate) fn agregar_recurso(pdf: &PdfDocument, recursos: &mut PdfObject, tipo: &str, base: &str, objeto: &PdfObject) -> Result<String, EngineError> {
    let mut dic = match recursos.get_dict(tipo)? {
        Some(x) => x.copy_dict()?,
        None => pdf.new_dict()?,
    };
    let nombre = nombre_libre(Some(&dic), base)?;
    dic.dict_put(nombre.as_str(), objeto.try_clone()?)?;
    recursos.dict_put(tipo, dic)?;
    Ok(nombre)
}

/// Deja el contenido original de la página entre `q` y `Q` (así un estado gráfico sin cerrar no deforma lo nuevo) y
/// agrega `ops` en un flujo nuevo al final.
pub(crate) fn agregar_contenido(pdf: &mut PdfDocument, pagina: &mut PdfObject, ops: &str) -> Result<(), EngineError> {
    let ops = format!("Q\n{ops}");
    let antes = pdf.add_stream(&Buffer::from_bytes(b"q\n")?, None, false)?;
    let despues = pdf.add_stream(&Buffer::from_bytes(ops.as_bytes())?, None, false)?;
    let mut contenidos = pdf.new_array()?;
    contenidos.array_push(antes)?;
    match pagina.get_dict("Contents")? {
        Some(c) if c.is_array()? => {
            for i in 0..c.len()? as i32 {
                if let Some(x) = c.get_array(i)? {
                    contenidos.array_push(x)?;
                }
            }
        }
        Some(c) => contenidos.array_push(c)?,
        None => {}
    }
    contenidos.array_push(despues)?;
    pagina.dict_put("Contents", contenidos)?;
    Ok(())
}

fn como_sellos(
    pdf: &mut PdfDocument,
    pagina: &mut PdfObject,
    inv: &Mat,
    estampas: &[&Estampa],
    textos: &[&TextoFecha],
    xobjetos: &BTreeMap<usize, PdfObject>,
    fuente: Option<&PdfObject>,
) -> Result<(), EngineError> {
    let ref_pagina = pagina.as_indirect()?;
    let mut nuevas = Vec::new();
    for e in estampas {
        let caja = caja_estampa(e, inv);
        let nombres = BTreeMap::from([(e.imagen, "Im".to_string())]);
        let ops = operadores(inv, &[e], &[], &nombres, FUENTE);
        let recursos = format!("<< /XObject << /Im {} 0 R >> >>", xobjetos[&e.imagen].as_indirect()?);
        nuevas.push(sello(pdf, &caja, &recursos, &ops, ref_pagina, "Firma")?);
    }
    if let Some(f) = fuente {
        for t in textos {
            // Caja holgada del texto (Helvetica: ~0,6 del tamaño por carácter como máximo).
            let ancho = t.tamano * 0.62 * t.texto.chars().count().max(1) as f32;
            let vista = RectPt { x0: t.x - 1.0, y0: t.y - t.tamano, x1: t.x + ancho + 1.0, y1: t.y + t.tamano * 0.3 };
            let caja = inv.rect(&vista);
            let ops = operadores(inv, &[], &[t], &BTreeMap::new(), FUENTE);
            let recursos = format!("<< /Font << /{FUENTE} {} 0 R >> >>", f.as_indirect()?);
            nuevas.push(sello(pdf, &caja, &recursos, &ops, ref_pagina, &t.texto)?);
        }
    }
    match pagina.get_dict("Annots")? {
        Some(mut a) if a.is_array()? => {
            for n in nuevas {
                a.array_push(n)?;
            }
        }
        _ => {
            let mut a = pdf.new_array()?;
            for n in nuevas {
                a.array_push(n)?;
            }
            pagina.dict_put("Annots", a)?;
        }
    }
    Ok(())
}

/// Anotación `/Stamp` con apariencia: un Form XObject cuyo espacio es el de la página (`/BBox` = `/Rect`).
fn sello(pdf: &mut PdfDocument, caja: &RectPt, recursos: &str, ops: &str, pagina: i32, contenido: &str) -> Result<PdfObject, EngineError> {
    let r = format!("[{} {} {} {}]", num(caja.x0), num(caja.y0), num(caja.x1), num(caja.y1));
    let dic = pdf.new_object_from_str(&format!("<< /Type /XObject /Subtype /Form /BBox {r} /Resources {recursos} >>"))?;
    let forma = pdf.add_stream(&Buffer::from_bytes(ops.as_bytes())?, Some(&dic), false)?;
    let anot = pdf.new_object_from_str(&format!(
        "<< /Type /Annot /Subtype /Stamp /Rect {r} /F 4 /Name /{PREFIJO} /P {pagina} 0 R /AP << /N {} 0 R >> /Contents {} >>",
        forma.as_indirect()?,
        cadena_winansi(contenido)
    ))?;
    Ok(pdf.add_object(&anot)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn giros_exactos() {
        let inv = Mat::new(1.0, 0.0, 0.0, -1.0, 0.0, 842.0);
        let r = RectPt { x0: 100.0, y0: 300.0, x1: 300.0, y1: 380.0 };
        // 90°: la imagen de 200 × 80 queda de 80 × 200 con el mismo centro, sin decimales sueltos.
        let m = matriz_imagen(&r, 90.0, &inv);
        assert_eq!(m.pdf(), "0 -200 80 0 160 602");
        assert_eq!(matriz_imagen(&r, 360.0, &inv), matriz_imagen(&r, 0.0, &inv));
        assert_eq!(matriz_imagen(&r, -270.0, &inv), m);
        assert_eq!(matriz_imagen(&r, f32::NAN, &inv), matriz_imagen(&r, 0.0, &inv));
    }

    #[test]
    fn winansi() {
        assert_eq!(cadena_winansi("4 de diciembre (ñ)"), "(4 de diciembre \\(\\361\\))");
        assert_eq!(cadena_winansi("日"), "(?)");
    }
}
