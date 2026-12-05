// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Comandos que la interfaz llama con `invoke`. El motor bloquea, así que cada llamada va a un hilo aparte.

use crate::firmas::{Biblioteca, FirmaGuardada};
use ncs_pdf_core::{
    BloqueTexto, DocId, DocInfo, Ediciones, Engine, EngineError, Estampa, LugarFirma, ModoFirma, OpenOutcome, OutlineItem, PaginaRef, RectPt, ResultadoEdicion, SearchHit,
    TextoFecha,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::State;

/// ¿La interfaz tiene cambios sin guardar? La marca la interfaz; la usa la salida de la app (Dock, ⌘Q del sistema).
/// `pedida`: ya se le pidió a la interfaz que pregunte (un segundo pedido sale igual).
#[derive(Default)]
pub struct HayCambios {
    pub hay: AtomicBool,
    pub pedida: AtomicBool,
}

/// La interfaz avisa si hay cambios sin guardar. También significa «ya contesté»: libera un pedido pendiente.
#[tauri::command]
pub fn marcar_cambios(estado: State<'_, HayCambios>, hay: bool) {
    estado.hay.store(hay, Ordering::SeqCst);
    estado.pedida.store(false, Ordering::SeqCst);
}

/// Impedir la salida si hay cambios y la pidió el usuario (sin código), salvo que ya haya un pedido sin
/// contestar: entonces se sale (la app nunca queda trabada si la interfaz no responde). Con código, la pidió
/// la app después de que el usuario confirmó descartar.
pub fn impedir_salida(hay_cambios: bool, codigo: Option<i32>, ya_pedida: bool) -> bool {
    hay_cambios && codigo.is_none() && !ya_pedida
}

#[tauri::command]
pub fn existe(ruta: String) -> bool {
    existe_ruta(Path::new(&ruta))
}

pub(crate) fn existe_ruta(ruta: &Path) -> bool {
    ruta.exists()
}

/// Archivos que macOS pidió abrir (Finder, «Abrir con…») antes de que la interfaz estuviera lista.
#[derive(Default)]
pub struct Pendientes(pub Mutex<Vec<String>>);

async fn en_hilo<R: Send + 'static>(
    motor: &Engine,
    f: impl FnOnce(Engine) -> Result<R, EngineError> + Send + 'static,
) -> Result<R, EngineError> {
    let motor = motor.clone();
    tauri::async_runtime::spawn_blocking(move || f(motor))
        .await
        .map_err(|e| EngineError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn abrir_documento(motor: State<'_, Engine>, ruta: String) -> Result<OpenOutcome, EngineError> {
    en_hilo(&motor, move |m| m.open(&PathBuf::from(ruta))).await
}

#[tauri::command]
pub async fn desbloquear(motor: State<'_, Engine>, id: DocId, contrasena: String) -> Result<bool, EngineError> {
    en_hilo(&motor, move |m| m.unlock(id, &contrasena)).await
}

#[tauri::command]
pub async fn info_documento(motor: State<'_, Engine>, id: DocId) -> Result<DocInfo, EngineError> {
    en_hilo(&motor, move |m| m.info(id)).await
}

#[tauri::command]
pub async fn buscar(motor: State<'_, Engine>, id: DocId, texto: String) -> Result<Vec<SearchHit>, EngineError> {
    en_hilo(&motor, move |m| m.search(id, &texto)).await
}

#[tauri::command]
pub async fn indice(motor: State<'_, Engine>, id: DocId) -> Result<Vec<OutlineItem>, EngineError> {
    en_hilo(&motor, move |m| m.outline(id)).await
}

#[tauri::command]
pub async fn cerrar_documento(motor: State<'_, Engine>, id: DocId) -> Result<(), EngineError> {
    en_hilo(&motor, move |m| {
        m.close(id);
        Ok(())
    })
    .await
}

/// Abre el diálogo de impresión del sistema para el documento `id`.
#[tauri::command]
pub async fn imprimir(
    motor: State<'_, Engine>,
    ventana: tauri::WebviewWindow,
    id: DocId,
    contrasena: Option<String>,
) -> Result<(), String> {
    // Errores: códigos que traduce la interfaz (`mensajeImpresion`).
    let bytes = en_hilo(&motor, move |m| m.bytes(id)).await.map_err(|_| "Documento".to_string())?;
    crate::imprimir::imprimir_pdf(bytes, contrasena, &ventana)
}

/// Guarda el documento `id` tal como se abrió (byte a byte) en `destino`.
#[tauri::command]
pub async fn guardar_copia(motor: State<'_, Engine>, id: DocId, destino: String) -> Result<(), EngineError> {
    en_hilo(&motor, move |m| m.guardar_copia(id, PathBuf::from(destino))).await
}

/// Guarda la receta `paginas` como un PDF nuevo en `destino` (escritura atómica).
#[tauri::command]
pub async fn componer(motor: State<'_, Engine>, paginas: Vec<PaginaRef>, destino: String) -> Result<(), EngineError> {
    en_hilo(&motor, move |m| m.componer(paginas, PathBuf::from(destino))).await
}

/// Resultado de separar: las partes escritas (en orden) y, si una falló, el error. Las anteriores quedan.
#[derive(Debug, serde::Serialize)]
pub struct Separado {
    pub rutas: Vec<String>,
    pub error: Option<EngineError>,
}

/// Guarda cada grupo como `<base>-parte-<n>.pdf` en `carpeta`, sin pisar archivos.
#[tauri::command]
pub async fn separar(
    motor: State<'_, Engine>,
    grupos: Vec<Vec<PaginaRef>>,
    carpeta: String,
    base: String,
) -> Result<Separado, EngineError> {
    en_hilo(&motor, move |m| Ok(separar_en(&m, grupos, Path::new(&carpeta), &base))).await
}

pub(crate) fn separar_en(motor: &Engine, grupos: Vec<Vec<PaginaRef>>, carpeta: &Path, base: &str) -> Separado {
    let total = grupos.len();
    let mut rutas = Vec::with_capacity(total);
    for (i, grupo) in grupos.into_iter().enumerate() {
        let destino = nombre_libre(carpeta, base, i + 1, total);
        if let Err(e) = motor.componer(grupo, destino.clone()) {
            return Separado { rutas, error: Some(e) };
        }
        rutas.push(destino.to_string_lossy().into_owned());
    }
    Separado { rutas, error: None }
}

/// `<base>-parte-<n>.pdf` con `n` rellenado según el ancho de `total`; si existe, agrega ` (2)`, ` (3)`…
pub(crate) fn nombre_libre(carpeta: &Path, base: &str, n: usize, total: usize) -> PathBuf {
    let ancho = total.max(1).to_string().len();
    let raiz = format!("{base}-parte-{n:0ancho$}");
    let mut ruta = carpeta.join(format!("{raiz}.pdf"));
    let mut k = 2;
    while ruta.exists() {
        ruta = carpeta.join(format!("{raiz} ({k}).pdf"));
        k += 1;
    }
    ruta
}

/// Lugares donde parece que va una firma en las páginas `[desde, hasta)`, en coordenadas de vista. La interfaz
/// los pide de a pocas páginas (primero las visibles) para no frenar el dibujo de las páginas.
#[tauri::command]
pub async fn lugares_firma(motor: State<'_, Engine>, id: DocId, desde: u32, hasta: u32) -> Result<Vec<LugarFirma>, EngineError> {
    en_hilo(&motor, move |m| m.lugares_firma_paginas(id, desde, hasta)).await
}

#[tauri::command]
pub fn firmas_listar(firmas: State<'_, Biblioteca>) -> Vec<FirmaGuardada> {
    firmas.listar()
}

/// Guarda una firma dibujada en el lienzo (PNG con transparencia).
#[tauri::command]
pub async fn firmas_guardar_dibujo(
    motor: State<'_, Engine>,
    firmas: State<'_, Biblioteca>,
    nombre: String,
    png: Vec<u8>,
) -> Result<FirmaGuardada, EngineError> {
    let img = en_hilo(&motor, move |m| m.preparar_imagen(png, false)).await?;
    firmas.guardar(&nombre, "dibujada", &img.png, img.ancho, img.alto)
}

/// Importa una imagen PNG o JPG (firma escaneada o timbre) a la biblioteca.
#[tauri::command]
pub async fn firmas_importar(
    motor: State<'_, Engine>,
    firmas: State<'_, Biblioteca>,
    ruta: String,
    nombre: String,
    quitar_fondo: bool,
) -> Result<FirmaGuardada, EngineError> {
    let bytes = std::fs::read(&ruta).map_err(|_| EngineError::NotFound)?;
    let img = en_hilo(&motor, move |m| m.preparar_imagen(bytes, quitar_fondo)).await?;
    firmas.guardar(&nombre, "imagen", &img.png, img.ancho, img.alto)
}

#[tauri::command]
pub fn firmas_renombrar(firmas: State<'_, Biblioteca>, id: String, nombre: String) -> Result<FirmaGuardada, EngineError> {
    firmas.renombrar(&id, &nombre)
}

#[tauri::command]
pub fn firmas_borrar(firmas: State<'_, Biblioteca>, id: String) -> Result<(), EngineError> {
    firmas.borrar(&id)
}

/// Una firma colocada, tal como la manda la interfaz: qué firma de la biblioteca y dónde.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct EstampaUi {
    pub pagina: u32,
    pub rect: RectPt,
    pub firma: String,
    /// Giro en grados, horario como se ve, alrededor del centro de `rect` (0 si no viene).
    #[serde(default)]
    pub rotacion: f32,
}

/// Arma las imágenes (cada firma distinta una sola vez) y las estampas con su índice.
pub(crate) fn preparar_estampas(
    firmas: &Biblioteca,
    estampas: &[EstampaUi],
) -> Result<(Vec<Vec<u8>>, Vec<Estampa>), EngineError> {
    let mut ids: Vec<&str> = Vec::new();
    let mut imagenes = Vec::new();
    let mut salida = Vec::with_capacity(estampas.len());
    for e in estampas {
        let i = match ids.iter().position(|x| *x == e.firma) {
            Some(i) => i,
            None => {
                imagenes.push(firmas.png(&e.firma)?);
                ids.push(&e.firma);
                ids.len() - 1
            }
        };
        salida.push(Estampa { pagina: e.pagina, rect: e.rect, imagen: i, rotacion: e.rotacion });
    }
    Ok((imagenes, salida))
}

/// Guarda en `destino` una copia firmada del documento `id`.
#[tauri::command]
pub async fn firmar(
    motor: State<'_, Engine>,
    firmas: State<'_, Biblioteca>,
    id: DocId,
    estampas: Vec<EstampaUi>,
    textos: Vec<TextoFecha>,
    destino: String,
) -> Result<ModoFirma, EngineError> {
    let (imagenes, estampas) = preparar_estampas(&firmas, &estampas)?;
    en_hilo(&motor, move |m| m.estampar(id, imagenes, estampas, textos, PathBuf::from(destino))).await
}

/// Los bloques de texto de la página `pagina` (coordenadas de vista), para editarlos.
#[tauri::command]
pub async fn bloques_texto(motor: State<'_, Engine>, id: DocId, pagina: u32) -> Result<Vec<BloqueTexto>, EngineError> {
    en_hilo(&motor, move |m| m.bloques_texto(id, pagina)).await
}

/// Color de fondo (RGB) alrededor de `rect`, para que la tapa no se note.
#[tauri::command]
pub async fn color_fondo(motor: State<'_, Engine>, id: DocId, pagina: u32, rect: RectPt) -> Result<[u8; 3], EngineError> {
    en_hilo(&motor, move |m| m.color_fondo(id, pagina, rect)).await
}

/// Cuadriláteros del texto entre los puntos `a` y `b` (vista), para resaltar, subrayar o tachar.
#[tauri::command]
pub async fn seleccion_texto(
    motor: State<'_, Engine>,
    id: DocId,
    pagina: u32,
    a: (f32, f32),
    b: (f32, f32),
) -> Result<Vec<[f32; 8]>, EngineError> {
    en_hilo(&motor, move |m| m.seleccion_texto(id, pagina, a, b)).await
}

pub(crate) fn editar_en(
    motor: &Engine,
    id: DocId,
    ediciones: Ediciones,
    destino: PathBuf,
) -> Result<ResultadoEdicion, EngineError> {
    motor.editar(id, ediciones, destino)
}

/// Guarda en `destino` una copia con las ediciones. Los errores `Firmado`, `Restringido`, `BloqueCambio` y
/// `Certificado` llegan a la interfaz con su `tipo` para que los explique.
#[tauri::command]
pub async fn editar(
    motor: State<'_, Engine>,
    id: DocId,
    ediciones: Ediciones,
    destino: String,
) -> Result<ResultadoEdicion, EngineError> {
    en_hilo(&motor, move |m| editar_en(&m, id, ediciones, PathBuf::from(destino))).await
}

/// Devuelve (y vacía) los archivos que el sistema pidió abrir antes de que la interfaz escuchara.
#[tauri::command]
pub fn archivos_pendientes(pendientes: State<'_, Pendientes>) -> Vec<String> {
    std::mem::take(&mut *pendientes.0.lock().unwrap())
}

/// PDF pasados como argumentos (Windows/Linux abren así los archivos asociados; en Mac sirve para pruebas).
pub fn pdfs_de_argumentos(args: impl IntoIterator<Item = String>) -> Vec<String> {
    let cwd = std::env::current_dir().unwrap_or_default();
    pdfs_de_argumentos_en(args, &cwd)
}

/// Como `pdfs_de_argumentos`, con las rutas relativas resueltas contra `cwd` (la carpeta de la instancia que las
/// recibió: con `single-instance`, la de la segunda). Acepta también URL `file://` (algunos escritorios de Linux).
pub fn pdfs_de_argumentos_en(args: impl IntoIterator<Item = String>, cwd: &Path) -> Vec<String> {
    args.into_iter()
        .skip(1)
        .filter_map(|a| {
            let p = if a.starts_with("file://") { url::Url::parse(&a).ok()?.to_file_path().ok()? } else { PathBuf::from(&a) };
            let p = if p.is_relative() { cwd.join(p) } else { p };
            (p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))).then(|| p.to_string_lossy().into_owned())
        })
        .collect()
}

/// Sistema operativo (`macos`, `windows` o `linux`): la interfaz decide qué funciones ofrece.
#[tauri::command]
pub fn plataforma() -> &'static str {
    std::env::consts::OS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carpeta(nombre: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ncspdf-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn nombre_libre_numera_con_ceros() {
        let dir = carpeta("ceros");
        assert_eq!(nombre_libre(&dir, "x", 3, 12), dir.join("x-parte-03.pdf"));
        assert_eq!(nombre_libre(&dir, "x", 3, 9), dir.join("x-parte-3.pdf"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn nombre_libre_no_pisa() {
        let dir = carpeta("nopisa");
        std::fs::write(dir.join("x-parte-1.pdf"), b"").unwrap();
        assert_eq!(nombre_libre(&dir, "x", 1, 2), dir.join("x-parte-1 (2).pdf"));
        std::fs::write(dir.join("x-parte-1 (2).pdf"), b"").unwrap();
        assert_eq!(nombre_libre(&dir, "x", 1, 2), dir.join("x-parte-1 (3).pdf"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn separar_escribe_partes() {
        let dir = carpeta("separar");
        let origen = dir.join("origen.pdf");
        std::fs::write(&origen, crate::pruebas::pdf_paginas(2)).unwrap();
        let motor = Engine::start();
        let id = motor.open(&origen).unwrap().id;
        let pr = |page| PaginaRef { doc: id, page, rotacion: 0 };
        let r = separar_en(&motor, vec![vec![pr(0)], vec![pr(1)]], &dir, "contrato");
        assert!(r.error.is_none());
        let rutas = r.rutas;
        assert_eq!(rutas, vec![dir.join("contrato-parte-1.pdf").to_string_lossy(), dir.join("contrato-parte-2.pdf").to_string_lossy()]);
        for r in &rutas {
            let m = Engine::start();
            let a = m.open(std::path::Path::new(r)).unwrap();
            assert_eq!(m.info(a.id).unwrap().page_count, 1);
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn separar_informa_las_partes_escritas_si_una_falla() {
        let dir = carpeta("separar-falla");
        let origen = dir.join("origen.pdf");
        std::fs::write(&origen, crate::pruebas::pdf_paginas(2)).unwrap();
        let motor = Engine::start();
        let id = motor.open(&origen).unwrap().id;
        let pr = |page| PaginaRef { doc: id, page, rotacion: 0 };
        let r = separar_en(&motor, vec![vec![pr(0)], vec![pr(9)], vec![pr(1)]], &dir, "x");
        assert_eq!(r.rutas, vec![dir.join("x-parte-1.pdf").to_string_lossy()]);
        assert!(matches!(r.error, Some(EngineError::PageOutOfRange { .. })), "{:?}", r.error);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn salir_se_detiene_solo_con_cambios_y_si_lo_pide_el_usuario() {
        // Sin código: lo pidió el usuario (Salir del Dock, cerrar la última ventana).
        assert!(impedir_salida(true, None, false));
        assert!(!impedir_salida(false, None, false));
        // Con código: la app pidió salir (después de confirmar): no se impide.
        assert!(!impedir_salida(true, Some(0), false));
        // Un segundo pedido mientras la interfaz pregunta (o si no contesta): se sale. Nunca queda trabada.
        assert!(!impedir_salida(true, None, true));
    }

    #[test]
    fn estampas_con_imagenes_una_vez() {
        let dir = carpeta("estampas");
        let b = Biblioteca::new(dir.join("firmas"));
        let a = b.guardar("A", "dibujada", b"a", 1, 1).unwrap();
        let t = b.guardar("T", "imagen", b"t", 1, 1).unwrap();
        let r = RectPt { x0: 0.0, y0: 0.0, x1: 1.0, y1: 1.0 };
        let ui = |p, f: &str| EstampaUi { pagina: p, rect: r, firma: f.to_string(), rotacion: 0.0 };
        let (imgs, es) = preparar_estampas(&b, &[ui(0, &a.id), ui(1, &t.id), ui(2, &a.id)]).unwrap();
        assert_eq!(imgs, vec![b"a".to_vec(), b"t".to_vec()]);
        assert_eq!(es.iter().map(|e| e.imagen).collect::<Vec<_>>(), vec![0, 1, 0]);
        assert_eq!(preparar_estampas(&b, &[ui(0, "ffff")]).unwrap_err(), EngineError::NotFound);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn existe_archivo() {
        let dir = carpeta("existe");
        let f = dir.join("a.pdf");
        assert!(!existe_ruta(&f));
        std::fs::write(&f, b"").unwrap();
        assert!(existe_ruta(&f));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn solo_pdfs_existentes() {
        let dir = std::env::temp_dir().join(format!("ncspdf-args-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let si = dir.join("Contrato Ñuñoa.PDF");
        std::fs::write(&si, b"%PDF-1.7").unwrap();
        let args = vec![
            "/ruta/al/ejecutable".to_string(),
            si.to_string_lossy().into_owned(),
            dir.join("no-existe.pdf").to_string_lossy().into_owned(),
            "-psn_0_12345".to_string(),
            dir.to_string_lossy().into_owned(),
        ];
        assert_eq!(pdfs_de_argumentos(args), vec![si.to_string_lossy().into_owned()]);
        // Relativa a la carpeta de la instancia que la recibió, y como URL file://.
        let relativa = vec!["exe".to_string(), "Contrato Ñuñoa.PDF".to_string()];
        assert_eq!(pdfs_de_argumentos_en(relativa, &dir), vec![si.to_string_lossy().into_owned()]);
        let url = url::Url::from_file_path(&si).unwrap().to_string();
        assert!(url.contains("%20"), "{url}");
        assert_eq!(pdfs_de_argumentos_en(vec!["exe".to_string(), url], Path::new("/otra")), vec![si.to_string_lossy().into_owned()]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn editado_abre_en_pdfkit() {
        use ncs_pdf_core::{Alineacion, Ediciones, EstiloTexto, Familia, Tapa, TextoNuevo};
        use objc2_foundation::NSString;
        let dir = carpeta("editado-pdfkit");
        let origen = dir.join("origen.pdf");
        std::fs::write(&origen, crate::pruebas::pdf_con_texto("Secreto original")).unwrap();
        let motor = Engine::start();
        let id = motor.open(&origen).unwrap().id;
        let ediciones = Ediciones {
            textos: vec![TextoNuevo {
                pagina: 0,
                rect: RectPt { x0: 72.0, y0: 200.0, x1: 400.0, y1: 240.0 },
                texto: "Texto agregado nuevo".into(),
                estilo: EstiloTexto {
                    familia: Familia::Helvetica,
                    negrita: false,
                    cursiva: false,
                    tamano: 14.0,
                    color: [0, 0, 0],
                    alineacion: Alineacion::Izquierda,
                    interlineado: None,
                },
            }],
            tapas: vec![Tapa { pagina: 0, rect: RectPt { x0: 60.0, y0: 60.0, x1: 300.0, y1: 100.0 }, color: [255, 255, 255], borrar: true }],
            ..Default::default()
        };
        let destino = dir.join("origen-editado.pdf");
        editar_en(&motor, id, ediciones, destino.clone()).unwrap();
        let bytes = std::fs::read(&destino).unwrap();
        let doc = crate::imprimir::macos::documento(&bytes, None).unwrap();
        assert_eq!(unsafe { doc.pageCount() }, 1);
        let texto = unsafe { doc.string() }.map(|s: objc2::rc::Retained<NSString>| s.to_string()).unwrap_or_default();
        assert!(texto.contains("Texto agregado nuevo"), "{texto:?}");
        assert!(!texto.contains("Secreto original"), "{texto:?}");
        std::fs::remove_dir_all(dir).ok();
    }
}
