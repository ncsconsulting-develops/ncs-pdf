// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Lo que depende del sistema operativo: confianza en certificados y almacén de claves (Llavero en Mac).
//! Para sumar Windows: un `windows.rs` con lo mismo (CryptoAPI / almacén de certificados).

#[cfg(target_os = "macos")]
pub mod macos;

use crate::verificar::Confianza;

/// ¿La cadena de `hoja` llega a una raíz de confianza del sistema (o a una de `anclas_extra`), a la fecha
/// `cuando` (segundos UNIX; `None` = ahora)? Nunca usa la red.
pub fn evaluar_confianza(hoja: &[u8], cadena: &[Vec<u8>], anclas_extra: &[Vec<u8>], cuando: Option<i64>) -> Confianza {
    #[cfg(target_os = "macos")]
    {
        macos::evaluar_confianza(hoja, cadena, anclas_extra, cuando)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (hoja, cadena, anclas_extra, cuando);
        Confianza::NoComprobada
    }
}

/// Emisores de `cert` que el sistema conoce (en Mac: Llavero y raíces), sin red. Completa cadenas incompletas.
pub fn cadena_conocida(cert: &[u8]) -> Vec<Vec<u8>> {
    #[cfg(target_os = "macos")]
    {
        macos::cadena_conocida(cert)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = cert;
        Vec::new()
    }
}
