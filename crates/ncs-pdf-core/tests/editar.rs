// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Aplicar ediciones: cuadros de texto nuevos, bloques reescritos, tapas y marcas; firmas y restricciones.

mod common;

use common::*;
use ncs_pdf_core::{
    Alineacion, BloqueEditado, BloqueTexto, CampoDigital, DocId, Ediciones, Engine, EngineError, Estampa, EstiloTexto, Familia,
    Marca, ModoFirma, RectPt, ResultadoEdicion, Tapa, TextoNuevo,
};
use std::path::{Path, PathBuf};

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> RectPt {
    RectPt { x0, y0, x1, y1 }
}

fn estilo(familia: Familia, tamano: f32) -> EstiloTexto {
    EstiloTexto { familia, negrita: false, cursiva: false, tamano, color: [0, 0, 0], alineacion: Alineacion::Izquierda, interlineado: None }
}

fn abrir(ruta: &Path) -> (Engine, DocId) {
    let m = Engine::start();
    let id = m.open(ruta).unwrap().id;
    (m, id)
}

fn comprobar_qpdf(ruta: &Path) {
    match qpdf_check(ruta) {
        Some((ok, texto)) => assert!(ok, "qpdf --check falló:\n{texto}"),
        None => eprintln!("aviso: qpdf no está instalado; se omite la comprobación estructural"),
    }
}

/// Edita `bytes` y devuelve (carpeta, salida, resultado).
fn editar(bytes: &[u8], ediciones: Ediciones) -> (tempfile::TempDir, PathBuf, Result<ResultadoEdicion, EngineError>) {
    let (d, ruta) = escribir_tmp("doc.pdf", bytes);
    let (m, id) = abrir(&ruta);
    let salida = d.path().join("doc-editado.pdf");
    let r = m.editar(id, ediciones, salida.clone());
    (d, salida, r)
}

/// Los bloques de la página 0 de `bytes`.
fn bloques(bytes: &[u8]) -> Vec<BloqueTexto> {
    let (_d, ruta) = escribir_tmp("leer.pdf", bytes);
    let (m, id) = abrir(&ruta);
    m.bloques_texto(id, 0).unwrap()
}

/// El bloque que empieza con `inicio`.
fn bloque(bs: &[BloqueTexto], inicio: &str) -> BloqueTexto {
    bs.iter().find(|b| b.texto.starts_with(inicio)).unwrap_or_else(|| panic!("sin bloque «{inicio}»: {bs:#?}")).clone()
}

/// Un bloque con texto nuevo, con el estilo leído y la letra original.
fn reescribir(b: &BloqueTexto, texto: &str) -> BloqueEditado {
    BloqueEditado {
        pagina: b.pagina,
        indice: b.indice,
        rect: b.rect,
        texto: texto.into(),
        estilo: EstiloTexto {
            familia: Familia::Original,
            negrita: b.negrita,
            cursiva: b.cursiva,
            tamano: b.tamano,
            color: b.color,
            alineacion: b.alineacion,
            interlineado: Some(b.interlineado),
        },
    }
}

/// Espacios seguidos (y saltos de línea) como un solo espacio.
fn normal(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// El texto extraído (MuPDF y, si está, pdftotext) tiene todo lo `nuevo` y nada de lo `viejo`. Revisa también
/// `qpdf --check`.
fn comprobar_texto(salida: &Path, nuevo: &[&str], viejo: &[&str]) {
    comprobar_qpdf(salida);
    let bytes = std::fs::read(salida).unwrap();
    let mut textos = vec![("MuPDF", normal(&texto_mupdf(&bytes)))];
    match texto_poppler(salida) {
        Some(t) => textos.push(("pdftotext", normal(&t))),
        None => eprintln!("aviso: pdftotext no está instalado; solo se revisa con MuPDF"),
    }
    for (quien, t) in &textos {
        for n in nuevo {
            assert!(t.contains(n), "{quien}: falta «{n}» en «{t}»");
        }
        for v in viejo {
            assert!(!t.contains(v), "{quien}: quedó «{v}» en «{t}»");
        }
    }
}

/// Nada de lo `viejo` queda en el archivo, ni siquiera dentro de un flujo comprimido: se busca en los bytes
/// descomprimidos por qpdf (si no está, se avisa y se omite).
fn sin_rastro(salida: &Path, viejo: &[&str]) {
    match descomprimido(salida) {
        Some(b) => {
            for v in viejo {
                assert_eq!(contar(&b, v.as_bytes()), 0, "«{v}» quedó en el archivo (descomprimido)");
            }
        }
        None => eprintln!("aviso: qpdf no está instalado; se omite la búsqueda en los bytes descomprimidos"),
    }
}

const ESPANOL: &str = "Canción del pingüino y el ñandú: ¿qué tal? ¡Muy bien! — día útil, acción rápida y más";

#[test]
fn cuadro_nuevo_multilinea() {
    let bytes = pdf_una_pagina("BT /F1 12 Tf 72 780 Td (Encabezado) Tj ET", "", "", &[]);
    let caja = rect(100.0, 200.0, 250.0, 260.0);
    let ed = Ediciones {
        textos: vec![TextoNuevo { pagina: 0, rect: caja, texto: ESPANOL.into(), estilo: estilo(Familia::Helvetica, 12.0) }],
        ..Default::default()
    };
    let (_d, salida, r) = editar(&bytes, ed);
    let r = r.unwrap();
    assert_eq!(r.modo, ModoFirma::Contenido);
    assert_eq!((r.sustituidas, r.sin_letra), (0, false));
    let palabras: Vec<&str> = ESPANOL.split(' ').collect();
    let mut nuevo = palabras.clone();
    nuevo.push("Encabezado");
    comprobar_texto(&salida, &nuevo, &[]);
    // Cortado al ancho: varias líneas, todas dentro de la caja, la primera con su línea base a 0,8 × tamaño.
    let b = bloque(&bloques(&std::fs::read(&salida).unwrap()), "Canción");
    assert!(b.lineas.len() >= 3, "{b:#?}");
    for l in &b.lineas {
        assert!(l.rect.x0 >= caja.x0 - 0.5 && l.rect.x1 <= caja.x1 + 0.5, "{l:?}");
    }
    assert!((b.lineas[0].base - (200.0 + 0.8 * 12.0)).abs() < 0.5, "{:?}", b.lineas[0]);
    assert!((b.interlineado - 14.4).abs() < 0.1, "{}", b.interlineado);
    assert_eq!(normal(&b.texto), ESPANOL);
}

#[test]
fn cuadro_noto_incrustada() {
    let bytes = pdf_con_texto(&["Hoja"]);
    let ed = Ediciones {
        textos: vec![TextoNuevo {
            pagina: 0,
            rect: rect(72.0, 300.0, 500.0, 400.0),
            texto: "Noto Serif incrustada: añil y café 日".into(),
            estilo: EstiloTexto { negrita: true, ..estilo(Familia::NotoSerif, 14.0) },
        }],
        ..Default::default()
    };
    let (_d, salida, r) = editar(&bytes, ed);
    let r = r.unwrap();
    // «日» no está en WinAnsi: sale «?» y se avisa.
    assert!(r.sin_letra);
    comprobar_texto(&salida, &["Noto Serif incrustada: añil y café ?"], &["日"]);
    let salida_bytes = std::fs::read(&salida).unwrap();
    assert!(salida_bytes.len() < 150_000, "la letra va recortada: {} bytes", salida_bytes.len());
    // La letra está incrustada (/FontFile2) y se llama NotoSerif.
    let doc = mupdf::pdf::PdfDocument::from_bytes(&salida_bytes).unwrap();
    let fuentes = doc.find_page(0).unwrap().get_dict("Resources").unwrap().unwrap().get_dict("Font").unwrap().unwrap();
    let mut incrustada = false;
    for i in 0..fuentes.dict_len().unwrap() as i32 {
        let f = fuentes.get_dict_val(i).unwrap().unwrap();
        let base = f.get_dict("BaseFont").unwrap().map(|b| String::from_utf8_lossy(&b.as_name().unwrap()).into_owned()).unwrap_or_default();
        if base.contains("NotoSerif") {
            let desc = f.get_dict("FontDescriptor").unwrap().expect("descriptor");
            incrustada = desc.get_dict("FontFile2").unwrap().is_some() || desc.get_dict("FontFile3").unwrap().is_some();
        }
    }
    assert!(incrustada, "Noto Serif incrustada");
    if let Some(t) = pdffonts(&salida) {
        let linea = t.lines().find(|l| l.contains("NotoSerif")).unwrap_or_else(|| panic!("{t}"));
        assert!(linea.contains(" yes "), "incrustada según pdffonts: {linea}");
    }
}

#[test]
fn editar_bloque_estandar_14_reutiliza() {
    let bytes = pdf_una_pagina("BT /F1 12 Tf 72 730 Td (Texto original del bloque) Tj ET", "", "", &[]);
    let b = bloque(&bloques(&bytes), "Texto original");
    assert!(b.disponibles.is_some());
    let ed = Ediciones { bloques: vec![reescribir(&b, "Texto nuevo con eñe y acción")], ..Default::default() };
    let (_d, salida, r) = editar(&bytes, ed);
    let r = r.unwrap();
    assert_eq!((r.sustituidas, r.sin_letra), (0, false));
    comprobar_texto(&salida, &["Texto nuevo con eñe y acción"], &["original"]);
    let salida_bytes = std::fs::read(&salida).unwrap();
    let n = bloque(&bloques(&salida_bytes), "Texto nuevo");
    assert_eq!(n.fuente, "Helvetica");
    assert!((n.tamano - 12.0).abs() < 0.1);
    assert!((n.lineas[0].base - b.lineas[0].base).abs() < 0.1 && (n.rect.x0 - b.rect.x0).abs() < 0.1, "{n:?}");
    // La misma letra (sin agregar otra Helvetica).
    assert_eq!(contar(&salida_bytes, b"/Helvetica"), 1, "una sola Helvetica");
}

#[test]
fn subconjunto_con_todos_reutiliza() {
    let bytes = pdf_fuente_recortada("Hola mundo");
    let b = bloque(&bloques(&bytes), "Hola");
    assert_eq!(normal(&b.texto), "Hola mundo");
    assert_eq!(b.fuente, "NotoSans");
    // El espacio no está en el /ToUnicode, pero se puede escribir (moviendo la posición).
    let d = b.disponibles.clone().expect("reutilizable");
    for c in " Hlamundo".chars() {
        assert!(d.contains(c), "falta «{c}» en «{d}»");
    }
    assert!(!d.contains('z'));
    let ed = Ediciones { bloques: vec![reescribir(&b, "mundo Hola  Hola")], ..Default::default() };
    let (_d, salida, r) = editar(&bytes, ed);
    let r = r.unwrap();
    assert_eq!((r.sustituidas, r.sin_letra), (0, false));
    comprobar_texto(&salida, &["mundo Hola Hola"], &["Hola mundo"]);
    let salida_bytes = std::fs::read(&salida).unwrap();
    let n = bloque(&bloques(&salida_bytes), "mundo");
    assert_eq!(n.fuente, "NotoSans", "{n:?}");
    assert_eq!(contar(&salida_bytes, b"/FontFile2"), 1, "la misma letra, sin otra incrustada");
}

#[test]
fn subconjunto_sin_caracter_sustituye() {
    let bytes = pdf_fuente_recortada("Hola mundo");
    let b = bloque(&bloques(&bytes), "Hola");
    let ed = Ediciones { bloques: vec![reescribir(&b, "Hola mundo feliz")], ..Default::default() };
    let (_d, salida, r) = editar(&bytes, ed);
    let r = r.unwrap();
    assert_eq!((r.sustituidas, r.sin_letra), (1, false));
    comprobar_texto(&salida, &["Hola mundo feliz"], &[]);
    let n = bloque(&bloques(&std::fs::read(&salida).unwrap()), "Hola");
    assert_eq!(n.fuente, "Helvetica", "Noto Sans es sin serifa: la más parecida es Helvetica");
    assert!((n.tamano - 14.0).abs() < 0.1);
}

#[test]
fn editar_bloque_respeta_vecinos() {
    // Tres párrafos con el interlineado justo (12 pt a 12 pt) y uno a la derecha en la misma altura.
    let contenido = "BT /F1 12 Tf 72 730 Td (Parrafo de arriba que queda intacto) Tj ET \
BT /F1 12 Tf 72 700 Td (Parrafo editado primera linea) Tj 0 -12 Td (Parrafo editado segunda linea) Tj ET \
BT /F1 12 Tf 72 664 Td (Parrafo de abajo que queda intacto) Tj ET \
BT /F1 12 Tf 330 700 Td (Vecino derecho intacto) Tj ET";
    let bytes = pdf_una_pagina(contenido, "", "", &[]);
    let bs = bloques(&bytes);
    let b = bloque(&bs, "Parrafo editado");
    assert_eq!(b.lineas.len(), 2, "{bs:#?}");
    assert!(!b.texto.contains("intacto"), "{bs:#?}");
    let ed = Ediciones { bloques: vec![reescribir(&b, "Corto")], ..Default::default() };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(
        &salida,
        &["Parrafo de arriba que queda intacto", "Parrafo de abajo que queda intacto", "Vecino derecho intacto", "Corto"],
        &["editado", "primera", "segunda"],
    );
}

#[test]
fn editar_bloque_conserva_imagen_y_trazos() {
    // Un fondo gris, una imagen negra debajo del final del texto y una raya que cruza la línea a media altura.
    let contenido = "0.8 g 60 680 480 80 re f \
q 100 0 0 40 200 715 cm /Im1 Do Q \
0 G 2 w 60 735 m 520 735 l S \
0 g BT /F1 12 Tf 72 730 Td (Texto sobre la imagen y la raya) Tj ET";
    let bytes = pdf_una_pagina_recursos(contenido, "/Font << /F1 3 0 R >> /XObject << /Im1 6 0 R >>", "", &[IMAGEN_NEGRA]);
    let b = bloque(&bloques(&bytes), "Texto sobre");
    let ed = Ediciones { bloques: vec![reescribir(&b, "Corto")], ..Default::default() };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(&salida, &["Corto"], &["imagen", "raya"]);
    let (m, id) = abrir(&salida);
    let img = pixeles(&m, id, 0);
    // Imagen: x 200..300, vista y 842−755..842−715 = 87..127 (lejos de «Corto», que termina antes de x 110).
    assert!(oscuro(&img, 205, 90, 295, 124) > 0.95, "la imagen sigue entera");
    // La raya (vista y = 107) a la derecha del texto viejo.
    assert!(oscuro(&img, 320, 106, 500, 108) > 0.9, "la raya sigue");
    // El fondo gris sigue (gris 0,8 ≈ 204: no oscuro, pero tampoco blanco).
    let (w, _, px) = &img;
    let i = ((150 * w + 450) * 3) as usize;
    assert!((195..=215).contains(&px[i]), "fondo gris: {}", px[i]);
}

#[test]
fn dos_columnas() {
    // Dos columnas con las mismas líneas base y 20 pt entre ellas.
    let contenido = "BT /F1 11 Tf 72 730 Td (Columna izquierda que se edita) Tj 0 -13 Td (y su segunda linea de texto) Tj 0 -13 Td (y la tercera linea completa) Tj ET \
BT /F1 11 Tf 260 730 Td (Columna derecha sin tocar) Tj 0 -13 Td (segunda de la derecha) Tj 0 -13 Td (tercera de la derecha) Tj ET";
    let bytes = pdf_una_pagina(contenido, "", "", &[]);
    let bs = bloques(&bytes);
    let b = bloque(&bs, "Columna izquierda");
    assert!(b.rect.x1 < 250.0 && !b.texto.contains("derecha"), "{bs:#?}");
    let ed = Ediciones { bloques: vec![reescribir(&b, "Izquierda nueva, más larga que antes para que ocupe varias líneas")], ..Default::default() };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(
        &salida,
        &["Columna derecha sin tocar", "segunda de la derecha", "tercera de la derecha", "Izquierda"],
        &["izquierda que se edita", "su segunda linea", "tercera linea completa"],
    );
    // El texto nuevo se corta al ancho de su columna.
    let n = bloque(&bloques(&std::fs::read(&salida).unwrap()), "Izquierda");
    assert!(n.rect.x1 <= b.rect.x1 + 1.0, "{n:?}");
}

#[test]
fn pagina_girada_90() {
    // /Rotate 90: la vista mide 842 × 595. El texto escrito hacia arriba en el PDF se ve horizontal.
    let contenido = "BT /F1 12 Tf 0 1 -1 0 300 100 Tm (horizontal en la vista) Tj ET";
    let bytes = pdf_una_pagina(contenido, "/Rotate 90 ", "", &[]);
    let b = bloque(&bloques(&bytes), "horizontal");
    let ed = Ediciones {
        textos: vec![TextoNuevo { pagina: 0, rect: rect(100.0, 400.0, 500.0, 450.0), texto: "Texto derecho nuevo".into(), estilo: estilo(Familia::Times, 14.0) }],
        bloques: vec![reescribir(&b, "bloque reescrito derecho")],
        ..Default::default()
    };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(&salida, &["Texto derecho nuevo", "bloque reescrito derecho"], &["horizontal en la vista"]);
    // Los dos se leen como bloques horizontales (derechos como se ven) donde se pidieron.
    let bs = bloques(&std::fs::read(&salida).unwrap());
    let t = bloque(&bs, "Texto derecho");
    assert!((t.rect.x0 - 100.0).abs() < 1.0 && (t.lineas[0].base - (400.0 + 0.8 * 14.0)).abs() < 0.5, "{t:?}");
    let n = bloque(&bs, "bloque reescrito");
    assert!((n.rect.x0 - b.rect.x0).abs() < 1.0 && (n.lineas[0].base - b.lineas[0].base).abs() < 0.5, "{n:?} {b:?}");
}

#[test]
fn cambiar_numero_fecha_nombre() {
    let contenido = "BT /F1 12 Tf 72 730 Td (Monto: $ 1.250.000) Tj ET \
BT /F1 12 Tf 72 690 Td (Fecha: 3 de diciembre de 2026) Tj ET \
BT /F1 12 Tf 72 650 Td (Nombre: Juan Perez) Tj ET";
    let bytes = pdf_una_pagina(contenido, "", "", &[]);
    let bs = bloques(&bytes);
    let ed = Ediciones {
        bloques: vec![
            reescribir(&bloque(&bs, "Monto"), "Monto: $ 2.500.000"),
            reescribir(&bloque(&bs, "Fecha"), "Fecha: 4 de diciembre de 2026"),
            reescribir(&bloque(&bs, "Nombre"), "Nombre: María José Pérez"),
        ],
        ..Default::default()
    };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(
        &salida,
        &["Monto: $ 2.500.000", "Fecha: 4 de diciembre de 2026", "Nombre: María José Pérez"],
        &["1.250.000", "3 de diciembre", "Juan Perez"],
    );
    let salida_bytes = std::fs::read(&salida).unwrap();
    assert_eq!(contar(&salida_bytes, b"1.250.000") + contar(&salida_bytes, b"Juan Perez"), 0, "lo viejo no queda en el archivo");
    sin_rastro(&salida, &["1.250.000", "Juan Perez", "3 de diciembre"]);
    assert!(anotaciones(&salida_bytes).1.is_empty(), "sin anotaciones de redacción");
}

/// Página con un dato, una imagen negra (x 300..400, y PDF 700..760 → vista 82..142) y otro texto.
fn pdf_con_dato_e_imagen() -> Vec<u8> {
    let contenido = "q 100 0 0 60 300 700 cm /Im1 Do Q \
BT /F1 12 Tf 72 730 Td (Dato secreto 12.345.678-9) Tj ET \
BT /F1 12 Tf 72 600 Td (Texto visible) Tj ET";
    pdf_una_pagina_recursos(contenido, "/Font << /F1 3 0 R >> /XObject << /Im1 6 0 R >>", "", &[IMAGEN_NEGRA])
}

/// La página 0 de `bytes` sin el último flujo de contenido (el que agrega la edición), como píxeles.
fn sin_lo_agregado(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let doc = mupdf::pdf::PdfDocument::from_bytes(bytes).unwrap();
    let mut pagina = doc.find_page(0).unwrap();
    let mut c = pagina.get_dict("Contents").unwrap().unwrap();
    assert!(c.is_array().unwrap(), "el contenido agregado va en un flujo aparte");
    c.array_delete(c.len().unwrap() as i32 - 1).unwrap();
    pagina.dict_put("Contents", c).unwrap();
    let mut sin = Vec::new();
    doc.write_to(&mut sin).unwrap();
    let (_d, ruta) = escribir_tmp("sin.pdf", &sin);
    let (m, id) = abrir(&ruta);
    pixeles(&m, id, 0)
}

#[test]
fn tapar_borra_texto_e_imagen() {
    let bytes = pdf_con_dato_e_imagen();
    let ed = Ediciones {
        tapas: vec![
            Tapa { pagina: 0, rect: rect(70.0, 100.0, 260.0, 116.0), color: [0, 0, 0], borrar: true },
            Tapa { pagina: 0, rect: rect(300.0, 80.0, 350.0, 144.0), color: [0, 0, 0], borrar: true },
        ],
        ..Default::default()
    };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(&salida, &["Texto visible"], &["secreto", "12.345.678-9", "Dato"]);
    let salida_bytes = std::fs::read(&salida).unwrap();
    // Tampoco en los bytes del archivo (el flujo original, sin comprimir, ya no está) ni quedan anotaciones de
    // redacción sin aplicar.
    assert_eq!(contar(&salida_bytes, b"secreto"), 0);
    assert!(contar(&bytes, b"secreto") > 0);
    sin_rastro(&salida, &["secreto", "12.345.678-9"]);
    assert!(anotaciones(&salida_bytes).1.is_empty());
    // Se ven las tapas.
    let (m, id) = abrir(&salida);
    let img = pixeles(&m, id, 0);
    assert!(oscuro(&img, 72, 102, 258, 114) > 0.95);
    // Debajo de la tapa, la imagen quedó en blanco (los píxeles se borraron); el resto sigue negro.
    let sin = sin_lo_agregado(&salida_bytes);
    assert!(oscuro(&sin, 305, 90, 345, 135) < 0.05, "píxeles tapados borrados");
    assert!(oscuro(&sin, 355, 90, 395, 135) > 0.95, "el resto de la imagen sigue");
    assert!(oscuro(&sin, 72, 102, 258, 114) < 0.05, "el texto tapado no está");
}

#[test]
fn solo_cubrir_conserva() {
    let bytes = pdf_con_dato_e_imagen();
    let ed = Ediciones {
        tapas: vec![Tapa { pagina: 0, rect: rect(70.0, 100.0, 260.0, 116.0), color: [0, 0, 0], borrar: false }],
        ..Default::default()
    };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    // Solo se cubre: el texto sigue en el archivo (se puede copiar).
    comprobar_texto(&salida, &["Dato secreto 12.345.678-9", "Texto visible"], &[]);
    let (m, id) = abrir(&salida);
    assert!(oscuro(&pixeles(&m, id, 0), 72, 102, 258, 114) > 0.95, "se ve tapado");
    let sin = sin_lo_agregado(&std::fs::read(&salida).unwrap());
    assert!(oscuro(&sin, 305, 90, 395, 135) > 0.95, "la imagen no se tocó");
}

fn todas_las_marcas(pagina: u32) -> Vec<Marca> {
    let q = [72.0, 100.0, 200.0, 100.0, 72.0, 116.0, 200.0, 116.0];
    vec![
        Marca::Resaltado { pagina, quads: vec![q], color: [255, 230, 0], opacidad: 0.4 },
        Marca::Subrayado { pagina, quads: vec![q], color: [0, 0, 255], opacidad: 1.0 },
        Marca::Tachado { pagina, quads: vec![q, [72.0, 120.0, 150.0, 120.0, 72.0, 134.0, 150.0, 134.0]], color: [255, 0, 0], opacidad: 1.0 },
        Marca::Rectangulo { pagina, rect: rect(300.0, 300.0, 400.0, 350.0), color: [255, 0, 0], grosor: 2.0, opacidad: 1.0 },
        Marca::Linea { pagina, a: [100.0, 400.0], b: [300.0, 450.0], flecha: true, color: [0, 128, 0], grosor: 1.5, opacidad: 1.0 },
        Marca::Trazo { pagina, trazos: vec![vec![[100.0, 500.0], [150.0, 520.0], [200.0, 500.0]]], color: [0, 0, 0], grosor: 2.0, opacidad: 0.8 },
        Marca::Nota { pagina, x: 450.0, y: 100.0, texto: "Revisar esta cláusula".into(), color: [255, 200, 0] },
    ]
}

/// (Subtype, diccionario) de cada anotación de la página 0. Con el documento, que tiene que seguir abierto mientras
/// se leen los diccionarios.
fn anotaciones(bytes: &[u8]) -> (mupdf::pdf::PdfDocument, Vec<(String, mupdf::pdf::PdfObject)>) {
    let doc = mupdf::pdf::PdfDocument::from_bytes(bytes).unwrap();
    let pagina = doc.find_page(0).unwrap();
    let Some(annots) = pagina.get_dict("Annots").unwrap() else { return (doc, Vec::new()) };
    let lista = (0..annots.len().unwrap() as i32)
        .map(|i| {
            let a = annots.get_array(i).unwrap().unwrap();
            let t = String::from_utf8_lossy(&a.get_dict("Subtype").unwrap().unwrap().as_name().unwrap()).into_owned();
            (t, a)
        })
        .collect();
    (doc, lista)
}

#[test]
fn marcas_estandar() {
    let bytes = pdf_con_texto(&["Texto para marcar"]);
    let ed = Ediciones { marcas: todas_las_marcas(0), ..Default::default() };
    let (_d, salida, r) = editar(&bytes, ed);
    assert_eq!(r.unwrap().modo, ModoFirma::Contenido);
    comprobar_qpdf(&salida);
    let (_doc, anots) = anotaciones(&std::fs::read(&salida).unwrap());
    let tipos: Vec<&str> = anots.iter().map(|(t, _)| t.as_str()).collect();
    for t in ["Highlight", "Underline", "StrikeOut", "Square", "Line", "Ink", "Text"] {
        assert!(tipos.contains(&t), "falta {t}: {tipos:?}");
    }
    for (t, a) in &anots {
        if t == "Popup" {
            continue;
        }
        let ap = a.get_dict("AP").unwrap().unwrap_or_else(|| panic!("{t} sin /AP"));
        assert!(ap.get_dict("N").unwrap().is_some(), "{t} sin /AP /N");
        if ["Highlight", "Underline", "StrikeOut"].contains(&t.as_str()) {
            let qp = a.get_dict("QuadPoints").unwrap().unwrap_or_else(|| panic!("{t} sin /QuadPoints"));
            assert_eq!(qp.len().unwrap() % 8, 0);
            // Vista y 100 → PDF y 742 (A4 sin girar).
            let ys: Vec<f32> = (0..8).filter(|i| i % 2 == 1).map(|i| qp.get_array(i).unwrap().unwrap().as_float().unwrap()).collect();
            assert!(ys.iter().any(|y| (y - 742.0).abs() < 0.5), "{t}: {ys:?}");
        }
        if t == "Line" {
            let le = a.get_dict("LE").unwrap().expect("/LE");
            assert_eq!(le.get_array(1).unwrap().unwrap().as_name().unwrap(), b"ClosedArrow");
        }
        if t == "Highlight" {
            let ca = a.get_dict("CA").unwrap().expect("/CA").as_float().unwrap();
            assert!((ca - 0.4).abs() < 0.01);
        }
        if t == "Text" {
            assert!(a.get_dict("Contents").unwrap().unwrap().as_string().unwrap().contains("cláusula"));
        }
    }
    // Las marcas no tocan el texto.
    comprobar_texto(&salida, &["Texto para marcar"], &[]);
}

#[test]
fn firmado_bloquea_contenido() {
    let bytes = pdf_con_campos_de_firma("");
    for ed in [
        Ediciones { textos: vec![TextoNuevo { pagina: 0, rect: rect(72.0, 300.0, 300.0, 340.0), texto: "x".into(), estilo: estilo(Familia::Helvetica, 12.0) }], ..Default::default() },
        Ediciones { tapas: vec![Tapa { pagina: 0, rect: rect(70.0, 100.0, 260.0, 130.0), color: [255, 255, 255], borrar: true }], ..Default::default() },
        Ediciones { bloques: vec![reescribir(&bloque(&bloques(&bytes), "Acuerdo"), "Otro")], marcas: todas_las_marcas(0), ..Default::default() },
    ] {
        let (_d, salida, r) = editar(&bytes, ed);
        assert_eq!(r.unwrap_err(), EngineError::Firmado);
        assert!(!salida.exists());
    }
}

#[test]
fn firmado_marcas_incremental() {
    let original = pdf_con_campos_de_firma("");
    let (_d, salida, r) = editar(&original, Ediciones { marcas: todas_las_marcas(0), ..Default::default() });
    assert_eq!(r.unwrap().modo, ModoFirma::Incremental);
    let bytes = std::fs::read(&salida).unwrap();
    assert!(bytes.starts_with(&original), "los bytes firmados quedan intactos");
    comprobar_qpdf(&salida);
    let (_doc, anots) = anotaciones(&bytes);
    assert!(anots.iter().any(|(t, a)| t == "Highlight" && a.get_dict("AP").unwrap().is_some()));
    // Los campos de firma siguen.
    assert_eq!(anots.iter().filter(|(t, _)| t == "Widget").count(), 2);
}

/// PDF certificado (DocMDP con `/P p`), con su campo firmado.
fn pdf_certificado(p: i32) -> Vec<u8> {
    let sig = format!(
        "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached /ByteRange [0 10 20 30] /Contents <3082> \
         /Reference [<< /Type /SigRef /TransformMethod /DocMDP /TransformParams << /Type /TransformParams /P {p} /V /1.2 >> >>] >>"
    );
    pdf_una_pagina(
        "BT /F1 12 Tf 72 720 Td (Certificado) Tj ET",
        "/Annots [6 0 R]",
        "/AcroForm << /Fields [6 0 R] /SigFlags 3 >> /Perms << /DocMDP 7 0 R >> ",
        &["<< /FT /Sig /T (Cert) /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /P 4 0 R /F 132 /V 7 0 R >>", &sig],
    )
}

#[test]
fn docmdp_p1_sin_marcas() {
    for p in [1, 2] {
        let (_d, salida, r) = editar(&pdf_certificado(p), Ediciones { marcas: todas_las_marcas(0), ..Default::default() });
        assert_eq!(r.unwrap_err(), EngineError::Certificado, "P={p}");
        assert!(!salida.exists());
    }
    // P=3 admite anotaciones: en un guardado incremental.
    let original = pdf_certificado(3);
    let (_d, salida, r) = editar(&original, Ediciones { marcas: todas_las_marcas(0), ..Default::default() });
    assert_eq!(r.unwrap().modo, ModoFirma::Incremental);
    assert!(std::fs::read(&salida).unwrap().starts_with(&original));
}

/// PDF con contraseña de propietario y solo los permisos dados.
fn pdf_con_permisos(p: mupdf::pdf::Permission) -> Vec<u8> {
    use mupdf::pdf::{Encryption, PdfDocument, PdfWriteOptions};
    let doc = PdfDocument::from_bytes(&pdf_con_texto(&["restringido"])).unwrap();
    let mut o = PdfWriteOptions::default();
    o.set_encryption(Encryption::Aes256).set_owner_password("propietario").set_permissions(p);
    let mut out = Vec::new();
    doc.write_to_with_options(&mut out, o).unwrap();
    out
}

#[test]
fn restringido_no_edita() {
    use mupdf::pdf::Permission;
    let texto = || Ediciones {
        textos: vec![TextoNuevo { pagina: 0, rect: rect(72.0, 300.0, 300.0, 340.0), texto: "nuevo".into(), estilo: estilo(Familia::Helvetica, 12.0) }],
        ..Default::default()
    };
    let marcas = || Ediciones { marcas: todas_las_marcas(0), ..Default::default() };
    // Deja anotar pero no modificar.
    let anotable = pdf_con_permisos(Permission::PRINT | Permission::ANNOTATE);
    let (_d, salida, r) = editar(&anotable, texto());
    assert_eq!(r.unwrap_err(), EngineError::Restringido);
    assert!(!salida.exists());
    let (_d, salida, r) = editar(&anotable, marcas());
    r.unwrap();
    comprobar_qpdf(&salida);
    assert!(anotaciones(&std::fs::read(&salida).unwrap()).1.iter().any(|(t, _)| t == "Ink"));
    // Solo imprimir: tampoco marcas.
    let (_d, salida, r) = editar(&pdf_con_permisos(Permission::PRINT), marcas());
    assert_eq!(r.unwrap_err(), EngineError::Restringido);
    assert!(!salida.exists());
}

#[test]
fn editado_se_firma_despues() {
    let bytes = pdf_para_firmar();
    let bs = bloques(&bytes);
    let ed = Ediciones {
        textos: vec![TextoNuevo { pagina: 0, rect: rect(72.0, 500.0, 400.0, 540.0), texto: "Anexo: válido por un año".into(), estilo: estilo(Familia::NotoSans, 11.0) }],
        bloques: vec![reescribir(&bloque(&bs, "Contrato de trabajo"), "Contrato de prestación de servicios")],
        tapas: vec![Tapa { pagina: 0, rect: rect(72.0, 700.0, 300.0, 720.0), color: [255, 255, 255], borrar: true }],
        marcas: vec![Marca::Resaltado { pagina: 0, quads: vec![[72.0, 50.0, 300.0, 50.0, 72.0, 66.0, 300.0, 66.0]], color: [255, 230, 0], opacidad: 0.4 }],
    };
    let (d, salida, r) = editar(&bytes, ed);
    assert_eq!(r.unwrap().modo, ModoFirma::Contenido);
    comprobar_texto(&salida, &["Contrato de prestación de servicios", "Anexo: válido por un año"], &["Contrato de trabajo"]);

    // Firma visual sobre la copia editada.
    let (m, id) = abrir(&salida);
    let firmada = d.path().join("doc-editado-firmado.pdf");
    let modo = m
        .estampar(id, vec![png_prueba(200, 80, 0)], vec![Estampa { pagina: 0, rect: rect(100.0, 300.0, 300.0, 380.0), imagen: 0, rotacion: 0.0 }], vec![], firmada.clone())
        .unwrap();
    assert_eq!(modo, ModoFirma::Contenido);
    comprobar_texto(&firmada, &["Contrato de prestación de servicios"], &[]);

    // Firma digital (CMS de prueba) sobre la copia editada.
    let mut p = m.preparar_firma(id, CampoDigital::default(), "José Pérez".into(), "D:20261204120000Z".into(), 4096).unwrap();
    ncs_pdf_core::completar_firma(&mut p, &[0x30, 0x06, 0x02, 0x01, 0x01, 0x04, 0x01, 0xAA]).unwrap();
    assert!(p.bytes.starts_with(&std::fs::read(&salida).unwrap()));
    let digital = d.path().join("doc-editado-digital.pdf");
    std::fs::write(&digital, &p.bytes).unwrap();
    comprobar_qpdf(&digital);
}

#[test]
fn bloque_cambiado_es_error() {
    let bytes = pdf_una_pagina("BT /F1 12 Tf 72 730 Td (Un bloque) Tj ET", "", "", &[]);
    let b = bloque(&bloques(&bytes), "Un bloque");
    let mut inexistente = reescribir(&b, "x");
    inexistente.indice = 99;
    let mut movido = reescribir(&b, "x");
    movido.rect.y0 += 10.0;
    for e in [inexistente, movido] {
        let (_d, salida, r) = editar(&bytes, Ediciones { bloques: vec![e], ..Default::default() });
        assert_eq!(r.unwrap_err(), EngineError::BloqueCambio);
        assert!(!salida.exists());
    }
}

/// Un objeto flujo con su `/Length` calculado.
fn flujo_obj(dic: &str, datos: &str) -> String {
    format!("<< {dic} /Length {} >>\nstream\n{datos}\nendstream", datos.len())
}

/// Página con un campo de texto lleno (vista x 72..222, y 122..142), una nota confidencial (vista x 300..320,
/// y 122..142), una nota pública lejos (y 722..742) y una miniatura (`/Thumb`).
fn pdf_con_anotaciones_bajo_tapa() -> Vec<u8> {
    let ap = flujo_obj("/Type /XObject /Subtype /Form /BBox [0 0 150 20] /Resources << /Font << /F1 3 0 R >> >>", "BT /F1 10 Tf 2 5 Td (12.345.678-5 secreto) Tj ET");
    pdf_una_pagina(
        "BT /F1 12 Tf 72 600 Td (Texto visible) Tj ET",
        "/Annots [6 0 R 8 0 R 9 0 R] /Thumb 10 0 R",
        "/AcroForm << /Fields [6 0 R] /DA (/F1 10 Tf 0 g) >> ",
        &[
            "<< /FT /Tx /T (rut) /V (12.345.678-5 secreto) /Type /Annot /Subtype /Widget /Rect [72 700 222 720] /P 4 0 R /F 4 /DA (/F1 10 Tf 0 g) /AP << /N 7 0 R >> >>",
            &ap,
            "<< /Type /Annot /Subtype /Text /Rect [300 700 320 720] /Contents (nota confidencial) /F 4 /P 4 0 R >>",
            "<< /Type /Annot /Subtype /Text /Rect [300 100 320 120] /Contents (nota publica) /F 4 /P 4 0 R >>",
            "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode /Length 9 >>\nstream\n00000000>\nendstream",
        ],
    )
}

#[test]
fn tapar_borra_anotaciones_y_miniatura() {
    let bytes = pdf_con_anotaciones_bajo_tapa();
    assert!(contar(&bytes, b"secreto") > 0 && contar(&bytes, b"confidencial") > 0);
    let ed = Ediciones { tapas: vec![Tapa { pagina: 0, rect: rect(60.0, 115.0, 340.0, 150.0), color: [0, 0, 0], borrar: true }], ..Default::default() };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(&salida, &["Texto visible"], &["secreto", "confidencial"]);
    let salida_bytes = std::fs::read(&salida).unwrap();
    assert_eq!(contar(&salida_bytes, b"secreto"), 0, "el valor del campo no queda en el archivo");
    assert_eq!(contar(&salida_bytes, b"confidencial"), 0, "la nota tapada no queda en el archivo");
    assert!(contar(&salida_bytes, b"nota publica") > 0, "la nota de afuera sigue");
    sin_rastro(&salida, &["secreto", "confidencial"]);
    let (doc, anots) = anotaciones(&salida_bytes);
    assert_eq!(anots.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["Text"]);
    // El campo tapado tampoco está en el formulario, y la página no tiene miniatura (mostraría lo tapado).
    let campos = doc.catalog().unwrap().get_dict("AcroForm").unwrap().and_then(|f| f.get_dict("Fields").unwrap());
    assert_eq!(campos.map(|c| c.len().unwrap()).unwrap_or(0), 0);
    assert!(doc.find_page(0).unwrap().get_dict("Thumb").unwrap().is_none());
}

#[test]
fn editar_bloque_conserva_vinculos() {
    let bytes = pdf_una_pagina(
        "BT /F1 12 Tf 72 730 Td (Texto con un enlace encima) Tj ET",
        "/Annots [6 0 R 7 0 R]",
        "",
        &[
            "<< /Type /Annot /Subtype /Link /Rect [72 725 200 742] /Border [0 0 0] /A << /S /URI /URI (https://ejemplo.cl) >> >>",
            "<< /Type /Annot /Subtype /FreeText /Rect [72 728 180 740] /Contents (comentario libre) /DA (/Helv 10 Tf 0 g) /P 4 0 R >>",
        ],
    );
    let b = bloque(&bloques(&bytes), "Texto con");
    let ed = Ediciones {
        bloques: vec![reescribir(&b, "Texto nuevo")],
        marcas: vec![Marca::Resaltado { pagina: 0, quads: vec![[72.0, 300.0, 200.0, 300.0, 72.0, 316.0, 200.0, 316.0]], color: [255, 230, 0], opacidad: 0.4 }],
        ..Default::default()
    };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(&salida, &["Texto nuevo"], &["enlace encima"]);
    let (_doc, anots) = anotaciones(&std::fs::read(&salida).unwrap());
    let tipos: Vec<&str> = anots.iter().map(|(t, _)| t.as_str()).collect();
    for t in ["Link", "FreeText", "Highlight"] {
        assert!(tipos.contains(&t), "falta {t}: {tipos:?}");
    }
    assert!(!tipos.contains(&"Redact"), "{tipos:?}");
}

#[test]
fn una_letra_incluida_una_sola_vez() {
    let caja = |y: f32| TextoNuevo { pagina: 0, rect: rect(72.0, y, 400.0, y + 30.0), texto: format!("Cuadro en {y}"), estilo: estilo(Familia::NotoSans, 12.0) };
    let ed = Ediciones { textos: vec![caja(100.0), caja(200.0), caja(300.0)], ..Default::default() };
    let (_d, salida, r) = editar(&pdf_con_texto(&["Hoja"]), ed);
    r.unwrap();
    comprobar_texto(&salida, &["Cuadro en 100", "Cuadro en 300"], &[]);
    assert_eq!(contar(&std::fs::read(&salida).unwrap(), b"/FontFile2"), 1, "Noto Sans incrustada una sola vez");
}

/// Lo nuevo (letras incluidas, contenido de la página, imagen tapada) se guarda comprimido: una Noto sin comprimir
/// deja a la vista su tabla `glyf` y la copia pesaba el doble.
#[test]
fn copia_editada_comprimida() {
    let caja = TextoNuevo { pagina: 0, rect: rect(72.0, 100.0, 400.0, 130.0), texto: "Comprimido".into(), estilo: estilo(Familia::NotoSerif, 12.0) };
    let tapa = Tapa { pagina: 0, rect: rect(60.0, 60.0, 300.0, 90.0), color: [255, 255, 255], borrar: true };
    let ed = Ediciones { textos: vec![caja], tapas: vec![tapa], ..Default::default() };
    let (_d, salida, r) = editar(&pdf_con_texto(&["Hoja"]), ed);
    r.unwrap();
    comprobar_texto(&salida, &["Comprimido"], &[]);
    let bytes = std::fs::read(&salida).unwrap();
    assert_eq!(contar(&bytes, b"glyf"), 0, "la letra incluida quedó sin comprimir");
    let doc = mupdf::pdf::PdfDocument::from_bytes(&bytes).unwrap();
    let contenido = doc.find_page(0).unwrap().get_dict("Contents").unwrap().unwrap();
    let flujos: Vec<_> = if contenido.is_array().unwrap() {
        (0..contenido.len().unwrap() as i32).filter_map(|i| contenido.get_array(i).unwrap()).collect()
    } else {
        vec![contenido]
    };
    for f in flujos {
        let filtro = f.get_dict("Filter").unwrap().map(|x| x.as_name().unwrap());
        assert_eq!(filtro.as_deref(), Some(b"FlateDecode".as_slice()), "el contenido de la página quedó sin comprimir");
    }
}

#[test]
fn cifrado_conserva_contrasena() {
    let (d, ruta) = escribir_tmp("cifrado.pdf", &pdf_cifrado("Texto cifrado", "clave"));
    let m = Engine::start();
    let id = m.open(&ruta).unwrap().id;
    assert!(m.unlock(id, "clave").unwrap());
    let salida = d.path().join("cifrado-editado.pdf");
    let ed = Ediciones {
        textos: vec![TextoNuevo { pagina: 0, rect: rect(72.0, 300.0, 400.0, 340.0), texto: "Agregado".into(), estilo: estilo(Familia::Helvetica, 12.0) }],
        ..Default::default()
    };
    m.editar(id, ed, salida.clone()).unwrap();
    let bytes = std::fs::read(&salida).unwrap();
    let mut doc = mupdf::pdf::PdfDocument::from_bytes(&bytes).unwrap();
    assert!(doc.needs_password().unwrap(), "la copia sigue pidiendo la contraseña");
    assert!(!doc.authenticate("otra").unwrap());
    assert!(doc.authenticate("clave").unwrap());
    let texto = doc.load_page(0).unwrap().to_text_page(mupdf::TextPageFlags::empty()).unwrap().to_text().unwrap();
    assert!(texto.contains("Agregado") && texto.contains("Texto cifrado"), "{texto}");
}

#[test]
fn editar_bloque_quita_miniatura() {
    // La miniatura y los datos privados de la aplicación que lo creó (/PieceInfo) mostrarían el texto viejo.
    let bytes = pdf_una_pagina(
        "BT /F1 12 Tf 72 730 Td (Texto viejo del bloque) Tj ET",
        "/Thumb 6 0 R /PieceInfo << /Programa << /LastModified (D:20260101) /Private (Texto viejo del bloque) >> >>",
        "",
        &["<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode /Length 9 >>\nstream\n00000000>\nendstream"],
    );
    let b = bloque(&bloques(&bytes), "Texto viejo");
    let (_d, salida, r) = editar(&bytes, Ediciones { bloques: vec![reescribir(&b, "Texto nuevo")], ..Default::default() });
    r.unwrap();
    comprobar_texto(&salida, &["Texto nuevo"], &["viejo"]);
    let doc = mupdf::pdf::PdfDocument::from_bytes(&std::fs::read(&salida).unwrap()).unwrap();
    let pagina = doc.find_page(0).unwrap();
    assert!(pagina.get_dict("Thumb").unwrap().is_none(), "sin miniatura");
    assert!(pagina.get_dict("PieceInfo").unwrap().is_none(), "sin /PieceInfo");
    sin_rastro(&salida, &["viejo"]);
}

/// Página con anotaciones tapadas que siguen alcanzables por otros caminos: respuestas (`/IRT`, una fuera de la tapa
/// y otra que responde a esa), la ventana emergente fuera de la tapa y el árbol de estructura (PDF etiquetado) que
/// apunta a la nota y a un vínculo con `/OBJR`. Tapa: vista x 60..340, y 115..150 (PDF y 692..727).
fn pdf_con_respuestas_y_estructura() -> Vec<u8> {
    pdf_una_pagina(
        "BT /F1 12 Tf 72 600 Td (Texto visible) Tj ET",
        "/Annots [6 0 R 7 0 R 8 0 R 9 0 R 10 0 R 14 0 R] /StructParents 2",
        "/StructTreeRoot 11 0 R /MarkInfo << /Marked true >> ",
        &[
            "<< /Type /Annot /Subtype /Text /Rect [300 700 320 720] /Contents (nota confidencial) /T (Autora reservada) /P 4 0 R /StructParent 0 /Popup 9 0 R >>",
            "<< /Type /Annot /Subtype /Text /Rect [400 100 420 120] /IRT 6 0 R /Contents (respuesta reservada) /P 4 0 R >>",
            "<< /Type /Annot /Subtype /Text /Rect [450 100 470 120] /IRT 7 0 R /Contents (contrarespuesta oculta) /P 4 0 R >>",
            "<< /Type /Annot /Subtype /Popup /Rect [400 300 500 400] /Parent 6 0 R >>",
            "<< /Type /Annot /Subtype /Link /Rect [72 700 200 715] /Border [0 0 0] /A << /S /URI /URI (https://enlace-privado.cl) >> /StructParent 1 >>",
            "<< /Type /StructTreeRoot /K [12 0 R 13 0 R] /ParentTree << /Nums [0 12 0 R 1 13 0 R] >> /ParentTreeNextKey 3 >>",
            "<< /Type /StructElem /S /Annot /P 11 0 R /Pg 4 0 R /K << /Type /OBJR /Obj 6 0 R /Pg 4 0 R >> >>",
            "<< /Type /StructElem /S /Link /P 11 0 R /Pg 4 0 R /K << /Type /OBJR /Obj 10 0 R /Pg 4 0 R >> >>",
            "<< /Type /Annot /Subtype /Text /Rect [300 100 320 120] /Contents (nota publica) /F 4 /P 4 0 R >>",
        ],
    )
}

#[test]
fn tapar_borra_respuestas_y_estructura() {
    let bytes = pdf_con_respuestas_y_estructura();
    let secretos = ["confidencial", "reservada", "contrarespuesta", "enlace-privado"];
    for s in secretos {
        assert!(contar(&bytes, s.as_bytes()) > 0, "{s}");
    }
    let ed = Ediciones { tapas: vec![Tapa { pagina: 0, rect: rect(60.0, 115.0, 340.0, 150.0), color: [0, 0, 0], borrar: true }], ..Default::default() };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(&salida, &["Texto visible"], &[]);
    let salida_bytes = std::fs::read(&salida).unwrap();
    for s in secretos {
        assert_eq!(contar(&salida_bytes, s.as_bytes()), 0, "«{s}» quedó en el archivo");
    }
    sin_rastro(&salida, &secretos);
    assert!(contar(&salida_bytes, b"nota publica") > 0, "la nota de afuera sigue");
    let (_doc, anots) = anotaciones(&salida_bytes);
    assert_eq!(anots.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["Text"]);
}

/// Lo que no debe quedar del texto tapado o editado en un PDF etiquetado: el número, y el texto alternativo escrito en
/// el contenido, en `/Properties` y en el árbol de estructura de esa página.
const SECRETOS_ETIQUETADO: [&str; 5] = ["0042-7781-9930", "SECRETO-EN-CONTENIDO", "SECRETO-EN-PROPIEDADES", "EXPANSION-SECRETA", "Alternativo de la hoja uno"];
/// La otra página no se toca: su texto alternativo sigue.
const CONTROL_ETIQUETADO: [&str; 3] = ["ALT-CONTENIDO-HOJA-DOS", "ALT-ESTRUCTURA-HOJA-DOS", "AT-ESTRUCTURA-HOJA-DOS"];

/// La otra página conserva su texto alternativo.
fn control_etiquetado(salida: &Path) {
    if let Some(b) = descomprimido(salida) {
        for c in CONTROL_ETIQUETADO {
            assert_eq!(contar(&b, c.as_bytes()), 1, "«{c}» de la otra página debía seguir");
        }
    }
}

#[test]
fn tapar_borra_texto_alternativo_de_pdf_etiquetado() {
    let bytes = pdf_etiquetado();
    for s in SECRETOS_ETIQUETADO.iter().chain(&CONTROL_ETIQUETADO) {
        assert!(contar(&bytes, s.as_bytes()) > 0, "{s}");
    }
    // «Cuenta 0042-7781-9930» en PDF y 730: vista y 112.
    let tapa = Tapa { pagina: 0, rect: rect(60.0, 95.0, 300.0, 120.0), color: [255, 255, 255], borrar: true };
    let (_d, salida, r) = editar(&bytes, Ediciones { tapas: vec![tapa], ..Default::default() });
    r.unwrap();
    comprobar_texto(&salida, &["Texto publico", "Otro"], &["0042", "SECRETO"]);
    sin_rastro(&salida, &SECRETOS_ETIQUETADO);
    control_etiquetado(&salida);
}

/// Tapar solo el número: MuPDF recorta el `/ActualText` de la estructura, pero escribe el recorte en `/Alt` y deja el
/// original con el número.
#[test]
fn tapar_parte_borra_texto_alternativo_de_pdf_etiquetado() {
    let tapa = Tapa { pagina: 0, rect: rect(112.0, 95.0, 300.0, 120.0), color: [255, 255, 255], borrar: true };
    let (_d, salida, r) = editar(&pdf_etiquetado(), Ediciones { tapas: vec![tapa], ..Default::default() });
    r.unwrap();
    comprobar_texto(&salida, &["Cuenta", "Texto publico"], &["0042", "SECRETO"]);
    sin_rastro(&salida, &SECRETOS_ETIQUETADO);
    control_etiquetado(&salida);
}

/// Un recurso llamado `/ID` (operador de imagen en línea si no fuera un nombre) no impide limpiar la página.
#[test]
fn tapar_con_recurso_llamado_id() {
    let bytes = pdf_una_pagina_recursos(
        "/Span <</MCID 0 /ActualText (Cuenta SECRETO-CON-ID)>> BDC /ID gs BT /F1 12 Tf 72 730 Td (Cuenta 0042) Tj ET EMC BT /F1 12 Tf 72 600 Td (Texto visible) Tj ET",
        "/Font << /F1 3 0 R >> /ExtGState << /ID << /CA 1 >> >>",
        "",
        &[],
    );
    let tapa = Tapa { pagina: 0, rect: rect(60.0, 95.0, 300.0, 120.0), color: [255, 255, 255], borrar: true };
    let (_d, salida, r) = editar(&bytes, Ediciones { tapas: vec![tapa], ..Default::default() });
    r.unwrap();
    comprobar_texto(&salida, &["Texto visible"], &["0042", "SECRETO"]);
    sin_rastro(&salida, &["SECRETO-CON-ID"]);
}

/// Un árbol de números que se apunta a sí mismo (`/Kids [yo yo]`) no se recorre para siempre.
#[test]
fn arbol_de_estructura_circular() {
    let bytes = pdf_una_pagina(
        "BT /F1 12 Tf 72 730 Td (Cuenta 0042) Tj ET BT /F1 12 Tf 72 600 Td (Texto visible) Tj ET",
        "/StructParents 0",
        "/StructTreeRoot 6 0 R /MarkInfo << /Marked true >> ",
        &["<< /Type /StructTreeRoot /ParentTree 7 0 R >>", "<< /Kids [7 0 R 7 0 R] >>"],
    );
    let tapa = Tapa { pagina: 0, rect: rect(60.0, 95.0, 300.0, 120.0), color: [255, 255, 255], borrar: true };
    let inicio = std::time::Instant::now();
    let (_d, salida, r) = editar(&bytes, Ediciones { tapas: vec![tapa], ..Default::default() });
    r.unwrap();
    assert!(inicio.elapsed().as_secs() < 5, "tardó {:?}", inicio.elapsed());
    comprobar_texto(&salida, &["Texto visible"], &["0042"]);
}

/// El texto alternativo del párrafo editado (aquí `/Alt` de su elemento de estructura) tampoco queda.
#[test]
fn editar_bloque_borra_texto_alternativo_de_pdf_etiquetado() {
    let bytes = pdf_etiquetado();
    let b = bloque(&bloques(&bytes), "Texto publico");
    let (_d, salida, r) = editar(&bytes, Ediciones { bloques: vec![reescribir(&b, "Texto editado")], ..Default::default() });
    r.unwrap();
    comprobar_texto(&salida, &["Texto editado"], &["publico"]);
    sin_rastro(&salida, &["Texto publico", "Alternativo de la hoja uno"]);
    control_etiquetado(&salida);
}

#[test]
fn tapar_con_anotacion_ilegible() {
    // Una entrada nula y una referencia a un objeto que no existe en /Annots: se saltan (no son un error).
    let bytes = pdf_una_pagina(
        "BT /F1 12 Tf 72 600 Td (Texto visible) Tj ET",
        "/Annots [null 99 0 R 6 0 R]",
        "",
        &["<< /Type /Annot /Subtype /Text /Rect [300 700 320 720] /Contents (nota confidencial) /P 4 0 R >>"],
    );
    let ed = Ediciones { tapas: vec![Tapa { pagina: 0, rect: rect(60.0, 115.0, 340.0, 150.0), color: [0, 0, 0], borrar: true }], ..Default::default() };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(&salida, &["Texto visible"], &[]);
    sin_rastro(&salida, &["confidencial"]);
}

#[test]
fn docmdp_sin_referencia_es_certificado() {
    // /Perms /DocMDP sin /Reference legible: certificado sin cambios (lo más prudente), igual que lo que muestra la
    // interfaz (`info.docmdp`).
    let bytes = pdf_una_pagina(
        "BT /F1 12 Tf 72 720 Td (Certificado) Tj ET",
        "",
        "/Perms << /DocMDP 6 0 R >> ",
        &["<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /ByteRange [0 10 20 30] /Contents <3082> >>"],
    );
    let (_d, ruta) = escribir_tmp("cert.pdf", &bytes);
    let (m, id) = abrir(&ruta);
    assert_eq!(m.info(id).unwrap().docmdp, Some(2));
    let (_d, salida, r) = editar(&bytes, Ediciones { marcas: todas_las_marcas(0), ..Default::default() });
    assert_eq!(r.unwrap_err(), EngineError::Certificado);
    assert!(!salida.exists());
    let texto = Ediciones {
        textos: vec![TextoNuevo { pagina: 0, rect: rect(72.0, 300.0, 300.0, 340.0), texto: "x".into(), estilo: estilo(Familia::Helvetica, 12.0) }],
        ..Default::default()
    };
    let (_d, salida, r) = editar(&bytes, texto);
    assert_eq!(r.unwrap_err(), EngineError::Firmado);
    assert!(!salida.exists());
}

#[test]
fn caja_con_origen_y_recorte() {
    // MediaBox con el origen corrido y un CropBox más chico: la vista mide 495 × 742 y su (0, 0) es el PDF (150, 992).
    let bytes = pdf_una_pagina(
        "BT /F1 12 Tf 200 900 Td (Referencia) Tj ET",
        "/MediaBox [100 200 695 1042] /CropBox [150 250 645 992] ",
        "",
        &[],
    );
    let r0 = bloque(&bloques(&bytes), "Referencia");
    assert!((r0.rect.x0 - 50.0).abs() < 1.0 && (r0.lineas[0].base - 92.0).abs() < 0.5, "{r0:?}");
    let ed = Ediciones {
        textos: vec![TextoNuevo { pagina: 0, rect: rect(100.0, 300.0, 400.0, 340.0), texto: "MMMM".into(), estilo: estilo(Familia::Helvetica, 30.0) }],
        tapas: vec![Tapa { pagina: 0, rect: rect(300.0, 500.0, 350.0, 550.0), color: [0, 0, 0], borrar: true }],
        ..Default::default()
    };
    let (_d, salida, r) = editar(&bytes, ed);
    r.unwrap();
    comprobar_texto(&salida, &["MMMM", "Referencia"], &[]);
    // Leído de nuevo: donde se pidió (base a 0,8 × 30 del borde de arriba).
    let n = bloque(&bloques(&std::fs::read(&salida).unwrap()), "MMMM");
    assert!((n.rect.x0 - 100.0).abs() < 1.5 && (n.lineas[0].base - 324.0).abs() < 0.5, "{n:?}");
    // Y en los píxeles (el dibujo de MuPDF no pasa por la inversa de `ctm` del motor).
    let (m, id) = abrir(&salida);
    let img = pixeles(&m, id, 0);
    assert_eq!((img.0, img.1), (495, 742));
    assert!(oscuro(&img, 302, 502, 348, 548) > 0.95, "la tapa donde se pidió");
    assert!(oscuro(&img, 102, 304, 200, 322) > 0.3, "el texto donde se pidió");
    assert!(oscuro(&img, 102, 340, 200, 400) < 0.01, "nada debajo del texto");
    assert!(oscuro(&img, 250, 500, 298, 550) < 0.01, "nada al lado de la tapa");
}

/// Un PDF real (p. ej. un .docx convertido con LibreOffice, con letras recortadas) editado como lo haría la app, para
/// revisar a mano con `pdffonts`, `qpdf`, `pdftotext` y las páginas dibujadas:
/// `NCS_ENTRADA=muestra.pdf NCS_SALIDA=carpeta cargo test -p ncs-pdf-core --test editar -- --ignored archivo_externo
/// --nocapture`. Escribe `editado.pdf` (bloque reescrito, cuadros nuevos, tapas que borran, marcas) y
/// `solo-cubrir.pdf` (la misma tapa sin borrar).
#[test]
#[ignore]
fn archivo_externo() {
    let (Ok(entrada), Ok(carpeta)) = (std::env::var("NCS_ENTRADA"), std::env::var("NCS_SALIDA")) else { return };
    let carpeta = PathBuf::from(carpeta);
    let (m, id) = abrir(Path::new(&entrada));
    let bs = m.bloques_texto(id, 0).unwrap();
    for b in &bs {
        let inicio: String = b.texto.chars().take(50).collect();
        println!(
            "#{} {:?} «{inicio}» letra={} {:?} {}pt neg={} disp={}",
            b.indice,
            b.rect,
            b.fuente,
            b.familia,
            b.tamano,
            b.negrita,
            b.disponibles.as_ref().map(|d| d.chars().count()).unwrap_or(0)
        );
    }
    let hit = |q: &str| m.search(id, q).unwrap().into_iter().next().unwrap_or_else(|| panic!("sin «{q}»")).rects[0];
    let quad = |r: RectPt| [r.x0, r.y0, r.x1, r.y0, r.x0, r.y1, r.x1, r.y1];
    let cuenta = hit("0042-7781-9930");
    let tapa_cuenta = rect(cuenta.x0 - 1.0, cuenta.y0 - 1.0, cuenta.x1 + 1.0, cuenta.y1 + 1.0);
    let mezcla = bloque(&bs, "Este párrafo");
    let editado = reescribir(&mezcla, "Párrafo reescrito por NCS PDF: ahora con un solo tamaño y sin superíndice.");
    let mut textos = Vec::new();
    for (i, familia) in [Familia::Helvetica, Familia::NotoSans, Familia::NotoSerif].into_iter().enumerate() {
        let y = 640.0 + 22.0 * i as f32;
        textos.push(TextoNuevo {
            pagina: 0,
            rect: rect(330.0, y, 560.0, y + 18.0),
            texto: format!("Nuevo {familia:?}: á é í ó ú ñ ü ¿ ¡ —"),
            estilo: estilo(familia, 11.0),
        });
    }
    let marcas = vec![
        Marca::Resaltado { pagina: 0, quads: vec![quad(hit("Primera columna"))], color: [255, 230, 0], opacidad: 0.4 },
        Marca::Subrayado { pagina: 0, quads: vec![quad(hit("Consultoría"))], color: [0, 90, 200], opacidad: 1.0 },
        Marca::Tachado { pagina: 0, quads: vec![quad(hit("Soporte"))], color: [200, 0, 0], opacidad: 1.0 },
        Marca::Rectangulo { pagina: 0, rect: rect(320.0, 630.0, 570.0, 710.0), color: [0, 140, 60], grosor: 1.5, opacidad: 1.0 },
        Marca::Linea { pagina: 0, a: [300.0, 760.0], b: [400.0, 720.0], flecha: true, color: [200, 0, 0], grosor: 2.0, opacidad: 1.0 },
        Marca::Trazo { pagina: 0, trazos: vec![vec![[420.0, 740.0], [440.0, 750.0], [460.0, 735.0], [480.0, 752.0]]], color: [0, 0, 200], grosor: 2.0, opacidad: 1.0 },
        Marca::Nota { pagina: 0, x: 570.0, y: 40.0, texto: "Revisar la cláusula — ¿está bien?".into(), color: [255, 200, 0] },
    ];
    let tapa_img = std::env::var("NCS_TAPA_IMAGEN").ok().map(|v| {
        let n: Vec<f32> = v.split(',').map(|x| x.trim().parse().unwrap()).collect();
        rect(n[0], n[1], n[2], n[3])
    });
    for (nombre, borrar) in [("editado.pdf", true), ("solo-cubrir.pdf", false)] {
        let mut tapas = vec![Tapa { pagina: 0, rect: tapa_cuenta, color: [255, 255, 255], borrar }];
        if let Some(r) = tapa_img {
            tapas.push(Tapa { pagina: 0, rect: r, color: [255, 255, 255], borrar });
        }
        let ediciones = if borrar {
            Ediciones { textos: textos.clone(), bloques: vec![editado.clone()], tapas, marcas: marcas.clone() }
        } else {
            Ediciones { tapas, ..Default::default() }
        };
        let salida = carpeta.join(nombre);
        let r = m.editar(id, ediciones, salida.clone()).unwrap();
        comprobar_qpdf(&salida);
        println!("{}: {r:?}", salida.display());
    }
}
