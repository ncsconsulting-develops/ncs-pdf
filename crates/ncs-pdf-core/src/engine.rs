// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! El motor vive en un hilo propio: los tipos de MuPDF no son `Send` (su contexto es por hilo).
//! El resto del programa le manda trabajos por un canal y espera la respuesta.

use crate::cache::{clave, Cache, CACHE_MAX_BYTES};
use crate::doc::Doc;
use crate::{
    BloqueTexto, CampoDigital, Ediciones, ResultadoEdicion, DocId, DocInfo, FirmaCruda, FirmaPreparada, EngineError, Estampa, ImagenFirma, LugarFirma, ModoFirma, OpenOutcome, OutlineItem, PaginaRef, RectPt, RenderedPage,
    SearchHit, TextoFecha,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::mpsc::{channel, Sender};

pub(crate) struct Estado {
    pub(crate) docs: HashMap<DocId, Doc>,
    cache: Cache,
    siguiente: u64,
}

impl Estado {
    pub(crate) fn doc(&mut self, id: DocId) -> Result<&mut Doc, EngineError> {
        self.docs.get_mut(&id).ok_or(EngineError::NoSuchDoc)
    }
}

type Trabajo = Box<dyn FnOnce(&mut Estado) + Send>;

/// Tope de píxeles de una página dibujada (~40 MP ≈ 120 MB en RGB): evita quedarse sin memoria con páginas enormes.
pub const MAX_PIXELES: u64 = 40_000_000;

/// Acceso al motor. Clonable y usable desde cualquier hilo.
#[derive(Clone)]
pub struct Engine {
    tx: Sender<Trabajo>,
}

impl Engine {
    pub fn start() -> Engine {
        let (tx, rx) = channel::<Trabajo>();
        std::thread::Builder::new()
            .name("ncs-pdf-motor".into())
            .spawn(move || {
                let mut estado = Estado { docs: HashMap::new(), cache: Cache::new(CACHE_MAX_BYTES), siguiente: 1 };
                for trabajo in rx {
                    trabajo(&mut estado);
                }
            })
            .expect("no se pudo crear el hilo del motor");
        Engine { tx }
    }

    /// Ejecuta `f` en el hilo del motor y espera el resultado. Un pánico dentro se convierte en `Internal`.
    pub(crate) fn ejecutar<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Estado) -> Result<R, EngineError> + Send + 'static,
    ) -> Result<R, EngineError> {
        let (rtx, rrx) = channel();
        let trabajo: Trabajo = Box::new(move |estado| {
            let r = catch_unwind(AssertUnwindSafe(|| f(estado)))
                .unwrap_or_else(|_| Err(EngineError::Internal("fallo inesperado en el motor".into())));
            let _ = rtx.send(r);
        });
        self.tx.send(trabajo).map_err(|_| EngineError::Internal("el motor no está disponible".into()))?;
        rrx.recv().map_err(|_| EngineError::Internal("el motor no respondió".into()))?
    }

    pub fn open(&self, path: &Path) -> Result<OpenOutcome, EngineError> {
        let path = path.to_path_buf();
        self.ejecutar(move |e| {
            let doc = Doc::abrir(&path)?;
            let id = DocId(e.siguiente);
            e.siguiente += 1;
            let locked = doc.locked;
            e.docs.insert(id, doc);
            Ok(OpenOutcome { id, locked })
        })
    }

    pub fn unlock(&self, id: DocId, password: &str) -> Result<bool, EngineError> {
        let password = password.to_owned();
        self.ejecutar(move |e| e.doc(id)?.desbloquear(&password))
    }

    pub fn info(&self, id: DocId) -> Result<DocInfo, EngineError> {
        self.ejecutar(move |e| e.doc(id)?.info())
    }

    pub fn close(&self, id: DocId) {
        let _ = self.ejecutar(move |e| {
            e.docs.remove(&id);
            e.cache.quitar_doc(id);
            Ok(())
        });
    }

    /// Dibuja la página `page` (base 0). `scale` = píxeles por punto PDF, acotada a [0.1, 8.0].
    pub fn render(&self, id: DocId, page: u32, scale: f32) -> Result<RenderedPage, EngineError> {
        let escala = if scale.is_finite() { scale.clamp(0.1, 8.0) } else { 1.0 };
        self.ejecutar(move |e| {
            let k = clave(id, page, escala);
            if let Some(p) = e.cache.get(&k) {
                return Ok((*p).clone());
            }
            let p = Arc::new(e.doc(id)?.dibujar(page, escala)?);
            e.cache.put(k, p.clone());
            Ok((*p).clone())
        })
    }

    /// Busca texto en todo el documento (sin distinguir mayúsculas). Máx. 1000 resultados.
    pub fn search(&self, id: DocId, query: &str) -> Result<Vec<SearchHit>, EngineError> {
        let query = query.to_owned();
        self.ejecutar(move |e| e.doc(id)?.buscar(&query))
    }

    pub fn outline(&self, id: DocId) -> Result<Vec<OutlineItem>, EngineError> {
        self.ejecutar(move |e| e.doc(id)?.indice())
    }

    /// Arma un PDF nuevo con `paginas` (de uno o varios documentos abiertos) y lo escribe en `destino` de forma
    /// atómica. `destino` puede ser el archivo de uno de los documentos abiertos.
    pub fn componer(&self, paginas: Vec<PaginaRef>, destino: PathBuf) -> Result<(), EngineError> {
        self.ejecutar(move |e| crate::componer::componer(e, &paginas, &destino))
    }

    /// Guarda el archivo tal como se abrió (byte a byte) en `destino`, de forma atómica. Conserva todo:
    /// anotaciones, formularios, firmas, índice, contraseña.
    pub fn guardar_copia(&self, id: DocId, destino: PathBuf) -> Result<(), EngineError> {
        self.ejecutar(move |e| {
            let bytes = e.doc(id)?.bytes.clone();
            crate::componer::escribir_atomico(&destino, &bytes)
        })
    }

    /// Bytes originales del archivo, tal como se abrió (sirve aunque el archivo se haya borrado).
    pub fn bytes(&self, id: DocId) -> Result<Arc<Vec<u8>>, EngineError> {
        self.ejecutar(move |e| Ok(e.doc(id)?.bytes.clone()))
    }

    /// Lo necesario para convertir el documento en otro hilo (bytes originales y contraseña). `Locked` si sigue bloqueado.
    pub fn fuente(&self, id: DocId) -> Result<crate::Fuente, EngineError> {
        self.ejecutar(move |e| {
            let d = e.doc(id)?;
            if d.locked {
                return Err(EngineError::Locked);
            }
            Ok(crate::Fuente { bytes: d.bytes.clone(), contrasena: d.contrasena.clone() })
        })
    }

    /// Lugares donde parece que va una firma (campos vacíos, etiquetas y líneas), en coordenadas de vista.
    /// Recorre todas las páginas: en un documento largo conviene `lugares_firma_paginas`, de a pocas páginas.
    pub fn lugares_firma(&self, id: DocId) -> Result<Vec<LugarFirma>, EngineError> {
        self.ejecutar(move |e| e.doc(id)?.lugares(0, u32::MAX))
    }

    /// Lugares de firma de las páginas `[desde, hasta)` (base 0). Cada página se analiza una vez y se guarda: pedir
    /// de a pocas páginas deja que los dibujos de página se intercalen en el hilo del motor.
    pub fn lugares_firma_paginas(&self, id: DocId, desde: u32, hasta: u32) -> Result<Vec<LugarFirma>, EngineError> {
        self.ejecutar(move |e| e.doc(id)?.lugares(desde, hasta))
    }

    /// Escribe en `destino` una copia del documento con las firmas y las fechas colocadas (ver `estampar.rs`).
    /// Cada imagen de `imagenes` (PNG o JPG) se incrusta una sola vez.
    pub fn estampar(
        &self,
        id: DocId,
        imagenes: Vec<Vec<u8>>,
        estampas: Vec<Estampa>,
        textos: Vec<TextoFecha>,
        destino: PathBuf,
    ) -> Result<ModoFirma, EngineError> {
        self.ejecutar(move |e| crate::estampar::estampar(e, id, &imagenes, &estampas, &textos, &destino))
    }

    /// Prepara una imagen de firma o timbre (PNG o JPG) para la biblioteca: PNG RGBA, como máximo de
    /// `imagen::MAX_LADO` px, sin bordes transparentes y, con `quitar_fondo`, sin el fondo blanco.
    pub fn preparar_imagen(&self, bytes: Vec<u8>, quitar_fondo: bool) -> Result<ImagenFirma, EngineError> {
        self.ejecutar(move |_| crate::imagen::preparar(&bytes, quitar_fondo))
    }

    /// Prepara en memoria la actualización incremental de una firma digital (ver `firma_digital.rs`): falta
    /// escribir el CMS con `completar_firma`. `cuando` es la fecha PDF (`D:…`) que va en `/M`; `reserva`, los bytes
    /// reservados para el CMS.
    pub fn preparar_firma(
        &self,
        id: DocId,
        campo: CampoDigital,
        nombre: String,
        cuando: String,
        reserva: usize,
    ) -> Result<FirmaPreparada, EngineError> {
        self.ejecutar(move |e| crate::firma_digital::preparar(e, id, &campo, &nombre, &cuando, reserva))
    }

    /// Firmas digitales del documento abierto, sin interpretar.
    pub fn firmas_crudas(&self, id: DocId) -> Result<Vec<FirmaCruda>, EngineError> {
        self.ejecutar(move |e| {
            let doc = e.doc(id)?;
            if doc.locked {
                return Err(EngineError::Locked);
            }
            Ok(crate::firma_digital::crudas(&doc.pdf, &doc.bytes))
        })
    }

    /// Firmas digitales de un PDF en memoria (sin contraseña).
    pub fn firmas_crudas_de_bytes(&self, bytes: Vec<u8>) -> Result<Vec<FirmaCruda>, EngineError> {
        self.ejecutar(move |_| crate::firma_digital::crudas_de_bytes(&bytes, None))
    }

    /// Contraseña con la que se desbloqueó el documento (para rehacer copias de un PDF cifrado).
    pub fn contrasena(&self, id: DocId) -> Result<Option<String>, EngineError> {
        self.ejecutar(move |e| Ok(e.doc(id)?.contrasena.clone()))
    }

    /// Agrega certificados, respuestas OCSP y CRL al `/DSS` de `bytes` en una actualización incremental.
    pub fn agregar_dss(
        &self,
        bytes: Vec<u8>,
        contrasena: Option<String>,
        certs: Vec<Vec<u8>>,
        ocsps: Vec<Vec<u8>>,
        crls: Vec<Vec<u8>>,
    ) -> Result<Vec<u8>, EngineError> {
        self.ejecutar(move |_| crate::firma_digital::agregar_dss(&bytes, contrasena.as_deref(), &certs, &ocsps, &crls))
    }

    /// Bloques de texto (párrafos) de la página `pagina` (base 0) para editarlos, en coordenadas de vista. Solo las
    /// líneas que se ven horizontales.
    pub fn bloques_texto(&self, id: DocId, pagina: u32) -> Result<Vec<BloqueTexto>, EngineError> {
        self.ejecutar(move |e| {
            let doc = e.doc(id)?;
            doc.comprobar_pagina(pagina)?;
            crate::editar::bloques(&doc.pdf, pagina)
        })
    }

    /// Color de fondo alrededor de `rect` (vista): el más común en su borde de afuera, dentro de la página. Si nada
    /// cae dentro de la página o `rect` no es finito, blanco.
    pub fn color_fondo(&self, id: DocId, pagina: u32, rect: RectPt) -> Result<[u8; 3], EngineError> {
        self.ejecutar(move |e| {
            let doc = e.doc(id)?;
            doc.comprobar_pagina(pagina)?;
            crate::editar::color_fondo(&doc.pdf, pagina, &rect)
        })
    }

    /// Texto seleccionado entre los puntos `a` y `b` (vista): un cuadrilátero por tramo de línea,
    /// `[x0,y0, x1,y1, x2,y2, x3,y3]` (arriba izq., arriba der., abajo izq., abajo der.).
    pub fn seleccion_texto(&self, id: DocId, pagina: u32, a: (f32, f32), b: (f32, f32)) -> Result<Vec<[f32; 8]>, EngineError> {
        self.ejecutar(move |e| {
            let doc = e.doc(id)?;
            doc.comprobar_pagina(pagina)?;
            crate::editar::seleccion(&doc.pdf, pagina, a, b)
        })
    }

    /// Escribe en `destino` una copia con las ediciones aplicadas (ver `editar/aplicar.rs`): textos nuevos, bloques
    /// reescritos y tapas en el contenido de las páginas; marcas como anotaciones. Un PDF con firmas digitales solo
    /// admite marcas, en un guardado incremental.
    pub fn editar(&self, id: DocId, ediciones: Ediciones, destino: PathBuf) -> Result<ResultadoEdicion, EngineError> {
        self.ejecutar(move |e| crate::editar::aplicar::editar(e, id, &ediciones, &destino))
    }

    /// (certificados, OCSP, CRL) del `/DSS` del documento abierto.
    pub fn dss_cantidades(&self, id: DocId) -> Result<(usize, usize, usize), EngineError> {
        self.ejecutar(move |e| Ok(crate::firma_digital::dss_cantidades(&e.doc(id)?.pdf)))
    }
}
