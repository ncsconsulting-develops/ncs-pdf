// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Conversión de un PDF abierto a Word, texto e imágenes.

mod common;

use common::*;
use ncs_pdf_core::{
    a_imagenes, a_texto, a_word, imagenes_a_pdf, nombres_imagenes, Engine, EngineError, Fuente, FormatoImagen, OpcionesImagenes,
    MAX_PIXELES,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn fuente(bytes: Vec<u8>) -> Fuente {
    Fuente { bytes: Arc::new(bytes), contrasena: None }
}

fn sin_avance() -> impl FnMut(u32, u32) -> bool {
    |_, _| true
}

fn opciones(carpeta: &Path, formato: FormatoImagen, ppp: u32, paginas: &[u32]) -> OpcionesImagenes {
    OpcionesImagenes { formato, ppp, paginas: paginas.to_vec(), carpeta: carpeta.to_path_buf(), base: "hoja".into() }
}

fn nombres_en(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// Tamaño de un PNG leyendo el IHDR.
fn tam_png(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    (u32::from_be_bytes(bytes[16..20].try_into().unwrap()), u32::from_be_bytes(bytes[20..24].try_into().unwrap()))
}

/// Tamaño de un JPG buscando el marcador SOF0/SOF2.
fn tam_jpg(b: &[u8]) -> (u32, u32) {
    let mut i = 2;
    while i + 9 < b.len() {
        assert_eq!(b[i], 0xFF);
        let m = b[i + 1];
        let largo = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if m == 0xC0 || m == 0xC2 {
            return (u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32, u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32);
        }
        i += 2 + largo;
    }
    panic!("sin SOF");
}

fn con_p(permisos: mupdf::pdf::Permission) -> Vec<u8> {
    use mupdf::pdf::{Encryption, PdfDocument, PdfWriteOptions};
    let doc = PdfDocument::from_bytes(&pdf_con_texto(&["Contrato de prueba"])).unwrap();
    let mut o = PdfWriteOptions::default();
    o.set_encryption(Encryption::Aes256).set_owner_password("propietario").set_permissions(permisos);
    let mut salida = Vec::new();
    doc.write_to_with_options(&mut salida, o).unwrap();
    salida
}

#[test]
fn word_tiene_el_texto() {
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("salida.docx");
    a_word(&fuente(pdf_con_texto(&["Contrato de prueba", "Segunda página"])), &destino, &mut sin_avance()).unwrap();
    let xml = std::process::Command::new("unzip").args(["-p", destino.to_str().unwrap(), "word/document.xml"]).output().unwrap();
    assert!(xml.status.success(), "el .docx no es un ZIP válido");
    let xml = String::from_utf8_lossy(&xml.stdout).into_owned();
    assert!(xml.contains("Contrato de prueba"), "{xml}");
    // MuPDF escribe los acentos como referencias numéricas (&#xe1;).
    assert!(xml.replace("&#xe1;", "á").contains("Segunda página"), "{xml}");
    assert_eq!(nombres_en(dir.path()), vec!["salida.docx"], "no debe quedar el temporal");
}

#[test]
fn texto_por_paginas() {
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("salida.txt");
    let n = a_texto(&fuente(pdf_con_texto(&["Contrato de prueba", "Segunda página ñandú"])), &destino, &mut sin_avance()).unwrap();
    assert!(n > 0);
    let t = String::from_utf8(std::fs::read(&destino).unwrap()).unwrap();
    assert!(t.contains("Contrato de prueba") && t.contains("Segunda página") && t.contains("ñandú"), "{t:?}");
    let trozos: Vec<&str> = t.split('\u{000C}').collect();
    assert_eq!(trozos.len(), 2, "{t:?}");
    assert!(trozos[0].contains("Contrato") && trozos[1].contains("Segunda"));
}

#[test]
fn texto_vacio_devuelve_cero() {
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("vacio.txt");
    let pdf = pdf_una_pagina("0 0 100 100 re f", "", "", &[]);
    assert_eq!(a_texto(&fuente(pdf), &destino, &mut sin_avance()), Ok(0));
    assert!(destino.exists());
}

#[test]
fn imagenes_png_y_jpg() {
    let pdf = pdf_con_texto(&["uno", "dos", "tres"]);
    let dir = tempfile::tempdir().unwrap();
    let r = a_imagenes(&fuente(pdf.clone()), &opciones(dir.path(), FormatoImagen::Png, 144, &[0, 2]), &mut sin_avance()).unwrap();
    assert_eq!(r, vec![dir.path().join("hoja-1.png"), dir.path().join("hoja-3.png")]);
    assert_eq!(nombres_en(dir.path()), vec!["hoja-1.png", "hoja-3.png"]);
    let (w, h) = tam_png(&std::fs::read(&r[0]).unwrap());
    assert!((w as i32 - 1191).abs() <= 1 && (h as i32 - 1684).abs() <= 1, "{w}x{h}");

    let dir = tempfile::tempdir().unwrap();
    let r = a_imagenes(&fuente(pdf), &opciones(dir.path(), FormatoImagen::Jpg, 144, &[0, 2]), &mut sin_avance()).unwrap();
    assert_eq!(nombres_en(dir.path()), vec!["hoja-1.jpg", "hoja-3.jpg"]);
    let b = std::fs::read(&r[1]).unwrap();
    assert_eq!(&b[..3], &[0xFF, 0xD8, 0xFF]);
    let (w, h) = tam_jpg(&b);
    assert!((w as i32 - 1191).abs() <= 1 && (h as i32 - 1684).abs() <= 1, "{w}x{h}");
}

#[test]
fn nombres_con_ceros() {
    assert_eq!(
        nombres_imagenes("contrato", &[0, 9, 11], 12, FormatoImagen::Png),
        vec!["contrato-01.png", "contrato-10.png", "contrato-12.png"]
    );
    assert_eq!(nombres_imagenes("c", &[0, 8], 9, FormatoImagen::Jpg), vec!["c-1.jpg", "c-9.jpg"]);
    assert_eq!(nombres_imagenes("c", &[], 3, FormatoImagen::Png), vec!["c-1.png", "c-2.png", "c-3.png"]);
}

#[test]
fn imagen_enorme_se_achica() {
    let pdf = pdf_una_pagina("0 0 100 100 re f", "/MediaBox [0 0 14400 14400] ", "", &[]);
    let dir = tempfile::tempdir().unwrap();
    let r = a_imagenes(&fuente(pdf), &opciones(dir.path(), FormatoImagen::Png, 600, &[]), &mut sin_avance()).unwrap();
    let (w, h) = tam_png(&std::fs::read(&r[0]).unwrap());
    assert!(w as u64 * h as u64 <= MAX_PIXELES, "{w}x{h}");
    assert!(w > 1000);
}

#[test]
fn ppp_se_acota() {
    let dir = tempfile::tempdir().unwrap();
    let r = a_imagenes(&fuente(pdf_con_texto(&["a"])), &opciones(dir.path(), FormatoImagen::Png, 1, &[]), &mut sin_avance()).unwrap();
    let (w, _) = tam_png(&std::fs::read(&r[0]).unwrap());
    assert!((w as i32 - 298).abs() <= 1, "36 ppp: {w}");
}

#[test]
fn cancelar_no_deja_nada() {
    let pdf = pdf_con_texto(&["uno", "dos", "tres"]);
    // Cancela cuando ya hizo la primera página.
    let mut corta = |hecho: u32, _t: u32| hecho < 1;

    let dir = tempfile::tempdir().unwrap();
    let w = dir.path().join("a.docx");
    assert_eq!(a_word(&fuente(pdf.clone()), &w, &mut corta), Err(EngineError::Cancelado));
    assert!(nombres_en(dir.path()).is_empty(), "{:?}", nombres_en(dir.path()));

    let t = dir.path().join("a.txt");
    assert_eq!(a_texto(&fuente(pdf.clone()), &t, &mut corta), Err(EngineError::Cancelado));
    assert!(nombres_en(dir.path()).is_empty());

    for f in [FormatoImagen::Png, FormatoImagen::Jpg] {
        let r = a_imagenes(&fuente(pdf.clone()), &opciones(dir.path(), f, 72, &[]), &mut corta);
        assert_eq!(r, Err(EngineError::Cancelado));
        assert!(nombres_en(dir.path()).is_empty(), "{:?}", nombres_en(dir.path()));
    }
}

#[test]
fn cifrado_se_convierte() {
    let pdf = pdf_cifrado("Contrato de prueba", "secreta");
    let dir = tempfile::tempdir().unwrap();
    let buena = Fuente { bytes: Arc::new(pdf.clone()), contrasena: Some("secreta".into()) };
    a_word(&buena, &dir.path().join("a.docx"), &mut sin_avance()).unwrap();
    assert!(a_texto(&buena, &dir.path().join("a.txt"), &mut sin_avance()).unwrap() > 0);
    for c in [Some("otra".to_string()), None] {
        let mala = Fuente { bytes: Arc::new(pdf.clone()), contrasena: c };
        assert_eq!(a_word(&mala, &dir.path().join("b.docx"), &mut sin_avance()), Err(EngineError::Locked));
        assert_eq!(a_texto(&mala, &dir.path().join("b.txt"), &mut sin_avance()), Err(EngineError::Locked));
        assert_eq!(
            a_imagenes(&mala, &opciones(dir.path(), FormatoImagen::Png, 72, &[]), &mut sin_avance()),
            Err(EngineError::Locked)
        );
    }
    assert!(!dir.path().join("b.docx").exists() && !dir.path().join("b.txt").exists());
}

#[test]
fn sin_permiso_de_copiar() {
    use mupdf::pdf::Permission;
    let f = fuente(con_p(Permission::PRINT | Permission::ANNOTATE));
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(a_word(&f, &dir.path().join("a.docx"), &mut sin_avance()), Err(EngineError::Restringido));
    assert_eq!(a_texto(&f, &dir.path().join("a.txt"), &mut sin_avance()), Err(EngineError::Restringido));
    assert!(nombres_en(dir.path()).is_empty());
    let r = a_imagenes(&f, &opciones(dir.path(), FormatoImagen::Png, 72, &[]), &mut sin_avance()).unwrap();
    assert_eq!(r.len(), 1);
    // Con el permiso de copiar, sí.
    let f = fuente(con_p(Permission::PRINT | Permission::COPY));
    a_word(&f, &dir.path().join("a.docx"), &mut sin_avance()).unwrap();
}

#[test]
fn avance_llega_al_total() {
    let pdf = fuente(pdf_con_texto(&["uno", "dos", "tres"]));
    let dir = tempfile::tempdir().unwrap();
    let mut vistas: Vec<(u32, u32)> = Vec::new();
    let mut av = |h: u32, t: u32| {
        vistas.push((h, t));
        true
    };
    a_texto(&pdf, &dir.path().join("a.txt"), &mut av).unwrap();
    assert_eq!(vistas, vec![(0, 3), (1, 3), (2, 3), (3, 3)]);
    for caso in 0..2 {
        let mut vistas: Vec<(u32, u32)> = Vec::new();
        let mut av = |h: u32, t: u32| {
            vistas.push((h, t));
            true
        };
        if caso == 0 {
            a_word(&pdf, &dir.path().join("a.docx"), &mut av).unwrap();
        } else {
            a_imagenes(&pdf, &opciones(dir.path(), FormatoImagen::Png, 72, &[]), &mut av).unwrap();
        }
        assert_eq!(vistas, vec![(0, 3), (1, 3), (2, 3), (3, 3)], "caso {caso}");
    }
}

#[test]
fn no_toca_el_documento_abierto() {
    let (dir, ruta) = escribir_tmp("a.pdf", &pdf_con_texto(&["Contrato de prueba"]));
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    let f = m.fuente(id).unwrap();
    a_word(&f, &dir.path().join("a.docx"), &mut sin_avance()).unwrap();
    a_texto(&f, &dir.path().join("a.txt"), &mut sin_avance()).unwrap();
    a_imagenes(&f, &opciones(dir.path(), FormatoImagen::Png, 72, &[]), &mut sin_avance()).unwrap();
    assert_eq!(*m.bytes(id).unwrap(), std::fs::read(&ruta).unwrap());
    let _: PathBuf = ruta;
}

#[test]
fn fuente_bloqueada_da_locked() {
    let (_d, ruta) = escribir_tmp("c.pdf", &pdf_cifrado("x", "secreta"));
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    assert!(matches!(m.fuente(id), Err(EngineError::Locked)));
    assert!(m.unlock(id, "secreta").unwrap());
    assert_eq!(m.fuente(id).unwrap().contrasena.as_deref(), Some("secreta"));
}

// ---- Imágenes a PDF ----

fn guardar(dir: &Path, nombre: &str, bytes: &[u8]) -> PathBuf {
    let ruta = dir.join(nombre);
    std::fs::write(&ruta, bytes).unwrap();
    ruta
}

/// Tamaños (ancho, alto) en puntos de las páginas del PDF escrito.
fn tamanos(ruta: &Path) -> Vec<(f32, f32)> {
    let doc = mupdf::pdf::PdfDocument::open(ruta.to_str().unwrap()).unwrap();
    (0..doc.page_count().unwrap())
        .map(|i| {
            let b = doc.load_page(i).unwrap().bounds().unwrap();
            (b.x1 - b.x0, b.y1 - b.y0)
        })
        .collect()
}

/// Pixmap RGB (ancho, alto, muestras) de la página `i`, a escala 1.
fn dibujar(ruta: &Path, i: i32) -> (u32, u32, Vec<u8>) {
    let doc = mupdf::pdf::PdfDocument::open(ruta.to_str().unwrap()).unwrap();
    let pix = doc
        .load_page(i)
        .unwrap()
        .to_pixmap(&mupdf::Matrix::IDENTITY, &mupdf::Colorspace::device_rgb(), false, true)
        .unwrap();
    let (w, h, n) = (pix.width(), pix.height(), pix.n() as usize);
    let mut rgb = Vec::new();
    for y in 0..h as usize {
        for x in 0..w as usize {
            let k = y * pix.stride() as usize + x * n;
            rgb.extend_from_slice(&pix.samples()[k..k + 3]);
        }
    }
    (w, h, rgb)
}

fn es_rojo(img: &(u32, u32, Vec<u8>), x: u32, y: u32) -> bool {
    let i = ((y * img.0 + x) * 3) as usize;
    img.2[i] > 200 && img.2[i + 1] < 90 && img.2[i + 2] < 90
}

#[test]
fn tres_imagenes_tres_paginas() {
    let dir = tempfile::tempdir().unwrap();
    let rutas = vec![
        guardar(dir.path(), "a.png", &png(200, 100)),
        guardar(dir.path(), "b.jpg", &jpg(100, 200)),
        guardar(dir.path(), "c.png", &png(50, 50)),
    ];
    let destino = dir.path().join("salida.pdf");
    let mut vistas = Vec::new();
    let mut av = |h: u32, t: u32| {
        vistas.push((h, t));
        true
    };
    assert_eq!(imagenes_a_pdf(&rutas, &destino, &mut av), Ok(3));
    assert_eq!(vistas, vec![(0, 3), (1, 3), (2, 3), (3, 3)]);
    let t = tamanos(&destino);
    assert_eq!(t.len(), 3);
    assert!(t[0].0 > t[0].1, "la 1.ª apaisada: {t:?}");
    assert!(t[1].1 > t[1].0, "la 2.ª vertical: {t:?}");
    if let Some((ok, txt)) = qpdf_check(&destino) {
        assert!(ok, "{txt}");
    }
    assert_eq!(nombres_en(dir.path()), vec!["a.png", "b.jpg", "c.png", "salida.pdf"]);
}

#[test]
fn tamano_segun_resolucion() {
    let dir = tempfile::tempdir().unwrap();
    let r = guardar(dir.path(), "a.png", &png_con_resolucion(300, 300, Some(300)));
    let destino = dir.path().join("s.pdf");
    imagenes_a_pdf(&[r], &destino, &mut sin_avance()).unwrap();
    let (w, h) = tamanos(&destino)[0];
    assert!((w - 72.0).abs() <= 0.5 && (h - 72.0).abs() <= 0.5, "{w}x{h}");
}

#[test]
fn jpg_con_orientacion_exif_sale_derecho() {
    let dir = tempfile::tempdir().unwrap();
    let r = guardar(dir.path(), "foto.jpg", &jpg_con_orientacion(200, 100, 6));
    let destino = dir.path().join("s.pdf");
    imagenes_a_pdf(&[r], &destino, &mut sin_avance()).unwrap();
    let (w, h) = tamanos(&destino)[0];
    assert!(h > w, "debe quedar vertical: {w}x{h}");
    let img = dibujar(&destino, 0);
    // La izquierda del JPG (roja) queda arriba al girar 90° a la derecha.
    assert!(es_rojo(&img, img.0 / 2, img.1 / 4), "arriba debe ser rojo");
    assert!(!es_rojo(&img, img.0 / 2, img.1 * 3 / 4), "abajo no debe ser rojo");
}

#[test]
fn tiff_de_varias_paginas() {
    let dir = tempfile::tempdir().unwrap();
    let r = guardar(dir.path(), "doc.tif", &tiff_de_dos_paginas());
    let destino = dir.path().join("s.pdf");
    assert_eq!(imagenes_a_pdf(&[r], &destino, &mut sin_avance()), Ok(2));
    assert_eq!(tamanos(&destino).len(), 2);
}

#[test]
fn imagen_gigante_cabe() {
    let dir = tempfile::tempdir().unwrap();
    let r = guardar(dir.path(), "a.png", &png(20000, 100));
    let destino = dir.path().join("s.pdf");
    imagenes_a_pdf(&[r], &destino, &mut sin_avance()).unwrap();
    let (w, h) = tamanos(&destino)[0];
    assert!(w <= 14400.0 + 0.5 && h <= 14400.0, "{w}x{h}");
    assert!((w / h - 200.0).abs() < 2.0, "proporción: {w}x{h}");
}

#[test]
fn no_es_imagen() {
    let dir = tempfile::tempdir().unwrap();
    let r = guardar(dir.path(), "foto.png", b"esto es solo texto, no una imagen");
    let destino = dir.path().join("s.pdf");
    assert_eq!(
        imagenes_a_pdf(&[r], &destino, &mut sin_avance()),
        Err(EngineError::FormatoNoAdmitido("foto.png".into()))
    );
    assert!(nombres_en(dir.path()) == vec!["foto.png"]);
}

#[test]
fn extension_no_manda() {
    let dir = tempfile::tempdir().unwrap();
    let r = guardar(dir.path(), "x.jpg", &png(10, 10));
    let destino = dir.path().join("s.pdf");
    assert_eq!(imagenes_a_pdf(&[r], &destino, &mut sin_avance()), Ok(1));
}

#[test]
fn cancelar_imagenes() {
    let dir = tempfile::tempdir().unwrap();
    let rutas = vec![guardar(dir.path(), "a.png", &png(10, 10)), guardar(dir.path(), "b.png", &png(10, 10))];
    let destino = dir.path().join("s.pdf");
    let mut corta = |hecho: u32, _t: u32| hecho < 1;
    assert_eq!(imagenes_a_pdf(&rutas, &destino, &mut corta), Err(EngineError::Cancelado));
    assert_eq!(nombres_en(dir.path()), vec!["a.png", "b.png"]);
}

#[test]
fn las_ocho_orientaciones_exif() {
    // Dónde queda la mitad que en el JPG era la izquierda (roja): (vertical?, lado del rojo).
    // 1 izquierda, 2 derecha, 3 derecha, 4 izquierda, 5 arriba, 6 arriba, 7 abajo, 8 abajo.
    let dir = tempfile::tempdir().unwrap();
    for (o, vertical, rojo) in [
        (1u16, false, "izq"),
        (2, false, "der"),
        (3, false, "der"),
        (4, false, "izq"),
        (5, true, "arr"),
        (6, true, "arr"),
        (7, true, "aba"),
        (8, true, "aba"),
    ] {
        let r = guardar(dir.path(), "f.jpg", &jpg_con_orientacion(200, 100, o));
        let destino = dir.path().join(format!("s{o}.pdf"));
        imagenes_a_pdf(&[r], &destino, &mut sin_avance()).unwrap();
        let (w, h) = tamanos(&destino)[0];
        assert_eq!(h > w, vertical, "orientación {o}: {w}x{h}");
        let img = dibujar(&destino, 0);
        let (iw, ih) = (img.0, img.1);
        let (izq, der, arr, aba) =
            (es_rojo(&img, iw / 4, ih / 2), es_rojo(&img, iw * 3 / 4, ih / 2), es_rojo(&img, iw / 2, ih / 4), es_rojo(&img, iw / 2, ih * 3 / 4));
        let esperado = match rojo {
            "izq" => (true, false, false, false),
            "der" => (false, true, false, false),
            "arr" => (false, false, true, false),
            _ => (false, false, false, true),
        };
        // En horizontal solo importan izquierda y derecha; en vertical, arriba y abajo.
        let visto = if vertical { (false, false, arr, aba) } else { (izq, der, false, false) };
        assert_eq!(visto, esperado, "orientación {o}");
    }
}

#[test]
fn imagen_corrupta_con_firma_valida() {
    let dir = tempfile::tempdir().unwrap();
    let r = guardar(dir.path(), "rota.png", b"\x89PNG\r\n\x1a\nbasura");
    let destino = dir.path().join("s.pdf");
    assert_eq!(imagenes_a_pdf(&[r], &destino, &mut sin_avance()), Err(EngineError::FormatoNoAdmitido("rota.png".into())));
    assert!(!destino.exists());
}

#[test]
fn exif_danado_no_hace_caer() {
    let dir = tempfile::tempdir().unwrap();
    let base = jpg(40, 20);
    // APP1 con largo 0, APP1 con largo 1 y APP1 que declara más de lo que hay (con la cabecera Exif cortada).
    let casos: [&[u8]; 3] = [&[0xFF, 0xE1, 0, 0], &[0xFF, 0xE1, 0, 1], &[0xFF, 0xE1, 0x7F, 0xFF, b'E', b'x', b'i', b'f', 0, 0, b'M', b'M']];
    for (k, seg) in casos.iter().enumerate() {
        let mut b = base[..2].to_vec();
        b.extend_from_slice(seg);
        b.extend_from_slice(&base[2..]);
        let r = guardar(dir.path(), "d.jpg", &b);
        let destino = dir.path().join(format!("s{k}.pdf"));
        // No debe hacer caer el proceso: o se arma la página (orientación 1) o es un formato no admitido.
        let res = imagenes_a_pdf(&[r], &destino, &mut sin_avance());
        assert!(matches!(res, Ok(1) | Err(EngineError::FormatoNoAdmitido(_))), "caso {k}: {res:?}");
    }
    // El APP1 truncado al final del archivo (sin imagen) tampoco hace caer.
    let mut b = base[..2].to_vec();
    b.extend_from_slice(&[0xFF, 0xE1, 0x7F, 0xFF, b'E', b'x', b'i', b'f', 0, 0, b'M', b'M']);
    let r = guardar(dir.path(), "t.jpg", &b);
    let res = imagenes_a_pdf(&[r], &dir.path().join("t.pdf"), &mut sin_avance());
    assert!(matches!(res, Ok(_) | Err(EngineError::FormatoNoAdmitido(_))), "{res:?}");
}

/// Convierte un PDF real a Word, texto, PNG y JPG como lo hace la app, para revisar a mano:
/// `NCS_ENTRADA=a.pdf NCS_SALIDA=carpeta cargo test -p ncs-pdf-core --test convertir -- --ignored muestras_reales --nocapture`.
#[test]
#[ignore]
fn muestras_reales() {
    let (Ok(entrada), Ok(salida)) = (std::env::var("NCS_ENTRADA"), std::env::var("NCS_SALIDA")) else { return };
    let salida = PathBuf::from(salida);
    std::fs::create_dir_all(&salida).unwrap();
    let f = fuente(std::fs::read(&entrada).unwrap());
    a_word(&f, &salida.join("muestra.docx"), &mut sin_avance()).unwrap();
    let n = a_texto(&f, &salida.join("muestra.txt"), &mut sin_avance()).unwrap();
    println!("texto: {n} caracteres");
    let png = a_imagenes(&f, &opciones(&salida, FormatoImagen::Png, 150, &[]), &mut sin_avance()).unwrap();
    let jpg = a_imagenes(&f, &OpcionesImagenes { base: "foto".into(), ..opciones(&salida, FormatoImagen::Jpg, 150, &[]) }, &mut sin_avance()).unwrap();
    println!("png: {png:?}\njpg: {jpg:?}");
}


// ---- Word: escritor propio ----

/// Una parte del .docx (por `unzip -p`).
fn parte(docx: &Path, nombre: &str) -> String {
    // `unzip` toma los corchetes como comodines.
    let o = std::process::Command::new("unzip").args(["-p", docx.to_str().unwrap(), &nombre.replace('[', "[[]")]).output().unwrap();
    assert!(o.status.success(), "falta {nombre} en el .docx");
    String::from_utf8(o.stdout).unwrap()
}

fn parte_bytes(docx: &Path, nombre: &str) -> Vec<u8> {
    // `unzip` toma los corchetes como comodines.
    let o = std::process::Command::new("unzip").args(["-p", docx.to_str().unwrap(), &nombre.replace('[', "[[]")]).output().unwrap();
    assert!(o.status.success(), "falta {nombre} en el .docx");
    o.stdout
}

/// Texto de los `w:t` (sin escapes), con un espacio por cada `w:tab` y entre párrafos.
fn texto_de_word(xml: &str) -> String {
    let mut sal = String::new();
    let mut resto = xml;
    loop {
        let candidatos = [("<w:t>", 0), ("<w:t ", 0), ("<w:tab/>", 1), ("</w:p>", 2)];
        let Some((i, tipo, largo)) = candidatos.iter().filter_map(|(p, t)| resto.find(p).map(|i| (i, *t, p.len()))).min_by_key(|x| x.0) else {
            break;
        };
        match tipo {
            0 => {
                let ini = i + resto[i..].find('>').unwrap() + 1;
                let fin = ini + resto[ini..].find("</w:t>").expect("w:t sin cerrar");
                sal.push_str(&resto[ini..fin].replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&"));
                resto = &resto[fin..];
            }
            _ => {
                sal.push(' ');
                resto = &resto[i + largo..];
            }
        }
    }
    sal
}

fn palabras(t: &str) -> Vec<String> {
    t.split_whitespace().map(String::from).collect()
}

/// Palabras de `pdftotext` del PDF (None si no está instalado).
fn palabras_poppler(pdf: &[u8]) -> Option<Vec<String>> {
    let (_d, ruta) = escribir_tmp("o.pdf", pdf);
    texto_poppler(&ruta).map(|t| palabras(&t))
}

/// `buscadas` aparecen en `en`, en el mismo orden (puede haber otras en medio).
fn en_orden(buscadas: &[String], en: &[String]) -> Result<(), String> {
    let mut it = en.iter();
    for p in buscadas {
        if !it.any(|q| q == p) {
            return Err(format!("falta «{p}» (o está fuera de orden)\nbuscadas: {buscadas:?}\nen: {en:?}"));
        }
    }
    Ok(())
}

/// Dos hojas A4 con párrafos, una imagen gris en medio de la primera (200 × 150 pt) y una CMYK en la segunda
/// (100 × 80 pt), con texto después de cada una.
fn pdf_con_imagen_en_medio() -> Vec<u8> {
    let p1 = "BT /F1 12 Tf 14 TL 72 780 Td (Primer parrafo con varias palabras de prueba,) Tj T* (que sigue en una segunda linea del mismo bloque.) Tj ET \
              q 200 0 0 150 72 560 cm /Im1 Do Q \
              BT /F1 12 Tf 14 TL 72 500 Td (Despues de la imagen viene otro parrafo) Tj T* (con mas texto que no se debe perder.) Tj ET \
              BT /F1 12 Tf 72 400 Td (Tercer parrafo: Se\\361al de p\\341gina & <etiquetas>.) Tj ET";
    let p2 = "BT /F1 12 Tf 72 780 Td (Segunda hoja, el texto sigue aqui.) Tj ET \
              q 100 0 0 80 72 640 cm /Im2 Do Q \
              BT /F1 12 Tf 72 600 Td (Final del documento despues de otra imagen.) Tj ET";
    pdf_paginas_recursos(&[p1, p2], "/Font << /F1 3 0 R >> /XObject << /Im1 8 0 R /Im2 9 0 R >>", 595.0, 842.0, &[IMAGEN_NEGRA, IMAGEN_CMYK])
}

#[test]
fn word_no_pierde_texto() {
    let pdf = pdf_con_imagen_en_medio();
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("salida.docx");
    a_word(&fuente(pdf.clone()), &destino, &mut sin_avance()).unwrap();
    let docx = palabras(&texto_de_word(&parte(&destino, "word/document.xml")));
    let Some(original) = palabras_poppler(&pdf) else {
        eprintln!("aviso: sin pdftotext, se compara con MuPDF");
        en_orden(&palabras(&texto_mupdf(&pdf)), &docx).unwrap();
        return;
    };
    assert!(original.len() > 40, "{original:?}");
    en_orden(&original, &docx).unwrap();
    assert!(docx.contains(&"Señal".to_string()) && docx.contains(&"<etiquetas>.".to_string()), "{docx:?}");
}

#[test]
fn word_lleva_las_imagenes() {
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("salida.docx");
    a_word(&fuente(pdf_con_imagen_en_medio()), &destino, &mut sin_avance()).unwrap();
    let rels = parte(&destino, "word/_rels/document.xml.rels");
    let xml = parte(&destino, "word/document.xml");
    let tipos = parte(&destino, "[Content_Types].xml");
    assert!(tipos.contains("Extension=\"png\""), "{tipos}");
    // (imagen, ancho y alto en pt en la página)
    for (n, w, h) in [(1, 200.0, 150.0), (2, 100.0, 80.0)] {
        let png = parte_bytes(&destino, &format!("word/media/imagen{n}.png"));
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "imagen{n}");
        // La relación que apunta a la imagen, y el dibujo que la usa con su tamaño.
        let rel = rels.split("<Relationship ").find(|r| r.contains(&format!("Target=\"media/imagen{n}.png\""))).expect("sin relación");
        assert!(rel.contains("/relationships/image\""), "{rel}");
        let id = rel.split("Id=\"").nth(1).unwrap().split('"').next().unwrap();
        let ini = xml.find(&format!("r:embed=\"{id}\"")).expect("sin dibujo");
        let dibujo = &xml[xml[..ini].rfind("<wp:inline").expect("sin wp:inline")..ini];
        let extent = &dibujo[dibujo.find("<wp:extent").unwrap()..];
        let (cx, cy) = (
            extent.split("cx=\"").nth(1).unwrap().split('"').next().unwrap().parse::<f64>().unwrap(),
            extent.split("cy=\"").nth(1).unwrap().split('"').next().unwrap().parse::<f64>().unwrap(),
        );
        assert!((cx / (w * 12700.0) - 1.0).abs() <= 0.01, "imagen{n}: cx {cx}");
        assert!((cy / (h * 12700.0) - 1.0).abs() <= 0.01, "imagen{n}: cy {cy}");
    }
}

#[test]
fn word_estilos() {
    let fuentes = "/F1 3 0 R /F2 6 0 R /F3 7 0 R";
    let contenido = "BT /F2 18 Tf 1 0 0 rg 72 700 Td (Rojo) Tj ET BT /F3 12 Tf 0 g 72 600 Td (Cursiva) Tj ET \
                     BT /F1 11 Tf 72 500 Td (Normal) Tj ET";
    let pdf = pdf_una_pagina_fuentes(
        contenido,
        fuentes,
        "",
        &[
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Italic /Encoding /WinAnsiEncoding >>",
        ],
    );
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("salida.docx");
    a_word(&fuente(pdf), &destino, &mut sin_avance()).unwrap();
    let xml = parte(&destino, "word/document.xml");
    let corrida = |palabra: &str| -> String {
        let i = xml.find(&format!(">{palabra}<")).unwrap_or_else(|| panic!("sin «{palabra}»: {xml}"));
        xml[xml[..i].rfind("<w:r>").unwrap()..i].to_string()
    };
    let rojo = corrida("Rojo");
    assert!(rojo.contains("<w:b/>") && rojo.contains("<w:sz w:val=\"36\"/>") && rojo.contains("<w:color w:val=\"FF0000\"/>"), "{rojo}");
    assert!(!rojo.contains("<w:i/>"), "{rojo}");
    let cursiva = corrida("Cursiva");
    assert!(cursiva.contains("<w:i/>") && !cursiva.contains("<w:b/>"), "{cursiva}");
    let fuente_cursiva = cursiva.split("w:ascii=\"").nth(1).expect("sin w:rFonts").split('"').next().unwrap();
    assert!(fuente_cursiva.contains("Times") && !fuente_cursiva.contains("Italic"), "{cursiva}");
    let normal = corrida("Normal");
    assert!(!normal.contains("<w:color") && !normal.contains("<w:b/>") && normal.contains("<w:sz w:val=\"22\"/>"), "{normal}");
}

#[test]
fn word_saltos_de_pagina() {
    // A4 de verdad (595,28 × 841,89 pt) y el A4 redondeado que usan muchos generadores (595 × 842).
    for (w, h) in [(595.28, 841.89), (595.0, 842.0)] {
        let pdf = pdf_paginas_recursos(
            &["BT /F1 12 Tf 72 700 Td (uno) Tj ET", "BT /F1 12 Tf 72 700 Td (dos) Tj ET", "BT /F1 12 Tf 72 700 Td (tres) Tj ET"],
            "/Font << /F1 3 0 R >>",
            w,
            h,
            &[],
        );
        let dir = tempfile::tempdir().unwrap();
        let destino = dir.path().join("salida.docx");
        a_word(&fuente(pdf), &destino, &mut sin_avance()).unwrap();
        let xml = parte(&destino, "word/document.xml");
        assert_eq!(xml.matches("<w:br w:type=\"page\"/>").count(), 2, "{xml}");
        let pg = &xml[xml.find("<w:pgSz").expect("sin w:pgSz")..];
        let num = |a: &str| -> i64 { pg.split(&format!("{a}=\"")).nth(1).unwrap().split('"').next().unwrap().parse().unwrap() };
        assert!((num("w:w") - 11906).abs() <= 2 && (num("w:h") - 16838).abs() <= 2, "{w}×{h}: {pg}");
        assert!(!pg[..pg.find("/>").unwrap()].contains("landscape"));
        assert!(xml.contains("w:left=\"720\"") && xml.contains("w:top=\"720\""), "márgenes");
    }
    // Apaisada.
    let pdf = pdf_paginas_recursos(&["BT /F1 12 Tf 72 300 Td (ancha) Tj ET"], "/Font << /F1 3 0 R >>", 842.0, 595.0, &[]);
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("a.docx");
    a_word(&fuente(pdf), &destino, &mut sin_avance()).unwrap();
    let xml = parte(&destino, "word/document.xml");
    assert!(xml.contains("w:orient=\"landscape\""), "{xml}");
    assert_eq!(xml.matches("w:type=\"page\"").count(), 0);
}

/// ZIP coherente (sin descriptor de datos, cabeceras locales iguales al directorio central) y XML bien formado.
#[test]
fn word_es_un_ooxml_bien_formado() {
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("salida.docx");
    a_word(&fuente(pdf_con_imagen_en_medio()), &destino, &mut sin_avance()).unwrap();
    let bytes = std::fs::read(&destino).unwrap();
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    // Todas las cabeceras locales, sin el bit 3.
    let mut i = 0;
    let mut locales = 0;
    while i + 30 <= bytes.len() && &bytes[i..i + 4] == b"PK\x03\x04" {
        assert_eq!(u16::from_le_bytes([bytes[i + 6], bytes[i + 7]]) & 8, 0, "descriptor de datos");
        let comp = u32::from_le_bytes(bytes[i + 18..i + 22].try_into().unwrap()) as usize;
        let n = u16::from_le_bytes([bytes[i + 26], bytes[i + 27]]) as usize;
        let e = u16::from_le_bytes([bytes[i + 28], bytes[i + 29]]) as usize;
        i += 30 + n + e + comp;
        locales += 1;
    }
    assert_eq!(&bytes[i..i + 4], b"PK\x01\x02", "tras las entradas debe venir el directorio central");
    let t = std::process::Command::new("unzip").args(["-t", destino.to_str().unwrap()]).output().unwrap();
    assert!(t.status.success(), "{}", String::from_utf8_lossy(&t.stdout));
    let lista = std::process::Command::new("zipinfo").args(["-1", destino.to_str().unwrap()]).output().unwrap();
    let lista: Vec<String> = String::from_utf8_lossy(&lista.stdout).lines().map(String::from).collect();
    assert_eq!(lista.len(), locales);
    for p in ["[Content_Types].xml", "_rels/.rels", "word/document.xml", "word/_rels/document.xml.rels", "docProps/core.xml"] {
        assert!(lista.iter().any(|l| l == p), "falta {p}: {lista:?}");
    }
    // XML bien formado (xmllint viene con macOS).
    if Path::new("/usr/bin/xmllint").exists() {
        for p in lista.iter().filter(|p| p.ends_with(".xml") || p.ends_with(".rels")) {
            let ruta = dir.path().join("parte.xml");
            std::fs::write(&ruta, parte_bytes(&destino, p)).unwrap();
            let o = std::process::Command::new("/usr/bin/xmllint").args(["--noout", ruta.to_str().unwrap()]).output().unwrap();
            assert!(o.status.success(), "{p}: {}", String::from_utf8_lossy(&o.stderr));
        }
    } else {
        eprintln!("aviso: sin xmllint, no se revisa el XML");
    }
}

#[test]
fn word_titulo_y_texto_raro() {
    // Título del PDF en docProps/core.xml; caracteres de control fuera del XML; tabulación como w:tab.
    use mupdf::pdf::PdfDocument;
    let base = pdf_una_pagina("BT /F1 12 Tf 72 700 Td (a\\tb \\001c & d) Tj ET", "", "", &[]);
    let mut doc = PdfDocument::from_bytes(&base).unwrap();
    let mut info = doc.new_dict().unwrap();
    info.dict_put("Title", doc.new_string("Informe <anual> & \"final\"").unwrap()).unwrap();
    let info = doc.add_object(&info).unwrap();
    doc.trailer().unwrap().dict_put("Info", info).unwrap();
    let mut pdf = Vec::new();
    doc.write_to(&mut pdf).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("t.docx");
    a_word(&fuente(pdf), &destino, &mut sin_avance()).unwrap();
    let core = parte(&destino, "docProps/core.xml");
    assert!(core.contains("<dc:title>Informe &lt;anual&gt; &amp; \"final\"</dc:title>") || core.contains("<dc:title>Informe &lt;anual&gt; &amp; &quot;final&quot;</dc:title>"), "{core}");
    let xml = parte(&destino, "word/document.xml");
    assert!(!xml.contains('\u{1}'), "carácter de control en el XML");
    assert!(xml.contains("&amp;"), "{xml}");
}

/// LibreOffice abre el .docx y su PDF tiene todas las palabras del original.
#[test]
fn word_abre_en_libreoffice() {
    let soffice = Path::new("/Applications/LibreOffice.app/Contents/MacOS/soffice");
    if !soffice.exists() {
        eprintln!("aviso: sin /Applications/LibreOffice.app, se salta word_abre_en_libreoffice");
        return;
    }
    let pdf = pdf_con_imagen_en_medio();
    let dir = tempfile::tempdir().unwrap();
    let docx = dir.path().join("salida.docx");
    a_word(&fuente(pdf.clone()), &docx, &mut sin_avance()).unwrap();
    let perfil = dir.path().join("perfil");
    let mut hijo = std::process::Command::new(soffice)
        .arg(format!("-env:UserInstallation=file://{}", perfil.display()))
        .args(["--headless", "--norestore", "--convert-to", "pdf", "--outdir"])
        .arg(dir.path())
        .arg(&docx)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let limite = std::time::Instant::now() + std::time::Duration::from_secs(180);
    loop {
        if hijo.try_wait().unwrap().is_some() {
            break;
        }
        if std::time::Instant::now() > limite {
            let _ = hijo.kill();
            let _ = hijo.wait();
            panic!("LibreOffice no terminó en 180 s");
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let salida = dir.path().join("salida.pdf");
    assert!(salida.exists(), "LibreOffice no abrió el .docx");
    let (Some(original), Some(convertido)) = (palabras_poppler(&pdf), texto_poppler(&salida)) else {
        eprintln!("aviso: sin pdftotext");
        return;
    };
    let convertido = palabras(&convertido);
    for p in &original {
        assert!(convertido.contains(p), "falta «{p}» en el PDF de LibreOffice: {convertido:?}");
    }
}

/// Extensiones (`(cx, cy)` en EMU) de los dibujos que usan `word/media/<nombre>`.
fn extension_de(xml: &str, rels: &str, nombre: &str) -> (f64, f64) {
    let rel = rels.split("<Relationship ").find(|r| r.contains(&format!("Target=\"media/{nombre}\""))).expect("sin relación");
    let id = rel.split("Id=\"").nth(1).unwrap().split('"').next().unwrap();
    let ini = xml.find(&format!("r:embed=\"{id}\"")).expect("sin dibujo");
    let dibujo = &xml[xml[..ini].rfind("<wp:inline").unwrap()..ini];
    let ext = &dibujo[dibujo.find("<wp:extent").unwrap()..];
    let num = |a: &str| ext.split(&format!("{a}=\"")).nth(1).unwrap().split('"').next().unwrap().parse::<f64>().unwrap();
    (num("cx"), num("cy"))
}

/// Un escaneo: 20 hojas, cada una con una imagen de 2480 × 3508 px (A4 a 300 ppp) puesta a 400 × 566 pt, y un logo
/// chico (2 × 2 px a 50 × 50 pt). Las grandes se reducen a 200 ppp y van en JPG; el logo queda en PNG.
#[test]
fn word_escaneo_no_explota() {
    let (w, h) = (2480u32, 3508u32);
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            // Papel claro con «renglones» oscuros y un degradé: algo que se parezca a un escaneo.
            let tinta = (y / 12) % 4 == 0 && (x / 7) % 5 != 0;
            let v = if tinta { 40 } else { 235 - (x * 20 / w) as u8 };
            rgb.extend_from_slice(&[v, v, v.saturating_add(10)]);
        }
    }
    let mut jpg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpg, 80).encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).unwrap();
    drop(rgb);
    let hex: String = jpg.iter().map(|b| format!("{b:02x}")).collect::<String>() + ">";
    let escaneo = format!(
        "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter [/ASCIIHexDecode /DCTDecode] /Length {} >>\nstream\n{hex}\nendstream",
        hex.len()
    );
    let paginas = 20;
    let contenidos: Vec<String> = (0..paginas)
        .map(|i| format!("q 400 0 0 566 97 138 cm /Im1 Do Q q 50 0 0 50 72 760 cm /Im2 Do Q BT /F1 12 Tf 72 100 Td (Hoja {}) Tj ET", i + 1))
        .collect();
    let refs: Vec<&str> = contenidos.iter().map(String::as_str).collect();
    let primero = 4 + 2 * paginas;
    let pdf = pdf_paginas_recursos(
        &refs,
        &format!("/Font << /F1 3 0 R >> /XObject << /Im1 {primero} 0 R /Im2 {} 0 R >>", primero + 1),
        595.0,
        842.0,
        &[&escaneo, IMAGEN_NEGRA],
    );
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("escaneo.docx");
    let t = std::time::Instant::now();
    a_word(&fuente(pdf), &destino, &mut sin_avance()).unwrap();
    let tam = std::fs::metadata(&destino).unwrap().len();
    eprintln!("escaneo de {paginas} hojas → Word de {tam} bytes en {:?}", t.elapsed());
    assert!(tam < 20 * 1024 * 1024, "el .docx pesa {tam} bytes");
    let lista = std::process::Command::new("zipinfo").args(["-1", destino.to_str().unwrap()]).output().unwrap();
    let lista = String::from_utf8_lossy(&lista.stdout).into_owned();
    let media: Vec<&str> = lista.lines().filter(|l| l.starts_with("word/media/")).collect();
    assert_eq!(media.len(), 2 * paginas, "{lista}");
    let xml = parte(&destino, "word/document.xml");
    let rels = parte(&destino, "word/_rels/document.xml.rels");
    assert!(parte(&destino, "[Content_Types].xml").contains("Extension=\"jpg\" ContentType=\"image/jpeg\""));
    let (mut jpgs, mut pngs) = (0, 0);
    for m in &media {
        let nombre = m.trim_start_matches("word/media/");
        let datos = parte_bytes(&destino, m);
        let (cx, cy) = extension_de(&xml, &rels, nombre);
        if nombre.ends_with(".jpg") {
            jpgs += 1;
            assert_eq!(&datos[..3], &[0xFF, 0xD8, 0xFF]);
            let (pw, ph) = tam_jpg(&datos);
            // 200 ppp a 400 × 566 pt: 1112 × 1573 px.
            assert!((pw as i32 - 1112).abs() <= 1 && (ph as i32 - 1573).abs() <= 1, "{pw}×{ph}");
            assert!((cx / (400.0 * 12700.0) - 1.0).abs() <= 0.01 && (cy / (566.0 * 12700.0) - 1.0).abs() <= 0.01, "{cx}×{cy}");
        } else {
            pngs += 1;
            assert!(nombre.ends_with(".png"));
            assert_eq!(&datos[..8], b"\x89PNG\r\n\x1a\n");
            assert!((cx / (50.0 * 12700.0) - 1.0).abs() <= 0.01 && (cy / (50.0 * 12700.0) - 1.0).abs() <= 0.01, "{cx}×{cy}");
        }
    }
    assert_eq!((jpgs, pngs), (paginas, paginas));
}

/// Una firma escaneada como máscara de esténcil (`/ImageMask`, 1 bit, sin espacio de color) entre dos párrafos, puesta
/// a 150 × 60 pt y pintada en azul: tiene que llegar al Word (en línea, con su tamaño), con el trazo oscuro sobre
/// blanco.
#[test]
fn word_lleva_las_mascaras_de_imagen() {
    // 16 × 8 px, 2 bytes por fila: las 4 filas de arriba pintadas (bit 0 = se pinta), las de abajo no.
    let firma = "<< /Type /XObject /Subtype /Image /Width 16 /Height 8 /ImageMask true /BitsPerComponent 1 \
                 /Filter /ASCIIHexDecode /Length 33 >>\nstream\n0000000000000000FFFFFFFFFFFFFFFF>\nendstream";
    let contenido = "BT /F1 12 Tf 72 760 Td (Antes de la firma.) Tj ET \
                     0 0 1 rg q 150 0 0 60 72 600 cm /Im1 Do Q 0 g \
                     BT /F1 12 Tf 72 500 Td (Despues de la firma.) Tj ET";
    let pdf = pdf_paginas_recursos(&[contenido], "/Font << /F1 3 0 R >> /XObject << /Im1 6 0 R >>", 595.0, 842.0, &[firma]);
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("firma.docx");
    a_word(&fuente(pdf), &destino, &mut sin_avance()).unwrap();
    let xml = parte(&destino, "word/document.xml");
    let rels = parte(&destino, "word/_rels/document.xml.rels");
    let png = parte_bytes(&destino, "word/media/imagen1.png");
    assert_eq!(tam_png(&png), (16, 8));
    let (cx, cy) = extension_de(&xml, &rels, "imagen1.png");
    assert!((cx / (150.0 * 12700.0) - 1.0).abs() <= 0.01 && (cy / (60.0 * 12700.0) - 1.0).abs() <= 0.01, "{cx}×{cy}");
    // En el orden de la página: párrafo, firma, párrafo.
    let (antes, dibujo, despues) = (xml.find("Antes de la firma").unwrap(), xml.find("<wp:inline").unwrap(), xml.find("Despues de la firma").unwrap());
    assert!(antes < dibujo && dibujo < despues);
    // Arriba, trazo oscuro; abajo, papel blanco.
    let mut lector = png::Decoder::new(std::io::Cursor::new(&png)).read_info().unwrap();
    let mut px = vec![0; lector.output_buffer_size().unwrap()];
    let info = lector.next_frame(&mut px).unwrap();
    let paso = info.line_size;
    let n = paso / 16;
    assert!(px[0] < 64, "arriba debe quedar oscuro: {:?}", &px[..paso]);
    assert!(px[7 * paso + 8 * n] > 200, "abajo, blanco: {:?}", &px[7 * paso..]);
}

/// Regresión (prueba de humo, etapa 7): las imágenes PNG se guardaban sin comprimir (1000 × 1000 px → ~3 MB).
#[test]
fn imagenes_a_pdf_comprime() {
    let dir = tempfile::tempdir().unwrap();
    let r = guardar(dir.path(), "grande.png", &png(1000, 1000));
    let destino = dir.path().join("s.pdf");
    imagenes_a_pdf(&[r], &destino, &mut sin_avance()).unwrap();
    let largo = std::fs::metadata(&destino).unwrap().len();
    assert!(largo < 200 * 1024, "{largo} bytes: la imagen va sin comprimir");
    if let Some((ok, txt)) = qpdf_check(&destino) {
        assert!(ok, "{txt}");
    }
}
