// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Motor de NCS PDF: envuelve MuPDF en un hilo dedicado (ver [`Engine`]).

mod cache;
mod componer;
mod doc;
mod engine;
mod error;
mod types;

pub use engine::{Engine, MAX_PIXELES};
pub use error::EngineError;
pub use cache::CACHE_MAX_BYTES;
pub use types::{DocId, DocInfo, OpenOutcome, OutlineItem, PageSize, PaginaRef, RectPt, RenderedPage, SearchHit};
