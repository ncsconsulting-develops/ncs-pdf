// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! macOS: PDFKit (componente del sistema) arma la operación de impresión; el diálogo sale como hoja de la ventana.

use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::NSWindow;
use objc2_foundation::{NSData, NSString};
use objc2_pdf_kit::{PDFDocument, PDFPrintScalingMode};
use std::sync::Arc;

/// Carga el PDF en PDFKit y lo desbloquea si hace falta.
pub(crate) fn documento(bytes: &[u8], contrasena: Option<&str>) -> Result<Retained<PDFDocument>, String> {
    let datos = NSData::with_bytes(bytes);
    let doc = unsafe { PDFDocument::initWithData(PDFDocument::alloc(), &datos) }
        .ok_or_else(|| "el PDF no se pudo leer".to_string())?;
    if unsafe { doc.isLocked() } {
        let ok = contrasena.is_some_and(|c| unsafe { doc.unlockWithPassword(&NSString::from_str(c)) });
        if !ok {
            return Err("el PDF pide contraseña".into());
        }
    }
    if !unsafe { doc.allowsPrinting() } {
        return Err("el autor del PDF no permite imprimirlo".into());
    }
    Ok(doc)
}

/// Abre el diálogo de impresión de macOS como hoja de `ventana`. Vuelve enseguida; el diálogo sigue solo.
pub fn imprimir_pdf(bytes: Arc<Vec<u8>>, contrasena: Option<String>, ventana: &tauri::WebviewWindow) -> Result<(), String> {
    // Validar antes de pasar al hilo principal, para poder devolver el error.
    documento(&bytes, contrasena.as_deref())?;
    let v = ventana.clone();
    ventana
        .run_on_main_thread(move || {
            let Some(mtm) = MainThreadMarker::new() else { return };
            let Ok(doc) = documento(&bytes, contrasena.as_deref()) else { return };
            // kPDFPrintPageScaleDownToFit = 2: achica lo que no entra, no agranda.
            let Some(op) = (unsafe { doc.printOperationForPrintInfo_scalingMode_autoRotate(None, PDFPrintScalingMode(2), true, mtm) })
            else {
                return;
            };
            let Ok(puntero) = v.ns_window() else { return };
            // SAFETY: Tauri devuelve el NSWindow vivo de esta ventana; se usa en el hilo principal.
            let ns_window: &NSWindow = unsafe { &*(puntero as *const NSWindow) };
            unsafe { op.runOperationModalForWindow_delegate_didRunSelector_contextInfo(ns_window, None, None, std::ptr::null_mut()) };
        })
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pruebas::*;

    #[test]
    fn carga_pdf_normal() {
        assert!(documento(&pdf_minimo(), None).is_ok());
    }

    #[test]
    fn cifrado_pide_la_contrasena_correcta() {
        let b = pdf_cifrado("clave1");
        assert!(documento(&b, None).is_err());
        assert!(documento(&b, Some("mala")).is_err());
        assert!(documento(&b, Some("clave1")).is_ok());
    }

    #[test]
    fn basura_es_error() {
        assert!(documento(b"no es un pdf", None).is_err());
    }
}
