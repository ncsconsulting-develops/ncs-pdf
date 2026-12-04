// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! PDF de prueba generados en la propia prueba (sin archivos binarios en el repo).
#![allow(dead_code)]

use std::path::PathBuf;

/// Escapa un texto UTF-8 a una cadena literal PDF en WinAnsi (sirve para español: á é í ó ú ñ ü ¿ ¡).
fn cadena_winansi(texto: &str) -> Vec<u8> {
    let mut out = vec![b'('];
    for c in texto.chars() {
        let b = match c {
            '(' | ')' | '\\' => {
                out.push(b'\\');
                c as u8
            }
            c if (c as u32) < 0x80 => c as u8,
            c if (0xA0..=0xFF).contains(&(c as u32)) => c as u32 as u8,
            _ => b'?',
        };
        out.push(b);
    }
    out.push(b')');
    out
}

/// Arma un PDF a partir de objetos (sin el número): calcula el xref con los offsets reales.
fn armar_pdf(objetos: &[Vec<u8>], raiz: usize, extra_trailer: &str) -> Vec<u8> {
    let mut pdf = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, cuerpo) in objetos.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(cuerpo);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1).as_bytes());
    for o in offsets {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size {} /Root {raiz} 0 R {extra_trailer}>>\nstartxref\n{xref}\n%%EOF\n", objetos.len() + 1)
            .as_bytes(),
    );
    pdf
}

/// Objetos comunes: 1 catálogo, 2 árbol de páginas, 3 fuente; después, por página, (página, contenido).
fn objetos_paginas(paginas: &[&str], catalogo_extra: &str) -> Vec<Vec<u8>> {
    objetos_paginas_con(paginas, catalogo_extra, "")
}

/// Como `objetos_paginas`, con `pagina_extra` agregado al diccionario de cada página (p. ej. `/Rotate 90`).
fn objetos_paginas_con(paginas: &[&str], catalogo_extra: &str, pagina_extra: &str) -> Vec<Vec<u8>> {
    let n = paginas.len();
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    let mut objs = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalogo_extra}>>").into_bytes(),
        format!("<< /Type /Pages /Count {n} /Kids [{}] >>", kids.join(" ")).into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
    ];
    for (i, texto) in paginas.iter().enumerate() {
        let contenido_num = 5 + 2 * i;
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {contenido_num} 0 R {pagina_extra}>>"
            )
            .into_bytes(),
        );
        let mut flujo = b"BT /F1 24 Tf 72 720 Td ".to_vec();
        flujo.extend_from_slice(&cadena_winansi(texto));
        flujo.extend_from_slice(b" Tj ET");
        let mut obj = format!("<< /Length {} >>\nstream\n", flujo.len()).into_bytes();
        obj.extend_from_slice(&flujo);
        obj.extend_from_slice(b"\nendstream");
        objs.push(obj);
    }
    objs
}

/// PDF A4 (595×842) con una línea de texto por página.
pub fn pdf_con_texto(paginas: &[&str]) -> Vec<u8> {
    armar_pdf(&objetos_paginas(paginas, ""), 1, "")
}

/// PDF de 3 páginas con índice: «Uno»→0, «Dos»→1 (con hijo «Dos.a»→1).
pub fn pdf_con_indice() -> Vec<u8> {
    let mut objs = objetos_paginas(&["uno", "dos", "tres"], "/Outlines 10 0 R ");
    // páginas: 4, 6, 8. Índice: 10 raíz, 11 «Uno», 12 «Dos», 13 «Dos.a».
    objs.push(b"<< /Type /Outlines /First 11 0 R /Last 12 0 R /Count 3 >>".to_vec());
    objs.push(b"<< /Title (Uno) /Parent 10 0 R /Next 12 0 R /Dest [4 0 R /Fit] >>".to_vec());
    objs.push(b"<< /Title (Dos) /Parent 10 0 R /Prev 11 0 R /First 13 0 R /Last 13 0 R /Count 1 /Dest [6 0 R /Fit] >>".to_vec());
    objs.push(b"<< /Title (Dos.a) /Parent 12 0 R /Dest [6 0 R /Fit] >>".to_vec());
    armar_pdf(&objs, 1, "")
}

/// PDF de una página cifrado con AES-256 y contraseña de apertura `user`.
pub fn pdf_cifrado(texto: &str, user: &str) -> Vec<u8> {
    use mupdf::pdf::{Encryption, PdfDocument, PdfWriteOptions};
    let doc = PdfDocument::from_bytes(&pdf_con_texto(&[texto])).expect("fixture");
    let mut opciones = PdfWriteOptions::default();
    opciones.set_encryption(Encryption::Aes256).set_user_password(user).set_owner_password("propietario");
    let mut salida = Vec::new();
    doc.write_to_with_options(&mut salida, opciones).expect("cifrar");
    salida
}

/// Escribe `bytes` en una carpeta temporal que vive mientras viva el `TempDir` devuelto.
pub fn escribir_tmp(nombre: &str, bytes: &[u8]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let ruta = dir.path().join(nombre);
    if let Some(padre) = ruta.parent() {
        std::fs::create_dir_all(padre).expect("carpeta");
    }
    std::fs::write(&ruta, bytes).expect("escribir");
    (dir, ruta)
}

/// PDF A4 de una página con `/Rotate grados` y el texto «girada».
pub fn pdf_rotado(grados: i32) -> Vec<u8> {
    armar_pdf(&objetos_paginas_con(&["girada"], "", &format!("/Rotate {grados} ")), 1, "")
}

/// PDF de una página con un campo de firma digital (vacío) en el AcroForm.
pub fn pdf_con_campo_firma() -> Vec<u8> {
    // 1 catálogo, 2 páginas, 3 fuente, 4 página, 5 contenido, 6 campo de firma.
    let mut objs = objetos_paginas(&["contrato"], "/AcroForm << /Fields [6 0 R] /SigFlags 3 >> ");
    objs.push(b"<< /FT /Sig /T (Firma1) /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /P 4 0 R /F 132 >>".to_vec());
    armar_pdf(&objs, 1, "")
}

/// PDF de `n` páginas que comparten un mismo recurso grande (un XObject de formulario de ~`kb` KB).
pub fn pdf_con_recurso_compartido(n: usize, kb: usize) -> Vec<u8> {
    // 1 catálogo, 2 páginas, 3 fuente, 4 recurso compartido; luego (página, contenido) por página.
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 5 + 2 * i)).collect();
    let mut grande = String::from("% recurso compartido\n");
    let mut x: u32 = 12345;
    while grande.len() < kb * 1024 {
        x = x.wrapping_mul(1103515245).wrapping_add(12345);
        grande.push_str(&format!("% {x:08x}\n"));
    }
    let mut objs = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Count {n} /Kids [{}] >>", kids.join(" ")).into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        format!("<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length {} >>\nstream\n{grande}\nendstream", grande.len()).into_bytes(),
    ];
    for i in 0..n {
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> /XObject << /X1 4 0 R >> >> /Contents {} 0 R >>",
                6 + 2 * i
            )
            .into_bytes(),
        );
        let flujo = format!("BT /F1 24 Tf 72 720 Td (p{i}) Tj ET /X1 Do");
        objs.push(format!("<< /Length {} >>\nstream\n{flujo}\nendstream", flujo.len()).into_bytes());
    }
    armar_pdf(&objs, 1, "")
}

/// PDF de una página con una anotación de texto (nota) en `/Annots`.
pub fn pdf_con_anotacion() -> Vec<u8> {
    // 1 catálogo, 2 páginas, 3 fuente, 4 página, 5 contenido, 6 anotación.
    let mut objs = objetos_paginas_con(&["con nota"], "", "/Annots [6 0 R] ");
    objs.push(b"<< /Type /Annot /Subtype /Text /Rect [100 100 120 120] /Contents (hola) /P 4 0 R >>".to_vec());
    armar_pdf(&objs, 1, "")
}

/// PDF de 3 páginas con todo lo que un documento real trae, para probar que organizar lo conserva bien
/// (y que no deja restos de las páginas quitadas):
/// - Páginas «uno», «dos-secreto», «tres»; `/Resources` y `/MediaBox` heredados del árbol de páginas.
/// - Índice: Cap1→p0, Cap2→p1, Cap3→destino con nombre «n3» (p2).
/// - Destinos con nombre: n2→p1, n3→p2. `/OpenAction` a p1.
/// - En p0: enlace a «n2» (p1), enlace GoTo explícito a p2, una nota «nota-uno», campo «campo1»=«valor-uno».
/// - En p1: campo «campo2»=«secreto-campo».
/// - Árbol de estructura que apunta a p1, `/MarkInfo` y `/PageLabels`.
pub fn pdf_completo() -> Vec<u8> {
    let contenido = |t: &str| {
        let f = format!("BT /F1 24 Tf 72 720 Td ({t}) Tj ET");
        format!("<< /Length {} >>\nstream\n{f}\nendstream", f.len()).into_bytes()
    };
    let objs: Vec<Vec<u8>> = vec![
        // 1
        b"<< /Type /Catalog /Pages 2 0 R /Outlines 10 0 R /Names << /Dests 14 0 R >> /AcroForm << /Fields [18 0 R 19 0 R] /DA (/Helv 0 Tf 0 g) /NeedAppearances true >> /StructTreeRoot 20 0 R /MarkInfo << /Marked true >> /PageLabels << /Nums [0 << /S /r >>] >> /OpenAction [6 0 R /Fit] >>".to_vec(),
        // 2
        b"<< /Type /Pages /Count 3 /Kids [4 0 R 6 0 R 8 0 R] /Resources << /Font << /F1 3 0 R >> >> /MediaBox [0 0 595 842] >>".to_vec(),
        // 3
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        // 4, 5
        b"<< /Type /Page /Parent 2 0 R /Contents 5 0 R /Annots [15 0 R 16 0 R 17 0 R 18 0 R] >>".to_vec(),
        contenido("uno"),
        // 6, 7
        b"<< /Type /Page /Parent 2 0 R /Contents 7 0 R /Annots [19 0 R] /StructParents 0 >>".to_vec(),
        contenido("dos-secreto"),
        // 8, 9
        b"<< /Type /Page /Parent 2 0 R /Contents 9 0 R >>".to_vec(),
        contenido("tres"),
        // 10-13: índice
        b"<< /Type /Outlines /First 11 0 R /Last 13 0 R /Count 3 >>".to_vec(),
        b"<< /Title (Cap1) /Parent 10 0 R /Next 12 0 R /Dest [4 0 R /Fit] >>".to_vec(),
        b"<< /Title (Cap2) /Parent 10 0 R /Prev 11 0 R /Next 13 0 R /Dest [6 0 R /Fit] >>".to_vec(),
        b"<< /Title (Cap3) /Parent 10 0 R /Prev 12 0 R /Dest (n3) >>".to_vec(),
        // 14: árbol de nombres de destinos
        b"<< /Names [(n2) [6 0 R /Fit] (n3) << /D [8 0 R /Fit] >>] >>".to_vec(),
        // 15-19: anotaciones
        b"<< /Type /Annot /Subtype /Link /Rect [72 600 200 620] /Dest (n2) /P 4 0 R >>".to_vec(),
        b"<< /Type /Annot /Subtype /Link /Rect [72 500 200 520] /A << /S /GoTo /D [8 0 R /Fit] >> /P 4 0 R >>".to_vec(),
        b"<< /Type /Annot /Subtype /Text /Rect [300 700 320 720] /Contents (nota-uno) /P 4 0 R >>".to_vec(),
        b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (campo1) /V (valor-uno) /Rect [72 400 300 420] /P 4 0 R >>".to_vec(),
        b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (campo2) /V (secreto-campo) /Rect [72 400 300 420] /P 6 0 R >>".to_vec(),
        // 20, 21: estructura
        b"<< /Type /StructTreeRoot /K [21 0 R] >>".to_vec(),
        b"<< /Type /StructElem /S /P /P 20 0 R /Pg 6 0 R /K 0 >>".to_vec(),
    ];
    armar_pdf(&objs, 1, "")
}

fn flujo(datos: &str) -> Vec<u8> {
    format!("<< /Length {} >>\nstream\n{datos}\nendstream", datos.len()).into_bytes()
}

/// PDF de 2 páginas con las trampas que pueden dejar la página 2 («secreto-p1») dentro de un extracto de la 1:
/// - en p0: enlace GoTo a p0 con `/Next` a p1; una nota cuyo `/P` apunta a p1; un botón «ir» con GoTo a p1;
/// - formulario con `/XFA` («xfa-secreto»), `/Perms` (UR3), un adjunto («adjunto-secreto»);
/// - `/OpenAction` directo con destino con nombre «n0» (p0).
pub fn pdf_trampas() -> Vec<u8> {
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [10 0 R] /XFA [(datasets) 11 0 R] >> /Perms << /UR3 12 0 R >> /Names << /EmbeddedFiles << /Names [(a.txt) 13 0 R] >> /Dests 15 0 R >> /OpenAction << /S /GoTo /D (n0) >> >>".to_vec(),
        b"<< /Type /Pages /Count 2 /Kids [4 0 R 6 0 R] >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents 5 0 R /Annots [8 0 R 9 0 R 10 0 R] >>".to_vec(),
        flujo("BT /F1 24 Tf 72 720 Td (guardar) Tj ET"),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents 7 0 R >>".to_vec(),
        flujo("BT /F1 24 Tf 72 720 Td (secreto-p1) Tj ET"),
        b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo /D [4 0 R /Fit] /Next << /S /GoTo /D [6 0 R /Fit] >> >> /P 4 0 R >>".to_vec(),
        b"<< /Type /Annot /Subtype /Text /Rect [20 20 30 30] /Contents (nota) /P 6 0 R >>".to_vec(),
        b"<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (ir) /Rect [40 40 90 60] /A << /S /GoTo /D [6 0 R /Fit] >> /P 4 0 R >>".to_vec(),
        flujo("<xfa:datasets>xfa-secreto</xfa:datasets>"),
        b"<< /Type /Sig /Filter /Adobe.PPKLite /Reference [] >>".to_vec(),
        b"<< /Type /Filespec /F (a.txt) /EF << /F 14 0 R >> >>".to_vec(),
        flujo("adjunto-secreto"),
        b"<< /Names [(n0) [4 0 R /Fit]] >>".to_vec(),
    ];
    armar_pdf(&objs, 1, "")
}

/// PDF de una página con un campo de texto «campo» y `/DR` con la fuente `/{fuente}`.
pub fn pdf_con_dr(fuente: &str) -> Vec<u8> {
    let objs: Vec<Vec<u8>> = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DR << /Font << /{fuente} 3 0 R >> >> /DA (/{fuente} 0 Tf 0 g) >> >>").into_bytes(),
        b"<< /Type /Pages /Count 1 /Kids [4 0 R] >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Annots [5 0 R] >>".to_vec(),
        format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T (campo-{fuente}) /Rect [0 0 100 20] /P 4 0 R /DA (/{fuente} 0 Tf 0 g) >>").into_bytes(),
    ];
    armar_pdf(&objs, 1, "")
}

/// PDF de 2 páginas que son el mismo objeto de página (algunos generadores reutilizan la hoja en blanco).
pub fn pdf_pagina_compartida() -> Vec<u8> {
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Count 2 /Kids [4 0 R 4 0 R] >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 5 0 R /Resources << /Font << /F1 3 0 R >> >> >>".to_vec(),
        flujo("BT /F1 24 Tf 72 720 Td (blanca) Tj ET"),
    ];
    armar_pdf(&objs, 1, "")
}

/// PDF con contraseña de propietario solamente (abre sin pedir nada, pero tiene restricciones).
pub fn pdf_solo_propietario() -> Vec<u8> {
    use mupdf::pdf::{Encryption, PdfDocument, PdfWriteOptions};
    let doc = PdfDocument::from_bytes(&pdf_con_texto(&["restringido"])).expect("fixture");
    let mut o = PdfWriteOptions::default();
    o.set_encryption(Encryption::Aes256).set_owner_password("propietario");
    let mut salida = Vec::new();
    doc.write_to_with_options(&mut salida, o).expect("cifrar");
    salida
}

/// PDF de una página A4 con `contenido` como flujo (fuente Helvetica WinAnsi en `/F1`), `pagina_extra` en el
/// diccionario de la página, `catalogo_extra` en el catálogo y objetos extra desde el número 6
/// (1 catálogo, 2 páginas, 3 fuente, 4 página, 5 contenido).
pub fn pdf_una_pagina(contenido: &str, pagina_extra: &str, catalogo_extra: &str, extra: &[&str]) -> Vec<u8> {
    let caja = if pagina_extra.contains("/MediaBox") { "" } else { "/MediaBox [0 0 595 842] " };
    let mut objs = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalogo_extra}>>").into_bytes(),
        b"<< /Type /Pages /Count 1 /Kids [4 0 R] >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R {caja}/Resources << /Font << /F1 3 0 R >> >> /Contents 5 0 R {pagina_extra}>>").into_bytes(),
        flujo(contenido),
    ];
    objs.extend(extra.iter().map(|o| o.as_bytes().to_vec()));
    armar_pdf(&objs, 1, "")
}

/// Como `pdf_una_pagina`, con `fuentes` como contenido del diccionario `/Font` de la página (p. ej.
/// `/F1 3 0 R /F2 6 0 R`; el objeto 3 es Helvetica WinAnsi) y objetos extra desde el número 6.
pub fn pdf_una_pagina_fuentes(contenido: &str, fuentes: &str, pagina_extra: &str, extra: &[&str]) -> Vec<u8> {
    let mut objs = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Count 1 /Kids [4 0 R] >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << {fuentes} >> >> /Contents 5 0 R {pagina_extra}>>")
            .into_bytes(),
        flujo(contenido),
    ];
    objs.extend(extra.iter().map(|o| o.as_bytes().to_vec()));
    armar_pdf(&objs, 1, "")
}

/// Contenido de un contrato con lugares de firma de todo tipo (coordenadas PDF, A4):
/// - línea de guiones en (72, 642) con «Firma del trabajador» y un RUT debajo;
/// - «Firma: ____________» en (330, 642);
/// - «p.p. Empresa Ltda.» sola en (330, 400);
/// - un párrafo que dice «La firma de este contrato…» en (72, 300) (no es un lugar);
/// - «Observaciones: ______________» en (72, 200) (no identifica a nadie: no es un lugar).
pub const CONTENIDO_CONTRATO: &str = "BT /F1 16 Tf 72 780 Td (Contrato de trabajo) Tj ET \
BT /F1 12 Tf 72 642 Td (______________________) Tj ET \
BT /F1 10 Tf 72 628 Td (Firma del trabajador) Tj ET \
BT /F1 10 Tf 72 614 Td (RUT: 12.345.678-9) Tj ET \
BT /F1 12 Tf 330 642 Td (Firma: ____________) Tj ET \
BT /F1 10 Tf 330 400 Td (p.p. Empresa Ltda.) Tj ET \
BT /F1 10 Tf 72 300 Td (La firma de este contrato obliga a las partes a cumplir todas sus clausulas.) Tj ET \
BT /F1 12 Tf 72 200 Td (Observaciones: ______________) Tj ET";

/// Contrato de una página con lugares de firma (ver `CONTENIDO_CONTRATO`).
pub fn pdf_para_firmar() -> Vec<u8> {
    pdf_una_pagina(CONTENIDO_CONTRATO, "", "", &[])
}

/// Diccionario de firma digital de prueba (no criptográfica: alcanza para que el PDF «esté firmado»).
const SIG_FALSA: &str = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached /ByteRange [0 10 20 30] /Contents <3082000000> /M (D:20261204120000Z) >>";

/// Una página con dos campos de firma: uno vacío en [300 100 500 150] y otro ya firmado en [50 100 250 150].
/// `pagina_extra` permite rotarla (`/Rotate 90`).
pub fn pdf_con_campos_de_firma(pagina_extra: &str) -> Vec<u8> {
    pdf_una_pagina(
        "BT /F1 12 Tf 72 720 Td (Acuerdo) Tj ET",
        &format!("/Annots [6 0 R 7 0 R] {pagina_extra}"),
        "/AcroForm << /Fields [6 0 R 7 0 R] /SigFlags 3 >> ",
        &[
            "<< /FT /Sig /T (Firma cliente) /Type /Annot /Subtype /Widget /Rect [300 100 500 150] /P 4 0 R /F 4 >>",
            "<< /FT /Sig /T (Firma empresa) /Type /Annot /Subtype /Widget /Rect [50 100 250 150] /P 4 0 R /F 4 /V 8 0 R >>",
            SIG_FALSA,
        ],
    )
}

/// Contrato de 3 páginas (texto «hoja 1», «hoja 2», «hoja 3») sin firmas digitales.
pub fn pdf_tres_hojas() -> Vec<u8> {
    pdf_con_texto(&["hoja 1", "hoja 2", "hoja 3"])
}

/// PNG RGBA de `w`×`h`: negro opaco, salvo un borde de `borde` píxeles transparente.
pub fn png_prueba(w: u32, h: u32, borde: u32) -> Vec<u8> {
    let mut datos = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let dentro = x >= borde && y >= borde && x + borde < w && y + borde < h;
            datos.extend_from_slice(if dentro { &[0, 0, 0, 255] } else { &[255, 255, 255, 0] });
        }
    }
    let mut salida = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut salida, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&datos).unwrap();
    }
    salida
}

/// Página dibujada (escala 1) como (ancho, alto, píxeles RGB).
pub fn pixeles(m: &ncs_pdf_core::Engine, id: ncs_pdf_core::DocId, pagina: u32) -> (u32, u32, Vec<u8>) {
    let p = m.render(id, pagina, 1.0).unwrap();
    let dec = png::Decoder::new(std::io::Cursor::new(p.png));
    let mut lector = dec.read_info().unwrap();
    let mut buf = vec![0; lector.output_buffer_size().unwrap()];
    let info = lector.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

/// Fracción de píxeles oscuros (< 80 en los tres canales) dentro de [x0, x1) × [y0, y1) (en píxeles).
pub fn oscuro(img: &(u32, u32, Vec<u8>), x0: u32, y0: u32, x1: u32, y1: u32) -> f32 {
    let (w, _h, px) = img;
    let mut n = 0;
    let mut total = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * w + x) * 3) as usize;
            total += 1;
            if px[i] < 80 && px[i + 1] < 80 && px[i + 2] < 80 {
                n += 1;
            }
        }
    }
    n as f32 / total.max(1) as f32
}

/// `qpdf --check` del archivo, si qpdf está instalado (Homebrew). Devuelve `None` si no está.
pub fn qpdf_check(ruta: &std::path::Path) -> Option<(bool, String)> {
    let qpdf = ["/opt/homebrew/bin/qpdf", "/usr/local/bin/qpdf", "/usr/bin/qpdf"].into_iter().find(|p| std::path::Path::new(p).exists())?;
    let out = std::process::Command::new(qpdf).arg("--check").arg(ruta).output().ok()?;
    let texto = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    Some((out.status.code() == Some(0), texto))
}

/// Los bytes del PDF con todos los flujos descomprimidos y sin flujos de objetos (`qpdf --qdf
/// --object-streams=disable`), para buscar texto que un flujo comprimido escondería. `None` si qpdf no está.
pub fn descomprimido(ruta: &std::path::Path) -> Option<Vec<u8>> {
    let qpdf = ["/opt/homebrew/bin/qpdf", "/usr/local/bin/qpdf", "/usr/bin/qpdf"].into_iter().find(|p| std::path::Path::new(p).exists())?;
    let dir = tempfile::tempdir().expect("tempdir");
    let salida = dir.path().join("qdf.pdf");
    let out = std::process::Command::new(qpdf)
        .args(["--qdf", "--object-streams=disable", "--decode-level=all"])
        .arg(ruta)
        .arg(&salida)
        .output()
        .ok()?;
    // 0: bien; 3: con advertencias (el archivo se escribió igual).
    assert!(matches!(out.status.code(), Some(0 | 3)), "qpdf --qdf falló: {}", String::from_utf8_lossy(&out.stderr));
    Some(std::fs::read(&salida).expect("salida de qpdf"))
}

/// Cuántas veces aparece `aguja` en `bytes`.
pub fn contar(bytes: &[u8], aguja: &[u8]) -> usize {
    bytes.windows(aguja.len()).filter(|w| *w == aguja).count()
}

/// JPG de 60×30 (RGB, sin alfa): fondo blanco y una barra negra en x 10–49, y 10–19. Hecho con AppKit.
pub fn jpg_prueba() -> Vec<u8> {
    let hex: String = [
    "ffd8ffe000104a46494600010100004800480000ffe100404578696600004d4d002a00000008000187690004000000010000",
    "001a000000000002a0020004000000010000003ca0030004000000010000001e00000000ffed003850686f746f73686f7020",
    "332e30003842494d04040000000000003842494d0425000000000010d41d8cd98f00b204e9800998ecf8427effc000110800",
    "1e003c03011100021101031101ffc4001f0000010501010101010100000000000000000102030405060708090a0bffc400b5",
    "100002010303020403050504040000017d01020300041105122131410613516107227114328191a1082342b1c11552d1f024",
    "33627282090a161718191a25262728292a3435363738393a434445464748494a535455565758595a636465666768696a7374",
    "75767778797a838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9ca",
    "d2d3d4d5d6d7d8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9faffc4001f0100030101010101010101010000000000",
    "000102030405060708090a0bffc400b511000201020404030407050404000102770001020311040521310612415107617113",
    "22328108144291a1b1c109233352f0156272d10a162434e125f11718191a262728292a35363738393a434445464748494a53",
    "5455565758595a636465666768696a737475767778797a82838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aa",
    "b2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae2e3e4e5e6e7e8e9eaf2f3f4f5f6f7f8f9faffdb004300",
    "0101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101",
    "0101010101010101010101010101ffdb00430101010101010101010101010101010101010101010101010101010101010101",
    "010101010101010101010101010101010101010101010101010101010101010101ffdd00040008ffda000c03010002110311",
    "003f00fefe2800a002800a002800a002800a00ffd0fefe2803fce13fe0bd5ff05eaff82b0fec5dff000561fdab3f668fd9a3",
    "f6acff00856bf04be1b7fc28cff842bc15ff000a33f66cf18ff62ffc263fb36fc1ef1f788ffe2a3f1ffc1df14f8b751fed1f",
    "16f8a75ed5bfe26daf5ffd8fedff0060b0fb2e996b65656e01f901ff001146ff00c175ff00e8f9bff359bf63bffe87da003f",
    "e228dff82ebffd1f37fe6b37ec77ff00d0fb4007fc451bff0005d7ff00a3e6ff00cd66fd8eff00fa1f6800ff0088a37fe0ba",
    "ff00f47cdff9acdfb1dfff0043ed007fa3e7fc1057f6a3f8edfb68ff00c127bf653fda5ff697f1cffc2caf8dbf127fe179ff",
    "00c26be35ff8467c1de0efedaff843bf692f8c3e01f0e7fc539e00f0f785bc25a77f67784bc2da0e93ff00129d06c3ed9f60",
    "fb7dff00dab53babdbdb800fd7ea00ffd1fefe2803f902ff0082a3ff00c1a95ff0f28fdbafe39fedabff000de9ff000a5ffe",
    "1747fc2b2ff8b69ff0cbbff0b17fe11aff008575f07be1f7c27ff91cbfe1a23c0bfdb1fdb1ff000827f6ff00fc8aba5ff67f",
    "f6aff657fa6fd87fb4af403e00ff008818bfeb28bff9a4ff00fe56b4007fc40c5ff5945ffcd27fff002b5a003fe2062ffaca",
    "2ffe693fff0095ad001ff10317fd6517ff00349fff00cad6803fafdff825c7ec31ff000ed7fd853e067ec55ff0b47fe1747f",
    "c297ff00859bff00172ffe109ff8575ff092ff00c2c5f8c3f107e2c7fc89bff096f8ebfb1ffb1ffe13bfec0ff91ab54fed0f",
    "ecafed5ff42fb77f66d9007dff00401fffd2fefe2800a002800a002800a002800a00ffd9",
    ]
    .concat();
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
}

/// PDF A4 de varias páginas: cada una con su flujo de contenido (fuente Helvetica WinAnsi en `/F1`).
pub fn pdf_varias_paginas(contenidos: &[&str]) -> Vec<u8> {
    let n = contenidos.len();
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    let mut objs = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Count {n} /Kids [{}] >>", kids.join(" ")).into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
    ];
    for (i, c) in contenidos.iter().enumerate() {
        objs.push(
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", 5 + 2 * i)
                .into_bytes(),
        );
        objs.push(flujo(c));
    }
    armar_pdf(&objs, 1, "")
}

/// PNG RGBA de `w`×`h`: la mitad izquierda negra opaca y la derecha transparente (para ver hacia dónde gira).
pub fn png_mitad(w: u32, h: u32) -> Vec<u8> {
    let mut datos = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..h {
        for x in 0..w {
            datos.extend_from_slice(if x < w / 2 { &[0, 0, 0, 255] } else { &[255, 255, 255, 0] });
        }
    }
    let mut salida = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut salida, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&datos).unwrap();
    }
    salida
}

/// Como `pdf_una_pagina`, con `recursos` como contenido del diccionario `/Resources` de la página (p. ej.
/// `/Font << /F1 3 0 R >> /XObject << /Im1 6 0 R >>`; el objeto 3 es Helvetica WinAnsi) y objetos extra desde el 6.
pub fn pdf_una_pagina_recursos(contenido: &str, recursos: &str, pagina_extra: &str, extra: &[&str]) -> Vec<u8> {
    let mut objs = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Count 1 /Kids [4 0 R] >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << {recursos} >> /Contents 5 0 R {pagina_extra}>>")
            .into_bytes(),
        flujo(contenido),
    ];
    objs.extend(extra.iter().map(|o| o.as_bytes().to_vec()));
    armar_pdf(&objs, 1, "")
}

/// Imagen de 2 × 2 píxeles negros (gris, sin comprimir), para dibujarla estirada con `cm`.
pub const IMAGEN_NEGRA: &str =
    "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode /Length 9 >>\nstream\n00000000>\nendstream";

/// PDF de una página con `texto` escrito con una letra compuesta recortada, como la que dejan Word o LibreOffice:
/// Type0 `Identity-H` (Noto Sans incrustada, llamada `ABCDEF+NotoSans`) con un `/ToUnicode` que solo tiene los
/// caracteres de `texto`, sin el espacio (las palabras se separan moviendo la posición, como hacen algunos
/// generadores). El texto va en (72, 700) a 14 pt con el recurso `/F2`; `/F1` es Helvetica.
pub fn pdf_fuente_recortada(texto: &str) -> Vec<u8> {
    use mupdf::pdf::{PdfDocument, PdfWriteOptions};
    use mupdf::Font;
    let datos = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/fuentes/NotoSans-Regular.ttf")).expect("Noto Sans");
    let letra = Font::from_bytes("NotoSans", &datos).expect("letra");
    let cid = |c: char| letra.encode_character(c as i32).expect("glifo");
    let palabras: Vec<String> =
        texto.split(' ').map(|p| format!("<{}>", p.chars().map(|c| format!("{:04X}", cid(c))).collect::<String>())).collect();
    let contenido = format!("BT /F2 14 Tf 72 700 Td [{}] TJ ET", palabras.join(" -260 "));
    let mut doc = PdfDocument::from_bytes(&pdf_una_pagina(&contenido, "", "", &[])).expect("base");
    let mut fuente = doc.add_font(&letra).expect("Type0");
    let caracteres: std::collections::BTreeSet<char> = texto.chars().filter(|c| *c != ' ').collect();
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /Parcial def /CMapType 2 def\n\
         1 begincodespacerange <0000> <FFFF> endcodespacerange\n",
    );
    cmap += &format!("{} beginbfchar\n", caracteres.len());
    for c in caracteres {
        cmap += &format!("<{:04X}> <{:04X}>\n", cid(c), c as u32);
    }
    cmap += "endbfchar endcmap CMapName currentdict /CMap defineresource pop end end";
    let mut tu = doc.add_object(&doc.new_dict().unwrap()).unwrap();
    tu.write_stream_string(&cmap).unwrap();
    fuente.dict_put("ToUnicode", tu).unwrap();
    fuente.dict_put("BaseFont", doc.new_name("ABCDEF+NotoSans").unwrap()).unwrap();
    let mut desc = fuente.get_dict("DescendantFonts").unwrap().unwrap().get_array(0).unwrap().unwrap();
    desc.dict_put("BaseFont", doc.new_name("ABCDEF+NotoSans").unwrap()).unwrap();
    let pagina = doc.find_page(0).unwrap();
    let mut fuentes = pagina.get_dict("Resources").unwrap().unwrap().get_dict("Font").unwrap().unwrap();
    fuentes.dict_put("F2", fuente).unwrap();
    let mut salida = Vec::new();
    doc.write_to_with_options(&mut salida, PdfWriteOptions::default()).expect("escribir");
    salida
}

/// Texto de todas las páginas según MuPDF.
pub fn texto_mupdf(bytes: &[u8]) -> String {
    use mupdf::pdf::PdfDocument;
    let doc = PdfDocument::from_bytes(bytes).expect("abrir");
    let mut out = String::new();
    for i in 0..doc.page_count().unwrap() {
        let tp = doc.load_page(i).unwrap().to_text_page(mupdf::TextPageFlags::empty()).unwrap();
        out.push_str(&tp.to_text().unwrap());
        out.push('\n');
    }
    out
}

/// Texto según `pdftotext` (poppler), si está instalado.
pub fn texto_poppler(ruta: &std::path::Path) -> Option<String> {
    let exe = ["/opt/homebrew/bin/pdftotext", "/usr/local/bin/pdftotext", "/usr/bin/pdftotext"].into_iter().find(|p| std::path::Path::new(p).exists())?;
    let out = std::process::Command::new(exe).arg(ruta).arg("-").output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Salida de `pdffonts` (poppler), si está instalado.
pub fn pdffonts(ruta: &std::path::Path) -> Option<String> {
    let exe = ["/opt/homebrew/bin/pdffonts", "/usr/local/bin/pdffonts", "/usr/bin/pdffonts"].into_iter().find(|p| std::path::Path::new(p).exists())?;
    let out = std::process::Command::new(exe).arg(ruta).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// PDF etiquetado de dos páginas con texto alternativo por todos lados (A4). Página 0: «Cuenta 0042-7781-9930» en
/// (72, 730) marcado con `/ActualText` en el contenido y en su elemento de estructura (igual al texto, el caso en que
/// MuPDF lo recorta), «Texto publico» en (72, 600) y «Otro» en (72, 500) con sus propiedades en `/Properties` y una
/// expansión `/E`. Página 1: «Hoja dos», una figura con `/Alt` y `/ActualText` en el contenido y en la estructura
/// (control: nadie la toca).
pub fn pdf_etiquetado() -> Vec<u8> {
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 9 0 R /MarkInfo << /Marked true >> >>".to_vec(),
        b"<< /Type /Pages /Count 2 /Kids [4 0 R 6 0 R] >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> /Properties << /Pr0 13 0 R >> >> /Contents 5 0 R /StructParents 0 >>".to_vec(),
        flujo(
            "/Span <</MCID 0 /ActualText (Cuenta SECRETO-EN-CONTENIDO 0042-7781-9930)>> BDC BT /F1 12 Tf 72 730 Td (Cuenta 0042-7781-9930) Tj ET EMC \
             /P <</MCID 1>> BDC BT /F1 12 Tf 72 600 Td (Texto publico) Tj ET EMC \
             /Span /Pr0 BDC BT /F1 12 Tf 72 500 Td (Otro) Tj ET EMC",
        ),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents 7 0 R /StructParents 1 >>".to_vec(),
        flujo("/Figure <</MCID 0 /Alt (ALT-CONTENIDO-HOJA-DOS)>> BDC BT /F1 12 Tf 72 730 Td (Hoja dos) Tj ET EMC"),
        b"<< >>".to_vec(),
        b"<< /Type /StructTreeRoot /K [10 0 R 11 0 R 12 0 R 14 0 R] /ParentTree << /Nums [0 [10 0 R 11 0 R 12 0 R] 1 [14 0 R]] >> /ParentTreeNextKey 2 >>".to_vec(),
        b"<< /Type /StructElem /S /Span /P 9 0 R /Pg 4 0 R /K 0 /ActualText (Cuenta 0042-7781-9930) >>".to_vec(),
        b"<< /Type /StructElem /S /P /P 9 0 R /Pg 4 0 R /K 1 /Alt (Alternativo de la hoja uno) >>".to_vec(),
        b"<< /Type /StructElem /S /Span /P 9 0 R /Pg 4 0 R /K 2 /E (EXPANSION-SECRETA) >>".to_vec(),
        b"<< /MCID 2 /ActualText (SECRETO-EN-PROPIEDADES) >>".to_vec(),
        b"<< /Type /StructElem /S /Figure /P 9 0 R /Pg 6 0 R /K 0 /Alt (ALT-ESTRUCTURA-HOJA-DOS) /ActualText (AT-ESTRUCTURA-HOJA-DOS) >>".to_vec(),
    ];
    armar_pdf(&objs, 1, "")
}

/// Imagen RGB de `w`×`h`: mitad izquierda roja y mitad derecha blanca (para ver hacia dónde queda cada lado).
fn rgb_mitad_roja(w: u32, h: u32) -> Vec<u8> {
    let mut v = Vec::with_capacity((w * h * 3) as usize);
    for _ in 0..h {
        for x in 0..w {
            v.extend_from_slice(if x < w / 2 { &[255, 0, 0] } else { &[255, 255, 255] });
        }
    }
    v
}

/// PNG RGB de `w`×`h` (izquierda roja), sin resolución declarada.
pub fn png(w: u32, h: u32) -> Vec<u8> {
    png_con_resolucion(w, h, None)
}

/// PNG RGB de `w`×`h` (izquierda roja) con `pHYs` de `ppp` puntos por pulgada.
pub fn png_con_resolucion(w: u32, h: u32, ppp: Option<u32>) -> Vec<u8> {
    let mut salida = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut salida, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        if let Some(ppp) = ppp {
            let ppm = (ppp as f64 / 0.0254).round() as u32;
            enc.set_pixel_dims(Some(png::PixelDimensions { xppu: ppm, yppu: ppm, unit: png::Unit::Meter }));
        }
        enc.write_header().unwrap().write_image_data(&rgb_mitad_roja(w, h)).unwrap();
    }
    salida
}

/// JPG de `w`×`h` (izquierda roja), sin EXIF.
pub fn jpg(w: u32, h: u32) -> Vec<u8> {
    let mut salida = Vec::new();
    jpeg_encoder::Encoder::new(&mut salida, 95)
        .encode(&rgb_mitad_roja(w, h), w as u16, h as u16, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    salida
}

/// JPG de `w`×`h` (izquierda roja) con un segmento APP1 `Exif` que declara la orientación `o` (1–8).
pub fn jpg_con_orientacion(w: u32, h: u32, o: u16) -> Vec<u8> {
    let base = jpg(w, h);
    let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08".to_vec();
    exif.extend_from_slice(&1u16.to_be_bytes()); // una etiqueta
    exif.extend_from_slice(&0x0112u16.to_be_bytes()); // Orientation
    exif.extend_from_slice(&3u16.to_be_bytes()); // SHORT
    exif.extend_from_slice(&1u32.to_be_bytes());
    exif.extend_from_slice(&o.to_be_bytes());
    exif.extend_from_slice(&[0, 0]);
    exif.extend_from_slice(&0u32.to_be_bytes()); // sin más IFD
    let mut salida = base[..2].to_vec();
    salida.extend_from_slice(&[0xFF, 0xE1]);
    salida.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    salida.extend_from_slice(&exif);
    salida.extend_from_slice(&base[2..]);
    salida
}

/// TIFF sin comprimir de dos páginas (dos IFD): 8×4 y 4×8, RGB de 8 bits, grises distintos.
pub fn tiff_de_dos_paginas() -> Vec<u8> {
    fn entrada(sal: &mut Vec<u8>, etiqueta: u16, tipo: u16, valor: u32) {
        sal.extend_from_slice(&etiqueta.to_le_bytes());
        sal.extend_from_slice(&tipo.to_le_bytes());
        sal.extend_from_slice(&1u32.to_le_bytes());
        if tipo == 3 {
            sal.extend_from_slice(&(valor as u16).to_le_bytes());
            sal.extend_from_slice(&[0, 0]);
        } else {
            sal.extend_from_slice(&valor.to_le_bytes());
        }
    }
    let mut t = b"II\x2a\0\x08\0\0\0".to_vec();
    let paginas = [(8u32, 4u32, 0x40u8), (4, 8, 0xC0)];
    for (k, (w, h, gris)) in paginas.iter().enumerate() {
        let inicio = t.len() as u32;
        let n_etiquetas = 10u16;
        let fin_ifd = inicio + 2 + n_etiquetas as u32 * 12 + 4;
        let bits = fin_ifd; // 3 SHORT (6 bytes)
        let pixeles = bits + 6;
        let siguiente = pixeles + w * h * 3;
        t.extend_from_slice(&n_etiquetas.to_le_bytes());
        entrada(&mut t, 256, 4, *w); // ImageWidth
        entrada(&mut t, 257, 4, *h); // ImageLength
        entrada(&mut t, 258, 3, bits); // BitsPerSample: desplazamiento (3 valores)
        let n = t.len();
        t[n - 8..n - 4].copy_from_slice(&3u32.to_le_bytes()); // count = 3
        t[n - 4..].copy_from_slice(&bits.to_le_bytes());
        entrada(&mut t, 259, 3, 1); // Compression: ninguna
        entrada(&mut t, 262, 3, 2); // Photometric: RGB
        entrada(&mut t, 273, 4, pixeles); // StripOffsets
        entrada(&mut t, 277, 3, 3); // SamplesPerPixel
        entrada(&mut t, 278, 4, *h); // RowsPerStrip
        entrada(&mut t, 279, 4, w * h * 3); // StripByteCounts
        entrada(&mut t, 284, 3, 1); // PlanarConfiguration: contigua
        t.extend_from_slice(&(if k == 0 { siguiente } else { 0 }).to_le_bytes());
        for _ in 0..3 {
            t.extend_from_slice(&8u16.to_le_bytes());
        }
        t.extend(std::iter::repeat_n(*gris, (w * h * 3) as usize));
    }
    t
}

/// PDF de varias páginas de `w`×`h` pt, todas con `recursos` como contenido de `/Resources` (el objeto 3 es Helvetica
/// WinAnsi) y su propio flujo de contenido; los objetos extra empiezan en el número `4 + 2 × páginas`.
pub fn pdf_paginas_recursos(contenidos: &[&str], recursos: &str, w: f32, h: f32, extra: &[&str]) -> Vec<u8> {
    let n = contenidos.len();
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    let mut objs = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Count {n} /Kids [{}] >>", kids.join(" ")).into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
    ];
    for (i, c) in contenidos.iter().enumerate() {
        objs.push(
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << {recursos} >> /Contents {} 0 R >>", 5 + 2 * i)
                .into_bytes(),
        );
        objs.push(flujo(c));
    }
    objs.extend(extra.iter().map(|o| o.as_bytes().to_vec()));
    armar_pdf(&objs, 1, "")
}

/// Imagen de 2 × 2 píxeles CMYK (cian, magenta, amarillo, negro), sin comprimir.
pub const IMAGEN_CMYK: &str = "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceCMYK /BitsPerComponent 8 /Filter /ASCIIHexDecode /Length 36 >>\nstream\nFF000000 00FF0000 0000FF00 000000FF>\nendstream";

/// PDF A4 con una línea de texto por página y su `/Rotate` propio: `[("girada a 90", 90), ("girada a 270", 270)]`.
pub fn pdf_paginas_giradas(paginas: &[(&str, i32)]) -> Vec<u8> {
    let textos: Vec<&str> = paginas.iter().map(|(t, _)| *t).collect();
    let mut objs = objetos_paginas(&textos, "");
    for (i, (_, grados)) in paginas.iter().enumerate() {
        // Objeto de la página i: 4 + 2i (índice 3 + 2i); termina en `>>`.
        let pagina = &mut objs[3 + 2 * i];
        pagina.truncate(pagina.len() - 2);
        pagina.extend_from_slice(format!("/Rotate {grados} >>").as_bytes());
    }
    armar_pdf(&objs, 1, "")
}

/// Solicitud de una página con un formulario AcroForm: campos de texto «nombre» (con valor «María González») y
/// «rut» (vacío), una casilla «acepta» y un campo de firma vacío «Firma solicitante» en [300 100 500 150].
pub fn pdf_formulario() -> Vec<u8> {
    let contenido = "BT /F1 18 Tf 72 780 Td (Solicitud de servicio) Tj ET \
BT /F1 12 Tf 72 706 Td (Nombre:) Tj ET \
BT /F1 12 Tf 72 666 Td (RUT:) Tj ET \
BT /F1 12 Tf 92 626 Td (Acepto las condiciones) Tj ET \
BT /F1 10 Tf 300 86 Td (Firma del solicitante) Tj ET";
    pdf_una_pagina(
        contenido,
        "/Annots [6 0 R 7 0 R 8 0 R 9 0 R] ",
        "/AcroForm << /Fields [6 0 R 7 0 R 8 0 R 9 0 R] /DR << /Font << /Helv 3 0 R >> >> /DA (/Helv 0 Tf 0 g) /NeedAppearances true >> ",
        &[
            "<< /FT /Tx /T (nombre) /Type /Annot /Subtype /Widget /Rect [140 700 450 722] /P 4 0 R /F 4 /DA (/Helv 11 Tf 0 g) /V (Mar\\355a Gonz\\341lez) /MK << /BC [0 0 0] >> >>",
            "<< /FT /Tx /T (rut) /Type /Annot /Subtype /Widget /Rect [140 660 300 682] /P 4 0 R /F 4 /DA (/Helv 11 Tf 0 g) /MK << /BC [0 0 0] >> >>",
            "<< /FT /Btn /T (acepta) /Type /Annot /Subtype /Widget /Rect [72 622 86 636] /P 4 0 R /F 4 /V /Off /AS /Off /MK << /BC [0 0 0] >> >>",
            "<< /FT /Sig /T (Firma solicitante) /Type /Annot /Subtype /Widget /Rect [300 100 500 150] /P 4 0 R /F 4 /MK << /BC [0 0 0] >> >>",
        ],
    )
}
