// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

//! PKI de prueba, desechable, hecha con `openssl` al correr las pruebas (ninguna clave queda en el repo):
//!
//! raíz (RSA 3072) → intermedia (RSA 2048) → hojas RSA 2048, RSA 3072 y ECDSA P-256, TSA y respondedor OCSP.
//! Las hojas apuntan (AIA y CRLDP) a un servidor local (`scripts/pki-prueba.py`) en 127.0.0.1, que da sellos de
//! tiempo, respuestas OCSP y CRL. Si `openssl` o `python3` no están, las pruebas que lo necesitan se saltean.
#![allow(dead_code)]

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub const CLAVE_P12: &str = "prueba-1234";

pub struct Pki {
    pub dir: PathBuf,
    pub puerto: u16,
    pub openssl: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Pki {
    pub fn ruta(&self, nombre: &str) -> PathBuf {
        self.dir.join(nombre)
    }
    pub fn leer(&self, nombre: &str) -> Vec<u8> {
        std::fs::read(self.ruta(nombre)).unwrap_or_else(|e| panic!("{nombre}: {e}"))
    }
    /// Certificado en DER (`nombre` sin extensión: `raiz`, `inter`, `rsa2048`, `rsa3072`, `ec256`, `tsa`, `ocsp`).
    pub fn cert(&self, nombre: &str) -> Vec<u8> {
        self.leer(&format!("{nombre}.der"))
    }
    pub fn url(&self, camino: &str) -> String {
        format!("http://127.0.0.1:{}/{camino}", self.puerto)
    }
    /// `.p12` de una hoja: `aes` (OpenSSL 3, PBES2/AES-256) o `3des` (clásico, como Windows).
    pub fn p12(&self, hoja: &str, tipo: &str) -> Vec<u8> {
        self.leer(&format!("{hoja}-{tipo}.p12"))
    }
}

pub fn openssl() -> Option<PathBuf> {
    ["/opt/homebrew/bin/openssl", "/usr/local/bin/openssl", "/opt/homebrew/opt/openssl@3/bin/openssl"]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
}

fn correr(dir: &Path, openssl: &Path, args: &[&str]) {
    let out = Command::new(openssl).args(args).current_dir(dir).output().expect("openssl");
    assert!(out.status.success(), "openssl {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn puerto_libre() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

static PKI: OnceLock<Option<Pki>> = OnceLock::new();

/// La PKI de prueba de este proceso, con su servidor local andando. `None` si faltan herramientas.
pub fn pki() -> Option<&'static Pki> {
    PKI.get_or_init(armar).as_ref()
}

/// Igual que [`pki`], pero falla la prueba si no se puede (para las pruebas que no tienen sentido sin ella).
pub fn pki_o_saltear(nombre: &str) -> Option<&'static Pki> {
    let p = pki();
    if p.is_none() {
        eprintln!("{nombre}: sin openssl o python3, se saltea");
    }
    p
}

fn config_ca(puerto: u16, nombre: &str) -> String {
    format!(
        r#"[ ca ]
default_ca = CA_default
[ CA_default ]
dir = .
database = {nombre}-index.txt
new_certs_dir = nuevos
serial = {nombre}-serial
crlnumber = {nombre}-crlnumber
default_md = sha256
default_days = 825
default_crl_days = 30
policy = libre
unique_subject = no
preserve = yes
[ libre ]
countryName = optional
organizationName = optional
serialNumber = optional
commonName = supplied
[ inter ]
basicConstraints = critical,CA:TRUE,pathlen:0
keyUsage = critical,keyCertSign,cRLSign
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid
crlDistributionPoints = URI:http://127.0.0.1:{puerto}/raiz.crl
[ hoja ]
basicConstraints = critical,CA:FALSE
keyUsage = critical,digitalSignature,nonRepudiation
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid
authorityInfoAccess = OCSP;URI:http://127.0.0.1:{puerto}/ocsp
crlDistributionPoints = URI:http://127.0.0.1:{puerto}/inter.crl
[ tsa ]
basicConstraints = critical,CA:FALSE
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,timeStamping
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid
authorityInfoAccess = OCSP;URI:http://127.0.0.1:{puerto}/ocsp
crlDistributionPoints = URI:http://127.0.0.1:{puerto}/inter.crl
[ ocsp ]
basicConstraints = critical,CA:FALSE
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,OCSPSigning
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid
noCheck = ignored
"#
    )
}

const TSA_CNF: &str = r#"[ tsa ]
default_tsa = tsa1
[ tsa1 ]
dir = .
serial = tsa-serial
crypto_device = builtin
signer_cert = tsa.crt
certs = cadena-tsa.pem
signer_key = tsa.key
signer_digest = sha256
default_policy = 1.3.6.1.4.1.99999.1
other_policies = 1.3.6.1.4.1.99999.2
digests = sha256, sha384, sha512
accuracy = secs:1
ordering = yes
tsa_name = no
ess_cert_id_chain = no
ess_cert_id_alg = sha256
"#;

fn armar() -> Option<Pki> {
    let openssl = openssl()?;
    Command::new("python3").arg("--version").output().ok()?;
    let tmp = tempfile::tempdir().ok()?;
    let dir = tmp.path().to_path_buf();
    let puerto = puerto_libre();
    let o = |args: &[&str]| correr(&dir, &openssl, args);
    std::fs::create_dir_all(dir.join("nuevos")).ok()?;
    for ca in ["raiz", "inter"] {
        std::fs::write(dir.join(format!("{ca}.cnf")), config_ca(puerto, ca)).ok()?;
        std::fs::write(dir.join(format!("{ca}-index.txt")), "").ok()?;
        std::fs::write(dir.join(format!("{ca}-serial")), if ca == "raiz" { "1000\n" } else { "2000\n" }).ok()?;
        std::fs::write(dir.join(format!("{ca}-crlnumber")), "01\n").ok()?;
    }
    std::fs::write(dir.join("tsa.cnf"), TSA_CNF).ok()?;
    std::fs::write(dir.join("tsa-serial"), "01\n").ok()?;

    o(&[
        "req", "-x509", "-newkey", "rsa:3072", "-nodes", "-keyout", "raiz.key", "-out", "raiz.crt", "-days", "3650",
        "-subj", "/C=CL/O=NCS Pruebas/CN=Raiz de prueba NCS", "-addext", "basicConstraints=critical,CA:TRUE",
        "-addext", "keyUsage=critical,keyCertSign,cRLSign", "-addext", "subjectKeyIdentifier=hash",
    ]);
    let emitir = |nombre: &str, clave: &[&str], subj: &str, ca: &str, ext: &str| {
        let mut args = vec!["genpkey"];
        args.extend_from_slice(clave);
        let k = format!("{nombre}.key");
        args.extend_from_slice(&["-out", &k]);
        o(&args);
        o(&["req", "-new", "-utf8", "-key", &k, "-subj", subj, "-out", &format!("{nombre}.csr")]);
        o(&[
            "ca", "-batch", "-config", &format!("{ca}.cnf"), "-cert", &format!("{ca}.crt"), "-keyfile", &format!("{ca}.key"),
            "-extensions", ext, "-in", &format!("{nombre}.csr"), "-out", &format!("{nombre}.crt"), "-notext",
        ]);
    };
    let rsa2048: &[&str] = &["-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048"];
    let rsa3072: &[&str] = &["-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:3072"];
    let ec256: &[&str] = &["-algorithm", "EC", "-pkeyopt", "ec_paramgen_curve:P-256"];
    emitir("inter", rsa2048, "/C=CL/O=NCS Pruebas/CN=Intermedia de prueba NCS", "raiz", "inter");
    emitir("rsa2048", rsa2048, "/C=CL/O=NCS Pruebas/serialNumber=11111111-1/CN=José Pérez Prueba", "inter", "hoja");
    emitir("rsa3072", rsa3072, "/C=CL/O=NCS Pruebas/CN=Ana Rojas Prueba", "inter", "hoja");
    emitir("ec256", ec256, "/C=CL/O=NCS Pruebas/CN=Luis Soto Prueba", "inter", "hoja");
    emitir("revocado", rsa2048, "/C=CL/O=NCS Pruebas/CN=Certificado revocado", "inter", "hoja");
    o(&["ca", "-config", "inter.cnf", "-cert", "inter.crt", "-keyfile", "inter.key", "-revoke", "revocado.crt", "-crl_reason", "keyCompromise"]);
    emitir("tsa", rsa2048, "/C=CL/O=NCS Pruebas/CN=TSA de prueba NCS", "inter", "tsa");
    emitir("ocsp", rsa2048, "/C=CL/O=NCS Pruebas/CN=OCSP de prueba NCS", "inter", "ocsp");

    for ca in ["raiz", "inter"] {
        o(&["ca", "-gencrl", "-config", &format!("{ca}.cnf"), "-cert", &format!("{ca}.crt"), "-keyfile", &format!("{ca}.key"), "-out", &format!("{ca}.crl.pem")]);
        o(&["crl", "-in", &format!("{ca}.crl.pem"), "-outform", "DER", "-out", &format!("{ca}.crl")]);
    }
    for c in ["raiz", "inter", "rsa2048", "rsa3072", "ec256", "revocado", "tsa", "ocsp"] {
        o(&["x509", "-in", &format!("{c}.crt"), "-outform", "DER", "-out", &format!("{c}.der")]);
    }
    let cadena = [std::fs::read(dir.join("inter.crt")).ok()?, std::fs::read(dir.join("raiz.crt")).ok()?].concat();
    std::fs::write(dir.join("cadena.pem"), &cadena).ok()?;
    std::fs::write(dir.join("cadena-tsa.pem"), &cadena).ok()?;
    let pass = format!("pass:{CLAVE_P12}");
    for h in ["rsa2048", "rsa3072", "ec256", "revocado"] {
        let (k, c) = (format!("{h}.key"), format!("{h}.crt"));
        o(&["pkcs12", "-export", "-inkey", &k, "-in", &c, "-certfile", "cadena.pem", "-name", h, "-out", &format!("{h}-aes.p12"), "-passout", &pass]);
        o(&[
            "pkcs12", "-export", "-inkey", &k, "-in", &c, "-certfile", "cadena.pem", "-name", h, "-keypbe", "PBE-SHA1-3DES",
            "-certpbe", "PBE-SHA1-3DES", "-macalg", "sha1", "-out", &format!("{h}-3des.p12"), "-passout", &pass,
        ]);
    }

    // Servidor local (TSA, OCSP, CRL).
    let guion = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pki-prueba.py");
    let mut hijo = Command::new("python3")
        .arg(guion)
        .arg(&dir)
        .arg(puerto.to_string())
        .arg(&openssl)
        .arg(std::process::id().to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .ok()?;
    let mut linea = String::new();
    BufReader::new(hijo.stdout.take()?).read_line(&mut linea).ok()?;
    assert_eq!(linea.trim(), "listo", "servidor de prueba");
    Some(Pki { dir, puerto, openssl, _tmp: tmp })
}

/// Verifica un CMS separado con `openssl cms -verify` contra la raíz de prueba. Devuelve la salida si falla.
pub fn openssl_verifica(pki: &Pki, cms_der: &[u8], datos: &[u8]) -> Result<(), String> {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("f.der"), cms_der).unwrap();
    std::fs::write(t.path().join("d.bin"), datos).unwrap();
    let out = Command::new(&pki.openssl)
        .args(["cms", "-verify", "-binary", "-inform", "DER", "-in"])
        .arg(t.path().join("f.der"))
        .arg("-content")
        .arg(t.path().join("d.bin"))
        .arg("-CAfile")
        .arg(pki.ruta("raiz.crt"))
        .args(["-purpose", "any", "-out", "/dev/null"])
        .output()
        .unwrap();
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).into_owned()) }
}

/// `openssl asn1parse` del CMS (para buscar atributos en las pruebas).
pub fn asn1(pki: &Pki, der: &[u8]) -> String {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("f.der"), der).unwrap();
    let out = Command::new(&pki.openssl).args(["asn1parse", "-inform", "DER", "-in"]).arg(t.path().join("f.der")).output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

// ---------------------------------------------------------------------------------------------------------------
// PDF de prueba y validadores independientes.

/// PDF A4 de una página con `texto`; con `campo`, un campo de firma vacío «Firma cliente» en [300 100 500 150].
pub fn pdf_simple(texto: &str, campo: bool) -> Vec<u8> {
    let mut objs: Vec<String> = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {}>>", if campo { "/AcroForm << /Fields [6 0 R] /SigFlags 3 >> " } else { "" }),
        "<< /Type /Pages /Count 1 /Kids [4 0 R] >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents 5 0 R {}>>", if campo { "/Annots [6 0 R] " } else { "" }),
    ];
    let flujo = format!("BT /F1 18 Tf 72 760 Td ({texto}) Tj ET BT /F1 11 Tf 72 160 Td (Firma: ____________________) Tj ET");
    objs.push(format!("<< /Length {} >>\nstream\n{flujo}\nendstream", flujo.len()));
    if campo {
        objs.push("<< /FT /Sig /T (Firma cliente) /Type /Annot /Subtype /Widget /Rect [300 100 500 150] /P 4 0 R /F 4 >>".into());
    }
    let mut pdf = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        pdf.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    pdf
}

pub fn herramienta(nombres: &[&str]) -> Option<PathBuf> {
    nombres.iter().map(PathBuf::from).find(|p| p.exists())
}

pub fn qpdf() -> Option<PathBuf> {
    herramienta(&["/opt/homebrew/bin/qpdf", "/usr/local/bin/qpdf"])
}

/// Pasa `bytes` por qpdf con `args` (p. ej. flujos de objetos o cifrado) y devuelve el resultado.
pub fn con_qpdf(bytes: &[u8], args: &[&str]) -> Option<Vec<u8>> {
    let q = qpdf()?;
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("a.pdf"), bytes).unwrap();
    let out = Command::new(q).args(args).arg(t.path().join("a.pdf")).arg(t.path().join("b.pdf")).output().unwrap();
    assert!(out.status.code().is_some_and(|c| c == 0 || c == 3), "qpdf {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    std::fs::read(t.path().join("b.pdf")).ok()
}

/// Carpeta con las muestras firmadas (para revisarlas a mano): `~/ncs-build/ncs-pdf/muestras-etapa4`.
pub fn muestras() -> PathBuf {
    let d = PathBuf::from(std::env::var("HOME").unwrap()).join("ncs-build/ncs-pdf/muestras-etapa4");
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub struct Validacion {
    pub pdfsig: Option<String>,
    pub qpdf: Option<(bool, String)>,
    pub pyhanko: Option<(bool, String)>,
}

/// Guarda la muestra y la pasa por pdfsig, qpdf --check y pyHanko (los que estén instalados).
pub fn validar(pki: &Pki, nombre: &str, bytes: &[u8], contrasena: Option<&str>, pyhanko_args: &[&str]) -> Validacion {
    let ruta = muestras().join(format!("{nombre}.pdf"));
    std::fs::write(&ruta, bytes).unwrap();
    let _ = std::fs::copy(pki.ruta("raiz.crt"), muestras().join("raiz-de-prueba.crt"));
    let pdfsig = herramienta(&["/opt/homebrew/bin/pdfsig", "/usr/local/bin/pdfsig"]).map(|p| {
        let mut c = Command::new(p);
        if let Some(pw) = contrasena {
            c.arg("-upw").arg(pw);
        }
        let o = c.arg(&ruta).output().unwrap();
        format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
    });
    let qpdf = qpdf().map(|q| {
        let mut c = Command::new(q);
        if let Some(pw) = contrasena {
            c.arg(format!("--password={pw}"));
        }
        let o = c.arg("--check").arg(&ruta).output().unwrap();
        (o.status.code() == Some(0), String::from_utf8_lossy(&o.stdout).into_owned())
    });
    let venv = PathBuf::from(std::env::var("HOME").unwrap()).join("ncs-build/ncs-pdf/venv-pruebas/bin/pyhanko");
    let pyhanko = std::env::var("NCS_PYHANKO").map(PathBuf::from).ok().or(Some(venv)).filter(|p| p.exists()).map(|p| {
        let mut c = Command::new(p);
        c.args(["sign"]).args(pyhanko_args).arg("--trust").arg(pki.ruta("raiz.crt")).arg("--trust-replace");
        if let Some(pw) = contrasena {
            c.arg("--password").arg(pw);
        }
        let o = c.arg("--pretty-print").arg(&ruta).env("PYTHONWARNINGS", "ignore").output().unwrap();
        let texto = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        std::fs::write(muestras().join(format!("{nombre}.pyhanko.txt")), &texto).unwrap();
        (o.status.success(), texto)
    });
    if let Some(t) = &pdfsig {
        std::fs::write(muestras().join(format!("{nombre}.pdfsig.txt")), t).unwrap();
    }
    Validacion { pdfsig, qpdf, pyhanko }
}

/// Corre `scripts/validar-dss.py` (con el Python del venv de pyHanko) sobre la muestra `nombre`.
pub fn validar_dss(pki: &Pki, nombre: &str) -> Option<String> {
    let py = PathBuf::from(std::env::var("HOME").unwrap()).join("ncs-build/ncs-pdf/venv-pruebas/bin/python");
    if !py.exists() {
        return None;
    }
    let guion = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/validar-dss.py");
    let o = Command::new(py).arg(guion).arg(muestras().join(format!("{nombre}.pdf"))).arg(pki.ruta("raiz.crt")).env("PYTHONWARNINGS", "ignore").output().unwrap();
    let t = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    std::fs::write(muestras().join(format!("{nombre}.dss.txt")), &t).unwrap();
    Some(t)
}
