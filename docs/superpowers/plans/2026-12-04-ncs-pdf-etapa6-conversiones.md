# NCS PDF · Etapa 6 (conversiones) — Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Una pestaña **Convertir** en la cinta (y en el inicio, el menú y al soltar archivos) para pasar un PDF a Word
(.docx), a imágenes (PNG/JPG, una por página) y a texto (.txt), y para convertir a PDF imágenes (PNG/JPG/TIFF/HEIC) y
documentos de oficina (Word, Excel, PowerPoint, OpenDocument, RTF) con LibreOffice, que se baja solo si hace falta.

**Architecture:** El motor gana `convertir.rs`: funciones libres que abren su propia copia del documento (bytes y
contraseña) en el hilo que las llama, así una conversión larga no frena el visor (el contexto de MuPDF es por hilo).
Informan el avance con un `FnMut(hecho, total) -> bool` que, si devuelve `false`, cancela; nunca dejan un archivo a
medias. PDF → Word con el escritor DOCX de MuPDF (`DocumentWriter` formato `"docx"`), → texto con `TextPage`, →
imágenes con `to_pixmap` (PNG de MuPDF; JPG con el crate `jpeg-encoder`). Imágenes → PDF con MuPDF (cada imagen se
abre como documento —un TIFF de varias páginas da varias— y se pasa a PDF). La app suma `convertir.rs` (comandos con
avance por `tauri::ipc::Channel`, una conversión a la vez, cancelar), `libreoffice/` (ubicar, convertir con
`soffice --headless` y un perfil propio, bajar e instalar una versión fijada con su SHA-256 y la firma de The Document
Foundation) y HEIC → JPG con `sips` de macOS. La interfaz suma `convertir/` (lógica pura, diálogos de opciones, avance y
descarga) y la conecta a la cinta, el inicio, el menú y el arrastrar y soltar.

**Tech Stack:** lo de las etapas 1–5. Nuevo en Rust: `jpeg-encoder` (MIT OR Apache-2.0) en el motor; `ureq` y `sha2`
(ya en el árbol por `ncs-pdf-firma`) en la app. Sin dependencias nuevas de npm. Herramientas del sistema (macOS, no
enlazadas): `sips`, `hdiutil`, `ditto`, `codesign`. Para verificar: `unzip` (el .docx es un ZIP), `pdftotext`, `qpdf`,
LibreOffice (ya instalado en este Mac: 26.8.3.1 en `/Applications`).

**Spec:** `docs/superpowers/specs/2026-12-01-ncs-pdf-design.md` §2.4, §2.5, §2.9, §4, §6.3 y §8.

## Global Constraints

- Las de las etapas 1–5: AGPL con cabecera SPDX en cada archivo nuevo, licencias compatibles (`cargo deny` y la
  revisión de npm en verde; `THIRD-PARTY-NOTICES.md` regenerado con `scripts/avisos-terceros.mjs`), compilar fuera de
  iCloud (`source scripts/entorno.sh`), textos solo en `locales/*.json` (es con «usted», sin voseo; mayúscula solo al
  inicio; en en.json la traducción), no publicar nada (ni repo ni releases).
- **Nada sale de la computadora** (spec §4). La única conexión nueva es bajar LibreOffice, y solo cuando el usuario lo
  acepta en el diálogo; nunca se manda un documento. Las conversiones son locales.
- **Nunca se pisa nada sin querer**: el destino de Word, texto y PDF se elige con el diálogo de guardar del sistema
  (que confirma si reemplaza); las imágenes van a una carpeta elegida y, si alguno de los nombres ya existe, se
  pregunta antes. El documento abierto nunca se modifica. Cada archivo se escribe de forma atómica
  (`componer::escribir_atomico`, o temporal en la misma carpeta + `rename`); cancelar o fallar no deja nada a medias.
- **LibreOffice no va en el instalador** (spec §6.3): se usa `/Applications/LibreOffice.app` si existe; si no, el que
  NCS PDF bajó a `~/Library/Application Support/NCS PDF/libreoffice/LibreOffice.app`; si no hay ninguno, se ofrece
  bajarlo. Versión fijada **26.8.3.1**, del archivo permanente de The Document Foundation:
  - aarch64: `https://downloadarchive.documentfoundation.org/libreoffice/old/26.8.3.1/mac/aarch64/LibreOffice_26.8.3.1_MacOS_aarch64.dmg`,
    300731117 bytes, SHA-256 `66524a2350123ab7dfd48c76be86f3e8e371fb2e2acb606cd0e734e9aa455454`.
  - x86_64: `https://downloadarchive.documentfoundation.org/libreoffice/old/26.8.3.1/mac/x86_64/LibreOffice_26.8.3.1_MacOS_x86-64.dmg`,
    309964250 bytes, SHA-256 `b9d0061af6f447c2aa3a866a11a77d66e56fe1b7cbd7020442ade7a92a3a6f6b`.
  - Después de copiar el `.app`: `codesign --verify --deep --strict` y equipo firmante `TeamIdentifier=7P5S3ZLCN7`
    (The Document Foundation). Si algo no coincide, se borra y no queda instalado.
- **Restricciones del autor**: sin el permiso de copiar (`Permission::COPY` en `/P`), no se convierte a Word ni a texto
  (`EngineError::Restringido`); a imágenes sí (es como imprimir).
- Windows y Linux son un paso posterior (spec §3): lo que usa herramientas de macOS (`sips`, `hdiutil`, `codesign`,
  rutas de `/Applications`) va bajo `#[cfg(target_os = "macos")]`; en otro sistema esas funciones devuelven un error
  claro («no disponible en este sistema»), no un pánico.

## Review Focus

1. **Fotos del teléfono**: un JPG con orientación EXIF 6 (girada 90°) da una página **vertical** como se ve en Vista
   Previa, no acostada. → Task 2 (`jpg_con_orientacion_exif_sale_derecho`).
2. **Documento largo**: convertir 300 páginas a imágenes no congela el visor (corre fuera del hilo del motor) y
   cancelar a la mitad no deja archivos de esa tanda ni temporales. → Task 1 (`cancelar_no_deja_nada`) y Task 3
   (`conversion_no_bloquea_el_motor`).
3. **LibreOffice que no termina** (un .docx con contraseña, un archivo dañado): a los 180 s, o al cancelar, se mata el
   proceso y se informa; no queda un `soffice` colgado. → Task 3 (`soffice_colgado_se_corta`).
4. **Descarga alterada o a medias**: suma distinta, tamaño distinto, o un `.app` sin la firma de The Document
   Foundation → no se instala nada y no queda el `.part`. → Task 4 (`suma_distinta_no_instala`,
   `app_sin_firma_de_tdf_se_rechaza`).
5. **PDF con contraseña o con restricciones**: se convierte con la contraseña con la que se abrió; sin permiso de copiar,
   Word y texto se niegan con explicación e imágenes funciona. → Task 1 (`cifrado_se_convierte`,
   `sin_permiso_de_copiar`).

---

## Estructura de archivos

```
crates/ncs-pdf-core/src/convertir.rs        NUEVO: Fuente, a_word, a_texto, a_imagenes, nombres_imagenes, imagenes_a_pdf
crates/ncs-pdf-core/src/{lib,engine,error,types}.rs  Engine::fuente, errores Cancelado y FormatoNoAdmitido
crates/ncs-pdf-core/tests/convertir.rs      NUEVO
app/src-tauri/src/convertir.rs              NUEVO: comandos, una conversión a la vez, cancelar, avance
app/src-tauri/src/libreoffice/mod.rs        NUEVO: ubicar, convertir con soffice
app/src-tauri/src/libreoffice/descarga.rs   NUEVO: versión fijada, bajar, verificar, instalar
app/src-tauri/src/heic.rs                   NUEVO: HEIC/HEIF → JPG con sips (macOS)
app/src-tauri/src/main.rs, Cargo.toml       registrar comandos; ureq, sha2
app/src/convertir/archivos.ts (+test)       clasificar archivos, nombres por defecto, avance en texto
app/src/convertir/DialogoImagenes.tsx       formato, resolución, páginas
app/src/convertir/DialogoProgreso.tsx       barra y cancelar (conversiones y descarga)
app/src/convertir/DialogoLibreOffice.tsx    ofrecer la descarga
app/src/convertir/usarConvertir.ts          hook con los flujos (App.tsx solo lo conecta)
app/src/cinta/definicion.ts (+test), cinta/Iconos.tsx, inicio/herramientas.ts (+test), inicio/Iconos.tsx,
app/src/menu/definicion.ts (+test), App.tsx, api.ts, estilos.css, locales/es.json, locales/en.json
docs/etapa6-verificacion.md, README.md, docs/ideas-1.1.md, THIRD-PARTY-NOTICES.md
```

---

### Task 1: Motor — desde PDF a Word, texto e imágenes

**Files:**
- Create: `crates/ncs-pdf-core/src/convertir.rs`, `crates/ncs-pdf-core/tests/convertir.rs`
- Modify: `crates/ncs-pdf-core/src/{lib.rs,engine.rs,error.rs,types.rs}`, `crates/ncs-pdf-core/Cargo.toml`
  (`jpeg-encoder = "0.7"`, sin rasgos por defecto que traigan dependencias)

**Interfaces:**
- Consumes: `Doc` (`bytes`, `contrasena`, `locked`), `doc::permisos` (agregar el permiso de copiar), `escribir_atomico`,
  `MAX_PIXELES`, los ayudantes de `tests/common` que arman PDF (con texto, cifrados, con `/P`).
- Produces (todo `pub`, reexportado en `lib.rs`):
  - `pub struct Fuente { pub bytes: Arc<Vec<u8>>, pub contrasena: Option<String> }`
  - `Engine::fuente(&self, id: DocId) -> Result<Fuente, EngineError>` (`Locked` si sigue bloqueado)
  - `#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)] #[serde(rename_all = "lowercase")] pub enum FormatoImagen { Png, Jpg }`
  - `#[derive(Deserialize, Clone, Debug)] #[serde(rename_all = "camelCase")] pub struct OpcionesImagenes { pub formato: FormatoImagen, pub ppp: u32, pub paginas: Vec<u32>, pub carpeta: PathBuf, pub base: String }`
    (`paginas` base 0, vacío = todas; `ppp` acotado a 36..=600)
  - `pub type Avance<'a> = &'a mut dyn FnMut(u32, u32) -> bool;` (hecho, total; `false` = cancelar)
  - `pub fn a_word(f: &Fuente, destino: &Path, avance: Avance) -> Result<(), EngineError>`
  - `pub fn a_texto(f: &Fuente, destino: &Path, avance: Avance) -> Result<usize, EngineError>` (caracteres escritos, sin
    contar espacios: 0 = el PDF no tiene texto, probablemente escaneado)
  - `pub fn a_imagenes(f: &Fuente, o: &OpcionesImagenes, avance: Avance) -> Result<Vec<PathBuf>, EngineError>`
  - `pub fn nombres_imagenes(base: &str, paginas: &[u32], total: u32, formato: FormatoImagen) -> Vec<String>`
  - `EngineError::Cancelado` y `EngineError::FormatoNoAdmitido(String)` (el nombre del archivo).

- [ ] **Step 1: Pruebas que fallan** en `tests/convertir.rs` (con los PDF de `tests/common`):
  - `word_tiene_el_texto`: PDF de 2 páginas con «Contrato de prueba» y «Segunda página» → el `.docx` es un ZIP
    cuyo `word/document.xml` contiene ambas frases (leer con `std::process::Command("unzip", ["-p", ruta, "word/document.xml"])`).
  - `texto_por_paginas`: el `.txt` es UTF-8, contiene «Contrato de prueba», «Segunda página» y «ñandú» (que el PDF
    tenga ese texto), las páginas separadas por `\u{000C}` (salto de página, como `pdftotext`), y `a_texto` devuelve > 0.
  - `texto_vacio_devuelve_cero`: PDF solo con un rectángulo dibujado → `Ok(0)` y el archivo existe.
  - `imagenes_png_y_jpg`: 3 páginas, `paginas: [0, 2]`, `ppp: 144` → dos archivos `base-1.png`, `base-3.png`; el PNG
    de una página A4 mide 1191 × 1684 px (± 1); con `Jpg` empiezan con `FF D8 FF` y miden lo mismo.
  - `nombres_con_ceros`: `nombres_imagenes("contrato", &[0, 9, 11], 12, Png)` → `["contrato-01.png", "contrato-10.png", "contrato-12.png"]`;
    con `total` 9 → sin ceros; `paginas` vacío = todas.
  - `imagen_enorme_se_achica`: página de 14400 × 14400 pt a 600 ppp → se escribe igual, con ancho × alto ≤ `MAX_PIXELES`.
  - `cancelar_no_deja_nada`: el avance devuelve `false` en la 2.ª página → `Err(Cancelado)`; para Word y texto no existe
    el destino; para imágenes no queda ninguna imagen de la tanda; en la carpeta no queda ningún temporal.
  - `cifrado_se_convierte`: PDF cifrado con contraseña de apertura, `Fuente { contrasena: Some(..) }` → Word y texto OK;
    con contraseña equivocada o `None` → `Err(Locked)`.
  - `sin_permiso_de_copiar`: `/P` sin el bit de copiar → Word y texto `Err(Restringido)`, imágenes OK.
  - `avance_llega_al_total`: las llamadas a `avance` van de `(0, n)` … `(n, n)`, crecientes.
  - `no_toca_el_documento_abierto`: después de convertir con `Engine::fuente`, `Engine::bytes` es igual al archivo.
- [ ] **Step 2:** `cargo test -p ncs-pdf-core --test convertir` → no compila (falta `convertir`).
- [ ] **Step 3: Implementar** `convertir.rs` con las firmas de arriba. Abrir `PdfDocument::from_bytes` y autenticar
  con la contraseña en el hilo que llama. Word: `DocumentWriter::new(temporal, "docx", "")`, por página `begin_page(bounds)`,
  `page.run(&dev, &Matrix::IDENTITY)`, `end_page`; soltar el escritor y `rename` del temporal (misma carpeta, nombre
  `.<destino>.ncs-tmp`) al destino; ante error o cancelación, borrar el temporal. Texto: `TextPage::to_text` por
  página, unidas con `\u{000C}`, con `escribir_atomico`. Imágenes: escala `ppp / 72`, reducida si `ancho × alto`
  pasaría `MAX_PIXELES`; `to_pixmap` sin alfa, con anotaciones (como se ve en pantalla); PNG con `Pixmap::write_to`,
  JPG con `jpeg_encoder` calidad 90 (RGB); cada una con `escribir_atomico`; si se cancela o falla, borrar las ya escritas
  de esta tanda. El permiso de copiar se lee como en `doc::permisos` (devolver también `COPY`).
- [ ] **Step 4:** `cargo test -p ncs-pdf-core` → todo en verde (las de etapas anteriores también).
- [ ] **Step 5: Commit** `feat(core): convertir PDF a Word, texto e imágenes`

### Task 2: Motor — imágenes a PDF

**Files:**
- Modify: `crates/ncs-pdf-core/src/convertir.rs`, `crates/ncs-pdf-core/tests/convertir.rs`, `tests/common/mod.rs`

**Interfaces:**
- Consumes: `Avance`, `EngineError::{Cancelado, FormatoNoAdmitido}` (Task 1); el injerto de páginas de `componer.rs`.
- Produces: `pub fn imagenes_a_pdf(rutas: &[PathBuf], destino: &Path, avance: Avance) -> Result<u32, EngineError>`
  (páginas escritas; `avance` cuenta archivos). Admite por contenido PNG, JPEG y TIFF (la extensión no manda: un
  `.jpg` que en realidad es PNG funciona; un `.txt` renombrado a `.png` da `FormatoNoAdmitido(nombre)`). HEIC/HEIF
  llegan ya convertidos a JPG por la app (Task 3); si llegan acá, `FormatoNoAdmitido`.

- [ ] **Step 1: Pruebas que fallan** (ayudantes nuevos en `tests/common`: `png(ancho, alto)`, `jpg(ancho, alto)` con
  `jpeg-encoder` como dev-dependency, `jpg_con_orientacion(ancho, alto, o)` que inserta un segmento APP1 `Exif` con la
  etiqueta Orientation = `o` después del SOI, y `tiff_de_dos_paginas()` armado a mano —TIFF sin comprimir, dos IFD—):
  - `tres_imagenes_tres_paginas`: PNG 200×100 (sin resolución) + JPG 100×200 + PNG → 3 páginas, en ese orden; la 1.ª
    apaisada y la 2.ª vertical; `qpdf --check` pasa.
  - `tamano_segun_resolucion`: PNG 300×300 con `pHYs` de 300 ppp → página de 72 × 72 pt (± 0,5). Sin resolución, la
    que MuPDF supone (documentarla en el comentario de la función).
  - `jpg_con_orientacion_exif_sale_derecho`: `jpg_con_orientacion(200, 100, 6)` → página vertical (alto > ancho), y al
    dibujarla, la mitad que en el JPG era la izquierda (pintada de rojo) queda **arriba**.
  - `tiff_de_varias_paginas`: → 2 páginas.
  - `imagen_gigante_cabe`: PNG 20000×100 sin resolución → la página no pasa de 14400 pt de lado (límite de PDF),
    proporción conservada.
  - `no_es_imagen`: un archivo de texto llamado `foto.png` → `Err(FormatoNoAdmitido("foto.png"))` y no existe el destino.
  - `cancelar_imagenes`: avance `false` en el 2.º archivo → `Err(Cancelado)`, sin destino ni temporales.
- [ ] **Step 2:** correr `cargo test -p ncs-pdf-core --test convertir` → las nuevas fallan.
- [ ] **Step 3: Implementar** `imagenes_a_pdf`: por archivo, `Document::from_bytes(bytes, nombre)` y
  `convert_to_pdf(0, -1, 0)`; injertar sus páginas en un `PdfDocument` nuevo; si la orientación EXIF no queda
  aplicada por MuPDF, armar la página a mano (`/MediaBox` girado y la imagen con la matriz de esa orientación);
  limitar el lado a 14400 pt; guardar con `escribir_atomico`.
- [ ] **Step 4:** `cargo test -p ncs-pdf-core` en verde.
- [ ] **Step 5: Commit** `feat(core): imágenes a PDF (PNG, JPG, TIFF), derechas según EXIF`

### Task 3: App — comandos de conversión, LibreOffice y HEIC

**Files:**
- Create: `app/src-tauri/src/convertir.rs`, `app/src-tauri/src/libreoffice/mod.rs`, `app/src-tauri/src/heic.rs`
- Modify: `app/src-tauri/src/main.rs`, `app/src-tauri/Cargo.toml`, `app/src-tauri/src/pruebas.rs`

**Interfaces:**
- Consumes: `Engine::fuente`, `a_word`, `a_texto`, `a_imagenes`, `imagenes_a_pdf`, `OpcionesImagenes` (Tasks 1–2);
  `Engine::open` para comprobar que el PDF de LibreOffice abre; el directorio de datos de `main.rs`
  (`data_dir()/"NCS PDF"`).
- Produces (comandos Tauri; la interfaz los llama por `api.ts`):
  - `#[derive(Serialize, Clone)] #[serde(rename_all = "camelCase")] pub struct Avance { pub hecho: u64, pub total: u64 }`
  - `#[derive(Serialize, Debug)] #[serde(tag = "tipo", content = "detalle")] pub enum ErrorConversion { Cancelado, Ocupado, SinLibreOffice, LibreOffice(String), TiempoAgotado, NoDisponible, Descarga(String), Verificacion(String), Motor(EngineError) }`
    (`From<EngineError>`: `Cancelado` → `Cancelado`, el resto → `Motor`).
  - `convertir_a_word(id: DocId, destino: String, avance: Channel<Avance>) -> Result<(), ErrorConversion>`
  - `convertir_a_texto(id, destino, avance) -> Result<usize, ErrorConversion>`
  - `convertir_a_imagenes(id, opciones: OpcionesImagenes, avance) -> Result<Vec<String>, ErrorConversion>`
  - `archivos_existentes(carpeta: String, nombres: Vec<String>) -> Vec<String>` (los que ya están)
  - `convertir_a_pdf(rutas: Vec<String>, destino: String, avance) -> Result<(), ErrorConversion>`: todas imágenes →
    `imagenes_a_pdf` (HEIC/HEIF antes por `heic::a_jpg`); un solo documento de oficina → LibreOffice. Otra mezcla →
    `Motor(FormatoNoAdmitido(..))`.
  - `cancelar_conversion()`; `estado_libreoffice() -> EstadoLibreOffice { disponible: bool, origen: Option<String> /* "aplicaciones" | "descargado" */, puedeDescargar: bool, tamanoMb: u32 }`
    (`puedeDescargar` y `tamanoMb` los completa Task 4; acá `false` y 0).
  - En `libreoffice/mod.rs`: `pub fn ubicar(datos: &Path) -> Option<(PathBuf, &'static str)>` (ruta de `soffice`, origen)
    y `pub fn a_pdf(soffice: &Path, perfil: &Path, entrada: &Path, destino: &Path, limite: Duration, cancelar: &AtomicBool) -> Result<(), ErrorConversion>`.
  - En `heic.rs`: `pub fn a_jpg(entrada: &Path, salida: &Path) -> Result<(), ErrorConversion>` (`NoDisponible` fuera de macOS).
- Extensiones de oficina: `doc docx odt rtf xls xlsx ods ppt pptx odp` (sin distinguir mayúsculas). Imágenes:
  `png jpg jpeg tif tiff heic heif`.

- [ ] **Step 1: Pruebas que fallan** (en `pruebas.rs` o un módulo `#[cfg(test)]` de cada archivo):
  - `conversion_no_bloquea_el_motor`: mientras `convertir_a_imagenes` de un PDF de 300 páginas corre en otro hilo,
    `Engine::render` de la página 0 del mismo documento responde en < 1 s.
  - `una_a_la_vez`: con una conversión en curso, otra devuelve `Ocupado`; al terminar la primera, la siguiente funciona.
  - `cancelar_corta`: `cancelar_conversion` durante una conversión larga → `Cancelado` (y nada escrito).
  - `soffice_colgado_se_corta`: con un `soffice` falso (script `#!/bin/sh` que hace `sleep 30`) y `limite` de 1 s →
    `TiempoAgotado` en < 3 s y el proceso ya no existe (`kill -0 <pid>` falla); con `cancelar` en `true` → `Cancelado`.
  - `soffice_sin_salida`: script que termina con 0 sin escribir el PDF → `LibreOffice(..)`.
  - `docx_real_a_pdf` (se salta con un aviso si no hay `/Applications/LibreOffice.app`): un `.docx` armado en la prueba
    con LibreOffice mismo (o un `.rtf` escrito a mano, `{\rtf1 Hola NCS}`) → PDF que `Engine::open` abre y cuyo texto
    contiene la frase.
  - `ubicar_prefiere_aplicaciones`: con una carpeta de datos que tiene un `soffice` descargado falso y `/Applications`
    con LibreOffice → el de `/Applications` (ver Step 3: la raíz de `/Applications` es parámetro para poder probarla).
  - `heic_a_pdf` (macOS): HEIC generado en la prueba con `sips -s format heic` desde un PNG → `convertir_a_pdf` da
    1 página.
- [ ] **Step 2:** `cargo test -p ncs-pdf-app` → no compila.
- [ ] **Step 3: Implementar.** Cada comando: `Engine::fuente` (rápido, en el hilo del motor) y la conversión en
  `spawn_blocking`, con un `Arc<AtomicBool>` guardado en un `Mutex<Option<..>>` de estado de Tauri (una a la vez);
  el avance de la conversión manda `Avance` por el `Channel` y devuelve `!cancelado`. LibreOffice:
  `soffice --headless --norestore --nologo --nodefault -env:UserInstallation=file://<perfil> --convert-to pdf --outdir <temporal> <entrada>`,
  con el perfil en `datos/libreoffice-perfil` (persistente: la primera vez tarda) y, al crearlo, un
  `user/registrymodifications.xcu` que apaga la búsqueda de actualizaciones
  (`/org.openoffice.Office.Jobs/Jobs/org.openoffice.Office.Jobs:Job['UpdateCheck']/Arguments` `AutoCheckEnabled` = false);
  esperar con `try_wait` cada 100 ms hasta el límite (180 s en la app) o `cancelar`, y entonces `kill` + `wait`; leer el
  PDF del temporal, comprobar que abre con el motor y escribirlo con `escribir_atomico`; borrar el temporal siempre.
  `ubicar` mira `<aplicaciones>/LibreOffice.app/Contents/MacOS/soffice` (por defecto `/Applications`) y después
  `datos/libreoffice/LibreOffice.app/Contents/MacOS/soffice`. HEIC: `sips -s format jpeg <entrada> --out <temporal>.jpg`.
- [ ] **Step 4:** `cargo test -p ncs-pdf-app` en verde (y el resto del workspace).
- [ ] **Step 5: Commit** `feat(app): comandos de conversión, LibreOffice sin ventana y HEIC`

### Task 4: App — bajar e instalar LibreOffice

**Files:**
- Create: `app/src-tauri/src/libreoffice/descarga.rs`
- Modify: `app/src-tauri/src/libreoffice/mod.rs`, `app/src-tauri/src/convertir.rs`, `app/src-tauri/src/main.rs`,
  `app/src-tauri/Cargo.toml`

**Interfaces:**
- Consumes: `ErrorConversion`, `Avance`, el estado de «una a la vez» y `cancelar_conversion` (Task 3).
- Produces:
  - `pub struct Paquete { pub version: &'static str, pub url: &'static str, pub tamano: u64, pub sha256: &'static str }`
    y `pub fn paquete() -> Option<&'static Paquete>` (el de esta arquitectura; `None` fuera de macOS). Valores: los de
    Global Constraints, tal cual.
  - `pub fn bajar(url: &str, tamano: u64, sha256: &str, destino: &Path, avance: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), ErrorConversion>`:
    escribe en `<destino>.part`, corta si llegan más bytes que `tamano`, compara tamaño y SHA-256 y recién ahí renombra;
    ante cualquier error o cancelación borra el `.part`.
  - `pub fn instalar(dmg: &Path, datos: &Path, equipo: &str) -> Result<PathBuf, ErrorConversion>`: `hdiutil attach -nobrowse -readonly -noautoopen -mountpoint <temporal>`,
    `ditto` de `LibreOffice.app` a `datos/libreoffice.tmp/`, `hdiutil detach` siempre, `codesign --verify --deep --strict`
    y `codesign -dv` con `TeamIdentifier=<equipo>`; si pasa, `rename` a `datos/libreoffice/`; si no, borrar y
    `Verificacion(..)`. Borra el `.dmg` al final en ambos casos.
  - Comando `descargar_libreoffice(avance: Channel<Avance>) -> Result<(), ErrorConversion>`; `estado_libreoffice`
    completa `puedeDescargar` (`paquete().is_some()`) y `tamanoMb`.

- [ ] **Step 1: Pruebas que fallan** (servidor HTTP de prueba con `std::net::TcpListener` en `127.0.0.1:0`, que sirve
  unos bytes fijos; `bajar` acepta `http://` solo para estas pruebas a través de la URL, la app usa la del paquete):
  - `baja_y_verifica`: bytes conocidos, su SHA-256 → existe `destino`, no existe `.part`, avance llega a `(tamano, tamano)`.
  - `suma_distinta_no_instala`: SHA-256 de otra cosa → `Verificacion`, no existen `destino` ni `.part`.
  - `mas_bytes_que_lo_esperado`: el servidor manda el doble → error y sin archivos.
  - `cancelar_descarga`: avance `false` a la mitad → `Cancelado`, sin archivos.
  - `app_sin_firma_de_tdf_se_rechaza` (macOS): DMG armado con `hdiutil create -srcfolder` con un `LibreOffice.app`
    mínimo firmado ad hoc (`codesign -s -`) → `instalar(.., "7P5S3ZLCN7")` da `Verificacion`, no existe
    `datos/libreoffice/` ni `libreoffice.tmp/`, y el volumen quedó desmontado (`hdiutil info` no lo lista).
  - `paquete_fijado`: `paquete()` en aarch64 devuelve la URL, el tamaño y la suma de Global Constraints.
  - `descarga_real` (`#[ignore]`, red): baja e instala el paquete de esta arquitectura en una carpeta temporal y
    `ubicar` lo encuentra; correrla una vez a mano y anotar el resultado en la verificación.
- [ ] **Step 2:** `cargo test -p ncs-pdf-app libreoffice` → falla.
- [ ] **Step 3: Implementar** con `ureq` (mismo armado de TLS que `ncs-pdf-firma/src/red.rs`: TLS nativo y raíces de la
  plataforma, `user_agent("NCS PDF")`, sin tiempo global —son 300 MB— pero con tiempo de conexión y de lectura de
  30 s) y `sha2`. El comando corre en `spawn_blocking` con el mismo «una a la vez» y cancelar de Task 3.
- [ ] **Step 4:** `cargo test -p ncs-pdf-app` en verde; `cargo deny check` en verde.
- [ ] **Step 5: Commit** `feat(app): bajar LibreOffice verificado (SHA-256 y firma de The Document Foundation)`

### Task 5: Interfaz — pestaña Convertir, inicio, menú y soltar archivos

**Files:**
- Create: `app/src/convertir/archivos.ts`, `archivos.test.ts`, `DialogoImagenes.tsx`, `DialogoProgreso.tsx`,
  `DialogoLibreOffice.tsx`, `usarConvertir.ts`
- Modify: `app/src/cinta/definicion.ts` (+test), `cinta/Iconos.tsx`, `inicio/herramientas.ts` (+test),
  `inicio/Iconos.tsx`, `menu/definicion.ts` (+test), `App.tsx`, `api.ts`, `estilos.css`, `locales/es.json`, `locales/en.json`

**Interfaces:**
- Consumes: los comandos de Tasks 3–4 (`api.ts` los envuelve con `Channel` de `@tauri-apps/api/core`); `pedirDestino`
  de `App.tsx` (diálogo de guardar que confirma reemplazar) generalizado para recibir la extensión; `parsearRangos` de
  `organizador/rangos.ts`; `mensajeError` de `api.ts`.
- Produces:
  - Cinta: pestaña `"convertir"` con `g(0, "aWord", "aImagenes", "aTexto")` y `{ id: "aPdf", grupo: 1, principal: true }`;
    el documento se muestra en modo `"leer"` (ya lo hace `modoDePestana`).
  - Inicio: grupo `convertir` con `aWord`, `aImagenes`, `aTexto`, `aPdf`, sin «próximamente». Las tres primeras piden un
    PDF, lo abren en una pestaña y siguen con el flujo; `aPdf` pide los archivos a convertir.
  - Menú: en Archivo, después de «Guardar como…», un grupo `convertirWord`, `convertirImagenes`, `convertirTexto`,
    `convertirAPdf`; en el menú de la cinta, `cintaConvertir` con `CmdOrCtrl+Alt+C`.
  - Soltar en la ventana: los PDF se abren como hasta ahora; las imágenes y documentos de oficina soltados (sin PDF)
    empiezan «Convertir a PDF» con esos archivos.
  - `archivos.ts` (puro): `tipoArchivo(ruta): "pdf" | "imagen" | "oficina" | "otro"`;
    `planAPdf(rutas): { tipo: "imagenes"; rutas } | { tipo: "oficina"; ruta } | { error: "mezcla" | "variasOficina" | "noAdmitido"; nombre? }`;
    `nombreDestino(ruta, ext)` (`/a/Contrato.final.docx`, `"pdf"` → `Contrato.final.pdf`; de un PDF a Word →
    `<nombre>.docx`; a texto → `<nombre>.txt`); `porcentaje(avance)` (0–100 entero, `total` 0 → 0).

- [ ] **Step 1: Pruebas que fallan** (`archivos.test.ts` y las de cinta, inicio y menú):
  - `tipoArchivo` con mayúsculas (`FOTO.HEIC` → imagen, `planilla.XLSX` → oficina, `notas.txt` → otro).
  - `planAPdf`: tres imágenes → `imagenes` en el mismo orden; un `.docx` → `oficina`; imagen + `.docx` → `mezcla`;
    dos `.docx` → `variasOficina`; un `.txt` → `noAdmitido` con su nombre.
  - `nombreDestino` con puntos en el nombre y sin extensión.
  - Cinta: `pestanasVisibles()` incluye `convertir` con esas cuatro herramientas; inicio: el grupo `convertir` ya no es
    «próximamente»; menú: los ids nuevos tienen texto en es y en en (como las pruebas de locales existentes).
- [ ] **Step 2:** `cd app && npx vitest run` → fallan las nuevas.
- [ ] **Step 3: Implementar.**
  - `usarConvertir.ts` arma los flujos y deja a `App.tsx` solo los enganches (cinta, inicio, menú, soltar):
    - **A Word / a texto**: diálogo de guardar con `nombreDestino`, `DialogoProgreso` (barra, «Cancelar»), y al terminar
      un aviso con «Mostrar en Finder» (`revealItemInDir` de `@tauri-apps/plugin-opener`). Si `a_texto` devolvió 0: aviso
      «El PDF no tiene texto que se pueda copiar (puede ser un escaneo)».
    - **A imágenes**: `DialogoImagenes` (formato PNG/JPG, resolución 72/150/300 ppp —150 por defecto—, páginas: todas o
      un rango con `parsearRangos`, con el error en línea), después elegir carpeta (`open({ directory: true })`, por
      defecto la del PDF), `archivos_existentes` y, si hay, `DialogoConfirmar` «Ya existen N archivos con esos nombres.
      ¿Reemplazarlos?»; avance; aviso con «Mostrar en Finder».
    - **A PDF**: elegir archivos (`open({ multiple: true })` con filtro de imágenes y documentos), `planAPdf`; si es de
      oficina y `estado_libreoffice().disponible` es falso, `DialogoLibreOffice` («Para convertir documentos de oficina,
      NCS PDF usa LibreOffice, gratuito y de código abierto. Se baja una sola vez (unos 300 MB) desde el sitio oficial de
      LibreOffice. ¿Bajarlo ahora?»; si `puedeDescargar` es falso, solo explica cómo instalarlo a mano) y la descarga con
      `DialogoProgreso` en MB; después diálogo de guardar (`nombreDestino(primera, "pdf")`), avance, y el PDF nuevo se
      abre en una pestaña.
    - Errores por `tipo` → `convertir.error.<tipo>`; `Motor` → `mensajeError`. `Cancelado` no muestra error.
  - Íconos nuevos en el estilo de los existentes. Mientras corre una conversión, las acciones de convertir quedan
    desactivadas (la app no se bloquea: se puede seguir leyendo).
- [ ] **Step 4:** `npx vitest run` en verde, `npx tsc --noEmit` sin errores, y la app compila (`cargo build -p ncs-pdf-app`).
- [ ] **Step 5: Commit** `feat(ui): pestaña Convertir, conversiones desde el inicio, el menú y al soltar archivos`

### Task 6: Verificación, documentos e instalador

**Files:**
- Create: `docs/etapa6-verificacion.md`
- Modify: `README.md`, `docs/ideas-1.1.md`, `THIRD-PARTY-NOTICES.md`

- [ ] **Step 1:** `bash scripts/empaquetar.sh` (licencias de Rust y npm, avisos regenerados, `.app` y `.dmg` con firma ad
  hoc, `codesign --verify --deep --strict`); `cargo deny check`; `cargo clippy --workspace --all-targets` sin avisos
  nuevos en los archivos de esta etapa; todas las pruebas (Rust y vitest) con sus totales.
- [ ] **Step 2: Muestras reales** (en `~/ncs-build/ncs-pdf/muestras-etapa6/`, sin tocar los originales): un PDF de
  varias páginas con tablas e imágenes → Word (abrirlo con LibreOffice `--convert-to pdf` y comparar el texto con
  `pdftotext`), → texto, → PNG y JPG; una foto HEIC del sistema y un JPG con EXIF girado → PDF; un `.docx`, un `.xlsx`
  y un `.pptx` armados con LibreOffice → PDF (`qpdf --check`). Correr una vez `descarga_real` y anotar tiempo y
  resultado. Con `lsof -i -p <pid>` durante una conversión: ninguna conexión.
- [ ] **Step 3:** `docs/etapa6-verificacion.md` con el formato de la etapa 5 (tabla automática, muestras, «Falta
  probar a mano» para Nico: abrir el .docx en Word, convertir sus propios documentos, la descarga en un Mac sin
  LibreOffice). README: la sección de conversiones y LibreOffice bajo demanda. `ideas-1.1.md`: lo que se haya
  diferido. Instalar en `/Applications` con `ditto` y comprobar que abre.
- [ ] **Step 4: Commit** `docs: verificación de la etapa 6`

### Task 7: Motor — escritor de Word propio (enmienda del 2026-12-04)

Motivo: en la verificación (Task 6) el escritor DOCX de MuPDF dio archivos que LibreOffice no abre (reparados con
`docx.rs`), **pierde las imágenes y el texto que sigue a una imagen** en la misma página. El spec (§8) pide «texto e
imágenes, maquetación aproximada»: perder texto es inaceptable. Se reemplaza por un escritor propio a partir del texto
estructurado de MuPDF, que ya es confiable (es el que usan la búsqueda y la edición).

**Files:**
- Modify: `crates/ncs-pdf-core/src/docx.rs` (pasa de reparar a escribir), `crates/ncs-pdf-core/src/convertir.rs`
  (`a_word` usa el escritor propio; misma firma, avance, cancelación, permisos y escritura atómica),
  `crates/ncs-pdf-core/tests/convertir.rs`, `Cargo.toml` (quitar el rasgo `docx-output` de `mupdf`: ya no se usa y
  achica el programa), `THIRD-PARTY-NOTICES.md` (regenerar), `docs/etapa6-verificacion.md`, `README.md`, `docs/ideas-1.1.md`.

**Interfaces:**
- Consumes: `a_word(f, destino, avance)` de Task 1 (no cambia la firma); `escribir_atomico`.
- Produces: `docx.rs` con `pub(crate) struct Documento` armado página por página y `fn escribir(&self) -> Vec<u8>`
  (los nombres internos quedan a criterio; solo `a_word` es público).

**Qué se escribe** (por página, `to_text_page(PRESERVE_IMAGES | PRESERVE_WHITESPACE)`, bloques en el orden de MuPDF):
- Bloque de texto → un párrafo (`w:p`); sus líneas unidas con un espacio (si la línea termina en guion, sin espacio y
  sin el guion solo si la siguiente empieza en minúscula); corridas (`w:r`) por tramos de igual letra, tamaño (en
  medios puntos, redondeado a entero), color (`argb` → `w:color` RRGGBB, se omite si es negro), negrita y cursiva
  (`Font::is_bold`/`is_italic` o el nombre con «Bold»/«Italic»/«Oblique»). Nombre de letra sin el prefijo de subconjunto
  `ABCDEF+` ni el sufijo de estilo (`-Bold`, `,Italic`…) → `w:rFonts` ascii/hAnsi/cs.
- Bloque de imagen → PNG (`Image::to_pixmap`, a RGB/escala de grises si trae alfa o CMYK, PNG con `write_to`) en
  `word/media/imagenN.png`, en línea (`wp:inline`) con su tamaño en EMU (1 pt = 12700 EMU) según el `bounds` del bloque,
  achicado proporcionalmente al ancho útil de la página.
- Entre páginas, `<w:br w:type="page"/>`. Sección (`w:sectPr`) con el tamaño de la primera página (`w:pgSz` en
  vigésimos de punto, orientación apaisada si corresponde) y márgenes de 720 (½ pulgada).
- Texto con escape XML y sin caracteres no válidos en XML 1.0 (controles salvo tab, etc.); tabulación como `w:tab`.
- ZIP propio (como el reempaquetado de `docx.rs`, con `flate2` deflate): `[Content_Types].xml` (png, rels, xml),
  `_rels/.rels`, `word/document.xml`, `word/_rels/document.xml.rels`, `word/media/*`, `docProps/core.xml` con el título
  (`Metadata` del PDF si hay). Cabeceras locales y directorio central coherentes, sin descriptor de datos.

- [ ] **Step 1: Pruebas que fallan** (reemplazan las de reparación de Task 6 que ya no apliquen):
  - `word_no_pierde_texto`: PDF de 2 páginas con párrafo, **imagen en medio** y párrafos después → todas las palabras
    de `pdftotext` del original están en `word/document.xml` (texto de `w:t` concatenado), en el mismo orden.
  - `word_lleva_las_imagenes`: ese PDF → un `word/media/imagen1.png` que empieza con la firma PNG, referenciado desde
    `document.xml.rels` y con un `wp:inline` cuyo `wp:extent` es el tamaño de la imagen en la página (± 1 %).
  - `word_estilos`: palabra en Helvetica-Bold 18 pt roja → `w:b`, `w:sz w:val="36"`, `w:color w:val="FF0000"`; en
    Times-Italic → `w:i` y `w:rFonts` con «Times».
  - `word_saltos_de_pagina`: 3 páginas → 2 `w:br w:type="page"`; `w:pgSz` A4 = 11906 × 16838 (± 2).
  - `word_es_un_ooxml_bien_formado` (de Task 6, adaptada): ZIP coherente y XML bien formado.
  - `word_abre_en_libreoffice` (se salta con aviso si no hay `/Applications/LibreOffice.app`): `soffice --headless
    --convert-to pdf` del .docx da un PDF cuyo `pdftotext` contiene todas las palabras del original.
  - Las de Task 1 (`word_tiene_el_texto`, cancelar, cifrado, sin permiso de copiar) siguen en verde.
- [ ] **Step 2:** `cargo test -p ncs-pdf-core --test convertir` → las nuevas fallan.
- [ ] **Step 3: Implementar**; quitar `docx-output` de `mupdf` en el `Cargo.toml` del workspace y lo que quede sin uso de
  la reparación.
- [ ] **Step 4:** `cargo test --workspace`, `cargo clippy --workspace --all-targets` (sin avisos nuevos en estos
  archivos), `cargo deny check`; regenerar `THIRD-PARTY-NOTICES.md`; repetir la muestra real de Task 6 (PDF con tablas e
  imágenes → Word → LibreOffice → `pdftotext`, palabras completas) y actualizar `docs/etapa6-verificacion.md`, el
  límite en `README.md` y la fila de `ideas-1.1.md`. Volver a empaquetar e instalar en `/Applications`.
- [ ] **Step 5: Commit** `feat(core): escritor de Word propio, sin perder texto ni imágenes`
