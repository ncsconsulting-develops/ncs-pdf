// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! PDF de prueba para las pruebas de la app.

/// Una página A4 vacía.
pub fn pdf_minimo() -> Vec<u8> {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>",
    ];
    let mut pdf = b"%PDF-1.7\n".to_vec();
    let mut offs = vec![];
    for (i, o) in objs.iter().enumerate() {
        offs.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let x = pdf.len();
    pdf.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    for o in offs {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n").as_bytes());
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
