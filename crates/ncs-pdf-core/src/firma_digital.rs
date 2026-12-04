// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Firma digital, parte del documento (la criptografía está en el crate `ncs-pdf-firma`).
//!
//! 1. [`preparar`]: escribe en memoria una **actualización incremental** con el campo de firma (nuevo o uno vacío
//!    existente), su apariencia opcional y un diccionario `/Sig` con marcadores: `/ByteRange` con números anchos y
//!    `/Contents` con ceros. Después busca los marcadores (solo en lo agregado, después del original), calcula el
//!    `/ByteRange` real y lo escribe en el mismo ancho (el largo del archivo no cambia).
//! 2. El llamador firma los dos tramos y llama a [`completar_firma`], que escribe el CMS en `/Contents`.
//!
//! MuPDF no cifra el `/Contents` de un diccionario de firma en un PDF cifrado (PDF 32000-1 §7.6.1), y sí el resto.
//! Los bytes del original quedan como prefijo exacto: las firmas anteriores siguen valiendo.

use crate::doc::{campos_de_firma, docmdp};
use crate::engine::Estado;
use crate::estampar::{cadena_winansi, matriz_imagen, matriz_texto, FUENTE};
use crate::geometria::{num, Mat};
use crate::{AparienciaFirma, CampoDigital, DocId, EngineError, FirmaCruda, FirmaPreparada, RectPt, TextoFecha};
use mupdf::pdf::{PdfDocument, PdfObject, PdfWriteOptions};
use mupdf::{Buffer, Image};

/// Marcador del `/ByteRange`: diez dígitos alcanzan para archivos de hasta 9 GB.
const MARCADOR_BR: &str = "[0 9999999999 9999999999 9999999999]";

/// Abre una copia privada de `bytes` (con la contraseña, si hace falta).
fn copia(bytes: &[u8], contrasena: Option<&str>) -> Result<PdfDocument, EngineError> {
    let mut pdf = PdfDocument::from_bytes(bytes).map_err(|e| EngineError::Corrupt(e.to_string()))?;
    if pdf.needs_password()? {
        match contrasena {
            Some(c) if pdf.authenticate(c)? => {}
            _ => return Err(EngineError::Locked),
        }
    }
    Ok(pdf)
}

pub(crate) fn preparar(
    estado: &mut Estado,
    id: DocId,
    campo: &CampoDigital,
    nombre: &str,
    cuando: &str,
    reserva: usize,
) -> Result<FirmaPreparada, EngineError> {
    let doc = estado.doc(id)?;
    if doc.locked {
        return Err(EngineError::Locked);
    }
    let count = doc.info()?.page_count;
    if let Some(a) = &campo.apariencia
        && a.pagina >= count
    {
        return Err(EngineError::PageOutOfRange { page: a.pagina, count });
    }
    let contrasena = doc.contrasena.clone();
    let mut base: Vec<u8> = doc.bytes.as_ref().clone();
    let mut pdf = copia(&base, contrasena.as_deref())?;
    // Certificado sin cambios permitidos (DocMDP P=1): firmar invalidaría la certificación.
    // Con P=2 (llenar formularios y firmar) se firma en un campo que ya existe: agregar uno nuevo es una anotación
    // nueva, que la certificación no permite.
    match docmdp(&pdf) {
        Some(1) => return Err(EngineError::Certificado),
        Some(2) if campo.nombre_campo.is_none() => return Err(EngineError::CertificadoSoloCampos),
        _ => {}
    }
    if !pdf.can_be_saved_incrementally() {
        // Un PDF reparado al abrirlo no admite una actualización. Si no tiene firmas, primero se reescribe entero
        // (con la misma protección) y la firma va sobre esa versión.
        if campos_de_firma(&pdf).1 {
            return Err(EngineError::Corrupt("el PDF está dañado y no admite un guardado incremental".into()));
        }
        let mut limpio = Vec::new();
        pdf.write_to_with_options(&mut limpio, PdfWriteOptions::default())?;
        base = limpio;
        pdf = copia(&base, contrasena.as_deref())?;
    }

    let sig = pdf.new_object_from_str(&format!(
        "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached /ByteRange {MARCADOR_BR} /Contents <{}> /M {} /Name {} >>",
        "0".repeat(reserva * 2),
        texto_pdf(cuando),
        texto_pdf(nombre)
    ))?;
    let sig = pdf.add_object(&sig)?;

    match &campo.nombre_campo {
        Some(n) => {
            let (mut campo_obj, mut widget) = buscar_campo(&pdf, n).ok_or(EngineError::CampoFirma)?;
            campo_obj.dict_put("V", sig)?;
            if let Some(mut form) = pdf.catalog()?.get_dict("AcroForm")?.filter(|f| f.is_dict().unwrap_or(false)) {
                form.dict_put("SigFlags", PdfObject::new_int(3)?)?;
            }
            if let Some(a) = &campo.apariencia {
                let (rect, ap) = apariencia(&mut pdf, a)?;
                widget.dict_put("AP", pdf.new_object_from_str(&format!("<< /N {} 0 R >>", ap.as_indirect()?))?)?;
                widget.dict_put("Rect", pdf.new_object_from_str(&rect)?)?;
            }
        }
        None => nuevo_campo(&mut pdf, sig, campo.apariencia.as_ref())?,
    }

    let mut opciones = PdfWriteOptions::default();
    opciones.set_incremental(true);
    // La imagen de la apariencia (`add_image` deja un PNG sin filtro) se comprime al escribir.
    opciones.set_compress_images(true);
    let mut bytes = Vec::new();
    pdf.write_to_with_options(&mut bytes, opciones)?;
    if !bytes.starts_with(&base) {
        return Err(EngineError::Internal("la actualización no conserva el original".into()));
    }

    // Marcadores, solo en lo agregado.
    let agregado = &bytes[base.len()..];
    let br = buscar(agregado, MARCADOR_BR.as_bytes()).ok_or_else(|| EngineError::Internal("sin /ByteRange".into()))? + base.len();
    let ceros = format!("<{}>", "0".repeat(reserva * 2));
    let lt = buscar(agregado, ceros.as_bytes()).ok_or_else(|| EngineError::Internal("sin /Contents".into()))? + base.len();
    let gt = lt + ceros.len() - 1;
    let byte_range = [0, lt as u64, gt as u64 + 1, (bytes.len() - gt - 1) as u64];
    let mut texto = format!("[0 {} {} {}]", byte_range[1], byte_range[2], byte_range[3]);
    if texto.len() > MARCADOR_BR.len() {
        return Err(EngineError::Internal("archivo demasiado grande".into()));
    }
    // Se rellena con espacios antes del corchete: el largo del archivo no cambia.
    texto.insert_str(texto.len() - 1, &" ".repeat(MARCADOR_BR.len() - texto.len()));
    bytes[br..br + MARCADOR_BR.len()].copy_from_slice(texto.as_bytes());
    Ok(FirmaPreparada { bytes, byte_range, contents: (lt + 1, gt) })
}

/// Escribe el CMS (DER) en `/Contents`; el resto queda en ceros.
pub fn completar_firma(p: &mut FirmaPreparada, cms: &[u8]) -> Result<(), EngineError> {
    if cms.len() > p.capacidad() {
        return Err(EngineError::ReservaChica);
    }
    let hex: String = cms.iter().map(|b| format!("{b:02X}")).collect();
    p.bytes[p.contents.0..p.contents.0 + hex.len()].copy_from_slice(hex.as_bytes());
    Ok(())
}

fn buscar(pajar: &[u8], aguja: &[u8]) -> Option<usize> {
    pajar.windows(aguja.len()).position(|w| w == aguja)
}

/// Cadena de texto PDF: literal si es ASCII imprimible, si no UTF-16BE con BOM en hexadecimal.
pub(crate) fn texto_pdf(s: &str) -> String {
    if s.chars().all(|c| (' '..='~').contains(&c)) {
        let mut out = String::from("(");
        for c in s.chars() {
            if matches!(c, '(' | ')' | '\\') {
                out.push('\\');
            }
            out.push(c);
        }
        out.push(')');
        out
    } else {
        let mut out = String::from("<FEFF");
        for u in s.encode_utf16() {
            out.push_str(&format!("{u:04X}"));
        }
        out.push('>');
        out
    }
}

/// Texto de una cadena PDF: UTF-16BE con BOM, UTF-8 con BOM o PDFDocEncoding (≈ Latin-1).
fn decodificar_texto(b: &[u8]) -> String {
    if b.starts_with(&[0xFE, 0xFF]) {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(&b[3..]).into_owned()
    } else {
        b.iter().map(|&c| c as char).collect()
    }
}

fn texto_de(obj: &PdfObject, clave: &str) -> Option<String> {
    let v = obj.get_dict(clave).ok()??;
    if v.is_string().ok()? { Some(decodificar_texto(&v.as_bytes().ok()?)) } else { None }
}

fn es_nombre(obj: &PdfObject, clave: &str, valor: &[u8]) -> bool {
    obj.get_dict(clave).ok().flatten().and_then(|n| n.as_name().ok()).is_some_and(|n| n == valor)
}

/// Nombre completo de un campo o widget: los `/T` de él y sus padres, separados por punto.
pub(crate) fn nombre_completo(obj: &PdfObject) -> String {
    let mut partes = Vec::new();
    let mut actual = obj.try_clone().ok();
    for _ in 0..32 {
        let Some(o) = actual else { break };
        if let Some(t) = texto_de(&o, "T") {
            partes.push(t);
        }
        actual = o.get_dict("Parent").ok().flatten();
    }
    partes.reverse();
    partes.join(".")
}

/// Un campo del formulario: el objeto, su nombre completo, si es de firma y su `/V`.
struct Campo {
    obj: PdfObject,
    nombre: String,
    firma: bool,
    valor: Option<PdfObject>,
}

/// Campos terminales del AcroForm (con `/FT` y `/V` heredables). Ante un error, lo que se haya podido leer.
fn campos(pdf: &PdfDocument) -> Vec<Campo> {
    fn recorrer(obj: PdfObject, padre: &str, ft: bool, v: Option<PdfObject>, prof: u32, out: &mut Vec<Campo>) {
        if prof > 32 {
            return;
        }
        let t = texto_de(&obj, "T");
        let nombre = match (&t, padre.is_empty()) {
            (Some(t), true) => t.clone(),
            (Some(t), false) => format!("{padre}.{t}"),
            (None, _) => padre.to_string(),
        };
        let ft = match obj.get_dict("FT").ok().flatten() {
            Some(x) => x.as_name().ok().is_some_and(|n| n == b"Sig"),
            None => ft,
        };
        let v = obj.get_dict("V").ok().flatten().filter(|x| x.is_dict().unwrap_or(false)).or(v);
        let kids = obj.get_dict("Kids").ok().flatten();
        // Hijos con `/T` son otros campos; sin `/T`, son los widgets de este.
        let hijos_campo: Vec<PdfObject> = kids
            .as_ref()
            .map(|k| (0..k.len().unwrap_or(0) as i32).filter_map(|i| k.get_array(i).ok().flatten()).collect())
            .unwrap_or_default();
        if hijos_campo.iter().any(|h| h.get_dict("T").ok().flatten().is_some()) {
            for h in hijos_campo {
                recorrer(h, &nombre, ft, v.clone(), prof + 1, out);
            }
        } else {
            out.push(Campo { obj, nombre, firma: ft, valor: v });
        }
    }
    let mut out = Vec::new();
    let lista = pdf
        .catalog()
        .ok()
        .and_then(|c| c.get_dict("AcroForm").ok().flatten())
        .and_then(|f| f.get_dict("Fields").ok().flatten());
    if let Some(l) = lista {
        for i in 0..l.len().unwrap_or(0) as i32 {
            if let Ok(Some(c)) = l.get_array(i) {
                recorrer(c, "", false, None, 0, &mut out);
            }
        }
    }
    out
}

/// El widget de un campo de firma vacío con ese nombre completo.
fn buscar_campo(pdf: &PdfDocument, nombre: &str) -> Option<(PdfObject, PdfObject)> {
    campos(pdf).into_iter().find(|c| c.firma && c.valor.is_none() && c.nombre == nombre).map(|c| {
        let w = widget_de(&c.obj);
        (c.obj, w)
    })
}

/// El widget de un campo: él mismo o su primer hijo.
fn widget_de(campo: &PdfObject) -> PdfObject {
    if es_nombre(campo, "Subtype", b"Widget") {
        return campo.try_clone().unwrap_or_else(|_| PdfObject::new_null());
    }
    campo
        .get_dict("Kids")
        .ok()
        .flatten()
        .and_then(|k| k.get_array(0).ok().flatten())
        .unwrap_or_else(|| campo.try_clone().unwrap_or_else(|_| PdfObject::new_null()))
}

/// Página (base 0) de un widget: por `/P` o buscándolo en los `/Annots`.
fn pagina_de(pdf: &PdfDocument, widget: &PdfObject) -> Option<u32> {
    if let Some(p) = widget.get_dict("P").ok().flatten()
        && let Ok(n) = pdf.lookup_page_number(&p)
        && n >= 0
    {
        return Some(n as u32);
    }
    let num = widget.as_indirect().ok().filter(|n| *n > 0)?;
    let n = pdf.page_count().ok()?;
    for i in 0..n {
        let annots = pdf.find_page(i).ok()?.get_dict("Annots").ok().flatten();
        if let Some(a) = annots {
            for j in 0..a.len().unwrap_or(0) as i32 {
                if a.get_array(j).ok().flatten().and_then(|x| x.as_indirect().ok()) == Some(num) {
                    return Some(i as u32);
                }
            }
        }
    }
    None
}

fn nuevo_campo(pdf: &mut PdfDocument, sig: PdfObject, ap: Option<&AparienciaFirma>) -> Result<(), EngineError> {
    let existentes: Vec<String> = campos(pdf).into_iter().map(|c| c.nombre).collect();
    let nombre = (1..).map(|i| format!("Firma {i}")).find(|n| !existentes.contains(n)).unwrap_or_default();
    let pagina_n = ap.map(|a| a.pagina).unwrap_or(0) as i32;
    let mut pagina = pdf.find_page(pagina_n)?;
    let (rect, ap_ref) = match ap {
        Some(a) => {
            let (r, f) = apariencia(pdf, a)?;
            (r, format!("/AP << /N {} 0 R >>", f.as_indirect()?))
        }
        None => ("[0 0 0 0]".to_string(), String::new()),
    };
    let mut widget = pdf.new_object_from_str(&format!(
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T {} /F 132 /Rect {rect} /P {} 0 R {ap_ref} >>",
        texto_pdf(&nombre),
        pagina.as_indirect()?
    ))?;
    widget.dict_put("V", sig)?;
    let widget = pdf.add_object(&widget)?;

    match pagina.get_dict("Annots")? {
        Some(mut a) if a.is_array()? => a.array_push(widget.try_clone()?)?,
        _ => {
            let mut a = pdf.new_array()?;
            a.array_push(widget.try_clone()?)?;
            pagina.dict_put("Annots", a)?;
        }
    }
    let mut catalogo = pdf.catalog()?;
    let mut form = match catalogo.get_dict("AcroForm")? {
        Some(f) if f.is_dict()? => f,
        _ => {
            let f = pdf.new_dict()?;
            catalogo.dict_put("AcroForm", f)?;
            catalogo.get_dict("AcroForm")?.ok_or_else(|| EngineError::Internal("AcroForm".into()))?
        }
    };
    match form.get_dict("Fields")? {
        Some(mut f) if f.is_array()? => f.array_push(widget)?,
        _ => {
            let mut f = pdf.new_array()?;
            f.array_push(widget)?;
            form.dict_put("Fields", f)?;
        }
    }
    form.dict_put("SigFlags", PdfObject::new_int(3)?)?;
    Ok(())
}

/// Ancho aproximado de un texto en Helvetica (em promedio ~0,55).
fn ancho_texto(s: &str, tam: f32) -> f32 {
    s.chars().count() as f32 * tam * 0.55
}

/// Crea el Form XObject de la apariencia. Devuelve el `/Rect` (espacio PDF, como texto) y el objeto.
fn apariencia(pdf: &mut PdfDocument, a: &AparienciaFirma) -> Result<(String, PdfObject), EngineError> {
    let inv = Mat::from(pdf.load_pdf_page(a.pagina as i32)?.ctm()?)
        .inv()
        .ok_or_else(|| EngineError::Corrupt("página sin tamaño".into()))?;
    let r = a.rect;
    let (ancho, alto) = (r.x1 - r.x0, r.y1 - r.y0);
    if ancho <= 1.0 || alto <= 1.0 {
        return Err(EngineError::Internal("rectángulo de firma vacío".into()));
    }
    // Texto: tamaño que entra a lo ancho y, con imagen, en a lo sumo el 40 % de la altura.
    let n = a.lineas.len() as f32;
    let mut tam = 0.0;
    let mut banda = 0.0;
    if n > 0.0 {
        let max_alto = if a.imagen.is_some() { alto * 0.4 } else { alto };
        let largo = a.lineas.iter().map(|l| ancho_texto(l, 1.0)).fold(0.0, f32::max).max(0.1);
        tam = (max_alto / (n * 1.2)).min((ancho - 4.0) / largo).min(10.0).max(3.0);
        banda = n * tam * 1.2 + 2.0;
    }
    let mut ops = String::new();
    let mut recursos = Vec::new();
    if let Some(datos) = &a.imagen {
        let img = Image::from_bytes(datos).map_err(|e| EngineError::Corrupt(format!("imagen de firma: {e}")))?;
        let (iw, ih) = (img.width().max(1) as f32, img.height().max(1) as f32);
        let caja = RectPt { x0: r.x0, y0: r.y0, x1: r.x1, y1: (r.y1 - banda).max(r.y0 + 1.0) };
        let esc = ((caja.x1 - caja.x0) / iw).min((caja.y1 - caja.y0) / ih);
        let (w, h) = (iw * esc, ih * esc);
        let x0 = caja.x0 + ((caja.x1 - caja.x0) - w) / 2.0;
        let y0 = caja.y0 + ((caja.y1 - caja.y0) - h) / 2.0;
        let destino = RectPt { x0, y0, x1: x0 + w, y1: y0 + h };
        let obj = pdf.add_image(&img)?;
        ops.push_str(&format!("q {} cm /Im Do Q\n", matriz_imagen(&destino, 0.0, &inv).pdf()));
        recursos.push(format!("/XObject << /Im {} 0 R >>", obj.as_indirect()?));
    }
    if n > 0.0 {
        let fuente = pdf.add_object(&pdf.new_object_from_str(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        )?)?;
        recursos.push(format!("/Font << /{FUENTE} {} 0 R >>", fuente.as_indirect()?));
        let y_banda = r.y1 - banda + 1.0;
        for (i, l) in a.lineas.iter().enumerate() {
            let t = TextoFecha { pagina: a.pagina, x: r.x0 + 2.0, y: y_banda + tam * (1.2 * i as f32 + 0.95), tamano: tam, texto: l.clone() };
            ops.push_str(&format!("q 0 g BT /{FUENTE} 1 Tf {} Tm {} Tj ET Q\n", matriz_texto(&t, &inv).pdf(), cadena_winansi(l)));
        }
    }
    let caja = inv.rect(&r);
    let rect = format!("[{} {} {} {}]", num(caja.x0), num(caja.y0), num(caja.x1), num(caja.y1));
    let dic = pdf.new_object_from_str(&format!(
        "<< /Type /XObject /Subtype /Form /BBox {rect} /Resources << {} >> >>",
        recursos.join(" ")
    ))?;
    let forma = pdf.add_stream(&Buffer::from_bytes(ops.as_bytes())?, Some(&dic), false)?;
    Ok((rect, forma))
}

/// Firmas digitales del documento (campos `/FT /Sig` con `/V`, y sellos de tiempo del documento).
pub(crate) fn crudas(pdf: &PdfDocument, bytes: &[u8]) -> Vec<FirmaCruda> {
    let mut out = Vec::new();
    for c in campos(pdf) {
        let Some(v) = c.valor.filter(|_| c.firma) else { continue };
        let byte_range: Vec<u64> = match v.get_dict("ByteRange").ok().flatten() {
            Some(a) => (0..a.len().unwrap_or(0) as i32)
                .filter_map(|i| a.get_array(i).ok().flatten().and_then(|x| x.as_int().ok()))
                .map(|x| x.max(0) as u64)
                .collect(),
            None => Vec::new(),
        };
        // MuPDF no descifra el `/Contents` de un `/Sig` (PDF 32000-1 §7.6.1): se compara byte a byte.
        let del_dic = v.get_dict("Contents").ok().flatten().and_then(|c| c.as_bytes().ok());
        let contents = contents_del_archivo(bytes, &byte_range, del_dic.as_deref()).unwrap_or_default();
        let widget = widget_de(&c.obj);
        let visible = widget
            .get_dict("Rect")
            .ok()
            .flatten()
            .map(|r| {
                let n: Vec<f32> = (0..4).filter_map(|i| r.get_array(i).ok().flatten().and_then(|x| x.as_float().ok())).collect();
                n.len() == 4 && (n[2] - n[0]).abs() > 0.5 && (n[3] - n[1]).abs() > 0.5
            })
            .unwrap_or(false)
            && widget.get_dict("F").ok().flatten().and_then(|f| f.as_int().ok()).is_none_or(|f| f & 2 == 0);
        out.push(FirmaCruda {
            campo: c.nombre,
            byte_range,
            contents,
            sub_filter: v.get_dict("SubFilter").ok().flatten().and_then(|n| n.as_name().ok()).map(|n| String::from_utf8_lossy(&n).into_owned()).unwrap_or_default(),
            m: texto_de(&v, "M"),
            nombre: texto_de(&v, "Name"),
            razon: texto_de(&v, "Reason"),
            pagina: pagina_de(pdf, &widget),
            visible,
            sello_documento: es_nombre(&v, "Type", b"DocTimeStamp"),
        });
    }
    out
}

/// El CMS tal como está en el archivo, entre los dos tramos del `/ByteRange` (nunca cifrado), sin el relleno.
/// El hueco tiene que ser exactamente `<hex>` y coincidir con `/Contents` del diccionario (si se puede leer): si no,
/// alguien pudo esconder bytes sin firmar junto al CMS («firma envuelta») y se devuelve `None`.
fn contents_del_archivo(bytes: &[u8], br: &[u64], del_diccionario: Option<&[u8]>) -> Option<Vec<u8>> {
    if br.len() != 4 {
        return None;
    }
    let (ini, fin) = (br[1] as usize, br[2] as usize);
    let tramo = bytes.get(ini..fin)?;
    if tramo.len() < 2 || tramo[0] != b'<' || tramo[tramo.len() - 1] != b'>' {
        return None;
    }
    let hex = &tramo[1..tramo.len() - 1];
    if hex.len() % 2 != 0 || !hex.iter().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut der: Vec<u8> = hex
        .chunks_exact(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap_or("00"), 16).unwrap_or(0))
        .collect();
    if let Some(d) = del_diccionario
        && d != der.as_slice()
    {
        return None;
    }
    // Largo real según la cabecera DER (SEQUENCE); si no se entiende, se quitan los ceros finales.
    match largo_der(&der).filter(|l| *l <= der.len()) {
        Some(l) => der.truncate(l),
        None => {
            while der.last() == Some(&0) {
                der.pop();
            }
        }
    }
    Some(der)
}

fn largo_der(d: &[u8]) -> Option<usize> {
    if d.len() < 2 || d[0] != 0x30 {
        return None;
    }
    let l = d[1] as usize;
    if l < 0x80 {
        return Some(2 + l);
    }
    let n = l & 0x7F;
    if n == 0 || n > 4 || d.len() < 2 + n {
        return None;
    }
    let v = d[2..2 + n].iter().fold(0usize, |a, b| (a << 8) | *b as usize);
    Some(2 + n + v)
}

pub(crate) fn crudas_de_bytes(bytes: &[u8], contrasena: Option<&str>) -> Result<Vec<FirmaCruda>, EngineError> {
    let pdf = copia(bytes, contrasena)?;
    Ok(crudas(&pdf, bytes))
}

/// Cantidad de certificados, respuestas OCSP y CRL del `/DSS`.
pub(crate) fn dss_cantidades(pdf: &PdfDocument) -> (usize, usize, usize) {
    let dss = pdf.catalog().ok().and_then(|c| c.get_dict("DSS").ok().flatten());
    let n = |k: &str| dss.as_ref().and_then(|d| d.get_dict(k).ok().flatten()).map(|a| a.len().unwrap_or(0)).unwrap_or(0);
    (n("Certs"), n("OCSPs"), n("CRLs"))
}

/// Agrega (o amplía) el `/DSS` del catálogo en una actualización incremental.
pub(crate) fn agregar_dss(
    bytes: &[u8],
    contrasena: Option<&str>,
    certs: &[Vec<u8>],
    ocsps: &[Vec<u8>],
    crls: &[Vec<u8>],
) -> Result<Vec<u8>, EngineError> {
    let mut pdf = copia(bytes, contrasena)?;
    let mut catalogo = pdf.catalog()?;
    let mut dss = match catalogo.get_dict("DSS")? {
        Some(d) if d.is_dict()? => d.copy_dict()?,
        _ => pdf.new_object_from_str("<< /Type /DSS >>")?,
    };
    for (clave, lista) in [("Certs", certs), ("OCSPs", ocsps), ("CRLs", crls)] {
        if lista.is_empty() {
            continue;
        }
        let mut arr = match dss.get_dict(clave)? {
            Some(a) if a.is_array()? => a.copy_array()?,
            _ => pdf.new_array()?,
        };
        for datos in lista {
            arr.array_push(pdf.add_stream(&Buffer::from_bytes(datos)?, None, false)?)?;
        }
        dss.dict_put(clave, arr)?;
    }
    let dss = pdf.add_object(&dss)?;
    catalogo.dict_put("DSS", dss)?;
    let mut opciones = PdfWriteOptions::default();
    opciones.set_incremental(true);
    let mut out = Vec::new();
    pdf.write_to_with_options(&mut out, opciones)?;
    if !out.starts_with(bytes) {
        return Err(EngineError::Internal("la actualización no conserva el original".into()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textos_pdf() {
        assert_eq!(texto_pdf("Ana (x)"), "(Ana \\(x\\))");
        assert_eq!(texto_pdf("José"), "<FEFF004A006F007300E9>");
        assert_eq!(decodificar_texto(&[0xFE, 0xFF, 0, 0x4A, 0, 0xE9]), "Jé");
    }

    #[test]
    fn largo_de_der() {
        assert_eq!(largo_der(&[0x30, 0x03, 1, 2, 3, 0, 0]), Some(5));
        assert_eq!(largo_der(&[0x30, 0x82, 0x01, 0x00]), Some(260));
        assert_eq!(largo_der(&[0x00]), None);
    }
}
