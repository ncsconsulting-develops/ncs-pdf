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
    /// Restricciones del autor: ¿deja modificar el contenido? (`false` solo en un PDF cifrado que no lo permite).
    pub permite_editar: bool,
    /// ¿Deja agregar anotaciones (marcas)?
    pub permite_anotar: bool,
    /// ¿Deja imprimir? (lo usa la impresión desde la interfaz, fuera de macOS).
    pub permite_imprimir: bool,
    /// Certificación DocMDP (`/Perms /DocMDP`): `P` = 1 (sin cambios), 2 (formularios y firmas) o 3 (y anotaciones).
    pub docmdp: Option<i32>,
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

// ── Escribir y editar (etapa 5) ─────────────────────────────────────────────────────────────────────────

/// Familia de letra para escribir. `Original`: la del bloque que se edita (si sirve; si no, la más parecida).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Familia {
    Original,
    Helvetica,
    Times,
    Courier,
    #[serde(rename = "notosans")]
    NotoSans,
    #[serde(rename = "notoserif")]
    NotoSerif,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Alineacion {
    Izquierda,
    Centro,
    Derecha,
    Justificada,
}

/// Estilo de un texto escrito. `tamano` en puntos; `interlineado` (distancia entre líneas base) en puntos, o 1,2 ×
/// tamaño si no viene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EstiloTexto {
    pub familia: Familia,
    #[serde(default)]
    pub negrita: bool,
    #[serde(default)]
    pub cursiva: bool,
    pub tamano: f32,
    pub color: [u8; 3],
    pub alineacion: Alineacion,
    #[serde(default)]
    pub interlineado: Option<f32>,
}

/// Una línea de un bloque de texto: su caja y su línea base (vista).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineaTexto {
    pub rect: RectPt,
    /// `y` de la línea base.
    pub base: f32,
    pub texto: String,
}

/// Un bloque de texto (párrafo) de una página, para editarlo. Coordenadas de vista; solo texto horizontal.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BloqueTexto {
    pub pagina: u32,
    /// Posición del bloque en la página (para encontrarlo al guardar).
    pub indice: u32,
    pub rect: RectPt,
    pub lineas: Vec<LineaTexto>,
    /// Texto para editar: las líneas cortadas solas se unen con un espacio; las demás, con `\n`.
    pub texto: String,
    /// Nombre de la letra original (sin el prefijo de subconjunto `ABCDEF+`).
    pub fuente: String,
    /// La familia incluida más parecida (si la original no sirve).
    pub familia: Familia,
    pub negrita: bool,
    pub cursiva: bool,
    pub tamano: f32,
    pub color: [u8; 3],
    pub interlineado: f32,
    pub alineacion: Alineacion,
    /// Caracteres que la letra original puede escribir; `None` si no se puede reutilizar.
    pub disponibles: Option<String>,
    /// Color de fondo detectado alrededor del bloque.
    pub fondo: [u8; 3],
}

/// Un cuadro de texto nuevo: `rect` en vista. Se usa el ancho (el texto se corta a ese ancho) y el borde de arriba:
/// la primera línea base va a 0,8 × tamaño de ese borde. Si el texto ocupa más, crece hacia abajo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextoNuevo {
    pub pagina: u32,
    pub rect: RectPt,
    pub texto: String,
    pub estilo: EstiloTexto,
}

/// Un bloque de texto existente con su texto nuevo. `rect` es el del bloque al leerlo (comprueba que es el mismo).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BloqueEditado {
    pub pagina: u32,
    pub indice: u32,
    pub rect: RectPt,
    pub texto: String,
    pub estilo: EstiloTexto,
}

/// Un rectángulo que tapa. Con `borrar`, lo de abajo se quita del archivo (texto, imágenes, trazos cubiertos).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tapa {
    pub pagina: u32,
    pub rect: RectPt,
    pub color: [u8; 3],
    pub borrar: bool,
}

/// Una marca: anotación estándar (resaltado, subrayado, tachado, rectángulo, línea o flecha, trazo, nota).
/// Puntos y cuadriláteros en vista; los cuadriláteros como `[x0,y0, x1,y1, x2,y2, x3,y3]` (arriba izq., arriba der.,
/// abajo izq., abajo der.).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Marca {
    Resaltado { pagina: u32, quads: Vec<[f32; 8]>, color: [u8; 3], opacidad: f32 },
    Subrayado { pagina: u32, quads: Vec<[f32; 8]>, color: [u8; 3], opacidad: f32 },
    Tachado { pagina: u32, quads: Vec<[f32; 8]>, color: [u8; 3], opacidad: f32 },
    Rectangulo { pagina: u32, rect: RectPt, color: [u8; 3], grosor: f32, opacidad: f32 },
    Linea { pagina: u32, a: [f32; 2], b: [f32; 2], flecha: bool, color: [u8; 3], grosor: f32, opacidad: f32 },
    Trazo { pagina: u32, trazos: Vec<Vec<[f32; 2]>>, color: [u8; 3], grosor: f32, opacidad: f32 },
    /// Nota con un ícono de 20 × 20 pt cuya esquina de arriba a la izquierda es (`x`, `y`).
    Nota { pagina: u32, x: f32, y: f32, texto: String, color: [u8; 3] },
}

impl Marca {
    pub fn pagina(&self) -> u32 {
        match self {
            Marca::Resaltado { pagina, .. }
            | Marca::Subrayado { pagina, .. }
            | Marca::Tachado { pagina, .. }
            | Marca::Rectangulo { pagina, .. }
            | Marca::Linea { pagina, .. }
            | Marca::Trazo { pagina, .. }
            | Marca::Nota { pagina, .. } => *pagina,
        }
    }
}

/// Todo lo que se escribe y edita en una copia.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ediciones {
    #[serde(default)]
    pub textos: Vec<TextoNuevo>,
    #[serde(default)]
    pub bloques: Vec<BloqueEditado>,
    #[serde(default)]
    pub tapas: Vec<Tapa>,
    #[serde(default)]
    pub marcas: Vec<Marca>,
}

impl Ediciones {
    /// ¿Cambia el contenido de las páginas (y no solo agrega marcas)?
    pub fn toca_contenido(&self) -> bool {
        !(self.textos.is_empty() && self.bloques.is_empty() && self.tapas.is_empty())
    }
}

/// Cómo quedó la copia editada.
#[derive(Debug, Clone, Serialize)]
pub struct ResultadoEdicion {
    /// `Contenido`: copia completa; `Incremental`: solo marcas agregadas a un PDF firmado.
    pub modo: ModoFirma,
    /// Bloques escritos con una letra parecida porque la original no tenía todos los caracteres (o no se puede
    /// reutilizar).
    pub sustituidas: u32,
    /// Algún carácter no se pudo escribir y salió como «?».
    pub sin_letra: bool,
}

/// Lo que hace falta para convertir un documento abierto fuera del hilo del motor: los bytes originales y la
/// contraseña con la que se abrió (el contexto de MuPDF es por hilo: cada conversión abre su propia copia).
#[derive(Clone)]
pub struct Fuente {
    pub bytes: std::sync::Arc<Vec<u8>>,
    pub contrasena: Option<String>,
}

/// Formato de las imágenes que salen de un PDF.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum FormatoImagen {
    Png,
    Jpg,
}

/// Qué páginas del PDF pasar a imágenes, a cuántos puntos por pulgada y dónde dejarlas.
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OpcionesImagenes {
    pub formato: FormatoImagen,
    /// Se acota a 36..=600.
    pub ppp: u32,
    /// Base 0; vacío = todas.
    pub paginas: Vec<u32>,
    pub carpeta: PathBuf,
    /// Los archivos se llaman `<base>-<n>.<ext>`.
    pub base: String,
}
