// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Imprimir con el diálogo del sistema. Cada plataforma tiene su módulo.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::imprimir_pdf;

#[cfg(not(target_os = "macos"))]
pub fn imprimir_pdf(_bytes: std::sync::Arc<Vec<u8>>, _contrasena: Option<String>, _ventana: &tauri::WebviewWindow) -> Result<(), String> {
    Err("no soportado todavía".into())
}
