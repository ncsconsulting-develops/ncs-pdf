// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Transformaciones afines 2D (convención de MuPDF: `x' = a·x + c·y + e`, `y' = b·x + d·y + f`).
//!
//! La interfaz trabaja en coordenadas de **vista**: la página como se ve (ya rotada), en puntos, con el
//! origen arriba a la izquierda. `PdfPage::ctm()` lleva del espacio PDF a la vista; su inversa, al revés.

use crate::RectPt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mat {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Mat {
    pub(crate) const fn new(a: f32, b: f32, c: f32, d: f32, e: f32, f: f32) -> Mat {
        Mat { a, b, c, d, e, f }
    }

    /// Primero `self`, después `o`.
    pub(crate) fn mul(&self, o: &Mat) -> Mat {
        Mat {
            a: self.a * o.a + self.b * o.c,
            b: self.a * o.b + self.b * o.d,
            c: self.c * o.a + self.d * o.c,
            d: self.c * o.b + self.d * o.d,
            e: self.e * o.a + self.f * o.c + o.e,
            f: self.e * o.b + self.f * o.d + o.f,
        }
    }

    pub(crate) fn inv(&self) -> Option<Mat> {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-9 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Mat { a, b, c, d, e: -(self.e * a + self.f * c), f: -(self.e * b + self.f * d) })
    }

    pub(crate) fn punto(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }

    /// Caja envolvente del rectángulo transformado.
    pub(crate) fn rect(&self, r: &RectPt) -> RectPt {
        let ps = [self.punto(r.x0, r.y0), self.punto(r.x1, r.y0), self.punto(r.x0, r.y1), self.punto(r.x1, r.y1)];
        RectPt {
            x0: ps.iter().map(|p| p.0).fold(f32::MAX, f32::min),
            y0: ps.iter().map(|p| p.1).fold(f32::MAX, f32::min),
            x1: ps.iter().map(|p| p.0).fold(f32::MIN, f32::max),
            y1: ps.iter().map(|p| p.1).fold(f32::MIN, f32::max),
        }
    }

    /// Números para un operador `cm` o `Tm` (sin notación científica).
    pub(crate) fn pdf(&self) -> String {
        [self.a, self.b, self.c, self.d, self.e, self.f].iter().map(|v| num(*v)).collect::<Vec<_>>().join(" ")
    }
}

impl From<mupdf::Matrix> for Mat {
    fn from(m: mupdf::Matrix) -> Mat {
        Mat { a: m.a, b: m.b, c: m.c, d: m.d, e: m.e, f: m.f }
    }
}

/// Número para el contenido de un PDF: 4 decimales como máximo, sin ceros de más.
pub(crate) fn num(v: f32) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inversa_y_producto() {
        let m = Mat::new(0.0, 1.0, -1.0, 0.0, 842.0, 0.0); // rotación 90 + traslación
        let i = m.inv().unwrap();
        let (x, y) = m.mul(&i).punto(10.0, 20.0);
        assert!((x - 10.0).abs() < 1e-3 && (y - 20.0).abs() < 1e-3);
        let (x, y) = m.punto(10.0, 20.0);
        assert_eq!((x, y), (822.0, 10.0));
    }

    #[test]
    fn numeros_pdf() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(-0.00001), "0");
        assert_eq!(num(12.34567), "12.3457");
        assert_eq!(num(1e-12), "0");
    }
}
