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

/// El .docx que escribe MuPDF no abre en LibreOffice 26.8 («source file could not be loaded»): el ZIP trae
/// descriptores de datos en las cabeceras locales que el directorio central no declara. Además `w:sz` lleva
/// decimales (`48.000000`, el esquema pide enteros) y hay `<w:br/>` dentro de `<w:t>`. Se rehace el ZIP y se corrige.
#[test]
fn word_es_un_ooxml_bien_formado() {
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("salida.docx");
    let contenido = "BT /F1 18 Tf 72 700 Td (Titulo uno) Tj /F1 11 Tf 0 -14 Td (Linea dos del parrafo) Tj 0 -14 Td (Linea tres) Tj ET";
    a_word(&fuente(pdf_una_pagina(contenido, "", "", &[])), &destino, &mut sin_avance()).unwrap();
    let bytes = std::fs::read(&destino).unwrap();
    // Cabeceras locales sin el bit 3 (descriptor de datos) y sin comentario del archivo.
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]) & 8, 0, "la cabecera local declara un descriptor de datos");
    let info = std::process::Command::new("zipinfo").args(["-v", destino.to_str().unwrap()]).output().unwrap();
    let info = String::from_utf8_lossy(&info.stdout).into_owned();
    assert!(!info.contains("extra 16 bytes") && !info.contains("zipfile comment is"), "{info}");
    let t = std::process::Command::new("unzip").args(["-t", destino.to_str().unwrap()]).output().unwrap();
    assert!(t.status.success(), "{}", String::from_utf8_lossy(&t.stdout));
    let xml = std::process::Command::new("unzip").args(["-p", destino.to_str().unwrap(), "word/document.xml"]).output().unwrap();
    let xml = String::from_utf8_lossy(&xml.stdout).into_owned();
    assert!(xml.contains("Linea dos del parrafo") && xml.contains("Linea tres"), "{xml}");
    assert!(!xml.contains(".000000\""), "tamaño con decimales: {xml}");
    // Ningún <w:br/> dentro de un <w:t>…</w:t>.
    let mut resto = xml.as_str();
    while let Some(i) = resto.find("<w:t>").or_else(|| resto.find("<w:t ")) {
        let tras = &resto[i..];
        let fin = tras.find("</w:t>").expect("w:t sin cerrar");
        assert!(!tras[..fin].contains("<w:br"), "salto dentro de w:t: {}", &tras[..fin]);
        resto = &tras[fin..];
    }
}

/// MuPDF escribe las imágenes como muestras en bruto (`word/media/imageN.flate` o `.raw`, no son un formato de imagen)
/// y dibujos sin tamaño (inválidos: Word se queja del archivo). Se quitan; el texto queda.
#[test]
fn word_no_lleva_imagenes_en_bruto_ni_dibujos_rotos() {
    let dir = tempfile::tempdir().unwrap();
    let destino = dir.path().join("con-imagen.docx");
    let contenido = "BT /F1 14 Tf 72 700 Td (Texto antes) Tj ET q 200 0 0 200 72 400 cm /Im1 Do Q";
    let pdf = pdf_una_pagina_recursos(contenido, "/Font << /F1 3 0 R >> /XObject << /Im1 6 0 R >>", "", &[IMAGEN_NEGRA]);
    a_word(&fuente(pdf), &destino, &mut sin_avance()).unwrap();
    let ver = |parte: &str| {
        let o = std::process::Command::new("unzip").args(["-p", destino.to_str().unwrap(), parte]).output().unwrap();
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let lista = std::process::Command::new("unzip").args(["-l", destino.to_str().unwrap()]).output().unwrap();
    let lista = String::from_utf8_lossy(&lista.stdout).into_owned();
    assert!(!lista.contains("word/media/"), "{lista}");
    assert!(!ver("word/document.xml").contains("<w:drawing"), "dibujo sin imagen");
    assert!(!ver("word/_rels/document.xml.rels").contains("/image\""), "relación de imagen colgando");
    assert!(ver("word/document.xml").contains("Texto antes"));
}
