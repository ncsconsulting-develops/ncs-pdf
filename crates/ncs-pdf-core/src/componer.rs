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
    // Orígenes en orden de primera aparición y, de cada uno, sus páginas sin repetir en ese orden.
    let mut orden: Vec<DocId> = Vec::new();
    let mut usadas: HashMap<DocId, Vec<u32>> = HashMap::new();
    let mut repetidas = false;
    for p in paginas {
        let lista = usadas.entry(p.doc).or_insert_with(|| {
            orden.push(p.doc);
            Vec::new()
        });
        if lista.contains(&p.page) {
            repetidas = true;
        } else {
            lista.push(p.page);
        }
    }
    let bytes = if orden.len() == 1 && !repetidas {
        let mut prep = preparar(estado.doc(orden[0])?, &usadas[&orden[0]])?;
        for (k, p) in paginas.iter().enumerate() {
            rotar(&mut prep.paginas[k], p.rotacion)?;
        }
        escribir(&prep.pdf, true)?
    } else {
        juntar(estado, paginas, &orden, &usadas)?
    };
    escribir_atomico(destino, &bytes)
}

/// Copia privada de un origen, reducida a las páginas usadas y en ese orden.
struct Preparado {
    pdf: PdfDocument,
    /// Referencias a las páginas, en el orden nuevo.
    paginas: Vec<PdfObject>,
    /// Página original de cada posición.
    originales: Vec<u32>,
    /// Índice con las páginas ya renumeradas (posiciones del preparado).
    indice: Vec<Outline>,
}

fn abrir_copia(doc: &Doc) -> Result<PdfDocument, EngineError> {
    let mut pdf = PdfDocument::from_bytes(&doc.bytes).map_err(|e| EngineError::Corrupt(e.to_string()))?;
    if let Some(c) = &doc.contrasena {
        pdf.authenticate(c)?;
    }
    Ok(pdf)
}

fn preparar(doc: &Doc, usadas: &[u32]) -> Result<Preparado, EngineError> {
    let mut pdf = abrir_copia(doc)?;
    let hojas = hojas_del_arbol(&pdf)?;
    let mut paginas = Vec::with_capacity(usadas.len());
    let mut conservadas: HashSet<i32> = HashSet::new();
    let mut posicion: HashMap<u32, u32> = HashMap::new();
    for (k, &u) in usadas.iter().enumerate() {
        let (pagina, heredado) = hojas
            .get(u as usize)
            .ok_or(EngineError::PageOutOfRange { page: u, count: hojas.len() as u32 })?;
        let mut pagina = pagina.try_clone()?;
        // Lo heredado pasa a la página: el árbol nuevo no tiene nodos intermedios.
        for (clave, valor) in heredado {
            if pagina.get_dict(*clave)?.is_none() {
                pagina.dict_put(*clave, valor.try_clone()?)?;
            }
        }
        conservadas.insert(num(&pagina));
        posicion.insert(u, k as u32);
        paginas.push(pagina);
    }

    let mut catalogo = pdf.catalog()?;
    let destinos = destinos_con_nombre(&catalogo)?;

    // Anotaciones de cada página: los enlaces internos pasan a destino explícito; los que apuntan a páginas
    // quitadas (o a nombres que no existen) se eliminan.
    let mut anotaciones: HashSet<i32> = HashSet::new();
    for pagina in &mut paginas {
        pagina.dict_delete("B")?; // cuentas de artículos (/Threads), que se quitan
        let Some(lista) = pagina.get_dict("Annots")? else { continue };
        let mut nueva = pdf.new_array()?;
        for i in 0..lista.len()? as i32 {
            let Some(mut anot) = lista.get_array(i)? else { continue };
            if !enlace_valido(&mut anot, &destinos, &conservadas)? {
                continue;
            }
            if anot.is_indirect()? {
                anotaciones.insert(anot.as_indirect()?);
            }
            nueva.array_push(anot)?;
        }
        pagina.dict_put("Annots", nueva)?;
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
            enlace_valido(&mut accion, &destinos, &conservadas)?
        };
        if !conservar {
            catalogo.dict_delete("OpenAction")?;
        }
    }

    // Lo que referencia páginas por número o por objeto y no se puede rehacer con seguridad.
    if let Some(mut nombres) = catalogo.get_dict("Names")? {
        nombres.dict_delete("Dests")?;
    }
    for clave in ["Dests", "StructTreeRoot", "MarkInfo", "PageLabels", "Threads"] {
        catalogo.dict_delete(clave)?;
    }

    // Índice: se lee en otra copia (antes de tocar el árbol) y se renumera.
    let leido = abrir_copia(doc)?.outlines().unwrap_or_default();
    let indice = renumerar(&leido, &|vieja| posicion.get(&vieja).copied());

    // Árbol de páginas nuevo: una sola raíz con las páginas usadas en orden.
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

    if indice.is_empty() {
        pdf.delete_outlines()?;
        catalogo.dict_delete("Outlines")?;
    } else {
        pdf.set_outlines(&indice)?;
    }
    Ok(Preparado { pdf, paginas, originales: usadas.to_vec(), indice })
}

/// Hojas del árbol de páginas en orden, con lo que heredan de sus antecesores.
fn hojas_del_arbol(pdf: &PdfDocument) -> Result<Vec<(PdfObject, Vec<(&'static str, PdfObject)>)>, EngineError> {
    fn bajar(
        nodo: &PdfObject,
        heredado: &[(&'static str, PdfObject)],
        hojas: &mut Vec<(PdfObject, Vec<(&'static str, PdfObject)>)>,
        visitados: &mut HashSet<i32>,
    ) -> Result<(), EngineError> {
        if nodo.is_indirect()? && !visitados.insert(nodo.as_indirect()?) {
            return Err(EngineError::Corrupt("árbol de páginas con ciclos".into()));
        }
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

fn num(o: &PdfObject) -> i32 {
    o.as_indirect().unwrap_or(0)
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

/// Para un enlace (o una acción GoTo): pasa el destino a explícito y dice si se conserva.
/// Las anotaciones que no son enlaces internos se conservan siempre.
fn enlace_valido(
    anot: &mut PdfObject,
    nombres: &HashMap<Vec<u8>, PdfObject>,
    conservadas: &HashSet<i32>,
) -> Result<bool, EngineError> {
    if let Some(dest) = anot.get_dict("Dest")? {
        return match resolver(&dest, nombres)? {
            Some(d) if apunta_a(&d, conservadas)? => {
                anot.dict_put("Dest", d)?;
                Ok(true)
            }
            _ => Ok(false),
        };
    }
    // Una acción puede estar en /A (anotación) o ser el objeto mismo (/OpenAction).
    let mut accion = match anot.get_dict("A")? {
        Some(a) => a,
        None if anot.get_dict("S")?.is_some() => anot.try_clone()?,
        None => return Ok(true),
    };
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
    usadas: &HashMap<DocId, Vec<u32>>,
) -> Result<Vec<u8>, EngineError> {
    let mut preparados: HashMap<DocId, Preparado> = HashMap::new();
    for id in orden {
        let mut prep = preparar(estado.doc(*id)?, &usadas[id])?;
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
    let mut posicion: HashMap<(DocId, usize), u32> = HashMap::new();
    for (i, p) in paginas.iter().enumerate() {
        let prep = &preparados[&p.doc];
        let k = prep.originales.iter().position(|&o| o == p.page).expect("página validada");
        let primera = !posicion.contains_key(&(p.doc, k));
        let mut pagina = if primera {
            let mapa = match mapas.entry(p.doc) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => e.insert(nuevo.new_graft_map()?),
            };
            mapa.graft_object(&prep.paginas[k])?
        } else {
            // Página repetida: copia independiente (sus anotaciones no pueden ser las mismas dos veces).
            nuevo.new_graft_map()?.graft_object(&prep.paginas[k])?
        };
        rotar(&mut pagina, p.rotacion)?;
        nuevo.insert_page(i as i32, &pagina)?;
        if let Some(lista) = pagina.get_dict("Annots")? {
            for j in 0..lista.len()? as i32 {
                if let Some(mut a) = lista.get_array(j)? {
                    a.dict_put("P", pagina.try_clone()?)?;
                }
            }
        }
        posicion.entry((p.doc, k)).or_insert(i as u32);
    }

    // Formularios: los campos de cada origen (ya podados), copiados con su mismo mapa.
    let mut campos = nuevo.new_array()?;
    let mut form = nuevo.new_dict()?;
    let mut necesita_apariencias = false;
    let mut sig_flags = 0;
    for id in orden {
        let prep = &preparados[id];
        let Some(origen) = prep.pdf.catalog()?.get_dict("AcroForm")? else { continue };
        let Some(mapa) = mapas.get_mut(id) else { continue };
        if let Some(lista) = origen.get_dict("Fields")? {
            for i in 0..lista.len()? as i32 {
                if let Some(c) = lista.get_array(i)? {
                    campos.array_push(mapa.graft_object(&c)?)?;
                }
            }
        }
        for clave in ["DR", "DA", "Q"] {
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
        if necesita_apariencias {
            form.dict_put("NeedAppearances", PdfObject::new_bool(true))?;
        }
        if sig_flags != 0 {
            form.dict_put("SigFlags", PdfObject::new_int(sig_flags)?)?;
        }
        let form = nuevo.add_object(&form)?;
        nuevo.catalog()?.dict_put("AcroForm", form)?;
    }

    // Índice: el de cada origen, en orden, apuntando a la primera aparición de cada página.
    let mut indice = Vec::new();
    for id in orden {
        let prep = &preparados[id];
        indice.extend(renumerar(&prep.indice, &|k| posicion.get(&(*id, k as usize)).copied()));
    }
    if !indice.is_empty() {
        nuevo.set_outlines(&indice)?;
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
pub(crate) fn escribir_atomico(destino: &Path, bytes: &[u8]) -> Result<(), EngineError> {
    let destino: PathBuf = match std::fs::symlink_metadata(destino) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(destino).map_err(|e| EngineError::Escritura(e.to_string()))?,
        _ => destino.to_path_buf(),
    };
    let permisos = std::fs::metadata(&destino).ok().filter(|m| m.is_file()).map(|m| m.permissions());
    let carpeta = destino.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let nombre = destino.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "salida".into());
    let tmp: PathBuf = carpeta.join(format!(".{nombre}.ncs-pdf-{}.tmp", std::process::id()));
    let resultado = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        if let Some(p) = permisos {
            std::fs::set_permissions(&tmp, p)?;
        }
        std::fs::rename(&tmp, &destino)
    })();
    resultado.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        EngineError::Escritura(e.to_string())
    })
}
