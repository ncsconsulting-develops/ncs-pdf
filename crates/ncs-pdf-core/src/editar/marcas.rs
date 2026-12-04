// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Marcas: anotaciones estándar (resaltado, subrayado, tachado, rectángulo, línea o flecha, trazo a mano alzada y
//! nota) creadas con la API de anotaciones de MuPDF, que les arma la apariencia (`/AP`): Acrobat y Vista Previa las
//! muestran igual y las dejan editar o borrar. Las coordenadas llegan en vista; MuPDF las lleva al espacio PDF de la
//! página (con la inversa de su `ctm`).

use crate::{EngineError, Marca};
use mupdf::color::AnnotationColor;
use mupdf::pdf::{LineEndingStyle, PdfAnnotation, PdfDocument, PdfPage};
use mupdf::{Point, Quad, Rect};
use std::collections::BTreeMap;

/// Lado (pt) del ícono de una nota.
const LADO_NOTA: f32 = 20.0;

/// Agrega las marcas a sus páginas.
pub(crate) fn agregar(pdf: &PdfDocument, marcas: &[Marca]) -> Result<(), EngineError> {
    let mut por_pagina: BTreeMap<u32, Vec<&Marca>> = BTreeMap::new();
    for m in marcas {
        por_pagina.entry(m.pagina()).or_default().push(m);
    }
    for (p, ms) in por_pagina {
        let mut pagina = pdf.load_pdf_page(p as i32)?;
        for m in ms {
            let mut a = crear(&mut pagina, m)?;
            a.update()?;
        }
    }
    Ok(())
}

fn rgb(c: [u8; 3]) -> AnnotationColor {
    AnnotationColor::Rgb { red: c[0] as f32 / 255.0, green: c[1] as f32 / 255.0, blue: c[2] as f32 / 255.0 }
}

fn opacidad(o: f32) -> f32 {
    if o.is_finite() { o.clamp(0.0, 1.0) } else { 1.0 }
}

fn grosor(g: f32) -> f32 {
    if g.is_finite() && g > 0.0 { g.min(100.0) } else { 1.0 }
}

fn punto(p: [f32; 2]) -> Point {
    Point { x: p[0], y: p[1] }
}

/// `[x0,y0, x1,y1, x2,y2, x3,y3]`: arriba izq., arriba der., abajo izq., abajo der.
fn cuadrilatero(q: &[f32; 8]) -> Quad {
    Quad { ul: Point { x: q[0], y: q[1] }, ur: Point { x: q[2], y: q[3] }, ll: Point { x: q[4], y: q[5] }, lr: Point { x: q[6], y: q[7] } }
}

fn invalida(e: mupdf::Error) -> EngineError {
    EngineError::Internal(format!("marca inválida: {e}"))
}

fn crear(pagina: &mut PdfPage, m: &Marca) -> Result<PdfAnnotation, EngineError> {
    let a = match m {
        Marca::Resaltado { quads, color, opacidad: o, .. }
        | Marca::Subrayado { quads, color, opacidad: o, .. }
        | Marca::Tachado { quads, color, opacidad: o, .. } => {
            let qs: Vec<Quad> = quads.iter().map(cuadrilatero).collect();
            let mut a = match m {
                Marca::Resaltado { .. } => pagina.add_highlight_annotation(qs),
                Marca::Subrayado { .. } => pagina.add_underline_annotation(qs),
                _ => pagina.add_strikeout_annotation(qs),
            }
            .map_err(invalida)?;
            a.set_color(rgb(*color))?;
            a.set_opacity(opacidad(*o))?;
            a
        }
        Marca::Rectangulo { rect, color, grosor: g, opacidad: o, .. } => {
            let r = Rect { x0: rect.x0.min(rect.x1), y0: rect.y0.min(rect.y1), x1: rect.x0.max(rect.x1), y1: rect.y0.max(rect.y1) };
            let mut a = pagina.add_rect_annotation(r).map_err(invalida)?;
            a.set_color(rgb(*color))?;
            a.set_border_width(grosor(*g))?;
            a.set_opacity(opacidad(*o))?;
            a
        }
        Marca::Linea { a: desde, b: hasta, flecha, color, grosor: g, opacidad: o, .. } => {
            let mut a = pagina.add_line_annotation(punto(*desde), punto(*hasta)).map_err(invalida)?;
            if *flecha {
                a.set_line_ending_styles(LineEndingStyle::None, LineEndingStyle::ClosedArrow)?;
                a.set_interior_color(rgb(*color))?;
            }
            a.set_color(rgb(*color))?;
            a.set_border_width(grosor(*g))?;
            a.set_opacity(opacidad(*o))?;
            a
        }
        Marca::Trazo { trazos, color, grosor: g, opacidad: o, .. } => {
            let trazos: Vec<Vec<Point>> = trazos.iter().map(|t| t.iter().copied().map(punto).collect()).collect();
            let mut a = pagina.add_ink_annotation(trazos).map_err(invalida)?;
            a.set_color(rgb(*color))?;
            a.set_border_width(grosor(*g))?;
            a.set_opacity(opacidad(*o))?;
            a
        }
        Marca::Nota { x, y, texto, color, .. } => {
            let r = Rect { x0: *x, y0: *y, x1: x + LADO_NOTA, y1: y + LADO_NOTA };
            let mut a = pagina.add_text_annotation(r, texto).map_err(invalida)?;
            a.set_color(rgb(*color))?;
            a
        }
    };
    Ok(a)
}
