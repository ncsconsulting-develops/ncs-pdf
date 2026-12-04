# Etapa 6 — Verificación (conversiones)

Mac Apple Silicon con macOS 27.2. Versión 0.1.0 (sin cambio de número). Fecha: 2026-12-04.

## Verificación automática (`bash scripts/empaquetar.sh`)

| Punto | Resultado |
|---|---|
| Licencias de Rust (`cargo deny check`: licencias, advisories, bans y fuentes) y de npm | OK. Dependencias nuevas: `jpeg-encoder` 0.7.1 (codificador de JPG) y `flate2` (ya estaba en el árbol por otras; ahora directa del motor). `jpeg-encoder` declara `(MIT OR Apache-2.0) AND IJG`: la IJG es permisiva y la FSF la lista como compatible con la GPL, así que se permite **solo para ese crate** con `[[licenses.exceptions]]` en `deny.toml`. `THIRD-PARTY-NOTICES.md` regenerado (576 de Rust, 6 de npm) y con la sección «Código del IJG» con el texto de la licencia y la frase que exige («este software se basa en parte en el trabajo del Independent JPEG Group»), que `scripts/avisos-terceros.mjs` toma de `scripts/LICENSE-IJG.txt` (copia del `LICENSE-IJG` del crate). LibreOffice (MPL-2.0) no se incluye ni se enlaza: se baja aparte y se invoca como programa |
| Pruebas de Rust (motor, firma y app) | 319 OK y 12 ignoradas a propósito (rendimiento, muestras, la PKI para revisar a mano, `archivo_externo` de edición, la exploración local `zz_explorar`, `descarga_real` de LibreOffice y las dos `muestras_reales` de esta etapa). En la etapa 5 eran 269 OK: unas 50 nuevas, del motor (`convertir`: Word, texto, imágenes, imágenes a PDF y las ocho orientaciones EXIF, EXIF dañado, cancelar, contraseña y restricciones; `docx`) y de la app (`libreoffice`: ubicar, perfil, límite de tiempo, cancelar y matar los hijos, descarga con servidor local, SHA-256, firma; `convertir`: clasificar, el estado de una a la vez, HEIC; `heic`) |
| Pruebas de interfaz (vitest) | 200 OK en 25 archivos (eran 185). Nuevas: `convertir/archivos` (tipo de archivo, plan «a PDF», nombres de destino, porcentaje), mensajes de error de conversión, cinta, inicio y menú con la pestaña Convertir |
| `.app` y `.dmg` (9,5 MB) con firma ad hoc; `codesign --verify --deep --strict` | OK |
| `cargo clippy --workspace --all-targets` | Sin avisos en los archivos de esta etapa (`convertir.rs`, `docx.rs`, `heic.rs`, `libreoffice/`). Quedan los avisos de estilo anteriores (`componer.rs`, `firma_digital.rs`, `imagen.rs`, `lugares.rs`, la firma) |

## Verificación hecha por el agente

### Muestras reales (en `~/ncs-build/ncs-pdf/muestras-etapa6/`)

Entradas armadas con LibreOffice 26.8.3.1 (`soffice --headless --convert-to`) desde HTML/CSV/FODP: un informe de 3
páginas (título con «ñandú», acentos, una tabla de 8 filas y una imagen por página), una carta, una planilla y una
presentación de 2 diapositivas; una foto HEIC (`sips`), un PNG y un JPG con EXIF de orientación 6 armado a mano.
Las conversiones corren con dos pruebas **ignoradas** que usan el mismo código de la app (sin abrir la interfaz):
`convertir::muestras_reales` del motor (`NCS_ENTRADA=… NCS_SALIDA=… cargo test -p ncs-pdf-core --test convertir --
--ignored muestras_reales`) y `convertir::pruebas::muestras_reales` de la app (`NCS_MUESTRAS=… NCS_SALIDA=… cargo test
-p ncs-pdf-app muestras_reales -- --ignored`).

| Muestra | Resultado |
|---|---|
| PDF (3 págs.) → **texto** | 583 palabras; idénticas (normalizadas a NFC) a las de `pdftotext` del original; «ñandú» y los acentos intactos |
| PDF → **PNG** y **JPG** (150 ppp) | `hoja-1.png`…`hoja-3.png` (1241 × 1754, A4) y `foto-1.jpg`…`foto-3.jpg` (JPEG baseline 1241 × 1754) |
| PDF → **Word** → LibreOffice → PDF (3 págs.) | Ver «Corregido» abajo: tal como lo escribe MuPDF, LibreOffice **no lo abría**. Corregido, abre y vuelve a PDF: 3 páginas, `qpdf --check` OK. Texto comparado con `pdftotext` contra el original (sin imágenes): **idéntico** |
| PDF con imágenes → Word | Se pierden las imágenes y el texto que sigue a una imagen en la misma página (en la muestra, «Sección 2» y «Sección 3»: 579 de 583 palabras). Es de MuPDF y queda anotado como límite en el README y en las ideas |
| 3 imágenes (PNG, JPG, HEIC) → **PDF** | 3 páginas, en el orden dado; `qpdf --check` OK |
| **HEIC** → PDF (con `sips`) | 1 página (300 × 200 pt), `qpdf --check` OK, 95 ms |
| **JPG con EXIF girado** (200 × 300 px, orientación 6) → PDF | Página apaisada de 225 × 150 pt: salió derecha. `qpdf --check` OK |
| **.docx** → PDF (LibreOffice de `/Applications`) | 3 páginas; texto con «ñandú», acentos y tabla; 1,1 s |
| **.xlsx** → PDF | 1 página (carta): «Mes Ventas Costos Enero 1000 600…»; 0,55 s |
| **.pptx** → PDF | 2 páginas apaisadas con los dos títulos; 0,77 s |

| Prueba de red | Resultado |
|---|---|
| `lsof -nP -i -a -p <pid>` sobre el proceso de pruebas, sus hijos y todo `soffice`, muestreado cada 50 ms durante las 7 conversiones (21 muestreos, `soffice` vivo en 16) | **0 conexiones** |

**`descarga_real`** (la prueba ignorada que baja LibreOffice de verdad; corrida por el controlador el 2026-12-04): OK en
**32,3 s**. 300 MB por https desde `downloadarchive.documentfoundation.org`, SHA-256 correcto, `codesign` con el
requisito `anchor apple generic and certificate leaf[subject.OU] = "7P5S3ZLCN7"` correcto, `TeamIdentifier` correcto, y
`ubicar` lo encontró; no quedó ningún volumen montado.

### Corregido durante la verificación (con la prueba primero)

1. **El `.docx` de MuPDF no abre en LibreOffice 26.8** («source file could not be loaded»). Ni siquiera en un PDF
   simple. Causa: el ZIP trae en cada cabecera local el bit 3 (descriptor de datos, con tamaños en cero) mientras el
   directorio central dice que no lo hay; los lectores estrictos lo rechazan (reempaquetar el mismo contenido lo
   arreglaba). Además el XML no sigue el esquema: `w:sz` con decimales (`w:val="48.000000"`; son enteros), `<w:br/>`
   escrito **dentro** de `<w:t>`, y las imágenes como `word/media/imagenN.flate` (o `.raw`) con muestras en bruto, con
   un `<w:drawing>` sin tamaño; Word suele responder a esto con «contenido ilegible». Nuevo `crates/ncs-pdf-core/src/docx.rs`
   (sin dependencias nuevas aparte de `flate2`, que ya estaba en el árbol): después de escribir, se rehace el ZIP desde el
   directorio central, se redondean los tamaños, se parten los `<w:t>` en los saltos y se quitan las imágenes en bruto
   con su dibujo y su relación. Pruebas (fallaron antes): `word_es_un_ooxml_bien_formado` y
   `word_no_lleva_imagenes_en_bruto_ni_dibujos_rotos`, y dos unitarias de `docx.rs`.
   **No se pudo probar con Microsoft Word** (no está en esta Mac): va en la lista de abajo.
2. **Licencia IJG** de `jpeg-encoder` (arriba).

## Falta probar a mano

- [ ] **Abrir el `.docx` convertido en Microsoft Word** (y en Pages): que no diga «contenido ilegible», que se vean el
  texto, las tablas y los acentos; sin imágenes (lo anotado arriba). Probar un PDF de texto, uno con tablas y uno de
  varias columnas.
- [ ] **Convertir sus propios documentos**: PDF → Word, texto e imágenes (PNG y JPG a 300 ppp, un rango como `1-2`);
  fotos del iPhone (HEIC), capturas y escaneos → un PDF; un `.docx`, `.xlsx` y `.pptx` suyos → PDF.
- [ ] **La descarga de LibreOffice en un Mac sin LibreOffice** (o renombrando `/Applications/LibreOffice.app` y la
  carpeta `~/Library/Application Support/NCS PDF/libreoffice`): el diálogo de oferta, «Ahora no», el avance en MB, el
  paso «Instalando LibreOffice…», cancelar a mitad, y que después convierta sin volver a preguntar.
- [ ] Lista de la interfaz de la etapa (la pestaña Convertir, ⌥⌘C): guardar con el diálogo del sistema y «Mostrar en el
  Finder»; PDF sin texto (escaneo) → «no tiene texto que se pueda copiar»; PDF que prohíbe copiar → aviso del autor;
  rango inválido con el botón apagado; «Ya existen N archivos…»; cancelar una conversión larga (sin restos);
  la pantalla de inicio con la ventana vacía; arrastrar un PDF, dos PNG o un `.docx` sobre la ventana; el menú
  Archivo → Convertir; el cambio a inglés.
- [ ] Un **PDF con contraseña de apertura** (pide la contraseña antes) y uno **solo con contraseña de propietario**
  (imágenes sí; Word y texto no).
- [ ] Una **foto grande de iPhone (12 MP+)** en HEIC y un JPG de cámara con la orientación en los distintos sentidos.
- [ ] También quedan pendientes los puntos manuales de las etapas 1 a 5.

## Decisiones tomadas durante la construcción

- **Conversión fuera del hilo del motor**: el contexto de MuPDF es por hilo, así que cada conversión abre su propia
  copia del PDF desde los bytes (`Fuente`) y no toca el documento abierto; una conversión a la vez; cancelar con una
  bandera revisada página a página.
- **Todo archivo se escribe de forma atómica** (`.<nombre>.ncs-tmp` y renombrar): cancelar o fallar no deja nada a medias.
- **Imágenes a PDF con páginas armadas a mano** (`Image::from_bytes` + `add_image`), no con `convert_to_pdf` de MuPDF
  0.8, cuyo resultado se libera mal (cierre aleatorio al soltarlo). JPG se incrusta tal cual (derecho según su EXIF);
  PNG y TIFF se decodifican. Las HEIC pasan antes a JPG con `sips` en una carpeta temporal que se borra siempre.
- **Documentos de oficina con LibreOffice** en modo sin ventana, con un perfil propio en la carpeta de datos de la app y
  un tiempo máximo; cancelar lo mata con sus hijos. Si hay uno en `/Applications` se usa ese; si no, se ofrece bajar.
- **La descarga**: solo por https (también en las redirecciones), con la versión y el SHA-256 fijos en el código,
  verificación de la firma de The Document Foundation (`codesign -R` con el equipo `7P5S3ZLCN7`), instalación en la
  carpeta de datos de la app y nada de red hasta que el usuario pulse «Bajar LibreOffice».
- **JPG** (`jpeg-encoder`, calidad 90) y **PNG** (MuPDF) para las páginas; PPP acotado a 36–600 y píxeles máximos.
- **Interfaz**: una tarjeta de progreso no modal abajo a la derecha, con «Cancelar»; no se pisa nada sin preguntar.
- **El Word de MuPDF se repara** (corrección de esta verificación) y **sin imágenes**.
- **TDD**: pruebas primero en el motor y en las correcciones de esta verificación; en la interfaz, prueba y código en
  el mismo paso en varios casos (los diálogos no tienen prueba de DOM: el proyecto no tiene ese entorno).

## Revisiones por tarea

Cada tarea (1 a 5) tuvo su revisión independiente, todas cerradas: importante en la 2 (el segmento EXIF corto
provocaba un pánico), en la 4 (la descarga no exigía https en las redirecciones; se agregó además la firma con el equipo
de TDF). Los menores diferidos están en `docs/ideas-1.1.md`.

## Lo que no hace esta etapa

- OCR, Word con imágenes y diseño fiel, convertir a Excel o PowerPoint, el PDF/A, ni conversiones por lotes de muchos
  archivos. LibreOffice solo para convertir a PDF. Anotado en `docs/ideas-1.1.md`.
- Windows y Linux (los instaladores van después de la etapa 7).
