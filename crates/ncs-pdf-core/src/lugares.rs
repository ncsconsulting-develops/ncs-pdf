// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Detección de lugares de firma: campos de firma vacíos del formulario, etiquetas («Firma», «Firma del
//! trabajador», «p.p.», «Signature»…) y líneas de guiones bajos junto a una etiqueta, un nombre o un RUT.
//! Todo en coordenadas de vista (la página como se ve, origen arriba a la izquierda).

use crate::geometria::Mat;
use crate::{EngineError, LugarFirma, RectPt, TipoLugar};
use mupdf::pdf::{PdfDocument, PdfObject};
use mupdf::{ColorParams, Colorspace, Device, Image, Matrix, NativeDevice, TextBlockContent, TextPageFlags};
use std::cell::RefCell;
use std::rc::Rc;

/// Un tramo de texto de una línea: se corta donde hay un hueco grande (dos firmas lado a lado).
#[derive(Debug, Clone)]
pub(crate) struct Tramo {
    pub texto: String,
    pub rect: RectPt,
    /// Rachas de guiones bajos (o puntos) del tramo, de izquierda a derecha; `y1` es la línea donde se dibujan.
    pub guiones: Vec<RectPt>,
}

/// Máximo de caracteres útiles (sin guiones ni dos puntos) de una etiqueta de firma.
const MAX_ETIQUETA: usize = 40;
/// Distancia máxima (pt) entre una línea de guiones y el texto que la identifica, debajo.
const CERCA_DEBAJO: f32 = 60.0;

/// Lugares de firma de la página `i` (base 0). Se calcula página por página: la interfaz pide primero las que se
/// ven y el resto de a poco, así el hilo del motor sigue dibujando páginas entre medio.
pub(crate) fn detectar_pagina(pdf: &PdfDocument, i: u32) -> Vec<LugarFirma> {
    let mut lugares = campos_vacios(pdf, i).unwrap_or_default();
    if let Ok(tramos) = tramos_de_pagina(pdf, i) {
        lugares.extend(lugares_de_texto(&tramos, i));
    }
    let lugares = sin_cruces(lugares);
    // Un lugar que ya tiene una firma encima (por ejemplo, la copia firmada que guarda la app) no se marca de nuevo.
    let ocupado = firmas_puestas(pdf, i).unwrap_or_default();
    lugares.into_iter().filter(|l| !ocupado.iter().any(|f| tapa(f, &l.rect))).collect()
}

/// Lo que se dibuja en la página (contenido y anotaciones), en coordenadas de vista.
#[derive(Default)]
struct Dibujo {
    /// Caja de cada imagen dibujada.
    imagenes: Vec<RectPt>,
}

/// Caja del cuadrado unidad transformado por `m` (así se ubica una imagen en la página).
fn caja_unidad(m: &Matrix) -> RectPt {
    Mat::from(m.clone()).rect(&RectPt { x0: 0.0, y0: 0.0, x1: 1.0, y1: 1.0 })
}

impl NativeDevice for Dibujo {
    fn fill_image(&mut self, _img: &Image, cmt: Matrix, _alpha: f32, _cp: ColorParams) {
        self.imagenes.push(caja_unidad(&cmt));
    }

    fn fill_image_mask(&mut self, _img: &Image, cmt: Matrix, _cs: &Colorspace, _color: &[f32], _alpha: f32, _cp: ColorParams) {
        self.imagenes.push(caja_unidad(&cmt));
    }
}

/// Dibuja la página `i` (con sus anotaciones) en un dispositivo que solo anota qué hay y dónde.
fn dibujo_de_pagina(pdf: &PdfDocument, i: u32) -> Result<Dibujo, EngineError> {
    let pagina = pdf.load_page(i as i32)?;
    let dibujo = Rc::new(RefCell::new(Dibujo::default()));
    let dispositivo = Device::from_native(dibujo.clone())?;
    pagina.run(&dispositivo, &Matrix::IDENTITY)?;
    drop(dispositivo);
    Ok(std::mem::take(&mut *dibujo.borrow_mut()))
}

/// Firmas que ya están en la página `i`: imágenes (salvo las que cubren media hoja o más: un escaneo de fondo) y
/// anotaciones de sello o de tinta. Los campos de firma ya firmados no se detectan como lugares (`campos_vacios`).
fn firmas_puestas(pdf: &PdfDocument, i: u32) -> Result<Vec<RectPt>, EngineError> {
    let pagina = pdf.load_pdf_page(i as i32)?;
    let ctm: Mat = pagina.ctm()?.into();
    let b = pdf.load_page(i as i32)?.bounds()?;
    let hoja = ((b.x1 - b.x0) * (b.y1 - b.y0)).max(1.0);
    let mut out: Vec<RectPt> = dibujo_de_pagina(pdf, i)?.imagenes.into_iter().filter(|r| area(r) < hoja * 0.5).collect();
    if let Some(annots) = pagina.object().get_dict("Annots")? {
        for k in 0..annots.len()? as i32 {
            let Some(a) = annots.get_array(k)? else { continue };
            let tipo = a.get_dict("Subtype")?;
            if !(nombre_es(&tipo, b"Stamp") || nombre_es(&tipo, b"Ink")) {
                continue;
            }
            let Some(r) = a.get_dict("Rect")? else { continue };
            let v: Vec<f32> = (0..4).map(|j| r.get_array(j).ok().flatten().and_then(|x| x.as_float().ok()).unwrap_or(0.0)).collect();
            out.push(ctm.rect(&RectPt { x0: v[0].min(v[2]), y0: v[1].min(v[3]), x1: v[0].max(v[2]), y1: v[1].max(v[3]) }));
        }
    }
    Ok(out)
}

fn area(r: &RectPt) -> f32 {
    (r.x1 - r.x0).max(0.0) * (r.y1 - r.y0).max(0.0)
}

/// ¿La firma `f` tapa el lugar `l`? Se cruzan en al menos un cuarto del menor de los dos (una firma colocada en un
/// lugar casi siempre queda dentro de él; un logo que apenas roza el borde no cuenta).
fn tapa(f: &RectPt, l: &RectPt) -> bool {
    let cruce = RectPt { x0: f.x0.max(l.x0), y0: f.y0.max(l.y0), x1: f.x1.min(l.x1), y1: f.y1.min(l.y1) };
    let menor = area(f).min(area(l));
    menor > 0.0 && area(&cruce) >= 0.25 * menor
}

/// Quita los lugares que se cruzan con otro de más prioridad (campo > línea > texto), conservando el orden.
fn sin_cruces(lugares: Vec<LugarFirma>) -> Vec<LugarFirma> {
    let prioridad = |t: TipoLugar| match t {
        TipoLugar::Campo => 0,
        TipoLugar::Linea => 1,
        TipoLugar::Texto => 2,
    };
    let mut out: Vec<LugarFirma> = Vec::new();
    let mut orden: Vec<&LugarFirma> = lugares.iter().collect();
    orden.sort_by_key(|l| prioridad(l.tipo));
    for l in orden {
        if !out.iter().any(|o| se_cruzan(&o.rect, &l.rect)) {
            out.push(l.clone());
        }
    }
    out.sort_by(|a, b| a.rect.y0.total_cmp(&b.rect.y0).then(a.rect.x0.total_cmp(&b.rect.x0)));
    out
}

fn se_cruzan(a: &RectPt, b: &RectPt) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

/// Campos `/FT /Sig` sin firmar de la página `i` (los firmados ya tienen su firma).
fn campos_vacios(pdf: &PdfDocument, i: u32) -> Result<Vec<LugarFirma>, EngineError> {
    let pagina = pdf.load_pdf_page(i as i32)?;
    let ctm: Mat = pagina.ctm()?.into();
    let Some(annots) = pagina.object().get_dict("Annots")? else { return Ok(vec![]) };
    let mut out = Vec::new();
    for k in 0..annots.len()? as i32 {
        let Some(a) = annots.get_array(k)? else { continue };
        if !nombre_es(&a.get_dict("Subtype")?, b"Widget") || !nombre_es(&heredado(&a, "FT")?, b"Sig") {
            continue;
        }
        if heredado(&a, "V")?.is_some_and(|v| v.is_dict().unwrap_or(false)) {
            continue;
        }
        let Some(r) = a.get_dict("Rect")? else { continue };
        let v: Vec<f32> = (0..4).map(|j| r.get_array(j).ok().flatten().and_then(|x| x.as_float().ok()).unwrap_or(0.0)).collect();
        let rect = ctm.rect(&RectPt { x0: v[0].min(v[2]), y0: v[1].min(v[3]), x1: v[0].max(v[2]), y1: v[1].max(v[3]) });
        if rect.x1 - rect.x0 < 4.0 || rect.y1 - rect.y0 < 4.0 {
            continue; // campo invisible
        }
        let etiqueta = heredado(&a, "T")?.and_then(|t| t.as_string().ok()).unwrap_or_default();
        out.push(LugarFirma { pagina: i, rect, tipo: TipoLugar::Campo, etiqueta });
    }
    Ok(out)
}

/// Valor de un campo buscando hacia arriba por `/Parent` (los campos heredan `/FT`, `/V` y arman `/T`).
fn heredado(o: &PdfObject, clave: &str) -> Result<Option<PdfObject>, EngineError> {
    let mut actual = o.try_clone()?;
    for _ in 0..32 {
        if let Some(v) = actual.get_dict(clave)? {
            return Ok(Some(v));
        }
        match actual.get_dict("Parent")? {
            Some(p) => actual = p,
            None => return Ok(None),
        }
    }
    Ok(None)
}

fn nombre_es(o: &Option<PdfObject>, nombre: &[u8]) -> bool {
    o.as_ref().and_then(|x| x.as_name().ok()).is_some_and(|n| n == nombre)
}

/// Tramos de texto horizontales de la página `i`, en coordenadas de vista.
fn tramos_de_pagina(pdf: &PdfDocument, i: u32) -> Result<Vec<Tramo>, EngineError> {
    let pagina = pdf.load_page(i as i32)?;
    let texto = pagina.to_text_page(TextPageFlags::empty())?.structured();
    let mut tramos = Vec::new();
    for b in texto.blocks {
        let TextBlockContent::Text { lines } = b.content else { continue };
        for l in lines {
            let mut actual: Vec<(char, RectPt, f32, f32)> = Vec::new();
            let mut previo: Option<RectPt> = None;
            for c in &l.chars {
                let q = &c.quad;
                let r = RectPt {
                    x0: q.ul.x.min(q.ll.x),
                    y0: q.ul.y.min(q.ur.y),
                    x1: q.ur.x.max(q.lr.x),
                    y1: q.ll.y.max(q.lr.y),
                };
                let tam = c.size.max(1.0);
                let hueco = previo.is_some_and(|p| r.x0 - p.x1 > 2.5 * tam || r.x1 < p.x0);
                let espacio_ancho = c.ch.is_whitespace() && r.x1 - r.x0 > 2.0 * tam;
                if hueco || espacio_ancho {
                    if let Some(t) = armar_tramo(&actual) {
                        tramos.push(t);
                    }
                    actual.clear();
                }
                if !espacio_ancho {
                    actual.push((c.ch, r, tam, c.origin.y));
                }
                previo = Some(r);
            }
            if let Some(t) = armar_tramo(&actual) {
                tramos.push(t);
            }
        }
    }
    Ok(tramos)
}

fn armar_tramo(chars: &[(char, RectPt, f32, f32)]) -> Option<Tramo> {
    let primero = chars.iter().position(|c| !c.0.is_whitespace())?;
    let ultimo = chars.iter().rposition(|c| !c.0.is_whitespace())?;
    let chars = &chars[primero..=ultimo];
    let union = |cs: &[(char, RectPt, f32, f32)]| RectPt {
        x0: cs.iter().map(|c| c.1.x0).fold(f32::MAX, f32::min),
        y0: cs.iter().map(|c| c.1.y0).fold(f32::MAX, f32::min),
        x1: cs.iter().map(|c| c.1.x1).fold(f32::MIN, f32::max),
        y1: cs.iter().map(|c| c.1.y1).fold(f32::MIN, f32::max),
    };
    let rect = union(chars);
    // Texto de izquierda a derecha y más ancho que alto: lo demás (vertical) no se considera.
    if rect.x1 - rect.x0 < (rect.y1 - rect.y0) * 0.5 && chars.len() > 2 {
        return None;
    }
    // Racha más larga de '_' (≥ 5) o de '.' / '…' (≥ 10).
    let mut rachas: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i].0;
        if c == '_' || c == '.' || c == '…' {
            let mut j = i;
            while j < chars.len() && chars[j].0 == c {
                j += 1;
            }
            let largo = if c == '…' { (j - i) * 3 } else { j - i };
            let minimo = if c == '_' { 5 } else { 10 };
            if largo >= minimo {
                rachas.push((i, j));
            }
            i = j;
        } else {
            i += 1;
        }
    }
    Some(Tramo {
        texto: chars.iter().map(|c| c.0).collect(),
        rect,
        // Los guiones se dibujan apenas bajo la línea base: el lugar se apoya ahí, no en el borde de la letra.
        guiones: rachas.into_iter().map(|(a, b)| {
            let base = chars[a..b].iter().map(|c| c.3).fold(f32::MIN, f32::max);
            RectPt { y1: base + 1.5, ..union(&chars[a..b]) }
        }).collect(),
    })
}

/// Minúsculas y sin tildes, para comparar.
pub(crate) fn normalizar(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            c => c,
        })
        .collect()
}

/// Texto útil de una posible etiqueta: sin guiones, puntos suspensivos ni dos puntos al final.
fn util(texto: &str) -> String {
    let t: String = texto.chars().filter(|c| *c != '_' && *c != '…').collect();
    t.trim().trim_end_matches([':', '.', ' ']).trim().to_string()
}

/// ¿Es una etiqueta de firma? («Firma», «Firma del trabajador», «Firma y timbre», «p.p.», «Signature»…)
pub(crate) fn es_etiqueta(texto: &str) -> bool {
    let n = normalizar(&util(texto));
    let n = n.trim_start_matches(|c: char| !c.is_alphanumeric());
    if n.is_empty() || n.chars().count() > MAX_ETIQUETA {
        return false;
    }
    let palabra = n.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
    ["firma", "firmas", "firmado", "firmante", "signature", "signed", "sign", "signatory"].contains(&palabra)
        || n.starts_with("p.p.")
        || n.starts_with("p. p.")
        || n == "pp"
        || n.starts_with("pp.")
        || n.starts_with("pp ")
}

/// ¿Identifica a quien firma? Una etiqueta, «nombre», «RUT», un RUT o algo que parece un nombre propio.
fn identifica(texto: &str) -> bool {
    let n = normalizar(&util(texto));
    if es_etiqueta(texto) || tiene_rut(&n) {
        return true;
    }
    let palabras: Vec<&str> = n.split(|c: char| !c.is_alphanumeric() && c != '.').filter(|p| !p.is_empty()).collect();
    if palabras.iter().any(|p| ["nombre", "name", "rut", "r.u.t", "r.u.t.", "run", "c.i", "dni", "cedula"].contains(p)) {
        return true;
    }
    parece_nombre(&util(texto))
}

/// 2 a 6 palabras de letras, cada una con mayúscula inicial (se aceptan «de», «del», «la», «los», «y»).
fn parece_nombre(texto: &str) -> bool {
    let palabras: Vec<&str> = texto.split_whitespace().collect();
    if !(2..=6).contains(&palabras.len()) {
        return false;
    }
    let conectores = ["de", "del", "la", "las", "los", "y"];
    let mayusculas = palabras.iter().filter(|p| p.chars().next().is_some_and(char::is_uppercase)).count();
    mayusculas >= 2
        && palabras.iter().all(|p| {
            p.chars().all(|c| c.is_alphabetic() || c == '.' || c == '\'')
                && (p.chars().next().is_some_and(char::is_uppercase) || conectores.contains(p))
        })
}

/// ¿Contiene un RUT chileno (12.345.678-9, 12345678-K, 9.876.543-2)?
pub(crate) fn tiene_rut(texto: &str) -> bool {
    let c: Vec<char> = texto.chars().collect();
    for (i, &ch) in c.iter().enumerate() {
        if ch != '-' || i + 1 >= c.len() || !(c[i + 1].is_ascii_digit() || c[i + 1] == 'k' || c[i + 1] == 'K') {
            continue;
        }
        let mut digitos = 0;
        let mut j = i;
        while j > 0 && (c[j - 1].is_ascii_digit() || c[j - 1] == '.') {
            if c[j - 1].is_ascii_digit() {
                digitos += 1;
            }
            j -= 1;
        }
        let sigue_digito = c.get(i + 2).is_some_and(|x| x.is_ascii_digit());
        if (7..=8).contains(&digitos) && !sigue_digito {
            return true;
        }
    }
    false
}

/// Lugares a partir del texto de una página.
pub(crate) fn lugares_de_texto(tramos: &[Tramo], pagina: u32) -> Vec<LugarFirma> {
    let mut out = Vec::new();
    for (k, t) in tramos.iter().enumerate() {
        let solo_guiones = t.texto.chars().all(|c| c == '_' || c == '.' || c == '…' || c.is_whitespace());
        if let (true, Some(g)) = (es_etiqueta(&t.texto), t.guiones.first()) {
            // «Firma: ______» (o «Firma: ____ Fecha: ____»): la primera línea después de la etiqueta.
            out.push(LugarFirma { pagina, rect: sobre_linea(g), tipo: TipoLugar::Linea, etiqueta: util(&t.texto) });
        } else if solo_guiones && !t.guiones.is_empty() {
            // Una línea sola: es lugar de firma si justo debajo (y a la misma altura horizontal) hay una etiqueta,
            // un nombre o un RUT, en un texto que no es otro campo para llenar («Nombre: ____» no cuenta).
            for g in &t.guiones {
                let debajo = tramos.iter().enumerate().find(|(j, o)| {
                    *j != k
                        && o.guiones.is_empty()
                        && o.rect.y0 >= g.y0 - 1.0
                        && o.rect.y0 - g.y1 <= CERCA_DEBAJO
                        && o.rect.x0 < g.x1
                        && g.x0 < o.rect.x1
                        && identifica(&o.texto)
                });
                if let Some((_, o)) = debajo {
                    out.push(LugarFirma { pagina, rect: sobre_linea(g), tipo: TipoLugar::Linea, etiqueta: util(&o.texto) });
                }
            }
        } else if es_etiqueta(&t.texto) {
            out.push(LugarFirma { pagina, rect: sobre_etiqueta(&t.rect), tipo: TipoLugar::Texto, etiqueta: util(&t.texto) });
        }
    }
    out
}

/// Espacio para firmar apoyado sobre una línea de guiones.
fn sobre_linea(g: &RectPt) -> RectPt {
    // Si la línea es corta, el lugar crece hacia la derecha (a la izquierda suele estar la etiqueta).
    let ancho = (g.x1 - g.x0).max(100.0);
    let x0 = g.x0;
    let alto = (ancho * 0.35).clamp(30.0, 60.0);
    let base = g.y1;
    RectPt { x0, y0: base - alto, x1: x0 + ancho, y1: base }
}

/// Espacio para firmar encima de una etiqueta sin línea.
fn sobre_etiqueta(r: &RectPt) -> RectPt {
    let ancho = (r.x1 - r.x0).max(140.0);
    let x0 = (r.x0 + r.x1) / 2.0 - ancho / 2.0;
    let base = r.y0 - 2.0;
    RectPt { x0, y0: base - 45.0, x1: x0 + ancho, y1: base }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etiquetas() {
        for si in ["Firma", "FIRMA:", "Firma del trabajador", "Firma y timbre", "p.p. Empresa Ltda.", "Signature", "Firma: ________", "Firmado por", "pp. Gerente"] {
            assert!(es_etiqueta(si), "{si}");
        }
        for no in ["La firma de este contrato obliga a las partes a cumplir todas sus cláusulas", "Confirma", "Contrato", "", "_____"] {
            assert!(!es_etiqueta(no), "{no}");
        }
    }

    #[test]
    fn rut() {
        assert!(tiene_rut("rut: 12.345.678-9"));
        assert!(tiene_rut("9876543-k"));
        assert!(!tiene_rut("tel. 2-2345"));
        assert!(!tiene_rut("2026-12-04"));
    }

    #[test]
    fn nombres() {
        assert!(identifica("Juan Pérez González"));
        assert!(identifica("María de la Luz Rojas"));
        assert!(identifica("Nombre:"));
        assert!(!identifica("Contrato de trabajo indefinido para el cargo"));
        assert!(!identifica("Santiago"));
    }
}
