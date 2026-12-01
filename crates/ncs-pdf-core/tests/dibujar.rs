// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

mod common;

use common::*;
use ncs_pdf_core::{Engine, EngineError};

fn decodificar(png_bytes: &[u8]) -> (u32, u32, Vec<u8>, png::ColorType) {
    let dec = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let mut lector = dec.read_info().unwrap();
    let mut buf = vec![0; lector.output_buffer_size().unwrap()];
    let info = lector.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf, info.color_type)
}

#[test]
fn render_scale_2_gives_double_pixels() {
    let (_d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["hola"]));
    let motor = Engine::start();
    let id = motor.open(&ruta).unwrap().id;
    let p = motor.render(id, 0, 2.0).unwrap();
    assert!((p.width as i64 - 1190).abs() <= 1, "{}", p.width);
    assert!((p.height as i64 - 1684).abs() <= 1, "{}", p.height);
    assert!(p.png.starts_with(b"\x89PNG"));
}

#[test]
fn render_out_of_range() {
    let (_d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["a", "b", "c"]));
    let motor = Engine::start();
    let id = motor.open(&ruta).unwrap().id;
    assert_eq!(motor.render(id, 5, 1.0).unwrap_err(), EngineError::PageOutOfRange { page: 5, count: 3 });
}

#[test]
fn render_locked_is_locked() {
    let (_d, ruta) = escribir_tmp("c.pdf", &pdf_cifrado("x", "k"));
    let motor = Engine::start();
    let id = motor.open(&ruta).unwrap().id;
    assert_eq!(motor.render(id, 0, 1.0).unwrap_err(), EngineError::Locked);
}

#[test]
fn render_has_ink() {
    let (_d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["TEXTO NEGRO GRANDE"]));
    let motor = Engine::start();
    let id = motor.open(&ruta).unwrap().id;
    let p = motor.render(id, 0, 1.0).unwrap();
    let (w, h, px, color) = decodificar(&p.png);
    assert_eq!((w, h), (p.width, p.height));
    assert_eq!(color, png::ColorType::Rgb);
    assert!(px.chunks(3).any(|c| c[0] < 128), "la página salió toda blanca");
}

#[test]
fn render_extreme_scale_is_clamped() {
    let (_d, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["a"]));
    let motor = Engine::start();
    let id = motor.open(&ruta).unwrap().id;
    let p = motor.render(id, 0, 1000.0).unwrap();
    assert!(p.width <= 595 * 8 + 1);
    let p = motor.render(id, 0, 0.0).unwrap();
    assert!(p.width >= 59);
}

#[test]
#[ignore]
fn perf_500_pages_first_page() {
    let textos: Vec<String> = (0..500).map(|i| format!("Página {i}")).collect();
    let refs: Vec<&str> = textos.iter().map(String::as_str).collect();
    let (_d, ruta) = escribir_tmp("grande.pdf", &pdf_con_texto(&refs));
    let motor = Engine::start();
    let t = std::time::Instant::now();
    let id = motor.open(&ruta).unwrap().id;
    motor.render(id, 0, 2.0).unwrap();
    let ms = t.elapsed().as_millis();
    assert!(ms < 1000, "tardó {ms} ms");
}

#[test]
fn render_huge_page_is_pixel_capped() {
    // Página A0 (2384×3370 pt) a escala 8: sin tope serían ~514 megapíxeles.
    let pdf = pdf_con_texto(&["póster"]);
    let pdf = String::from_utf8_lossy(&pdf).replace("/MediaBox [0 0 595 842]", "/MediaBox [0 0 2384 3370]");
    // Reescribir el MediaBox cambia offsets; MuPDF repara el xref.
    let (_d, ruta) = escribir_tmp("a0.pdf", pdf.as_bytes());
    let motor = Engine::start();
    let id = motor.open(&ruta).unwrap().id;
    let p = motor.render(id, 0, 8.0).unwrap();
    assert!((p.width as u64) * (p.height as u64) <= ncs_pdf_core::MAX_PIXELES, "{}×{}", p.width, p.height);
    assert!(p.width > 2000, "no debe achicar de más: {}", p.width);
}
