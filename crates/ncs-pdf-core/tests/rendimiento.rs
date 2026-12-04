// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Rendimiento con un PDF grande real: 500 páginas A4 con letras TrueType incrustadas (Liberation Serif y Sans, con
//! negrita y cursiva), una foto por página (100 fotos distintas) e índice de 500 entradas. La muestra se arma con
//! LibreOffice a partir de un `.fodt` generado aquí y se guarda en `~/ncs-build/ncs-pdf/muestras-etapa7/`; sin
//! LibreOffice, las pruebas se saltan con un aviso. Con `NCS_PDF_FOTOS_DISTINTAS=1` la muestra lleva 500 fotos
//! distintas (`grande-500-distintas.pdf`, ~200 MB): el peor caso para la memoria.
//!
//! Se corren a mano, en release:
//! `cargo test --release -p ncs-pdf-core --test rendimiento -- --ignored --nocapture --test-threads=1`

use ncs_pdf_core::{Engine, CACHE_MAX_BYTES};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PAGINAS: usize = 500;

/// Fotos distintas de la muestra (se repiten en orden): 100, o 500 con `NCS_PDF_FOTOS_DISTINTAS=1`.
fn fotos() -> usize {
    if std::env::var_os("NCS_PDF_FOTOS_DISTINTAS").is_some() { PAGINAS } else { 100 }
}

fn nombre_muestra() -> &'static str {
    if fotos() == PAGINAS { "grande-500-distintas" } else { "grande-500" }
}
const SOFFICE: &str = "/Applications/LibreOffice.app/Contents/MacOS/soffice";

/// Tope del spec: desde «abrir» hasta la primera página dibujada.
const TOPE_PRIMERA_MS: u128 = 1000;

/// Escalas que pide la interfaz en una pantalla Retina (devicePixelRatio 2), zoom inicial 1 (`estado.ts`: `zoom: 1`):
/// la página a 1 × 2 y la miniatura a 120 px de ancho (`Miniaturas.tsx`: `ANCHO / width` × 2, con 2 decimales).
const ESCALA_PAGINA: f32 = 2.0;
fn escala_miniatura(ancho_pt: f32) -> f32 {
    ((120.0 / ancho_pt) * 2.0 * 100.0).round() / 100.0
}

// ── Muestra ─────────────────────────────────────────────────────────────────────────────────────────────

fn ruta_muestra() -> PathBuf {
    let home = std::env::var_os("HOME").expect("sin HOME");
    PathBuf::from(home).join(format!("ncs-build/ncs-pdf/muestras-etapa7/{}.pdf", nombre_muestra()))
}

/// La muestra (la arma si no existe). `None`: no se pudo (sin LibreOffice): la prueba se salta.
fn muestra() -> Option<PathBuf> {
    let ruta = ruta_muestra();
    if ruta.exists() {
        return Some(ruta);
    }
    if !Path::new(SOFFICE).exists() {
        eprintln!("aviso: sin {SOFFICE}: no se puede armar la muestra de 500 páginas; se salta la prueba");
        return None;
    }
    std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let fodt = dir.path().join(format!("{}.fodt", nombre_muestra()));
    std::fs::write(&fodt, documento_fodt()).unwrap();
    let perfil = dir.path().join("perfil");
    let t = Instant::now();
    let mut hijo = Command::new(SOFFICE)
        .arg(format!("-env:UserInstallation=file://{}", perfil.display()))
        .args(["--headless", "--norestore", "--convert-to", "pdf", "--outdir"])
        .arg(dir.path())
        .arg(&fodt)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let limite = Instant::now() + Duration::from_secs(900);
    loop {
        if hijo.try_wait().unwrap().is_some() {
            break;
        }
        if Instant::now() > limite {
            let _ = hijo.kill();
            let _ = hijo.wait();
            eprintln!("aviso: LibreOffice no terminó en 900 s; se salta la prueba");
            return None;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let salida = dir.path().join(format!("{}.pdf", nombre_muestra()));
    if !salida.exists() {
        eprintln!("aviso: LibreOffice no produjo la muestra; se salta la prueba");
        return None;
    }
    std::fs::copy(&salida, &ruta).unwrap();
    eprintln!("muestra armada en {:.1} s: {}", t.elapsed().as_secs_f32(), ruta.display());
    Some(ruta)
}

/// Generador pseudoaleatorio (xorshift) para que la muestra sea siempre la misma.
struct Azar(u64);
impl Azar {
    fn sig(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// Una «foto» de 1280 × 960: degradés y ondas con grano, para que el JPG pese como una foto real (~150–300 KB).
fn foto(n: usize) -> Vec<u8> {
    let (w, h) = (1280usize, 960usize);
    let mut azar = Azar(0x9E37_79B9_7F4A_7C15 ^ (n as u64 + 1).wrapping_mul(0x2545_F491_4F6C_DD1D));
    let f = |k: u64| 0.004 + (k % 97) as f32 / 4000.0;
    let (fx, fy, fz) = (f(azar.sig()), f(azar.sig()), f(azar.sig()));
    let base = [(azar.sig() % 200) as f32, (azar.sig() % 200) as f32, (azar.sig() % 200) as f32];
    let mut rgb = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let (xf, yf) = (x as f32, y as f32);
            let ondas = [(xf * fx).sin() * (yf * fy).cos(), (yf * fz + xf * fx * 0.5).sin(), ((xf + yf) * fy).cos()];
            for c in 0..3 {
                let grano = (azar.sig() % 41) as f32 - 20.0;
                let v = base[c] * 0.6 + 50.0 + 60.0 * ondas[c] + yf / h as f32 * 40.0 + grano;
                rgb.push(v.clamp(0.0, 255.0) as u8);
            }
        }
    }
    let mut jpg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpg, 85).encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).unwrap();
    jpg
}

fn base64(datos: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(datos.len().div_ceil(3) * 4);
    for c in datos.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

const PALABRAS: &[&str] = &[
    "contrato", "cláusula", "señor", "año", "información", "período", "gestión", "según", "además", "también",
    "documento", "acuerdo", "partes", "servicio", "condiciones", "obligación", "plazo", "pago", "firma", "anexo",
    "presente", "empresa", "cliente", "proveedor", "entrega", "garantía", "responsabilidad", "datos", "acceso", "uso",
];

fn parrafo(azar: &mut Azar, palabras: usize) -> String {
    let mut s = String::new();
    for i in 0..palabras {
        let p = PALABRAS[(azar.sig() % PALABRAS.len() as u64) as usize];
        if i > 0 {
            s.push(' ');
        }
        match azar.sig() % 23 {
            0 => s.push_str(&format!("<text:span text:style-name=\"Negrita\">{p}</text:span>")),
            1 => s.push_str(&format!("<text:span text:style-name=\"Cursiva\">{p}</text:span>")),
            _ => s.push_str(p),
        }
    }
    s.push('.');
    s
}

/// Documento de LibreOffice en un solo XML: cada página empieza con un título (salto de página antes) que va al
/// índice del PDF, sigue una foto y tres párrafos.
fn documento_fodt() -> String {
    let fotos: Vec<String> = (0..fotos()).map(|n| base64(&foto(n))).collect();
    let mut azar = Azar(42);
    let mut cuerpo = String::new();
    for i in 0..PAGINAS {
        if i % 10 == 0 {
            cuerpo.push_str(&format!(
                "<text:h text:style-name=\"Titulo1\" text:outline-level=\"1\">Capítulo {} — Condiciones generales</text:h>\n",
                i / 10 + 1
            ));
        } else {
            cuerpo.push_str(&format!(
                "<text:h text:style-name=\"Titulo2\" text:outline-level=\"2\">Sección {}.{} — Anexo técnico</text:h>\n",
                i / 10 + 1,
                i % 10
            ));
        }
        cuerpo.push_str(&format!(
            "<text:p text:style-name=\"Foto\"><draw:frame draw:style-name=\"fr1\" draw:name=\"foto{i}\" text:anchor-type=\"as-char\" \
             svg:width=\"14cm\" svg:height=\"10.5cm\"><draw:image><office:binary-data>{}</office:binary-data></draw:image>\
             </draw:frame></text:p>\n",
            fotos[i % fotos.len()]
        ));
        for _ in 0..3 {
            cuerpo.push_str(&format!("<text:p text:style-name=\"Cuerpo\">{}</text:p>\n", parrafo(&mut azar, 70)));
        }
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
 xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
 xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"
 xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0"
 xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"
 xmlns:xlink="http://www.w3.org/1999/xlink"
 xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0"
 office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.text">
<office:font-face-decls>
 <style:font-face style:name="Liberation Serif" svg:font-family="'Liberation Serif'" style:font-family-generic="roman" style:font-pitch="variable"/>
 <style:font-face style:name="Liberation Sans" svg:font-family="'Liberation Sans'" style:font-family-generic="swiss" style:font-pitch="variable"/>
</office:font-face-decls>
<office:styles>
 <style:style style:name="Standard" style:family="paragraph">
  <style:text-properties style:font-name="Liberation Serif" fo:font-size="11pt" fo:language="es" fo:country="ES"/>
 </style:style>
 <style:style style:name="Titulo1" style:family="paragraph" style:parent-style-name="Standard" style:default-outline-level="1">
  <style:paragraph-properties fo:break-before="page" fo:margin-bottom="0.3cm"/>
  <style:text-properties style:font-name="Liberation Sans" fo:font-size="18pt" fo:font-weight="bold"/>
 </style:style>
 <style:style style:name="Titulo2" style:family="paragraph" style:parent-style-name="Standard" style:default-outline-level="2">
  <style:paragraph-properties fo:break-before="page" fo:margin-bottom="0.3cm"/>
  <style:text-properties style:font-name="Liberation Sans" fo:font-size="14pt" fo:font-weight="bold"/>
 </style:style>
 <style:style style:name="Cuerpo" style:family="paragraph" style:parent-style-name="Standard">
  <style:paragraph-properties fo:margin-bottom="0.25cm" fo:text-align="justify"/>
 </style:style>
 <style:style style:name="Foto" style:family="paragraph" style:parent-style-name="Standard">
  <style:paragraph-properties fo:text-align="center" fo:margin-bottom="0.3cm"/>
 </style:style>
 <style:style style:name="Negrita" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style>
 <style:style style:name="Cursiva" style:family="text"><style:text-properties fo:font-style="italic"/></style:style>
</office:styles>
<office:automatic-styles>
 <style:page-layout style:name="pm1">
  <style:page-layout-properties fo:page-width="21cm" fo:page-height="29.7cm" fo:margin-top="2cm" fo:margin-bottom="2cm" fo:margin-left="2cm" fo:margin-right="2cm"/>
 </style:page-layout>
 <style:style style:name="fr1" style:family="graphic"><style:graphic-properties style:wrap="none"/></style:style>
</office:automatic-styles>
<office:master-styles><style:master-page style:name="Standard" style:page-layout-name="pm1"/></office:master-styles>
<office:body><office:text>
{cuerpo}</office:text></office:body>
</office:document>
"#
    )
}

// ── Medidas ─────────────────────────────────────────────────────────────────────────────────────────────

/// Memoria residente del proceso (KB), con `ps`; `None` si no se puede medir.
fn rss_kb() -> Option<u64> {
    let s = Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().ok()?;
    String::from_utf8_lossy(&s.stdout).trim().parse().ok()
}

/// Bytes pedidos a malloc y todavía en uso (lo vivo, sin lo que el sistema aún no recuperó). Solo en macOS.
#[cfg(target_os = "macos")]
fn en_uso_mb() -> String {
    #[repr(C)]
    #[derive(Default)]
    struct Estadistica {
        bloques: u32,
        en_uso: usize,
        maximo: usize,
        reservado: usize,
    }
    unsafe extern "C" {
        fn malloc_zone_statistics(zona: *mut std::ffi::c_void, est: *mut Estadistica);
    }
    let mut e = Estadistica::default();
    // SAFETY: zona nula = todas las zonas; `e` tiene el diseño de `malloc_statistics_t`.
    unsafe { malloc_zone_statistics(std::ptr::null_mut(), &mut e) };
    format!(", malloc en uso {} MB", e.en_uso >> 20)
}
#[cfg(not(target_os = "macos"))]
fn en_uso_mb() -> String {
    String::new()
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// Cada paso de la apertura, uno tras otro y en frío (motor nuevo), para ver cuánto cuesta cada uno.
#[test]
#[ignore]
fn pasos_de_la_apertura() {
    let Some(ruta) = muestra() else { return };
    let motor = Engine::start();
    let t = Instant::now();
    let id = motor.open(&ruta).unwrap().id;
    println!("abrir (lee el archivo + info de las 500 páginas): {:.1} ms", ms(t));
    let t = Instant::now();
    let info = motor.info(id).unwrap();
    println!("info (ya calculada al abrir): {:.1} ms", ms(t));
    assert!(info.page_count as usize >= PAGINAS, "la muestra tiene {} páginas", info.page_count);
    let t = Instant::now();
    let p0 = motor.render(id, 0, ESCALA_PAGINA).unwrap();
    println!("página 0 a escala 2 ({}×{}, PNG {} KB): {:.1} ms", p0.width, p0.height, p0.png.len() / 1024, ms(t));
    let t = Instant::now();
    motor.render(id, 1, ESCALA_PAGINA).unwrap();
    println!("página 1 a escala 2: {:.1} ms", ms(t));
    let em = escala_miniatura(info.pages[0].width);
    let t = Instant::now();
    for i in 0..5 {
        motor.render(id, i, em).unwrap();
    }
    println!("5 miniaturas a escala {em}: {:.1} ms", ms(t));
    let t = Instant::now();
    let indice = motor.outline(id).unwrap();
    let entradas: usize = indice.iter().map(|i| 1 + i.children.len()).sum();
    println!("índice ({entradas} entradas): {:.1} ms", ms(t));
    let t = Instant::now();
    let crudas = motor.firmas_crudas(id).unwrap();
    motor.dss_cantidades(id).unwrap();
    println!("firmas digitales (solo si el PDF tiene; aquí {}): {:.1} ms", crudas.len(), ms(t));
    let t = Instant::now();
    motor.lugares_firma_paginas(id, 0, 3).unwrap();
    println!("lugares de firma, páginas 0–2 (solo en Firmar): {:.1} ms", ms(t));
    let t = Instant::now();
    motor.lugares_firma_paginas(id, 3, 11).unwrap();
    println!("lugares de firma, una tanda de 8 (solo en Firmar): {:.1} ms", ms(t));
    let t = Instant::now();
    motor.lugares_firma_paginas(id, 11, info.page_count).unwrap();
    println!("lugares de firma, el resto del documento: {:.1} ms", ms(t));
}

/// La apertura tal como la hace la interfaz, en frío, y el momento en que la página 0 queda dibujada.
///
/// `cargarEn` (App.tsx) espera `abrir_documento` y después `cargarInfo` espera `info_documento`; con la info,
/// despacha «lista» y en el mismo paso pide el índice (`api.indice`, sin esperarlo), así que llega al motor antes
/// que las imágenes. Al montar, la columna lateral (miniaturas: `Miniaturas.tsx`, alto inicial 600 px → páginas
/// 0–4) está antes que el visor (`Visor.tsx`, alto inicial 800 px → páginas 0–1) en el DOM, y cada `<img>` es un
/// pedido `ncspdf:` atendido en su propio hilo (`spawn_blocking`, main.rs). En Firmar, además, la detección de
/// lugares (efecto de App.tsx) pide las páginas 0–2 y después tandas de 8, una tras otra.
fn apertura_como_la_interfaz(ruta: &Path, firmar: bool) -> f64 {
    let motor = Engine::start();
    let t0 = Instant::now();
    let id = motor.open(ruta).unwrap().id;
    let t_abrir = ms(t0);
    let info = motor.info(id).unwrap();
    let t_info = ms(t0);
    let em = escala_miniatura(info.pages[0].width);
    let n = info.page_count;
    let mut hilos = Vec::new();
    let pedir = |nombre: String, f: Box<dyn FnOnce() + Send>| {
        let h = std::thread::spawn(move || {
            f();
            (nombre, ms(t0))
        });
        // Que lleguen al canal del motor en el orden en que los manda la interfaz.
        std::thread::sleep(Duration::from_micros(300));
        h
    };
    let m = motor.clone();
    hilos.push(pedir("índice".into(), Box::new(move || drop(m.outline(id).unwrap()))));
    for i in 0..5 {
        let m = motor.clone();
        hilos.push(pedir(format!("miniatura {i}"), Box::new(move || drop(m.render(id, i, em).unwrap()))));
    }
    for i in 0..2 {
        let m = motor.clone();
        hilos.push(pedir(format!("página {i}"), Box::new(move || drop(m.render(id, i, ESCALA_PAGINA).unwrap()))));
    }
    if firmar {
        let m = motor.clone();
        hilos.push(pedir(
            "lugares de firma (todo el documento)".into(),
            Box::new(move || {
                m.lugares_firma_paginas(id, 0, 3).unwrap();
                let mut desde = 3;
                while desde < n {
                    m.lugares_firma_paginas(id, desde, (desde + 8).min(n)).unwrap();
                    desde += 8;
                }
            }),
        ));
    }
    let mut fin: Vec<(String, f64)> = hilos.into_iter().map(|h| h.join().unwrap()).collect();
    fin.sort_by(|a, b| a.1.total_cmp(&b.1));
    println!("{}: abrir {t_abrir:.1} ms, info {t_info:.1} ms", if firmar { "Firmar" } else { "Leer" });
    for (nombre, t) in &fin {
        println!("  {nombre}: {t:.1} ms");
    }
    let primera = fin.iter().find(|(n, _)| n == "página 0").unwrap().1;
    println!("  → primera página dibujada a los {primera:.1} ms");
    primera
}

#[test]
#[ignore]
fn primera_pagina_con_la_secuencia_de_la_interfaz() {
    let Some(ruta) = muestra() else { return };
    let mut peor = 0.0f64;
    for _ in 0..3 {
        peor = peor.max(apertura_como_la_interfaz(&ruta, false));
        peor = peor.max(apertura_como_la_interfaz(&ruta, true));
    }
    assert!((peor as u128) < TOPE_PRIMERA_MS, "la primera página tardó {peor:.0} ms (tope {TOPE_PRIMERA_MS} ms)");
}

/// Recorrer las miniaturas de las 500 páginas dos veces, y después las 500 páginas a escala 2.
///
/// Modelo de memoria del motor: el archivo dos veces (la copia propia, `Doc::bytes`, y la de MuPDF) + la caché de
/// PNG (`CACHE_MAX_BYTES`) + la caché de MuPDF (imágenes y letras decodificadas; `FZ_STORE_DEFAULT` = 256 MB, más
/// lo que MuPDF guarda fuera de ella). Topes:
/// - miniaturas: lo que crece desde que se abrió no pasa de `CACHE_MAX_BYTES` + 256 MB de MuPDF + 128 MB de margen
///   (memoria que el sistema todavía no recuperó), y la segunda vuelta no suma (sale de la caché);
/// - páginas: la memoria deja de crecer (la segunda mitad del recorrido no suma más de 32 MB).
#[test]
#[ignore]
fn memoria_al_recorrer_las_miniaturas() {
    let Some(ruta) = muestra() else { return };
    if rss_kb().is_none() {
        eprintln!("aviso: sin `ps`: no se puede medir la memoria; se salta la prueba");
        return;
    }
    let rss = || rss_kb().unwrap() / 1024;
    let archivo_mb = std::fs::metadata(&ruta).unwrap().len() >> 20;
    let antes = rss();
    let motor = Engine::start();
    let id = motor.open(&ruta).unwrap().id;
    let info = motor.info(id).unwrap();
    let em = escala_miniatura(info.pages[0].width);
    let abierto = rss();
    println!("RSS antes {antes} MB; con el PDF abierto ({archivo_mb} MB) {abierto} MB{}", en_uso_mb());
    let mut tras = Vec::new();
    for vuelta in 0..2 {
        let t = Instant::now();
        let mut maximo = 0;
        for i in 0..info.page_count {
            motor.render(id, i, em).unwrap();
            if i % 25 == 0 {
                maximo = maximo.max(rss());
            }
        }
        let r = rss();
        tras.push(r.max(maximo));
        println!("miniaturas, vuelta {vuelta}: {:.1} s, RSS {r} MB (máximo {} MB){}", t.elapsed().as_secs_f32(), r.max(maximo), en_uso_mb());
    }
    let t = Instant::now();
    let mut mitad = 0;
    let mut maximo = 0;
    for i in 0..info.page_count {
        motor.render(id, i, ESCALA_PAGINA).unwrap();
        if i % 50 == 0 {
            let r = rss();
            maximo = maximo.max(r);
            println!("  página {i}: RSS {r} MB{}", en_uso_mb());
        }
        if i == info.page_count / 2 {
            mitad = rss();
        }
    }
    let fin = rss();
    maximo = maximo.max(fin);
    println!("páginas a escala 2: {:.1} s, RSS {fin} MB (máximo {maximo} MB){}", t.elapsed().as_secs_f32(), en_uso_mb());

    let tope_miniaturas = (CACHE_MAX_BYTES >> 20) as u64 + 256 + 128;
    println!("miniaturas: crecieron {} MB (tope {tope_miniaturas} MB)", tras[0].saturating_sub(abierto));
    assert!(tras[0] - abierto.min(tras[0]) < tope_miniaturas, "las miniaturas sumaron {} MB", tras[0] - abierto);
    assert!(tras[1] <= tras[0] + 32, "la segunda vuelta de miniaturas creció: {} → {} MB", tras[0], tras[1]);
    assert!(maximo <= mitad + 32, "la memoria siguió creciendo al recorrer las páginas: {mitad} MB a la mitad, {maximo} MB al final");
}
