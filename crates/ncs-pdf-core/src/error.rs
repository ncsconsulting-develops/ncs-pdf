// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

use serde::Serialize;

/// Errores del motor. Se serializan con la etiqueta `tipo` para que la interfaz los traduzca.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize)]
#[serde(tag = "tipo", content = "detalle")]
pub enum EngineError {
    #[error("el archivo no existe")]
    NotFound,
    #[error("el archivo no es un PDF")]
    NotAPdf,
    #[error("el PDF está dañado: {0}")]
    Corrupt(String),
    #[error("el PDF pide contraseña")]
    Locked,
    #[error("el documento no está abierto")]
    NoSuchDoc,
    #[error("la página {page} no existe (el documento tiene {count})")]
    PageOutOfRange { page: u32, count: u32 },
    #[error("no hay páginas para guardar")]
    SinPaginas,
    #[error("no se pudo escribir el archivo: {0}")]
    Escritura(String),
    #[error("el PDF está certificado y no admite cambios")]
    Certificado,
    #[error("la firma no cabe en el espacio reservado")]
    ReservaChica,
    #[error("no se encontró un campo de firma vacío con ese nombre")]
    CampoFirma,
    #[error("el PDF está certificado y solo admite firmas en sus campos de firma")]
    CertificadoSoloCampos,
    #[error("la imagen es demasiado grande")]
    ImagenGrande,
    #[error("el PDF tiene firmas digitales: su contenido no se puede cambiar")]
    Firmado,
    #[error("el autor del PDF no permite este cambio")]
    Restringido,
    #[error("el texto de la página cambió desde que se leyó")]
    BloqueCambio,
    #[error("la conversión se canceló")]
    Cancelado,
    #[error("el archivo no es de un formato admitido: {0}")]
    FormatoNoAdmitido(String),
    #[error("error interno: {0}")]
    Internal(String),
}

impl From<mupdf::Error> for EngineError {
    fn from(e: mupdf::Error) -> Self {
        EngineError::Internal(e.to_string())
    }
}
