# NCS PDF · Etapa 7 (terminación: idioma, actualizador, rendimiento) — Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Dejar NCS PDF listo para su primera publicación: interfaz completa en español e inglés con elección de
idioma, actualizador firmado con clave propia, apertura rápida de documentos grandes comprobada con medidas reales y
un corpus de PDF de prueba con una prueba de humo de todas las funciones.

**Architecture:** El idioma deja de ser solo «el del sistema»: se elige en el menú (Sistema / Español / English), se
guarda en `localStorage` y se aplica al reiniciar la app (`tauri-plugin-process`); el `Info.plist` declara ambos idiomas
para los paneles del sistema; los ítems predefinidos del menú (Servicios, Ocultar, Copiar…) llevan su texto traducido
desde `locales` (corrección de la revisión final: el `Info.plist` solo no los traduce). El actualizador usa
`tauri-plugin-updater` con la clave minisign nueva (pública en `tauri.conf.json`, privada en
`~/.config/ncs-pdf/actualizador.key`, contraseña en el Llavero) y un `latest.json` en las releases de GitHub; el
empaquetado firma los artefactos y arma el `latest.json`, sin subir nada. Rendimiento: se mide la secuencia real de
comandos que hace la interfaz al abrir un PDF grande y se corrige lo que pase de 1 s. El corpus (spec §7) junta PDF
generados de cada tipo y una prueba de humo los pasa por todas las funciones.

**Tech Stack:** lo de las etapas 1–6. Nuevo en Rust: `tauri-plugin-updater` 2 y `tauri-plugin-process` 2 (MIT OR
Apache-2.0); en npm: `@tauri-apps/plugin-updater` y `@tauri-apps/plugin-process` (MIT OR Apache-2.0).

**Spec:** `docs/superpowers/specs/2026-12-01-ncs-pdf-design.md` §2.10, §4, §6.6, §7 y §8.

## Global Constraints

- Las de las etapas 1–6: AGPL con cabecera SPDX, licencias compatibles (`cargo deny` y la revisión de npm en verde;
  `THIRD-PARTY-NOTICES.md` regenerado), compilar fuera de iCloud (`source scripts/entorno.sh`), textos solo en
  `locales/*.json` (es con «usted», sin voseo; mayúscula solo al inicio), **no publicar nada** (ni repo ni releases ni
  subir el `latest.json`).
- **Red** (spec §4): la única conexión nueva es buscar actualizaciones en
  `https://github.com/ncsconsulting-develops/ncs-pdf/releases/latest/download/latest.json` y bajar la actualización que
  el usuario acepta. Solo https. La búsqueda automática se puede apagar.
- **Clave del actualizador** (spec §6.6): pública (va en `tauri.conf.json` → `plugins.updater.pubkey`, tal cual):
  `dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDBBN0Q3QTEyM0EwQUREOUYKUldTZjNRbzZFbnA5Q3ExM2FVR1JsdC84U2c4dFJESjVVbkhyUlE5VzJ3UkQwa2hKOU1GUUNNRzUK`
  (id de clave `0A7D7A123A0ADD9F`). Privada: `~/.config/ncs-pdf/actualizador.key`; contraseña en el Llavero
  (`security find-generic-password -a ncs-pdf -s "NCS PDF actualizador" -w`). **Nunca** se copia la clave privada ni su
  contraseña al repositorio, a un log, a un reporte ni a la salida de un comando; los scripts la leen en variables de
  entorno del proceso de compilación y nada más.
- **No perder trabajo**: reiniciar (por idioma o por actualización) con pestañas con cambios sin guardar pide
  confirmación, como cerrar la app (`salir`).
- Firma del programa: ad hoc (`signingIdentity: "-"`), sin notarización (spec §5).

## Review Focus

1. **Actualización con cambios sin guardar**: «Instalar y reiniciar» con una pestaña modificada pregunta antes; si el
   usuario dice que no, no se reinicia (la actualización queda bajada y se instala al salir). → Task 2
   (`reiniciar_pide_confirmacion`).
2. **Sin red o sin releases todavía** (el repo aún no es público): la búsqueda automática falla en silencio y no
   reintenta en bucle; la manual dice «No se pudo buscar actualizaciones» con el motivo. → Task 2
   (`automatica_silenciosa`, `manual_informa_error`).
3. **Actualización alterada**: un artefacto con firma de otra clave se rechaza y no se instala nada. → Task 2
   (`firma_ajena_se_rechaza`).
4. **Idioma**: elegir English en un Mac en español (y al revés) se respeta al reiniciar; «Sistema» vuelve a seguir al
   sistema; una clave que faltara en inglés no muestra la clave cruda (la paridad ya se prueba). → Task 1.
5. **PDF grande real** (500 páginas con imágenes y letras incrustadas): la primera página se ve en menos de 1 s y
   recorrer las miniaturas no hace crecer la memoria sin tope. → Task 3.

---

## Estructura de archivos

```
app/src/idioma.ts (+test)                  NUEVO: preferencia de idioma (sistema/es/en), resolver, guardar
app/src/i18n.ts                            usa idioma.ts
app/src/actualizar/estado.ts (+test)       NUEVO: cuándo buscar (24 h), si se puede reiniciar, textos de error
app/src/actualizar/DialogoActualizacion.tsx NUEVO
app/src/actualizar/usarActualizar.ts       NUEVO: buscar, bajar, instalar, reiniciar
app/src/menu/definicion.ts (+test), dialogos/AcercaDe.tsx, App.tsx, locales/*.json, estilos.css
app/src-tauri/{Cargo.toml,tauri.conf.json,Info.plist,capabilities/*.json,src/main.rs}
scripts/empaquetar.sh                      firma los artefactos del actualizador si hay clave
scripts/latest-json.mjs (+test)            NUEVO: arma latest.json (no lo sube)
crates/ncs-pdf-core/tests/rendimiento.rs   NUEVO: medidas de apertura (ignoradas en la suite normal)
crates/ncs-pdf-core/tests/corpus/          NUEVO: PDF de prueba generados + LEEME.md (origen y licencia)
crates/ncs-pdf-core/tests/humo.rs          NUEVO: cada PDF del corpus por cada función
docs/etapa7-verificacion.md, README.md, docs/ideas-1.1.md, THIRD-PARTY-NOTICES.md
```

---

### Task 1: Idioma — elegir español o inglés y todo traducido

**Files:**
- Create: `app/src/idioma.ts`, `app/src/idioma.test.ts`, `app/src-tauri/Info.plist`
- Modify: `app/src/i18n.ts`, `app/src/menu/definicion.ts` (+test), `app/src/App.tsx`, `app/src/locales/*.json`,
  `app/src-tauri/{Cargo.toml,src/main.rs,capabilities/*.json,tauri.conf.json}`, `app/package.json`

**Interfaces:**
- Produces:
  - `export type PreferenciaIdioma = "sistema" | "es" | "en";` `export const CLAVE_IDIOMA = "ncs-pdf.idioma";`
  - `export function resolverIdioma(pref: PreferenciaIdioma, sistema: string): "es" | "en"` (sistema `en*` → `en`; si
    no, `es`).
  - `export function leerPreferencia(texto: string | null): PreferenciaIdioma` (cualquier otra cosa → `"sistema"`).
  - `tauri-plugin-process` registrado (Task 2 lo usa para reiniciar) y su permiso `process:allow-restart`.
  - Menú: en el menú de la app, después de «Acerca de», un submenú «Idioma» con `idiomaSistema`, `idiomaEs`,
    `idiomaEn` (el activo marcado con ✓ en el texto o como casilla, según lo que permita `construir.ts`).
  - `export function pedirReinicio(motivo: "idioma" | "actualizacion"): Promise<void>` en `App.tsx` o un módulo propio:
    si hay pestañas con cambios, confirma con el diálogo existente («Hay cambios sin guardar. Si reinicia ahora, se
    pierden. ¿Reiniciar igual?»); si acepta o no hay cambios, `relaunch()`.
- Al elegir idioma: se guarda, y un diálogo dice «El idioma cambia al volver a abrir NCS PDF.» con «Reiniciar ahora»
  (→ `pedirReinicio("idioma")`) y «Más tarde».

- [ ] **Step 1: Pruebas que fallan**: `idioma.test.ts` (`resolverIdioma("sistema","en-US")`→`en`,
  `("sistema","es-CL")`→`es`, `("es","en-US")`→`es`, `("en","es-CL")`→`en`, `leerPreferencia("xx")`→`"sistema"`);
  menú: los tres ids nuevos con texto en es y en; `sin_textos_sueltos` (vitest): ningún `.tsx` de `app/src` tiene texto
  visible escrito a mano entre etiquetas JSX ni en `title=`/`aria-label=`/`placeholder=` literales con letras (salvo
  nombres propios en una lista blanca: «NCS PDF», «PDF», «Word», «LibreOffice», «PNG», «JPG»).
- [ ] **Step 2:** `cd app && npx vitest run` → fallan.
- [ ] **Step 3: Implementar.** `i18n.ts` toma el idioma de `resolverIdioma(leerPreferencia(localStorage), navigator.language)`.
  Pasar a `locales` cada texto suelto que encuentre la prueba. `Info.plist` con `CFBundleLocalizations` = `es`, `en` y
  `CFBundleDevelopmentRegion` = `es` (Tauri lo fusiona con el suyo). Revisar `en.json` completo: inglés natural de
  EE. UU., términos coherentes (Organize, Sign, Edit, Convert, Save a copy, Signature, Stamp), sin calcos del español.
  Revisar los textos que vienen de Rust y llegan a la vista (`detalle` de errores): si alguno se muestra crudo, que
  vaya después de un texto traducido y solo como dato técnico.
- [ ] **Step 4:** vitest y `npx tsc --noEmit` en verde; `cargo build -p ncs-pdf-app`.
- [ ] **Step 5: Commit** `feat(ui): elegir idioma (sistema, español, inglés) y textos completos en inglés`

### Task 2: Actualizador firmado

**Files:**
- Create: `app/src/actualizar/{estado.ts,estado.test.ts,DialogoActualizacion.tsx,usarActualizar.ts}`,
  `scripts/latest-json.mjs`, `scripts/latest-json.test.mjs` (o en vitest)
- Modify: `app/src-tauri/{Cargo.toml,tauri.conf.json,capabilities/*.json,src/main.rs}`, `app/package.json`,
  `app/src/{App.tsx,menu/definicion.ts,dialogos/AcercaDe.tsx,locales/*.json}`, `scripts/empaquetar.sh`

**Interfaces:**
- Consumes: `pedirReinicio` y el plugin de proceso (Task 1).
- Produces:
  - `tauri.conf.json`: `bundle.createUpdaterArtifacts: true`; `plugins.updater.pubkey` (Global Constraints) y
    `plugins.updater.endpoints` = `["https://github.com/ncsconsulting-develops/ncs-pdf/releases/latest/download/latest.json"]`.
  - `estado.ts` (puro): `export const CLAVE_ACTUALIZAR = "ncs-pdf.actualizar";` con `{ automatica: boolean; ultima: number }`
    (por defecto `automatica: true`, `ultima: 0`); `tocaBuscar(pref, ahora): boolean` (automática y pasaron ≥ 24 h);
    `leerPrefActualizar(texto)`.
  - Menú de la app: «Buscar actualizaciones…» (`buscarActualizaciones`). «Acerca de» muestra la versión
    (`getVersion()`), el botón «Buscar actualizaciones» y la casilla «Buscar actualizaciones al abrir».
  - Flujo: al abrir, si `tocaBuscar`, `check()` en segundo plano; errores en silencio (se anota `ultima` igual, para no
    reintentar en bucle). Si hay versión nueva o al buscar a mano: `DialogoActualizacion` con versión, fecha y notas,
    «Instalar y reiniciar» (baja con avance → `pedirReinicio("actualizacion")`; si el usuario no reinicia, se instala
    al salir) y «Más tarde». A mano y sin novedades: «NCS PDF está al día (versión X)». A mano con error: «No se pudo
    buscar actualizaciones: {motivo}».
  - `scripts/latest-json.mjs <version> <archivo.tar.gz> <archivo.sig> [notas]` → escribe `latest.json` con
    `version`, `notes`, `pub_date` (ISO), `platforms["darwin-aarch64"] = { signature, url }`, url
    `https://github.com/ncsconsulting-develops/ncs-pdf/releases/download/v<version>/NCS-PDF_<version>_aarch64.app.tar.gz`
    (y `darwin-x86_64` si se le pasa ese artefacto). No sube nada.
  - `empaquetar.sh`: si existe `~/.config/ncs-pdf/actualizador.key`, exporta `TAURI_SIGNING_PRIVATE_KEY` (contenido del
    archivo) y `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (del Llavero) solo para `tauri build`, sin `set -x` ni eco; copia el
    `.app.tar.gz` y su `.sig` con el nombre de arriba y corre `latest-json.mjs` dejando todo en
    `$CARGO_TARGET_DIR/release/bundle/actualizacion/`. Sin la clave, compila con `createUpdaterArtifacts: false`
    (`--config`) y lo avisa.

- [ ] **Step 1: Pruebas que fallan**:
  - `estado.test.ts`: `tocaBuscar` (apagada → no; 23 h → no; 24 h → sí; `ultima` en el futuro → sí); preferencias
    inválidas → por defecto.
  - `reiniciar_pide_confirmacion`: la función pura que decide (`hayCambiosSinGuardar(pestanas)`) y que el flujo no
    llama a `relaunch` si el usuario rechaza (con un doble inyectado).
  - `automatica_silenciosa` / `manual_informa_error`: el flujo con un `check` que rechaza: automático no muestra nada
    y guarda `ultima`; manual muestra el error traducido.
  - `latest-json`: con un `.sig` de prueba arma el JSON exacto (versión, url con el nombre fijado, firma = contenido
    del `.sig`, `pub_date` válido).
  - `pubkey_es_la_del_proyecto` (Rust o vitest): la `pubkey` de `tauri.conf.json` decodificada en base64 contiene
    `minisign public key: 0A7D7A123A0ADD9F`.
  - `firma_ajena_se_rechaza` (Rust, ignorada si no se puede armar sin GUI): con `minisign-verify` (la misma que usa el
    plugin, ya en el árbol) un archivo firmado con una clave generada en la prueba no verifica contra la `pubkey` del
    proyecto; y uno firmado con la clave del proyecto sí (esta mitad solo si la clave está en la máquina; si no, se salta
    con aviso).
- [ ] **Step 2:** correr y ver que fallan.
- [ ] **Step 3: Implementar.** Plugins en Rust y npm (versiones 2 compatibles con `tauri` 2.12 del lock), permisos
  `updater:default` y `process:allow-restart`. CSP sin cambios (el plugin pide desde Rust).
- [ ] **Step 4:** vitest, tsc, `cargo test -p ncs-pdf-app`, `cargo deny check`; `bash scripts/empaquetar.sh` produce
  `bundle/actualizacion/{NCS-PDF_0.1.0_aarch64.app.tar.gz,.sig,latest.json}` y la `.sig` verifica con la `pubkey`
  (`firma_ajena_se_rechaza` con la clave presente). Revisar que ni el log de la compilación ni el reporte muestran la
  clave ni la contraseña.
- [ ] **Step 5: Commit** `feat: actualizador firmado con clave propia (latest.json en GitHub, sin publicar)`

### Task 3: Rendimiento con un PDF grande real

**Files:**
- Create: `crates/ncs-pdf-core/tests/rendimiento.rs`
- Modify: lo que las medidas señalen (motor, comandos o interfaz)

**Interfaces:**
- Consumes: la secuencia de comandos que la interfaz hace al abrir un documento (leerla en `App.tsx`: abrir, info,
  primera página por el protocolo `ncspdf:` a la escala de pantalla Retina, índice, miniaturas, firmas, lugares).
- Produces: `rendimiento.rs` con pruebas `#[ignore]` que imprimen los tiempos y fallan si pasan el tope.

- [ ] **Step 1: Muestra**: un PDF de 500 páginas con texto, letras TrueType incrustadas e imágenes (armarlo con
  LibreOffice desde un `.fodt` generado, o juntando muestras con `componer`), en `~/ncs-build/ncs-pdf/muestras-etapa7/`;
  la prueba lo genera si no existe (o se salta con aviso si no hay LibreOffice).
- [ ] **Step 2: Medir** en `--release` la secuencia real hasta la primera página dibujada (abrir + info + dibujar la
  página 0 a escala 2) y el resto de lo que dispara la apertura; anotar cada tiempo. Tope del spec: **< 1000 ms** hasta
  la primera página. Medir también la memoria del proceso tras dibujar las 500 miniaturas (escala de miniatura) dos
  veces: no debe pasar de la caché (`CACHE_MAX_BYTES`) más un margen razonable que se documenta.
- [ ] **Step 3: Corregir** lo que pase del tope o bloquee la primera página (p. ej. diferir lugares de firma,
  verificación de firmas o índice hasta después de mostrarla; que la interfaz pida solo las páginas visibles). Cada
  cambio con su prueba (la medida misma, o una de comportamiento si se mueve el orden).
- [ ] **Step 4:** pruebas completas en verde; tiempos antes y después en el reporte.
- [ ] **Step 5: Commit** `perf: abrir un PDF de 500 páginas en menos de un segundo` (o `test: medidas de rendimiento`
  si no hizo falta cambiar nada).

### Task 4: Corpus de prueba y prueba de humo

**Files:**
- Create: `crates/ncs-pdf-core/tests/corpus/` (PDF chicos generados y `LEEME.md` con cómo se generó cada uno y que
  son de NCS Developer bajo AGPL/CC0), `crates/ncs-pdf-core/tests/humo.rs`; un script que los regenera si hace falta
  (`scripts/corpus.sh`)
- Modify: `tests/common/mod.rs` si conviene

**Interfaces:**
- Consumes: el API público del motor (`Engine` y `convertir`), la firma digital de `ncs-pdf-firma` con la PKI de prueba
  (`scripts/pki-prueba.py`) si la prueba vive en ese crate o en la app.
- Produces: corpus con, como mínimo: `firmado.pdf` (firma digital PAdES de la PKI de prueba), `cifrado.pdf`
  (contraseña de apertura `prueba`), `restringido.pdf` (sin permiso de modificar ni copiar), `escaneado.pdf` (solo una
  imagen por página), `formulario.pdf` (AcroForm con campos de texto y de firma vacío), `pdfa.pdf` (PDF/A-2b exportado
  con LibreOffice), `girado.pdf` (páginas a 90 y 270), `indice.pdf` (con marcadores). El de 500 páginas se genera en la
  prueba (no se guarda).

- [ ] **Step 1: Prueba de humo** `humo.rs`: por cada archivo, abrir (con contraseña si corresponde), info, dibujar la
  primera y la última página, buscar una palabra, índice, juntar con otro y separar, estampar una firma visual,
  convertir a texto, a PNG y a Word, y editar (un cuadro de texto). Cada resultado se vuelve a abrir. Lo que debe
  negarse se comprueba: `firmado` → editar contenido da `Firmado`; `restringido` → editar da `Restringido` y Word/texto
  `Restringido`; `escaneado` → texto devuelve 0. `qpdf --check` en cada PDF escrito.
- [ ] **Step 2:** correr: lo que falle por un error real del programa se corrige con su prueba propia en el archivo de
  pruebas que corresponda (y se anota en el reporte); lo que falle por la prueba se arregla en la prueba.
- [ ] **Step 3:** `cargo test --workspace` en verde.
- [ ] **Step 4: Commit** `test: corpus de PDF de prueba y prueba de humo de todas las funciones`

### Task 5: Verificación, ideas, documentos e instalador

**Files:**
- Create: `docs/etapa7-verificacion.md`
- Modify: `README.md`, `docs/ideas-1.1.md`, `THIRD-PARTY-NOTICES.md`

- [ ] **Step 1:** `bash scripts/empaquetar.sh` (con la clave: artefactos del actualizador firmados y `latest.json`);
  `cargo deny check`; `cargo clippy --workspace --all-targets` sin avisos nuevos; todas las pruebas con sus totales; las
  medidas de Task 3 en `--release`. `lsof -i` del proceso durante una búsqueda de actualizaciones: solo
  `github.com`/`objects.githubusercontent.com` por 443 (si se puede sin abrir la interfaz; si no, se deja a mano).
- [ ] **Step 2:** `docs/etapa7-verificacion.md` con el formato de las anteriores y «Falta probar a mano» para Nico: la
  interfaz en inglés (Mac en inglés o elegir English), una actualización de punta a punta (instalar 0.1.0, servir un
  0.1.1 firmado, aceptar e instalar), y **respaldar la clave del actualizador** (sin ella no se pueden publicar
  actualizaciones que la app acepte: copiar `~/.config/ncs-pdf/actualizador.key` y su contraseña del Llavero a un lugar
  seguro). README: idiomas, actualizaciones (qué se conecta y cómo apagarlo), cómo se firman las versiones.
  `ideas-1.1.md`: revisión de cierre (spec §8): marcar lo hecho y dejar el resto para que Nico decida.
- [ ] **Step 3:** instalar en `/Applications` con `ditto` y `codesign --verify --deep --strict`.
- [ ] **Step 4: Commit** `docs: verificación de la etapa 7`
