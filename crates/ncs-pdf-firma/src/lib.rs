// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! Firma digital de NCS PDF (PAdES): orígenes de la clave ([`Firmante`]), CMS CAdES, sello de tiempo, información
//! de revocación y verificación. La parte del documento (campos, `/ByteRange`, `/DSS`) está en `ncs-pdf-core`.
//!
//! La única puerta a la red es el trait [`red::Red`]: solo se usa si el usuario configuró una TSA o activó LTV.

pub mod cms;
mod der_crudo;
mod error;
pub mod firmante;
pub mod ltv;
pub mod p12;
pub mod pades;
pub mod pkcs11;
pub mod plataforma;
pub mod red;
pub mod tsa;
pub mod verificar;

pub use error::ErrorFirma;
pub use firmante::{info_certificado, AlgoritmoClave, Firmante, InfoCertificado};
