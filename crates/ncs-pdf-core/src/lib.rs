// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Motor de NCS PDF: envuelve MuPDF en un hilo dedicado (ver [`Engine`]).

mod cache;
mod componer;
mod doc;
mod editar;
mod engine;
mod estampar;
mod firma_digital;
// `fuente_original`, `fuentes` y `maquetar` los usa la escritura de las ediciones (tarea 3 de la etapa 5):
// mientras tanto, sin avisos de código sin usar.
#[allow(dead_code)]
mod fuente_original;
#[allow(dead_code)]
mod fuentes;
#[allow(dead_code)]
mod maquetar;
mod geometria;
mod imagen;
mod lugares;
mod error;
mod types;

pub use engine::{Engine, MAX_PIXELES};
pub use error::EngineError;
pub use cache::CACHE_MAX_BYTES;
pub use componer::escribir_atomico;
pub use firma_digital::completar_firma;
pub use types::{
    Alineacion, BloqueEditado, BloqueTexto, Ediciones, EstiloTexto, Familia, LineaTexto, Marca, ResultadoEdicion, Tapa, TextoNuevo,
    AparienciaFirma, CampoDigital, DocId, FirmaCruda, FirmaPreparada, DocInfo, Estampa, ImagenFirma, LugarFirma, ModoFirma, OpenOutcome, OutlineItem, PageSize, PaginaRef, RectPt,
    RenderedPage, SearchHit, TextoFecha, TipoLugar,
};
