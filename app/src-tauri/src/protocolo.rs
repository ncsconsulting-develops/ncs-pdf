// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Protocolo `ncspdf://localhost/pagina/{id}/{pagina}?escala={f}` → PNG de la página.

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

/// Atiende un pedido del protocolo: PNG de la página, o 400/404 con el motivo.
pub fn responder(motor: &ncs_pdf_core::Engine, path: &str, query: Option<&str>) -> tauri::http::Response<Vec<u8>> {
    use ncs_pdf_core::EngineError;
    use tauri::http::Response;
    let texto = |codigo: u16, msg: String| {
        Response::builder()
            .status(codigo)
            .header("Content-Type", "text/plain; charset=utf-8")
            .body(msg.into_bytes())
            .unwrap()
    };
    let pedido = match parse(path, query) {
        Ok(p) => p,
        Err(e) => return texto(400, e),
    };
    match motor.render(pedido.id, pedido.pagina, pedido.escala) {
        Ok(p) => Response::builder()
            .status(200)
            .header("Content-Type", "image/png")
            .header("Cache-Control", "no-store")
            .body(p.png)
            .unwrap(),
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

    fn pdf_minimo() -> Vec<u8> {
        // Una página A4 vacía.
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

    #[test]
    fn responder_png_404_y_400() {
        let dir = std::env::temp_dir().join(format!("ncspdf-proto-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("a.pdf");
        std::fs::write(&ruta, pdf_minimo()).unwrap();
        let motor = ncs_pdf_core::Engine::start();
        let id = motor.open(&ruta).unwrap().id.0;

        let r = responder(&motor, &format!("/pagina/{id}/0"), Some("escala=0.5"));
        assert_eq!(r.status(), 200);
        assert_eq!(r.headers()["Content-Type"], "image/png");
        assert!(r.body().starts_with(b"\x89PNG"));

        assert_eq!(responder(&motor, &format!("/pagina/{id}/9"), None).status(), 404);
        assert_eq!(responder(&motor, "/pagina/999/0", None).status(), 404);
        assert_eq!(responder(&motor, "/nada", None).status(), 400);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn escala_por_defecto() {
        assert_eq!(parse("/pagina/1/0", None).unwrap().escala, 1.0);
        assert_eq!(parse("/pagina/1/0", Some("v=2")).unwrap().escala, 1.0);
    }
}
