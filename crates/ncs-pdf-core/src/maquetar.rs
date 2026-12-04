// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Maquetado de un texto dentro de un ancho: párrafos por `\n`, corte voraz por palabras (una palabra más ancha
//! que la caja se corta por letras) y la posición de cada línea según la alineación. Puro: mide con la función
//! que recibe.

use crate::Alineacion;

/// Una línea ya cortada.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Linea {
    pub palabras: Vec<String>,
    /// Ancho natural (palabras más un espacio entre cada una), en puntos.
    pub ancho: f32,
    /// Última línea de su párrafo (no se justifica).
    pub fin_parrafo: bool,
}

#[cfg(test)]
impl Linea {
    pub(crate) fn texto(&self) -> String {
        self.palabras.join(" ")
    }
}

/// Quita los espacios del final de una línea (quedan «colgando», como en `white-space: pre-wrap`: no se ven ni
/// cuentan para alinear) y descuenta su ancho.
fn sin_espacios_al_final(palabras: &mut Vec<String>, ancho: &mut f32, espacio: f32) {
    while palabras.last().is_some_and(|p| p.is_empty()) {
        palabras.pop();
        *ancho = if palabras.is_empty() { 0.0 } else { *ancho - espacio };
    }
}

/// Corta `texto` en líneas de `ancho_max` puntos como máximo. `medir` da el ancho de un texto en puntos.
/// Los espacios se respetan como en la vista previa (`white-space: pre-wrap`): los seguidos y los del comienzo de un
/// párrafo ocupan su ancho (cada espacio de más es una «palabra» vacía); los del final de una línea cuelgan.
pub(crate) fn lineas(texto: &str, ancho_max: f32, medir: &dyn Fn(&str) -> f32) -> Vec<Linea> {
    let ancho_max = ancho_max.max(1.0);
    let espacio = medir(" ");
    let mut out = Vec::new();
    for parrafo in texto.split('\n') {
        let parrafo = parrafo.trim_end_matches('\r');
        let mut actual: Vec<String> = Vec::new();
        let mut ancho = 0.0f32;
        // La línea en curso empezó por un corte (y no al comienzo del párrafo).
        let mut cortada = false;
        for palabra in parrafo.split(' ') {
            if palabra.is_empty() {
                // Un espacio de más. Nunca corta la línea (cuelga); al comienzo de una línea cortada no se ve.
                if !(actual.is_empty() && cortada) {
                    ancho = if actual.is_empty() { 0.0 } else { ancho + espacio };
                    actual.push(String::new());
                }
                continue;
            }
            let w = medir(palabra);
            let con = if actual.is_empty() { w } else { ancho + espacio + w };
            if con <= ancho_max + 0.01 {
                actual.push(palabra.to_string());
                ancho = con;
                continue;
            }
            if actual.iter().any(|p| !p.is_empty()) {
                sin_espacios_al_final(&mut actual, &mut ancho, espacio);
                out.push(Linea { palabras: std::mem::take(&mut actual), ancho, fin_parrafo: false });
                ancho = 0.0;
                cortada = true;
            }
            let con = if actual.is_empty() { w } else { ancho + espacio + w };
            if con <= ancho_max + 0.01 {
                actual.push(palabra.to_string());
                ancho = con;
                continue;
            }
            // Más ancha que la caja: se corta por letras.
            if !actual.is_empty() {
                sin_espacios_al_final(&mut actual, &mut ancho, espacio);
                if !actual.is_empty() {
                    out.push(Linea { palabras: std::mem::take(&mut actual), ancho, fin_parrafo: false });
                }
                cortada = true;
            }
            let mut trozo = String::new();
            for c in palabra.chars() {
                let mut prueba = trozo.clone();
                prueba.push(c);
                if !trozo.is_empty() && medir(&prueba) > ancho_max + 0.01 {
                    let w = medir(&trozo);
                    out.push(Linea { palabras: vec![std::mem::take(&mut trozo)], ancho: w, fin_parrafo: false });
                    trozo.push(c);
                } else {
                    trozo = prueba;
                }
            }
            ancho = medir(&trozo);
            actual.push(trozo);
        }
        sin_espacios_al_final(&mut actual, &mut ancho, espacio);
        out.push(Linea { palabras: actual, ancho, fin_parrafo: true });
    }
    out
}

/// Dónde empieza la línea y cuánto se agrega en cada hueco entre palabras (justificado), en puntos.
pub(crate) fn posicion(l: &Linea, x0: f32, ancho: f32, alineacion: Alineacion) -> (f32, f32) {
    let sobra = (ancho - l.ancho).max(0.0);
    match alineacion {
        Alineacion::Izquierda => (x0, 0.0),
        Alineacion::Centro => (x0 + sobra / 2.0, 0.0),
        Alineacion::Derecha => (x0 + sobra, 0.0),
        Alineacion::Justificada => {
            let huecos = l.palabras.len().saturating_sub(1);
            if l.fin_parrafo || huecos == 0 { (x0, 0.0) } else { (x0, sobra / huecos as f32) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada carácter mide 1 punto.
    fn medir(s: &str) -> f32 {
        s.chars().count() as f32
    }

    fn textos(ls: &[Linea]) -> Vec<String> {
        ls.iter().map(|l| l.texto()).collect()
    }

    #[test]
    fn corta_por_palabras() {
        let ls = lineas("uno dos tres cuatro", 8.0, &medir);
        assert_eq!(textos(&ls), ["uno dos", "tres", "cuatro"]);
        assert_eq!(ls[0].ancho, 7.0);
        assert_eq!(ls.iter().map(|l| l.fin_parrafo).collect::<Vec<_>>(), [false, false, true]);
    }

    #[test]
    fn respeta_saltos() {
        let ls = lineas("Juan Pérez\nRUT 1-9\n\nfin", 50.0, &medir);
        assert_eq!(textos(&ls), ["Juan Pérez", "RUT 1-9", "", "fin"]);
        assert!(ls.iter().all(|l| l.fin_parrafo));
    }

    #[test]
    fn palabra_larga_se_corta() {
        let ls = lineas("a abcdefghij b", 4.0, &medir);
        assert_eq!(textos(&ls), ["a", "abcd", "efgh", "ij b"]);
    }

    #[test]
    fn alinea_centro_y_derecha() {
        let l = Linea { palabras: vec!["ab".into()], ancho: 2.0, fin_parrafo: true };
        assert_eq!(posicion(&l, 10.0, 10.0, Alineacion::Centro), (14.0, 0.0));
        assert_eq!(posicion(&l, 10.0, 10.0, Alineacion::Derecha), (18.0, 0.0));
        assert_eq!(posicion(&l, 10.0, 10.0, Alineacion::Izquierda), (10.0, 0.0));
        // Más ancha que la caja: empieza en el borde izquierdo.
        let larga = Linea { palabras: vec!["x".into()], ancho: 30.0, fin_parrafo: true };
        assert_eq!(posicion(&larga, 10.0, 10.0, Alineacion::Derecha), (10.0, 0.0));
    }

    #[test]
    fn justifica_salvo_ultima() {
        let ls = lineas("aa bb cc dd", 9.0, &medir);
        assert_eq!(textos(&ls), ["aa bb cc", "dd"]);
        assert_eq!(posicion(&ls[0], 0.0, 9.0, Alineacion::Justificada), (0.0, 0.5));
        assert_eq!(posicion(&ls[1], 0.0, 9.0, Alineacion::Justificada), (0.0, 0.0));
    }

    #[test]
    fn conserva_espacios_seguidos_y_al_empezar() {
        // Como la vista previa (`white-space: pre-wrap`): los espacios seguidos y los del comienzo ocupan su ancho.
        let ls = lineas("a  b", 10.0, &medir);
        assert_eq!(textos(&ls), ["a  b"]);
        assert_eq!(ls[0].ancho, 4.0);
        let ls = lineas("  a\nb   c", 10.0, &medir);
        assert_eq!(textos(&ls), ["  a", "b   c"]);
        assert_eq!((ls[0].ancho, ls[1].ancho), (3.0, 5.0));
        // Al cortar, los espacios quedan colgando al final de la línea: no se ven, no empujan ni empiezan la siguiente.
        let ls = lineas("aa  bb", 3.0, &medir);
        assert_eq!(textos(&ls), ["aa", "bb"]);
        assert_eq!(ls[0].ancho, 2.0);
        let ls = lineas("aa   ", 10.0, &medir);
        assert_eq!(textos(&ls), ["aa"]);
        assert_eq!(ls[0].ancho, 2.0);
    }

    #[test]
    fn vacio_da_una_linea_vacia() {
        assert_eq!(textos(&lineas("", 10.0, &medir)), [""]);
    }
}
