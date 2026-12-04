// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Comandos de conversión: PDF a Word, texto e imágenes; imágenes y documentos de oficina a PDF.
//! Corren fuera del hilo del motor (sobre una copia propia, `Fuente`), de a una por vez, con avance por un
//! `Channel` y cancelables.

use crate::{heic, libreoffice};
use ncs_pdf_core::{a_imagenes, a_texto, a_word, imagenes_a_pdf, DocId, Engine, EngineError, Fuente, OpcionesImagenes};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

/// Cuánto se espera a LibreOffice antes de cortarlo.
const LIMITE_LIBREOFFICE: Duration = Duration::from_secs(180);

/// Progreso que ve la interfaz.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Avance {
    pub hecho: u64,
    pub total: u64,
}

/// Error de una conversión; llega a la interfaz como `{tipo, detalle}`.
#[derive(Serialize, Debug)]
#[serde(tag = "tipo", content = "detalle")]
pub enum ErrorConversion {
    Cancelado,
    /// Ya hay otra conversión en curso.
    Ocupado,
    SinLibreOffice,
    LibreOffice(String),
    TiempoAgotado,
    /// La función no existe en este sistema operativo.
    NoDisponible,
    /// Falló la descarga de LibreOffice.
    Descarga(String),
    /// Lo bajado no es lo esperado (tamaño, suma o firma) y se descartó.
    Verificacion(String),
    Motor(EngineError),
}

/// Estado de Tauri: a lo sumo una conversión a la vez; guarda su bandera de cancelación.
#[derive(Default, Clone)]
pub struct Conversion(Arc<Mutex<Option<Arc<AtomicBool>>>>);

/// Mientras vive, la conversión está en curso; al soltarla se libera el lugar (también ante error o pánico).
pub struct Guardia {
    estado: Conversion,
    cancelar: Arc<AtomicBool>,
}

impl Guardia {
    pub fn cancelar(&self) -> &AtomicBool {
        &self.cancelar
    }
}

impl Drop for Guardia {
    fn drop(&mut self) {
        *self.estado.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

impl Conversion {
    /// Reserva el lugar o devuelve `Ocupado`.
    pub fn iniciar(&self) -> Result<Guardia, ErrorConversion> {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_some() {
            return Err(ErrorConversion::Ocupado);
        }
        let cancelar = Arc::new(AtomicBool::new(false));
        *g = Some(cancelar.clone());
        Ok(Guardia { estado: self.clone(), cancelar })
    }

    #[cfg(test)]
    /// Corre `f` con el lugar reservado, dándole la bandera de cancelación.
    pub fn ejecutar<R>(&self, f: impl FnOnce(&AtomicBool) -> Result<R, ErrorConversion>) -> Result<R, ErrorConversion> {
        let g = self.iniciar()?;
        f(g.cancelar())
    }

    /// Pide cortar la conversión en curso (si hay).
    pub fn cancelar(&self) {
        if let Some(b) = self.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            b.store(true, Ordering::SeqCst);
        }
    }
}

/// El callback de avance del núcleo: manda el avance y devuelve `false` si se canceló.
pub fn avance_de<'a>(cancelar: &'a AtomicBool, enviar: &'a mut dyn FnMut(Avance)) -> impl FnMut(u32, u32) -> bool + 'a {
    move |hecho, total| {
        enviar(Avance { hecho: hecho as u64, total: total as u64 });
        !cancelar.load(Ordering::SeqCst)
    }
}

pub fn imagenes(f: &Fuente, o: &OpcionesImagenes, cancelar: &AtomicBool, enviar: &mut dyn FnMut(Avance)) -> Result<Vec<PathBuf>, ErrorConversion> {
    Ok(a_imagenes(f, o, &mut avance_de(cancelar, enviar))?)
}

/// Los de `nombres` que ya existen en `carpeta`.
pub fn existentes(carpeta: &Path, nombres: &[String]) -> Vec<String> {
    nombres.iter().filter(|n| carpeta.join(n).exists()).cloned().collect()
}

#[derive(Debug, PartialEq)]
pub enum Origen {
    Imagenes,
    Oficina,
}

const EXT_IMAGEN: [&str; 7] = ["png", "jpg", "jpeg", "tif", "tiff", "heic", "heif"];
const EXT_OFICINA: [&str; 10] = ["doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "ppt", "pptx", "odp"];

fn extension(r: &Path) -> String {
    r.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn es_heic(r: &Path) -> bool {
    matches!(extension(r).as_str(), "heic" | "heif")
}

/// Todas imágenes, o un solo documento de oficina. Una lista vacía y cualquier otra mezcla: `FormatoNoAdmitido`.
pub fn clasificar(rutas: &[PathBuf]) -> Result<Origen, ErrorConversion> {
    let no = |s: String| ErrorConversion::Motor(EngineError::FormatoNoAdmitido(s));
    if rutas.is_empty() {
        return Err(no("ningún archivo".into()));
    }
    let nombre = |r: &Path| r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if rutas.iter().all(|r| EXT_IMAGEN.contains(&extension(r).as_str())) {
        return Ok(Origen::Imagenes);
    }
    if rutas.len() == 1 && EXT_OFICINA.contains(&extension(&rutas[0]).as_str()) {
        return Ok(Origen::Oficina);
    }
    let culpable = rutas.iter().find(|r| !EXT_IMAGEN.contains(&extension(r).as_str())).unwrap_or(&rutas[0]);
    Err(no(nombre(culpable)))
}

/// Imágenes u oficina a PDF. `datos`: carpeta de datos de la app; `aplicaciones`: raíz donde mirar LibreOffice.
pub fn a_pdf_desde(rutas: &[PathBuf], destino: &Path, datos: &Path, aplicaciones: &Path, cancelar: &AtomicBool, enviar: &mut dyn FnMut(Avance)) -> Result<(), ErrorConversion> {
    match clasificar(rutas)? {
        Origen::Oficina => {
            let (soffice, _) = libreoffice::ubicar(datos, aplicaciones).ok_or(if cfg!(target_os = "macos") { ErrorConversion::SinLibreOffice } else { ErrorConversion::NoDisponible })?;
            enviar(Avance { hecho: 0, total: 1 });
            libreoffice::a_pdf(&soffice, &datos.join("libreoffice-perfil"), &rutas[0], destino, LIMITE_LIBREOFFICE, cancelar)?;
            enviar(Avance { hecho: 1, total: 1 });
            Ok(())
        }
        Origen::Imagenes => {
            // Las HEIC pasan antes a JPG en una carpeta temporal que se borra siempre.
            let temporal = libreoffice::carpeta_temporal("ncs-pdf-heic").map_err(|e| ErrorConversion::Motor(EngineError::Escritura(e.to_string())))?;
            let r = (|| {
                let mut listas = Vec::with_capacity(rutas.len());
                for (i, r) in rutas.iter().enumerate() {
                    if cancelar.load(Ordering::SeqCst) {
                        return Err(ErrorConversion::Cancelado);
                    }
                    if es_heic(r) {
                        // `sips` tarda: el avance muestra qué archivo se prepara (después, al armar el PDF, vuelve a contar).
                        enviar(Avance { hecho: i as u64, total: rutas.len() as u64 });
                        let jpg = temporal.join(format!("{i}.jpg"));
                        heic::a_jpg(r, &jpg)?;
                        listas.push(jpg);
                    } else {
                        listas.push(r.clone());
                    }
                }
                imagenes_a_pdf(&listas, destino, &mut avance_de(cancelar, enviar))?;
                Ok(())
            })();
            let _ = std::fs::remove_dir_all(&temporal);
            r
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoLibreOffice {
    pub disponible: bool,
    /// `"aplicaciones"` o `"descargado"`.
    pub origen: Option<String>,
    pub puede_descargar: bool,
    pub tamano_mb: u32,
}

/// Dónde mira la app si hay un LibreOffice instalado por el usuario.
fn aplicaciones() -> PathBuf {
    #[cfg(target_os = "macos")]
    return PathBuf::from("/Applications");
    #[cfg(not(target_os = "macos"))]
    PathBuf::new()
}

fn datos_app(app: &AppHandle) -> Result<PathBuf, ErrorConversion> {
    app.path().data_dir().map(|d| d.join("NCS PDF")).map_err(|e| ErrorConversion::Motor(EngineError::Internal(e.to_string())))
}

fn en_bloqueo<R: Send + 'static>(f: impl FnOnce() -> Result<R, ErrorConversion> + Send + 'static) -> impl std::future::Future<Output = Result<R, ErrorConversion>> {
    let h = tauri::async_runtime::spawn_blocking(f);
    async move { h.await.map_err(|e| ErrorConversion::Motor(EngineError::Internal(e.to_string())))? }
}

/// La copia propia del documento, tomada en el hilo del motor (rápido).
async fn fuente(motor: &Engine, id: DocId) -> Result<Fuente, ErrorConversion> {
    let m = motor.clone();
    en_bloqueo(move || Ok(m.fuente(id)?)).await
}

#[tauri::command]
pub async fn convertir_a_word(motor: State<'_, Engine>, estado: State<'_, Conversion>, id: DocId, destino: String, avance: Channel<Avance>) -> Result<(), ErrorConversion> {
    let guardia = estado.iniciar()?;
    let f = fuente(&motor, id).await?;
    en_bloqueo(move || {
        let _g = &guardia;
        Ok(a_word(&f, Path::new(&destino), &mut avance_de(guardia.cancelar(), &mut |a| {
            let _ = avance.send(a);
        }))?)
    })
    .await
}

#[tauri::command]
pub async fn convertir_a_texto(motor: State<'_, Engine>, estado: State<'_, Conversion>, id: DocId, destino: String, avance: Channel<Avance>) -> Result<usize, ErrorConversion> {
    let guardia = estado.iniciar()?;
    let f = fuente(&motor, id).await?;
    en_bloqueo(move || {
        Ok(a_texto(&f, Path::new(&destino), &mut avance_de(guardia.cancelar(), &mut |a| {
            let _ = avance.send(a);
        }))?)
    })
    .await
}

#[tauri::command]
pub async fn convertir_a_imagenes(motor: State<'_, Engine>, estado: State<'_, Conversion>, id: DocId, opciones: OpcionesImagenes, avance: Channel<Avance>) -> Result<Vec<String>, ErrorConversion> {
    let guardia = estado.iniciar()?;
    let f = fuente(&motor, id).await?;
    en_bloqueo(move || {
        let rutas = imagenes(&f, &opciones, guardia.cancelar(), &mut |a| {
            let _ = avance.send(a);
        })?;
        Ok(rutas.into_iter().map(|r| r.to_string_lossy().into_owned()).collect())
    })
    .await
}

#[tauri::command]
pub fn archivos_existentes(carpeta: String, nombres: Vec<String>) -> Vec<String> {
    existentes(Path::new(&carpeta), &nombres)
}

#[tauri::command]
pub async fn convertir_a_pdf(app: AppHandle, estado: State<'_, Conversion>, rutas: Vec<String>, destino: String, avance: Channel<Avance>) -> Result<(), ErrorConversion> {
    let guardia = estado.iniciar()?;
    let datos = datos_app(&app)?;
    let rutas: Vec<PathBuf> = rutas.into_iter().map(PathBuf::from).collect();
    en_bloqueo(move || {
        a_pdf_desde(&rutas, Path::new(&destino), &datos, &aplicaciones(), guardia.cancelar(), &mut |a| {
            let _ = avance.send(a);
        })
    })
    .await
}

#[tauri::command]
pub fn cancelar_conversion(estado: State<'_, Conversion>) {
    estado.cancelar();
}

#[tauri::command]
pub fn estado_libreoffice(app: AppHandle) -> Result<EstadoLibreOffice, ErrorConversion> {
    let u = libreoffice::ubicar(&datos_app(&app)?, &aplicaciones());
    let paquete = libreoffice::descarga::paquete();
    Ok(EstadoLibreOffice {
        disponible: u.is_some(),
        origen: u.map(|(_, o)| o.to_string()),
        puede_descargar: paquete.is_some(),
        tamano_mb: paquete.map_or(0, |p| p.tamano.div_ceil(1_000_000) as u32),
    })
}

/// Baja e instala LibreOffice. Avance en bytes (`hecho`, `total` = tamaño del paquete); `cancelar_conversion` la corta.
#[tauri::command]
pub async fn descargar_libreoffice(app: AppHandle, estado: State<'_, Conversion>, avance: Channel<Avance>) -> Result<(), ErrorConversion> {
    let guardia = estado.iniciar()?;
    let paquete = libreoffice::descarga::paquete().ok_or(ErrorConversion::NoDisponible)?;
    let datos = datos_app(&app)?;
    en_bloqueo(move || {
        std::fs::create_dir_all(&datos).map_err(|e| ErrorConversion::Descarga(e.to_string()))?;
        let dmg = datos.join(format!("LibreOffice-{}.dmg", paquete.version));
        let cancelar = guardia.cancelar();
        libreoffice::descarga::bajar(paquete.url, paquete.tamano, paquete.sha256, &dmg, &mut |hecho, total| {
            let _ = avance.send(Avance { hecho, total });
            !cancelar.load(Ordering::SeqCst)
        })?;
        libreoffice::descarga::instalar(&dmg, &datos, libreoffice::descarga::EQUIPO_TDF)?;
        Ok(())
    })
    .await
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::{pdf_paginas, png_negro};
    use ncs_pdf_core::{Engine, EngineError, FormatoImagen, OpcionesImagenes};
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    fn abrir_pdf(m: &Engine, dir: &std::path::Path, paginas: usize) -> ncs_pdf_core::DocId {
        let p = dir.join("doc.pdf");
        std::fs::write(&p, pdf_paginas(paginas)).unwrap();
        m.open(&p).unwrap().id
    }

    fn opciones(dir: &std::path::Path) -> OpcionesImagenes {
        OpcionesImagenes { formato: FormatoImagen::Png, ppp: 100, paginas: vec![], carpeta: dir.to_path_buf(), base: "p".into() }
    }

    #[test]
    fn conversion_no_bloquea_el_motor() {
        let d = tempfile::tempdir().unwrap();
        let m = Engine::start();
        let id = abrir_pdf(&m, d.path(), 300);
        let f = m.fuente(id).unwrap();
        let salida = d.path().join("img");
        std::fs::create_dir(&salida).unwrap();
        let o = opciones(&salida);
        let h = std::thread::spawn(move || {
            let no = AtomicBool::new(false);
            imagenes(&f, &o, &no, &mut |_| {})
        });
        std::thread::sleep(Duration::from_millis(100));
        let t = Instant::now();
        m.render(id, 0, 1.0).unwrap();
        assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
        h.join().unwrap().unwrap();
    }

    #[test]
    fn una_a_la_vez() {
        let e = Conversion::default();
        let g = e.iniciar().unwrap();
        assert!(matches!(e.iniciar(), Err(ErrorConversion::Ocupado)));
        drop(g);
        let g2 = e.iniciar().unwrap();
        drop(g2);
        // Un error también libera.
        let r: Result<(), _> = e.ejecutar(|_| Err(ErrorConversion::NoDisponible));
        assert!(r.is_err());
        assert!(e.iniciar().is_ok());
    }

    #[test]
    fn cancelar_corta() {
        let d = tempfile::tempdir().unwrap();
        let m = Engine::start();
        let id = abrir_pdf(&m, d.path(), 300);
        let f = m.fuente(id).unwrap();
        let salida = d.path().join("img");
        std::fs::create_dir(&salida).unwrap();
        let e = Conversion::default();
        let r = e.ejecutar(|cancelar| {
            let mut n = 0;
            imagenes(&f, &opciones(&salida), cancelar, &mut |_| {
                n += 1;
                if n == 3 {
                    e.cancelar();
                }
            })
        });
        assert!(matches!(r, Err(ErrorConversion::Cancelado)), "{r:?}");
        assert_eq!(std::fs::read_dir(&salida).unwrap().count(), 0);
    }

    #[test]
    fn avance_se_envia_y_cancela() {
        let c = AtomicBool::new(false);
        let mut visto = vec![];
        let mut e = |a: Avance| visto.push((a.hecho, a.total));
        let mut f = avance_de(&c, &mut e);
        assert!(f(0, 5));
        c.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(!f(1, 5));
        drop(f);
        assert_eq!(visto, vec![(0, 5), (1, 5)]);
    }

    #[test]
    fn serializa_como_la_interfaz_espera() {
        assert_eq!(serde_json::to_string(&Avance { hecho: 1, total: 2 }).unwrap(), r#"{"hecho":1,"total":2}"#);
        assert_eq!(serde_json::to_string(&ErrorConversion::Ocupado).unwrap(), r#"{"tipo":"Ocupado"}"#);
        assert_eq!(serde_json::to_string(&ErrorConversion::LibreOffice("x".into())).unwrap(), r#"{"tipo":"LibreOffice","detalle":"x"}"#);
        assert!(matches!(ErrorConversion::from(EngineError::Cancelado), ErrorConversion::Cancelado));
        assert!(matches!(ErrorConversion::from(EngineError::Restringido), ErrorConversion::Motor(_)));
        let s = serde_json::to_value(EstadoLibreOffice { disponible: true, origen: Some("aplicaciones".into()), puede_descargar: false, tamano_mb: 0 }).unwrap();
        assert_eq!(s["puedeDescargar"], false);
        assert_eq!(s["tamanoMb"], 0);
    }

    #[test]
    fn lista_los_existentes() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.png"), b"").unwrap();
        let r = existentes(d.path(), &["a.png".into(), "b.png".into()]);
        assert_eq!(r, vec!["a.png".to_string()]);
    }

    #[test]
    fn clasifica_entradas() {
        use std::path::PathBuf;
        let p = |s: &str| PathBuf::from(s);
        assert!(matches!(clasificar(&[p("a.PNG"), p("b.heic"), p("c.jpeg")]), Ok(Origen::Imagenes)));
        assert!(matches!(clasificar(&[p("a.DOCX")]), Ok(Origen::Oficina)));
        for malo in [vec![], vec![p("a.docx"), p("b.docx")], vec![p("a.png"), p("b.docx")], vec![p("a.txt")], vec![p("sin_ext")]] {
            assert!(matches!(clasificar(&malo), Err(ErrorConversion::Motor(EngineError::FormatoNoAdmitido(_)))), "{malo:?}");
        }
    }

    #[test]
    fn imagenes_a_pdf_de_una_png() {
        let d = tempfile::tempdir().unwrap();
        let png = d.path().join("a.png");
        std::fs::write(&png, png_negro(20, 10)).unwrap();
        let destino = d.path().join("s.pdf");
        let e = Conversion::default();
        e.ejecutar(|c| a_pdf_desde(std::slice::from_ref(&png), &destino, &d.path().join("datos"), std::path::Path::new("/no"), c, &mut |_| {})).unwrap();
        let m = Engine::start();
        assert_eq!(m.info(m.open(&destino).unwrap().id).unwrap().page_count, 1);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn heic_a_pdf() {
        let d = tempfile::tempdir().unwrap();
        let png = d.path().join("f.png");
        std::fs::write(&png, png_negro(20, 10)).unwrap();
        let heic = d.path().join("f.heic");
        assert!(std::process::Command::new("sips").args(["-s", "format", "heic"]).arg(&png).arg("--out").arg(&heic).output().unwrap().status.success());
        let destino = d.path().join("s.pdf");
        let e = Conversion::default();
        let mut avances = Vec::new();
        let rutas = [png.clone(), heic.clone()];
        e.ejecutar(|c| a_pdf_desde(&rutas, &destino, &d.path().join("datos"), std::path::Path::new("/no"), c, &mut |a| avances.push((a.hecho, a.total))))
            .unwrap();
        let m = Engine::start();
        assert_eq!(m.info(m.open(&destino).unwrap().id).unwrap().page_count, 2);
        // Antes de pasar la HEIC (la segunda) a JPG ya hay avance, no «Preparando…» hasta el final.
        assert_eq!(avances.first(), Some(&(1, 2)), "{avances:?}");
        assert_eq!(avances.last(), Some(&(2, 2)), "{avances:?}");
    }

    /// A PDF desde muestras reales (HEIC, JPG con EXIF girado, .docx/.xlsx/.pptx con el LibreOffice de /Applications):
    /// `NCS_MUESTRAS=carpeta-con-entradas NCS_SALIDA=carpeta cargo test -p ncs-pdf-app muestras_reales -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn muestras_reales() {
        let (Ok(src), Ok(salida)) = (std::env::var("NCS_MUESTRAS"), std::env::var("NCS_SALIDA")) else { return };
        let (src, salida) = (std::path::PathBuf::from(src), std::path::PathBuf::from(salida));
        std::fs::create_dir_all(&salida).unwrap();
        let datos = tempfile::tempdir().unwrap();
        let casos: [(&str, &[&str]); 7] = [
            ("heic", &["foto.heic"]),
            ("exif", &["exif6.jpg"]),
            ("mezcla", &["rojo.png", "azul.jpg", "foto.heic"]),
            ("docx", &["informe.docx"]),
            ("carta", &["carta.docx"]),
            ("xlsx", &["planilla.xlsx"]),
            ("pptx", &["presentacion.pptx"]),
        ];
        for (nombre, entradas) in casos {
            let rutas: Vec<_> = entradas.iter().map(|e| src.join(e)).collect();
            let destino = salida.join(format!("{nombre}.pdf"));
            let t = Instant::now();
            let r = a_pdf_desde(&rutas, &destino, datos.path(), std::path::Path::new("/Applications"), &AtomicBool::new(false), &mut |_| {});
            println!("{nombre}: {r:?} en {:?}", t.elapsed());
            r.unwrap();
        }
    }
}
