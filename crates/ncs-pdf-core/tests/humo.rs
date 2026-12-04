// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Prueba de humo: cada PDF del corpus (`tests/corpus/`, ver su `LEEME.md`) pasa por todas las funciones del motor:
//! abrir, información, dibujar la primera y la última página, buscar, índice, lugares de firma, juntar con otro y
//! separar, guardar copia, estampar una firma visual, convertir a texto, a PNG y a Word, y editar (un cuadro de
//! texto). Cada resultado se vuelve a abrir y cada PDF escrito pasa por `qpdf --check`. Lo que debe negarse se
//! comprueba: firmado → editar el contenido da `Firmado`; restringido → editar, Word y texto dan `Restringido`;
//! escaneado → el texto tiene 0 caracteres. El PDF de 500 páginas se genera aquí (no se guarda).

mod common;

use ncs_pdf_core::{
    a_imagenes, a_texto, a_word, imagenes_a_pdf, Alineacion, DocId, Ediciones, Engine, EngineError, Estampa, EstiloTexto,
    Familia, FormatoImagen, Marca, ModoFirma, OpcionesImagenes, PaginaRef, RectPt, TextoFecha, TextoNuevo, TipoLugar,
};
use std::path::{Path, PathBuf};

const CONTRASENA: &str = "prueba";
const TEXTO_NUEVO: &str = "Cuadro de humo";

/// Qué se espera de cada archivo del corpus.
#[derive(Default)]
struct Caso {
    archivo: &'static str,
    contrasena: Option<&'static str>,
    /// Palabra que tiene que encontrarse (en minúsculas); `None` si el PDF no tiene texto.
    palabra: Option<&'static str>,
    paginas: u32,
    firmado: bool,
    restringido: bool,
    escaneado: bool,
    con_indice: bool,
    campo_firma: bool,
    rotaciones: Option<&'static [i32]>,
}

fn corpus(nombre: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus").join(nombre)
}

/// `qpdf --check` con contraseña opcional. `None` si qpdf no está.
fn qpdf_check(ruta: &Path, contrasena: Option<&str>) -> Option<(bool, String)> {
    let qpdf = ["/opt/homebrew/bin/qpdf", "/usr/local/bin/qpdf", "/usr/bin/qpdf"].into_iter().find(|p| Path::new(p).exists())?;
    let mut c = std::process::Command::new(qpdf);
    if let Some(p) = contrasena {
        c.arg(format!("--password={p}"));
    }
    let out = c.arg("--check").arg(ruta).output().ok()?;
    let texto = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    Some((out.status.code() == Some(0), texto))
}

fn comprobar_qpdf(ruta: &Path, contrasena: Option<&str>) {
    match qpdf_check(ruta, contrasena) {
        Some((ok, t)) => assert!(ok, "qpdf --check {}:\n{t}", ruta.display()),
        None => {
            static AVISO: std::sync::Once = std::sync::Once::new();
            AVISO.call_once(|| eprintln!("AVISO: no está qpdf (brew install qpdf): se salta `qpdf --check` en la prueba de humo"));
        }
    }
}

/// La firma digital de `original` sigue intacta en `estampado` (guardado incremental): misma firma (`/ByteRange` y
/// `/Contents`), su `/ByteRange` cubre todo el archivo original salvo `/Contents`, y los bytes firmados son los mismos.
/// Como el original verifica (ver `ncs-pdf-firma`), el estampado también. La verificación criptográfica completa está
/// en `ncs-pdf-firma/tests/corpus.rs` (`firma_visual_sobre_firmado_sigue_intacta`): `core` no depende de `firma`.
fn firma_digital_intacta(nombre: &str, original: &[u8], estampado: &[u8]) {
    let m = Engine::start();
    let antes = m.firmas_crudas_de_bytes(original.to_vec()).unwrap();
    let despues = m.firmas_crudas_de_bytes(estampado.to_vec()).unwrap();
    assert_eq!(antes.len(), 1, "{nombre}: firmas en el original");
    assert_eq!(despues.len(), 1, "{nombre}: la firma digital se perdió");
    let (a, d) = (&antes[0], &despues[0]);
    assert_eq!(d.byte_range, a.byte_range, "{nombre}: /ByteRange cambió");
    assert_eq!(d.contents, a.contents, "{nombre}: /Contents cambió");
    let br: Vec<usize> = d.byte_range.iter().map(|&v| v as usize).collect();
    assert_eq!(br.len(), 4, "{nombre}: /ByteRange");
    assert_eq!((br[0], br[2] + br[3]), (0, original.len()), "{nombre}: /ByteRange no cubre todo el original");
    let firmados = |b: &[u8]| [&b[br[0]..br[0] + br[1]], &b[br[2]..br[2] + br[3]]].concat();
    assert_eq!(firmados(estampado), firmados(original), "{nombre}: cambiaron los bytes firmados");
}

/// Abre `ruta` (desbloqueando con `contrasena` si la pide) y devuelve el id.
fn abrir(m: &Engine, ruta: &Path, contrasena: Option<&str>) -> DocId {
    let r = m.open(ruta).unwrap_or_else(|e| panic!("abrir {}: {e}", ruta.display()));
    if r.locked {
        let c = contrasena.unwrap_or_else(|| panic!("{} pide contraseña", ruta.display()));
        assert!(m.unlock(r.id, c).unwrap(), "{}: la contraseña no sirve", ruta.display());
    }
    r.id
}

/// Vuelve a abrir un PDF escrito, lo dibuja entero (página a página) y pasa `qpdf --check`. Devuelve sus páginas.
/// Con `contrasena`, el archivo tiene que seguir pidiéndola.
fn reabrir(ruta: &Path, contrasena: Option<&str>) -> u32 {
    let m = Engine::start();
    assert_eq!(m.open(ruta).unwrap().locked, contrasena.is_some(), "{}: contraseña de apertura", ruta.display());
    let id = abrir(&m, ruta, contrasena);
    let info = m.info(id).unwrap();
    for p in 0..info.page_count {
        m.render(id, p, 0.25).unwrap_or_else(|e| panic!("{} p{p}: {e}", ruta.display()));
    }
    comprobar_qpdf(ruta, contrasena);
    info.page_count
}

fn es_png(b: &[u8]) -> bool {
    b.starts_with(b"\x89PNG\r\n\x1a\n")
}

fn estilo() -> EstiloTexto {
    EstiloTexto {
        familia: Familia::Helvetica,
        negrita: false,
        cursiva: false,
        tamano: 14.0,
        color: [200, 0, 0],
        alineacion: Alineacion::Izquierda,
        interlineado: None,
    }
}

fn sin_avance() -> impl FnMut(u32, u32) -> bool {
    |_, _| true
}

fn humo(c: &Caso, ruta_original: &Path) {
    let dir = tempfile::tempdir().unwrap();
    // Se trabaja sobre una copia: el corpus no se toca.
    let ruta = dir.path().join(c.archivo);
    std::fs::copy(ruta_original, &ruta).unwrap();
    let nombre = c.archivo;
    let m = Engine::start();

    // Abrir
    let r = m.open(&ruta).unwrap();
    assert_eq!(r.locked, c.contrasena.is_some(), "{nombre}: locked");
    if let Some(pw) = c.contrasena {
        assert_eq!(m.info(r.id).err(), Some(EngineError::Locked), "{nombre}: info sin contraseña");
        assert!(!m.unlock(r.id, "otra").unwrap(), "{nombre}: contraseña equivocada");
        assert!(m.unlock(r.id, pw).unwrap(), "{nombre}: contraseña");
    }
    let id = r.id;

    // Información
    let info = m.info(id).unwrap();
    assert_eq!(info.page_count, c.paginas, "{nombre}: páginas");
    assert_eq!(info.firmas_digitales, c.firmado, "{nombre}: firmas_digitales");
    assert_eq!(info.permite_editar, !c.restringido, "{nombre}: permite_editar");
    assert_eq!(info.cifrado, c.contrasena.is_some() || c.restringido, "{nombre}: cifrado");
    if c.firmado || c.campo_firma {
        assert!(info.firmado, "{nombre}: campo de firma");
    }
    if let Some(rot) = c.rotaciones {
        assert_eq!(info.pages.iter().map(|p| p.rotacion).collect::<Vec<_>>(), rot, "{nombre}: rotaciones");
    }
    let ultima = info.page_count - 1;

    // Dibujar la primera y la última
    for p in [0, ultima] {
        let d = m.render(id, p, 1.0).unwrap();
        assert!(d.width > 0 && d.height > 0 && es_png(&d.png), "{nombre}: dibujo p{p}");
        let s = info.pages[p as usize];
        assert_eq!(d.width > d.height, s.width > s.height, "{nombre}: orientación p{p}");
    }
    assert!(matches!(m.render(id, info.page_count, 1.0), Err(EngineError::PageOutOfRange { .. })));

    // Buscar
    let hits = m.search(id, c.palabra.unwrap_or("contrato")).unwrap();
    match c.palabra {
        Some(w) => assert!(!hits.is_empty(), "{nombre}: no encontró «{w}»"),
        None => assert!(hits.is_empty(), "{nombre}: un escaneado no tiene texto"),
    }

    // Índice
    let indice = m.outline(id).unwrap();
    if c.con_indice {
        assert!(!indice.is_empty(), "{nombre}: índice vacío");
        assert!(indice.iter().all(|o| o.page.is_some_and(|p| p < info.page_count)), "{nombre}: destino del índice");
    }

    // Lugares de firma y firmas digitales
    let lugares = m.lugares_firma(id).unwrap();
    if c.campo_firma {
        assert!(lugares.iter().any(|l| l.tipo == TipoLugar::Campo), "{nombre}: campo de firma vacío no detectado");
    }
    let crudas = m.firmas_crudas(id).unwrap();
    assert_eq!(crudas.len(), usize::from(c.firmado), "{nombre}: firmas crudas");
    m.bloques_texto(id, 0).unwrap();

    // Juntar con otro
    let otro_ruta = dir.path().join("otro.pdf");
    std::fs::write(&otro_ruta, common::pdf_con_texto(&["otro documento"])).unwrap();
    let otro = m.open(&otro_ruta).unwrap().id;
    let mut receta: Vec<PaginaRef> = (0..info.page_count).map(|page| PaginaRef { doc: id, page, rotacion: 0 }).collect();
    receta.push(PaginaRef { doc: otro, page: 0, rotacion: 90 });
    let junto = dir.path().join("junto.pdf");
    m.componer(receta, junto.clone()).unwrap_or_else(|e| panic!("{nombre}: juntar: {e}"));
    // Juntar varios documentos escribe sin cifrar.
    assert_eq!(reabrir(&junto, None), info.page_count + 1, "{nombre}: juntar");

    // Separar (la última página, girada): de un solo documento conserva el cifrado
    let separado = dir.path().join("separado.pdf");
    m.componer(vec![PaginaRef { doc: id, page: ultima, rotacion: -90 }], separado.clone())
        .unwrap_or_else(|e| panic!("{nombre}: separar: {e}"));
    assert_eq!(reabrir(&separado, c.contrasena), 1, "{nombre}: separar");

    // Guardar copia (byte a byte)
    let copia = dir.path().join("copia.pdf");
    m.guardar_copia(id, copia.clone()).unwrap();
    assert_eq!(std::fs::read(&copia).unwrap(), std::fs::read(&ruta).unwrap(), "{nombre}: copia");

    // Estampar una firma visual (imagen y fecha) en la primera y la última página
    let estampado = dir.path().join("estampado.pdf");
    let estampas = vec![
        Estampa { pagina: 0, rect: RectPt { x0: 72.0, y0: 500.0, x1: 192.0, y1: 540.0 }, imagen: 0, rotacion: 0.0 },
        Estampa { pagina: ultima, rect: RectPt { x0: 72.0, y0: 400.0, x1: 192.0, y1: 440.0 }, imagen: 0, rotacion: 15.0 },
    ];
    let textos = vec![TextoFecha { pagina: 0, x: 72.0, y: 560.0, tamano: 10.0, texto: "4 de diciembre de 2026".into() }];
    let modo = m
        .estampar(id, vec![common::png_prueba(120, 40, 4)], estampas, textos, estampado.clone())
        .unwrap_or_else(|e| panic!("{nombre}: estampar: {e}"));
    assert_eq!(modo, if c.firmado { ModoFirma::Incremental } else { ModoFirma::Contenido }, "{nombre}: modo de la firma visual");
    assert_eq!(reabrir(&estampado, c.contrasena), info.page_count, "{nombre}: estampado");
    if c.firmado {
        // Guardado incremental: el original sigue intacto al principio y la firma digital sigue ahí.
        let original = std::fs::read(&ruta).unwrap();
        assert!(std::fs::read(&estampado).unwrap().starts_with(&original), "{nombre}: no es incremental");
        let m2 = Engine::start();
        let id2 = abrir(&m2, &estampado, None);
        assert_eq!(m2.firmas_crudas(id2).unwrap().len(), 1, "{nombre}: la firma digital se perdió");
        firma_digital_intacta(nombre, &original, &std::fs::read(&estampado).unwrap());
    }

    // Convertir a texto
    let fuente = m.fuente(id).unwrap();
    let txt = dir.path().join("texto.txt");
    let r = a_texto(&fuente, &txt, &mut sin_avance());
    if c.restringido {
        assert_eq!(r.err(), Some(EngineError::Restringido), "{nombre}: texto");
        assert!(!txt.exists());
    } else {
        let n = r.unwrap_or_else(|e| panic!("{nombre}: texto: {e}"));
        let leido = std::fs::read_to_string(&txt).unwrap();
        if c.escaneado {
            assert_eq!(n, 0, "{nombre}: un escaneado no tiene texto");
        } else {
            assert!(n > 0, "{nombre}: texto vacío");
        }
        if let Some(w) = c.palabra {
            assert!(leido.to_lowercase().contains(w), "{nombre}: el texto no tiene «{w}»");
        }
        assert_eq!(leido.matches('\u{000C}').count() as u32, info.page_count - 1, "{nombre}: saltos de página");
    }

    // Convertir a PNG (la primera y la última; las imágenes no piden permiso de copiar)
    let carpeta = dir.path().join("png");
    std::fs::create_dir(&carpeta).unwrap();
    let o = OpcionesImagenes {
        formato: FormatoImagen::Png,
        ppp: 72,
        paginas: if ultima == 0 { vec![0] } else { vec![0, ultima] },
        carpeta: carpeta.clone(),
        base: "pagina".into(),
    };
    let imagenes = a_imagenes(&fuente, &o, &mut sin_avance()).unwrap_or_else(|e| panic!("{nombre}: PNG: {e}"));
    assert_eq!(imagenes.len(), o.paginas.len());
    for (ruta_png, &p) in imagenes.iter().zip(&o.paginas) {
        let bytes = std::fs::read(ruta_png).unwrap();
        let lector = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap_or_else(|e| panic!("{nombre}: PNG p{p}: {e}"));
        let (w, h) = lector.info().size();
        let s = info.pages[p as usize];
        assert_eq!(w > h, s.width > s.height, "{nombre}: orientación del PNG p{p}");
    }

    // Convertir a Word
    let docx = dir.path().join("documento.docx");
    let r = a_word(&fuente, &docx, &mut sin_avance());
    if c.restringido {
        assert_eq!(r.err(), Some(EngineError::Restringido), "{nombre}: Word");
        assert!(!docx.exists());
    } else {
        r.unwrap_or_else(|e| panic!("{nombre}: Word: {e}"));
        let bytes = std::fs::read(&docx).unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"), "{nombre}: el .docx no es un ZIP");
        assert!(common::contar(&bytes, b"word/document.xml") >= 1, "{nombre}: falta word/document.xml");
    }

    // Editar: un cuadro de texto nuevo en la primera página
    let editado = dir.path().join("editado.pdf");
    let ed = Ediciones {
        textos: vec![TextoNuevo {
            pagina: 0,
            rect: RectPt { x0: 72.0, y0: 300.0, x1: 400.0, y1: 330.0 },
            texto: TEXTO_NUEVO.into(),
            estilo: estilo(),
        }],
        ..Default::default()
    };
    let r = m.editar(id, ed, editado.clone());
    if c.firmado {
        assert_eq!(r.err(), Some(EngineError::Firmado), "{nombre}: editar");
    } else if c.restringido {
        assert_eq!(r.err(), Some(EngineError::Restringido), "{nombre}: editar");
    } else {
        let res = r.unwrap_or_else(|e| panic!("{nombre}: editar: {e}"));
        assert_eq!(res.modo, ModoFirma::Contenido);
        assert!(!res.sin_letra);
        assert_eq!(reabrir(&editado, c.contrasena), info.page_count, "{nombre}: editado");
        let m2 = Engine::start();
        let id2 = abrir(&m2, &editado, c.contrasena);
        assert!(!m2.search(id2, TEXTO_NUEVO).unwrap().is_empty(), "{nombre}: el cuadro de texto no se encuentra");
    }
    if c.firmado || c.restringido {
        assert!(!editado.exists(), "{nombre}: quedó un archivo a medias");
    }

    // Una marca (resaltado) sí se puede en un firmado: va en un guardado incremental.
    if c.firmado {
        let marcado = dir.path().join("marcado.pdf");
        let ed = Ediciones {
            marcas: vec![Marca::Rectangulo {
                pagina: 0,
                rect: RectPt { x0: 60.0, y0: 60.0, x1: 300.0, y1: 120.0 },
                color: [0, 0, 255],
                grosor: 2.0,
                opacidad: 1.0,
            }],
            ..Default::default()
        };
        assert_eq!(m.editar(id, ed, marcado.clone()).unwrap().modo, ModoFirma::Incremental);
        assert_eq!(reabrir(&marcado, None), info.page_count);
    }

    // El original no cambió con nada de lo anterior.
    assert_eq!(std::fs::read(&ruta).unwrap(), std::fs::read(ruta_original).unwrap(), "{nombre}: el original cambió");
}

#[test]
fn humo_firmado() {
    let c = Caso { archivo: "firmado.pdf", palabra: Some("arriendo"), paginas: 3, firmado: true, ..Default::default() };
    humo(&c, &corpus(c.archivo));
}

#[test]
fn humo_cifrado() {
    let c = Caso { archivo: "cifrado.pdf", contrasena: Some(CONTRASENA), palabra: Some("arriendo"), paginas: 3, ..Default::default() };
    humo(&c, &corpus(c.archivo));
}

#[test]
fn humo_restringido() {
    let c = Caso { archivo: "restringido.pdf", palabra: Some("arriendo"), paginas: 3, restringido: true, ..Default::default() };
    humo(&c, &corpus(c.archivo));
}

#[test]
fn humo_escaneado() {
    let c = Caso { archivo: "escaneado.pdf", palabra: None, paginas: 2, escaneado: true, ..Default::default() };
    humo(&c, &corpus(c.archivo));
}

#[test]
fn humo_formulario() {
    let c = Caso { archivo: "formulario.pdf", palabra: Some("solicitud"), paginas: 1, campo_firma: true, ..Default::default() };
    humo(&c, &corpus(c.archivo));
}

#[test]
fn humo_pdfa() {
    let c = Caso { archivo: "pdfa.pdf", palabra: Some("conservación"), paginas: 2, con_indice: true, ..Default::default() };
    humo(&c, &corpus(c.archivo));
    // Es un PDF/A-2b de verdad (lo declara su XMP).
    let bytes = std::fs::read(corpus(c.archivo)).unwrap();
    assert!(common::contar(&bytes, b"<pdfaid:part>2</pdfaid:part>") + common::contar(&bytes, b"pdfaid:part=\"2\"") >= 1);
}

#[test]
fn humo_girado() {
    let c = Caso { archivo: "girado.pdf", palabra: Some("girada"), paginas: 2, rotaciones: Some(&[90, 270]), ..Default::default() };
    humo(&c, &corpus(c.archivo));
}

#[test]
fn humo_indice() {
    let c = Caso { archivo: "indice.pdf", palabra: Some("dos"), paginas: 3, con_indice: true, ..Default::default() };
    humo(&c, &corpus(c.archivo));
}

#[test]
fn humo_500_paginas() {
    let textos: Vec<String> = (1..=500).map(|i| format!("Hoja {i} del contrato largo")).collect();
    let refs: Vec<&str> = textos.iter().map(String::as_str).collect();
    let (_dir, ruta) = common::escribir_tmp("largo.pdf", &common::pdf_con_texto(&refs));
    let c = Caso { archivo: "largo.pdf", palabra: Some("contrato"), paginas: 500, ..Default::default() };
    humo(&c, &ruta);
}

/// Los archivos del corpus no cambian por accidente: existen, son chicos y pasan `qpdf --check`.
#[test]
fn corpus_completo_y_chico() {
    let archivos = ["firmado", "cifrado", "restringido", "escaneado", "formulario", "pdfa", "girado", "indice"];
    let mut total = 0;
    for a in archivos {
        let ruta = corpus(&format!("{a}.pdf"));
        let largo = std::fs::metadata(&ruta).unwrap_or_else(|e| panic!("{a}.pdf: {e}")).len();
        assert!(largo < 200 * 1024, "{a}.pdf pesa {largo} bytes");
        total += largo;
        comprobar_qpdf(&ruta, (a == "cifrado").then_some(CONTRASENA));
    }
    assert!(total < 2 * 1024 * 1024);
}

/// Arma los PDF del corpus que salen de los generadores de las pruebas (`scripts/corpus.sh` hace el resto con qpdf,
/// LibreOffice y la PKI de prueba). `NCS_CORPUS_SALIDA`: carpeta donde escribirlos.
#[test]
#[ignore = "solo para regenerar el corpus (scripts/corpus.sh)"]
fn generar_corpus() {
    let salida = PathBuf::from(std::env::var_os("NCS_CORPUS_SALIDA").expect("falta NCS_CORPUS_SALIDA"));
    std::fs::create_dir_all(&salida).unwrap();
    let escribir = |n: &str, b: &[u8]| std::fs::write(salida.join(n), b).unwrap();
    // Base de `cifrado`, `restringido` y `firmado` (el script la borra al terminar).
    escribir(
        "base.pdf",
        &common::pdf_con_texto(&["Contrato de arriendo", "Cláusula segunda: el arriendo se paga el día 5", "Firma del arrendatario"]),
    );
    escribir("indice.pdf", &common::pdf_con_indice());
    escribir("girado.pdf", &common::pdf_paginas_giradas(&[("Hoja girada a 90", 90), ("Hoja girada a 270", 270)]));
    escribir("formulario.pdf", &common::pdf_formulario());

    // Escaneado: las páginas de un PDF con texto dibujadas y vueltas a armar como solo imágenes.
    let tmp = tempfile::tempdir().unwrap();
    let texto = tmp.path().join("texto.pdf");
    std::fs::write(&texto, common::pdf_con_texto(&["Acta escaneada", "Segunda hoja escaneada"])).unwrap();
    let m = Engine::start();
    let id = m.open(&texto).unwrap().id;
    let mut pngs = Vec::new();
    for p in 0..2 {
        let ruta = tmp.path().join(format!("hoja-{p}.png"));
        std::fs::write(&ruta, m.render(id, p, 1.0).unwrap().png).unwrap();
        pngs.push(ruta);
    }
    assert_eq!(imagenes_a_pdf(&pngs, &salida.join("escaneado.pdf"), &mut sin_avance()).unwrap(), 2);
}
