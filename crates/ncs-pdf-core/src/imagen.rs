// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Imágenes de firma y timbres: se pasan a PNG RGBA, se reducen si son enormes, se recortan los bordes
//! transparentes y, si se pide, se quita el fondo blanco (firmas escaneadas o fotografiadas).

use crate::{EngineError, ImagenFirma};
use mupdf::{Colorspace, Image, ImageFormat, Pixmap};

/// Tope de píxeles de una imagen a importar (antes de decodificarla): evita quedarse sin memoria.
pub const MAX_PIXELES_ENTRADA: u64 = 50_000_000;
/// Lado mayor máximo de una imagen de firma, en píxeles.
pub const MAX_LADO: u32 = 2000;
/// Desde esta luminancia el píxel es fondo (transparente); entre `CLARO` y `BLANCO`, se aclara de a poco.
const BLANCO: f32 = 235.0;
const CLARO: f32 = 200.0;

/// Imagen RGBA sin premultiplicar.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Rgba {
    pub ancho: u32,
    pub alto: u32,
    pub px: Vec<u8>,
}

pub(crate) fn preparar(bytes: &[u8], quitar_fondo: bool) -> Result<ImagenFirma, EngineError> {
    let img = Image::from_bytes(bytes).map_err(|e| EngineError::Corrupt(format!("imagen: {e}")))?;
    if img.width() as u64 * img.height() as u64 > MAX_PIXELES_ENTRADA {
        return Err(EngineError::ImagenGrande);
    }
    let pix = img.to_pixmap().map_err(|e| EngineError::Corrupt(format!("imagen: {e}")))?;
    let mut rgba = a_rgba(&pix)?;
    rgba = reducir(rgba, MAX_LADO);
    if quitar_fondo {
        quitar_blanco(&mut rgba);
    }
    let rgba = recortar(&rgba).ok_or_else(|| EngineError::Corrupt("la imagen está vacía".into()))?;
    let png = a_png(&rgba)?;
    Ok(ImagenFirma { png, ancho: rgba.ancho, alto: rgba.alto })
}

/// Cualquier pixmap (gris, RGB o CMYK, con o sin alfa premultiplicado) a RGBA sin premultiplicar.
pub(crate) fn a_rgba(pix: &Pixmap) -> Result<Rgba, EngineError> {
    let (w, h) = (pix.width(), pix.height());
    let n = pix.n() as usize;
    let alfa = pix.alpha();
    let color = n - alfa as usize;
    let stride = pix.stride() as usize;
    let s = pix.samples();
    let cmyk = pix.color_space().is_some_and(|c| c.is_cmyk());
    if !matches!(color, 1 | 3 | 4) {
        return Err(EngineError::Corrupt(format!("imagen con {color} canales")));
    }
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h as usize {
        for x in 0..w as usize {
            let p = &s[y * stride + x * n..y * stride + (x + 1) * n];
            let a = if alfa { p[n - 1] } else { 255 };
            let des = |v: u8| if a == 0 { 0 } else { ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8 };
            let (r, g, b) = match color {
                1 => (des(p[0]), des(p[0]), des(p[0])),
                3 => (des(p[0]), des(p[1]), des(p[2])),
                _ if cmyk => {
                    let k = des(p[3]) as u32;
                    let c = |v: u8| 255u32.saturating_sub((des(v) as u32 + k).min(255)) as u8;
                    (c(p[0]), c(p[1]), c(p[2]))
                }
                _ => (des(p[0]), des(p[1]), des(p[2])),
            };
            px.extend_from_slice(&[r, g, b, a]);
        }
    }
    Ok(Rgba { ancho: w, alto: h, px })
}

/// Reduce por promedio de bloques hasta que el lado mayor sea ≤ `max`.
pub(crate) fn reducir(img: Rgba, max: u32) -> Rgba {
    let mayor = img.ancho.max(img.alto);
    if mayor <= max {
        return img;
    }
    let f = mayor.div_ceil(max);
    let (w, h) = ((img.ancho / f).max(1), (img.alto / f).max(1));
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            // Promedio ponderado por alfa (los bordes transparentes no oscurecen el trazo).
            let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for dy in 0..f {
                for dx in 0..f {
                    let (sx, sy) = (x * f + dx, y * f + dy);
                    if sx >= img.ancho || sy >= img.alto {
                        continue;
                    }
                    let i = ((sy * img.ancho + sx) * 4) as usize;
                    let pa = img.px[i + 3] as u64;
                    r += img.px[i] as u64 * pa;
                    g += img.px[i + 1] as u64 * pa;
                    b += img.px[i + 2] as u64 * pa;
                    a += pa;
                    n += 1;
                }
            }
            let c = |v: u64| if a == 0 { 0 } else { (v / a) as u8 };
            px.extend_from_slice(&[c(r), c(g), c(b), (a / n.max(1)) as u8]);
        }
    }
    Rgba { ancho: w, alto: h, px }
}

/// Lo casi blanco pasa a transparente; lo claro, a semitransparente (bordes suaves).
pub(crate) fn quitar_blanco(img: &mut Rgba) {
    for p in img.px.chunks_exact_mut(4) {
        let lum = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
        let factor = if lum >= BLANCO {
            0.0
        } else if lum > CLARO {
            (BLANCO - lum) / (BLANCO - CLARO)
        } else {
            1.0
        };
        p[3] = (p[3] as f32 * factor).round() as u8;
    }
}

/// Recorta los bordes totalmente transparentes. `None` si no queda nada.
pub(crate) fn recortar(img: &Rgba) -> Option<Rgba> {
    let (w, h) = (img.ancho, img.alto);
    let visible = |x: u32, y: u32| img.px[((y * w + x) * 4 + 3) as usize] > 0;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if visible(x, y) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let mut px = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for y in y0..y1 {
        let i = ((y * w + x0) * 4) as usize;
        px.extend_from_slice(&img.px[i..i + ((x1 - x0) * 4) as usize]);
    }
    Some(Rgba { ancho: x1 - x0, alto: y1 - y0, px })
}

/// PNG RGBA (MuPDF trabaja con alfa premultiplicado y lo deshace al escribir).
fn a_png(img: &Rgba) -> Result<Vec<u8>, EngineError> {
    let mut pix = Pixmap::new_with_w_h(&Colorspace::device_rgb(), img.ancho as i32, img.alto as i32, true)?;
    let stride = pix.stride() as usize;
    let s = pix.samples_mut();
    for y in 0..img.alto as usize {
        for x in 0..img.ancho as usize {
            let o = &img.px[(y * img.ancho as usize + x) * 4..][..4];
            let a = o[3] as u32;
            let pre = |v: u8| ((v as u32 * a + 127) / 255) as u8;
            s[y * stride + x * 4..][..4].copy_from_slice(&[pre(o[0]), pre(o[1]), pre(o[2]), o[3]]);
        }
    }
    let mut png = Vec::new();
    pix.write_to(&mut png, ImageFormat::PNG)?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Rgba {
        let mut px = Vec::new();
        for y in 0..h {
            for x in 0..w {
                px.extend_from_slice(&f(x, y));
            }
        }
        Rgba { ancho: w, alto: h, px }
    }

    #[test]
    fn reducir_a_la_mitad() {
        let r = reducir(img(4000, 1000, |_, _| [0, 0, 0, 255]), 2000);
        assert_eq!((r.ancho, r.alto), (2000, 500));
        assert_eq!(&r.px[..4], &[0, 0, 0, 255]);
    }

    #[test]
    fn blanco_transparente_y_bordes_suaves() {
        let mut i = img(3, 1, |x, _| match x {
            0 => [255, 255, 255, 255],
            1 => [218, 218, 218, 255],
            _ => [10, 10, 10, 255],
        });
        quitar_blanco(&mut i);
        assert_eq!(i.px[3], 0);
        assert!(i.px[7] > 50 && i.px[7] < 200, "{}", i.px[7]);
        assert_eq!(i.px[11], 255);
    }

    #[test]
    fn recortar_bordes() {
        let i = img(10, 10, |x, y| if (3..6).contains(&x) && (2..4).contains(&y) { [0, 0, 0, 255] } else { [0, 0, 0, 0] });
        let r = recortar(&i).unwrap();
        assert_eq!((r.ancho, r.alto), (3, 2));
        assert!(recortar(&img(2, 2, |_, _| [0, 0, 0, 0])).is_none());
    }
}
