// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! La letra original de un bloque: dónde está en los recursos de la página y si se puede reutilizar para escribir
//! texto nuevo con ella. Se reutiliza si se sabe qué código escribir para cada carácter:
//! - con `/ToUnicode` (`bfchar` y `bfrange`), al revés: del carácter al código (un byte en las simples, dos en las
//!   compuestas `Identity-H`);
//! - sin `/ToUnicode`, solo las simples en WinAnsi (sin `/Differences`).
//!
//! Type3, las compuestas con otro CMap que `Identity-H` y las compuestas sin `/ToUnicode` no se reutilizan. Los
//! anchos salen de `/Widths` (desde `/FirstChar`) o de `/W` y `/DW`; una base 14 sin `/Widths` se mide con la letra
//! que trae MuPDF.
//!
//! El espacio no hace falta: muchos subconjuntos no lo traen (el generador separa las palabras moviendo la posición)
//! y al escribir se hace igual, con un desplazamiento del ancho del espacio de la letra o, si no lo tiene, 0,25 em.

use crate::fuentes::winansi;
use mupdf::pdf::PdfObject;
use mupdf::Font;
use std::collections::{BTreeMap, HashMap};

/// Tope de códigos de un `bfrange` o de un tramo de `/W` (evita bucles enormes con archivos dañados).
const MAX_TRAMO: u32 = 0x1_0000;

/// Las base 14 de texto (los nombres que MuPDF sabe medir sin el archivo de la letra).
const BASE14: [&str; 12] = [
    "Helvetica", "Helvetica-Bold", "Helvetica-Oblique", "Helvetica-BoldOblique",
    "Times-Roman", "Times-Bold", "Times-Italic", "Times-BoldItalic",
    "Courier", "Courier-Bold", "Courier-Oblique", "Courier-BoldOblique",
];

/// Cómo escribir con la letra original: código de cada carácter y ancho de cada código.
#[derive(Debug, Clone)]
pub(crate) struct Codificador {
    /// Carácter → código (ordenado: `disponibles` sale estable).
    codigos: BTreeMap<char, u32>,
    /// Códigos de dos bytes (compuesta `Identity-H`) o de uno (simple).
    dos_bytes: bool,
    /// Código → ancho en milésimas de em.
    anchos: HashMap<u32, f32>,
    /// Ancho de los códigos sin ancho propio (`/DW` o `/MissingWidth`).
    defecto: f32,
}

impl Codificador {
    /// Desde el diccionario de la fuente. `None` si no se puede reutilizar.
    pub(crate) fn desde_objeto(fuente: &PdfObject) -> Option<Codificador> {
        match nombre(fuente, "Subtype")?.as_str() {
            "Type0" => Self::compuesta(fuente),
            "Type1" | "MMType1" | "TrueType" => Self::simple(fuente),
            _ => None,
        }
    }

    fn compuesta(fuente: &PdfObject) -> Option<Codificador> {
        if nombre(fuente, "Encoding")? != "Identity-H" {
            return None;
        }
        let desc = fuente.get_dict("DescendantFonts").ok()??.get_array(0).ok()??;
        // Sin `/ToUnicode` no se sabe qué carácter es cada CID.
        let mut codigos = BTreeMap::new();
        for (cod, n, c) in tounicode(fuente)? {
            if n == 2 {
                codigos.entry(c).or_insert(cod);
            }
        }
        let defecto = numero(&desc, "DW").unwrap_or(1000.0);
        let anchos = desc.get_dict("W").ok().flatten().map(|w| leer_w(&w)).unwrap_or_default();
        if codigos.is_empty() {
            return None;
        }
        Some(Codificador { codigos, dos_bytes: true, anchos, defecto })
    }

    fn simple(fuente: &PdfObject) -> Option<Codificador> {
        let mut codigos = BTreeMap::new();
        let con_tounicode = match tounicode(fuente) {
            Some(tu) => {
                for (cod, n, c) in tu {
                    // Algunos CMaps de simples escriben el origen con dos bytes (`<0041>`): vale si cabe en uno.
                    if n == 1 || (n == 2 && cod < 256) {
                        codigos.entry(c).or_insert(cod);
                    }
                }
                true
            }
            None => {
                if !es_winansi(fuente) {
                    return None;
                }
                for u in 0x20..0x2200u32 {
                    if let Some(c) = char::from_u32(u)
                        && let Some(b) = winansi(c)
                    {
                        codigos.entry(c).or_insert(b as u32);
                    }
                }
                false
            }
        };
        let desc = fuente.get_dict("FontDescriptor").ok().flatten();
        let defecto = desc.as_ref().and_then(|d| numero(d, "MissingWidth")).unwrap_or(0.0);
        let mut anchos = HashMap::new();
        if let Some(ws) = fuente.get_dict("Widths").ok().flatten() {
            let primero = numero(fuente, "FirstChar").unwrap_or(0.0).max(0.0) as u32;
            for i in 0..ws.len().unwrap_or(0).min(256) {
                if let Some(w) = ws.get_array(i as i32).ok().flatten().and_then(|w| w.as_float().ok()) {
                    anchos.insert(primero + i as u32, w);
                }
            }
            let incrustada = desc.as_ref().is_some_and(|d| {
                ["FontFile", "FontFile2", "FontFile3"].iter().any(|k| d.get_dict(*k).ok().flatten().is_some())
            });
            if incrustada && !con_tounicode {
                // Un subconjunto sin `/ToUnicode`: solo los códigos con ancho tienen letra (lo más probable).
                codigos.retain(|_, cod| anchos.get(cod).is_some_and(|w| *w > 0.0));
            }
        } else {
            // Sin `/Widths` solo vale una base 14 sin incrustar: se mide con la de MuPDF.
            let base = nombre(fuente, "BaseFont")?;
            let base = sin_prefijo(&base);
            if !BASE14.contains(&base) {
                return None;
            }
            let letra = Font::new(base).ok()?;
            for (c, cod) in &codigos {
                let w = letra.encode_character(*c as i32).and_then(|g| letra.advance_glyph(g)).unwrap_or(0.0);
                anchos.insert(*cod, w * 1000.0);
            }
        }
        if codigos.is_empty() {
            return None;
        }
        Some(Codificador { codigos, dos_bytes: false, anchos, defecto })
    }

    /// Los bytes de `texto` en la codificación de la letra; `None` si falta algún carácter.
    pub(crate) fn codigos(&self, texto: &str) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(texto.len() * if self.dos_bytes { 2 } else { 1 });
        for c in texto.chars() {
            let cod = *self.codigos.get(&c)?;
            if self.dos_bytes {
                out.extend_from_slice(&(cod as u16).to_be_bytes());
            } else {
                out.push(cod as u8);
            }
        }
        Some(out)
    }

    /// ¿Se puede escribir `c` con la letra? (El espacio siempre: ver [`Codificador::espacio`].)
    pub(crate) fn tiene(&self, c: char) -> bool {
        c == ' ' || self.codigos.contains_key(&c)
    }

    /// Ancho del espacio en milésimas de em, si la letra tiene un código para él.
    pub(crate) fn espacio(&self) -> Option<f32> {
        self.codigos.get(&' ').map(|cod| self.anchos.get(cod).copied().unwrap_or(self.defecto))
    }

    /// Ancho de `texto` en puntos a `tamano` puntos (lo que la letra no tiene no suma).
    pub(crate) fn ancho(&self, texto: &str, tamano: f32) -> f32 {
        texto
            .chars()
            .filter_map(|c| self.codigos.get(&c))
            .map(|cod| self.anchos.get(cod).copied().unwrap_or(self.defecto))
            .sum::<f32>()
            / 1000.0
            * tamano
    }

    /// Los caracteres que la letra puede escribir, en orden. Siempre con el espacio (ver [`Codificador::tiene`]).
    pub(crate) fn disponibles(&self) -> String {
        let mut cs: Vec<char> = self.codigos.keys().copied().collect();
        if !self.codigos.contains_key(&' ') {
            cs.insert(0, ' ');
        }
        cs.into_iter().collect()
    }
}

/// Una fuente encontrada en los recursos de una página (o de un formulario que la página usa). Para escribir con
/// ella se agrega `objeto` a los recursos de la página con un nombre propio.
pub(crate) struct FuentePagina {
    /// `/BaseFont` completo (con el prefijo de subconjunto, si lo tiene).
    pub base: String,
    pub objeto: PdfObject,
}

/// Busca en los recursos de la página (y de sus formularios) la fuente que MuPDF llama `nombre` (su `/BaseFont`,
/// cortado a 31 caracteres).
pub(crate) fn buscar(pagina: &PdfObject, nombre_mupdf: &str) -> Option<FuentePagina> {
    let recursos = pagina.get_dict_inheritable("Resources").ok()??;
    buscar_en(&recursos, nombre_mupdf, 0)
}

fn buscar_en(recursos: &PdfObject, nombre_mupdf: &str, prof: u32) -> Option<FuentePagina> {
    if prof > 3 {
        return None;
    }
    if let Some(fuentes) = recursos.get_dict("Font").ok().flatten() {
        for i in 0..fuentes.dict_len().unwrap_or(0) as i32 {
            let Some(f) = fuentes.get_dict_val(i).ok().flatten() else { continue };
            let mut bases: Vec<String> = nombre(&f, "BaseFont").into_iter().collect();
            if let Some(d) = f.get_dict("DescendantFonts").ok().flatten().and_then(|d| d.get_array(0).ok().flatten()) {
                bases.extend(nombre(&d, "BaseFont"));
            }
            if let Some(base) = bases.into_iter().find(|b| coincide(b, nombre_mupdf)) {
                return Some(FuentePagina { base, objeto: f });
            }
        }
    }
    let xobjs = recursos.get_dict("XObject").ok().flatten()?;
    for i in 0..xobjs.dict_len().unwrap_or(0).min(256) as i32 {
        let Some(x) = xobjs.get_dict_val(i).ok().flatten() else { continue };
        if nombre(&x, "Subtype").as_deref() != Some("Form") {
            continue;
        }
        if let Some(r) = x.get_dict("Resources").ok().flatten()
            && let Some(f) = buscar_en(&r, nombre_mupdf, prof + 1)
        {
            return Some(f);
        }
    }
    None
}

/// ¿El `/BaseFont` es la letra que MuPDF llama `nombre_mupdf`? MuPDF guarda el nombre en 31 caracteres.
fn coincide(base: &str, nombre_mupdf: &str) -> bool {
    base == nombre_mupdf || (nombre_mupdf.len() >= 31 && base.starts_with(nombre_mupdf))
}

/// Sin el prefijo de subconjunto (`ABCDEF+`).
pub(crate) fn sin_prefijo(nombre: &str) -> &str {
    let b = nombre.as_bytes();
    if b.len() > 7 && b[6] == b'+' && b[..6].iter().all(|c| c.is_ascii_uppercase()) {
        &nombre[7..]
    } else {
        nombre
    }
}

fn nombre(o: &PdfObject, clave: &str) -> Option<String> {
    let v = o.get_dict(clave).ok()??;
    let n = v.as_name().ok()?;
    if n.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(&n).into_owned())
}

fn numero(o: &PdfObject, clave: &str) -> Option<f32> {
    let v = o.get_dict(clave).ok()??;
    if v.is_number().ok()? { v.as_float().ok() } else { None }
}

/// `/Encoding /WinAnsiEncoding`, o un diccionario con esa `/BaseEncoding` y sin `/Differences`.
fn es_winansi(fuente: &PdfObject) -> bool {
    let Some(e) = fuente.get_dict("Encoding").ok().flatten() else { return false };
    if e.is_name().unwrap_or(false) {
        return e.as_name().is_ok_and(|n| n == b"WinAnsiEncoding");
    }
    e.is_dict().unwrap_or(false)
        && e.get_dict("Differences").ok().flatten().is_none()
        && nombre(&e, "BaseEncoding").as_deref() == Some("WinAnsiEncoding")
}

/// `/ToUnicode` leído: `(código, bytes del código, carácter)`.
fn tounicode(fuente: &PdfObject) -> Option<Vec<(u32, usize, char)>> {
    let s = fuente.get_dict("ToUnicode").ok()??;
    if !s.is_stream().ok()? {
        return None;
    }
    Some(leer_tounicode(&s.read_stream().ok()?))
}

/// Anchos de `/W` de una compuesta: `c [w1 w2 …]` o `c_primero c_ultimo w`.
fn leer_w(w: &PdfObject) -> HashMap<u32, f32> {
    let mut out = HashMap::new();
    let n = w.len().unwrap_or(0) as i32;
    let num = |i: i32| w.get_array(i).ok().flatten().filter(|v| v.is_number().unwrap_or(false)).and_then(|v| v.as_float().ok());
    let mut i = 0;
    while i < n {
        let Some(primero) = num(i) else { break };
        let primero = primero.max(0.0) as u32;
        let Some(sig) = w.get_array(i + 1).ok().flatten() else { break };
        if sig.is_array().unwrap_or(false) {
            for k in 0..sig.len().unwrap_or(0).min(MAX_TRAMO as usize) {
                if let Some(v) = sig.get_array(k as i32).ok().flatten().and_then(|v| v.as_float().ok()) {
                    out.insert(primero + k as u32, v);
                }
            }
            i += 2;
        } else {
            let (Some(ultimo), Some(ancho)) = (num(i + 1), num(i + 2)) else { break };
            let ultimo = (ultimo.max(0.0) as u32).min(primero.saturating_add(MAX_TRAMO));
            for c in primero..=ultimo {
                out.insert(c, ancho);
            }
            i += 3;
        }
    }
    out
}

#[derive(Debug, PartialEq)]
enum Ficha {
    Hex(Vec<u8>),
    Abre,
    Cierra,
    Palabra(String),
}

/// Fichas de un CMap: cadenas hexadecimales, corchetes y palabras (lo demás se salta).
fn fichas(datos: &[u8]) -> Vec<Ficha> {
    let mut out = Vec::new();
    let mut i = 0;
    let es_delim = |c: u8| c.is_ascii_whitespace() || b"<>[]()/%{}".contains(&c);
    while i < datos.len() {
        let c = datos[i];
        match c {
            _ if c.is_ascii_whitespace() => i += 1,
            b'%' => {
                while i < datos.len() && datos[i] != b'\n' && datos[i] != b'\r' {
                    i += 1;
                }
            }
            b'<' if datos.get(i + 1) == Some(&b'<') => i += 2,
            b'>' if datos.get(i + 1) == Some(&b'>') => i += 2,
            b'<' => {
                let mut digitos = Vec::new();
                i += 1;
                while i < datos.len() && datos[i] != b'>' {
                    if let Some(d) = (datos[i] as char).to_digit(16) {
                        digitos.push(d as u8);
                    }
                    i += 1;
                }
                i += 1;
                if digitos.len() % 2 == 1 {
                    digitos.push(0);
                }
                out.push(Ficha::Hex(digitos.chunks(2).map(|p| p[0] * 16 + p[1]).collect()));
            }
            b'[' => {
                out.push(Ficha::Abre);
                i += 1;
            }
            b']' => {
                out.push(Ficha::Cierra);
                i += 1;
            }
            b'(' => {
                // Cadena literal (no se usa en bfchar/bfrange): se salta, con paréntesis anidados.
                let mut nivel = 0;
                while i < datos.len() {
                    match datos[i] {
                        b'\\' => i += 1,
                        b'(' => nivel += 1,
                        b')' => {
                            nivel -= 1;
                            if nivel == 0 {
                                i += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
            }
            _ => {
                let inicio = i;
                i += 1;
                while i < datos.len() && !es_delim(datos[i]) {
                    i += 1;
                }
                out.push(Ficha::Palabra(String::from_utf8_lossy(&datos[inicio..i]).into_owned()));
            }
        }
    }
    out
}

/// Código como número (big endian).
fn valor(b: &[u8]) -> u32 {
    b.iter().take(4).fold(0u32, |v, x| (v << 8) | *x as u32)
}

/// El destino UTF-16BE de un `bfchar`/`bfrange`, si es un solo carácter.
fn un_caracter(b: &[u8]) -> Option<char> {
    if !b.len().is_multiple_of(2) || b.is_empty() {
        return None;
    }
    let u: Vec<u16> = b.chunks(2).map(|p| u16::from_be_bytes([p[0], p[1]])).collect();
    let mut cs = char::decode_utf16(u);
    let c = cs.next()?.ok()?;
    if cs.next().is_some() { None } else { Some(c) }
}

/// Destino de un `bfrange` sumando `k` a su última unidad UTF-16.
fn sumar(b: &[u8], k: u32) -> Vec<u8> {
    let mut v = b.to_vec();
    if v.len() >= 2 {
        let n = v.len();
        let u = u16::from_be_bytes([v[n - 2], v[n - 1]]).wrapping_add(k as u16);
        v[n - 2..].copy_from_slice(&u.to_be_bytes());
    }
    v
}

/// Lee los `bfchar` y `bfrange` de un CMap `/ToUnicode`: `(código, bytes del código, carácter)`. Los destinos de
/// más de un carácter (ligaduras) no sirven para escribir y se dejan afuera.
pub(crate) fn leer_tounicode(datos: &[u8]) -> Vec<(u32, usize, char)> {
    let fs = fichas(datos);
    let mut out = Vec::new();
    let mut i = 0;
    let hex = |i: usize| match fs.get(i) {
        Some(Ficha::Hex(b)) => Some(b),
        _ => None,
    };
    while i < fs.len() {
        match &fs[i] {
            Ficha::Palabra(p) if p == "beginbfchar" => {
                i += 1;
                while let (Some(src), Some(dst)) = (hex(i), hex(i + 1)) {
                    if let Some(c) = un_caracter(dst) {
                        out.push((valor(src), src.len(), c));
                    }
                    i += 2;
                }
            }
            Ficha::Palabra(p) if p == "beginbfrange" => {
                i += 1;
                while let (Some(lo), Some(hi)) = (hex(i), hex(i + 1)) {
                    let (a, b) = (valor(lo), valor(hi));
                    let n = if b >= a { (b - a).min(MAX_TRAMO - 1) } else { 0 };
                    if let Some(dst) = hex(i + 2) {
                        if b >= a {
                            for k in 0..=n {
                                if let Some(c) = un_caracter(&sumar(dst, k)) {
                                    out.push((a + k, lo.len(), c));
                                }
                            }
                        }
                        i += 3;
                    } else if fs.get(i + 2) == Some(&Ficha::Abre) {
                        let mut j = i + 3;
                        let mut k = 0;
                        while let Some(dst) = hex(j) {
                            if b >= a
                                && k <= n
                                && let Some(c) = un_caracter(dst)
                            {
                                out.push((a + k, lo.len(), c));
                            }
                            k += 1;
                            j += 1;
                        }
                        i = j + 1; // salta el `]`
                    } else {
                        break;
                    }
                }
            }
            _ => i += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mupdf::pdf::PdfDocument;

    const CMAP: &str = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
/CMapName /Adobe-Identity-UCS def /CMapType 2 def
1 begincodespacerange <0000> <FFFF> endcodespacerange
% comentario <0099> <0041>
3 beginbfchar
<0001> <0041>
<0002> <00F1>
<0007> <00660069>
endbfchar
2 beginbfrange
<0003> <0005> <0061>
<0010> <0011> [<00E1> <00E9>]
endbfrange
endcmap CMapName currentdict /CMap defineresource pop end end";

    /// Una fuente de prueba: `dict` con `/ToUnicode` (si viene `cmap`) en un documento nuevo.
    fn fuente(doc: &mut PdfDocument, dict: &str, cmap: Option<&str>) -> PdfObject {
        let mut f = doc.new_object_from_str(dict).unwrap();
        if let Some(cmap) = cmap {
            let mut s = doc.add_object(&doc.new_dict().unwrap()).unwrap();
            s.write_stream_string(cmap).unwrap();
            f.dict_put("ToUnicode", s).unwrap();
        }
        f
    }

    #[test]
    fn tounicode_bfrange_y_bfchar() {
        let mut m: Vec<(u32, usize, char)> = leer_tounicode(CMAP.as_bytes());
        m.sort();
        // La ligadura «fi» (<0007>) y lo comentado no cuentan.
        assert_eq!(
            m,
            [(1, 2, 'A'), (2, 2, 'ñ'), (3, 2, 'a'), (4, 2, 'b'), (5, 2, 'c'), (0x10, 2, 'á'), (0x11, 2, 'é')]
        );
        // Un byte por código, en una sola línea.
        assert_eq!(leer_tounicode(b"1 beginbfchar <41><0058> endbfchar"), [(0x41, 1, 'X')]);

        let mut doc = PdfDocument::new();
        let f = fuente(
            &mut doc,
            "<< /Type /Font /Subtype /Type0 /BaseFont /ABCDEF+Calibri /Encoding /Identity-H \
             /DescendantFonts [ << /Type /Font /Subtype /CIDFontType2 /BaseFont /ABCDEF+Calibri /DW 500 >> ] >>",
            Some(CMAP),
        );
        let c = Codificador::desde_objeto(&f).expect("Identity-H con ToUnicode se reutiliza");
        assert_eq!(c.codigos("Añá"), Some(vec![0, 1, 0, 2, 0, 0x10]));
        assert_eq!(c.codigos("Az"), None);
        // Sin espacio en el /ToUnicode: igual se ofrece (se escribe moviendo la posición).
        assert_eq!(c.disponibles(), " Aabcáéñ");
        assert!(c.tiene(' ') && c.tiene('á') && !c.tiene('z'));
        assert_eq!(c.espacio(), None);

        // Simple con ToUnicode: un byte por código.
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /TrueType /BaseFont /XYZABC+Arial /FirstChar 65 /LastChar 66 /Widths [500 600] >>", Some("2 beginbfchar <41> <0048> <42> <006F> endbfchar"));
        let c = Codificador::desde_objeto(&f).unwrap();
        assert_eq!(c.codigos("Ho"), Some(vec![0x41, 0x42]));

        // Sin ToUnicode: WinAnsi si lo dice la codificación; si no, no se sabe.
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>", None);
        assert_eq!(Codificador::desde_objeto(&f).unwrap().codigos("ñ€"), Some(vec![0xF1, 0x80]));
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /B] >> >>", None);
        assert!(Codificador::desde_objeto(&f).is_none());
        // Type3, otro CMap que Identity-H, o compuesta sin ToUnicode: no se reutilizan.
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] /Encoding /WinAnsiEncoding >>", Some(CMAP));
        assert!(Codificador::desde_objeto(&f).is_none());
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /Type0 /Encoding /UniJIS-UCS2-H /DescendantFonts [ << /Subtype /CIDFontType0 >> ] >>", Some(CMAP));
        assert!(Codificador::desde_objeto(&f).is_none());
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /Type0 /Encoding /Identity-H /DescendantFonts [ << /Subtype /CIDFontType2 >> ] >>", None);
        assert!(Codificador::desde_objeto(&f).is_none());
    }

    #[test]
    fn anchos_w_y_widths() {
        let mut doc = PdfDocument::new();
        // Simple: /Widths desde /FirstChar 65 («A» 500, «B» 600); lo de afuera usa /MissingWidth.
        let f = fuente(
            &mut doc,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Algo /Encoding /WinAnsiEncoding /FirstChar 65 /LastChar 66 \
             /Widths [500 600] /FontDescriptor << /Type /FontDescriptor /MissingWidth 250 >> >>",
            None,
        );
        let c = Codificador::desde_objeto(&f).unwrap();
        assert!((c.ancho("AB", 10.0) - 11.0).abs() < 1e-4);
        assert!((c.ancho("AC", 10.0) - 7.5).abs() < 1e-4);

        // Compuesta: /W con las dos formas; /DW para lo demás.
        let cmap = "4 beginbfchar <0001> <0061> <0002> <0062> <000A> <0078> <000D> <0079> endbfchar";
        let f = fuente(
            &mut doc,
            "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H /DescendantFonts [ << /Type /Font \
             /Subtype /CIDFontType2 /BaseFont /F /W [1 [400 500] 10 12 700] /DW 1000 >> ] >>",
            Some(cmap),
        );
        let c = Codificador::desde_objeto(&f).unwrap();
        assert!((c.ancho("abxy", 1.0) - (0.4 + 0.5 + 0.7 + 1.0)).abs() < 1e-4, "{}", c.ancho("abxy", 1.0));

        // Base 14 sin /Widths: se mide con la de MuPDF (Helvetica «A» = 667).
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>", None);
        let c = Codificador::desde_objeto(&f).unwrap();
        assert!((c.ancho("A", 1000.0) - 667.0).abs() < 1.5);
        assert!((c.espacio().unwrap() - 278.0).abs() < 1.5, "{:?}", c.espacio());
        // Otra sin incrustar y sin /Widths: no se sabe medir.
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /TrueType /BaseFont /Calibri /Encoding /WinAnsiEncoding >>", None);
        assert!(Codificador::desde_objeto(&f).is_none());
    }

    #[test]
    fn sin_codigos_utiles_no_se_reutiliza() {
        let mut doc = PdfDocument::new();
        // Simple con ToUnicode de origen de 2 bytes: vale si el código cabe en un byte.
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /TrueType /BaseFont /A /FirstChar 65 /LastChar 66 /Widths [500 600] >>", Some("2 beginbfchar <0041> <0048> <0142> <006F> endbfchar"));
        let c = Codificador::desde_objeto(&f).unwrap();
        assert_eq!(c.disponibles(), " H");
        assert_eq!(c.codigos("H"), Some(vec![0x41]));
        // Simple sin ningún código de un byte: no se reutiliza.
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /TrueType /BaseFont /A /FirstChar 65 /LastChar 66 /Widths [500 600] >>", Some("1 beginbfchar <0142> <006F> endbfchar"));
        assert!(Codificador::desde_objeto(&f).is_none());
        // Identity-H con ToUnicode de un byte: no se reutiliza.
        let f = fuente(&mut doc, "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H /DescendantFonts [ << /Subtype /CIDFontType2 >> ] >>", Some("1 beginbfchar <41> <0048> endbfchar"));
        assert!(Codificador::desde_objeto(&f).is_none());
    }

    #[test]
    fn quita_prefijo() {
        assert_eq!(sin_prefijo("ABCDEF+Calibri-Bold"), "Calibri-Bold");
        assert_eq!(sin_prefijo("Helvetica"), "Helvetica");
        assert_eq!(sin_prefijo("abcdef+x"), "abcdef+x");
        assert!(coincide("ABCDEF+TimesNewRomanPS-BoldItalicMT", "ABCDEF+TimesNewRomanPS-BoldItal"));
        assert!(!coincide("Helvetica-Bold", "Helvetica"));
    }
}
