// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Arma un PDF nuevo a partir de una receta de páginas y lo escribe de forma atómica.
//!
//! Los documentos abiertos nunca cambian: cada origen se vuelve a abrir desde sus bytes en una copia privada
//! («preparado»), donde se rehace el árbol de páginas con las usadas y se conserva lo que es de esas páginas
//! (anotaciones, campos de formulario, enlaces, índice). Lo que apunta a páginas quitadas se elimina, para
//! que la copia no lleve restos de ellas (extraer no debe filtrar el resto del documento).
//!
//! - Un solo origen sin páginas repetidas: la copia es el preparado (conserva además la contraseña).
//! - Varios orígenes: cada preparado se injerta en un documento nuevo con un mapa por origen (los recursos
//!   compartidos se copian una vez) y se unen formularios e índices.

use crate::doc::Doc;
use crate::engine::Estado;
use crate::{DocId, EngineError, PaginaRef};
use mupdf::pdf::{Encryption, PdfDocument, PdfGraftMap, PdfObject, PdfWriteOptions};
use mupdf::document::Location;
use mupdf::Outline;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Atributos de página que se heredan del árbol de páginas (PDF 1.7 §7.7.3.4).
const HEREDABLES: &[&str] = &["Resources", "MediaBox", "CropBox", "Rotate"];

pub(crate) fn componer(estado: &mut Estado, paginas: &[PaginaRef], destino: &Path) -> Result<(), EngineError> {
    if paginas.is_empty() {
        return Err(EngineError::SinPaginas);
    }
    // Validar todo antes de crear nada.
    for p in paginas {
        let doc = estado.doc(p.doc)?;
        if doc.locked {
            return Err(EngineError::Locked);
        }
        let count = doc.info()?.page_count;
        if p.page >= count {
            return Err(EngineError::PageOutOfRange { page: p.page, count });
        }
    }
    // Orígenes en orden de primera aparición y, de cada uno, su secuencia de páginas (puede repetir).
    let mut orden: Vec<DocId> = Vec::new();
    let mut secuencias: HashMap<DocId, Vec<u32>> = HashMap::new();
    for p in paginas {
        secuencias
            .entry(p.doc)
            .or_insert_with(|| {
                orden.push(p.doc);
                Vec::new()
            })
            .push(p.page);
    }
    let bytes = if orden.len() == 1 {
        let mut prep = preparar(estado.doc(orden[0])?, &secuencias[&orden[0]], true)?;
        for (k, p) in paginas.iter().enumerate() {
            rotar(&mut prep.paginas[k], p.rotacion)?;
        }
        escribir(&prep.pdf, true)?
    } else {
        juntar(estado, paginas, &orden, &secuencias)?
    };
    escribir_atomico(destino, &bytes)
}

/// Copia privada de un origen, reducida a una secuencia de páginas (en ese orden; puede repetir).
struct Preparado {
    pdf: PdfDocument,
    /// Referencias indirectas a las páginas, en el orden nuevo (una repetida es una copia propia).
    paginas: Vec<PdfObject>,
    /// Índice con las páginas renumeradas (posición de la primera aparición).
    indice: Vec<Outline>,
}

fn preparar(doc: &Doc, secuencia: &[u32], con_indice: bool) -> Result<Preparado, EngineError> {
    let mut pdf = PdfDocument::from_bytes(&doc.bytes).map_err(|e| EngineError::Corrupt(e.to_string()))?;
    if let Some(c) = &doc.contrasena {
        pdf.authenticate(c)?;
    }
    let hojas = hojas_del_arbol(&pdf)?;
    let mut paginas = Vec::with_capacity(secuencia.len());
    // Objetos de página conservados (la primera aparición de cada uno) y copias de las repetidas.
    let mut conservadas: HashSet<i32> = HashSet::new();
    let mut copias: HashSet<i32> = HashSet::new();
    let mut posicion: HashMap<u32, u32> = HashMap::new();
    for (k, &u) in secuencia.iter().enumerate() {
        let (hoja, heredado) =
            hojas.get(u as usize).ok_or(EngineError::PageOutOfRange { page: u, count: hojas.len() as u32 })?;
        let mut pagina = if hoja.is_indirect()? { hoja.try_clone()? } else { pdf.add_object(hoja)? };
        // Lo heredado pasa a la página: el árbol nuevo no tiene nodos intermedios.
        for (clave, valor) in heredado {
            if pagina.get_dict(*clave)?.is_none() {
                pagina.dict_put(*clave, valor.try_clone()?)?;
            }
        }
        // Una página que ya está (repetida, o el mismo objeto usado dos veces por el original) va como copia
        // propia: así se puede rotar aparte y no queda dos veces el mismo objeto en el árbol.
        if !conservadas.insert(pagina.as_indirect()?) {
            pagina = copia_de_pagina(&mut pdf, &pagina)?;
            copias.insert(pagina.as_indirect()?);
        }
        posicion.entry(u).or_insert(k as u32);
        paginas.push(pagina);
    }
    let quitadas = hojas.iter().filter_map(|(h, _)| h.as_indirect().ok()).any(|n| !conservadas.contains(&n));

    let mut catalogo = pdf.catalog()?;
    let destinos = destinos_con_nombre(&catalogo)?;

    // Anotaciones de cada página: /P a su página; los enlaces internos pasan a destino explícito; los que
    // apuntan a páginas quitadas se eliminan (en otras anotaciones, como botones, solo se quita la acción).
    let mut anotaciones: HashSet<i32> = HashSet::new();
    let mut por_pagina: Vec<Vec<PdfObject>> = Vec::with_capacity(paginas.len());
    for pagina in &mut paginas {
        pagina.dict_delete("B")?; // cuentas de artículos (/Threads), que se quitan
        let mut lista_nueva = Vec::new();
        if let Some(lista) = pagina.get_dict("Annots")? {
            for i in 0..lista.len()? as i32 {
                let Some(mut anot) = lista.get_array(i)? else { continue };
                if !anotacion_valida(&mut anot, &destinos, &conservadas)? {
                    continue;
                }
                anot.dict_put("P", pagina.try_clone()?)?;
                if anot.is_indirect()? {
                    anotaciones.insert(anot.as_indirect()?);
                }
                lista_nueva.push(anot);
            }
        }
        por_pagina.push(lista_nueva);
    }
    for (pagina, lista) in paginas.iter_mut().zip(por_pagina) {
        if lista.is_empty() {
            pagina.dict_delete("Annots")?;
            continue;
        }
        let mut arr = pdf.new_array()?;
        for mut a in lista {
            // Respuestas y ventanas emergentes de anotaciones que no quedaron.
            for clave in ["IRT", "Popup", "Parent"] {
                if let Some(o) = a.get_dict(clave)? {
                    let es_anot = clave != "Parent" || o.get_dict("Subtype")?.is_some();
                    if es_anot && o.is_indirect()? && !anotaciones.contains(&o.as_indirect()?) {
                        a.dict_delete(clave)?;
                    }
                }
            }
            arr.array_push(a)?;
        }
        pagina.dict_put("Annots", arr)?;
    }

    podar_formulario(&pdf, &mut catalogo, &anotaciones)?;

    // Acción de apertura: se conserva si apunta a una página que queda.
    if let Some(mut accion) = catalogo.get_dict("OpenAction")? {
        let conservar = if accion.is_array()? {
            match resolver(&accion, &destinos)? {
                Some(d) if apunta_a(&d, &conservadas)? => {
                    catalogo.dict_put("OpenAction", d)?;
                    true
                }
                _ => false,
            }
        } else {
            accion_valida(&mut accion, &destinos, &conservadas)?
        };
        if !conservar {
            catalogo.dict_delete("OpenAction")?;
        }
    }

    // Lo que referencia páginas o el documento entero y no se puede rehacer con seguridad.
    if let Some(mut nombres) = catalogo.get_dict("Names")? {
        nombres.dict_delete("Dests")?;
        nombres.dict_delete("Pages")?;
        nombres.dict_delete("Templates")?;
        if quitadas {
            // Un extracto no lleva los adjuntos del documento entero.
            nombres.dict_delete("EmbeddedFiles")?;
        }
    }
    if quitadas {
        catalogo.dict_delete("AF")?;
    }
    // /Perms: firmas de habilitación de Reader (UR3) y DocMDP; en una copia cambiada, Adobe Reader da error.
    for clave in ["Dests", "StructTreeRoot", "MarkInfo", "PageLabels", "Threads", "Perms"] {
        catalogo.dict_delete(clave)?;
    }

    // Índice: el del documento abierto (mismo archivo, sin tocar), renumerado.
    let indice = renumerar(&doc.pdf.outlines().unwrap_or_default(), &|vieja| posicion.get(&vieja).copied());

    // Árbol de páginas nuevo: una sola raíz con las páginas en orden.
    let mut raiz = catalogo.get_dict("Pages")?.ok_or_else(|| EngineError::Corrupt("sin árbol de páginas".into()))?;
    let mut kids = pdf.new_array()?;
    for pagina in &mut paginas {
        pagina.dict_put("Parent", raiz.try_clone()?)?;
        kids.array_push(pagina.try_clone()?)?;
    }
    raiz.dict_put("Kids", kids)?;
    raiz.dict_put("Count", PdfObject::new_int(paginas.len() as i32)?)?;
    for clave in HEREDABLES {
        raiz.dict_delete(*clave)?;
    }
    // Defensa en profundidad: las páginas quitadas dejan de existir, así que cualquier referencia que haya
    // quedado (acciones /Next, /AA, lo que sea) apunta a nulo y no arrastra su contenido a la copia.
    for (hoja, _) in &hojas {
        if let Ok(n) = hoja.as_indirect() {
            if n > 0 && !conservadas.contains(&n) && !copias.contains(&n) {
                pdf.delete_object(n)?;
            }
        }
    }

    if con_indice {
        if indice.is_empty() {
            pdf.delete_outlines()?;
            catalogo.dict_delete("Outlines")?;
        } else {
            pdf.set_outlines(&indice)?;
        }
    }
    Ok(Preparado { pdf, paginas, indice })
}

/// Copia de una página como objeto nuevo: comparte contenido y recursos; sus anotaciones se copian (salvo
/// los campos de formulario, que no pueden estar dos veces).
fn copia_de_pagina(pdf: &mut PdfDocument, pagina: &PdfObject) -> Result<PdfObject, EngineError> {
    let mut copia = copia_superficial(pdf, pagina)?;
    if let Some(lista) = pagina.get_dict("Annots")? {
        let mut nueva = pdf.new_array()?;
        for i in 0..lista.len()? as i32 {
            let Some(a) = lista.get_array(i)? else { continue };
            if a.get_dict("Subtype")?.and_then(|s| s.as_name().ok()).as_deref() == Some(b"Widget") {
                continue;
            }
            let c = copia_superficial(pdf, &a)?;
            nueva.array_push(pdf.add_object(&c)?)?;
        }
        copia.dict_put("Annots", nueva)?;
    }
    Ok(pdf.add_object(&copia)?)
}

/// Diccionario nuevo con las mismas claves y valores (los valores indirectos se comparten).
fn copia_superficial(pdf: &PdfDocument, obj: &PdfObject) -> Result<PdfObject, EngineError> {
    let mut d = pdf.new_dict()?;
    for i in 0..obj.dict_len()? as i32 {
        if let (Some(k), Some(v)) = (obj.get_dict_key(i)?, obj.get_dict_val(i)?) {
            d.dict_put(k, v)?;
        }
    }
    Ok(d)
}
/// Hojas del árbol de páginas en orden, con lo que heredan de sus antecesores.
fn hojas_del_arbol(pdf: &PdfDocument) -> Result<Vec<(PdfObject, Vec<(&'static str, PdfObject)>)>, EngineError> {
    fn bajar(
        nodo: &PdfObject,
        heredado: &[(&'static str, PdfObject)],
        hojas: &mut Vec<(PdfObject, Vec<(&'static str, PdfObject)>)>,
        visitados: &mut HashSet<i32>,
    ) -> Result<(), EngineError> {
        let mut aqui = Vec::with_capacity(HEREDABLES.len());
        for (clave, valor) in heredado {
            aqui.push((*clave, valor.try_clone()?));
        }
        for clave in HEREDABLES {
            if let Some(v) = nodo.get_dict(*clave)? {
                aqui.retain(|(c, _)| c != clave);
                aqui.push((*clave, v));
            }
        }
        match nodo.get_dict("Kids")? {
            Some(kids) if nodo.get_dict("Type")?.and_then(|t| t.as_name().ok()).as_deref() != Some(b"Page") => {
                // Solo los nodos intermedios pueden formar ciclos; una hoja puede aparecer dos veces.
                if nodo.is_indirect()? && !visitados.insert(nodo.as_indirect()?) {
                    return Err(EngineError::Corrupt("árbol de páginas con ciclos".into()));
                }
                for i in 0..kids.len()? as i32 {
                    if let Some(k) = kids.get_array(i)? {
                        bajar(&k, &aqui, hojas, visitados)?;
                    }
                }
            }
            _ => hojas.push((nodo.try_clone()?, aqui)),
        }
        Ok(())
    }
    let raiz = pdf.catalog()?.get_dict("Pages")?.ok_or_else(|| EngineError::Corrupt("sin árbol de páginas".into()))?;
    let mut hojas = Vec::new();
    bajar(&raiz, &[], &mut hojas, &mut HashSet::new())?;
    Ok(hojas)
}

/// Destinos con nombre (árbol `/Names /Dests` y diccionario `/Dests`), por nombre en bytes.
fn destinos_con_nombre(catalogo: &PdfObject) -> Result<HashMap<Vec<u8>, PdfObject>, EngineError> {
    fn arbol(nodo: &PdfObject, mapa: &mut HashMap<Vec<u8>, PdfObject>, prof: u32) -> Result<(), EngineError> {
        if prof > 64 {
            return Ok(());
        }
        if let Some(nombres) = nodo.get_dict("Names")? {
            let n = nombres.len()? as i32;
            let mut i = 0;
            while i + 1 < n {
                if let (Some(k), Some(v)) = (nombres.get_array(i)?, nombres.get_array(i + 1)?) {
                    mapa.insert(clave_de(&k)?, v);
                }
                i += 2;
            }
        }
        if let Some(kids) = nodo.get_dict("Kids")? {
            for i in 0..kids.len()? as i32 {
                if let Some(k) = kids.get_array(i)? {
                    arbol(&k, mapa, prof + 1)?;
                }
            }
        }
        Ok(())
    }
    let mut mapa = HashMap::new();
    if let Some(d) = catalogo.get_dict("Names")?.and_then(|n| n.get_dict("Dests").ok().flatten()) {
        arbol(&d, &mut mapa, 0)?;
    }
    if let Some(d) = catalogo.get_dict("Dests")? {
        for i in 0..d.dict_len()? as i32 {
            if let (Some(k), Some(v)) = (d.get_dict_key(i)?, d.get_dict_val(i)?) {
                mapa.insert(clave_de(&k)?, v);
            }
        }
    }
    Ok(mapa)
}

fn clave_de(o: &PdfObject) -> Result<Vec<u8>, EngineError> {
    Ok(if o.is_name()? { o.as_name()? } else { o.as_bytes()?.to_vec() })
}

/// Destino explícito (`[página /Ajuste …]`) de un destino que puede ser explícito, con nombre o un diccionario `/D`.
fn resolver(dest: &PdfObject, nombres: &HashMap<Vec<u8>, PdfObject>) -> Result<Option<PdfObject>, EngineError> {
    let mut actual = dest.try_clone()?;
    for _ in 0..4 {
        if actual.is_array()? {
            return Ok(Some(actual));
        }
        if actual.is_dict()? {
            match actual.get_dict("D")? {
                Some(d) => actual = d,
                None => return Ok(None),
            }
        } else if actual.is_string()? || actual.is_name()? {
            match nombres.get(&clave_de(&actual)?) {
                Some(d) => actual = d.try_clone()?,
                None => return Ok(None),
            }
        } else {
            return Ok(None);
        }
    }
    Ok(None)
}

/// ¿El destino explícito apunta a una página conservada? (Un número de página, de otro archivo, se respeta.)
fn apunta_a(dest: &PdfObject, conservadas: &HashSet<i32>) -> Result<bool, EngineError> {
    match dest.get_array(0)? {
        Some(p) if p.is_indirect()? => Ok(conservadas.contains(&p.as_indirect()?)),
        Some(p) => Ok(p.is_int()?),
        None => Ok(false),
    }
}

/// Pasa a explícito el destino de una anotación y dice si se conserva. Un enlace (`/Link`) a una página
/// quitada se elimina; en otras anotaciones (botones) solo se quita la acción o el destino.
fn anotacion_valida(
    anot: &mut PdfObject,
    nombres: &HashMap<Vec<u8>, PdfObject>,
    conservadas: &HashSet<i32>,
) -> Result<bool, EngineError> {
    let es_enlace = anot.get_dict("Subtype")?.and_then(|s| s.as_name().ok()).as_deref() == Some(b"Link");
    let mut valida = true;
    if let Some(dest) = anot.get_dict("Dest")? {
        match resolver(&dest, nombres)? {
            Some(d) if apunta_a(&d, conservadas)? => anot.dict_put("Dest", d)?,
            _ => {
                anot.dict_delete("Dest")?;
                valida = false;
            }
        }
    }
    if let Some(mut accion) = anot.get_dict("A")? {
        if !accion_valida(&mut accion, nombres, conservadas)? {
            anot.dict_delete("A")?;
            valida = false;
        }
    }
    Ok(valida || !es_enlace)
}

/// Una acción GoTo apunta a una página que queda (su destino pasa a explícito). Otras acciones, sí.
/// `accion` es el objeto mismo (no una copia): los cambios quedan en el documento.
fn accion_valida(
    accion: &mut PdfObject,
    nombres: &HashMap<Vec<u8>, PdfObject>,
    conservadas: &HashSet<i32>,
) -> Result<bool, EngineError> {
    let es_goto = accion.get_dict("S")?.and_then(|s| s.as_name().ok()).as_deref() == Some(b"GoTo");
    if !es_goto {
        return Ok(true);
    }
    let Some(d) = accion.get_dict("D")? else { return Ok(false) };
    match resolver(&d, nombres)? {
        Some(d) if apunta_a(&d, conservadas)? => {
            accion.dict_put("D", d)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Deja en el formulario solo los campos cuyos widgets siguen en alguna página conservada.
fn podar_formulario(pdf: &PdfDocument, catalogo: &mut PdfObject, anotaciones: &HashSet<i32>) -> Result<(), EngineError> {
    fn podar(
        pdf: &PdfDocument,
        campo: &mut PdfObject,
        anotaciones: &HashSet<i32>,
        vivos: &mut HashSet<i32>,
        prof: u32,
    ) -> Result<bool, EngineError> {
        if prof > 32 {
            return Ok(false);
        }
        let vive = match campo.get_dict("Kids")? {
            Some(kids) => {
                let mut nuevos = pdf.new_array()?;
                for i in 0..kids.len()? as i32 {
                    if let Some(mut k) = kids.get_array(i)? {
                        if podar(pdf, &mut k, anotaciones, vivos, prof + 1)? {
                            nuevos.array_push(k)?;
                        }
                    }
                }
                let alguno = nuevos.len()? > 0;
                campo.dict_put("Kids", nuevos)?;
                alguno
            }
            None => campo.is_indirect()? && anotaciones.contains(&campo.as_indirect()?),
        };
        if vive && campo.is_indirect()? {
            vivos.insert(campo.as_indirect()?);
        }
        Ok(vive)
    }
    let Some(mut form) = catalogo.get_dict("AcroForm")? else { return Ok(()) };
    // XFA: su plantilla y sus datos describen el documento entero (incluidos los valores de campos de
    // páginas quitadas); la copia queda como formulario AcroForm, que es lo que se conserva.
    form.dict_delete("XFA")?;
    form.dict_delete("NeedsRendering")?;
    let Some(campos) = form.get_dict("Fields")? else { return Ok(()) };
    let mut vivos = HashSet::new();
    let mut nuevos = pdf.new_array()?;
    for i in 0..campos.len()? as i32 {
        if let Some(mut c) = campos.get_array(i)? {
            if podar(pdf, &mut c, anotaciones, &mut vivos, 0)? {
                nuevos.array_push(c)?;
            }
        }
    }
    if nuevos.len()? == 0 {
        catalogo.dict_delete("AcroForm")?;
        return Ok(());
    }
    form.dict_put("Fields", nuevos)?;
    if let Some(orden) = form.get_dict("CO")? {
        let mut co = pdf.new_array()?;
        for i in 0..orden.len()? as i32 {
            if let Some(c) = orden.get_array(i)? {
                if c.is_indirect()? && vivos.contains(&c.as_indirect()?) {
                    co.array_push(c)?;
                }
            }
        }
        form.dict_put("CO", co)?;
    }
    Ok(())
}

/// Índice con las páginas renumeradas; lo que apunta a páginas quitadas se va (sus hijos suben un nivel).
fn renumerar(items: &[Outline], nueva: &dyn Fn(u32) -> Option<u32>) -> Vec<Outline> {
    let mut salida = Vec::new();
    for item in items {
        let hijos = renumerar(&item.down, nueva);
        match item.dest {
            Some(mut d) => match nueva(d.loc.page_number) {
                Some(n) => {
                    d.loc = Location { chapter: 0, page_in_chapter: n, page_number: n };
                    salida.push(Outline { title: item.title.clone(), uri: None, dest: Some(d), down: hijos });
                }
                None => salida.extend(hijos),
            },
            None if item.uri.as_deref().is_some_and(|u| !u.starts_with('#')) => {
                salida.push(Outline { title: item.title.clone(), uri: item.uri.clone(), dest: None, down: hijos });
            }
            None if !hijos.is_empty() => {
                salida.push(Outline { title: item.title.clone(), uri: None, dest: None, down: hijos });
            }
            None => {}
        }
    }
    salida
}

/// Suma `extra` grados a la rotación de la página (ya con lo heredado incorporado).
fn rotar(pagina: &mut PdfObject, extra: i32) -> Result<(), EngineError> {
    let actual = pagina.get_dict("Rotate")?.and_then(|r| r.as_int().ok()).unwrap_or(0);
    let rot = (actual + extra).rem_euclid(360) / 90 * 90;
    pagina.dict_put("Rotate", PdfObject::new_int(rot)?)?;
    Ok(())
}

/// Varios orígenes: cada preparado se injerta en un documento nuevo; se unen formularios e índices.
fn juntar(
    estado: &mut Estado,
    paginas: &[PaginaRef],
    orden: &[DocId],
    secuencias: &HashMap<DocId, Vec<u32>>,
) -> Result<Vec<u8>, EngineError> {
    let mut preparados: HashMap<DocId, Preparado> = HashMap::new();
    for id in orden {
        let mut prep = preparar(estado.doc(*id)?, &secuencias[id], false)?;
        // Desatar las páginas de su árbol y las anotaciones de su página: así el injerto no arrastra el
        // resto del documento. /P se vuelve a poner con la página nueva.
        for pagina in &mut prep.paginas {
            pagina.dict_delete("Parent")?;
            if let Some(lista) = pagina.get_dict("Annots")? {
                for i in 0..lista.len()? as i32 {
                    if let Some(mut a) = lista.get_array(i)? {
                        a.dict_delete("P")?;
                    }
                }
            }
        }
        preparados.insert(*id, prep);
    }

    let mut nuevo = PdfDocument::new();
    let mut mapas: HashMap<DocId, PdfGraftMap> = HashMap::new();
    for id in orden {
        mapas.insert(*id, nuevo.new_graft_map()?);
    }
    // Posición de salida de cada (origen, posición en su preparado).
    let mut cursor: HashMap<DocId, usize> = HashMap::new();
    let mut salida_de: HashMap<(DocId, usize), u32> = HashMap::new();
    let mut injertadas = Vec::with_capacity(paginas.len());
    for (i, p) in paginas.iter().enumerate() {
        let k = cursor.entry(p.doc).or_insert(0);
        let prep = &preparados[&p.doc];
        let pagina = mapas.get_mut(&p.doc).expect("mapa por origen").graft_object(&prep.paginas[*k])?;
        nuevo.insert_page(i as i32, &pagina)?;
        if let Some(lista) = pagina.get_dict("Annots")? {
            for j in 0..lista.len()? as i32 {
                if let Some(mut a) = lista.get_array(j)? {
                    a.dict_put("P", pagina.try_clone()?)?;
                }
            }
        }
        salida_de.insert((p.doc, *k), i as u32);
        *k += 1;
        injertadas.push(pagina);
    }

    // Formularios: los campos de cada origen (ya podados), copiados con su mismo mapa. Un campo raíz con el
    // mismo nombre que otro de un origen anterior se renombra («campo (2)»): si no, Acrobat los trataría como
    // un solo campo y mezclaría sus valores.
    let mut campos = nuevo.new_array()?;
    let mut form = nuevo.new_dict()?;
    let mut fuentes_dr = nuevo.new_dict()?;
    let mut nombres_usados: HashMap<String, u32> = HashMap::new();
    let mut necesita_apariencias = false;
    let mut sig_flags = 0;
    for id in orden {
        let prep = &preparados[id];
        let Some(origen) = prep.pdf.catalog()?.get_dict("AcroForm")? else { continue };
        let mapa = mapas.get_mut(id).expect("mapa por origen");
        if let Some(lista) = origen.get_dict("Fields")? {
            for i in 0..lista.len()? as i32 {
                let Some(c) = lista.get_array(i)? else { continue };
                let mut copia = mapa.graft_object(&c)?;
                if let Some(t) = copia.get_dict("T")?.and_then(|t| t.as_string().ok()) {
                    let n = nombres_usados.entry(t.clone()).or_insert(0);
                    *n += 1;
                    if *n > 1 {
                        let mut nombre = format!("{t} ({n})");
                        while nombres_usados.contains_key(&nombre) {
                            *nombres_usados.get_mut(&t).unwrap() += 1;
                            nombre = format!("{t} ({})", nombres_usados[&t]);
                        }
                        nombres_usados.insert(nombre.clone(), 1);
                        copia.dict_put("T", PdfObject::new_string(&nombre)?)?;
                    }
                }
                campos.array_push(copia)?;
            }
        }
        // Recursos del formulario: las fuentes de todos (la primera gana si se repite el nombre); lo demás,
        // del primero que lo tenga.
        if let Some(dr) = origen.get_dict("DR")? {
            if let Some(f) = dr.get_dict("Font")? {
                for i in 0..f.dict_len()? as i32 {
                    if let (Some(k), Some(v)) = (f.get_dict_key(i)?, f.get_dict_val(i)?) {
                        if fuentes_dr.get_dict(k.try_clone()?)?.is_none() {
                            fuentes_dr.dict_put(k, mapa.graft_object(&v)?)?;
                        }
                    }
                }
            }
        }
        for clave in ["DA", "Q"] {
            if form.get_dict(clave)?.is_none() {
                if let Some(v) = origen.get_dict(clave)? {
                    form.dict_put(clave, mapa.graft_object(&v)?)?;
                }
            }
        }
        necesita_apariencias |= origen.get_dict("NeedAppearances")?.and_then(|v| v.as_bool().ok()).unwrap_or(false);
        sig_flags |= origen.get_dict("SigFlags")?.and_then(|v| v.as_int().ok()).unwrap_or(0);
    }
    if campos.len()? > 0 {
        form.dict_put("Fields", campos)?;
        if fuentes_dr.dict_len()? > 0 {
            let mut dr = nuevo.new_dict()?;
            dr.dict_put("Font", fuentes_dr)?;
            form.dict_put("DR", dr)?;
        }
        if necesita_apariencias {
            form.dict_put("NeedAppearances", PdfObject::new_bool(true))?;
        }
        if sig_flags != 0 {
            form.dict_put("SigFlags", PdfObject::new_int(sig_flags)?)?;
        }
        let form = nuevo.add_object(&form)?;
        nuevo.catalog()?.dict_put("AcroForm", form)?;
    }

    // Índice: el de cada origen, en orden, apuntando a la primera aparición de cada página. Se arma antes de
    // aplicar la rotación del usuario: las coordenadas de cada marcador están en el espacio original.
    let mut indice = Vec::new();
    for id in orden {
        indice.extend(renumerar(&preparados[id].indice, &|k| salida_de.get(&(*id, k as usize)).copied()));
    }
    if !indice.is_empty() {
        nuevo.set_outlines(&indice)?;
    }
    for (pagina, p) in injertadas.iter_mut().zip(paginas) {
        rotar(pagina, p.rotacion)?;
    }
    escribir(&nuevo, false)
}

/// Escribe sin objetos sueltos (lo de las páginas quitadas no viaja en la copia). Con `conservar_cifrado`,
/// un original con contraseña sale con la misma protección.
fn escribir(pdf: &PdfDocument, conservar_cifrado: bool) -> Result<Vec<u8>, EngineError> {
    let mut opciones = PdfWriteOptions::default();
    opciones.set_garbage_level(1);
    if !conservar_cifrado {
        opciones.set_encryption(Encryption::None);
    }
    let mut bytes = Vec::new();
    pdf.write_to_with_options(&mut bytes, opciones)?;
    Ok(bytes)
}

/// Escribe en un temporal de la misma carpeta y lo renombra sobre `destino`. Si algo falla, borra el temporal
/// y el destino queda como estaba. Si `destino` es un enlace simbólico, escribe en el archivo real; si ya
/// existe, el nuevo conserva sus permisos.
pub fn escribir_atomico(destino: &Path, bytes: &[u8]) -> Result<(), EngineError> {
    escribir_atomico_con(destino, |w| w.write_all(bytes).map_err(|e| EngineError::Escritura(e.to_string())))
}

/// Como [`escribir_atomico`], pero el contenido lo va escribiendo `escribir` (sin armarlo entero en memoria).
pub(crate) fn escribir_atomico_con(
    destino: &Path,
    escribir: impl FnOnce(&mut dyn Write) -> Result<(), EngineError>,
) -> Result<(), EngineError> {
    let error = |e: std::io::Error| EngineError::Escritura(e.to_string());
    let destino: PathBuf = match std::fs::symlink_metadata(destino) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(destino).map_err(error)?,
        _ => destino.to_path_buf(),
    };
    let permisos = std::fs::metadata(&destino).ok().filter(|m| m.is_file()).map(|m| m.permissions());
    let carpeta = destino.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let nombre = destino.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "salida".into());
    let tmp: PathBuf = carpeta.join(format!(".{nombre}.ncs-pdf-{}.tmp", std::process::id()));
    let resultado = (|| -> Result<(), EngineError> {
        let f = std::fs::File::create(&tmp).map_err(error)?;
        // Los permisos del original, antes de escribir: el contenido nunca queda más expuesto que antes.
        if let Some(p) = permisos {
            f.set_permissions(p).map_err(error)?;
        }
        let mut w = std::io::BufWriter::new(f);
        escribir(&mut w)?;
        let f = w.into_inner().map_err(|e| error(e.into_error()))?;
        f.sync_all().map_err(error)?;
        drop(f);
        std::fs::rename(&tmp, &destino).map_err(error)
    })();
    if resultado.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    resultado
}
