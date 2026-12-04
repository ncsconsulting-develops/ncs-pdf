// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Genera `firmado.pdf` del corpus de prueba de `ncs-pdf-core` (ver `scripts/corpus.sh`): no corre con las pruebas
//! normales. Firma PAdES B-B visible con la hoja RSA 2048 de la PKI de prueba (José Pérez Prueba).
//!
//! `NCS_CORPUS_BASE`: PDF a firmar; `NCS_CORPUS_FIRMADO`: dónde escribir el resultado.

mod common;

use ncs_pdf_core::{AparienciaFirma, CampoDigital, Engine, RectPt};
use ncs_pdf_firma::p12::ArchivoP12;
use ncs_pdf_firma::pades::{firmar_documento, Nivel, OpcionesFirma};
use ncs_pdf_firma::red::SinRed;
use ncs_pdf_firma::verificar::{verificar, Integridad};
use zeroize::Zeroizing;

#[test]
#[ignore = "solo para regenerar el corpus (scripts/corpus.sh)"]
fn generar_firmado() {
    let base = std::env::var_os("NCS_CORPUS_BASE").expect("falta NCS_CORPUS_BASE");
    let destino = std::env::var_os("NCS_CORPUS_FIRMADO").expect("falta NCS_CORPUS_FIRMADO");
    let pki = common::pki().expect("hacen falta openssl y python3 para la PKI de prueba");
    let m = Engine::start();
    let id = m.open(std::path::Path::new(&base)).unwrap().id;
    let mut p12 = ArchivoP12::abrir(&pki.p12("rsa2048", "aes"), &Zeroizing::new(common::CLAVE_P12.into())).unwrap();
    let campo = CampoDigital {
        nombre_campo: None,
        apariencia: Some(AparienciaFirma {
            pagina: 0,
            rect: RectPt { x0: 330.0, y0: 620.0, x1: 540.0, y1: 680.0 },
            imagen: None,
            lineas: vec!["Firmado digitalmente por José Pérez Prueba".into(), "Corpus de prueba NCS PDF".into()],
        }),
    };
    let r = firmar_documento(&m, id, &mut p12, &SinRed, OpcionesFirma { tsa: None, ltv: false, campo, reserva: None })
        .unwrap();
    assert_eq!(r.nivel, Nivel::BB);
    let crudas = m.firmas_crudas_de_bytes(r.bytes.clone()).unwrap();
    let e = &verificar(&r.bytes, &crudas, (0, 0, 0), &[pki.cert("raiz")])[0];
    assert_eq!(e.integridad, Integridad::Intacta);
    std::fs::write(destino, &r.bytes).unwrap();
}
