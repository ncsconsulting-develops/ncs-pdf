# NCS PDF · Etapa 1 (lector + impresión) — Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Un lector de PDF para Mac que abre, muestra, busca e imprime PDF, con la base del repo lista para las etapas 2–5 (organizar, firma visual, firma digital, conversiones).

**Architecture:** Workspace Rust con un crate motor (`ncs-pdf-core`) que envuelve MuPDF en **un hilo dedicado** (los tipos de `mupdf` no son `Send`: el contexto es `thread_local`), y que el resto del programa usa por un canal (`Engine`, clonable y `Send + Sync`). La app Tauri 2 expone comandos y un protocolo propio `ncspdf://` que entrega las páginas como PNG; la interfaz React dibuja solo las páginas visibles.

**Tech Stack:** Rust 2024 (rustc 1.100), `mupdf` 0.8.0 (AGPL), `thiserror`, `lru`; Tauri 2 (`tauri-plugin-dialog`, `tauri-plugin-opener`), `objc2-pdf-kit`/`objc2-app-kit` solo para imprimir en Mac; React 19 + Vite 8 + TypeScript; `vitest`; `cargo-deny` para licencias.

**Spec:** `docs/superpowers/specs/2026-12-01-ncs-pdf-design.md` (etapas en §8; esta es la etapa 1: objetivos §2.1, §2.2, §2.8 y la base de §5, §6.2, §6.5, §6.6).

## Global Constraints

- Licencia del proyecto **AGPL-3.0-or-later**; cada archivo fuente (`.rs`, `.ts`, `.tsx`, `.mjs`, `.css`) empieza con `SPDX-License-Identifier: AGPL-3.0-or-later` y `Copyright (C) 2026 NCS Developer`.
- Solo dependencias con licencias compatibles con AGPL-3.0 (MIT, Apache-2.0, BSD-2/3, ISC, Zlib, MPL-2.0, LGPL, GPL-3.0, AGPL-3.0, Unicode-3.0); lo verifica `cargo deny check licenses` y `npm run licencias`.
- **Nada sale de la computadora**: ninguna petición de red en esta etapa (sin telemetría, sin analítica, sin fuentes ni scripts remotos en la interfaz; CSP sin orígenes externos).
- Compilar fuera de iCloud: `CARGO_TARGET_DIR=~/ncs-build/ncs-pdf/target` (lección 65 de Studio).
- Firma ad hoc en Mac: `bundle.macOS.signingIdentity = "-"`. Identificador `com.ncsdeveloper.pdf`. Nombre visible «NCS PDF».
- Interfaz en **español** (por defecto) e **inglés**; tono neutro como NCS Studio. Ningún texto visible fuera de `locales/*.json`.
- No se copia código de NCS Studio.
- Nada se publica (GitHub, releases) sin el OK explícito de Nico.

## Review Focus

1. **PDF con contraseña de apertura**: la contraseña equivocada vuelve a pedirla sin cerrar la pestaña ni colgar el programa; la correcta lo abre. → Task 2 (`unlock_wrong_then_right`) y Task 6 (diálogo).
2. **Archivo roto o que no es PDF** (truncado, `.txt` renombrado): mensaje claro en la pestaña, las demás pestañas siguen funcionando. → Task 2 (`open_truncated_is_corrupt`, `open_not_a_pdf`).
3. **PDF muy grande (500+ páginas)**: la primera página en < 1 s y la memoria acotada (solo páginas visibles, caché ≤ 256 MB). → Task 3 (`perf_500_pages_first_page`, `cache_is_bounded`).
4. **El archivo se borra o se mueve con la pestaña abierta** (p. ej. iCloud lo descarga o el usuario lo mueve): las páginas siguen viéndose. → Task 2 (`render_after_file_deleted`).
5. **Rutas y búsquedas con acentos y espacios** (`~/Desktop/NCS CONSULTING/contraseña firmada.pdf`; buscar «contraseña» y «FIRMA»). → Task 2 (`open_path_with_accents_and_spaces`) y Task 4 (`search_accents_and_case`).

---

## Estructura de archivos

```
ncs-pdf/
  Cargo.toml                     workspace (members: crates/ncs-pdf-core, app/src-tauri)
  deny.toml                      licencias permitidas
  LICENSE                        texto completo AGPL-3.0
  README.md                      qué es, cómo compilar, licencia
  THIRD-PARTY-NOTICES.md         dependencias y licencias (generado por script)
  scripts/entorno.sh             CARGO_TARGET_DIR fuera de iCloud
  scripts/avisos-terceros.mjs    genera THIRD-PARTY-NOTICES.md
  crates/ncs-pdf-core/
    src/lib.rs                   re-exporta Engine y tipos
    src/types.rs                 DocId, DocInfo, PageSize, RenderedPage, SearchHit, RectPt, OutlineItem, OpenOutcome
    src/error.rs                 EngineError
    src/engine.rs                hilo dedicado + canal + tabla de documentos
    src/doc.rs                   operaciones sobre un documento MuPDF (abrir, info, dibujar, buscar, índice)
    src/cache.rs                 caché LRU de páginas dibujadas, límite en bytes
    tests/common/mod.rs          fixtures: PDF generados en la prueba
    tests/abrir.rs  tests/dibujar.rs  tests/buscar.rs
  app/
    package.json  vite.config.ts  tsconfig.json  index.html
    src/main.tsx  src/App.tsx  src/api.ts  src/i18n.ts  src/estilos.css
    src/locales/es.json  src/locales/en.json
    src/visor/Visor.tsx  src/visor/Pagina.tsx  src/visor/Miniaturas.tsx
    src/visor/zoom.ts  src/visor/rangoVisible.ts
    src/pestanas/BarraPestanas.tsx  src/pestanas/estado.ts
    src/busqueda/BarraBusqueda.tsx  src/indice/PanelIndice.tsx
    src/dialogos/DialogoContrasena.tsx  src/dialogos/AcercaDe.tsx
    src/**/*.test.ts             pruebas vitest
    src-tauri/Cargo.toml  src-tauri/tauri.conf.json  src-tauri/build.rs
    src-tauri/capabilities/default.json
    src-tauri/src/main.rs        arranque, estado, menú
    src-tauri/src/comandos.rs    comandos Tauri
    src-tauri/src/protocolo.rs   ncspdf://
    src-tauri/src/imprimir/mod.rs  imprimir/macos.rs
```

---

### Task 1: Repo base, licencias y verificación de licencias

**Files:**
- Create: `Cargo.toml`, `deny.toml`, `LICENSE`, `README.md`, `scripts/entorno.sh`, `.gitignore`, `crates/ncs-pdf-core/Cargo.toml`, `crates/ncs-pdf-core/src/lib.rs`, `scripts/avisos-terceros.mjs`, `THIRD-PARTY-NOTICES.md`

**Interfaces:**
- Produces: workspace compilable; crate `ncs_pdf_core` vacío; `cargo deny check licenses` en verde.

- [ ] **Step 1:** Workspace `Cargo.toml` con `resolver = "3"`, `[workspace.package] edition = "2024"`, `license = "AGPL-3.0-or-later"`, `authors = ["NCS Developer"]`, `version = "0.1.0"`; `[workspace.dependencies] mupdf = { version = "0.8.0", default-features = false, features = ["img", "svg", "html", "docx-output", "base14-fonts"] }`, `thiserror = "2"`, `lru = "0.12"`. Miembro inicial solo `crates/ncs-pdf-core` (la app se suma en la Task 5).
- [ ] **Step 2:** Sin rutas personales en el repo (es público): no hay `.cargo/config.toml`; `scripts/entorno.sh` exporta `CARGO_TARGET_DIR="$HOME/ncs-build/ncs-pdf/target"` y el README lo explica. `.gitignore`: `target/`, `node_modules/`, `dist/`, `.DS_Store`, `*.p12`, `*.pfx`, `*.key`.
- [ ] **Step 3:** `LICENSE` = texto oficial AGPL-3.0 (descargar de gnu.org una sola vez y comprobar SHA-256 con el publicado por la FSF, o copiarlo de `~/.cargo/registry/src/*/mupdf-sys-0.8.0/mupdf/COPYING`). `README.md` en español: qué es, etapas, cómo compilar, aviso AGPL y «© 2026 NCS Developer».
- [ ] **Step 4:** `deny.toml` con `[licenses] allow = ["AGPL-3.0", "AGPL-3.0-or-later", "GPL-3.0", "LGPL-2.1", "LGPL-3.0", "MPL-2.0", "MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "Unicode-3.0", "CC0-1.0"]`.
- [ ] **Step 5:** Run: `source scripts/entorno.sh && cargo build && cargo deny check licenses` — Expected: compila y `licenses ok`. (Si `cargo-deny` no está: `cargo install cargo-deny --locked`.) La primera compilación de `mupdf-sys` tarda varios minutos.
- [ ] **Step 6:** `scripts/avisos-terceros.mjs` genera `THIRD-PARTY-NOTICES.md` desde `cargo metadata --format-version 1` (nombre, versión, licencia, repositorio) y, desde la Task 5, también desde `app/package-lock.json`. Run: `node scripts/avisos-terceros.mjs` — Expected: el archivo lista `mupdf` y `mupdf-sys` con `AGPL-3.0`.
- [ ] **Step 7:** Commit `chore: base del repo, AGPL y verificación de licencias`.

---

### Task 2: Motor: abrir documentos (hilo dedicado), contraseña y errores

**Files:**
- Create: `crates/ncs-pdf-core/src/{types.rs,error.rs,engine.rs,doc.rs}`, `tests/common/mod.rs`, `tests/abrir.rs`
- Modify: `crates/ncs-pdf-core/src/lib.rs`

**Interfaces:**
- Produces (usado por Tasks 3–5 y etapas siguientes):
  ```rust
  #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)] pub struct DocId(pub u64);
  #[derive(Serialize)] pub struct OpenOutcome { pub id: DocId, pub locked: bool }
  #[derive(Serialize)] pub struct PageSize { pub width: f32, pub height: f32 }   // puntos PDF, ya rotados
  #[derive(Serialize)] pub struct DocInfo { pub page_count: u32, pub pages: Vec<PageSize>, pub title: Option<String>, pub path: PathBuf }
  #[derive(Debug, thiserror::Error, Serialize)] pub enum EngineError {
      NotFound, NotAPdf, Corrupt(String), Locked, NoSuchDoc, PageOutOfRange { page: u32, count: u32 }, Internal(String) }
  #[derive(Clone)] pub struct Engine { /* Sender<Cmd> */ }   // Send + Sync
  impl Engine {
      pub fn start() -> Engine;
      pub fn open(&self, path: &Path) -> Result<OpenOutcome, EngineError>;
      pub fn unlock(&self, id: DocId, password: &str) -> Result<bool, EngineError>;
      pub fn info(&self, id: DocId) -> Result<DocInfo, EngineError>;    // Err(Locked) si falta la contraseña
      pub fn close(&self, id: DocId);
  }
  ```
  `serde` con `derive` se suma a las dependencias. Fixtures en `tests/common/mod.rs`:
  `pdf_con_texto(paginas: &[&str]) -> Vec<u8>` (PDF mínimo escrito a mano: Helvetica base14 sin incrustar, A4 595×842, una línea de texto por página, `xref` con offsets correctos; texto en WinAnsi para que «ñ/á» funcionen),
  `pdf_cifrado(texto: &str, user: &str) -> Vec<u8>` (abre el anterior con `PdfDocument::from_bytes` y lo guarda con `PdfWriteOptions` `set_encryption(Encryption::Aes256)` + `set_user_password`),
  `escribir_tmp(nombre: &str, bytes: &[u8]) -> PathBuf` (en un `tempfile::TempDir` que vive lo que la prueba; `tempfile` como dev-dependency).

- [ ] **Step 1: Pruebas que fallan** en `tests/abrir.rs`:
  ```rust
  #[test] fn open_reports_pages_and_sizes() { // 3 páginas → page_count 3, pages[0] ≈ 595×842 (±0.5), locked false
  #[test] fn open_missing_is_not_found()    { // Err(EngineError::NotFound)
  #[test] fn open_not_a_pdf()               { // .pdf con "hola" dentro → Err(NotAPdf) o Err(Corrupt(_)), nunca pánico
  #[test] fn open_truncated_is_corrupt()    { // primeros 40 % del fixture → Err(Corrupt(_)) o Ok con page_count ≥ 1 (MuPDF repara); nunca pánico, y el Engine sigue respondiendo a otro open
  #[test] fn unlock_wrong_then_right()      { // cifrado "clave1": open → locked true; info → Err(Locked); unlock("mala") → Ok(false); unlock("clave1") → Ok(true); info → page_count 1
  #[test] fn render_after_file_deleted()    { // abrir, borrar el archivo, info sigue Ok (se completa en Task 3 con render)
  #[test] fn open_path_with_accents_and_spaces() { // "NCS CONSULTING/contraseña firmada.pdf" → Ok
  #[test] fn engine_is_send_sync()          { fn f<T: Send + Sync + Clone>() {} f::<Engine>(); }
  ```
- [ ] **Step 2:** Run `cargo test -p ncs-pdf-core --test abrir` — Expected: FAIL (no compila: faltan tipos).
- [ ] **Step 3:** Implementar. `Engine::start` lanza un `std::thread` con nombre `ncs-pdf-motor` dueño de `HashMap<DocId, Doc>`; cada método envía un `Cmd` con un `std::sync::mpsc::Sender` de respuesta y espera. **Para sobrevivir a un archivo borrado, `open` lee el archivo entero a memoria (`std::fs::read`) y abre con `Document::from_bytes(&bytes, "application/pdf")`**, guardando también `path`. Un pánico dentro de MuPDF/doc no debe matar el hilo: envolver cada comando en `std::panic::catch_unwind` y responder `Internal`.
- [ ] **Step 4:** Run `cargo test -p ncs-pdf-core --test abrir` — Expected: PASS (8 pruebas).
- [ ] **Step 5:** Commit `feat(core): motor en hilo propio, abrir, contraseña y errores`.

---

### Task 3: Motor: dibujar páginas con caché acotada

**Files:**
- Create: `crates/ncs-pdf-core/src/cache.rs`, `tests/dibujar.rs`
- Modify: `src/engine.rs`, `src/doc.rs`, `src/types.rs`, `tests/abrir.rs` (completar `render_after_file_deleted`)

**Interfaces:**
- Consumes: `Engine`, `DocId`, fixtures de Task 2.
- Produces:
  ```rust
  pub struct RenderedPage { pub width: u32, pub height: u32, pub png: Vec<u8> }
  impl Engine { pub fn render(&self, id: DocId, page: u32, scale: f32) -> Result<RenderedPage, EngineError>; }
  // page base 0; scale = píxeles por punto PDF (1.0 = 72 ppp). Se acota a [0.1, 8.0].
  pub const CACHE_MAX_BYTES: usize = 256 * 1024 * 1024;
  ```

- [ ] **Step 1: Pruebas que fallan** en `tests/dibujar.rs`:
  ```rust
  #[test] fn render_scale_2_gives_double_pixels() { // A4 a scale 2.0 → width 1190 (±1), height 1684 (±1); png empieza con b"\x89PNG"
  #[test] fn render_out_of_range()   { // página 5 de 3 → Err(PageOutOfRange { page: 5, count: 3 })
  #[test] fn render_has_ink()        { // la página con texto no es toda blanca: decodificar el PNG (dev-dep `png`) y hallar un píxel con R < 128
  #[test] fn cache_is_bounded()      { // Cache::new(10_000) con inserciones de 4_000 bytes → bytes_usados() ≤ 10_000 y la más vieja fue expulsada
  #[test] #[ignore] fn perf_500_pages_first_page() { // fixture de 500 páginas: open + render(0, 2.0) < 1 s; correr con --release --ignored
  ```
  En `tests/abrir.rs`, `render_after_file_deleted` pasa a dibujar la página 1 después de borrar el archivo y espera `Ok`.
- [ ] **Step 2:** Run `cargo test -p ncs-pdf-core --test dibujar` — Expected: FAIL.
- [ ] **Step 3:** Implementar `Cache` en `cache.rs` (`new(max_bytes)`, `get(&Clave)`, `put(Clave, Arc<RenderedPage>)`, `bytes_usados()`; clave `(DocId, u32, escala redondeada a 2 decimales)`) sobre `lru::LruCache` sin límite de entradas, expulsando por bytes. `render` usa `Matrix::new_scale(scale, scale)`, `Colorspace::device_rgb()`, `alpha = false`, `show_extras = true` (dibuja anotaciones), y `Pixmap::write_to(&mut buf, ImageFormat::PNG)`. `close` borra de la caché las entradas de ese documento.
- [ ] **Step 4:** Run `cargo test -p ncs-pdf-core` y `cargo test -p ncs-pdf-core --release -- --ignored perf_500` — Expected: todo PASS.
- [ ] **Step 5:** Commit `feat(core): dibujar páginas a PNG con caché de 256 MB`.

---

### Task 4: Motor: búsqueda e índice

**Files:**
- Create: `crates/ncs-pdf-core/tests/buscar.rs`
- Modify: `src/doc.rs`, `src/engine.rs`, `src/types.rs`, `tests/common/mod.rs` (fixture con índice)

**Interfaces:**
- Produces:
  ```rust
  #[derive(Serialize)] pub struct RectPt { pub x0: f32, pub y0: f32, pub x1: f32, pub y1: f32 }   // puntos PDF, origen arriba-izquierda
  #[derive(Serialize)] pub struct SearchHit { pub page: u32, pub rects: Vec<RectPt> }
  #[derive(Serialize)] pub struct OutlineItem { pub title: String, pub page: Option<u32>, pub children: Vec<OutlineItem> }
  impl Engine {
      pub fn search(&self, id: DocId, query: &str) -> Result<Vec<SearchHit>, EngineError>;  // máx. 1000 resultados en total
      pub fn outline(&self, id: DocId) -> Result<Vec<OutlineItem>, EngineError>;
  }
  ```
  Fixture nueva: `pdf_con_indice() -> Vec<u8>` (3 páginas, índice «Uno»→0, «Dos»→1 con hijo «Dos.a»→1).

- [ ] **Step 1: Pruebas que fallan** en `tests/buscar.rs`:
  ```rust
  #[test] fn search_finds_page_and_rect()   { // páginas ["alfa", "beta firma", "gamma"]; buscar "firma" → 1 hit, page 1, rects no vacíos con x1 > x0
  #[test] fn search_accents_and_case()      { // ["Contraseña del contrato", "FIRMA"]; "contraseña" → page 0; "firma" → page 1 (mayúsculas/minúsculas no importan)
  #[test] fn search_empty_query_is_empty()  { // "" y "   " → Ok(vec![])
  #[test] fn outline_tree()                 { // [Uno(0), Dos(1){Dos.a(1)}]
  #[test] fn outline_none_is_empty()        { // PDF sin índice → Ok(vec![])
  ```
- [ ] **Step 2:** Run `cargo test -p ncs-pdf-core --test buscar` — Expected: FAIL.
- [ ] **Step 3:** Implementar con `Page::search(needle, hit_max)` por página (los `Quad` → `RectPt` envolvente) y `Document::outlines()` (resolver `dest` a número de página). Si la búsqueda de MuPDF no iguala mayúsculas de letras acentuadas, normalizar con `TextPage` + comparación en minúsculas Unicode en Rust.
- [ ] **Step 4:** Run `cargo test -p ncs-pdf-core` — Expected: PASS.
- [ ] **Step 5:** Commit `feat(core): búsqueda de texto e índice`.

---

### Task 5: App Tauri: comandos y protocolo `ncspdf://`

**Files:**
- Create: `app/package.json`, `app/vite.config.ts`, `app/tsconfig.json`, `app/index.html`, `app/src/main.tsx` (pantalla mínima), `app/src/api.ts`, `app/src-tauri/{Cargo.toml (package `ncs-pdf-app`),build.rs,tauri.conf.json,capabilities/default.json}`, `app/src-tauri/src/{main.rs,comandos.rs,protocolo.rs}`
- Modify: `Cargo.toml` (miembro `app/src-tauri`), `scripts/avisos-terceros.mjs` (lee npm)

**Interfaces:**
- Consumes: `Engine` y tipos de Tasks 2–4.
- Produces (usado por Tasks 6–8):
  - Comandos Tauri: `abrir_documento(ruta: String) -> Result<OpenOutcome, EngineError>`, `desbloquear(id: DocId, contrasena: String) -> Result<bool, EngineError>`, `info_documento(id) -> Result<DocInfo, EngineError>`, `buscar(id, texto: String) -> Result<Vec<SearchHit>, EngineError>`, `indice(id) -> Result<Vec<OutlineItem>, EngineError>`, `cerrar_documento(id)`.
  - Protocolo: `ncspdf://localhost/pagina/{id}/{pagina}?escala={f}` → `200 image/png`; errores → `404`/`400` con texto.
  - `app/src/api.ts`: funciones TS con los mismos nombres en camelCase (`abrirDocumento`, …) y tipos TS espejo; `urlPagina(id: number, pagina: number, escala: number): string` (en Mac `ncspdf://localhost/...`, en Windows `http://ncspdf.localhost/...`, vía `convertFileSrc`-equivalente de Tauri).
  - `tauri.conf.json`: `productName "NCS PDF"`, `identifier "com.ncsdeveloper.pdf"`, `bundle.macOS.signingIdentity "-"`, `bundle.fileAssociations` para `.pdf` (rol Viewer), CSP `default-src 'self'; img-src 'self' ncspdf: http://ncspdf.localhost data:; style-src 'self' 'unsafe-inline'`; sin `plugins.updater` todavía.

- [ ] **Step 1: Prueba que falla** en `protocolo.rs` (`#[cfg(test)]`):
  ```rust
  #[test] fn parse_ok()        { assert_eq!(parse("/pagina/7/3", Some("escala=1.5")), Ok(Pedido { id: DocId(7), pagina: 3, escala: 1.5 })); }
  #[test] fn parse_malo()      { assert!(parse("/pagina/x/3", None).is_err()); assert!(parse("/otra/1/1", None).is_err()); }
  #[test] fn escala_por_defecto() { assert_eq!(parse("/pagina/1/0", None).unwrap().escala, 1.0); }
  ```
- [ ] **Step 2:** Run `cargo test -p ncs-pdf-app` — Expected: FAIL.
- [ ] **Step 3:** Implementar `parse(path: &str, query: Option<&str>) -> Result<Pedido, String>` y el manejador con `register_asynchronous_uri_scheme_protocol("ncspdf", …)`, que llama a `Engine::render` en un hilo de `tauri::async_runtime::spawn_blocking`. `Engine` vive en `tauri::State<Engine>`. Proyecto npm: React 19, Vite 8, `@tauri-apps/api` 2, `@tauri-apps/plugin-dialog` 2, `@tauri-apps/cli` 2, `vitest`; script `"licencias"` que corre `node ../scripts/avisos-terceros.mjs --verificar` y falla si una dependencia npm tiene licencia fuera de la lista de la Global Constraints.
- [ ] **Step 4:** Run `cargo test -p ncs-pdf-app && cd app && npm install && npm run licencias && npx tauri build --debug --no-bundle` — Expected: PASS y binario compilado.
- [ ] **Step 5:** Prueba manual: `npx tauri dev`, abrir un PDF de prueba desde la consola de la ventana con `abrirDocumento` y cargar `urlPagina(id,0,1)` en un `<img>`: se ve la página.
- [ ] **Step 6:** Commit `feat(app): app Tauri con comandos y protocolo de páginas`.

---

### Task 6: Interfaz del visor: pestañas, páginas, zoom, miniaturas, contraseña

**Files:**
- Create: `app/src/App.tsx`, `app/src/i18n.ts`, `app/src/locales/{es,en}.json`, `app/src/estilos.css`, `app/src/visor/{Visor.tsx,Pagina.tsx,Miniaturas.tsx,zoom.ts,rangoVisible.ts}`, `app/src/pestanas/{BarraPestanas.tsx,estado.ts}`, `app/src/dialogos/DialogoContrasena.tsx`, pruebas `*.test.ts`
- Modify: `app/src/main.tsx`

**Interfaces:**
- Consumes: `api.ts` (Task 5).
- Produces:
  - `zoom.ts`: `export const NIVELES = [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4] as const; acercar(z: number): number; alejar(z: number): number; ajustarAncho(anchoVista: number, anchoPaginaPt: number): number`; la escala real enviada al protocolo = `zoom × devicePixelRatio`, redondeada a 2 decimales.
  - `rangoVisible.ts`: `rangoVisible(altos: number[], separacion: number, scrollTop: number, altoVista: number, margen = 1): { desde: number; hasta: number }` (índices inclusivos, con `margen` páginas extra arriba y abajo).
  - `pestanas/estado.ts`: reductor `type Pestana = { id: number | null; ruta: string; titulo: string; estado: "cargando" | "bloqueada" | "lista" | "error"; error?: string; info?: DocInfo; pagina: number; zoom: number }`; acciones `abrir`, `bloqueada`, `lista`, `error`, `cerrar`, `activar`, `irAPagina`, `zoom`.
  - `i18n.ts`: `t(clave: string, vars?: Record<string,string|number>): string`; idioma = el del sistema si es `en*`, si no `es`.

- [ ] **Step 1: Pruebas que fallan:**
  ```ts
  // zoom.test.ts
  test("acercar sube al siguiente nivel", () => { expect(acercar(1)).toBe(1.25); expect(acercar(4)).toBe(4); });
  test("alejar baja", () => { expect(alejar(1)).toBe(0.75); expect(alejar(0.5)).toBe(0.5); });
  test("ajustarAncho deja 24 px de margen", () => { expect(ajustarAncho(619, 595)).toBeCloseTo(1); });
  // rangoVisible.test.ts
  test("solo las visibles más el margen", () => { expect(rangoVisible(Array(500).fill(842), 8, 850*10, 900, 1)).toEqual({ desde: 9, hasta: 12 }); });
  test("documento vacío", () => { expect(rangoVisible([], 8, 0, 900)).toEqual({ desde: 0, hasta: -1 }); });
  // estado.test.ts
  test("error en una pestaña no toca las otras", () => { /* abrir A, abrir B, error(B) → A sigue "lista" */ });
  test("cerrar la activa activa la de la izquierda", () => { /* … */ });
  // i18n.test.ts
  test("es y en tienen las mismas claves", () => { expect(Object.keys(flat(en)).sort()).toEqual(Object.keys(flat(es)).sort()); });
  ```
- [ ] **Step 2:** Run `cd app && npx vitest run` — Expected: FAIL.
- [ ] **Step 3:** Implementar los módulos puros y la interfaz:
  - Abrir: botón «Abrir», ⌘O (diálogo del plugin, filtro PDF), arrastrar y soltar a la ventana (evento `tauri://drag-drop`), y archivos abiertos desde el Finder (evento de apertura de archivos de Tauri, «Abrir con…» y doble clic gracias a `fileAssociations`). Cada archivo, una pestaña; el mismo archivo ya abierto activa su pestaña.
  - Visor con desplazamiento continuo; solo monta `<img src={urlPagina(...)}>` en `rangoVisible`, con marcadores de tamaño para el resto; número de página actual/total editable; ⌘+ / ⌘− / ⌘0 (ajustar al ancho).
  - Miniaturas laterales (escala 0.2 × dpr, también virtualizadas), clic = ir a la página.
  - `estado: "bloqueada"` → `DialogoContrasena` (campo de contraseña, «Abrir»/«Cancelar»; con contraseña incorrecta muestra `t("contrasena.incorrecta")` y vuelve a pedir; Cancelar cierra la pestaña). La contraseña no se guarda en disco.
  - `estado: "error"` → mensaje dentro de la pestaña con el motivo traducido (`errores.NotFound`, `errores.NotAPdf`, `errores.Corrupt`, …).
  - Tema oscuro por defecto (como NCS Studio), respetando `prefers-color-scheme`; estados vacío («Arrastrá un PDF o usá Abrir»— redactar en el tono de NCS Studio), cargando y error.
- [ ] **Step 4:** Run `cd app && npx vitest run` — Expected: PASS.
- [ ] **Step 5:** Revisión de interfaz por Fabiola (`12-diseno-ux-ui`): jerarquía, tema oscuro, estados vacío/carga/error, accesibilidad AA, textos. Aplicar sus correcciones.
- [ ] **Step 6:** Prueba manual con `npx tauri dev`: abrir un PDF de 500+ páginas y desplazarse rápido (fluido, sin páginas en blanco más de un instante); uno cifrado (contraseña mala y luego buena); un `.txt` renombrado a `.pdf` (error solo en su pestaña).
- [ ] **Step 7:** Commit `feat(app): visor con pestañas, zoom, miniaturas y contraseña`.

---

### Task 7: Búsqueda e índice en la interfaz

**Files:**
- Create: `app/src/busqueda/{BarraBusqueda.tsx,resultados.ts,resultados.test.ts}`, `app/src/indice/PanelIndice.tsx`
- Modify: `app/src/visor/Pagina.tsx` (resaltados), `app/src/App.tsx`, `app/src/locales/*.json`

**Interfaces:**
- Consumes: `buscar`, `indice` de `api.ts`; `irAPagina` de `estado.ts`.
- Produces: `resultados.ts`: `aplanar(hits: SearchHit[]): { page: number; rect: RectPt }[]`, `siguiente(i: number, total: number): number`, `anterior(i: number, total: number): number` (dan la vuelta).

- [ ] **Step 1: Pruebas que fallan** (`resultados.test.ts`): `aplanar` con 2 páginas de 2 y 1 rects → 3 elementos en orden; `siguiente(2, 3) === 0`; `anterior(0, 3) === 2`; `siguiente(0, 0) === -1`.
- [ ] **Step 2:** Run `npx vitest run` — Expected: FAIL.
- [ ] **Step 3:** Implementar: ⌘F abre la barra; Enter/⇧Enter = siguiente/anterior; contador «3 de 12»; resaltado de rectángulos sobre la página (posición = `rect × zoom`), el actual en otro color; panel de índice plegable (árbol), clic = ir a la página; si el PDF no tiene índice, el panel no aparece.
- [ ] **Step 4:** Run `npx vitest run` — Expected: PASS. Prueba manual con un PDF real con índice.
- [ ] **Step 5:** Commit `feat(app): búsqueda con resaltado e índice`.

---

### Task 8: Imprimir con el diálogo del sistema (Mac)

**Files:**
- Create: `app/src-tauri/src/imprimir/{mod.rs,macos.rs}`
- Modify: `app/src-tauri/src/comandos.rs`, `app/src-tauri/Cargo.toml`, `app/src/App.tsx`, `app/src/locales/*.json`

**Interfaces:**
- Consumes: `Engine::info` (para `path`) y la contraseña de la pestaña si la tiene (se manda desde la interfaz, en memoria).
- Produces: comando `imprimir(id: DocId, contrasena: Option<String>) -> Result<(), String>`; `imprimir::imprimir_pdf(ruta_o_bytes, contrasena: Option<&str>, ventana: &tauri::WebviewWindow) -> Result<(), String>` (en otras plataformas devuelve `Err("no soportado todavía")`).

Decisión (llamada mía, §6.5 lo dejaba al constructor): en Mac se imprime con **PDFKit de Apple** (`PDFDocument` + `printOperationForPrintInfo:scalingMode:autoRotate:` + `runOperationModalForWindow`), que da el diálogo nativo completo con vista previa. Es un componente del sistema operativo, no software comercial de terceros, y queda aislado en `imprimir/macos.rs` para que Windows tenga su propio módulo. Para que imprima aunque el archivo se haya borrado, se le pasan los bytes que ya tiene el motor (`Engine` suma `pub fn bytes(&self, id: DocId) -> Result<Arc<Vec<u8>>, EngineError>`).

- [ ] **Step 1: Prueba que falla** en `crates/ncs-pdf-core/tests/abrir.rs`: `bytes_returns_original` (los bytes devueltos son iguales al fixture escrito).
- [ ] **Step 2:** Run `cargo test -p ncs-pdf-core --test abrir bytes_returns_original` — Expected: FAIL; implementar `Engine::bytes`; PASS.
- [ ] **Step 3:** Implementar `imprimir/macos.rs` con `objc2`, `objc2-foundation`, `objc2-app-kit`, `objc2-pdf-kit` (MIT/Apache; verificar con `cargo deny`), ejecutado en el hilo principal (`app.run_on_main_thread`), como hoja de la ventana. Si el PDF está cifrado, `unlockWithPassword:`. Menú Archivo → Imprimir… y ⌘P.
- [ ] **Step 4:** Run `cargo deny check licenses` — Expected: `licenses ok`. Prueba manual: ⌘P en un PDF normal y en uno cifrado → diálogo nativo con vista previa; «Guardar como PDF» del diálogo produce un PDF idéntico a la vista.
- [ ] **Step 5:** Commit `feat(app): imprimir con el diálogo de macOS`.

---

### Task 9: Acerca de, empaquetado y verificación de la etapa

**Files:**
- Create: `app/src/dialogos/AcercaDe.tsx`, `scripts/empaquetar.sh`, `docs/etapa1-verificacion.md`
- Modify: `app/src-tauri/src/main.rs` (menú), `app/src-tauri/tauri.conf.json`, `README.md`, `THIRD-PARTY-NOTICES.md`

**Interfaces:**
- Consumes: todo lo anterior.
- Produces: `.app` y `.dmg` firmados ad hoc en `~/ncs-build/ncs-pdf/target/release/bundle/`.

- [ ] **Step 1:** «Acerca de NCS PDF» (menú de la app): versión, «© 2026 NCS Developer», «Software libre bajo la licencia AGPL-3.0», enlace al código fuente (texto «Código fuente», URL `https://github.com/ncsconsulting-develops/ncs-pdf`, abierto con `tauri-plugin-opener`), y botón que muestra `THIRD-PARTY-NOTICES.md` incluido como recurso del paquete.
- [ ] **Step 2:** `scripts/empaquetar.sh`: exporta `CARGO_TARGET_DIR`, `RUSTFLAGS="--remap-path-prefix=$HOME=~"`, regenera avisos, corre `cargo deny check licenses`, `cargo test --workspace`, `npx vitest run`, `npx tauri build`; al final `codesign --verify --deep --strict` sobre la `.app`.
- [ ] **Step 3:** Run `bash scripts/empaquetar.sh` — Expected: todo en verde y «valid on disk / satisfies its Designated Requirement».
- [ ] **Step 4:** Verificación manual registrada en `docs/etapa1-verificacion.md` (fecha, Mac, resultado de cada punto): instalar desde el `.dmg`, abrir con doble clic en un PDF del Finder, los 5 puntos de Review Focus, imprimir, cambiar el idioma del sistema a inglés y ver la interfaz en inglés, y confirmar con **Little Snitch o `nettop`** que la app no hace ninguna conexión de red.
- [ ] **Step 5:** Commit `feat: acerca de, empaquetado y verificación de la etapa 1`.

---

## Etapas siguientes (cada una con su propio plan)

2. Organizar (juntar, separar, reordenar, rotar, borrar páginas; guardar como copia por defecto).
3. Firma visual (lienzo, biblioteca de timbres, colocación; sello por anotación en guardado incremental si el PDF ya está firmado).
4. Firma digital PAdES B-B/B-T/B-LT con .p12, Llavero y PKCS#11, más verificación; actualizador con clave minisign propia.
5. Conversiones (MuPDF: PDF → DOCX/PNG/JPG/TXT, imágenes → PDF; LibreOffice bajo demanda: oficina → PDF).
