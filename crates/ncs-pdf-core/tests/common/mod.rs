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
