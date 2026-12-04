// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! HEIC/HEIF a JPG con `sips` de macOS (sin dependencias nuevas).

use crate::convertir::ErrorConversion;
use ncs_pdf_core::EngineError;
use std::path::Path;

/// Pasa `entrada` (HEIC/HEIF) a JPG en `salida`. Fuera de macOS: `NoDisponible`.
#[cfg(target_os = "macos")]
pub fn a_jpg(entrada: &Path, salida: &Path) -> Result<(), ErrorConversion> {
    let r = std::process::Command::new("sips").args(["-s", "format", "jpeg"]).arg(entrada).arg("--out").arg(salida).output();
    match r {
        Ok(o) if o.status.success() && salida.is_file() => Ok(()),
        _ => {
            let nombre = entrada.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let _ = std::fs::remove_file(salida);
            Err(ErrorConversion::Motor(EngineError::FormatoNoAdmitido(nombre)))
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn a_jpg(_entrada: &Path, _salida: &Path) -> Result<(), ErrorConversion> {
    Err(ErrorConversion::NoDisponible)
}

#[cfg(all(test, target_os = "macos"))]
mod pruebas {
    use super::*;

    #[test]
    fn heic_a_jpg_da_un_jpg() {
        let d = tempfile::tempdir().unwrap();
        let png = d.path().join("f.png");
        std::fs::write(&png, crate::pruebas::png_negro(20, 10)).unwrap();
        let heic = d.path().join("f.heic");
        let st = std::process::Command::new("sips").args(["-s", "format", "heic"]).arg(&png).arg("--out").arg(&heic).output().unwrap();
        assert!(st.status.success());
        let jpg = d.path().join("f.jpg");
        a_jpg(&heic, &jpg).unwrap();
        assert_eq!(&std::fs::read(&jpg).unwrap()[..2], &[0xFF, 0xD8]);
        assert!(a_jpg(&png.with_extension("nada"), &d.path().join("x.jpg")).is_err());
    }
}
