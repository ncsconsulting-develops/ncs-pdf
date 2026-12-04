// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Biblioteca de firmas y timbres: PNG en `~/Library/Application Support/NCS PDF/firmas/` y un índice
//! `biblioteca.json`. Nada sale de la computadora.

use ncs_pdf_core::EngineError;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

const INDICE: &str = "biblioteca.json";
const MAX_NOMBRE: usize = 80;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FirmaGuardada {
    pub id: String,
    pub nombre: String,
    /// `"dibujada"` (con el mouse o el trackpad) o `"imagen"` (importada: firma escaneada o timbre).
    pub tipo: String,
    pub ancho: u32,
    pub alto: u32,
}

pub struct Biblioteca {
    dir: PathBuf,
    /// Serializa los cambios del índice.
    cerrojo: Mutex<()>,
    contador: AtomicU64,
}

fn escritura(e: std::io::Error) -> EngineError {
    EngineError::Escritura(e.to_string())
}

/// Un id válido: solo hexadecimal (nunca una ruta).
pub fn id_valido(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

fn limpiar_nombre(nombre: &str) -> String {
    let n: String = nombre.chars().filter(|c| !c.is_control()).collect();
    let n = n.trim();
    let n: String = n.chars().take(MAX_NOMBRE).collect();
    if n.is_empty() { "Firma".into() } else { n }
}

impl Biblioteca {
    pub fn new(dir: PathBuf) -> Biblioteca {
        Biblioteca { dir, cerrojo: Mutex::new(()), contador: AtomicU64::new(0) }
    }

    #[cfg(test)]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Ruta del PNG de una firma (o `None` si el id no es válido).
    pub fn ruta_png(&self, id: &str) -> Option<PathBuf> {
        id_valido(id).then(|| self.dir.join(format!("{id}.png")))
    }

    fn leer_indice(&self) -> Vec<FirmaGuardada> {
        // Un índice dañado o ilegible se trata como vacío: la biblioteca nunca bloquea la app.
        std::fs::read(self.dir.join(INDICE))
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<FirmaGuardada>>(&b).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|f| id_valido(&f.id))
            .collect()
    }

    fn escribir_indice(&self, firmas: &[FirmaGuardada]) -> Result<(), EngineError> {
        let bytes = serde_json::to_vec_pretty(firmas).map_err(|e| EngineError::Internal(e.to_string()))?;
        escribir_atomico(&self.dir.join(INDICE), &bytes)
    }

    /// Las firmas guardadas cuyo PNG existe, en el orden en que se guardaron.
    pub fn listar(&self) -> Vec<FirmaGuardada> {
        let _c = self.cerrojo.lock().unwrap();
        self.leer_indice().into_iter().filter(|f| self.dir.join(format!("{}.png", f.id)).is_file()).collect()
    }

    pub fn guardar(&self, nombre: &str, tipo: &str, png: &[u8], ancho: u32, alto: u32) -> Result<FirmaGuardada, EngineError> {
        let _c = self.cerrojo.lock().unwrap();
        std::fs::create_dir_all(&self.dir).map_err(escritura)?;
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
        let id = format!("{nanos:016x}{:04x}", self.contador.fetch_add(1, Ordering::SeqCst) & 0xffff);
        escribir_atomico(&self.dir.join(format!("{id}.png")), png)?;
        let tipo = if tipo == "dibujada" { "dibujada" } else { "imagen" };
        let firma = FirmaGuardada { id, nombre: limpiar_nombre(nombre), tipo: tipo.into(), ancho, alto };
        let mut indice = self.leer_indice();
        indice.push(firma.clone());
        self.escribir_indice(&indice)?;
        Ok(firma)
    }

    pub fn renombrar(&self, id: &str, nombre: &str) -> Result<FirmaGuardada, EngineError> {
        let _c = self.cerrojo.lock().unwrap();
        let mut indice = self.leer_indice();
        let f = indice.iter_mut().find(|f| f.id == id).ok_or(EngineError::NotFound)?;
        f.nombre = limpiar_nombre(nombre);
        let f = f.clone();
        self.escribir_indice(&indice)?;
        Ok(f)
    }

    pub fn borrar(&self, id: &str) -> Result<(), EngineError> {
        if !id_valido(id) {
            return Err(EngineError::NotFound);
        }
        let _c = self.cerrojo.lock().unwrap();
        let indice: Vec<FirmaGuardada> = self.leer_indice().into_iter().filter(|f| f.id != id).collect();
        self.escribir_indice(&indice)?;
        match std::fs::remove_file(self.dir.join(format!("{id}.png"))) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(escritura(e)),
            _ => Ok(()),
        }
    }

    pub fn png(&self, id: &str) -> Result<Vec<u8>, EngineError> {
        let ruta = self.ruta_png(id).ok_or(EngineError::NotFound)?;
        std::fs::read(ruta).map_err(|_| EngineError::NotFound)
    }
}

/// Temporal en la misma carpeta y `rename`: el índice nunca queda a medias.
fn escribir_atomico(destino: &Path, bytes: &[u8]) -> Result<(), EngineError> {
    let carpeta = destino.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(carpeta).map_err(escritura)?;
    let tmp = carpeta.join(format!(".{}.tmp", destino.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, destino)
    })();
    r.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        escritura(e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn biblioteca(nombre: &str) -> Biblioteca {
        let dir = std::env::temp_dir().join(format!("ncspdf-firmas-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Biblioteca::new(dir.join("NCS PDF").join("firmas"))
    }

    #[test]
    fn guardar_y_listar() {
        let b = biblioteca("listar");
        assert!(b.listar().is_empty(), "sin carpeta, vacía");
        let a = b.guardar("Mi firma", "dibujada", b"\x89PNGa", 10, 5).unwrap();
        let t = b.guardar("  Timbre empresa  ", "imagen", b"\x89PNGb", 20, 20).unwrap();
        assert_ne!(a.id, t.id);
        assert_eq!(b.listar(), vec![a.clone(), t.clone()]);
        assert_eq!(t.nombre, "Timbre empresa");
        assert_eq!(b.png(&a.id).unwrap(), b"\x89PNGa");
        std::fs::remove_dir_all(b.dir().parent().unwrap()).ok();
    }

    #[test]
    fn renombrar() {
        let b = biblioteca("renombrar");
        let a = b.guardar("A", "dibujada", b"x", 1, 1).unwrap();
        assert_eq!(b.renombrar(&a.id, "Firma corta").unwrap().nombre, "Firma corta");
        assert_eq!(b.listar()[0].nombre, "Firma corta");
        assert_eq!(b.renombrar(&a.id, "   ").unwrap().nombre, "Firma");
        assert_eq!(b.renombrar("abc", "x"), Err(EngineError::NotFound));
        std::fs::remove_dir_all(b.dir().parent().unwrap()).ok();
    }

    #[test]
    fn borrar_quita_archivo_e_indice() {
        let b = biblioteca("borrar");
        let a = b.guardar("A", "dibujada", b"x", 1, 1).unwrap();
        let png = b.ruta_png(&a.id).unwrap();
        assert!(png.is_file());
        b.borrar(&a.id).unwrap();
        assert!(!png.exists());
        assert!(b.listar().is_empty());
        std::fs::remove_dir_all(b.dir().parent().unwrap()).ok();
    }

    #[test]
    fn id_con_ruta_es_error() {
        let b = biblioteca("ruta");
        for malo in ["../x", "/etc/passwd", "", "a.png", "ABCDEFG"] {
            assert!(b.ruta_png(malo).is_none(), "{malo}");
            assert!(b.png(malo).is_err(), "{malo}");
            assert!(b.borrar(malo).is_err(), "{malo}");
        }
    }

    #[test]
    fn indice_danado_se_trata_como_vacio() {
        let b = biblioteca("danado");
        std::fs::create_dir_all(b.dir()).unwrap();
        std::fs::write(b.dir().join(INDICE), b"{ no es json").unwrap();
        assert!(b.listar().is_empty());
        let a = b.guardar("A", "dibujada", b"x", 1, 1).unwrap();
        assert_eq!(b.listar(), vec![a]);
        std::fs::remove_dir_all(b.dir().parent().unwrap()).ok();
    }
}
