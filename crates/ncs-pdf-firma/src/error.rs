// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

use serde::Serialize;

/// Errores de la firma digital. Se serializan con la etiqueta `tipo` para que la interfaz los traduzca.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize)]
#[serde(tag = "tipo", content = "detalle")]
pub enum ErrorFirma {
    #[error("la contraseña no es correcta")]
    Contrasena,
    #[error("el archivo no trae una clave privada con su certificado")]
    SinClave,
    #[error("formato no reconocido: {0}")]
    Formato(String),
    #[error("algoritmo no soportado: {0}")]
    Algoritmo(String),
    #[error("operación cancelada")]
    Cancelado,
    #[error("el PIN no es correcto")]
    Pin,
    #[error("el PIN está bloqueado")]
    PinBloqueado,
    #[error("error del dispositivo: {0}")]
    Dispositivo(String),
    #[error("el certificado está revocado: {0:?}")]
    Revocado(Vec<String>),
    #[error("error de red: {0}")]
    Red(String),
    #[error("el sello de tiempo no es válido: {0}")]
    SelloInvalido(String),
    #[error("{0}")]
    Motor(ncs_pdf_core::EngineError),
    #[error("error interno: {0}")]
    Interno(String),
}

impl From<ncs_pdf_core::EngineError> for ErrorFirma {
    fn from(e: ncs_pdf_core::EngineError) -> Self {
        ErrorFirma::Motor(e)
    }
}

impl From<der::Error> for ErrorFirma {
    fn from(e: der::Error) -> Self {
        ErrorFirma::Formato(e.to_string())
    }
}
