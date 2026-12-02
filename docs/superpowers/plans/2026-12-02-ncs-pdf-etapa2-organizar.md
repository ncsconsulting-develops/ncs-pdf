# NCS PDF · Etapa 2 (organizar páginas) — Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Juntar varios PDF, separar por páginas o rangos, reordenar, rotar y borrar páginas, y guardar el resultado como copia, sin tocar el original salvo que el usuario lo elija.

**Architecture:** El organizador no modifica documentos abiertos: trabaja sobre una **receta**, que es una lista de `PaginaRef { doc, page, rotacion }` en la interfaz. Reordenar, rotar, borrar, insertar y deshacer son operaciones puras sobre esa lista. Al guardar, el motor arma un PDF nuevo con `PdfDocument::insert_pdf` página por página desde los documentos de origen ya abiertos, le aplica la rotación y lo escribe de forma atómica (archivo temporal en la misma carpeta y `rename`). Separar es lo mismo, una receta por cada parte.

**Tech Stack:** igual que la etapa 1. Del crate `mupdf` 0.8.0 se usan además `PdfDocument::new`, `insert_pdf` (`InsertPdfOptions`), `PdfPage::rotation`/`set_rotation` y `write_to`. No se agregan dependencias nuevas.

**Spec:** `docs/superpowers/specs/2026-12-01-ncs-pdf-design.md`. Esta etapa cubre el objetivo §2.3 y el antiobjetivo §4: «que guardar modifique el original sin querer».

## Global Constraints

- Las de la etapa 1, en `docs/superpowers/plans/2026-12-01-ncs-pdf-etapa1-lector.md` § Global Constraints: AGPL con cabecera SPDX, licencias compatibles, nada sale de la computadora, compilar fuera de iCloud, textos solo en `locales/*.json` (es por defecto, en), no copiar código de Studio y no publicar nada sin el OK de Nico.
- **Por defecto se guarda una copia.** El nombre sugerido es `<nombre>-organizado.pdf` (en inglés `<name>-organized.pdf`), en la carpeta del original. Sobrescribir el original solo pasa si el usuario elige esa misma ruta en el diálogo de guardar, que en macOS pide confirmar el reemplazo.
- **Escritura atómica.** Si algo falla, el destino queda como estaba y no quedan temporales.
- **Ningún documento abierto cambia en memoria.** Las recetas solo se leen.

## Review Focus

1. **Guardar encima del original que está abierto**, en esta pestaña o en otra. Debe funcionar, porque los bytes ya están en memoria. Después, toda pestaña con esa ruta se vuelve a abrir y muestra la versión nueva. → Task 1 (`componer_sobre_el_original`) y Task 4 (`reabrir tras guardar`, comprobación manual).
2. **Falla la escritura** (carpeta sin permiso o inexistente, disco lleno). Debe salir un error claro, sin dejar un archivo a medias ni un `.tmp`, y la receta se conserva para reintentar. → Task 1 (`escritura_fallida_no_deja_rastro`).
3. **Origen con contraseña.** La copia sale **sin contraseña**, y la interfaz lo avisa antes de guardar. → Task 1 (`componer_desde_cifrado_sale_sin_contrasena`) y Task 4 (aviso).
4. **Origen con firmas digitales.** Reorganizar invalida las firmas, así que se avisa antes de guardar. → Task 1 (`detecta_campos_de_firma`) y Task 4 (aviso).
5. **Página con `/Rotate` previo** (escaneos girados). La rotación del usuario se suma a la que ya tenía, módulo 360, y las miniaturas muestran el resultado. → Task 1 (`rotacion_se_suma_a_la_original`).

---

## Estructura de archivos

```
crates/ncs-pdf-core/
  src/types.rs          + PaginaRef; DocInfo gana `firmado: bool` y PageSize gana `rotacion: i32`
  src/error.rs          + SinPaginas, Escritura(String)
  src/componer.rs       NUEVO: arma el PDF de una receta y lo escribe atómicamente
  src/doc.rs            info(): rotación original de cada página y detección de campos de firma
  src/engine.rs         + componer(paginas, destino)
  tests/common/mod.rs   + pdf_rotado(grados), pdf_con_campo_firma()
  tests/componer.rs     NUEVO
app/src-tauri/src/
  comandos.rs           + componer, separar (+ nombre_libre)
app/src/
  api.ts                + PaginaRef, componer(), separar(); DocInfo/PageSize con los campos nuevos
  organizador/receta.ts        NUEVO: operaciones puras sobre la receta (+ deshacer/rehacer, selección)
  organizador/rangos.ts        NUEVO: «1-3, 5, 8-» → grupos; «cada N»
  organizador/Organizador.tsx  NUEVO: cuadrícula de páginas, selección, arrastre, teclado
  organizador/BarraOrganizar.tsx  NUEVO
  dialogos/DialogoSeparar.tsx  NUEVO
  dialogos/DialogoDescartar.tsx NUEVO
  pestanas/estado.ts    + modo "organizar" por pestaña, recetas, documentos extra
  menu/definicion.ts    + juntar, guardarComo, organizar, deshacer/rehacer propios
  App.tsx, estilos.css, locales/*.json
docs/etapa2-verificacion.md   NUEVO
```

---

### Task 1: Motor: componer una receta en un PDF nuevo

**Files:**
- Create: `crates/ncs-pdf-core/src/componer.rs`, `crates/ncs-pdf-core/tests/componer.rs`
- Modify: `src/types.rs`, `src/error.rs`, `src/doc.rs`, `src/engine.rs`, `src/lib.rs`, `tests/common/mod.rs`

**Interfaces:**
- Consumes: `Engine`, `Estado::doc`, `Doc { pdf, locked }`, fixtures `pdf_con_texto`, `pdf_cifrado`, `escribir_tmp`.
- Produces:
  - `pub struct PaginaRef { pub doc: DocId, pub page: u32, pub rotacion: i32 }` (serde, campos en camelCase como el resto). `rotacion` es la rotación **agregada por el usuario**, múltiplo de 90 y posiblemente negativa.
  - `PageSize { width, height, rotacion: i32 }`, donde `rotacion` es el `/Rotate` original normalizado a 0, 90, 180 o 270. `width` y `height` siguen siendo los de la página ya rotada, como hoy.
  - `DocInfo.firmado: bool`: el AcroForm tiene algún campo `/FT /Sig`, buscado en profundidad en `/Kids`.
  - `EngineError::SinPaginas` y `EngineError::Escritura(String)`.
  - `Engine::componer(&self, paginas: Vec<PaginaRef>, destino: PathBuf) -> Result<(), EngineError>`.

- [ ] **Step 1: Agregar los fixtures nuevos y escribir las pruebas que fallan** en `tests/componer.rs`. Fixtures en `common`: `pdf_rotado(grados: i32) -> Vec<u8>` (una página A4 con `/Rotate grados` y el texto «girada») y `pdf_con_campo_firma() -> Vec<u8>` (una página con `/AcroForm << /Fields [campo] >>`, donde el campo es `<< /FT /Sig /T (Firma1) /Kids [] >>`). Cada prueba abre el resultado con un `Engine` nuevo y lo comprueba buscando texto: `search(id, palabra)[0].page`.
  - `componer_reordena_y_borra`: el origen tiene «uno», «dos» y «tres»; la receta `[2, 0]`. El resultado tiene 2 páginas, «tres» en la página 0, «uno» en la 1, y «dos» no aparece.
  - `componer_junta_dos_documentos`: A tiene «alfa» y «beta», B tiene «gamma»; la receta `[A0, B0, A1]` da 3 páginas en ese orden.
  - `rotacion_se_suma_a_la_original`: con `pdf_rotado(90)` y `rotacion: 90`, el resultado tiene `info().pages[0].rotacion == 180` y medidas 595×842. Con `rotacion: -90` da `0`. Con `rotacion: 270` sobre `pdf_rotado(180)` da `90`.
  - `info_informa_rotacion_original`: `pdf_rotado(270)` da `pages[0].rotacion == 270`.
  - `componer_sobre_el_original`: se abre `a.pdf` («uno», «dos») y se compone `[1]` con destino el mismo `a.pdf`. Reabierto, tiene 1 página con «dos», y el documento original sigue dibujando la página 1 (`render(id, 1, 1.0)` da `Ok`).
  - `escritura_fallida_no_deja_rastro`: el destino es `<tmp>/no-existe/x.pdf` y devuelve `Err(EngineError::Escritura(_))`. Con el destino en una carpeta de solo lectura (`set_permissions` 0o555) también da `Escritura`, y la carpeta sigue vacía.
  - `componer_vacio_es_error`: `vec![]` devuelve `Err(EngineError::SinPaginas)`.
  - `componer_con_doc_cerrado`: una `PaginaRef` con un `DocId` inexistente devuelve `NoSuchDoc`, y no se crea el destino.
  - `componer_pagina_fuera_de_rango`: `page: 9` en un documento de 2 páginas devuelve `PageOutOfRange { page: 9, count: 2 }`.
  - `componer_desde_cifrado_sale_sin_contrasena`: `pdf_cifrado("secreto", "user")` se desbloquea y se compone. El resultado abre con `locked == false` y contiene «secreto».
  - `componer_bloqueado_es_error`: un cifrado sin desbloquear devuelve `Locked`.
  - `detecta_campos_de_firma`: `pdf_con_campo_firma()` da `info().firmado == true`, y `pdf_con_texto` da `false`.
  - `ruta_con_acentos_y_espacios`: el destino `<tmp>/Contratos firmados/contraseña ñ.pdf` (carpeta creada) funciona.
  - `#[ignore] perf_juntar_1000_paginas`: dos orígenes de 500 páginas se componen en menos de 5 s. Se imprime el tiempo.

- [ ] **Step 2: Correr y ver que fallan.** Run: `source scripts/entorno.sh && cargo test -p ncs-pdf-core --test componer`. Expected: no compila (faltan `PaginaRef`, `componer` y los campos nuevos).

- [ ] **Step 3: Implementar.**
  - En `componer.rs`: `pub(crate) fn componer(estado: &mut Estado, paginas: &[PaginaRef], destino: &Path) -> Result<(), EngineError>`.
    - Primero valida todas las referencias: que el documento exista, que no esté bloqueado y que la página esté en rango.
    - Después crea `PdfDocument::new()`. Por cada referencia, `insert_pdf(&origen.pdf, InsertPdfOptions { source_pages: vec![page].into(), target: InsertPosition::Append, rotate: Some(rot_final), ..Default::default() })`. Así la rotación se fija en el mismo paso.
    - Fija la rotación en `(rot_original + rotacion).rem_euclid(360)`, donde `rot_original` sale de `origen.pdf.load_pdf_page(page).rotation()`.
    - Escribe a un `Vec<u8>` con `write_to`.
    - Escritura atómica: crea `.<nombre>.ncs-pdf-<pid>.tmp` en la carpeta del destino, `write_all` y `sync_all`, y después `rename`. Cualquier error de E/S borra el temporal y devuelve `Escritura(e.to_string())`.
    - No se pide `garbage` en las opciones de escritura (es lento y no hace falta en un documento nuevo).
  - En `doc.rs`, dentro de `info()`, la rotación de cada página sale de `load_pdf_page(i).rotation()` normalizada, y `firmado` de recorrer `catalog → AcroForm → Fields`. Cualquier error en esa lectura cuenta como `false`: el aviso es una ayuda, no un bloqueo.
  - `Engine::componer` envuelve todo en `ejecutar`.

- [ ] **Step 4: Correr todo el crate.** Run: `cargo test -p ncs-pdf-core`. Expected: todo en verde, incluidas las pruebas previas del crate.

- [ ] **Step 5: Commit.** `git commit -m "feat(core): componer recetas de páginas en un PDF nuevo"`.

### Task 2: Comandos Tauri: componer y separar

**Files:**
- Modify: `app/src-tauri/src/comandos.rs`, `app/src-tauri/src/main.rs`
- Modify: `app/src/api.ts`

**Interfaces:**
- Consumes: `Engine::componer`, `PaginaRef`.
- Produces:
  - Comando `componer(motor, paginas: Vec<PaginaRef>, destino: String) -> Result<(), EngineError>`.
  - Comando `separar(motor, grupos: Vec<Vec<PaginaRef>>, carpeta: String, base: String) -> Result<Vec<String>, EngineError>`: devuelve las rutas escritas en orden. Si falla una parte, devuelve el error; las partes ya escritas se quedan y la interfaz informa cuántas se guardaron.
  - `fn nombre_libre(carpeta: &Path, base: &str, n: usize, total: usize) -> PathBuf`: arma `<base>-parte-<n>.pdf`, con `n` rellenado con ceros a la izquierda según el ancho de `total` (con 12 partes, `parte-01`). Si el archivo ya existe, agrega ` (2)`, ` (3)` y así hasta encontrar uno libre. **Nunca pisa un archivo.**
  - TS: `PaginaRef`, `componer(paginas, destino)`, `separar(grupos, carpeta, base)`, y `PageSize.rotacion` y `DocInfo.firmado` en los tipos espejo.

- [ ] **Step 1: Pruebas que fallan** en `comandos.rs` (`#[cfg(test)]`): `nombre_libre_numera_con_ceros` (n=3, total=12 da `x-parte-03.pdf`), `nombre_libre_no_pisa` (si `x-parte-1.pdf` existe, da `x-parte-1 (2).pdf`; si también existe ese, da `(3)`) y `separar_escribe_partes` (con `pruebas::pdf_minimo` de 2 páginas y grupos `[[p0],[p1]]` se crean 2 archivos de 1 página cada uno).
- [ ] **Step 2: Correr.** Run: `cargo test -p ncs-pdf-app`. Expected: FAIL (no compila).
- [ ] **Step 3: Implementar** los comandos con el ayudante `en_hilo` existente, y registrarlos en `main.rs`. La firma de los tipos TS tiene que coincidir con el serde de Rust.
- [ ] **Step 4: Correr.** Run: `cargo test --workspace && cd app && npx tsc --noEmit`. Expected: verde y sin errores de tipos.
- [ ] **Step 5: Commit.** `git commit -m "feat(app): comandos componer y separar"`.

### Task 3: Lógica pura del organizador: receta, selección, deshacer y rangos

**Files:**
- Create: `app/src/organizador/receta.ts`, `receta.test.ts`, `rangos.ts`, `rangos.test.ts`

**Interfaces:**
- Produces, en `receta.ts`:
  - `interface Organizar { paginas: PaginaRef[]; seleccion: number[]; ancla: number | null; pasado: PaginaRef[][]; futuro: PaginaRef[][] }`. `seleccion` va ordenada ascendente y sin repetidos.
  - `desdeDocumento(doc: DocId, n: number): Organizar`
  - `seleccionar(o, i, modo: "solo" | "alternar" | "rango"): Organizar`. «rango» va del ancla a `i`; si no hay ancla, actúa como «solo».
  - `seleccionarTodo(o)` y `limpiarSeleccion(o)`
  - `rotar(o, grados: 90 | -90)`: rota la selección. Normaliza con `((r % 360) + 360) % 360` para que nunca quede 360 ni negativo.
  - `borrar(o)`: borra la selección, que queda vacía.
  - `mover(o, destino: number)`: lleva la selección, en su orden, a quedar antes del índice `destino` de la lista original, con `destino` entre 0 y `n`. Las páginas movidas quedan seleccionadas.
  - `insertar(o, en: number, refs: PaginaRef[])`: las páginas insertadas quedan seleccionadas.
  - `deshacer(o)` y `rehacer(o)`
  - `hayCambios(o, original: PaginaRef[]): boolean`
  - Toda operación que cambia `paginas` guarda la lista anterior en `pasado` (con tope de 100 entradas) y vacía `futuro`. Una operación sin efecto, como rotar sin selección, devuelve el mismo objeto y no ensucia el historial.
- Produces, en `rangos.ts`:
  - `parsearRangos(texto: string, total: number): { grupos: number[][] } | { error: "vacio" | "formato" | "fuera"; detalle?: string }`. Los números son base 1 en el texto y base 0 en el resultado. Se aceptan `1-3, 5, 8-` (`8-` significa hasta el final), espacios, `;` como separador y el guion largo `–`.
  - `cadaN(total: number, n: number): number[][]`
  - `cadaPagina(total)`, equivalente a `cadaN(total, 1)`.

- [ ] **Step 1: Pruebas que fallan.**
  - receta:
    - `rotar suma y normaliza` (270 + 90 da 0; 0 − 90 da 270)
    - `borrar quita la selección`
    - `mover hacia adelante y hacia atrás` (con `[a,b,c,d,e]`, seleccionar b y d y mover a 5 da `[a,c,e,b,d]`; seleccionar d y mover a 0 da `[d,a,b,c,e]`; mover a una posición dentro de la selección no cambia nada)
    - `insertar en el medio`
    - `deshacer y rehacer` (tres operaciones, deshacer dos, rehacer una; una operación nueva vacía `futuro`)
    - `sin selección no ensucia el historial`
    - `selección por rango con shift` (ancla 1, rango a 4 da `[1,2,3,4]`; alternar 2 da `[1,3,4]`)
    - `historial acotado a 100`
    - `hayCambios` (rotar y volver a rotar al revés da `false`)
  - rangos:
    - `«1-3, 5, 8-» con 10 páginas` da `[[0,1,2],[4],[7,8,9]]`
    - `«3-1» es formato`
    - `«0» y «11» son fuera`
    - `vacío` y `«a-b»` son formato
    - `«2–4» con guion largo`
    - `cadaN(7, 3)` da `[[0,1,2],[3,4,5],[6]]`
    - `cadaN(n ≤ 0)` da `[]`
- [ ] **Step 2: Correr.** Run: `cd app && npx vitest run src/organizador`. Expected: FAIL (no existen los módulos).
- [ ] **Step 3: Implementar** las funciones puras, sin React.
- [ ] **Step 4: Correr.** Run: `npx vitest run`. Expected: verde, con las 30 pruebas previas incluidas.
- [ ] **Step 5: Commit.** `git commit -m "feat(ui): lógica pura del organizador y rangos"`.

### Task 4: Vista Organizar, guardar como y descartar cambios

**Files:**
- Create: `app/src/organizador/Organizador.tsx`, `organizador/BarraOrganizar.tsx`, `dialogos/DialogoDescartar.tsx`
- Modify: `app/src/pestanas/estado.ts` (+ tests), `App.tsx`, `estilos.css`, `locales/es.json`, `locales/en.json`

**Interfaces:**
- Consumes: `receta.ts`, `componer`, `urlPagina`, `DocInfo.firmado`, `PageSize.rotacion`.
- Produces:
  - `Pestana` gana `modo: "leer" | "organizar"`, `organizar: Organizar | null` y `extras: DocId[]` (documentos abiertos solo para esta receta; se cierran junto con la pestaña).
  - Acciones nuevas del reductor:
    - `organizar` (entra al modo y crea la receta desde el documento si no existía)
    - `leer`
    - `receta` (recibe el `Organizar` nuevo)
    - `extras` (agrega un `DocId`)
    - `guardado` (vacía la receta y vuelve al modo leer)
  - `cerrar` se mantiene igual, pero `App` primero pregunta con `DialogoDescartar` si `hayCambios`.

- [ ] **Step 1: Pruebas que fallan** en `pestanas/estado.test.ts`:
  - `organizar crea la receta una sola vez` (entrar, salir y volver a entrar conserva los cambios)
  - `extras se acumulan`
  - `guardado limpia la receta`
  - `receta de otra pestaña no cambia la activa` (por la misma razón que el fallo I-1 de la etapa 1)
- [ ] **Step 2: Correr.** Run: `npx vitest run src/pestanas`. Expected: FAIL.
- [ ] **Step 3: Implementar el reductor y la vista.**
  - **Barra**: botón «Organizar» o «Leer» (alternan) en la barra principal.
  - **Organizador**: cuadrícula de miniaturas de 140 px de ancho, virtualizada por filas con `rangoVisible`. Cada miniatura usa `urlPagina(ref.doc, ref.page, escala)` y `transform: rotate(ref.rotacion deg)`, con la caja ajustada cuando la rotación es de 90 o 270. Debajo lleva el número de posición y, si la página viene de otro archivo, el nombre corto de ese archivo.
  - **Selección**: clic, ⌘ con clic y ⇧ con clic.
  - **Teclado**: flechas para mover el foco, espacio para seleccionar, ⌫ o Supr para borrar, ⌥← y ⌥→ para mover la selección una posición, y `R` / ⇧R para rotar a la derecha o a la izquierda.
  - **Arrastrar para reordenar**: con eventos de puntero (`pointerdown`/`move`/`up` y `setPointerCapture`), no con arrastre HTML5, porque en Tauri choca con el soltar archivos de la ventana. Mientras se arrastra se ve una línea de inserción. Se empieza a arrastrar recién cuando el puntero se movió 5 px.
  - **BarraOrganizar**: rotar a la izquierda, rotar a la derecha, borrar, extraer selección, insertar PDF, separar, deshacer, rehacer y «Guardar como…». Los botones se desactivan según haya selección o historial, y cada uno tiene `aria-label`.
  - **Guardar como**: `save()` de `@tauri-apps/plugin-dialog`, con `defaultPath` `<carpeta>/<nombre>-organizado.pdf` y filtro PDF.
    - Antes de abrir el diálogo, si algún origen tiene `firmado`, se muestra el aviso `organizar.avisoFirmas`; si alguno fue desbloqueado con contraseña, `organizar.avisoContrasena`. Los dos se muestran en un diálogo propio con «Continuar» y «Cancelar».
    - Al guardar bien, toda pestaña con `ruta === destino` se reabre (cerrar y abrir), y se muestra el aviso «Guardado en {ruta}».
    - Si la pestaña organizada no es la del destino, vuelve al modo leer con la receta limpia.
    - Si falla, se muestra un aviso con el mensaje y la receta queda intacta.
  - **Extraer selección**: es «Guardar como» con solo las páginas elegidas. El nombre por defecto es `<nombre>-paginas-<a>-<b>.pdf` si son consecutivas, o `<nombre>-extracto.pdf` si no.
  - **Cerrar** una pestaña o la ventana con cambios abre `DialogoDescartar` («Descartar» / «Cancelar»). Para la ventana se usa `onCloseRequested` de `getCurrentWindow()`.
  - Textos en `locales/es.json` y `en.json`, sección `organizar`. Revisar con `i18n.test.ts` que las dos tengan las mismas claves.
- [ ] **Step 4: Correr.** Run: `npx vitest run && npx tsc --noEmit`. Expected: verde.
- [ ] **Step 5: Probar a mano el paquete en desarrollo.** Run: `npm run tauri dev`, con capturas solo de la ventana como en la etapa 1. Expected: se ve la cuadrícula y las páginas rotadas se ven giradas.
- [ ] **Step 6: Commit.** `git commit -m "feat(ui): vista organizar, guardar como y descartar cambios"`.

### Task 5: Juntar, insertar, separar y menú

**Files:**
- Create: `app/src/dialogos/DialogoSeparar.tsx`
- Modify: `App.tsx`, `menu/definicion.ts` (+ test), `locales/*.json`

**Interfaces:**
- Consumes: `separar`, `parsearRangos`, `cadaN`, `insertar`, acciones `extras` y `receta`.
- Produces: ids de menú `juntar` (⇧⌘J), `guardarComo` (⇧⌘S), `organizar` (⌥⌘O), `deshacer` (⌘Z) y `rehacer` (⇧⌘Z).

- [ ] **Step 1: Pruebas que fallan** en `menu/definicion.test.ts`. Primero, que ningún atajo se repita en todo el menú. Segundo, que `Edición` tenga `deshacer` y `rehacer` propios en lugar de `Undo` y `Redo` predefinidos.
- [ ] **Step 2: Correr.** Run: `npx vitest run src/menu`. Expected: FAIL.
- [ ] **Step 3: Implementar.**
  - **Juntar PDF…**: `open({ multiple: true, filters: PDF })` y abrir cada archivo. Si uno pide contraseña, se usa el `DialogoContrasena` existente; cancelar lo saltea con un aviso. Se crea una pestaña nueva «Sin título» en modo organizar, con todas las páginas en el orden elegido y los documentos en `extras`. Su «Guardar como» sugiere `~/Desktop/combinado.pdf` (en inglés `merged.pdf`).
  - **Insertar PDF…** (botón de la barra): el mismo flujo de apertura. Inserta después de la última página seleccionada o, si no hay selección, al final.
  - **Separar…**: `DialogoSeparar` con tres modos:
    - «Cada página»
    - «Cada N páginas» (campo numérico)
    - «Por rangos» (campo de texto con `parsearRangos` y su error en línea)

    Se elige la carpeta con `open({ directory: true })` y se llama a `separar`. El aviso final dice «Se guardaron N archivos en {carpeta}», con un botón para mostrarlos en el Finder (`revealItemInDir` del plugin opener). Si una parte falla, el aviso dice cuántas se guardaron y cuál falló.
  - **Deshacer y Rehacer propios**: si el foco está en un `input` o `textarea`, llaman a `document.execCommand("undo"/"redo")`; si no, en modo organizar actúan sobre la receta. Es una decisión registrada como `Ruling` porque reemplaza ítems predefinidos.
- [ ] **Step 4: Correr.** Run: `npx vitest run && npx tsc --noEmit && cargo test --workspace`. Expected: verde.
- [ ] **Step 5: Commit.** `git commit -m "feat(ui): juntar, insertar, separar y menú"`.

### Task 6: Verificación de la etapa y empaquetado

**Files:**
- Create: `docs/etapa2-verificacion.md`
- Modify: `README.md` (qué hace ahora), `THIRD-PARTY-NOTICES.md` (si cambió algo)

- [ ] **Step 1: Correr `scripts/empaquetar.sh`.** Expected: licencias OK, todas las pruebas en verde, `.dmg` generado y `codesign --verify` válido.
- [ ] **Step 2: Comprobar con la app empaquetada**, abriendo con `open -a`, capturando solo la ventana y revisando `lsof -i` (0 conexiones). Con el corpus de las pruebas:
  - juntar 2 archivos
  - separar el manual de Studio en partes de 10 páginas
  - rotar una página y guardar
  - abrir el resultado en Vista Previa para confirmar que lo lee otro programa

  Si el permiso del Mac impide automatizar algún clic, va a la lista manual de Nico.
- [ ] **Step 3: Escribir `docs/etapa2-verificacion.md`**: resultados, lista manual pendiente, rulings y menores diferidos (mismo formato que la etapa 1).
- [ ] **Step 4: Commit.** `git commit -m "docs: verificación de la etapa 2"`.

## Decisiones tomadas en este plan (para revisar)

- **Receta en la interfaz, documento nuevo al guardar.** No se editan documentos abiertos. Deshacer sale gratis, juntar y reordenar son la misma operación y el original nunca cambia en memoria. Costo: la copia **pierde el índice (marcadores) y los enlaces internos** del original. Se recuperan en una etapa posterior si hace falta.
- La copia de un PDF con contraseña **sale sin contraseña**, con aviso. Volver a ponerle contraseña queda para más adelante.
- Al organizar un PDF firmado se avisa que las firmas dejan de valer, pero no se impide.
- Arrastre con eventos de puntero en lugar de arrastre HTML5, por el conflicto con soltar archivos en la ventana de Tauri.
