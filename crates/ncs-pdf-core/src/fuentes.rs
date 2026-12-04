// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Letras para escribir: las «base 14» de PDF (Helvetica, Times, Courier: las URW que trae MuPDF, que en el PDF se
//! nombran sin incrustar porque todo lector las tiene) y Noto Sans / Noto Serif (OFL-1.1), incluidas en el programa
//! recortadas a WinAnsi y que se incrustan donde se usan. Todas se escriben en WinAnsi: alcanza para el español.

use crate::{EngineError, Familia};
use mupdf::Font;

macro_rules! fuente {
    ($n:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/fuentes/", $n))
    };
}

const NOTO_SANS: [&[u8]; 4] = [
    fuente!("NotoSans-Regular.ttf"),
    fuente!("NotoSans-Bold.ttf"),
    fuente!("NotoSans-Italic.ttf"),
    fuente!("NotoSans-BoldItalic.ttf"),
];
const NOTO_SERIF: [&[u8]; 4] = [
    fuente!("NotoSerif-Regular.ttf"),
    fuente!("NotoSerif-Bold.ttf"),
    fuente!("NotoSerif-Italic.ttf"),
    fuente!("NotoSerif-BoldItalic.ttf"),
];

/// Índice del estilo: normal, negrita, cursiva, negrita cursiva.
fn estilo(negrita: bool, cursiva: bool) -> usize {
    negrita as usize + 2 * cursiva as usize
}

/// Nombre PostScript de la letra base 14, o `None` si la familia no es base 14.
pub(crate) fn nombre_base14(familia: Familia, negrita: bool, cursiva: bool) -> Option<&'static str> {
    let i = estilo(negrita, cursiva);
    Some(match familia {
        Familia::Helvetica => ["Helvetica", "Helvetica-Bold", "Helvetica-Oblique", "Helvetica-BoldOblique"][i],
        Familia::Times => ["Times-Roman", "Times-Bold", "Times-Italic", "Times-BoldItalic"][i],
        Familia::Courier => ["Courier", "Courier-Bold", "Courier-Oblique", "Courier-BoldOblique"][i],
        _ => return None,
    })
}

/// Bytes de la letra incluida (Noto), si la familia es una de ellas.
pub(crate) fn bytes_incluidos(familia: Familia, negrita: bool, cursiva: bool) -> Option<&'static [u8]> {
    let i = estilo(negrita, cursiva);
    match familia {
        Familia::NotoSans => Some(NOTO_SANS[i]),
        Familia::NotoSerif => Some(NOTO_SERIF[i]),
        _ => None,
    }
}

/// La letra para medir (y, las Noto, para incrustar). `Original` no es una letra: es un error pedirla aquí.
pub(crate) fn letra(familia: Familia, negrita: bool, cursiva: bool) -> Result<Font, EngineError> {
    if let Some(n) = nombre_base14(familia, negrita, cursiva) {
        return Ok(Font::new(n)?);
    }
    match bytes_incluidos(familia, negrita, cursiva) {
        Some(b) => Ok(Font::from_bytes(&format!("{familia:?}"), b)?),
        None => Err(EngineError::Internal("letra original pedida como incluida".into())),
    }
}

/// Código WinAnsi (cp1252) de un carácter, si lo tiene.
pub(crate) fn winansi(c: char) -> Option<u8> {
    let u = c as u32;
    if (0x20..0x7F).contains(&u) || (0xA0..=0xFF).contains(&u) {
        return Some(u as u8);
    }
    const ALTOS: [(u32, u8); 27] = [
        (0x20AC, 0x80), (0x201A, 0x82), (0x0192, 0x83), (0x201E, 0x84), (0x2026, 0x85), (0x2020, 0x86), (0x2021, 0x87),
        (0x02C6, 0x88), (0x2030, 0x89), (0x0160, 0x8A), (0x2039, 0x8B), (0x0152, 0x8C), (0x017D, 0x8E), (0x2018, 0x91),
        (0x2019, 0x92), (0x201C, 0x93), (0x201D, 0x94), (0x2022, 0x95), (0x2013, 0x96), (0x2014, 0x97), (0x02DC, 0x98),
        (0x2122, 0x99), (0x0161, 0x9A), (0x203A, 0x9B), (0x0153, 0x9C), (0x017E, 0x9E), (0x0178, 0x9F),
    ];
    ALTOS.iter().find(|(c, _)| *c == u).map(|(_, b)| *b)
}

/// Texto en WinAnsi; lo que no tiene sale como «?». Devuelve también si hubo que reemplazar algo.
pub(crate) fn a_winansi(texto: &str) -> (Vec<u8>, bool) {
    let mut faltan = false;
    let bytes = texto
        .chars()
        .map(|c| {
            winansi(c).unwrap_or_else(|| {
                faltan = true;
                b'?'
            })
        })
        .collect();
    (bytes, faltan)
}

/// Ancho de `texto` en puntos con la letra `font` a `tamano` puntos (lo que WinAnsi no tiene se mide como «?»).
pub(crate) fn ancho(font: &Font, texto: &str, tamano: f32) -> f32 {
    texto
        .chars()
        .map(|c| {
            let c = if winansi(c).is_some() { c } else { '?' };
            font.encode_character(c as i32).and_then(|g| font.advance_glyph(g)).unwrap_or(0.5)
        })
        .sum::<f32>()
        * tamano
}

/// La familia incluida más parecida a una letra por su nombre (sin el prefijo de subconjunto): mono, serif o sans.
pub(crate) fn parecida(nombre: &str) -> (Familia, bool, bool) {
    let n = nombre.to_ascii_lowercase();
    let tiene = |xs: &[&str]| xs.iter().any(|x| n.contains(x));
    let familia = if tiene(&["courier", "mono", "consol", "menlo", "typewriter", "code"]) {
        Familia::Courier
    } else if tiene(&[
        "times", "serif", "roman", "georgia", "garamond", "cambria", "book", "minion", "palatino", "caslon", "baskerville",
        "bodoni", "century", "cmr", "lmroman", "tinos", "charis", "liberationserif",
    ]) && !tiene(&["sans"])
    {
        Familia::Times
    } else {
        Familia::Helvetica
    };
    let negrita = tiene(&["bold", "black", "heavy", "semibold", "demi", "-bd", "cmbx"]);
    let cursiva = tiene(&["italic", "oblique", "-it", "cmti", "cursiva"]);
    (familia, negrita, cursiva)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winansi_espanol() {
        for c in "áéíóúñüÁÉÍÓÚÑÜ¿¡—–€“”‘’…•ºª°".chars() {
            assert!(winansi(c).is_some(), "falta {c}");
        }
        assert_eq!(winansi('—'), Some(0x97));
        assert_eq!(winansi('ñ'), Some(0xF1));
        assert_eq!(winansi('日'), None);
        assert_eq!(a_winansi("año 日"), (vec![b'a', 0xF1, b'o', b' ', b'?'], true));
    }

    #[test]
    fn noto_tiene_latin1() {
        for (f, n, c) in [(Familia::NotoSans, false, false), (Familia::NotoSerif, true, true)] {
            let font = letra(f, n, c).unwrap();
            for ch in "AZaz09áéíóúñüÑ¿¡—€".chars() {
                assert!(font.encode_character(ch as i32).unwrap() > 0, "{f:?} sin {ch}");
            }
        }
    }

    #[test]
    fn helvetica_mide_como_adobe() {
        // Métricas de Adobe: Helvetica «A» = 667, Times «A» = 722, Courier = 600 (milésimas de em).
        let h = letra(Familia::Helvetica, false, false).unwrap();
        assert!((ancho(&h, "A", 1000.0) - 667.0).abs() < 1.5);
        let t = letra(Familia::Times, false, false).unwrap();
        assert!((ancho(&t, "A", 1000.0) - 722.0).abs() < 1.5);
        let c = letra(Familia::Courier, true, true).unwrap();
        assert!((ancho(&c, "Hola", 10.0) - 24.0).abs() < 0.05);
        assert_eq!(nombre_base14(Familia::Times, true, true), Some("Times-BoldItalic"));
        assert_eq!(nombre_base14(Familia::NotoSans, false, false), None);
    }

    #[test]
    fn familia_parecida_por_nombre() {
        assert_eq!(parecida("TimesNewRomanPS-BoldMT"), (Familia::Times, true, false));
        assert_eq!(parecida("Calibri-Italic"), (Familia::Helvetica, false, true));
        assert_eq!(parecida("CourierNewPSMT"), (Familia::Courier, false, false));
        assert_eq!(parecida("NotoSans-Regular"), (Familia::Helvetica, false, false));
        assert_eq!(parecida("Georgia"), (Familia::Times, false, false));
    }
}
