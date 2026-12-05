// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(test)]
mod actualizador;
mod comandos;
mod convertir;
mod firma_digital;
mod firmas;
mod heic;
mod imprimir;
mod libreoffice;
mod protocolo;
#[cfg(test)]
mod pruebas;

use comandos::{HayCambios, Pendientes};
use ncs_pdf_core::Engine;
use tauri::{Emitter, Manager};

fn main() {
    let constructor = tauri::Builder::default();
    // Windows y Linux: abrir otro PDF con la app abierta lanza una segunda instancia; el plugin (primero de todos) le
    // pasa los argumentos a esta y la cierra. Los PDF van a la cola y a la ventana, como `RunEvent::Opened` en macOS.
    #[cfg(not(target_os = "macos"))]
    let constructor = constructor.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
        let rutas = comandos::pdfs_de_argumentos_en(args, std::path::Path::new(&cwd));
        if !rutas.is_empty() {
            app.state::<Pendientes>().0.lock().unwrap_or_else(|e| e.into_inner()).extend(rutas.clone());
            let _ = app.emit("abrir-archivos", rutas);
        }
        if let Some(v) = app.get_webview_window("main") {
            let _ = v.unminimize();
            let _ = v.show();
            let _ = v.set_focus();
        }
    }));
    let app = constructor
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        // Reiniciar la app (al cambiar el idioma o después de actualizar).
        .plugin(tauri_plugin_process::init())
        // Actualizaciones firmadas con la clave propia (pubkey y dirección en tauri.conf.json → plugins.updater).
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Engine::start())
        .manage(HayCambios::default())
        .manage(convertir::Conversion::default())
        .manage(Pendientes(std::sync::Mutex::new(comandos::pdfs_de_argumentos(std::env::args()))))
        .setup(|app| {
            // La biblioteca de firmas vive en «~/Library/Application Support/NCS PDF/firmas/» (spec §6.4).
            let dir = app.path().data_dir()?.join("NCS PDF").join("firmas");
            app.manage(firmas::Biblioteca::new(dir));
            let ajustes = app.path().data_dir()?.join("NCS PDF").join("ajustes-firma.json");
            app.manage(firma_digital::Ajustes::new(ajustes));
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("ncspdf", |ctx, pedido, responder| {
            let app = ctx.app_handle().clone();
            let path = pedido.uri().path().to_owned();
            let query = pedido.uri().query().map(str::to_owned);
            tauri::async_runtime::spawn_blocking(move || {
                let motor = app.state::<Engine>();
                let firmas = app.state::<firmas::Biblioteca>();
                responder.respond(protocolo::responder(&motor, &firmas, &path, query.as_deref()));
            });
        })
        .invoke_handler(tauri::generate_handler![
            comandos::abrir_documento,
            comandos::desbloquear,
            comandos::info_documento,
            comandos::buscar,
            comandos::indice,
            comandos::cerrar_documento,
            comandos::archivos_pendientes,
            comandos::plataforma,
            comandos::imprimir,
            comandos::componer,
            comandos::guardar_copia,
            comandos::separar,
            comandos::marcar_cambios,
            comandos::existe,
            comandos::lugares_firma,
            comandos::firmas_listar,
            comandos::firmas_guardar_dibujo,
            comandos::firmas_importar,
            comandos::firmas_renombrar,
            comandos::firmas_borrar,
            comandos::firmar,
            comandos::bloques_texto,
            comandos::color_fondo,
            comandos::seleccion_texto,
            comandos::editar,
            convertir::convertir_a_word,
            convertir::convertir_a_texto,
            convertir::convertir_a_imagenes,
            convertir::archivos_existentes,
            convertir::convertir_a_pdf,
            convertir::cancelar_conversion,
            convertir::estado_libreoffice,
            convertir::descargar_libreoffice,
            firma_digital::firma_ajustes,
            firma_digital::firma_guardar_ajustes,
            firma_digital::certificado_p12,
            firma_digital::llavero_identidades,
            firma_digital::pkcs11_bibliotecas,
            firma_digital::pkcs11_tokens,
            firma_digital::pkcs11_certificados,
            firma_digital::firmar_digital,
            firma_digital::verificar_firmas,
        ])
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar NCS PDF");

    app.run(|app, evento| match evento {
        // Salir con cambios sin guardar (Salir del Dock, cerrar la última ventana): la interfaz pregunta y,
        // si el usuario confirma, cierra ella misma.
        tauri::RunEvent::ExitRequested { code, api, .. } => {
            use std::sync::atomic::Ordering;
            let estado = app.state::<HayCambios>();
            let hay = estado.hay.load(Ordering::SeqCst);
            if comandos::impedir_salida(hay, code, estado.pedida.load(Ordering::SeqCst)) {
                estado.pedida.store(true, Ordering::SeqCst);
                api.prevent_exit();
                let _ = app.emit("pedir-salir", ());
            }
        }
        // macOS: doble clic en un PDF del Finder o «Abrir con… → NCS PDF».
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Opened { urls } => {
            let rutas: Vec<String> = urls
                .iter()
                .filter_map(|u| u.to_file_path().ok())
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            app.state::<Pendientes>().0.lock().unwrap().extend(rutas.clone());
            let _ = app.emit("abrir-archivos", rutas);
        }
        _ => {}
    });
}
