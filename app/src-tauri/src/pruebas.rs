// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! PDF de prueba para las pruebas de la app.

/// Una página A4 vacía.
pub fn pdf_minimo() -> Vec<u8> {
    pdf_paginas(1)
}

/// `n` páginas A4 vacías.
pub fn pdf_paginas(n: usize) -> Vec<u8> {
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + i)).collect();
    let mut objs = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Count {n} /Kids [{}] >>", kids.join(" ")),
    ];
    for _ in 0..n {
        objs.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>".to_string());
    }
    let mut pdf = b"%PDF-1.7\n".to_vec();
    let mut offs = vec![];
    for (i, o) in objs.iter().enumerate() {
        offs.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let x = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    pdf
}

/// Una página A4 con `texto` en Helvetica 14 (una línea, arriba a la izquierda).
#[allow(dead_code)]
pub fn pdf_con_texto(texto: &str) -> Vec<u8> {
    let flujo = format!("BT /F1 14 Tf 72 760 Td ({texto}) Tj ET");
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{flujo}\nendstream", flujo.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
    ];
    let mut pdf = b"%PDF-1.7\n".to_vec();
    let mut offs = vec![];
    for (i, o) in objs.iter().enumerate() {
        offs.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let x = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    pdf
}

/// El PDF mínimo cifrado (AES-256) con contraseña de apertura `user`.
pub fn pdf_cifrado(user: &str) -> Vec<u8> {
    use mupdf::pdf::{Encryption, PdfDocument, PdfWriteOptions};
    let doc = PdfDocument::from_bytes(&pdf_minimo()).unwrap();
    let mut o = PdfWriteOptions::default();
    o.set_encryption(Encryption::Aes256).set_user_password(user).set_owner_password("propietario");
    let mut out = Vec::new();
    doc.write_to_with_options(&mut out, o).unwrap();
    out
}

/// PNG negro de `w`×`h` (RGB).
pub fn png_negro(w: i32, h: i32) -> Vec<u8> {
    let mut p = mupdf::Pixmap::new_with_w_h(&mupdf::Colorspace::device_rgb(), w, h, false).unwrap();
    p.clear_with(0).unwrap();
    let mut out = Vec::new();
    p.write_to(&mut out, mupdf::ImageFormat::PNG).unwrap();
    out
}
