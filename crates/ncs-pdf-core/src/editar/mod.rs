// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Editar texto: lectura de la página. Bloques de texto (párrafos) con su estilo dominante, el color de fondo
//! alrededor de un rectángulo y la selección de texto entre dos puntos. Todo en coordenadas de vista (la página
//! como se ve, origen arriba a la izquierda): el texto estructurado de MuPDF ya viene así.
//!
//! La escritura de las ediciones está en [`aplicar`] (contenido de las páginas) y [`marcas`] (anotaciones).

pub(crate) mod aplicar;
mod etiquetas;
mod marcas;

use crate::fuente_original::{self, Codificador};
use crate::fuentes::parecida;
use crate::{Alineacion, BloqueTexto, EngineError, LineaTexto, RectPt};
use mupdf::pdf::PdfDocument;
use mupdf::text_page::TextBlockType;
use mupdf::{Colorspace, Matrix, Pixmap, Quad, TextPageFlags};
use std::collections::HashMap;

/// Píxeles por punto del dibujo con que se mira el fondo.
const ESCALA_FONDO: f32 = 1.0;
/// Distancia (pt) del borde de afuera que se mira alrededor del rectángulo.
const MARGEN_FONDO: f32 = 3.0;

/// Un carácter del texto estructurado, ya leído.
struct Car {
    c: char,
    r: RectPt,
    base: f32,
    tam: f32,
    color: [u8; 3],
    fuente: String,
    negrita: bool,
    cursiva: bool,
}

/// Una línea horizontal (como se ve) de un bloque.
struct Lin {
    cars: Vec<Car>,
    rect: RectPt,
    base: f32,
    texto: String,
}

fn union(a: &RectPt, b: &RectPt) -> RectPt {
    RectPt { x0: a.x0.min(b.x0), y0: a.y0.min(b.y0), x1: a.x1.max(b.x1), y1: a.y1.max(b.y1) }
}

fn caja(q: &Quad) -> RectPt {
    RectPt {
        x0: q.ul.x.min(q.ll.x).min(q.ur.x).min(q.lr.x),
        y0: q.ul.y.min(q.ur.y).min(q.ll.y).min(q.lr.y),
        x1: q.ul.x.max(q.ll.x).max(q.ur.x).max(q.lr.x),
        y1: q.ul.y.max(q.ur.y).max(q.ll.y).max(q.lr.y),
    }
}

/// ¿Se lee de izquierda a derecha en la vista? (La dirección del carácter: de arriba izquierda a arriba derecha.)
fn horizontal(q: &Quad) -> bool {
    let (dx, dy) = (q.ur.x - q.ul.x, q.ur.y - q.ul.y);
    dx > 0.0 && dy.abs() <= 0.1 * dx
}

/// Bloques de texto de la página `pagina` (base 0), solo con las líneas que se ven horizontales.
pub(crate) fn bloques(pdf: &PdfDocument, pagina: u32) -> Result<Vec<BloqueTexto>, EngineError> {
    Ok(leer(pdf, pagina)?.into_iter().map(|(b, _)| b).collect())
}

/// Como [`bloques`], cada uno con el nombre que MuPDF da a su letra dominante (para buscarla en los recursos).
pub(crate) fn leer(pdf: &PdfDocument, pagina: u32) -> Result<Vec<(BloqueTexto, String)>, EngineError> {
    let page = pdf.load_page(pagina as i32)?;
    let tp = page.to_text_page(TextPageFlags::empty())?;
    let mut grupos: Vec<Vec<Lin>> = Vec::new();
    for b in tp.blocks() {
        if b.r#type() != TextBlockType::Text {
            continue;
        }
        let mut lineas = Vec::new();
        for l in b.lines() {
            let mut cars = Vec::new();
            for c in l.chars() {
                let Some(ch) = c.char() else { continue };
                let q = c.quad();
                if !ch.is_whitespace() && !horizontal(&q) {
                    cars.clear();
                    break;
                }
                let f = c.font();
                let argb = c.argb();
                cars.push(Car {
                    c: ch,
                    r: caja(&q),
                    base: c.origin().y,
                    tam: c.size(),
                    color: [(argb >> 16) as u8, (argb >> 8) as u8, argb as u8],
                    fuente: f.as_ref().map(|f| f.name().to_string()).unwrap_or_default(),
                    negrita: f.as_ref().is_some_and(|f| f.is_bold()),
                    cursiva: f.as_ref().is_some_and(|f| f.is_italic()),
                });
            }
            // Sin los espacios de los extremos.
            let Some(i) = cars.iter().position(|c| !c.c.is_whitespace()) else { continue };
            let j = cars.iter().rposition(|c| !c.c.is_whitespace()).unwrap_or(i);
            let cars: Vec<Car> = cars.into_iter().skip(i).take(j + 1 - i).collect();
            let rect = cars.iter().skip(1).fold(cars[0].r, |r, c| union(&r, &c.r));
            let texto = cars.iter().map(|c| c.c).collect();
            let base = cars[0].base;
            lineas.push(Lin { cars, rect, base, texto });
        }
        if !lineas.is_empty() {
            grupos.push(lineas);
        }
    }
    drop(tp);
    if grupos.is_empty() {
        return Ok(Vec::new());
    }
    let lienzo = Lienzo::nuevo(pdf, pagina)?;
    let pagina_obj = pdf.find_page(pagina as i32)?;
    let mut letras: HashMap<String, (String, Option<String>)> = HashMap::new();
    let mut out = Vec::with_capacity(grupos.len());
    for (indice, lineas) in grupos.into_iter().enumerate() {
        let rect = lineas.iter().skip(1).fold(lineas[0].rect, |r, l| union(&r, &l.rect));
        let estilo = dominante(&lineas);
        let (fuente, disponibles) = letras
            .entry(estilo.fuente.clone())
            .or_insert_with(|| match fuente_original::buscar(&pagina_obj, &estilo.fuente) {
                Some(f) => (
                    fuente_original::sin_prefijo(&f.base).to_string(),
                    Codificador::desde_objeto(&f.objeto).map(|c| c.disponibles()),
                ),
                None => (fuente_original::sin_prefijo(&estilo.fuente).to_string(), None),
            })
            .clone();
        let (familia, negrita, cursiva) = parecida(&fuente);
        let texto = unir(&lineas, &rect, estilo.tam);
        out.push((BloqueTexto {
            pagina,
            indice: indice as u32,
            rect,
            texto,
            fuente,
            familia,
            negrita: negrita || estilo.negrita,
            cursiva: cursiva || estilo.cursiva,
            tamano: estilo.tam,
            color: estilo.color,
            interlineado: interlineado(&lineas, estilo.tam),
            alineacion: alineacion(&lineas, estilo.tam),
            disponibles,
            fondo: lienzo.fondo(&rect),
            lineas: lineas.iter().map(|l| LineaTexto { rect: l.rect, base: l.base, texto: l.texto.clone() }).collect(),
        }, estilo.fuente));
    }
    Ok(out)
}

/// El estilo de la mayoría de los caracteres (sin contar espacios).
struct Estilo {
    fuente: String,
    tam: f32,
    color: [u8; 3],
    negrita: bool,
    cursiva: bool,
}

/// (fuente, tamaño en décimas, color) → (cuántos, primer carácter con ese estilo).
type Cuenta<'a> = ((&'a str, i32, [u8; 3]), usize, &'a Car);

fn dominante(lineas: &[Lin]) -> Estilo {
    // En orden de aparición.
    let mut cuentas: Vec<Cuenta> = Vec::new();
    for c in lineas.iter().flat_map(|l| &l.cars).filter(|c| !c.c.is_whitespace()) {
        let k = (c.fuente.as_str(), (c.tam * 10.0).round() as i32, c.color);
        match cuentas.iter_mut().find(|(kk, _, _)| *kk == k) {
            Some(e) => e.1 += 1,
            None => cuentas.push((k, 1, c)),
        }
    }
    let mut mejor = &cuentas[0];
    for e in &cuentas[1..] {
        if e.1 > mejor.1 {
            mejor = e;
        }
    }
    let c = mejor.2;
    Estilo { fuente: c.fuente.clone(), tam: (c.tam * 10.0).round() / 10.0, color: c.color, negrita: c.negrita, cursiva: c.cursiva }
}

/// El texto del bloque: una línea que llega al borde derecho (la primera palabra de la siguiente no cabía en lo
/// que sobra) se cortó sola y se une con un espacio; las demás, con `\n`.
fn unir(lineas: &[Lin], rect: &RectPt, tam: f32) -> String {
    let mut texto = lineas[0].texto.clone();
    for par in lineas.windows(2) {
        let (l, sig) = (&par[0], &par[1]);
        let palabra = sig.cars.iter().take_while(|c| !c.c.is_whitespace()).map(|c| c.r.x1).fold(sig.rect.x0, f32::max)
            - sig.rect.x0;
        let sobra = rect.x1 - l.rect.x1;
        let misma_linea = (sig.base - l.base).abs() < 0.5 * tam;
        texto.push(if misma_linea || sobra < palabra + 0.25 * tam { ' ' } else { '\n' });
        texto.push_str(&sig.texto);
    }
    texto
}

/// Distancia entre líneas base (la mediana); con una sola línea, 1,2 × tamaño.
fn interlineado(lineas: &[Lin], tam: f32) -> f32 {
    let mut d: Vec<f32> = lineas.windows(2).map(|p| p[1].base - p[0].base).filter(|d| *d > 0.5 * tam).collect();
    if d.is_empty() {
        return tam * 1.2;
    }
    d.sort_by(|a, b| a.total_cmp(b));
    d[d.len() / 2]
}

fn alineacion(lineas: &[Lin], tam: f32) -> Alineacion {
    let n = lineas.len();
    if n < 2 {
        return Alineacion::Izquierda;
    }
    let tol = (0.5 * tam).max(2.0);
    let rango = |v: &mut dyn Iterator<Item = f32>| {
        let v: Vec<f32> = v.collect();
        v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)
    };
    let izq = rango(&mut lineas.iter().map(|l| l.rect.x0)) <= tol;
    let der = rango(&mut lineas.iter().map(|l| l.rect.x1)) <= tol;
    let der_salvo_ultima = rango(&mut lineas[..n - 1].iter().map(|l| l.rect.x1)) <= tol;
    let centro = rango(&mut lineas.iter().map(|l| (l.rect.x0 + l.rect.x1) / 2.0)) <= tol;
    if izq {
        if n >= 3 && der_salvo_ultima { Alineacion::Justificada } else { Alineacion::Izquierda }
    } else if der {
        Alineacion::Derecha
    } else if centro {
        Alineacion::Centro
    } else {
        Alineacion::Izquierda
    }
}

/// La página dibujada (vista, `ESCALA_FONDO` píxeles por punto) para mirar colores.
struct Lienzo {
    pix: Pixmap,
}

impl Lienzo {
    fn nuevo(pdf: &PdfDocument, pagina: u32) -> Result<Lienzo, EngineError> {
        let page = pdf.load_page(pagina as i32)?;
        let pix = page.to_pixmap(&Matrix::new_scale(ESCALA_FONDO, ESCALA_FONDO), &Colorspace::device_rgb(), false, true)?;
        Ok(Lienzo { pix })
    }

    /// Color del píxel (`x`, `y`) del dibujo (índices desde su esquina).
    fn color(&self, x: i64, y: i64) -> Option<[u8; 3]> {
        if x < 0 || y < 0 || x >= self.pix.width() as i64 || y >= self.pix.height() as i64 {
            return None;
        }
        let n = self.pix.n() as usize;
        let i = y as usize * self.pix.stride() as usize + x as usize * n;
        let s = self.pix.samples().get(i..i + 3)?;
        Some([s[0], s[1], s[2]])
    }

    /// El color más común en el borde de afuera de `r` (a `MARGEN_FONDO` puntos), contando solo lo que cae dentro
    /// de la página; blanco si nada cae dentro o si `r` no es finito.
    fn fondo(&self, r: &RectPt) -> [u8; 3] {
        const BLANCO: [u8; 3] = [255, 255, 255];
        if ![r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite()) {
            return BLANCO;
        }
        // El anillo en píxeles enteros (f64: sin pérdida con coordenadas enormes; `as i64` satura).
        let px = |v: f32| ((v as f64) * ESCALA_FONDO as f64).floor() as i64;
        let (ox, oy) = (self.pix.x() as i64, self.pix.y() as i64);
        let (w, h) = (self.pix.width() as i64, self.pix.height() as i64);
        let x0 = px(r.x0.min(r.x1) - MARGEN_FONDO).saturating_sub(ox);
        let x1 = px(r.x0.max(r.x1) + MARGEN_FONDO).saturating_sub(ox);
        let y0 = px(r.y0.min(r.y1) - MARGEN_FONDO).saturating_sub(oy);
        let y1 = px(r.y0.max(r.y1) + MARGEN_FONDO).saturating_sub(oy);
        let mut cuentas: HashMap<[u8; 3], u32> = HashMap::new();
        let mut contar = |x: i64, y: i64| {
            if let Some(c) = self.color(x, y) {
                *cuentas.entry(c).or_default() += 1;
            }
        };
        // Solo la parte de cada lado que cae dentro del dibujo: a lo sumo (ancho + alto) × 2 píxeles.
        for y in [y0, y1] {
            if (0..h).contains(&y) {
                for x in x0.max(0)..=x1.min(w - 1) {
                    contar(x, y);
                }
            }
        }
        for x in [x0, x1] {
            if (0..w).contains(&x) {
                for y in y0.max(0)..=y1.min(h - 1) {
                    contar(x, y);
                }
            }
        }
        // El más común; a igual cantidad, el más claro (estable).
        cuentas
            .into_iter()
            .max_by_key(|(c, n)| (*n, c.iter().map(|v| *v as u32).sum::<u32>(), *c))
            .map(|(c, _)| c)
            .unwrap_or(BLANCO)
    }
}

/// Color de fondo alrededor de `rect` (vista) en la página `pagina`.
pub(crate) fn color_fondo(pdf: &PdfDocument, pagina: u32, rect: &RectPt) -> Result<[u8; 3], EngineError> {
    Ok(Lienzo::nuevo(pdf, pagina)?.fondo(rect))
}

/// Distancia vertical (pt) a la que un punto alcanza una línea para empezar o terminar una selección (o 3 veces la
/// altura de la línea, si es mayor): más lejos, no se selecciona nada.
const ALCANCE_SELECCION: f32 = 36.0;

/// Distancia de un punto a un rectángulo (0 si está adentro).
fn distancia(p: (f32, f32), r: &RectPt) -> f32 {
    let dx = (r.x0 - p.0).max(0.0).max(p.0 - r.x1);
    let dy = (r.y0 - p.1).max(0.0).max(p.1 - r.y1);
    (dx * dx + dy * dy).sqrt()
}

/// Cuadriláteros (vista) del texto seleccionado entre `a` y `b`, como `[ul, ur, ll, lr]` aplanados: en orden de
/// lectura, desde el carácter más cercano a un punto hasta el más cercano al otro, uno por línea.
pub(crate) fn seleccion(pdf: &PdfDocument, pagina: u32, a: (f32, f32), b: (f32, f32)) -> Result<Vec<[f32; 8]>, EngineError> {
    if ![a.0, a.1, b.0, b.1].iter().all(|v| v.is_finite()) {
        return Ok(Vec::new());
    }
    let page = pdf.load_page(pagina as i32)?;
    let tp = page.to_text_page(TextPageFlags::empty())?;
    let mut lineas: Vec<Vec<(Quad, RectPt)>> = Vec::new();
    for bl in tp.blocks() {
        if bl.r#type() != TextBlockType::Text {
            continue;
        }
        for l in bl.lines() {
            let cs: Vec<(Quad, RectPt)> = l.chars().map(|c| c.quad()).map(|q| { let r = caja(&q); (q, r) }).collect();
            if !cs.is_empty() {
                lineas.push(cs);
            }
        }
    }
    // La línea más cercana al punto (si le queda a lo sumo a `ALCANCE_SELECCION` en vertical: a los costados de una
    // línea se alcanza su principio o su final) y, en ella, el carácter más cercano.
    let cajas: Vec<RectPt> = lineas.iter().map(|l| l.iter().skip(1).fold(l[0].1, |r, c| union(&r, &c.1))).collect();
    let cercano = |p: (f32, f32)| {
        let mut mejor: Option<(usize, f32)> = None;
        for (i, r) in cajas.iter().enumerate() {
            let dy = (r.y0 - p.1).max(0.0).max(p.1 - r.y1);
            let d = distancia(p, r);
            if dy <= ALCANCE_SELECCION.max(3.0 * (r.y1 - r.y0)) && mejor.is_none_or(|(_, m)| d < m) {
                mejor = Some((i, d));
            }
        }
        let (i, _) = mejor?;
        let j = (0..lineas[i].len()).min_by(|x, y| distancia(p, &lineas[i][*x].1).total_cmp(&distancia(p, &lineas[i][*y].1)))?;
        Some((i, j))
    };
    let (Some(ia), Some(ib)) = (cercano(a), cercano(b)) else { return Ok(Vec::new()) };
    let (desde, hasta) = if ia <= ib { (ia, ib) } else { (ib, ia) };
    let mut out = Vec::new();
    for (i, l) in lineas.iter().enumerate().take(hasta.0 + 1).skip(desde.0) {
        let j0 = if i == desde.0 { desde.1 } else { 0 };
        let j1 = if i == hasta.0 { hasta.1 } else { l.len() - 1 };
        let (p, u) = (&l[j0].0, &l[j1].0);
        out.push([p.ul.x, p.ul.y, u.ur.x, u.ur.y, p.ll.x, p.ll.y, u.lr.x, u.lr.y]);
    }
    Ok(out)
}
