// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Comandos que la interfaz llama con `invoke`. El motor bloquea, así que cada llamada va a un hilo aparte.

use ncs_pdf_core::{DocId, DocInfo, Engine, EngineError, OpenOutcome, OutlineItem, SearchHit};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::State;

/// Archivos que macOS pidió abrir (Finder, «Abrir con…») antes de que la interfaz estuviera lista.
#[derive(Default)]
pub struct Pendientes(pub Mutex<Vec<String>>);

async fn en_hilo<R: Send + 'static>(
    motor: &Engine,
    f: impl FnOnce(Engine) -> Result<R, EngineError> + Send + 'static,
) -> Result<R, EngineError> {
    let motor = motor.clone();
    tauri::async_runtime::spawn_blocking(move || f(motor))
        .await
        .map_err(|e| EngineError::Internal(e.to_string()))?
}

#[tauri::command]
pub async fn abrir_documento(motor: State<'_, Engine>, ruta: String) -> Result<OpenOutcome, EngineError> {
    en_hilo(&motor, move |m| m.open(&PathBuf::from(ruta))).await
}

#[tauri::command]
pub async fn desbloquear(motor: State<'_, Engine>, id: DocId, contrasena: String) -> Result<bool, EngineError> {
    en_hilo(&motor, move |m| m.unlock(id, &contrasena)).await
}

#[tauri::command]
pub async fn info_documento(motor: State<'_, Engine>, id: DocId) -> Result<DocInfo, EngineError> {
    en_hilo(&motor, move |m| m.info(id)).await
}

#[tauri::command]
pub async fn buscar(motor: State<'_, Engine>, id: DocId, texto: String) -> Result<Vec<SearchHit>, EngineError> {
    en_hilo(&motor, move |m| m.search(id, &texto)).await
}

#[tauri::command]
pub async fn indice(motor: State<'_, Engine>, id: DocId) -> Result<Vec<OutlineItem>, EngineError> {
    en_hilo(&motor, move |m| m.outline(id)).await
}

#[tauri::command]
pub async fn cerrar_documento(motor: State<'_, Engine>, id: DocId) -> Result<(), EngineError> {
    en_hilo(&motor, move |m| {
        m.close(id);
        Ok(())
    })
    .await
}

/// Devuelve (y vacía) los archivos que el sistema pidió abrir antes de que la interfaz escuchara.
#[tauri::command]
pub fn archivos_pendientes(pendientes: State<'_, Pendientes>) -> Vec<String> {
    std::mem::take(&mut *pendientes.0.lock().unwrap())
}
