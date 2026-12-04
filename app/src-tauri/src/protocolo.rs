// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Protocolo `ncspdf://localhost/…`:
//! - `pagina/{id}/{pagina}?escala={f}` → PNG de la página;
//! - `firma/{id}` → PNG de una firma de la biblioteca;
//! - `vista?ruta={ruta}&fondo={0|1}` → vista previa de una imagen PNG o JPG a importar (con o sin fondo).

use ncs_pdf_core::DocId;

#[derive(Debug, PartialEq)]
pub struct Pedido {
    pub id: DocId,
    pub pagina: u32,
    pub escala: f32,
}

pub fn parse(path: &str, query: Option<&str>) -> Result<Pedido, String> {
    let partes: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let [tipo, id, pagina] = partes.as_slice() else {
        return Err(format!("ruta no válida: {path}"));
    };
    if *tipo != "pagina" {
        return Err(format!("ruta no válida: {path}"));
    }
    let id = id.parse::<u64>().map_err(|_| format!("documento no válido: {id}"))?;
    let pagina = pagina.parse::<u32>().map_err(|_| format!("página no válida: {pagina}"))?;
    let mut escala = 1.0;
    for par in query.unwrap_or("").split('&') {
        if let Some(v) = par.strip_prefix("escala=") {
            escala = v.parse::<f32>().map_err(|_| format!("escala no válida: {v}"))?;
        }
    }
    Ok(Pedido { id: DocId(id), pagina, escala })
}

fn texto(codigo: u16, msg: String) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(codigo)
        .header("Content-Type", "text/plain; charset=utf-8")
        .body(msg.into_bytes())
        .unwrap()
}

fn png(bytes: Vec<u8>) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(200)
        .header("Content-Type", "image/png")
        .header("Cache-Control", "no-store")
        .body(bytes)
        .unwrap()
}

/// Decodifica `%xx` (UTF-8) y `+` de una parte de la consulta.
pub fn decodificar(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
                out.push(u8::from_str_radix(h, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Atiende un pedido del protocolo. `firmas`: la biblioteca de firmas.
pub fn responder(
    motor: &ncs_pdf_core::Engine,
    firmas: &crate::firmas::Biblioteca,
    path: &str,
    query: Option<&str>,
) -> tauri::http::Response<Vec<u8>> {
    use ncs_pdf_core::EngineError;
    if let Some(id) = path.strip_prefix("/firma/") {
        return match firmas.png(id) {
            Ok(b) => png(b),
            Err(e) => texto(404, e.to_string()),
        };
    }
    if path == "/vista" {
        let mut ruta = None;
        let mut fondo = false;
        for par in query.unwrap_or("").split('&') {
            if let Some(v) = par.strip_prefix("ruta=") {
                ruta = decodificar(v);
            } else if par == "fondo=1" {
                fondo = true;
            }
        }
        let Some(ruta) = ruta else { return texto(400, "falta la ruta".into()) };
        let imagen = std::path::Path::new(&ruta)
            .extension()
            .is_some_and(|e| ["png", "jpg", "jpeg"].iter().any(|x| e.eq_ignore_ascii_case(x)));
        if !imagen {
            return texto(400, "solo PNG o JPG".into());
        }
        return match std::fs::read(&ruta).map_err(|_| EngineError::NotFound).and_then(|b| motor.preparar_imagen(b, fondo)) {
            Ok(i) => png(i.png),
            Err(e) => texto(422, e.to_string()),
        };
    }
    let pedido = match parse(path, query) {
        Ok(p) => p,
        Err(e) => return texto(400, e),
    };
    match motor.render(pedido.id, pedido.pagina, pedido.escala) {
        Ok(p) => png(p.png),
        Err(e @ (EngineError::NoSuchDoc | EngineError::PageOutOfRange { .. })) => texto(404, e.to_string()),
        Err(e) => texto(500, e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ok() {
        assert_eq!(parse("/pagina/7/3", Some("escala=1.5")), Ok(Pedido { id: DocId(7), pagina: 3, escala: 1.5 }));
    }

    #[test]
    fn parse_malo() {
        assert!(parse("/pagina/x/3", None).is_err());
        assert!(parse("/otra/1/1", None).is_err());
        assert!(parse("/pagina/1", None).is_err());
        assert!(parse("/pagina/1/2/3", None).is_err());
        assert!(parse("/pagina/1/2", Some("escala=abc")).is_err());
    }

    #[test]
    fn responder_png_404_y_400() {
        let dir = std::env::temp_dir().join(format!("ncspdf-proto-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("a.pdf");
        std::fs::write(&ruta, crate::pruebas::pdf_minimo()).unwrap();
        let motor = ncs_pdf_core::Engine::start();
        let id = motor.open(&ruta).unwrap().id.0;
        let b = crate::firmas::Biblioteca::new(dir.join("firmas"));
        let responder = |p: &str, q: Option<&str>| super::responder(&motor, &b, p, q);

        let r = responder(&format!("/pagina/{id}/0"), Some("escala=0.5"));
        assert_eq!(r.status(), 200);
        assert_eq!(r.headers()["Content-Type"], "image/png");
        assert!(r.body().starts_with(b"\x89PNG"));

        assert_eq!(responder(&format!("/pagina/{id}/9"), None).status(), 404);
        assert_eq!(responder("/pagina/999/0", None).status(), 404);
        assert_eq!(responder("/nada", None).status(), 400);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn firma_y_vista() {
        let dir = std::env::temp_dir().join(format!("ncspdf-proto-firma-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let motor = ncs_pdf_core::Engine::start();
        let b = crate::firmas::Biblioteca::new(dir.join("firmas"));
        let f = b.guardar("A", "dibujada", b"\x89PNGfirma", 1, 1).unwrap();
        let r = responder(&motor, &b, &format!("/firma/{}", f.id), None);
        assert_eq!(r.status(), 200);
        assert_eq!(r.body().as_slice(), b"\x89PNGfirma");
        assert_eq!(responder(&motor, &b, "/firma/..%2Fx", None).status(), 404);
        assert_eq!(responder(&motor, &b, "/firma/abc", None).status(), 404);
        // Vista previa: solo PNG o JPG, y la ruta llega codificada.
        let img = dir.join("mi firma ñ.png");
        std::fs::write(&img, crate::pruebas::png_negro(8, 4)).unwrap();
        let q = format!("ruta={}&fondo=1", img.to_string_lossy().replace('%', "%25").replace(' ', "%20").replace('ñ', "%C3%B1"));
        let r = responder(&motor, &b, "/vista", Some(&q));
        assert_eq!(r.status(), 200, "{}", String::from_utf8_lossy(r.body()));
        assert!(r.body().starts_with(b"\x89PNG"));
        assert_eq!(responder(&motor, &b, "/vista", Some("ruta=%2Fetc%2Fpasswd")).status(), 400);
        assert_eq!(responder(&motor, &b, "/vista", None).status(), 400);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn decodificar_consulta() {
        assert_eq!(decodificar("a%20b+c%C3%B1").as_deref(), Some("a b cñ"));
        assert_eq!(decodificar("%zz"), None);
        assert_eq!(decodificar("%4"), None);
    }

    #[test]
    fn escala_por_defecto() {
        assert_eq!(parse("/pagina/1/0", None).unwrap().escala, 1.0);
        assert_eq!(parse("/pagina/1/0", Some("v=2")).unwrap().escala, 1.0);
    }
}
