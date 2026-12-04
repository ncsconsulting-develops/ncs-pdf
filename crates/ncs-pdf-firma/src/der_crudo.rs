// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Lectura mínima de DER «crudo»: para verificar una firma hay que usar los bytes exactos que se firmaron (los
//! atributos firmados, `tbsCertificate`, `tbsResponseData`, `tbsCertList`), no una codificación nueva de lo leído.

/// (etiqueta, largo de la cabecera, largo total) del elemento al principio de `d`. Solo largos definidos.
pub(crate) fn tlv(d: &[u8]) -> Option<(u8, usize, usize)> {
    let etiqueta = *d.first()?;
    if etiqueta & 0x1F == 0x1F {
        return None; // etiquetas de varios bytes: no se usan aquí
    }
    let l = *d.get(1)? as usize;
    let (cab, largo) = if l < 0x80 {
        (2, l)
    } else {
        let n = l & 0x7F;
        if n == 0 || n > 4 {
            return None; // indefinido (BER) o absurdo
        }
        let v = d.get(2..2 + n)?.iter().fold(0usize, |a, b| (a << 8) | *b as usize);
        (2 + n, v)
    };
    let total = cab.checked_add(largo)?;
    (total <= d.len()).then_some((etiqueta, cab, total))
}

/// Los elementos hijos (cada uno con su cabecera) del elemento construido al principio de `d`.
pub(crate) fn hijos(d: &[u8]) -> Option<Vec<&[u8]>> {
    let (_, cab, total) = tlv(d)?;
    let mut resto = &d[cab..total];
    let mut out = Vec::new();
    while !resto.is_empty() {
        let (_, _, t) = tlv(resto)?;
        out.push(&resto[..t]);
        resto = &resto[t..];
    }
    Some(out)
}

/// Primer hijo (lo «a firmar» de un certificado, una CRL o una respuesta OCSP básica).
pub(crate) fn primero(d: &[u8]) -> Option<&[u8]> {
    hijos(d)?.into_iter().next()
}

/// Atributos firmados de la primera `SignerInfo` de un `ContentInfo` con `SignedData`, como se firmaron: el `[0]`
/// implícito con la etiqueta cambiada a SET (0x31).
pub(crate) fn atributos_firmados(content_info: &[u8]) -> Option<Vec<u8>> {
    let ci = hijos(content_info)?;
    let explicito = ci.get(1)?; // [0] EXPLICIT
    let signed_data = hijos(explicito)?.into_iter().next()?;
    let campos = hijos(signed_data)?;
    let signer_infos = campos.iter().rev().find(|c| c[0] == 0x31)?;
    let si = hijos(signer_infos)?.into_iter().next()?;
    let attrs = hijos(si)?.into_iter().find(|c| c[0] == 0xA0)?;
    let mut v = attrs.to_vec();
    v[0] = 0x31;
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_tlv() {
        assert_eq!(tlv(&[0x30, 0x03, 1, 2, 3]), Some((0x30, 2, 5)));
        assert_eq!(tlv(&[0x30, 0x81, 0x01, 9]), Some((0x30, 3, 4)));
        assert_eq!(tlv(&[0x30, 0x80, 0, 0]), None);
        assert_eq!(tlv(&[0x30, 0x05, 1]), None);
        assert_eq!(hijos(&[0x30, 0x06, 0x02, 0x01, 0x05, 0x04, 0x01, 0xAA]).unwrap(), vec![&[0x02, 0x01, 0x05][..], &[0x04, 0x01, 0xAA][..]]);
    }
}
