// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Identificador de un documento abierto en el motor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DocId(pub u64);

#[derive(Debug, Clone, Serialize)]
pub struct OpenOutcome {
    pub id: DocId,
    /// `true` si el PDF pide contraseña de apertura (ver `Engine::unlock`).
    pub locked: bool,
}

/// Tamaño de una página en puntos PDF (1/72 de pulgada), ya rotada.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
    /// `/Rotate` original de la página, normalizado a 0, 90, 180 o 270.
    pub rotacion: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct DocInfo {
    pub page_count: u32,
    pub pages: Vec<PageSize>,
    pub title: Option<String>,
    pub path: PathBuf,
    /// `true` si el formulario del PDF tiene algún campo de firma digital (`/FT /Sig`).
    pub firmado: bool,
    /// `true` si alguna página tiene anotaciones (notas, resaltados, sellos, campos de formulario, enlaces).
    pub anotaciones: bool,
    /// `true` si el PDF está cifrado (con contraseña de apertura o solo con restricciones de propietario).
    pub cifrado: bool,
    /// `true` si algún campo de firma digital ya está firmado (tiene `/V`): no se toca el contenido.
    pub firmas_digitales: bool,
}

/// Una página de una receta: qué documento, qué página (base 0) y cuánto la rotó el usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaginaRef {
    pub doc: DocId,
    pub page: u32,
    /// Rotación agregada por el usuario, múltiplo de 90 (puede ser negativa). Se suma a la original.
    pub rotacion: i32,
}

/// Página dibujada como PNG RGB.
#[derive(Debug, Clone)]
pub struct RenderedPage {
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
}

/// Rectángulo en puntos PDF, con origen arriba a la izquierda.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RectPt {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    /// Página, base 0.
    pub page: u32,
    pub rects: Vec<RectPt>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutlineItem {
    pub title: String,
    /// Página de destino, base 0 (`None` si es un enlace externo o no se pudo resolver).
    pub page: Option<u32>,
    pub children: Vec<OutlineItem>,
}

/// De dónde salió un lugar de firma detectado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoLugar {
    /// Campo de firma del formulario, sin firmar.
    Campo,
    /// Texto como «Firma», «p.p.» o «Signature», sin línea para firmar.
    Texto,
    /// Línea de guiones bajos (`____`) junto a una etiqueta, un nombre o un RUT.
    Linea,
}

/// Lugar donde parece que va una firma. `rect` en coordenadas de vista (como `SearchHit`).
#[derive(Debug, Clone, Serialize)]
pub struct LugarFirma {
    pub pagina: u32,
    pub rect: RectPt,
    pub tipo: TipoLugar,
    /// Texto que lo motivó (o el nombre del campo).
    pub etiqueta: String,
    /// Nombre completo del campo de firma (con los de sus padres, separados por punto), si es un campo.
    pub campo: Option<String>,
}

/// Una imagen de firma colocada. `rect` en coordenadas de vista; la imagen se estira a ese rectángulo y después
/// gira `rotacion` grados alrededor de su centro.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Estampa {
    pub pagina: u32,
    pub rect: RectPt,
    /// Índice en la lista de imágenes (cada imagen se incrusta una sola vez).
    pub imagen: usize,
    /// Giro en grados, en sentido horario tal como se ve la página (0: derecha).
    #[serde(default)]
    pub rotacion: f32,
}

/// Una línea de texto (la fecha junto a una firma). `x, y`: inicio de la línea base, en coordenadas de vista.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextoFecha {
    pub pagina: u32,
    pub x: f32,
    pub y: f32,
    pub tamano: f32,
    pub texto: String,
}

/// Cómo quedó la firma visual en la copia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModoFirma {
    /// En el contenido de las páginas (PDF sin firmas digitales).
    Contenido,
    /// Como sellos en un guardado incremental (el PDF ya tenía firmas digitales, que siguen válidas).
    Incremental,
}

/// Imagen de firma lista para guardar: PNG RGBA.
#[derive(Debug, Clone)]
pub struct ImagenFirma {
    pub png: Vec<u8>,
    pub ancho: u32,
    pub alto: u32,
}

/// Apariencia visible de una firma digital: la imagen (arriba) y líneas de texto (abajo) dentro de `rect`.
/// `rect` en coordenadas de vista.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AparienciaFirma {
    pub pagina: u32,
    pub rect: RectPt,
    /// PNG o JPG de la firma o el timbre (opcional: puede ser solo texto).
    #[serde(default)]
    pub imagen: Option<Vec<u8>>,
    #[serde(default)]
    pub lineas: Vec<String>,
}

/// Dónde va una firma digital: en un campo de firma vacío existente (por su nombre) o en uno nuevo; visible o
/// invisible (sin apariencia).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CampoDigital {
    #[serde(default)]
    pub nombre_campo: Option<String>,
    #[serde(default)]
    pub apariencia: Option<AparienciaFirma>,
}

/// Documento con la actualización de una firma lista, salvo la firma misma (`/Contents` en ceros).
#[derive(Debug, Clone)]
pub struct FirmaPreparada {
    pub bytes: Vec<u8>,
    /// `[0, a, b, c]`: se firman `bytes[0..a]` y `bytes[b..b+c]`.
    pub byte_range: [u64; 4],
    /// Posición de los dígitos hexadecimales de `/Contents` (sin `<` ni `>`): `[inicio, fin)`.
    pub contents: (usize, usize),
}

impl FirmaPreparada {
    /// Los dos tramos firmados del archivo.
    pub fn tramos(&self) -> [&[u8]; 2] {
        let [a, b, c, d] = self.byte_range.map(|v| v as usize);
        [&self.bytes[a..a + b], &self.bytes[c..c + d]]
    }

    /// Bytes que caben en `/Contents`.
    pub fn capacidad(&self) -> usize {
        (self.contents.1 - self.contents.0) / 2
    }
}

/// Una firma digital tal como está en el archivo, sin interpretar la criptografía.
#[derive(Debug, Clone, Serialize)]
pub struct FirmaCruda {
    /// Nombre completo del campo.
    pub campo: String,
    pub byte_range: Vec<u64>,
    /// Contenido de `/Contents` (el CMS), sin los ceros de relleno del final.
    pub contents: Vec<u8>,
    pub sub_filter: String,
    /// `/M` (fecha declarada por el firmante, formato PDF `D:…`).
    pub m: Option<String>,
    pub nombre: Option<String>,
    pub razon: Option<String>,
    /// Página del widget (base 0), si se encontró.
    pub pagina: Option<u32>,
    pub visible: bool,
    /// `/Type /DocTimeStamp` (sello de tiempo del documento, no una firma de persona).
    pub sello_documento: bool,
}
