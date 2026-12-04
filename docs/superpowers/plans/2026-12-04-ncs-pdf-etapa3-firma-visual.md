# NCS PDF · Etapa 3 (cinta de herramientas y firma visual) — Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Al abrir un documento aparece una cinta de herramientas por tarea (Inicio, Organizar, Firmar) y se puede firmar visualmente: dibujar o importar una firma o timbre, colocarla (a mano o en un lugar de firma detectado), con fecha opcional, y guardar una copia firmada que es un PDF real.

**Architecture:** El motor gana dos módulos: `lugares.rs` (detecta lugares de firma con el texto estructurado de MuPDF y los widgets `/FT /Sig`) y `estampar.rs` (escribe la copia firmada). La interfaz trabaja con coordenadas de la página tal como se ve (origen arriba a la izquierda, ya rotada, en puntos: las mismas que la búsqueda) y el motor las lleva al espacio PDF con la inversa de `PdfPage::ctm()`. Sin firmas digitales previas, cada imagen se agrega **una vez** como XObject y cada página la dibuja con `q … cm /NcsFirmaN Do Q` en un flujo de contenido nuevo (el contenido original se encierra en `q`/`Q`); con firmas digitales previas, nada del contenido cambia: cada firma es una anotación `/Stamp` con apariencia propia en un **guardado incremental** (los bytes originales quedan como prefijo exacto). La biblioteca de firmas vive en el proceso de la app (`app/src-tauri/src/firmas.rs`): PNG + `biblioteca.json` en `~/Library/Application Support/NCS PDF/firmas/`. La cinta es una definición de datos pura (`cinta/definicion.ts`) que las etapas 4–6 amplían agregando herramientas o pestañas.

**Tech Stack:** igual que las etapas 1 y 2. Del crate `mupdf` 0.8 se usan además `Page::to_text_page` + `TextPage::structured()`, `PdfPage::ctm`, `Image::from_bytes`/`from_pixmap`, `Pixmap::new`/`samples_mut`, `PdfDocument::add_image`, `add_stream`, `new_object_from_str` y `PdfWriteOptions::set_incremental`. Sin dependencias nuevas. `qpdf` (Homebrew) solo para verificar, nunca enlazado.

**Spec:** `docs/superpowers/specs/2026-12-01-ncs-pdf-design.md` §2.6, §2.9, §4, §6.4 y §8 («Firma visual sobre un PDF ya firmado digitalmente»).

## Global Constraints

- Las de las etapas 1 y 2: AGPL con cabecera SPDX, licencias compatibles, **nada sale de la computadora**, compilar fuera de iCloud (`source scripts/entorno.sh`), textos solo en `locales/*.json`, no copiar código de Studio, no publicar nada.
- Español neutro con «usted», sin voseo (nunca «ingresá», «elegí», «tenés»), mayúscula solo al inicio, sin etiquetas en mayúsculas.
- **Por defecto se guarda una copia**: `<nombre>-firmado.pdf` (en inglés `<name>-signed.pdf`). Sobrescribir solo si el usuario elige ese archivo y confirma el reemplazo (flujo de la etapa 2). Escritura atómica (`escribir_atomico`).
- **Ningún documento abierto cambia en memoria**: el motor firma sobre una copia (`PdfDocument::from_bytes(&doc.bytes)`).
- La firma visual en un PDF sin firmas digitales va **en el contenido de la página**; con firmas digitales, como `/Stamp` en guardado incremental, y se avisa.
- Cada imagen se incrusta una sola vez aunque se coloque en varias páginas.
- Una pestaña de la cinta sin herramientas no se muestra: en esta etapa no hay **Editar** ni **Convertir**.

## Review Focus

1. **Páginas rotadas o con MediaBox desplazada** (escaneos girados, `/MediaBox [50 50 …]`): la firma debe salir donde se vio y derecha. → Task 2 (`estampa_en_pagina_rotada_y_desplazada`, comprueba con el texto estructurado del resultado y con el área no blanca dibujada).
2. **PDF ya firmado digitalmente**: los bytes originales quedan intactos como prefijo del resultado y la salida pasa `qpdf --check`. → Task 2 (`firmado_guarda_incremental_sin_tocar_bytes`).
3. **PDF con contraseña**: la copia firmada conserva la misma protección y se abre con la misma contraseña. → Task 2 (`firmar_cifrado_conserva_contrasena`).
4. **Contenido original con estado gráfico sin cerrar** (un `cm` sin `Q`): la firma no hereda la transformación. → Task 2 (`contenido_desbalanceado_no_deforma_firma`).
5. **Imágenes de firma raras**: JPG sin alfa, PNG con alfa, imagen enorme (se reduce a 2000 px de lado) y un archivo que no es imagen (error claro). → Task 3 (`importar_*`).

---

## Estructura de archivos

```
crates/ncs-pdf-core/
  src/types.rs        + LugarFirma, TipoLugar, Estampa, TextoFecha, ModoFirma; DocInfo.firmas_digitales
  src/geometria.rs    NUEVO: Mat (afín 2D), de_vista_a_pdf(ctm), rect en vista ↔ PDF
  src/lugares.rs      NUEVO: detección de lugares de firma
  src/estampar.rs     NUEVO: copia firmada (contenido o incremental)
  src/imagen.rs       NUEVO: preparar imagen de firma (PNG RGBA, quitar fondo blanco, reducir)
  src/doc.rs, engine.rs, lib.rs
  tests/common/mod.rs + pdf_para_firmar(), pdf_firmado_digital(), pdf_rotado_desplazado(), png_prueba()
  tests/lugares.rs, tests/estampar.rs, tests/imagen.rs   NUEVOS
app/src-tauri/src/
  firmas.rs           NUEVO: biblioteca (listar, guardar, importar, renombrar, borrar, png)
  comandos.rs, main.rs, protocolo.rs (+ /firma/{id})
app/src/
  cinta/definicion.ts (+test)   pestañas y herramientas de la cinta, pura
  cinta/Cinta.tsx, cinta/Iconos.tsx
  firmar/colocar.ts (+test)     encajar, mover, escalar con proporción, límites
  firmar/fecha.ts (+test)       formatos de fecha y posición junto a la firma
  firmar/estado.ts (+test)      colocaciones de una pestaña (reductor puro)
  firmar/recorte.ts (+test)     caja de lo dibujado en el lienzo
  firmar/CapaFirmas.tsx         capa sobre cada página: lugares y firmas colocadas
  firmar/PanelFirmas.tsx        biblioteca (lateral en modo Firmar)
  firmar/BarraPropiedades.tsx   tamaño, fecha y formato
  firmar/DialogoDibujar.tsx, firmar/DialogoImportar.tsx
  pestanas/estado.ts            modo "firmar", firmar por pestaña, conCambios
  menu/definicion.ts            pestañas de la cinta y menú Firmar
  inicio/herramientas.ts        firmaDibujada y timbre disponibles; firmaDigital próximamente
  App.tsx, api.ts, estilos.css, locales/*.json
docs/etapa3-verificacion.md
```

---

### Task 1: Motor: geometría y detección de lugares de firma

**Files:** Create `src/geometria.rs`, `src/lugares.rs`, `tests/lugares.rs`; Modify `types.rs`, `doc.rs`, `engine.rs`, `lib.rs`, `tests/common/mod.rs`.

**Interfaces:**
- Produces:
  - `pub enum TipoLugar { Campo, Texto, Linea }` (serde en minúscula: `"campo" | "texto" | "linea"`).
  - `pub struct LugarFirma { pub pagina: u32, pub rect: RectPt, pub tipo: TipoLugar, pub etiqueta: String }`. `rect` en coordenadas de vista (como `SearchHit`).
  - `Engine::lugares_firma(&self, id: DocId) -> Result<Vec<LugarFirma>, EngineError>` (cacheado en `Doc`).
  - `DocInfo.firmas_digitales: bool`: algún campo `/FT /Sig` tiene `/V` (está firmado). `firmado` sigue significando «tiene campos de firma».
  - `geometria::Mat { a,b,c,d,e,f }` con `mul`, `inv`, `punto`, `rect` (caja envolvente).

- [ ] **Step 1: Fixtures y pruebas que fallan.** `pdf_para_firmar()`: una página A4 con «Contrato de trabajo», una línea `______________________` en (72, 200) y debajo «Firma del trabajador» y «RUT: 12.345.678-9»; a la derecha «Firma: ____________»; abajo «p.p. Empresa Ltda.» sola; un párrafo largo «La firma de este contrato obliga a las partes…» (no es lugar). `pdf_con_campo_firma_vacio_y_firmado()`: dos widgets `/FT /Sig`, uno sin `/V` con `/Rect [300 100 500 150]` y otro con `/V`. Pruebas:
  - `detecta_linea_sobre_firma_y_rut`: un lugar `Linea` cuyo `rect.x0≈72`, borde inferior ≈ altura de la línea de guiones (±3 pt), ancho ≈ el de los guiones.
  - `detecta_etiqueta_con_guiones_en_la_misma_linea`: «Firma: ____» da un lugar sobre los guiones, no sobre la palabra.
  - `detecta_pp`: un lugar `Texto` encima de «p.p.».
  - `no_detecta_parrafos`: ningún lugar cuyo `rect` toque el párrafo largo.
  - `sin_repetidos`: la línea con «Firma del trabajador» debajo da **un** lugar, no dos.
  - `detecta_campo_vacio_no_firmado`: el widget sin `/V` es un lugar `Campo` con `rect` en vista = (300, 842−150, 500, 842−100); el firmado no aparece.
  - `lugares_en_pagina_rotada`: con `/Rotate 90`, el `rect` del campo cae dentro de la página vista (595×842 rotada a 842×595).
  - `firmas_digitales_en_info`: `true` solo para el PDF con campo firmado.
- [ ] **Step 2: Correr y ver que fallan.** `cargo test -p ncs-pdf-core --test lugares` → no compila.
- [ ] **Step 3: Implementar.** Texto: `load_page(i).to_text_page(TextPageFlags::empty()).structured()`; por línea, texto normalizado (minúsculas, sin acentos). Etiqueta = línea corta (≤ 40 caracteres útiles) que empieza con `firma`, `signature`, `firmado`, `p.p.` o `pp.`; si la misma línea trae ≥ 5 `_`, el lugar son esos guiones. Línea de guiones = racha de ≥ 5 `_` (una racha por línea) con una etiqueta, «nombre», «name», «rut» o un RUT (`\d{1,2}\.?\d{3}\.?\d{3}-[\dkK]`) en la misma línea o hasta 60 pt debajo. Lugar sobre guiones: ancho de la racha (mín. 100 pt), alto `clamp(ancho×0.35, 30, 60)`, base 1 pt bajo la racha. Lugar sobre etiqueta sin guiones: centrado sobre ella, ancho `max(ancho etiqueta, 140)`, alto 45, base 2 pt sobre la etiqueta. Se descartan los lugares de etiqueta cuyo rect se cruza con uno de guiones o de campo (prioridad campo > línea > texto). Widgets: recorrer `/Annots` de cada página, `/Subtype /Widget` con `FT` heredable = `Sig` y sin `/V` heredable; `rect` = `/Rect` por `ctm`.
- [ ] **Step 4:** `cargo test -p ncs-pdf-core` → verde.
- [ ] **Step 5: Commit** `feat(core): detectar lugares de firma`.

### Task 2: Motor: estampar firmas en una copia

**Files:** Create `src/estampar.rs`, `tests/estampar.rs`; Modify `types.rs`, `engine.rs`, `lib.rs`, `tests/common/mod.rs`.

**Interfaces:**
- Produces:
  - `pub struct Estampa { pub pagina: u32, pub rect: RectPt, pub imagen: usize }` (rect en vista; la imagen se estira al rect: la interfaz ya cuidó la proporción).
  - `pub struct TextoFecha { pub pagina: u32, pub x: f32, pub y: f32, pub tamano: f32, pub texto: String }` (`x, y` = inicio de la línea base, en vista).
  - `pub enum ModoFirma { Contenido, Incremental }` (serde minúscula).
  - `Engine::estampar(&self, id: DocId, imagenes: Vec<Vec<u8>>, estampas: Vec<Estampa>, textos: Vec<TextoFecha>, destino: PathBuf) -> Result<ModoFirma, EngineError>`.
  - Errores: `SinPaginas` si no hay estampas ni textos; `PageOutOfRange`; `Corrupt` si una imagen no se puede leer; `Locked`.
- [ ] **Step 1: Pruebas que fallan** (cada salida se reabre con un `Engine` nuevo; las que tienen `qpdf` lo corren si está instalado y fallan si `qpdf --check` no da 0):
  - `estampa_en_contenido`: 1 estampa en la página 0 de `pdf_para_firmar`; devuelve `Contenido`; la página no tiene `/Annots` nuevas; dibujar la página da píxeles oscuros dentro del rect y blancos fuera de él (en una zona sin texto); `qpdf --check` OK.
  - `imagen_una_sola_vez`: la misma imagen en 3 páginas de un PDF de 3 páginas → en el resultado hay exactamente un objeto `/Subtype /Image` con el ancho de la imagen (más su `/SMask`).
  - `fecha_es_texto_real`: con `TextoFecha { texto: "4 de diciembre de 2026" }`, buscar «diciembre» en el resultado da un rect cerca de `(x, y)`.
  - `estampa_en_pagina_rotada_y_desplazada`: con `/Rotate 90` y `/MediaBox [50 50 645 892]`, la zona oscura dibujada cae en el rect pedido (±2 px a escala 1) y la fecha sale horizontal (su rect de búsqueda es más ancho que alto).
  - `contenido_desbalanceado_no_deforma_firma`: el contenido original es `2 0 0 2 0 0 cm` sin `q/Q`; la zona oscura sigue en el rect pedido.
  - `firmado_guarda_incremental_sin_tocar_bytes`: con `pdf_firmado_digital()` devuelve `Incremental`; `resultado.starts_with(original)`; la página tiene una anotación `/Stamp` con `/AP /N`; el contenido de la página no cambió; `qpdf --check` OK.
  - `firmar_cifrado_conserva_contrasena`: `pdf_cifrado` desbloqueado → el resultado pide contraseña y abre con la misma.
  - `firmar_sobre_el_original`: destino = archivo abierto; funciona y el documento abierto sigue dibujando.
  - `imagen_invalida_es_error`: bytes `b"no"` → `Corrupt`, y no se crea el destino.
- [ ] **Step 2: Correr.** No compila.
- [ ] **Step 3: Implementar.** Copia: `PdfDocument::from_bytes` + `authenticate`. `firmas_digitales` decide el modo. Vista→PDF: `inv = ctm.inv()`; la matriz de la imagen en vista es `[w 0 0 -h x0 y1]`, en PDF `img × inv`. Texto: `[t 0 0 -t x y]`·`[1 0 0 -1 0 0]` … es decir `Tm = [t 0 0 t x y] × flipY × inv` con la fuente Helvetica (WinAnsi, base 14) declarada en `/Resources /Font /NcsHelv`. Contenido: un flujo previo `q\n`, el original y uno nuevo `Q\n q … Q`, en `/Contents` como arreglo; los recursos de la página se copian (`copy_dict`) antes de agregar `/XObject` y `/Font` (pueden ser heredados o compartidos). Incremental: por estampa, un Form XObject `/BBox [0 0 w h]` que dibuja la imagen (y la fecha si cae en esa estampa no aplica: cada `TextoFecha` es su propia anotación `/Stamp` con su caja) y una anotación `/Type /Annot /Subtype /Stamp /F 4 /Rect … /AP << /N … >> /Name /NcsFirma /P página`; se agrega a `/Annots` de la página (copiando el arreglo). Escribir con `set_incremental(true)` y sin `garbage`; MuPDF copia los bytes originales al principio. Sin firmas: `garbage_level(1)` como `componer` y misma protección.
- [ ] **Step 4:** `cargo test -p ncs-pdf-core` verde.
- [ ] **Step 5: Commit** `feat(core): estampar firmas visuales en una copia`.

### Task 3: Motor: preparar imágenes de firma

**Files:** Create `src/imagen.rs`, `tests/imagen.rs`; Modify `engine.rs`, `lib.rs`.

**Interfaces:**
- Produces `pub struct ImagenFirma { pub png: Vec<u8>, pub ancho: u32, pub alto: u32 }` y `Engine::preparar_imagen(&self, bytes: Vec<u8>, quitar_fondo: bool) -> Result<ImagenFirma, EngineError>`: decodifica PNG/JPG, deja RGBA, con `quitar_fondo` vuelve transparente lo casi blanco (luminancia ≥ 235 → alfa 0; entre 200 y 235, alfa proporcional), reduce a 2000 px de lado mayor como máximo y recorta los bordes totalmente transparentes.
- [ ] **Step 1: Pruebas que fallan:** `importar_jpg_sin_alfa` (sale PNG con alfa 255 en todo), `importar_png_conserva_alfa` (un píxel con alfa 0 sigue en 0), `quitar_fondo_blanco` (JPG blanco con un trazo negro: fondo alfa 0, trazo 255, y la imagen se recorta al trazo), `importar_enorme_se_reduce` (4000×1000 → 2000×500), `importar_no_imagen_es_error` (`Corrupt`).
- [ ] **Step 2–4:** fallan, implementar con `Image::from_bytes → to_pixmap`, armar un `Pixmap` RGB con alfa (muestras premultiplicadas) y `write_to(PNG)`; verde.
- [ ] **Step 5: Commit** `feat(core): preparar imágenes de firma`.

### Task 4: App: biblioteca de firmas y comandos

**Files:** Create `app/src-tauri/src/firmas.rs`; Modify `comandos.rs`, `main.rs`, `protocolo.rs`, `app/src/api.ts`.

**Interfaces:**
- Produces (Rust): `pub struct Biblioteca { dir: PathBuf }` con `listar() -> Vec<FirmaGuardada>`, `guardar(nombre, tipo, png, ancho, alto) -> FirmaGuardada`, `renombrar(id, nombre)`, `borrar(id)`, `png(id) -> Vec<u8>`. `FirmaGuardada { id: String, nombre: String, tipo: "dibujada" | "imagen", ancho: u32, alto: u32 }`. Índice en `biblioteca.json` (escritura atómica), imágenes `<id>.png`; `id` = 16 hex de tiempo + contador (solo `[0-9a-f]`, se valida en cada comando: nada de rutas).
- Comandos: `firmas_listar`, `firmas_guardar_dibujo(nombre, png: Vec<u8>)`, `firmas_importar(ruta, nombre, quitar_fondo)`, `firmas_renombrar(id, nombre)`, `firmas_borrar(id)`, `lugares_firma(id)`, `firmar(id, estampas: Vec<EstampaUi { pagina, rect, firma: String }>, textos, destino) -> ModoFirma`. `firmar` carga cada firma distinta una vez y arma `imagenes` + índices.
- Protocolo: `ncspdf://localhost/firma/{id}` → PNG de la biblioteca (`Cache-Control: no-store`).
- Carpeta: `app.path().data_dir()/NCS PDF/firmas` (la del spec), creada al primer uso.
- [ ] **Step 1: Pruebas que fallan** en `firmas.rs`: `guardar_y_listar`, `renombrar`, `borrar_quita_archivo_e_indice`, `id_con_ruta_es_error` (`"../x"`), `indice_dañado_se_trata_como_vacio`; en `protocolo.rs`: `parse_firma`.
- [ ] **Step 2–4:** fallan → implementar → `cargo test --workspace` y `npx tsc --noEmit` verdes.
- [ ] **Step 5: Commit** `feat(app): biblioteca de firmas y comandos de firma`.

### Task 5: Interfaz: lógica pura de la firma

**Files:** Create `firmar/colocar.ts`, `firmar/fecha.ts`, `firmar/estado.ts`, `firmar/recorte.ts` y sus `.test.ts`.

**Interfaces:**
- `colocar.ts`: `type Caja = { x: number; y: number; ancho: number; alto: number }`; `encajar(proporcion: number, lugar: RectPt): Caja` (cabe en el lugar, centrada en horizontal, apoyada abajo); `enPunto(proporcion, ancho, x, y, pagina: {width,height}): Caja` (centrada en el clic, dentro de la página); `mover(c, dx, dy, pagina)`; `escalar(c, nuevoAncho, pagina)` (mantiene proporción y la esquina superior izquierda; ancho mínimo 20 pt, nunca más grande que la página).
- `fecha.ts`: `type FormatoFecha = "dd-mm-aaaa" | "d de mes de aaaa" | "aaaa-mm-dd"`; `formatearFecha(d: Date, f: FormatoFecha, idioma: "es"|"en"): string` («04-12-2026», «4 de diciembre de 2026» / «December 4, 2026», «2026-12-04»); `posicionFecha(c: Caja, tamano: number): { x: number; y: number }` (debajo de la firma, alineada a la izquierda: `y = c.y + c.alto + tamano`).
- `estado.ts`: `interface Colocada { clave: string; firma: string; proporcion: number; pagina: number; caja: Caja; fecha: boolean }`; `interface Firmar { colocadas: Colocada[]; seleccion: string | null }`; acciones puras `agregar`, `actualizar(clave, caja)`, `quitar(clave)`, `seleccionar(clave|null)`, `alternarFecha(clave)`, `quitarFirma(id)` (al borrar de la biblioteca); `paraGuardar(f, formato, idioma, hoy, tamano): { estampas, textos }`.
- `recorte.ts`: `cajaDibujo(alfa: Uint8ClampedArray, ancho, alto, margen): {x,y,ancho,alto} | null`.
- [ ] **Step 1: Pruebas que fallan** con valores concretos: `encajar(3, {x0:100,y0:100,x1:250,y1:150})` → `{x:100, y:100, ancho:150, alto:50}`; `encajar(1, …)` → alto 50, ancho 50, x 150; `escalar` no baja de 20 ni pasa el ancho de la página; `mover` no sale de la página; `formatearFecha(new Date(2026,11,4), …)` los tres formatos en es y en; `paraGuardar` da un `TextoFecha` solo para las colocadas con fecha; `cajaDibujo` de un lienzo vacío da `null`.
- [ ] **Step 2–4:** fallan → implementar → `npx vitest run` verde.
- [ ] **Step 5: Commit** `feat(ui): lógica pura de la firma visual`.

### Task 6: Interfaz: cinta de herramientas

**Files:** Create `cinta/definicion.ts` (+test), `cinta/Cinta.tsx`, `cinta/Iconos.tsx`; Modify `pestanas/estado.ts` (+test), `menu/definicion.ts` (+test), `App.tsx`, `estilos.css`, `locales/*.json`; Delete `organizador/BarraOrganizar.tsx` (sus botones pasan a la cinta).

**Interfaces:**
- `type IdPestanaCinta = "inicio" | "organizar" | "firmar"` (las etapas 4–6 suman `"editar"`, `"convertir"`).
- `type IdHerramientaCinta` = herramientas de cada pestaña: Inicio `abrir, guardarComo, imprimir, buscar, alejar, acercar, ajustar, miniaturas`; Organizar `rotarIzq, rotarDer, borrar, insertar, extraer, separar, juntar, deshacer, rehacer, guardar`; Firmar `colocar, dibujar, importar, lugares, quitarTodas, guardarFirmado`.
- `PESTANAS_CINTA: { id: IdPestanaCinta; herramientas: { id: IdHerramientaCinta; principal?: boolean }[] }[]` y `pestanasVisibles()` = las que tienen herramientas.
- `CLAVE_CINTA = "ncs-pdf.cinta"`; `leerCinta(texto: string | null): IdPestanaCinta` (por defecto `"inicio"`; cualquier valor desconocido → `"inicio"`).
- `Pestana.modo` pasa a `"leer" | "organizar" | "firmar"`; `Pestana.firmar: Firmar | null`; acciones `{ tipo: "firmar"; clave }`, `{ tipo: "firmas"; clave; firmar: Firmar }`; `"leer"` y `"organizar"` conservan las colocaciones; `conCambios` cuenta colocaciones sin guardar; `"recargar"`/`"guardado"` las vacían.
- Menú «Ver»: `cintaInicio` ⌥⌘1, `organizar` ⌥⌘O (igual que antes, ahora lleva a la pestaña Organizar), `cintaFirmar` ⌥⌘S; submenú «Firmar»: `dibujarFirma`, `importarFirma`, `lugaresFirma`, `guardarFirmado`.
- [ ] **Step 1: Pruebas que fallan:** `definicion.test.ts` (`pestanasVisibles()` es exactamente `["inicio","organizar","firmar"]`; ninguna pestaña vacía; ids únicos; cada herramienta y pestaña con texto en es y en; `leerCinta` con `null`, `"firmar"` y `"editar"`); `estado.test.ts` (`firmar` entra al modo firmar con `firmar` vacío, `conCambios` con una colocada, `recargar` la vacía); `definicion.test.ts` del menú (atajos nuevos y únicos).
- [ ] **Step 2–4:** fallan → implementar. `Cinta` = `role="tablist"` con las pestañas y una fila `role="toolbar"` de botones con ícono y nombre; el modo de la pestaña del documento y la pestaña de la cinta son lo mismo; al elegir una pestaña se guarda en `localStorage` y un documento que termina de abrirse entra en la última pestaña usada. Las acciones de la cabecera de la etapa 1 (zoom, página, buscar, imprimir) pasan a la pestaña Inicio; la barra de cabecera queda con Abrir y Juntar. → `npx vitest run` y `npx tsc --noEmit` verdes.
- [ ] **Step 5: Commit** `feat(ui): cinta de herramientas por tarea`.

### Task 7: Interfaz: firmar

**Files:** Create `firmar/CapaFirmas.tsx`, `firmar/PanelFirmas.tsx`, `firmar/BarraPropiedades.tsx`, `firmar/DialogoDibujar.tsx`, `firmar/DialogoImportar.tsx`; Modify `App.tsx`, `inicio/herramientas.ts` (+test), `estilos.css`, `locales/*.json`.

- Modo Firmar: lateral = biblioteca (elegir la firma activa, renombrar, borrar con confirmación, botones Dibujar e Importar); el visor con `CapaFirmas` sobre cada página: lugares detectados (borde punteado y «Firmar aquí»; un clic coloca la firma activa encajada), firmas colocadas (arrastrar para mover, esquina para escalar con proporción, × para quitar, ⌫ quita la seleccionada, flechas mueven 1 pt y con ⇧ 10 pt, Esc deselecciona) y la fecha debajo si está activa. Herramienta «Colocar»: el siguiente clic en una página coloca la firma activa ahí (150 pt de ancho).
- `BarraPropiedades` (solo en Firmar): con una firma seleccionada, tamaño (ancho en mm, 10–200), «Agregar fecha» y formato; sin selección, los valores para la próxima firma (recordados en `localStorage`).
- Dibujar: lienzo con eventos de puntero (mouse o trackpad), trazo suavizado, Borrar, nombre; se guarda recortado con `cajaDibujo`.
- Importar: diálogo del sistema (PNG/JPG), vista previa, casilla «Quitar el fondo blanco», nombre.
- Guardar firmado: si el PDF tiene firmas digitales, aviso antes; sugiere `<nombre>-firmado.pdf`; mismas comprobaciones que «Guardar como» (extensión, otras pestañas con cambios); al terminar, se vacían las colocaciones y se abre la copia firmada en una pestaña (o se recarga si se guardó encima).
- Inicio: `firmaDibujada` y `timbre` pasan a estar disponibles (abren un documento y entran a Firmar con Dibujar o Importar abierto); `firmaDigital` sigue «próximamente» (marca por herramienta).
- [ ] **Step 1: Pruebas que fallan:** `herramientas.test.ts` (disponibles incluye `firmaDibujada` y `timbre`; `firmaDigital`, `aWord`, `aPdf` no). El resto es interfaz y se comprueba en la Task 8.
- [ ] **Step 2–4:** implementar; `npx vitest run`, `npx tsc --noEmit` y `cargo test --workspace` verdes.
- [ ] **Step 5: Commit** `feat(ui): firma visual con biblioteca, lugares detectados y fecha`.

### Task 8: Verificación, documentación e instalación

- [ ] Muestras desde el motor (`#[ignore] muestras_para_verificar_a_mano`): firmado en contenido, firmado incremental sobre PDF con firma, página rotada; `qpdf --check` y apertura con PDFKit (`objc2-pdf-kit` ya está en la app: prueba que abre cada muestra y cuenta páginas).
- [ ] App de desarrollo: captura de la ventana con la cinta en cada pestaña y con lugares detectados.
- [ ] Revisión final de toda la rama; correcciones con prueba que falla primero.
- [ ] `bash scripts/empaquetar.sh` OK; `docs/etapa3-verificacion.md`; README con la lista de 7 etapas; instalar en `/Applications`.
- [ ] Commits `docs: verificación de la etapa 3` y los que salgan de la revisión.
