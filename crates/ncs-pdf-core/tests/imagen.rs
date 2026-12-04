// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

mod common;

use common::*;
use ncs_pdf_core::{Engine, EngineError};

/// Decodifica un PNG a (ancho, alto, RGBA).
fn rgba(png: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut lector = png::Decoder::new(std::io::Cursor::new(png.to_vec())).read_info().unwrap();
    let mut buf = vec![0; lector.output_buffer_size().unwrap()];
    let info = lector.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba, "sale RGBA");
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

#[test]
fn importar_jpg_sin_alfa() {
    let m = Engine::start();
    let r = m.preparar_imagen(jpg_prueba(), false).unwrap();
    let (w, h, px) = rgba(&r.png);
    assert_eq!((w, h), (60, 30));
    assert_eq!((r.ancho, r.alto), (60, 30));
    assert!(px.chunks(4).all(|p| p[3] == 255), "sin quitar fondo, todo opaco");
}

#[test]
fn quitar_fondo_blanco() {
    let m = Engine::start();
    let r = m.preparar_imagen(jpg_prueba(), true).unwrap();
    let (w, h, px) = rgba(&r.png);
    // Queda solo la barra (el JPG suaviza los bordes: ±2 px).
    assert!((38..=44).contains(&w) && (8..=14).contains(&h), "{w}×{h}");
    let centro = ((h / 2 * w + w / 2) * 4) as usize;
    assert_eq!(px[centro + 3], 255);
    assert!(px[centro] < 30);
}

#[test]
fn importar_png_conserva_alfa() {
    let m = Engine::start();
    // 40×20 con un borde transparente de 5 px: se recorta a 30×10 y lo que queda es opaco.
    let r = m.preparar_imagen(png_prueba(40, 20, 5), false).unwrap();
    let (w, h, px) = rgba(&r.png);
    assert_eq!((w, h), (30, 10));
    assert!(px.chunks(4).all(|p| p[3] == 255 && p[0] < 5));
}

#[test]
fn importar_semitransparente_conserva_color() {
    // Un PNG gris medio con alfa 128: el color no debe oscurecerse al ir y volver del alfa premultiplicado.
    let mut datos = Vec::new();
    for _ in 0..16 {
        datos.extend_from_slice(&[200, 100, 50, 128]);
    }
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png_bytes, 4, 4);
        enc.set_color(png::ColorType::Rgba);
        enc.write_header().unwrap().write_image_data(&datos).unwrap();
    }
    let r = Engine::start().preparar_imagen(png_bytes, false).unwrap();
    let (_, _, px) = rgba(&r.png);
    for (a, b) in px[..4].iter().zip([200u8, 100, 50, 128]) {
        assert!((*a as i32 - b as i32).abs() <= 2, "{:?}", &px[..4]);
    }
}

#[test]
fn importar_enorme_se_reduce() {
    let r = Engine::start().preparar_imagen(png_prueba(4000, 1000, 0), false).unwrap();
    assert_eq!((r.ancho, r.alto), (2000, 500));
}

#[test]
fn importar_no_imagen_es_error() {
    let m = Engine::start();
    assert!(matches!(m.preparar_imagen(b"esto no es una imagen".to_vec(), false), Err(EngineError::Corrupt(_))));
    // Una imagen completamente blanca, sin fondo, queda vacía: también es error.
    let mut blanca = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut blanca, 8, 8);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header().unwrap().write_image_data(&[255u8; 8 * 8 * 3]).unwrap();
    }
    assert!(matches!(m.preparar_imagen(blanca, true), Err(EngineError::Corrupt(_))));
}

#[test]
fn imagen_gigante_se_rechaza_antes_de_decodificarla() {
    // 10 000 × 6 000 px (60 MP): más que el tope; se rechaza por sus medidas, sin decodificarla entera.
    let (w, h) = (10_000u32, 6_000u32);
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut bytes, w, h);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::One);
        enc.write_header().unwrap().write_image_data(&vec![0u8; (w as usize / 8) * h as usize]).unwrap();
    }
    assert!(matches!(Engine::start().preparar_imagen(bytes, false), Err(EngineError::ImagenGrande)));
}
