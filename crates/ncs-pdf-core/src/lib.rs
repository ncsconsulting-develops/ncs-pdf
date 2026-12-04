// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Motor de NCS PDF: envuelve MuPDF en un hilo dedicado (ver [`Engine`]).

mod cache;
mod componer;
mod convertir;
mod doc;
mod docx;
mod editar;
mod engine;
mod estampar;
mod firma_digital;
mod fuente_original;
mod fuentes;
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
pub use convertir::{a_imagenes, a_texto, a_word, imagenes_a_pdf, nombres_imagenes, Avance};
pub use firma_digital::completar_firma;
pub use types::{
    Fuente, FormatoImagen, OpcionesImagenes, Alineacion, BloqueEditado, BloqueTexto, Ediciones, EstiloTexto, Familia, LineaTexto, Marca, ResultadoEdicion, Tapa, TextoNuevo,
    AparienciaFirma, CampoDigital, DocId, FirmaCruda, FirmaPreparada, DocInfo, Estampa, ImagenFirma, LugarFirma, ModoFirma, OpenOutcome, OutlineItem, PageSize, PaginaRef, RectPt,
    RenderedPage, SearchHit, TextoFecha, TipoLugar,
};
