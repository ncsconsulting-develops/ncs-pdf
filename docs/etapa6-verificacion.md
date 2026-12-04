# Etapa 6 — Verificación (conversiones)

Mac Apple Silicon con macOS 27.2. Versión 0.1.0 (sin cambio de número). Fecha: 2026-12-04.

## Verificación automática (`bash scripts/empaquetar.sh`)

| Punto | Resultado |
|---|---|
| Licencias de Rust (`cargo deny check`: licencias, advisories, bans y fuentes) y de npm | OK. Dependencias nuevas: `jpeg-encoder` 0.7.1 (codificador de JPG) y `flate2` (ya estaba en el árbol por otras; ahora directa del motor, para comprimir el ZIP del .docx). Se quitó el rasgo `docx-output` de `mupdf` (ya no se usa su escritor de Word). `jpeg-encoder` declara `(MIT OR Apache-2.0) AND IJG`: la IJG es permisiva y la FSF la lista como compatible con la GPL, así que se permite **solo para ese crate** con `[[licenses.exceptions]]` en `deny.toml`. `THIRD-PARTY-NOTICES.md` regenerado (576 de Rust, 6 de npm) y con la sección «Código del IJG» con el texto de la licencia y la frase que exige («este software se basa en parte en el trabajo del Independent JPEG Group»), que `scripts/avisos-terceros.mjs` toma de `scripts/LICENSE-IJG.txt` (copia del `LICENSE-IJG` del crate). LibreOffice (MPL-2.0) no se incluye ni se enlaza: se baja aparte y se invoca como programa |
| Pruebas de Rust (motor, firma y app) | 332 OK y 11 ignoradas a propósito (rendimiento, muestras, la PKI para revisar a mano, `archivo_externo` de edición, `descarga_real` de LibreOffice y las dos `muestras_reales` de esta etapa). En la etapa 5 eran 269 OK: unas 63 nuevas, del motor (`convertir`: Word, texto, imágenes, imágenes a PDF y las ocho orientaciones EXIF, EXIF dañado, cancelar, contraseña y restricciones; el escritor de Word propio: texto completo, imágenes, estilos, saltos de página, OOXML bien formado, apertura en LibreOffice, un escaneo de 20 hojas y las máscaras de imagen (`/ImageMask`: firmas, sellos); `docx`) y de la app (`libreoffice`: ubicar, perfil, límite de tiempo, cancelar y matar los hijos, descarga con servidor local, SHA-256, firma; `convertir`: clasificar, el estado de una a la vez, HEIC; `heic`) |
| Pruebas de interfaz (vitest) | 200 OK en 25 archivos (eran 185). Nuevas: `convertir/archivos` (tipo de archivo, plan «a PDF», nombres de destino, porcentaje), mensajes de error de conversión, cinta, inicio y menú con la pestaña Convertir |
| `.app` y `.dmg` (9,3 MB; era 9,5 MB con el escritor DOCX de MuPDF) con firma ad hoc; `codesign --verify --deep --strict` | OK |
| Instalada en `/Applications/NCS PDF.app` (`ditto`; `codesign --verify --deep --strict` OK, binario idéntico al compilado) | OK, sin abrir la interfaz |
| `cargo clippy --workspace --all-targets` | Sin avisos en los archivos de esta etapa (`convertir.rs`, `docx.rs`, `heic.rs`, `libreoffice/`, las pruebas de `convertir`). Quedan los avisos de estilo anteriores (`componer.rs`, `firma_digital.rs`, `imagen.rs`, `lugares.rs`, la firma) |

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
| PDF (3 págs., con tablas y una imagen por página) → **texto** | 583 palabras; idénticas (normalizadas a NFC) a las de `pdftotext` del original; «ñandú» y los acentos intactos |
| PDF → **PNG** y **JPG** (150 ppp) | `hoja-1.png`…`hoja-3.png` (1241 × 1754, A4) y `foto-1.jpg`…`foto-3.jpg` (JPEG baseline 1241 × 1754) |
| PDF con imágenes → **Word** → LibreOffice → PDF | Con el escritor propio (Task 7): el .docx lleva las 3 imágenes (`word/media/imagen1…3.png`) y LibreOffice lo abre y lo vuelve a PDF en 1 s: 3 páginas, `qpdf --check` OK, `pdfimages` ve las 3 imágenes. Palabras de `pdftotext`: **583 de 583, idénticas y en el mismo orden** que el original (con el escritor de MuPDF eran 579 de 583: perdía «Sección 2» y «Sección 3», el texto que seguía a cada imagen, y las imágenes) |
| **Escaneo** (prueba `word_escaneo_no_explota`: 20 hojas con una imagen de 2480 × 3508 px, A4 a 300 ppp, y un logo) → Word | .docx de 9,4 MB con 20 JPG de 1112 × 1573 px (200 ppp a su tamaño) y 20 PNG; 2,4 s; memoria máxima del proceso de prueba (`/usr/bin/time -l`) **70 MB**, contra 138 MB y un .docx de 22 MB todo en PNG a tamaño completo antes de la corrección (con un escaneo real, que comprime peor que el de la prueba, la diferencia es mayor) |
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

1. **El Word de MuPDF no servía**: LibreOffice 26.8 no lo abría («source file could not be loaded»: el ZIP declaraba
   descriptores de datos que el directorio central no tenía, `w:sz` con decimales, `<w:br/>` dentro de `<w:t>`), y
   además **perdía las imágenes y el texto que sigue a una imagen** en la misma página. Primero se reparó su salida;
   después (enmienda del plan, Task 7) se **reemplazó por un escritor propio** en `crates/ncs-pdf-core/src/docx.rs`, a
   partir del texto estructurado de MuPDF (`to_text_page` con imágenes y espacios), el mismo que usan la búsqueda y la
   edición: un párrafo por bloque de texto, corridas con letra (sin prefijo de subconjunto ni sufijo de estilo),
   tamaño, color, negrita y cursiva; cada imagen en línea con su tamaño en la página, dibujada por MuPDF directo a
   lo sumo a 200 ppp de ese tamaño (nunca se agranda; CMYK o con transparencia quedan en RGB sobre blanco), en **JPG
   calidad 85 si pasa de un megapíxel** (escaneos, fotos) y en PNG si es chica (logos, dibujos de línea); salto de página entre páginas; hoja del tamaño de la primera página (A4, carta y oficio con su
   medida exacta) y márgenes de ½ pulgada; título del PDF en `docProps/core.xml`; ZIP propio sin descriptores de datos,
   escrito directo al temporal (sin armar el archivo entero en memoria ni copiar las imágenes).
   Pruebas (fallaron antes con el escritor de MuPDF): `word_no_pierde_texto`, `word_lleva_las_imagenes`,
   `word_estilos`, `word_saltos_de_pagina`, `word_es_un_ooxml_bien_formado` (ZIP coherente y `xmllint` de cada parte),
   `word_titulo_y_texto_raro`, `word_abre_en_libreoffice` (LibreOffice lo vuelve a PDF con todas las palabras) y
   `word_escaneo_no_explota`, más seis unitarias de `docx.rs`. **No se pudo probar con Microsoft Word** (no está en esta Mac): va en la lista de abajo.
2. **Licencia IJG** de `jpeg-encoder` (arriba).

## Falta probar a mano

- [ ] **Abrir el `.docx` convertido en Microsoft Word** (y en Pages): que no diga «contenido ilegible», que se vean el
  texto, los acentos, las imágenes (con su tamaño), las negritas, cursivas y colores, y un salto de página por hoja.
  Probar un PDF de texto, uno con tablas (salen como párrafos), uno con imágenes y uno de varias columnas.
- [ ] **Acerca de → Componentes de terceros** muestra «Código del IJG».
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
- **Todo archivo se escribe de forma atómica** (un temporal `.<nombre>.ncs-pdf-<pid>.tmp` en la misma carpeta y renombrar): cancelar o fallar no deja nada a medias.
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
- **Word con un escritor propio** (Task 7) desde el texto estructurado de MuPDF, en vez del escritor DOCX de MuPDF
  (que perdía imágenes y texto): diseño aproximado (párrafos, sin tablas ni columnas), pero todo el texto y las imágenes.
- **TDD**: pruebas primero en el motor y en las correcciones de esta verificación; en la interfaz, prueba y código en
  el mismo paso en varios casos (los diálogos no tienen prueba de DOM: el proyecto no tiene ese entorno).

## Revisiones por tarea

Cada tarea (1 a 5) tuvo su revisión independiente, todas cerradas: importante en la 2 (el segmento EXIF corto
provocaba un pánico), en la 4 (la descarga no exigía https en las redirecciones; se agregó además la firma con el equipo
de TDF). Los menores diferidos están en `docs/ideas-1.1.md`.

## Lo que no hace esta etapa

- OCR, Word con diseño fiel (tablas, columnas, posiciones), convertir a Excel o PowerPoint, el PDF/A, ni conversiones por lotes de muchos
  archivos. LibreOffice solo para convertir a PDF. Anotado en `docs/ideas-1.1.md`.
- Windows y Linux (los instaladores van después de la etapa 7).
