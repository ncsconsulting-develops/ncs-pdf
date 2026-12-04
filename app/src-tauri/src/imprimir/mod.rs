// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Imprimir con el diálogo del sistema. Cada plataforma tiene su módulo.

use std::sync::atomic::{AtomicBool, Ordering};

static IMPRIMIENDO: AtomicBool = AtomicBool::new(false);

/// Solo una impresión a la vez: pedir una segunda con el diálogo abierto puede tumbar AppKit.
/// Se libera al soltarlo (cuando el diálogo se cierra).
pub struct Turno(());

impl Turno {
    pub fn tomar() -> Option<Turno> {
        IMPRIMIENDO.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).ok().map(|_| Turno(()))
    }
}

impl Drop for Turno {
    fn drop(&mut self) {
        IMPRIMIENDO.store(false, Ordering::Release);
    }
}

#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(target_os = "macos")]
pub use macos::imprimir_pdf;

#[cfg(not(target_os = "macos"))]
pub fn imprimir_pdf(_bytes: std::sync::Arc<Vec<u8>>, _contrasena: Option<String>, _ventana: &tauri::WebviewWindow) -> Result<(), String> {
    Err("no soportado todavía".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_impresion_a_la_vez() {
        let primera = Turno::tomar().expect("la primera entra");
        assert!(Turno::tomar().is_none(), "la segunda debe esperar");
        drop(primera);
        assert!(Turno::tomar().is_some(), "al terminar se libera");
    }
}
