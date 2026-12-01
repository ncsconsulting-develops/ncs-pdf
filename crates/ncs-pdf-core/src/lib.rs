// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Motor de NCS PDF: envuelve MuPDF en un hilo dedicado (ver [`Engine`]).

mod doc;
mod engine;
mod error;
mod types;

pub use engine::Engine;
pub use error::EngineError;
pub use types::{DocId, DocInfo, OpenOutcome, PageSize};
