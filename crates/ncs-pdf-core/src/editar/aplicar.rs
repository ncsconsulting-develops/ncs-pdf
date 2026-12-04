// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Aplicar las ediciones y guardar una copia. Por página, en este orden:
//!
//! 1. Las tapas «de verdad» se aplican como redacción de MuPDF: el texto que tocan se quita, los píxeles de las
//!    imágenes que cubren quedan en blanco y los trazos que quedan cubiertos del todo se quitan.
//! 2. Los bloques editados se quitan con otra redacción, **solo de texto** (imágenes y trazos intactos), por franjas
//!    finas a media altura de cada línea: MuPDF quita una letra si su caja (del descendente al ascendente, achicada
//!    un 10 %) toca la franja, y la franja no alcanza las letras de las líneas de al lado ni las de otra columna.
//! 3. Un flujo de contenido nuevo al final (el original queda entre `q` y `Q`) dibuja las tapas, los bloques
//!    reescritos y los cuadros nuevos. Se dibuja en coordenadas de vista con la inversa de `ctm` de la página: el
//!    texto sale derecho como se ve, aunque la página esté girada.
//! 4. Las marcas se crean como anotaciones estándar con su apariencia (ver `marcas.rs`).
//!
//! Un PDF con firmas digitales (o certificado) solo admite marcas, en un guardado incremental: los bytes firmados
//! quedan intactos. Las restricciones del autor se respetan: sin permiso de modificar no se toca el contenido; sin
//! permiso de anotar no hay marcas.
//!
//! Un bloque se escribe con su letra original si la página la trae con todos los caracteres del texto nuevo (ver
//! `fuente_original.rs`); si no, con la incluida más parecida (y se cuenta en `sustituidas`).

use super::{leer, marcas};
use crate::componer::escribir_atomico;
use crate::doc::{campos_de_firma, docmdp, permisos};
use crate::engine::Estado;
use crate::estampar::{agregar_contenido, agregar_recurso, recursos_propios};
use crate::fuente_original::{self, Codificador};
use crate::fuentes;
use crate::geometria::{num, Mat};
use crate::maquetar::{self, Linea};
use crate::{
    Alineacion, BloqueEditado, BloqueTexto, DocId, Ediciones, EngineError, EstiloTexto, Familia, ModoFirma, RectPt, ResultadoEdicion,
    Tapa, TextoNuevo,
};
use mupdf::pdf::{PdfDocument, PdfObject, PdfRedactImageMethod, PdfRedactLineArtMethod, PdfRedactOptions, PdfRedactTextMethod, PdfWriteOptions};
use mupdf::{Font, Point, Quad, SimpleFontEncoding};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

/// Primera línea base de un cuadro nuevo: a `ASCENSO × tamaño` del borde de arriba de su rectángulo.
const ASCENSO: f32 = 0.8;
/// Interlineado (distancia entre líneas base) si el estilo no lo trae, en veces el tamaño.
const INTERLINEADO: f32 = 1.2;
/// Diferencia admitida (pt) entre el rectángulo de un bloque al leerlo y al guardar.
const TOLERANCIA_BLOQUE: f32 = 0.5;
/// Holgura (pt) del ancho de un bloque al volver a cortar su texto (sin cambios, corta igual que el original).
const HOLGURA_CORTE: f32 = 1.0;
/// Ancho del espacio (milésimas de em) con una letra original que no lo tiene.
const ESPACIO_SIN_LETRA: f32 = 250.0;
/// Franja que quita una línea editada: desde `base − FRANJA.0 × tamaño` hasta `base − FRANJA.1 × tamaño`.
const FRANJA: (f32, f32) = (0.55, 0.2);
/// Lo que se achica la franja en cada punta (pt): no toca la primera letra de un vecino pegado.
const FRANJA_PUNTA: f32 = 0.1;
/// Prefijo de los nombres de las letras agregadas a los recursos de la página.
const PREFIJO_LETRA: &str = "NcsTexto";

pub(crate) fn editar(estado: &mut Estado, id: DocId, ed: &Ediciones, destino: &Path) -> Result<ResultadoEdicion, EngineError> {
    if !ed.toca_contenido() && ed.marcas.is_empty() {
        return Err(EngineError::SinPaginas);
    }
    let doc = estado.doc(id)?;
    if doc.locked {
        return Err(EngineError::Locked);
    }
    let count = doc.info()?.page_count;
    let paginas_pedidas = ed
        .textos
        .iter()
        .map(|t| t.pagina)
        .chain(ed.bloques.iter().map(|b| b.pagina))
        .chain(ed.tapas.iter().map(|t| t.pagina))
        .chain(ed.marcas.iter().map(|m| m.pagina()));
    for p in paginas_pedidas {
        if p >= count {
            return Err(EngineError::PageOutOfRange { page: p, count });
        }
    }

    // Una copia privada: el documento abierto no cambia.
    let mut pdf = PdfDocument::from_bytes(&doc.bytes).map_err(|e| EngineError::Corrupt(e.to_string()))?;
    if let Some(c) = &doc.contrasena {
        pdf.authenticate(c)?;
    }
    let (_, firmas_digitales) = campos_de_firma(&pdf);
    let certificacion = docmdp(&pdf);
    let firmado = firmas_digitales || certificacion.is_some();
    let contenido = ed.toca_contenido();
    if contenido && firmado {
        return Err(EngineError::Firmado);
    }
    // Certificado sin anotaciones permitidas (DocMDP P=1 o P=2): una marca rompería la certificación.
    if !ed.marcas.is_empty() && matches!(certificacion, Some(1 | 2)) {
        return Err(EngineError::Certificado);
    }
    let (permite_editar, permite_anotar) = permisos(&pdf);
    if (contenido && !permite_editar) || (!ed.marcas.is_empty() && !permite_anotar) {
        return Err(EngineError::Restringido);
    }

    // Los bloques se leen antes de tocar nada (las redacciones cambian el texto de la página).
    let mut leidos: BTreeMap<u32, Vec<(BloqueTexto, String)>> = BTreeMap::new();
    for p in ed.bloques.iter().map(|b| b.pagina).collect::<BTreeSet<_>>() {
        leidos.insert(p, leer(&pdf, p)?);
    }
    let mut editados: Vec<Editado> = Vec::with_capacity(ed.bloques.len());
    for be in &ed.bloques {
        let (b, nombre) = leidos[&be.pagina]
            .iter()
            .find(|(b, _)| b.indice == be.indice && mismo_rect(&b.rect, &be.rect))
            .ok_or(EngineError::BloqueCambio)?;
        editados.push(Editado { pedido: be, leido: b.clone(), letra_mupdf: nombre.clone() });
    }

    let modo = if firmado { ModoFirma::Incremental } else { ModoFirma::Contenido };
    let mut res = ResultadoEdicion { modo, sustituidas: 0, sin_letra: false };
    let mut letras = LetrasAgregadas::new();
    let paginas: BTreeSet<u32> =
        ed.textos.iter().map(|t| t.pagina).chain(ed.bloques.iter().map(|b| b.pagina)).chain(ed.tapas.iter().map(|t| t.pagina)).collect();
    for p in paginas {
        let tapas: Vec<&Tapa> = ed.tapas.iter().filter(|t| t.pagina == p).collect();
        let bloques: Vec<&Editado> = editados.iter().filter(|e| e.pedido.pagina == p).collect();
        let textos: Vec<&TextoNuevo> = ed.textos.iter().filter(|t| t.pagina == p).collect();
        escribir_pagina(&mut pdf, p, &tapas, &bloques, &textos, &mut letras, &mut res)?;
    }
    marcas::agregar(&pdf, &ed.marcas)?;

    let mut opciones = PdfWriteOptions::default();
    match modo {
        ModoFirma::Contenido => {
            // Los derechos extendidos de Reader (/Perms /UR3) dejan de valer con cualquier cambio y Adobe Reader
            // mostraría un error: se quitan (como al firmar en el contenido).
            pdf.catalog()?.dict_delete("Perms")?;
            // Sin los objetos que quedaron sin usar: el contenido viejo (lo borrado) no queda en el archivo.
            opciones.set_garbage_level(1);
            // Lo nuevo (letras incluidas, contenido rehecho, imágenes tapadas) se escribe sin filtro: comprimido.
            opciones.set_compress(true).set_compress_fonts(true).set_compress_images(true);
        }
        ModoFirma::Incremental => {
            if !pdf.can_be_saved_incrementally() {
                return Err(EngineError::Corrupt("el PDF está dañado y no admite un guardado incremental".into()));
            }
            opciones.set_incremental(true);
        }
    }
    let mut bytes = Vec::new();
    pdf.write_to_with_options(&mut bytes, opciones)?;
    escribir_atomico(destino, &bytes)?;
    Ok(res)
}

/// Un bloque pedido con lo que se leyó de él en la página.
struct Editado<'a> {
    pedido: &'a BloqueEditado,
    leido: BloqueTexto,
    /// Nombre que MuPDF da a su letra dominante.
    letra_mupdf: String,
}

fn mismo_rect(a: &RectPt, b: &RectPt) -> bool {
    [(a.x0, b.x0), (a.y0, b.y0), (a.x1, b.x1), (a.y1, b.y1)].iter().all(|(x, y)| (x - y).abs() <= TOLERANCIA_BLOQUE)
}

/// Con qué letra se escribe un texto.
enum Letra {
    /// La del PDF (su objeto, tal cual) con su codificación.
    Original { objeto: PdfObject, cod: Codificador },
    /// Una base 14 o una Noto, en WinAnsi, con su clave (familia, negrita, cursiva).
    Incluida(Font, ClaveLetra),
}

/// Familia, negrita y cursiva de una letra incluida.
type ClaveLetra = (Familia, bool, bool);

/// Las letras incluidas ya agregadas al documento en esta edición: cada una se agrega (y la Noto se incrusta) una
/// sola vez.
type LetrasAgregadas = HashMap<ClaveLetra, PdfObject>;

/// Un texto listo para dibujar: letra, estilo y dónde va.
struct Escrito {
    letra: Letra,
    texto: String,
    tamano: f32,
    color: [u8; 3],
    alineacion: Alineacion,
    interlineado: f32,
    /// Borde izquierdo, ancho para alinear, ancho para cortar y primera línea base (vista).
    x0: f32,
    ancho: f32,
    corte: f32,
    base: f32,
}

/// Tamaño utilizable (finito, entre 1 y 1000 pt).
fn tamano(e: &EstiloTexto) -> f32 {
    if e.tamano.is_finite() { e.tamano.clamp(1.0, 1000.0) } else { 12.0 }
}

fn interlineado(e: &EstiloTexto, tam: f32) -> f32 {
    match e.interlineado {
        Some(v) if v.is_finite() && v > 0.0 => v.min(10_000.0),
        _ => tam * INTERLINEADO,
    }
}

/// El texto sin tabuladores ni retornos de carro sueltos.
fn limpiar(t: &str) -> String {
    t.replace("\r\n", "\n").replace('\r', "\n").replace('\t', " ")
}

/// La letra incluida del estilo (`Original` en un cuadro nuevo: Helvetica).
fn incluida(familia: Familia, e: &EstiloTexto) -> Result<Letra, EngineError> {
    let familia = if familia == Familia::Original { Familia::Helvetica } else { familia };
    Ok(Letra::Incluida(fuentes::letra(familia, e.negrita, e.cursiva)?, (familia, e.negrita, e.cursiva)))
}

fn escrito_nuevo(t: &TextoNuevo) -> Result<Escrito, EngineError> {
    let tam = tamano(&t.estilo);
    let (x0, x1) = (t.rect.x0.min(t.rect.x1), t.rect.x0.max(t.rect.x1));
    let ancho = if (x1 - x0).is_finite() { x1 - x0 } else { 0.0 };
    Ok(Escrito {
        letra: incluida(t.estilo.familia, &t.estilo)?,
        texto: limpiar(&t.texto),
        tamano: tam,
        color: t.estilo.color,
        alineacion: t.estilo.alineacion,
        interlineado: interlineado(&t.estilo, tam),
        x0,
        ancho,
        corte: ancho,
        base: t.rect.y0.min(t.rect.y1) + ASCENSO * tam,
    })
}

/// El texto de un bloque editado, con la letra original si sirve. `pagina` es el objeto de la página antes de
/// redactar (la redacción rehace los recursos y podría dejar afuera la letra si ya nadie la usa).
fn escrito_bloque(pagina: &PdfObject, e: &Editado, res: &mut ResultadoEdicion) -> Result<Escrito, EngineError> {
    let (b, estilo) = (&e.leido, &e.pedido.estilo);
    let texto = limpiar(&e.pedido.texto);
    let letra = if estilo.familia == Familia::Original {
        let original = fuente_original::buscar(pagina, &e.letra_mupdf).and_then(|f| {
            let cod = Codificador::desde_objeto(&f.objeto)?;
            texto.chars().filter(|c| *c != '\n').all(|c| cod.tiene(c)).then_some(Letra::Original { objeto: f.objeto, cod })
        });
        match original {
            Some(l) => l,
            None => {
                res.sustituidas += 1;
                incluida(b.familia, estilo)?
            }
        }
    } else {
        incluida(estilo.familia, estilo)?
    };
    let tam = tamano(estilo);
    let ancho = b.rect.x1 - b.rect.x0;
    Ok(Escrito {
        letra,
        texto,
        tamano: tam,
        color: estilo.color,
        alineacion: estilo.alineacion,
        interlineado: interlineado(estilo, tam),
        x0: b.rect.x0,
        ancho,
        corte: ancho + HOLGURA_CORTE,
        base: b.lineas.first().map(|l| l.base).unwrap_or(b.rect.y1),
    })
}

/// Cuadrilátero (vista) de un rectángulo.
fn quad(x0: f32, y0: f32, x1: f32, y1: f32) -> Quad {
    let (x0, x1) = (x0.min(x1), x0.max(x1));
    let (y0, y1) = (y0.min(y1), y0.max(y1));
    Quad { ul: Point { x: x0, y: y0 }, ur: Point { x: x1, y: y0 }, ll: Point { x: x0, y: y1 }, lr: Point { x: x1, y: y1 } }
}

fn valido(q: &Quad) -> bool {
    [q.ul.x, q.ul.y, q.lr.x, q.lr.y].iter().all(|v| v.is_finite()) && q.lr.x > q.ul.x && q.lr.y > q.ul.y
}

/// Franjas (vista) que quitan las letras de las líneas de un bloque.
fn franjas(b: &BloqueTexto) -> Vec<Quad> {
    b.lineas
        .iter()
        .map(|l| {
            quad(l.rect.x0 + FRANJA_PUNTA, l.base - FRANJA.0 * b.tamano, l.rect.x1 - FRANJA_PUNTA, l.base - FRANJA.1 * b.tamano)
        })
        .filter(valido)
        .collect()
}

/// Tope de niveles al subir por los padres de un campo de formulario.
const MAX_NIVELES_CAMPO: u32 = 32;

/// `/Rect` de una anotación (espacio PDF).
fn rect_de(a: &PdfObject) -> Option<RectPt> {
    let r = a.get_dict("Rect").ok()??;
    let v: Vec<f32> = (0..4).map(|i| r.get_array(i).ok().flatten().and_then(|x| x.as_float().ok())).collect::<Option<_>>()?;
    Some(RectPt { x0: v[0].min(v[2]), y0: v[1].min(v[3]), x1: v[0].max(v[2]), y1: v[1].max(v[3]) })
}

fn subtipo(a: &PdfObject) -> Vec<u8> {
    a.get_dict("Subtype").ok().flatten().and_then(|s| s.as_name().ok()).unwrap_or_default()
}

/// Número de objeto de una referencia indirecta (0 si no lo es).
fn numero(o: &PdfObject) -> i32 {
    if o.is_indirect().unwrap_or(false) { o.as_indirect().unwrap_or(0) } else { 0 }
}

/// Quita de `arreglo` las referencias al objeto `num`. Devuelve cuántas quedan.
fn quitar_de(arreglo: &mut PdfObject, num: i32) -> Result<usize, EngineError> {
    for i in (0..arreglo.len()? as i32).rev() {
        if arreglo.get_array(i)?.is_some_and(|x| numero(&x) == num) {
            arreglo.array_delete(i)?;
        }
    }
    Ok(arreglo.len()?)
}

/// Quita un campo (o el widget de un campo) del formulario: de los `/Kids` de su padre, o de `/Fields` si no tiene;
/// un padre que queda sin hijos se quita también. Y del orden de cálculo (`/CO`).
fn quitar_campo(pdf: &PdfDocument, campo: &PdfObject, nivel: u32) -> Result<(), EngineError> {
    let num = numero(campo);
    if num == 0 || nivel > MAX_NIVELES_CAMPO {
        return Ok(());
    }
    let formulario = pdf.catalog()?.get_dict("AcroForm")?;
    if let Some(mut co) = formulario.as_ref().map(|f| f.get_dict("CO")).transpose()?.flatten() {
        quitar_de(&mut co, num)?;
    }
    match campo.get_dict("Parent")? {
        Some(padre) => {
            if let Some(mut kids) = padre.get_dict("Kids")?
                && quitar_de(&mut kids, num)? == 0
            {
                quitar_campo(pdf, &padre, nivel + 1)?;
            }
        }
        None => {
            if let Some(mut campos) = formulario.map(|f| f.get_dict("Fields")).transpose()?.flatten() {
                quitar_de(&mut campos, num)?;
            }
        }
    }
    Ok(())
}

/// Claves de una anotación quitada que se conservan al vaciarla (no guardan nada de lo que mostraba).
const CLAVES_VACIADA: [&[u8]; 2] = [b"Type", b"Subtype"];

/// Vacía una anotación quitada: deja solo `/Type` y `/Subtype`. Si algo más la sigue nombrando (el árbol de
/// estructura de un PDF etiquetado con `/OBJR`, una respuesta en otra página), su texto, valor, vínculo o apariencia
/// no quedan en el archivo.
fn vaciar(a: &PdfObject) -> Result<(), EngineError> {
    let mut a = a.try_clone()?;
    if !a.is_dict()? {
        return Ok(());
    }
    let mut claves: Vec<Vec<u8>> = Vec::new();
    for i in 0..a.dict_len()? as i32 {
        if let Some(k) = a.get_dict_key(i)?.and_then(|k| k.as_name().ok()) {
            claves.push(k);
        }
    }
    for k in claves.iter().filter(|k| !CLAVES_VACIADA.contains(&k.as_slice())) {
        a.dict_delete(String::from_utf8_lossy(k).as_ref())?;
    }
    Ok(())
}

/// Número de objeto de la anotación a la que apunta la clave `clave` de `a` (0 si no hay).
fn apunta(a: &PdfObject, clave: &str) -> i32 {
    a.get_dict(clave).ok().flatten().map(|x| numero(&x)).unwrap_or(0)
}

/// Quita de la página `p` las anotaciones cuyo `/Rect` toca alguna de las `zonas` (vista), con las respuestas a
/// ellas (`/IRT`, aunque estén fuera de la tapa) y sus ventanas emergentes (`/Popup`), y las vacía (ver `vaciar`).
/// Un campo de formulario tapado sale también del formulario: tapar es borrar de verdad. Las entradas ilegibles de
/// `/Annots` (nulas o que apuntan a un objeto que no existe) se saltan.
fn borrar_anotaciones(pdf: &PdfDocument, p: u32, zonas: &[Quad]) -> Result<(), EngineError> {
    let ctm = Mat::from(pdf.load_pdf_page(p as i32)?.ctm()?);
    let pagina = pdf.find_page(p as i32)?;
    let Some(mut annots) = pagina.get_dict("Annots")? else { return Ok(()) };
    if !annots.is_array()? {
        return Ok(());
    }
    let toca = |a: &PdfObject| {
        rect_de(a).map(|r| ctm.rect(&r)).is_some_and(|v| {
            zonas.iter().any(|q| v.x0 < q.lr.x && v.x1 > q.ul.x && v.y0 < q.lr.y && v.y1 > q.ul.y)
        })
    };
    let n = annots.len()? as i32;
    // (posición en /Annots, anotación); solo las legibles.
    let todas: Vec<(i32, PdfObject)> = (0..n)
        .filter_map(|i| annots.get_array(i).ok().flatten().map(|a| (i, a)))
        .filter(|(_, a)| a.is_dict().unwrap_or(false))
        .collect();
    let mut quitar: Vec<bool> = todas.iter().map(|(_, a)| toca(a)).collect();
    // Las respuestas (y las respuestas a las respuestas) a las que se quitan.
    loop {
        let quitadas: BTreeSet<i32> = todas.iter().zip(&quitar).filter(|(_, q)| **q).map(|((_, a), _)| numero(a)).filter(|n| *n != 0).collect();
        let mut nuevas = false;
        for ((_, a), q) in todas.iter().zip(quitar.iter_mut()) {
            if !*q && quitadas.contains(&apunta(a, "IRT")) {
                *q = true;
                nuevas = true;
            }
        }
        if !nuevas {
            break;
        }
    }
    // Las ventanas emergentes de las que se quitan, y las que cuelgan de ellas.
    let quitadas: BTreeSet<i32> = todas.iter().zip(&quitar).filter(|(_, q)| **q).map(|((_, a), _)| numero(a)).filter(|n| *n != 0).collect();
    let emergentes: BTreeSet<i32> =
        todas.iter().zip(&quitar).filter(|(_, q)| **q).map(|((_, a), _)| apunta(a, "Popup")).filter(|n| *n != 0).collect();
    for ((_, a), q) in todas.iter().zip(quitar.iter_mut()) {
        if emergentes.contains(&numero(a)) || (subtipo(a) == b"Popup" && quitadas.contains(&apunta(a, "Parent"))) {
            *q = true;
        }
    }
    for ((i, _), q) in todas.iter().zip(&quitar).rev() {
        if *q {
            annots.array_delete(*i)?;
        }
    }
    for ((_, a), q) in todas.iter().zip(&quitar) {
        if *q && subtipo(a) == b"Widget" {
            quitar_campo(pdf, a, 0)?;
        }
    }
    // Una ventana emergente que no está en /Annots (se puede) también se vacía.
    for ((_, a), q) in todas.iter().zip(&quitar) {
        if *q {
            if let Some(e) = a.get_dict("Popup")? {
                vaciar(&e)?;
            }
            vaciar(a)?;
        }
    }
    Ok(())
}

/// Aplica una redacción de MuPDF con `opciones` en las zonas `zonas` (vista) de la página `p`. Solo esa
/// anotación de redacción: otras que el PDF ya tuviera sin aplicar no se tocan.
fn redactar(pdf: &PdfDocument, p: u32, zonas: Vec<Quad>, opciones: PdfRedactOptions) -> Result<(), EngineError> {
    if zonas.is_empty() {
        return Ok(());
    }
    let mut pagina = pdf.load_pdf_page(p as i32)?;
    let anot = pagina.add_redact_annotation(zonas)?;
    anot.apply_redaction_with_options(opciones)?;
    Ok(())
}

fn escribir_pagina(
    pdf: &mut PdfDocument,
    p: u32,
    tapas: &[&Tapa],
    bloques: &[&Editado],
    textos: &[&TextoNuevo],
    letras: &mut LetrasAgregadas,
    res: &mut ResultadoEdicion,
) -> Result<(), EngineError> {
    let pagina = pdf.find_page(p as i32)?;
    let mut escritos = Vec::with_capacity(bloques.len() + textos.len());
    for b in bloques {
        escritos.push(escrito_bloque(&pagina, b, res)?);
    }
    for t in textos {
        escritos.push(escrito_nuevo(t)?);
    }

    // La miniatura de la página y los datos privados de la aplicación que la creó (`/PieceInfo`) mostrarían lo
    // tapado o el texto viejo.
    let mut hoja = pdf.find_page(p as i32)?;
    hoja.dict_delete("Thumb")?;
    hoja.dict_delete("PieceInfo")?;
    // 1. Tapas que borran: texto, píxeles de imágenes y trazos cubiertos; también las anotaciones que tocan (la
    //    redacción de MuPDF solo quita vínculos y FreeText; un campo o una nota seguirían encima, con su texto).
    let borrar: Vec<Quad> = tapas.iter().filter(|t| t.borrar).map(|t| quad(t.rect.x0, t.rect.y0, t.rect.x1, t.rect.y1)).filter(valido).collect();
    if !borrar.is_empty() {
        borrar_anotaciones(pdf, p, &borrar)?;
    }
    let todo = PdfRedactOptions {
        black_boxes: false,
        image_method: PdfRedactImageMethod::Pixels,
        line_art: PdfRedactLineArtMethod::RemoveIfCovered,
        text: PdfRedactTextMethod::Remove,
    };
    let redacta = !borrar.is_empty() || !bloques.is_empty();
    redactar(pdf, p, borrar, todo)?;
    // 2. Bloques editados: solo el texto, por franjas.
    let solo_texto = PdfRedactOptions {
        black_boxes: false,
        image_method: PdfRedactImageMethod::None,
        line_art: PdfRedactLineArtMethod::None,
        text: PdfRedactTextMethod::Remove,
    };
    // La redacción también quita los vínculos y los FreeText que tocan las franjas: se vuelven a poner (siguen
    // sobre el texto nuevo).
    let franjas: Vec<Quad> = bloques.iter().flat_map(|b| franjas(&b.leido)).collect();
    if !franjas.is_empty() {
        let antes = match pdf.find_page(p as i32)?.get_dict("Annots")? {
            Some(a) if a.is_array()? => {
                let mut copia = pdf.new_array()?;
                for i in 0..a.len()? as i32 {
                    if let Some(x) = a.get_array(i)? {
                        copia.array_push(x)?;
                    }
                }
                Some(copia)
            }
            _ => None,
        };
        redactar(pdf, p, franjas, solo_texto)?;
        let mut pagina = pdf.find_page(p as i32)?;
        match antes {
            Some(a) => pagina.dict_put("Annots", a)?,
            None => pagina.dict_delete("Annots")?,
        }
    }

    // El texto alternativo de un PDF etiquetado repetiría lo tapado o el texto viejo.
    if redacta {
        super::etiquetas::limpiar_pagina(pdf, p)?;
    }

    // 3. El flujo nuevo, en coordenadas de vista.
    let inv = Mat::from(pdf.load_pdf_page(p as i32)?.ctm()?).inv().ok_or_else(|| EngineError::Corrupt("página sin tamaño".into()))?;
    let mut pagina = pdf.find_page(p as i32)?;
    let mut recursos = recursos_propios(pdf, &pagina)?;
    let mut ops = format!("q {} cm\n", inv.pdf());
    for t in tapas {
        let q = quad(t.rect.x0, t.rect.y0, t.rect.x1, t.rect.y1);
        if valido(&q) {
            ops.push_str(&format!(
                "{} rg {} {} {} {} re f\n",
                color(t.color),
                num(q.ul.x),
                num(q.ul.y),
                num(q.lr.x - q.ul.x),
                num(q.lr.y - q.ul.y)
            ));
        }
    }
    for e in &escritos {
        let objeto = match &e.letra {
            Letra::Original { objeto, .. } => objeto.try_clone()?,
            Letra::Incluida(f, clave) => match letras.get(clave) {
                Some(o) => o.try_clone()?,
                None => {
                    let o = pdf.add_simple_font(f, SimpleFontEncoding::Latin)?;
                    letras.insert(*clave, o.try_clone()?);
                    o
                }
            },
        };
        let nombre = agregar_recurso(pdf, &mut recursos, "Font", PREFIJO_LETRA, &objeto)?;
        ops.push_str(&operadores_texto(e, &nombre, &mut res.sin_letra));
    }
    ops.push_str("Q\n");
    pagina.dict_put("Resources", recursos)?;
    agregar_contenido(pdf, &mut pagina, &ops)
}

/// `r g b` (0 a 1) para `rg`.
fn color(c: [u8; 3]) -> String {
    c.iter().map(|v| num(*v as f32 / 255.0)).collect::<Vec<_>>().join(" ")
}

/// Cadena hexadecimal PDF.
fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2 + 2);
    s.push('<');
    for b in bytes {
        s.push_str(&format!("{b:02X}"));
    }
    s.push('>');
    s
}

/// Cómo medir y codificar con una letra a un tamaño.
struct Medidor<'a> {
    letra: &'a Letra,
    tam: f32,
    /// Ancho del espacio en puntos.
    espacio: f32,
    /// Código del espacio, si la letra lo tiene.
    codigo_espacio: Option<Vec<u8>>,
}

impl<'a> Medidor<'a> {
    fn nuevo(letra: &'a Letra, tam: f32) -> Medidor<'a> {
        match letra {
            Letra::Original { cod, .. } => Medidor {
                letra,
                tam,
                espacio: cod.espacio().unwrap_or(ESPACIO_SIN_LETRA) / 1000.0 * tam,
                codigo_espacio: cod.espacio().and_then(|_| cod.codigos(" ")),
            },
            Letra::Incluida(f, _) => Medidor { letra, tam, espacio: fuentes::ancho(f, " ", tam), codigo_espacio: Some(vec![b' ']) },
        }
    }

    /// Ancho en puntos (los espacios, con el ancho del espacio).
    fn ancho(&self, s: &str) -> f32 {
        let espacios = s.chars().filter(|c| *c == ' ').count() as f32 * self.espacio;
        let resto: String = s.chars().filter(|c| *c != ' ').collect();
        espacios
            + match self.letra {
                Letra::Original { cod, .. } => cod.ancho(&resto, self.tam),
                Letra::Incluida(f, _) => fuentes::ancho(f, &resto, self.tam),
            }
    }

    /// Códigos de una palabra (sin espacios). Con una incluida, lo que WinAnsi no tiene sale «?» y lo avisa.
    fn codigos(&self, palabra: &str, sin_letra: &mut bool) -> Vec<u8> {
        match self.letra {
            Letra::Original { cod, .. } => cod.codigos(palabra).unwrap_or_default(),
            Letra::Incluida(..) => {
                let (b, faltan) = fuentes::a_winansi(palabra);
                *sin_letra |= faltan;
                b
            }
        }
    }
}

/// Operadores que escriben `e` con la letra del recurso `fuente`, dentro de un `q … cm` a la vista: cada línea con
/// su matriz de texto (`1 0 0 -1 x y`: derecha como se ve) y un `TJ` con las palabras. Entre palabras va el
/// código del espacio si la letra lo tiene (así se copia bien) o un desplazamiento de su ancho; el justificado
/// suma un desplazamiento más.
fn operadores_texto(e: &Escrito, fuente: &str, sin_letra: &mut bool) -> String {
    let m = Medidor::nuevo(&e.letra, e.tamano);
    let lineas: Vec<Linea> = maquetar::lineas(&e.texto, e.corte, &|s| m.ancho(s));
    let mut ops = format!("BT /{fuente} {} Tf {} rg\n", num(e.tamano), color(e.color));
    for (i, l) in lineas.iter().enumerate() {
        if l.palabras.is_empty() {
            continue;
        }
        let (x, extra) = maquetar::posicion(l, e.x0, e.ancho, e.alineacion);
        let y = e.base + i as f32 * e.interlineado;
        // Los códigos se juntan en una sola cadena hasta que hace falta un desplazamiento.
        let mut tj: Vec<String> = Vec::new();
        let mut cadena: Vec<u8> = Vec::new();
        for (k, palabra) in l.palabras.iter().enumerate() {
            cadena.extend(m.codigos(palabra, sin_letra));
            if k + 1 == l.palabras.len() {
                break;
            }
            let mut hueco = extra;
            match &m.codigo_espacio {
                Some(c) => cadena.extend_from_slice(c),
                None => hueco += m.espacio,
            }
            if hueco != 0.0 {
                tj.push(hex(&std::mem::take(&mut cadena)));
                tj.push(num(-hueco / e.tamano * 1000.0));
            }
        }
        if !cadena.is_empty() {
            tj.push(hex(&cadena));
        }
        ops.push_str(&format!("1 0 0 -1 {} {} Tm [{}] TJ\n", num(x), num(y), tj.join(" ")));
    }
    ops.push_str("ET\n");
    ops
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escrito(texto: &str, alineacion: Alineacion) -> Escrito {
        Escrito {
            letra: Letra::Incluida(fuentes::letra(Familia::Courier, false, false).unwrap(), (Familia::Courier, false, false)),
            texto: texto.into(),
            tamano: 10.0,
            color: [255, 0, 0],
            alineacion,
            interlineado: 12.0,
            x0: 100.0,
            ancho: 60.0,
            corte: 60.0,
            base: 200.0,
        }
    }

    #[test]
    fn operadores_de_texto() {
        // Courier 10: 6 pt por carácter; «uno dos» = 42 pt, «tres» en la siguiente.
        let mut sin_letra = false;
        let ops = operadores_texto(&escrito("uno dos tres", Alineacion::Izquierda), "F", &mut sin_letra);
        assert_eq!(ops, "BT /F 10 Tf 1 0 0 rg\n1 0 0 -1 100 200 Tm [<756E6F20646F73>] TJ\n1 0 0 -1 100 212 Tm [<74726573>] TJ\nET\n");
        assert!(!sin_letra);
        // Justificado: la primera línea reparte lo que sobra (60 − 42 = 18) en su único hueco.
        let ops = operadores_texto(&escrito("uno dos tres", Alineacion::Justificada), "F", &mut sin_letra);
        assert!(ops.contains("[<756E6F20> -1800 <646F73>] TJ"), "{ops}");
        // Dos espacios seguidos: dos códigos de espacio (como se ven en la vista previa).
        let ops = operadores_texto(&escrito("uno  dos", Alineacion::Izquierda), "F", &mut sin_letra);
        assert!(ops.contains("[<756E6F2020646F73>] TJ"), "{ops}");
        // Fuera de WinAnsi: «?» y aviso.
        let ops = operadores_texto(&escrito("日", Alineacion::Izquierda), "F", &mut sin_letra);
        assert!(ops.contains("[<3F>]") && sin_letra, "{ops}");
    }

    #[test]
    fn franjas_finas_a_media_altura() {
        let b = BloqueTexto {
            pagina: 0,
            indice: 0,
            rect: RectPt { x0: 72.0, y0: 100.0, x1: 200.0, y1: 130.0 },
            lineas: vec![crate::LineaTexto { rect: RectPt { x0: 72.0, y0: 100.0, x1: 200.0, y1: 115.0 }, base: 112.0, texto: "a".into() }],
            texto: "a".into(),
            fuente: "Helvetica".into(),
            familia: Familia::Helvetica,
            negrita: false,
            cursiva: false,
            tamano: 10.0,
            color: [0, 0, 0],
            interlineado: 12.0,
            alineacion: Alineacion::Izquierda,
            disponibles: None,
            fondo: [255, 255, 255],
        };
        let f = franjas(&b);
        assert_eq!(f.len(), 1);
        assert_eq!((f[0].ul.y, f[0].lr.y), (106.5, 110.0));
        assert!((f[0].ul.x - 72.1).abs() < 1e-4 && (f[0].lr.x - 199.9).abs() < 1e-4);
    }
}
