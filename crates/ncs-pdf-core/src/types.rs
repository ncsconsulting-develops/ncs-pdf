// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Identificador de un documento abierto en el motor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DocId(pub u64);

#[derive(Debug, Clone, Serialize)]
pub struct OpenOutcome {
    pub id: DocId,
    /// `true` si el PDF pide contraseña de apertura (ver `Engine::unlock`).
    pub locked: bool,
}

/// Tamaño de una página en puntos PDF (1/72 de pulgada), ya rotada.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct DocInfo {
    pub page_count: u32,
    pub pages: Vec<PageSize>,
    pub title: Option<String>,
    pub path: PathBuf,
}

/// Página dibujada como PNG RGB.
#[derive(Debug, Clone)]
pub struct RenderedPage {
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
}

/// Rectángulo en puntos PDF, con origen arriba a la izquierda.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct RectPt {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    /// Página, base 0.
    pub page: u32,
    pub rects: Vec<RectPt>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutlineItem {
    pub title: String,
    /// Página de destino, base 0 (`None` si es un enlace externo o no se pudo resolver).
    pub page: Option<u32>,
    pub children: Vec<OutlineItem>,
}
