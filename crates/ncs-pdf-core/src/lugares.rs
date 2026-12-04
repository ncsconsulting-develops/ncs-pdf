// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Detección de lugares de firma: campos de firma vacíos del formulario, etiquetas («Firma», «Firma del
//! trabajador», «p.p.», «Signature»…) y líneas de guiones bajos junto a una etiqueta, un nombre o un RUT.
//! Todo en coordenadas de vista (la página como se ve, origen arriba a la izquierda).

use crate::geometria::Mat;
use crate::{EngineError, LugarFirma, RectPt, TipoLugar};
use mupdf::pdf::{PdfDocument, PdfObject};
use mupdf::path::PathWalker;
use mupdf::{ColorParams, Colorspace, Device, Image, Matrix, NativeDevice, Path, StrokeState, TextBlockContent, TextPageFlags};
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
    let dibujo = dibujo_de_pagina(pdf, i).ok();
    if let Ok(mut tramos) = tramos_de_pagina(pdf, i) {
        if let (Some(d), Ok(b)) = (&dibujo, pdf.load_page(i as i32).and_then(|p| p.bounds())) {
            sumar_trazos(&mut tramos, &d.lineas, &d.verticales, b.x1 - b.x0);
        }
        lugares.extend(lugares_de_texto(&tramos, i));
    }
    let lugares = sin_cruces(lugares);
    // Un lugar que ya tiene una firma encima (por ejemplo, la copia firmada que guarda la app) no se marca de nuevo.
    let ocupado = dibujo.map(|d| firmas_puestas(pdf, i, d.imagenes).unwrap_or_default()).unwrap_or_default();
    lugares.into_iter().filter(|l| !ocupado.iter().any(|f| tapa(f, &l.rect))).collect()
}

/// Lo que se dibuja en la página (contenido y anotaciones), en coordenadas de vista.
#[derive(Default)]
struct Dibujo {
    /// Caja de cada imagen dibujada.
    imagenes: Vec<RectPt>,
    /// Líneas horizontales sueltas (trazos o rectángulos rellenos muy finos), candidatas a línea de firma.
    lineas: Vec<Linea>,
    /// Líneas verticales: delatan tablas y recuadros.
    verticales: Vec<Linea>,
}

/// Una línea recta horizontal o vertical: `a..b` a lo largo y `c` en el otro eje (vista).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Linea {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub grosor: f32,
}

/// Junta los tramos rectos de un trazado (en el espacio del trazado; se transforman después).
#[derive(Default)]
struct Tramos2d {
    segmentos: Vec<((f32, f32), (f32, f32))>,
    actual: (f32, f32),
    inicio: (f32, f32),
    curvas: bool,
}

impl PathWalker for Tramos2d {
    fn move_to(&mut self, x: f32, y: f32) {
        self.actual = (x, y);
        self.inicio = (x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.segmentos.push((self.actual, (x, y)));
        self.actual = (x, y);
    }
    fn curve_to(&mut self, _cx1: f32, _cy1: f32, _cx2: f32, _cy2: f32, ex: f32, ey: f32) {
        self.curvas = true;
        self.actual = (ex, ey);
    }
    fn close(&mut self) {
        if self.actual != self.inicio {
            self.segmentos.push((self.actual, self.inicio));
        }
        self.actual = self.inicio;
    }
}

/// Segmentos rectos del trazado ya en la vista; `None` si tiene curvas (un logo, una firma dibujada).
fn segmentos(path: &Path, m: &Matrix) -> Option<Vec<((f32, f32), (f32, f32))>> {
    let mut t = Tramos2d::default();
    path.walk(&mut t).ok()?;
    if t.curvas {
        return None;
    }
    let m = Mat::from(m.clone());
    Some(t.segmentos.into_iter().map(|(p, q)| (m.punto(p.0, p.1), m.punto(q.0, q.1))).collect())
}

/// Tolerancia (pt) para considerar recta una línea casi horizontal o vertical.
const TOL: f32 = 0.75;

impl Dibujo {
    /// Clasifica los segmentos de un trazado: horizontales y verticales. Si el trazado tiene de los dos (un
    /// recuadro, una tabla), sus horizontales no son líneas de firma pero las verticales sí cuentan como bordes.
    fn sumar(&mut self, segs: &[((f32, f32), (f32, f32))], grosor: f32) {
        let mut hs = Vec::new();
        let mut vs = Vec::new();
        for &((x0, y0), (x1, y1)) in segs {
            if (y1 - y0).abs() <= TOL && (x1 - x0).abs() > TOL {
                hs.push(Linea { a: x0.min(x1), b: x0.max(x1), c: (y0 + y1) / 2.0, grosor });
            } else if (x1 - x0).abs() <= TOL && (y1 - y0).abs() > TOL {
                vs.push(Linea { a: y0.min(y1), b: y0.max(y1), c: (x0 + x1) / 2.0, grosor });
            }
        }
        if vs.iter().any(|v| v.b - v.a > 3.0) {
            self.verticales.extend(vs);
        } else {
            self.lineas.extend(hs);
        }
    }
}

/// Caja del cuadrado unidad transformado por `m` (así se ubica una imagen en la página).
fn caja_unidad(m: &Matrix) -> RectPt {
    Mat::from(m.clone()).rect(&RectPt { x0: 0.0, y0: 0.0, x1: 1.0, y1: 1.0 })
}

impl NativeDevice for Dibujo {
    fn fill_image(&mut self, _img: &Image, cmt: Matrix, _alpha: f32, _cp: ColorParams) {
        self.imagenes.push(caja_unidad(&cmt));
    }

    fn stroke_path(&mut self, path: &Path, st: &StrokeState, cmt: Matrix, _cs: &Colorspace, _color: &[f32], alpha: f32, _cp: ColorParams) {
        if alpha <= 0.0 {
            return;
        }
        let escala = Mat::from(cmt.clone());
        let escala = ((escala.a * escala.d - escala.b * escala.c).abs()).sqrt();
        if let Some(segs) = segmentos(path, &cmt) {
            self.sumar(&segs, st.line_width().max(0.0) * escala);
        }
    }

    fn fill_path(&mut self, path: &Path, _eo: bool, cmt: Matrix, _cs: &Colorspace, _color: &[f32], alpha: f32, _cp: ColorParams) {
        // Un rectángulo relleno muy fino es una línea (así dibujan las líneas algunos procesadores de texto).
        let Some(segs) = segmentos(path, &cmt).filter(|_| alpha > 0.0) else { return };
        if segs.is_empty() || segs.len() > 5 {
            return;
        }
        let xs = segs.iter().flat_map(|(p, q)| [p.0, q.0]);
        let ys = segs.iter().flat_map(|(p, q)| [p.1, q.1]);
        let (x0, x1) = (xs.clone().fold(f32::MAX, f32::min), xs.fold(f32::MIN, f32::max));
        let (y0, y1) = (ys.clone().fold(f32::MAX, f32::min), ys.fold(f32::MIN, f32::max));
        let (w, h) = (x1 - x0, y1 - y0);
        if h <= 3.0 && w > 3.0 * h.max(1.0) {
            self.lineas.push(Linea { a: x0, b: x1, c: (y0 + y1) / 2.0, grosor: h });
        } else if w <= 3.0 && h > 3.0 * w.max(1.0) {
            self.verticales.push(Linea { a: y0, b: y1, c: (x0 + x1) / 2.0, grosor: w });
        }
    }
}

/// Largo mínimo (pt) de una línea dibujada para firmar (~18 mm).
const LINEA_MIN: f32 = 50.0;
/// Fracción del ancho de la hoja desde la que una línea es una regla de lado a lado (encabezado, pie, separador).
const LINEA_MAX: f32 = 0.6;
/// Espacio libre (pt) que necesita una línea de firma encima: si hay texto ahí, es un subrayado o una tabla.
const LIBRE_ENCIMA: f32 = 18.0;

/// Líneas dibujadas que pueden ser de firma: ni muy cortas ni de lado a lado, finas, sin bordes verticales que las
/// toquen (tablas, recuadros), sin otra igual muy cerca (renglones) y sin texto encima (subrayados).
pub(crate) fn lineas_de_firma(lineas: &[Linea], verticales: &[Linea], tramos: &[Tramo], ancho_hoja: f32) -> Vec<Linea> {
    let mut unicas: Vec<Linea> = Vec::new();
    for l in lineas {
        // La misma línea dibujada dos veces (o en dos trazos seguidos) cuenta una vez.
        if let Some(u) = unicas.iter_mut().find(|u| (u.c - l.c).abs() <= 1.0 && l.a <= u.b + 1.0 && u.a <= l.b + 1.0) {
            u.a = u.a.min(l.a);
            u.b = u.b.max(l.b);
        } else {
            unicas.push(*l);
        }
    }
    unicas
        .iter()
        .filter(|l| {
            let largo = l.b - l.a;
            largo >= LINEA_MIN && largo <= LINEA_MAX * ancho_hoja && l.grosor <= 3.0
        })
        .filter(|l| {
            !verticales.iter().any(|v| v.c >= l.a - 3.0 && v.c <= l.b + 3.0 && v.a <= l.c + 3.0 && v.b >= l.c - 3.0)
        })
        .filter(|l| {
            // Renglones (otra línea igual muy cerca), salvo que la línea tenga una etiqueta de firma a la izquierda:
            // en «Firma: ___ / Nombre: ___ / RUT: ___» alineados, la de la firma sigue siendo un lugar.
            let firma = etiqueta_izquierda(tramos, l).is_some_and(|k| es_etiqueta(&tramos[k].texto));
            firma
                || !unicas.iter().any(|o| {
                    !std::ptr::eq(*l, o) && (o.c - l.c).abs() > 1.0 && (o.c - l.c).abs() < 40.0 && (o.a - l.a).abs() <= 3.0 && (o.b - l.b).abs() <= 3.0
                })
        })
        .filter(|l| {
            !tramos.iter().any(|t| {
                let cruce = t.rect.x1.min(l.b) - t.rect.x0.max(l.a);
                cruce > 5.0 && t.rect.y1 > l.c - LIBRE_ENCIMA && t.rect.y1 <= l.c + 1.5
            })
        })
        .copied()
        .collect()
}

/// Distancia máxima (pt) entre una etiqueta y la línea que la sigue en el mismo renglón (columna de etiquetas).
const HUECO_ETIQUETA: f32 = 120.0;

/// El texto más cercano a la izquierda de la línea, en el mismo renglón (su base sobre la línea).
fn etiqueta_izquierda(tramos: &[Tramo], l: &Linea) -> Option<usize> {
    tramos
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.guiones.is_empty() && t.rect.x1 <= l.a + 2.0 && l.a - t.rect.x1 <= HUECO_ETIQUETA && (t.rect.y1 - l.c).abs() <= 6.0
        })
        .max_by(|a, b| a.1.rect.x1.total_cmp(&b.1.rect.x1))
        .map(|(k, _)| k)
}

/// Suma a los tramos de texto las líneas dibujadas para firmar: si una etiqueta termina justo a la izquierda, en la
/// misma línea («Firma: ____», «Nombre: ____»), se unen en un tramo; si no, la línea es un tramo de guiones suelto.
/// Así valen las mismas reglas que para los guiones de texto.
pub(crate) fn sumar_trazos(tramos: &mut Vec<Tramo>, lineas: &[Linea], verticales: &[Linea], ancho_hoja: f32) {
    for l in lineas_de_firma(lineas, verticales, tramos, ancho_hoja) {
        let g = RectPt { x0: l.a, y0: l.c - l.grosor / 2.0 - 0.5, x1: l.b, y1: l.c + l.grosor / 2.0 + 0.5 };
        match etiqueta_izquierda(tramos, &l) {
            Some(k) => {
                let t = &mut tramos[k];
                t.texto.push_str(" _____");
                t.rect = RectPt { x0: t.rect.x0, y0: t.rect.y0.min(g.y0), x1: g.x1, y1: t.rect.y1.max(g.y1) };
                t.guiones.push(g);
            }
            None => tramos.push(Tramo { texto: "_____".into(), rect: g, guiones: vec![g] }),
        }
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

/// Firmas que ya están en la página `i`: las `imagenes` dibujadas (salvo las que cubren media hoja o más: un
/// escaneo de fondo) y las anotaciones de sello o de tinta. Los campos de firma ya firmados no se detectan como
/// lugares (`campos_vacios`).
fn firmas_puestas(pdf: &PdfDocument, i: u32, imagenes: Vec<RectPt>) -> Result<Vec<RectPt>, EngineError> {
    let pagina = pdf.load_pdf_page(i as i32)?;
    let ctm: Mat = pagina.ctm()?.into();
    let b = pdf.load_page(i as i32)?.bounds()?;
    let hoja = ((b.x1 - b.x0) * (b.y1 - b.y0)).max(1.0);
    // Una firma es una imagen de cierto tamaño: las muy finas (reglas hechas con imagen) o chicas (viñetas, íconos)
    // no cuentan, ni las que cubren media hoja o más (un escaneo de fondo).
    let mut out: Vec<RectPt> =
        imagenes.into_iter().filter(|r| area(r) < hoja * 0.5 && r.x1 - r.x0 >= MIN_LADO_FIRMA && r.y1 - r.y0 >= MIN_LADO_FIRMA).collect();
    if let Some(annots) = pagina.object().get_dict("Annots").ok().flatten() {
        // Una anotación dañada se salta: no hace perder lo ya juntado.
        for k in 0..annots.len().unwrap_or(0) as i32 {
            let Some(a) = annots.get_array(k).ok().flatten() else { continue };
            let tipo = a.get_dict("Subtype").ok().flatten();
            if !(nombre_es(&tipo, b"Stamp") || nombre_es(&tipo, b"Ink")) {
                continue;
            }
            let Some(r) = a.get_dict("Rect").ok().flatten() else { continue };
            let v: Vec<f32> = (0..4).map(|j| r.get_array(j).ok().flatten().and_then(|x| x.as_float().ok()).unwrap_or(0.0)).collect();
            out.push(ctm.rect(&RectPt { x0: v[0].min(v[2]), y0: v[1].min(v[3]), x1: v[0].max(v[2]), y1: v[1].max(v[3]) }));
        }
    }
    Ok(out)
}

fn area(r: &RectPt) -> f32 {
    (r.x1 - r.x0).max(0.0) * (r.y1 - r.y0).max(0.0)
}

/// Lado mínimo (pt) de una imagen para que cuente como firma (~3,5 mm).
const MIN_LADO_FIRMA: f32 = 10.0;

/// ¿La firma `f` tapa el lugar `l`? Se cruzan en al menos un cuarto del menor de los dos (una firma colocada en un
/// lugar casi siempre queda dentro de él; un logo que apenas roza el borde no cuenta) y en al menos un 15 % del lugar.
fn tapa(f: &RectPt, l: &RectPt) -> bool {
    let cruce = RectPt { x0: f.x0.max(l.x0), y0: f.y0.max(l.y0), x1: f.x1.min(l.x1), y1: f.y1.min(l.y1) };
    let menor = area(f).min(area(l));
    menor > 0.0 && area(&cruce) >= 0.25 * menor && area(&cruce) >= 0.15 * area(l)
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
        let campo = crate::firma_digital::nombre_completo(&a);
        let etiqueta = campo.rsplit('.').next().unwrap_or_default().to_string();
        out.push(LugarFirma { pagina: i, rect, tipo: TipoLugar::Campo, etiqueta, campo: Some(campo) });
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
            out.push(LugarFirma { pagina, rect: sobre_linea(g), tipo: TipoLugar::Linea, etiqueta: util(&t.texto), campo: None });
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
                    out.push(LugarFirma { pagina, rect: sobre_linea(g), tipo: TipoLugar::Linea, etiqueta: util(&o.texto), campo: None });
                }
            }
        } else if es_etiqueta(&t.texto) {
            out.push(LugarFirma { pagina, rect: sobre_etiqueta(&t.rect), tipo: TipoLugar::Texto, etiqueta: util(&t.texto), campo: None });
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
    fn reglas_de_las_lineas_dibujadas() {
        let h = |a: f32, b: f32, c: f32| Linea { a, b, c, grosor: 0.5 };
        let r = |x0: f32, y0: f32, x1: f32, y1: f32| RectPt { x0, y0, x1, y1 };
        let texto = |t: &str, rect: RectPt| Tramo { texto: t.into(), rect, guiones: vec![] };
        let pasa = |ls: &[Linea], vs: &[Linea], ts: &[Tramo]| lineas_de_firma(ls, vs, ts, 595.0).len();
        // Una línea suelta de 180 pt pasa.
        assert_eq!(pasa(&[h(72.0, 252.0, 500.0)], &[], &[]), 1);
        // Muy corta o de lado a lado, no.
        assert_eq!(pasa(&[h(72.0, 110.0, 500.0)], &[], &[]), 0);
        assert_eq!(pasa(&[h(50.0, 545.0, 500.0)], &[], &[]), 0);
        // Gruesa (una barra), no.
        assert_eq!(pasa(&[Linea { grosor: 5.0, ..h(72.0, 252.0, 500.0) }], &[], &[]), 0);
        // Un borde vertical que la toca: tabla o recuadro.
        assert_eq!(pasa(&[h(72.0, 252.0, 500.0)], &[Linea { a: 440.0, b: 500.0, c: 252.0, grosor: 0.5 }], &[]), 0);
        // Un vertical lejos no molesta.
        assert_eq!(pasa(&[h(72.0, 252.0, 500.0)], &[Linea { a: 300.0, b: 400.0, c: 252.0, grosor: 0.5 }], &[]), 1);
        // Otra igual a 20 pt: renglones de un formulario; a 80 pt, dos firmas apiladas.
        assert_eq!(pasa(&[h(72.0, 252.0, 500.0), h(72.0, 252.0, 520.0)], &[], &[]), 0);
        assert_eq!(pasa(&[h(72.0, 252.0, 500.0), h(72.0, 252.0, 580.0)], &[], &[]), 2);
        // Dibujada dos veces en el mismo lugar: una.
        assert_eq!(pasa(&[h(72.0, 252.0, 500.0), h(72.0, 252.0, 500.3)], &[], &[]), 1);
        // Texto apoyado encima (subrayado) o a 10 pt encima: no. Una etiqueta a la izquierda o texto debajo: sí.
        assert_eq!(pasa(&[h(72.0, 252.0, 500.0)], &[], &[texto("Titulo", r(72.0, 488.0, 200.0, 499.0))]), 0);
        assert_eq!(pasa(&[h(72.0, 252.0, 500.0)], &[], &[texto("parrafo", r(72.0, 478.0, 400.0, 490.0))]), 0);
        assert_eq!(pasa(&[h(110.0, 252.0, 500.0)], &[], &[texto("Firma:", r(72.0, 489.0, 105.0, 501.0))]), 1);
        assert_eq!(pasa(&[h(72.0, 252.0, 500.0)], &[], &[texto("Juan Perez", r(72.0, 504.0, 160.0, 514.0))]), 1);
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
