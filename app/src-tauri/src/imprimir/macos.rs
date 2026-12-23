// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! macOS: PDFKit (componente del sistema) arma la operación de impresión; el diálogo sale como hoja de la ventana.

use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker};
use objc2_foundation::{NSData, NSString};
use objc2_pdf_kit::{PDFDocument, PDFPrintScalingMode};
use std::sync::Arc;

/// Carga el PDF en PDFKit y lo desbloquea si hace falta. Los errores son códigos que traduce la interfaz
/// (`mensajeImpresion` en `api.ts`).
pub(crate) fn documento(bytes: &[u8], contrasena: Option<&str>) -> Result<Retained<PDFDocument>, String> {
    // CoreGraphics x86_64 (macOS 27, visto con Rosetta) a veces se cae, en vez de devolver nil, si no puede abrir los datos:
    // pasa también con un programa en C que solo enlaza Quartz. Lo que no es un PDF se descarta antes; queda el caso de un
    // PDF con encabezado que CoreGraphics no logre abrir. El encabezado puede venir en los primeros 1024 bytes.
    if !bytes[..bytes.len().min(1024)].windows(5).any(|v| v == b"%PDF-") {
        return Err("Ilegible".into());
    }
    let datos = NSData::with_bytes(bytes);
    let doc = unsafe { PDFDocument::initWithData(PDFDocument::alloc(), &datos) }
        .ok_or_else(|| "Ilegible".to_string())?;
    if unsafe { doc.isLocked() } {
        let ok = contrasena.is_some_and(|c| unsafe { doc.unlockWithPassword(&NSString::from_str(c)) });
        if !ok {
            return Err("Contrasena".into());
        }
    }
    if !unsafe { doc.allowsPrinting() } {
        return Err("Restringido".into());
    }
    Ok(doc)
}

/// Abre el diálogo de impresión de macOS (modal). Vuelve enseguida; el diálogo corre en el hilo principal.
pub fn imprimir_pdf(bytes: Arc<Vec<u8>>, contrasena: Option<String>, ventana: &tauri::WebviewWindow) -> Result<(), String> {
    // Validar antes de pasar al hilo principal, para poder devolver el error.
    documento(&bytes, contrasena.as_deref())?;
    let turno = super::Turno::tomar().ok_or_else(|| "Ocupado".to_string())?;
    let v = ventana.clone();
    ventana
        .run_on_main_thread(move || {
            let _turno = turno; // se libera al salir de esta función, con el diálogo ya cerrado
            let Some(mtm) = MainThreadMarker::new() else { return };
            let Ok(doc) = documento(&bytes, contrasena.as_deref()) else { return };
            // kPDFPrintPageScaleDownToFit = 2: achica lo que no entra, no agranda.
            let Some(op) = (unsafe { doc.printOperationForPrintInfo_scalingMode_autoRotate(None, PDFPrintScalingMode(2), true, mtm) })
            else {
                return;
            };
            // Modal de la app (no hoja): vuelve cuando el diálogo se cierra, así el turno se libera a tiempo.
            let _ = v;
            op.runOperation();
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
        assert_eq!(documento(&b, None).err().as_deref(), Some("Contrasena"));
        assert_eq!(documento(&b, Some("mala")).err().as_deref(), Some("Contrasena"));
        assert!(documento(&b, Some("clave1")).is_ok());
    }

    #[test]
    fn basura_es_error() {
        assert_eq!(documento(b"no es un pdf", None).err().as_deref(), Some("Ilegible"));
    }

    /// Solo arm64: en x86_64 CoreGraphics a veces se cae con estos datos (ver `documento`).
    #[cfg(target_arch = "aarch64")]
    #[test]
    fn danado_con_encabezado_es_error() {
        assert_eq!(documento(b"%PDF-1.7\nno es un pdf", None).err().as_deref(), Some("Ilegible"));
    }
}
