// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Genera `firmado.pdf` del corpus de prueba de `ncs-pdf-core` (ver `scripts/corpus.sh`): no corre con las pruebas
//! normales. Firma PAdES B-B visible con la hoja RSA 2048 de la PKI de prueba (José Pérez Prueba).
//!
//! `NCS_CORPUS_BASE`: PDF a firmar; `NCS_CORPUS_FIRMADO`: dónde escribir el resultado.
//!
//! `firma_visual_sobre_firmado_sigue_intacta` sí corre siempre: estampa una firma visual en `firmado.pdf` del corpus
//! y verifica (CMS completo) que la firma digital sigue intacta.

mod common;

use ncs_pdf_core::{AparienciaFirma, CampoDigital, Engine, Estampa, ModoFirma, RectPt, TextoFecha};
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

#[test]
fn firma_visual_sobre_firmado_sigue_intacta() {
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ncs-pdf-core/tests/corpus/firmado.pdf");
    let dir = tempfile::tempdir().unwrap();
    let ruta = dir.path().join("firmado.pdf");
    std::fs::copy(&corpus, &ruta).unwrap();
    let original = std::fs::read(&ruta).unwrap();
    let m = Engine::start();
    let crudas = m.firmas_crudas_de_bytes(original.clone()).unwrap();
    let e = verificar(&original, &crudas, (0, 0, 0), &[]);
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].integridad, Integridad::Intacta, "el corpus tiene que verificar antes de estampar");

    let id = m.open(&ruta).unwrap().id;
    // Una imagen cualquiera (PNG): la primera página dibujada en chico.
    let imagen = m.render(id, 0, 0.2).unwrap().png;
    let estampado = dir.path().join("estampado.pdf");
    let modo = m
        .estampar(
            id,
            vec![imagen],
            vec![Estampa { pagina: 0, rect: RectPt { x0: 72.0, y0: 500.0, x1: 192.0, y1: 540.0 }, imagen: 0, rotacion: 0.0 }],
            vec![TextoFecha { pagina: 0, x: 72.0, y: 560.0, tamano: 10.0, texto: "4 de diciembre de 2026".into() }],
            estampado.clone(),
        )
        .unwrap();
    assert_eq!(modo, ModoFirma::Incremental);
    let bytes = std::fs::read(&estampado).unwrap();
    let crudas = m.firmas_crudas_de_bytes(bytes.clone()).unwrap();
    let e = verificar(&bytes, &crudas, (0, 0, 0), &[]);
    assert_eq!(e.len(), 1, "la firma digital se perdió");
    assert_eq!(e[0].integridad, Integridad::Intacta, "estampar una firma visual alteró la firma digital");
}
