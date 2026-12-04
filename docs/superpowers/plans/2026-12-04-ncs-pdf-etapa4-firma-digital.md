# NCS PDF · Etapa 4 (firma digital con certificado y verificación) — Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Firmar un PDF con un certificado (archivo .p12/.pfx, Llavero de macOS o token USB PKCS#11) en PAdES B-B, B-T (con sello de tiempo) o B-LT (con información de revocación), siempre en un guardado incremental sobre una copia, con apariencia visible opcional; y verificar las firmas de un PDF abierto.

**Architecture:** Dos capas. El motor (`ncs-pdf-core`, hilo de MuPDF) gana `firma_digital.rs`: arma en memoria la actualización incremental con el campo `/FT /Sig`, su apariencia y un diccionario `/Sig` con marcadores (`/ByteRange [0 9999999999 9999999999 9999999999]` y `/Contents <00…>`), y después calcula el `/ByteRange` real y lo escribe en el mismo ancho; también lista las firmas crudas de un documento y agrega un `/DSS` en otra actualización. Un crate nuevo, `ncs-pdf-firma` (puro Rust, sin MuPDF), hace la criptografía: el trait `Firmante` y sus orígenes (`ArchivoP12`, `LlaveroMac` en `plataforma/macos.rs`, `TokenPkcs11`), el CMS CAdES (`cms.rs`), el sello de tiempo RFC 3161 (`tsa.rs`), OCSP/CRL (`ltv.rs`) sobre un trait `Red` (única puerta a la red, implementada con `ureq` + TLS del sistema) y la verificación (`verificar.rs`, confianza con `SecTrust` en Mac). `pades.rs` en ese crate orquesta motor + firmante + red. La app guarda los ajustes (URL de TSA, LTV, biblioteca PKCS#11) y expone los comandos; la interfaz suma «Firmar con certificado» y «Firmas digitales» a la pestaña Firmar de la cinta, un diálogo de firma, un panel de firmas y un aviso al abrir un PDF firmado.

**Tech Stack:** lo de las etapas 1–3. Dependencias nuevas (todas MIT/Apache-2.0): `cms 0.2`, `x509-cert 0.2`, `der 0.7`, `spki 0.7`, `x509-tsp 0.1`, `x509-ocsp 0.2`, `rsa 0.9`, `p256`/`p384 0.13`, `ecdsa 0.16`, `sha2 0.10`, `sha1 0.10` (CertID de OCSP), `p12-keystore 0.4` (PBES1 3DES/RC2 y PBES2 AES), `cryptoki 0.12`, `security-framework 3` (solo macOS), `ureq 3` con `native-tls` (TLS del sistema, sin `ring`/OpenSSL), `zeroize`. Para verificar, nunca enlazados: `openssl` (CA de prueba, TSA y OCSP locales), `pdfsig` (poppler), `pyhanko` (venv en `~/ncs-build/ncs-pdf/venv-pruebas`), `qpdf`, `softhsm` (Homebrew).

**Spec:** `docs/superpowers/specs/2026-12-01-ncs-pdf-design.md` §2.7, §4, §6.4, §7 y §8 («Válido en Adobe», B-LT, incremental, orígenes).

## Global Constraints

- Las de las etapas 1–3: AGPL con cabecera SPDX, licencias compatibles (`cargo deny` y la revisión de npm en verde; `THIRD-PARTY-NOTICES.md` regenerado con `scripts/avisos-terceros.mjs`), compilar fuera de iCloud, textos solo en `locales/*.json` (es con «usted», sin voseo; mayúscula solo al inicio), no publicar nada.
- **Red**: ninguna conexión salvo la TSA que el usuario configuró y, si activó «información de revocación (LTV)», los OCSP/CRL de los certificados. Por defecto la URL de TSA está vacía y LTV desactivado; la interfaz dice qué se contactará. Todo pasa por el trait `Red`.
- **PAdES**: SubFilter `ETSI.CAdES.detached`, SHA-256, atributos firmados `content-type`, `message-digest` y `signing-certificate-v2`; sin `signing-time` (la hora va en `/M`). B-T: `signature-time-stamp` sin firmar. B-LT: `/DSS` con `/Certs`, `/OCSPs`, `/CRLs` en una actualización posterior.
- **Siempre incremental** sobre una copia: por defecto `<nombre>-firmado.pdf`; los bytes del original son prefijo exacto del resultado. Escritura atómica.
- **Secretos**: contraseña de .p12 y PIN nunca se guardan, viajan como `Zeroizing<String>` y se borran al terminar; la clave del Llavero no sale del Llavero; ninguna clave en el repo (las de prueba se generan al correr las pruebas).
- **DocMDP**: P=1 → no se firma (error `Certificado`, explicado). P=2 y P=3 → se firma (agregar firmas está permitido).
- Código de Mac solo en `ncs-pdf-firma/src/plataforma/macos.rs`; en otras plataformas el Llavero no existe y la confianza queda «no comprobada».

## Review Focus

1. **PDF con xref en flujo (PDF 1.5+) o con una firma previa**: la actualización tiene que valer para Adobe y para pyHanko; dos firmas seguidas, ambas válidas. → Task 5 (`dos_firmas_seguidas_validas`, `firma_sobre_xref_en_flujo`).
2. **PDF cifrado con contraseña**: `/Contents` no se cifra (MuPDF lo respeta), el resto sí; la firma valida. → Task 1 (`prepara_cifrado_sin_cifrar_contents`) y Task 5 (`firma_cifrado_valida`).
3. **Reserva de `/Contents` insuficiente** (cadena larga, sello de tiempo grande): se reintenta con el doble, nunca se trunca. → Task 5 (`reserva_chica_se_reintenta`).
4. **.p12 de otros programas**: con 3DES/RC2 (Windows, OpenSSL `-legacy`) y con AES-256 (OpenSSL 3); contraseña errónea da un error claro, no un pánico. → Task 2 (`p12_legacy`, `p12_aes`, `p12_contrasena_erronea`).
5. **TSA u OCSP caídos o que responden basura**: la firma sigue (B-B o B-T) con un aviso; jamás se escribe un PDF a medias. → Task 4 (`tsa_caida_es_error_claro`, `ltv_sin_respuesta_avisa`) y Task 5 (`ltv_falla_queda_b_t_con_aviso`).

---

## Estructura de archivos

```
crates/ncs-pdf-core/src/firma_digital.rs  NUEVO: preparar, parchear ByteRange/Contents, firmas crudas, DSS
crates/ncs-pdf-core/src/{types,engine,error,lib,estampar}.rs  tipos y comandos nuevos; estampar reutiliza ayudas
crates/ncs-pdf-core/tests/firma_digital.rs NUEVO
crates/ncs-pdf-firma/                      NUEVO crate
  src/lib.rs, error.rs
  src/firmante.rs        trait Firmante, AlgoritmoClave, InfoCertificado, ordenar cadena
  src/p12.rs             ArchivoP12
  src/pkcs11.rs          TokenPkcs11 (+ rutas habituales de bibliotecas)
  src/plataforma/mod.rs, plataforma/macos.rs   LlaveroMac + confianza (SecTrust)
  src/cms.rs             CMS CAdES detached (armar y leer)
  src/tsa.rs, ltv.rs, red.rs                   sello de tiempo, OCSP/CRL, HTTP (ureq)
  src/verificar.rs       verificación de firmas
  src/pades.rs           orquesta: preparar → firmar → TSA → parchear → DSS
  tests/common/mod.rs    PKI de prueba con openssl + servidor local (TSA/OCSP/CRL)
  tests/*.rs
scripts/pki-prueba.py    servidor HTTP local de prueba (TSA con `openssl ts`, OCSP con `openssl ocsp`, CRL)
app/src-tauri/src/firma_digital.rs  NUEVO: ajustes, comandos de firma digital y verificación
app/src/firmar/digital.ts (+test)   lógica pura: rect de la apariencia, nivel, textos
app/src/firmar/DialogoFirmaDigital.tsx, PanelFirmasDigitales.tsx, AvisoFirmado.tsx
app/src/cinta/definicion.ts, Iconos.tsx, inicio/herramientas.ts, App.tsx, api.ts, locales/*.json
docs/etapa4-verificacion.md
```

---

### Task 1: Motor: preparar y completar la actualización firmada

**Files:** Create `src/firma_digital.rs`, `tests/firma_digital.rs`; Modify `types.rs`, `engine.rs`, `lib.rs`, `estampar.rs` (hacer `pub(crate)` `matriz_imagen`, `cadena_winansi`, `permiso_docmdp`), `tests/common/mod.rs`.

**Interfaces (produce):**
- `pub struct CampoDigital { pub nombre_campo: Option<String> /* campo vacío existente, o None = nuevo */, pub apariencia: Option<AparienciaFirma> }`
- `pub struct AparienciaFirma { pub pagina: u32, pub rect: RectPt /* vista */, pub imagen: Option<Vec<u8>>, pub lineas: Vec<String> }` (imagen arriba, líneas de texto Helvetica abajo, ajustadas al ancho).
- `pub struct FirmaPreparada { pub bytes: Vec<u8>, pub byte_range: [u64; 4], pub contents: (usize, usize) /* inicio y fin de los dígitos hex */ }`
- `Engine::preparar_firma(id, campo: CampoDigital, nombre: String, cuando: String /* D:… */, reserva: usize) -> Result<FirmaPreparada>`; `pub fn completar_firma(p: &mut FirmaPreparada, cms: &[u8]) -> Result<(), EngineError>` (función libre, sin MuPDF; error `ReservaChica` si no cabe).
- `Engine::firmas_crudas(id) -> Vec<FirmaCruda>`; `pub struct FirmaCruda { campo: String, byte_range: Vec<u64>, contents: Vec<u8>, sub_filter: String, m: Option<String>, nombre: Option<String>, pagina: Option<u32>, visible: bool }` (lee del archivo; sirve también para bytes recién firmados vía `Engine::firmas_crudas_de_bytes(Vec<u8>)`).
- `Engine::agregar_dss(bytes: Vec<u8>, certs, ocsps, crls: Vec<Vec<u8>>) -> Result<Vec<u8>>` (incremental; une con un `/DSS` existente).
- `EngineError::{ReservaChica, Certificado}` (este último ya existe).
- [ ] Step 1: pruebas que fallan: `prepara_invisible` (resultado empieza con el original; `byte_range[0]=0`, `[1]` = inicio de `<`, `[2]` = fin de `>`, `[3]` hasta el final; con un CMS falso, `firmas_crudas_de_bytes` lo encuentra y `qpdf --check` OK); `prepara_visible_con_imagen_y_texto` (la página dibujada tiene píxeles oscuros en el rect); `usa_campo_existente` (widget vacío de `pdf_con_campos_de_firma` recibe `/V`; no se crea otro); `prepara_cifrado_sin_cifrar_contents`; `segunda_firma_conserva_primera` (preparar sobre lo ya firmado: dos firmas crudas, la primera con el mismo `byte_range`); `certificado_p1_es_error`; `reserva_chica_es_error`; `dss_incremental` (`/DSS` con 1 cert, 1 OCSP, 1 CRL, el prefijo intacto); `pagina_rotada_apariencia_derecha`.
- [ ] Step 2: `cargo test -p ncs-pdf-core --test firma_digital` no compila.
- [ ] Step 3: implementar. Campo nuevo: widget `/Type /Annot /Subtype /Widget /FT /Sig /T (Firma N) /F 132 /P pág /Rect` (invisible: `[0 0 0 0]` en la página 1) en `/Annots` y en `/AcroForm /Fields` (crear `/AcroForm` si falta), `/SigFlags 3`. Apariencia: Form XObject con `/BBox` = rect en espacio PDF (como los sellos de la etapa 3). `/Sig`: `/Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached /M /Name`. Escritura incremental; si el PDF no admite incremental y no tiene firmas, primero un guardado completo y sobre eso la firma. El marcador se busca solo después del largo original, dentro del objeto `/Sig` nuevo; el ByteRange se reescribe con espacios hasta el mismo ancho.
- [ ] Step 4: verde. Step 5: commit `feat(core): preparar la actualización de una firma digital`.

### Task 2: Firmantes: trait, archivo .p12 y CMS CAdES

**Files:** Create crate `crates/ncs-pdf-firma` (`lib.rs`, `error.rs`, `firmante.rs`, `p12.rs`, `cms.rs`, `tests/common/mod.rs`, `tests/p12.rs`, `tests/cms.rs`); Modify `Cargo.toml` (workspace; `[profile.dev.package.num-bigint-dig] opt-level = 3`), `deny.toml` (clarify del crate).

**Interfaces (produce):**
- `pub enum AlgoritmoClave { Rsa, EcP256, EcP384 }`; `pub trait Firmante: Send { fn certificado(&self) -> &[u8]; fn cadena(&self) -> &[Vec<u8>]; fn algoritmo(&self) -> AlgoritmoClave; fn firmar_resumen(&mut self, sha256: &[u8; 32]) -> Result<Vec<u8>, ErrorFirma>; }` (RSA PKCS#1 v1.5; ECDSA en DER). Los servicios en línea serán otro `impl Firmante` (comentado en el módulo).
- `pub struct InfoCertificado { nombre, emisor, serie, desde, hasta, huella_sha256, uso_firma: bool }` y `info_certificado(der) -> Result<InfoCertificado>`.
- `ArchivoP12::abrir(bytes: &[u8], contrasena: Zeroizing<String>) -> Result<ArchivoP12, ErrorFirma>` (clave PKCS#8 en `Zeroizing<Vec<u8>>`).
- `cms::armar(firmante, resumen_doc: [u8;32], sello: Option<Vec<u8>>) -> Result<Vec<u8>>` y `cms::leer(der) -> Result<CmsLeido>` (`certificados`, `firmante_der`, `atributos_firmados_der`, `resumen_mensaje`, `firma`, `algoritmo`, `sello_de_tiempo: Option<Vec<u8>>`).
- `ErrorFirma` (serde `tipo`): `Contrasena`, `SinClave`, `Formato(String)`, `Algoritmo(String)`, `Cancelado`, `Pin`, `Dispositivo(String)`, `Red(String)`, `Interno(String)`.
- [ ] Step 1: pruebas que fallan (la PKI de prueba se arma con `openssl` en un directorio temporal: raíz RSA 3072 → intermedia → hojas RSA 2048, RSA 3072, ECDSA P-256; TSA; OCSP): `p12_legacy`, `p12_aes`, `p12_contrasena_erronea` (→ `Contrasena`), `p12_ecdsa`, `cadena_ordenada` (hoja, intermedia, raíz); `cms_rsa_verifica_con_openssl` (`openssl cms -verify -binary -inform DER -content datos -CAfile raíz`), `cms_ecdsa_verifica_con_openssl`, `cms_sin_signing_time_y_con_signing_certificate_v2`.
- [ ] Step 2–4: fallan → implementar → verde.
- [ ] Step 5: commit `feat(firma): firmantes, archivo .p12 y CMS CAdES`.

### Task 3: Verificación

**Files:** Create `verificar.rs`, `plataforma/{mod,macos}.rs` (confianza), `tests/verificar.rs`.

**Interfaces (produce):** `verificar(bytes_doc: &[u8], crudas: &[FirmaCruda], anclas_extra: &[Vec<u8>]) -> Vec<EstadoFirma>`; `EstadoFirma { campo, firmante: Option<InfoCertificado>, hora_declarada, hora_sello: Option<String>, integridad: Integridad /* Intacta | Alterada | Ilegible */, cubre_todo: bool, firmas_despues: u32, otros_cambios_despues: u32, confianza: Confianza /* Confiable | NoConfiable(String) | NoComprobada */, nivel: String /* "B-B" | "B-T" | "B-LT" | "?" */, sub_filter }`. `plataforma::evaluar_confianza(cadena: &[Vec<u8>], anclas_extra, fecha) -> Confianza`.
- [ ] Step 1: pruebas que fallan: `firma_valida_intacta`, `byte_cambiado_es_alterada`, `revision_posterior_cuenta`, `confianza_con_raiz_de_prueba` (Mac: `Confiable` con la raíz como ancla extra, `NoConfiable` sin ella), `adbe_pkcs7_detached_tambien` (firma hecha con `openssl cms` como en la etapa 3).
- [ ] Step 2–5: implementar; commit `feat(firma): verificar firmas digitales`.

### Task 4: Sello de tiempo, revocación y red

**Files:** Create `red.rs`, `tsa.rs`, `ltv.rs`, `scripts/pki-prueba.py`, `tests/red.rs`.

**Interfaces (produce):** `pub trait Red: Send + Sync { fn post(&self, url, tipo, cuerpo) -> Result<Vec<u8>, ErrorFirma>; fn get(&self, url) -> Result<Vec<u8>, ErrorFirma>; }`; `RedHttp` (ureq, tiempo máximo 20 s, sin proxys del sistema adivinados); `tsa::sellar(red, url, firma: &[u8]) -> Result<Vec<u8>>` (token, comprobado: estado, imprint SHA-256, nonce); `ltv::recolectar(red, cadena: &[Vec<u8>]) -> Revocacion { certs, ocsps, crls, avisos }` (OCSP por AIA; si falla, CRL por CRLDP).
- [ ] Step 1: pruebas que fallan contra el servidor local (`python3 scripts/pki-prueba.py <dir> <puerto>`): `tsa_local_da_token`, `tsa_caida_es_error_claro`, `tsa_basura_es_error`, `ocsp_local`, `crl_si_no_hay_ocsp`, `ltv_sin_respuesta_avisa`.
- [ ] Step 2–5: implementar; commit `feat(firma): sello de tiempo y revocación`.

### Task 5: PAdES de punta a punta y validación independiente

**Files:** Create `pades.rs`, `tests/pades.rs`; Modify `lib.rs`.

**Interfaces (produce):** `pub struct OpcionesFirma { pub tsa: Option<String>, pub ltv: bool, pub campo: CampoDigital, pub nombre: String }`; `pub fn firmar_documento(motor: &Engine, id: DocId, firmante: &mut dyn Firmante, red: &dyn Red, op: OpcionesFirma) -> Result<Firmado, ErrorFirma>`; `Firmado { bytes, nivel: Nivel /* BB | BT | BLt */, avisos: Vec<Aviso> }`. Reserva: `8192 + Σ certificados + 2×firma + (tsa ? 12288 : 0)`, reintento con el doble una vez.
- [ ] Step 1: pruebas que fallan (escriben en `~/ncs-build/ncs-pdf/muestras-etapa4/` y validan con `pdfsig`, `qpdf --check` y, si está el venv, `pyhanko sign validate --trust raíz`): `b_b_rsa`, `b_b_ecdsa`, `b_t_con_tsa_local`, `b_lt_con_ocsp_local`, `dos_firmas_seguidas_validas`, `firma_sobre_xref_en_flujo`, `firma_cifrado_valida`, `visible_en_campo_detectado`, `reserva_chica_se_reintenta`, `ltv_falla_queda_b_t_con_aviso`, `sin_tsa_no_toca_la_red` (una `Red` que falla la prueba si se usa).
- [ ] Step 2–5: implementar; commit `feat(firma): PAdES B-B, B-T y B-LT`.

### Task 6: Llavero de macOS y token PKCS#11

**Files:** Create `plataforma/macos.rs` (LlaveroMac), `pkcs11.rs`, `tests/llavero.rs`, `tests/pkcs11.rs`.

**Interfaces (produce):** `llavero::identidades(llaveros: Option<&[PathBuf]>) -> Vec<IdentidadLlavero { id: String /* huella SHA-256 hex */, info: InfoCertificado }>`; `LlaveroMac::abrir(huella, llaveros) -> Result<LlaveroMac>` (firma con `SecKeyCreateSignature`, `…DigestPKCS1v15SHA256` o `…DigestX962SHA256`; cadena con `SecTrust`). `pkcs11::bibliotecas_habituales() -> Vec<PathBuf>` (existentes); `pkcs11::certificados(modulo, pin) -> Vec<CertToken { ranura, id, info }>`; `TokenPkcs11::abrir(modulo, ranura, id, pin: Zeroizing<String>)` (CKM_RSA_PKCS con DigestInfo; CKM_ECDSA → DER).
- [ ] Step 1: pruebas que fallan: `llavero_temporal_firma` (llavero creado con `security create-keychain` en un directorio temporal, importa el .p12 con `-A`, `set-key-partition-list`, firma y el CMS verifica; borra el llavero al final; nunca toca la lista de búsqueda del usuario), `softhsm_firma` (si `softhsm2-util` está: token en un dir temporal con `SOFTHSM2_CONF`, clave importada, certificado creado con cryptoki, firma y verifica), `pin_erroneo_es_error_pin`.
- [ ] Step 2–5: implementar; commit `feat(firma): Llavero de macOS y token PKCS#11`.

### Task 7: App: ajustes y comandos

**Files:** Create `app/src-tauri/src/firma_digital.rs`; Modify `main.rs`, `Cargo.toml`, `app/src/api.ts`.

**Interfaces (produce):** ajustes en `~/Library/Application Support/NCS PDF/ajustes-firma.json` `{ tsa: string, ltv: bool, pkcs11: string }` (sin secretos). Comandos: `firma_ajustes`, `firma_guardar_ajustes`, `p12_info(ruta, contrasena)`, `llavero_identidades`, `pkcs11_bibliotecas`, `pkcs11_certificados(modulo, pin)`, `firmar_digital(id, origen: Origen, apariencia: Option<AparienciaUi>, destino) -> ResultadoFirma { nivel, avisos }`, `verificar_firmas(id) -> Vec<EstadoFirma>`. `Origen = { tipo: "p12", ruta, contrasena } | { tipo: "llavero", huella } | { tipo: "token", modulo, ranura, id, pin }`. Las firmas con Llavero o token corren fuera del hilo del motor (`spawn_blocking`).
- [ ] Step 1: pruebas que fallan: `ajustes_por_defecto_sin_red` (tsa vacía, ltv false), `ajustes_danados_son_por_defecto`, `ajustes_no_guardan_secretos` (serializar no contiene campos de contraseña), `firmar_p12_de_punta_a_punta` (comando con un .p12 de prueba).
- [ ] Step 2–5; commit `feat(app): comandos de firma digital y ajustes`.

### Task 8: Interfaz

**Files:** Create `firmar/digital.ts` (+test), `firmar/DialogoFirmaDigital.tsx`, `firmar/PanelFirmasDigitales.tsx`, `firmar/AvisoFirmado.tsx`; Modify `cinta/definicion.ts` (+test), `cinta/Iconos.tsx`, `inicio/herramientas.ts` (+test), `menu/definicion.ts`, `App.tsx`, `estilos.css`, `locales/*.json`.

- Cinta Firmar: grupo nuevo `firmaDigital` («Firmar con certificado», principal junto a «Guardar firmado») y `verificarFirmas` («Firmas digitales»). Inicio: `firmaDigital` disponible.
- Diálogo: origen (Archivo .p12/.pfx · Llavero · Token USB), certificado elegido con nombre/emisor/vigencia; apariencia «Invisible» o «Visible en la firma colocada» (usa la firma seleccionada o la única colocada; más de una → pide elegir); texto «Firmado digitalmente por {nombre}» y la fecha; línea de red: «No se contactará ningún servidor» o «Se contactará {url} para el sello de tiempo»; ajustes plegables (URL de TSA, LTV, biblioteca PKCS#11). Guardar como `<nombre>-firmado.pdf`; al terminar, abre la copia y su panel de firmas; muestra el nivel y los avisos.
- Panel y aviso: al abrir un PDF con firmas digitales, banda «Este documento tiene N firmas digitales» + «Ver firmas»; el panel lista cada firma (firmante, hora, sello, integridad, cubre todo / cambios posteriores, confianza, nivel).
- `digital.ts`: `rectApariencia(caja, pagina, lineas) -> RectPt` (agrega una banda de texto debajo, sin salir de la página), `lineasApariencia(nombre, fecha, idioma)`, `resumenEstado(e: EstadoFirma) -> "valida" | "advertencia" | "invalida"`, `textoRed(ajustes, t)`.
- [ ] Step 1: pruebas que fallan: `digital.test.ts` (valores concretos), `definicion.test.ts` (Firmar incluye `firmaDigital` y `verificarFirmas`, textos es/en), `herramientas.test.ts` (`firmaDigital` disponible), prueba de voseo existente.
- [ ] Step 2–5: implementar; `npx vitest run`, `npx tsc --noEmit`; commit `feat(ui): firma digital y panel de firmas`.

### Task 9: Verificación, documentación e instalación

- [ ] Revisión final de toda la rama (revisor independiente); correcciones con prueba que falla primero.
- [ ] `node scripts/avisos-terceros.mjs`, `cargo deny check licenses`, `bash scripts/empaquetar.sh`.
- [ ] App: capturas de la ventana (solo la ventana) del diálogo y del panel; `lsof -i` sin conexiones sin TSA.
- [ ] `docs/etapa4-verificacion.md` (salidas de pdfsig/pyHanko, «Falta probar a mano»), README, instalar en `/Applications` con `ditto`.
