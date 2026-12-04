# NCS PDF · Etapa 5 (escribir y editar) — Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Una pestaña **Editar** en la cinta para escribir y editar con resultado de PDF real: cuadros de texto nuevos,
editar el texto existente por bloque (doble clic), tapar con borrado de verdad de lo que queda debajo, y marcas
estándar (resaltar, subrayar, tachar, rectángulos, líneas y flechas, trazo a mano alzada, notas), con barra de
propiedades, deshacer/rehacer y «Guardar como» una copia (`<nombre>-editado.pdf`).

**Architecture:** El motor (`ncs-pdf-core`, hilo de MuPDF) gana cuatro módulos: `fuentes.rs` (las letras: base 14
de MuPDF —Helvetica, Times, Courier, sin incrustar— y Noto Sans/Serif incrustadas, recortadas a Latin-1/WinAnsi),
`maquetar.rs` (cortar en líneas y alinear, puro), `fuente_original.rs` (¿se puede escribir con la letra del PDF?:
códigos desde `/ToUnicode` o WinAnsi, anchos desde `/Widths` o `/W`) y `editar.rs` (bloques de texto de una página,
color de fondo, selección de texto y aplicar las ediciones). Al guardar, por página: (1) las tapas «de verdad» se
aplican como redacción de MuPDF (texto, imágenes con píxeles y trazos cubiertos); (2) los bloques editados se quitan
con otra redacción **solo de texto** (imágenes y trazos intactos), por franjas de cada línea; (3) un flujo de contenido
nuevo al final (el original queda entre `q`/`Q`) dibuja tapas, textos editados y cuadros nuevos; (4) las marcas se
crean con la API de anotaciones de MuPDF (con su apariencia). Un PDF con firmas digitales solo admite marcas, en un
guardado incremental. La app expone los comandos; la interfaz suma `editar/` (estado puro con historial, capa sobre
la página, barra de propiedades) y la pestaña Editar de la cinta.

**Tech Stack:** lo de las etapas 1–4. Sin dependencias nuevas de Rust ni de npm. Letras: Noto Sans y Noto Serif
(OFL-1.1, sin nombre reservado) recortadas con `pyftsubset` (fonttools, solo para generarlas; venv de pruebas) a
WinAnsi; las base 14 son las URW que ya trae MuPDF. Para verificar, nunca enlazados: `qpdf`, `pdftotext`/`pdffonts`
(poppler), PDFKit (desde las pruebas de la app), LibreOffice (muestras reales con fuentes incrustadas recortadas).

**Spec:** `docs/superpowers/specs/2026-12-01-ncs-pdf-design.md` §2.8, §2.9, §4 y §8.

## Global Constraints

- Las de las etapas 1–4: AGPL con cabecera SPDX, licencias compatibles (`cargo deny` y la revisión de npm en verde;
  `THIRD-PARTY-NOTICES.md` regenerado con `scripts/avisos-terceros.mjs`, ahora con las letras incluidas), compilar fuera
  de iCloud, textos solo en `locales/*.json` (es con «usted», sin voseo; mayúscula solo al inicio), no publicar nada,
  ninguna conexión de red nueva.
- **Siempre una copia** por defecto (`<nombre>-editado.pdf`); sobrescribir solo con el diálogo del sistema y la
  confirmación existente. Escritura atómica (`escribir_atomico`).
- **Texto y tapas en el contenido** de la página; marcas como anotaciones estándar con apariencia (`/AP`), que Acrobat
  y Vista Previa muestran y editan.
- **Borrar de verdad**: lo que se edita o se tapa no queda en el archivo (la extracción de texto del resultado no lo
  encuentra). «Solo cubrir» es una opción explícita de la tapa.
- **Firmas digitales**: el contenido no se toca (invalidaría las firmas). Solo marcas, en un guardado incremental, y
  solo si no hay certificación DocMDP P=1 o P=2. **Restricciones del autor** (permisos del PDF): sin permiso de
  modificar no se edita el contenido; sin permiso de anotar no hay marcas. Se explica en la interfaz.
- Coordenadas de **vista** (página como se ve, ya rotada, origen arriba a la izquierda) entre la interfaz y el motor;
  el motor lleva al espacio PDF con la inversa de `ctm` (como la firma visual).

## Review Focus

1. **Borrar un bloque sin tocar lo de al lado**: la redacción por franjas de línea no puede llevarse letras de otro
   bloque (interlineado justo, columnas) ni imágenes o trazos. → Task 3 (`editar_bloque_respeta_vecinos`,
   `editar_bloque_conserva_imagen_y_trazos`, `dos_columnas`).
2. **Letra original o la más parecida**: fuente recortada (Type0 Identity-H con `/ToUnicode` parcial) con todos los
   caracteres → misma letra; con uno que falta → Helvetica/Times/Courier según el nombre, y se avisa. → Task 2 y 3
   (`subconjunto_con_todos_reutiliza`, `subconjunto_sin_caracter_sustituye`, `estandar_14_reutiliza`).
3. **Páginas giradas**: el texto nuevo sale derecho como se ve. → Task 3 (`pagina_girada_90`).
4. **Tapar no filtra datos**: lo tapado no se extrae; con «solo cubrir» sí queda (y se avisa). → Task 3.
5. **Firmado**: contenido bloqueado; marcas en incremental con la firma anterior intacta (bytes prefijo). → Task 3.
6. **Después de editar se firma**: la copia editada se firma visual y digitalmente y `qpdf --check` pasa. → Task 3.

---

## Estructura de archivos

```
crates/ncs-pdf-core/fuentes/            NUEVO: NotoSans-*.ttf, NotoSerif-*.ttf (recortadas), OFL.txt, LEEME.md
crates/ncs-pdf-core/src/fuentes.rs      NUEVO: Familia, letras base 14 y Noto, medir, codificar WinAnsi
crates/ncs-pdf-core/src/maquetar.rs     NUEVO: cortar en líneas, alinear (puro)
crates/ncs-pdf-core/src/fuente_original.rs NUEVO: ToUnicode, anchos, ¿reutilizable?
crates/ncs-pdf-core/src/editar.rs       NUEVO: bloques, fondo, selección, aplicar ediciones
crates/ncs-pdf-core/src/{types,engine,error,lib,doc,estampar}.rs  tipos y comandos; permisos en DocInfo
crates/ncs-pdf-core/tests/editar.rs     NUEVO
scripts/fuentes.sh                      NUEVO: cómo se generaron las letras recortadas
app/src-tauri/src/comandos.rs, main.rs  comandos de edición
app/src/editar/estado.ts (+test)        elementos, selección, historial
app/src/editar/texto.ts (+test)         letras para la vista, WinAnsi, caja de un texto
app/src/editar/CapaEditar.tsx, BarraEditar.tsx
app/src/cinta/definicion.ts (+test), Iconos.tsx, inicio/herramientas.ts (+test), menu/definicion.ts,
app/src/pestanas/estado.ts (+test), App.tsx, api.ts, estilos.css, locales/*.json
docs/etapa5-verificacion.md, README.md, docs/ideas-1.1.md, THIRD-PARTY-NOTICES.md
```

---

### Task 1: Letras y maquetado

**Files:** Create `fuentes/*`, `src/fuentes.rs`, `src/maquetar.rs`, `scripts/fuentes.sh`.

**Interfaces (produce):**
- `pub enum Familia { Original, Helvetica, Times, Courier, NotoSans, NotoSerif }` (serde minúsculas).
- `fuentes::letra(familia, negrita, cursiva) -> Result<mupdf::Font>` (base 14 por nombre; Noto desde los bytes
  incluidos con `include_bytes!`); `fuentes::ancho(font, texto, tamano) -> f32`; `fuentes::winansi(c) -> Option<u8>`.
- `maquetar::lineas(texto, ancho_max, medir) -> Vec<Linea { palabras: Vec<String>, ancho: f32, fin_parrafo: bool }>`
  (párrafos por `\n`, corte voraz por palabras, una palabra más ancha que la caja se corta por letras).
- `maquetar::posiciones(linea, x0, ancho, alineacion, ancho_espacio) -> (x, extra_por_hueco)`.
- [ ] Step 1: pruebas que fallan: `corta_por_palabras`, `respeta_saltos`, `palabra_larga_se_corta`, `alinea_centro_y_derecha`,
  `justifica_salvo_ultima`, `winansi_espanol` (á é í ó ú ñ ü ¿ ¡ — € sí; 日 no), `noto_tiene_latin1`, `helvetica_mide_como_adobe`.
- [ ] Step 2–4: fallan → implementar → verde. Step 5: commit `feat(core): letras incluidas y maquetado de texto`.

### Task 2: Bloques de texto, letra original, fondo y selección

**Files:** Create `src/fuente_original.rs`, `src/editar.rs` (parte de lectura); Modify `types.rs`, `engine.rs`, `doc.rs`.

**Interfaces (produce):**
- `pub struct BloqueTexto { pagina, indice, rect: RectPt, lineas: Vec<LineaTexto { rect, base: f32, texto }>, texto: String,
  fuente: String, familia: Familia /* la más parecida */, negrita, cursiva, tamano, color: [u8;3], interlineado,
  alineacion: Alineacion, disponibles: Option<String>, fondo: [u8;3] }`. Texto: las líneas se unen con espacio si la
  línea llega al borde derecho del bloque (se cortó sola) y con `\n` si no.
- `Engine::bloques_texto(id, pagina) -> Vec<BloqueTexto>` (solo líneas horizontales como se ven).
- `Engine::color_fondo(id, pagina, rect) -> [u8;3]` (el color más común en el borde de afuera del rectángulo).
- `Engine::seleccion_texto(id, pagina, a: (f32,f32), b: (f32,f32)) -> Vec<[f32; 8]>` (cuadriláteros de vista).
- `fuente_original::Codificador { fn codigos(&self, texto) -> Option<Vec<u8>>, fn ancho(&self, texto, tamano) -> f32 }`
  desde el objeto de la fuente: `/ToUnicode` (bfchar/bfrange) → códigos; sin `/ToUnicode`, simple con WinAnsi.
  Anchos de `/Widths` (`/FirstChar`) o `/W` + `/DW`. Type3 y CMaps que no sean Identity-H: no reutilizable.
- `DocInfo` suma `permite_editar`, `permite_anotar` y `docmdp: Option<i32>`.
- [ ] Step 1: pruebas que fallan: `bloques_de_parrafo` (dos líneas → un bloque con `\n` o espacio según el borde),
  `estilo_dominante` (tamaño, color, negrita por nombre), `girada_da_bloques_horizontales`, `fondo_gris`,
  `seleccion_da_cuadrilateros`, `tounicode_bfrange_y_bfchar`, `anchos_w_y_widths`, `permisos_en_info`.
- [ ] Step 2–5: implementar; commit `feat(core): bloques de texto, letra original y selección`.

### Task 3: Aplicar ediciones y guardar

**Files:** Modify `editar.rs`, `estampar.rs` (ayudas comunes de contenido), `engine.rs`, `error.rs`, `types.rs`;
Create `tests/editar.rs`, helpers en `tests/common/mod.rs` (PDF con fuente recortada Type0 + ToUnicode parcial).

**Interfaces (produce):**
- `pub struct Ediciones { textos: Vec<TextoNuevo>, bloques: Vec<BloqueEditado>, tapas: Vec<Tapa>, marcas: Vec<Marca> }`;
  `TextoNuevo { pagina, rect, texto, estilo: EstiloTexto }`; `BloqueEditado { pagina, indice, rect, texto, estilo }`;
  `Tapa { pagina, rect, color, borrar: bool }`; `Marca` (serde `tipo`): `resaltado | subrayado | tachado { quads }`,
  `rectangulo { rect }`, `linea { a, b, flecha }`, `trazo { trazos }`, `nota { x, y, texto }`, todas con `pagina`,
  `color`, `grosor`, `opacidad`. `EstiloTexto { familia, negrita, cursiva, tamano, color, alineacion, interlineado }`.
- `Engine::editar(id, ediciones, destino) -> Result<ResultadoEdicion { modo: ModoFirma, sustituidas: u32, sin_letra: bool }>`.
- `EngineError::{Firmado, Restringido, BloqueCambio}`.
- [ ] Step 1: pruebas que fallan (cada salida: `qpdf --check`, y el texto extraído contiene lo nuevo y no lo viejo):
  `cuadro_nuevo_multilinea` (con á é í ó ú ñ ü ¿ ¡ —, cortado al ancho), `cuadro_noto_incrustada`,
  `editar_bloque_estandar_14_reutiliza`, `subconjunto_con_todos_reutiliza`, `subconjunto_sin_caracter_sustituye`,
  `editar_bloque_respeta_vecinos`, `editar_bloque_conserva_imagen_y_trazos`, `dos_columnas`, `pagina_girada_90`,
  `cambiar_numero_fecha_nombre`, `tapar_borra_texto_e_imagen`, `solo_cubrir_conserva`, `marcas_estandar` (tipos,
  `/AP`, `/QuadPoints`), `firmado_bloquea_contenido`, `firmado_marcas_incremental`, `docmdp_p1_sin_marcas`,
  `restringido_no_edita`, `editado_se_firma_despues` (estampar + preparar_firma sobre la copia), `bloque_cambiado_es_error`.
- [ ] Step 2–5: implementar; commit `feat(core): aplicar ediciones (texto, tapas y marcas)`.

### Task 4: App: comandos

**Files:** Modify `app/src-tauri/src/comandos.rs`, `main.rs`, `pruebas` (PDFKit abre la copia editada).
- Comandos: `bloques_texto(id, pagina)`, `color_fondo(id, pagina, rect)`, `seleccion_texto(id, pagina, a, b)`,
  `editar(id, ediciones, destino)`.
- [ ] Step 1: prueba que falla: `editado_abre_en_pdfkit` (macOS). Step 2–5; commit `feat(app): comandos de edición`.

### Task 5: Interfaz

**Files:** Create `editar/estado.ts` (+test), `editar/texto.ts` (+test), `editar/CapaEditar.tsx`, `editar/BarraEditar.tsx`;
Modify `cinta/definicion.ts` (+test), `cinta/Iconos.tsx`, `inicio/herramientas.ts` (+test), `menu/definicion.ts`
(+test), `pestanas/estado.ts` (+test), `App.tsx`, `api.ts`, `estilos.css`, `locales/*.json`.
- Cinta Editar: `agregarTexto`, `editarTexto`, `tapar` · `resaltar`, `subrayar`, `tachar` · `rectangulo`, `linea`,
  `flecha`, `lapiz`, `nota` · `deshacerEdicion`, `rehacerEdicion` · `guardarEditado` (principal).
- Capa: doble clic en un bloque lo edita en el lugar (un área de texto con la letra, el tamaño y el color del bloque,
  sobre el fondo detectado); clic con «Texto» crea un cuadro; arrastrar con tapar/rectángulo/línea/flecha/lápiz; arrastrar
  sobre el texto con resaltar/subrayar/tachar (selección del motor); clic con «Nota» pone una nota. Seleccionar, mover,
  cambiar el ancho, ⌫ quita, flechas mueven, Esc deselecciona.
- Barra de propiedades: letra (Original/Helvetica/Times/Courier/Noto Sans/Noto Serif), tamaño, color, negrita, cursiva,
  alineación; tapa: color y «Solo cubrir»; marcas: color, grosor, opacidad, flecha. Aviso discreto cuando la letra
  original no sirve.
- Firmado/restringido: herramientas de contenido deshabilitadas con la explicación; guardar avisa del modo incremental.
- [ ] Step 1: pruebas que fallan (estado, texto, cinta con ids únicos y textos es/en, inicio, menú, pestañas con cambios).
- [ ] Step 2–5: implementar; `npx vitest run`, `npx tsc --noEmit`; commit `feat(ui): pestaña Editar`.

### Task 6: Verificación, documentación e instalación

- [ ] Muestras reales: un .docx convertido con LibreOffice (fuentes recortadas), editado con la app; `pdffonts`, `qpdf`.
- [ ] Revisión final de toda la rama (revisor independiente); correcciones con prueba que falla primero.
- [ ] `node scripts/avisos-terceros.mjs`, `cargo deny check licenses`, `bash scripts/empaquetar.sh`.
- [ ] App: capturas de la ventana; `lsof -i` sin conexiones. `docs/etapa5-verificacion.md`, README, ideas; instalar
  en `/Applications` con `ditto`.

## Decisiones tomadas al planear (sin pausa: «avanza con todo»)

- **Tapar = borrar de verdad** por defecto (redacción de MuPDF: texto quitado, imágenes con los píxeles cubiertos en
  blanco, trazos que quedan cubiertos quitados) y además un rectángulo del color elegido. «Solo cubrir» deja el
  contenido debajo (se puede copiar o quitar el rectángulo con otro programa) y la interfaz lo dice.
- **Color de la tapa**: el fondo detectado alrededor (normalmente blanco).
- **PDF con firmas digitales**: no se edita el contenido; marcas sí, en guardado incremental (como la firma visual de la
  etapa 3), salvo certificación DocMDP P=1/P=2. No se ofrece «copia sin firmas» (no es trivial hacerlo bien; idea 1.1).
- **Restricciones del autor**: se respetan (sin permiso de modificar no se edita el contenido; sin permiso de anotar,
  no hay marcas). Un PDF con contraseña de apertura se edita y la copia conserva la contraseña.
- **Letras**: base 14 sin incrustar (todo lector las trae; WinAnsi cubre el español) y Noto Sans/Serif incrustadas,
  recortadas a WinAnsi (~20 KB cada una). Lo que WinAnsi no tiene sale «?» y se avisa antes.
- **Letra de respaldo de un bloque**: Helvetica, Times o Courier según el nombre de la letra original (serif, mono,
  negrita, cursiva). No se intenta Calibri/Arial con letras compatibles en métricas (idea 1.1).
- **Edición por bloque**: el bloque entero queda con un solo estilo (el dominante); una palabra en negrita dentro del
  párrafo se pierde. Si el texto nuevo ocupa más líneas, el bloque crece hacia abajo (puede pisar lo que sigue: se ve
  en la vista previa antes de guardar).
- **Vista previa** en la interfaz con letras del sistema (aproximada); el motor maqueta al guardar con las métricas reales.
