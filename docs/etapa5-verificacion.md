# Etapa 5 — Verificación (escribir y editar)

Mac Apple Silicon con macOS 27.2. Versión 0.1.0 (sin cambio de número). Fecha: 2026-12-04.

## Verificación automática (`bash scripts/empaquetar.sh`)

| Punto | Resultado |
|---|---|
| Licencias de Rust (`cargo deny check licenses`) y de npm | OK. Sin dependencias nuevas en esta etapa (ni de Rust ni de npm). Lo nuevo son datos: Noto Sans y Noto Serif (8 archivos, 176 KB, recortados a WinAnsi), bajo la SIL Open Font License 1.1. `THIRD-PARTY-NOTICES.md` regenerado (575 de Rust, 6 de npm) y ahora con una sección «Letras incluidas» con el texto completo de la OFL (`scripts/avisos-terceros.mjs` la arma desde `crates/ncs-pdf-core/fuentes/OFL.txt`) |
| `cargo deny check advisories` | OK |
| Pruebas de Rust (motor, firma y app) | 269 OK (y 8 ignoradas a propósito: rendimiento, muestras, la PKI para revisar a mano y `archivo_externo` de edición). En la etapa 4 eran 185: 84 nuevas, sobre todo `editar` (35: cuadros, bloques, tapas que borran texto, imágenes, trazos, anotaciones, campos, miniaturas y estructura; texto alternativo de PDF etiquetados; firmas y restricciones; cifrado; caja con origen y recorte), `editar_lectura` (bloques, letra original, selección, color de fondo), maquetado y letras incluidas |
| Pruebas de interfaz (vitest) | 185 OK (eran 122). Nuevas: estado de Editar (deshacer, grupos, tapas, marcas, permisos, lo que se guarda), texto y letras, cinta, menú e inicio |
| `.app` y `.dmg` (8,7 MB) con firma ad hoc; `codesign --verify --deep --strict` | OK |
| `cargo clippy --workspace --all-targets` | Sin avisos en los archivos de esta etapa (`editar/`, `fuente_original.rs`). Corregidos también dos de la etapa 4 (`Red` sin usar en una prueba y `as_slice` obsoleto en `ltv.rs`). Quedan avisos de estilo anteriores (en `componer.rs`, `firma_digital.rs`, `imagen.rs`, `lugares.rs`) |

## Verificación hecha por el agente

### Muestra real: un .docx convertido con LibreOffice

Armé un documento (`~/ncs-build/ncs-pdf/muestras-etapa5/muestra.fodt` → `.docx` → PDF etiquetado con
`soffice --headless --convert-to pdf`, LibreOffice 26.8) con un título, un párrafo con letra grande, letra chica,
**dos superíndices** y una palabra en negrita, un número de cuenta para tapar, un vínculo, una sección a **dos columnas**,
una **tabla**, una **imagen** y una línea de firma. `pdffonts`: siete letras **TrueType recortadas** (`BAAAAA+…`)
incrustadas, con `ToUnicode`.

La prueba `archivo_externo` (ignorada; `NCS_ENTRADA=… NCS_SALIDA=… cargo test -p ncs-pdf-core --test editar --
--ignored archivo_externo --nocapture`) lo edita como la app: reescribe el párrafo de tamaños mezclados, agrega tres
cuadros (Helvetica, Noto Sans y Noto Serif) con «á é í ó ú ñ ü ¿ ¡ —», tapa el número de cuenta y la mitad de la
imagen, y agrega resaltado, subrayado, tachado, rectángulo, flecha, trazo y nota. Además escribe la misma tapa con
«Solo cubrir».

| Comprobación | Resultado |
|---|---|
| `qpdf --check` de las dos copias | OK |
| `pdffonts` de la copia editada | Las siete originales siguen; se agregan Times-Roman y Helvetica (base 14, sin incrustar) y NotoSans/NotoSerif-Regular incrustadas (una vez cada una). El párrafo reescrito salió con Times (la letra original recortada no tenía todos los caracteres: `sustituidas: 1`, y la app lo avisa antes) |
| `pdftotext` de la copia editada | Está el párrafo nuevo y los tres cuadros con todos los acentos y signos; **no** están el párrafo viejo ni «0042-7781-9930» |
| `pdftotext` de «Solo cubrir» | El número sigue en el archivo (lo esperado: así lo dice la interfaz) |
| Páginas dibujadas (`pdftoppm`, mirando las imágenes) | Del párrafo de tamaños mezclados no queda nada: ni restos de «letra grande» ni de los superíndices, y el título de arriba y el párrafo de abajo están intactos (revisado también ampliado a 250 ppp). La imagen tapada queda en blanco solo en la parte cubierta. Columnas, tabla, vínculo y marcas en su lugar |
| Vínculo | La anotación `/Link` sigue (y no queda ninguna `/Redact`) |
| Tamaño | 62 KB → 111 KB (Noto Sans y Serif incrustadas y la imagen tapada rehecha). Antes de la corrección de abajo, 189 KB |

**PDF etiquetados (`/ActualText` y `/Alt`)** — riesgo anotado al planear, revisado con variantes de la muestra
(`muestra-alt.pdf`: `/ActualText` en el contenido y en la estructura, `/Alt` en la figura; `muestra-actualtext-igual.pdf`:
`/ActualText` de la estructura igual al texto). Antes de corregirlo:

- `/ActualText` en el **árbol de estructura** de un texto que se tapa: si no coincide con el texto de la página, MuPDF
  lo quita entero. Si coincide, MuPDF lo recorta, **pero por un error suyo** escribe la versión recortada en `/Alt` y
  deja el `/ActualText` original, con el número tapado (`pdf-op-filter.c`, `update_mcid`).
- `/ActualText` **escrito en el contenido de la página** (`/Span <</MCID 13 /ActualText (…)>> BDC`) o en
  `/Properties`: MuPDF no lo toca. El texto se borraba, pero el `/ActualText` quedaba y `pdftotext` lo mostraba.
- `/Alt` de una **figura tapada por completo**: quedaba (la imagen sí queda en blanco).

**Corregido** (`editar/etiquetas.rs`): en cada página con una tapa que borra o un párrafo editado, después de la
redacción se quitan `/ActualText`, `/Alt` y `/E` de **toda la página**: de los diccionarios de propiedades del
contenido (`BDC`/`DP`, con un lector del contenido que respeta cadenas, comentarios e imágenes en línea; el contenido
limpio va en un flujo nuevo), de `/Properties` y de los elementos de estructura con contenido en ella (por
`/StructParents` y por el `/StructParent` de sus anotaciones) y sus ancestros. Saber qué parte del contenido marcado
cae bajo la tapa pediría seguir cada carácter; por eso se quita de toda la página: **se pierde el texto alternativo de
esa página** (accesibilidad) a cambio de no filtrar lo borrado. Las otras páginas conservan el suyo, salvo lo que
compartan con la tocada: un diccionario de `/Properties` en recursos compartidos o un elemento de estructura ancestro
(una sección o una tabla que sigue en otra página) también lo pierde. Si el contenido de la página no se puede leer y
contiene algo que podría ser texto alternativo, **la edición falla** con «el PDF está dañado: no se pudo leer el
contenido…» en vez de guardar una copia que quizá lo repita (falla cerrado). Pruebas:
`tapar_borra_texto_alternativo_de_pdf_etiquetado`, `tapar_parte_borra_texto_alternativo_de_pdf_etiquetado` (el caso
del error de MuPDF) y `editar_bloque_borra_texto_alternativo_de_pdf_etiquetado`, con un PDF etiquetado de dos páginas:
el número y los textos alternativos de la página tocada no están ni en `pdftotext` ni en los bytes descomprimidos, y
los de la otra página siguen. Con las variantes de LibreOffice: `qpdf --check` OK; en la copia editada, 0 apariciones de
«0042», `/ActualText` y `/Alt` (descomprimida) y `pdftotext` sin el número. Queda fuera: texto alternativo dentro de
un XObject de formulario de la página y diccionarios anidados dentro de un diccionario de propiedades (raros;
anotados en las ideas).

### App empaquetada

Abrí la `.app` recién compilada con la muestra (`open -a`) y la manejé con el menú (System Events) y eventos de ratón
sintéticos: pestaña Editar, Tapar sobre el número de cuenta, Resaltar, Rectángulo, Flecha, un cuadro de texto con
acentos (pegado: el teclado sintético no escribe acentos), clic con «Editar texto» en el párrafo de tamaños mezclados
y texto nuevo pegado, y «Guardar editado…» con el diálogo del sistema (nombre propuesto
`contrato-prueba-editado.pdf`, en la misma carpeta).

| Punto | Resultado |
|---|---|
| Cinta de Editar, barra de propiedades («Próxima marca», «Texto seleccionado»), contornos de los párrafos al editar texto | OK, capturas abajo |
| Aviso de letra al reescribir el párrafo | «La letra original no tiene «ñ»: el párrafo se escribirá con Times.» |
| Copia guardada | Se abre en otra pestaña con «Copia editada guardada en … 1 párrafo(s) se escribieron con una letra parecida…» y «Mostrar en el Finder». `qpdf --check` OK; `pdftotext`: el número tapado no está, el párrafo y el cuadro nuevos sí, con todos los acentos |
| Vista previa contra lo guardado | Comparé las coordenadas del cuadro, el rectángulo y la flecha en la captura y en la página dibujada de la copia: coinciden al punto |
| **Conexiones de red (`lsof -i -a -p <pid>`)** | **0**, con la app abierta, después de editar y guardar, y otra vez con la app instalada |
| App instalada en `/Applications` (con `ditto`), `codesign --verify --deep --strict` | OK; abre la copia editada (captura `captura-instalada.png`) |

Capturas (en `~/ncs-build/ncs-pdf/muestras-etapa5/`): `captura-editar-1.png` (cinta de Editar),
`captura-editar-3.png` (tapa, resaltado, rectángulo y flecha), `captura-editar-6.png` (cuadro con acentos),
`captura-editar-7.png` y `captura-editar-8.png` (párrafo abierto y reescrito, con el aviso de letra),
`captura-dialogo-guardar.png`, `captura-despues-de-guardar.png`, `captura-instalada.png`. Páginas dibujadas de las
copias: `salida/editado-1.png`, `salida/cubrir-1.png`, `app-guardado-1.png`. Esta vez no hizo falta tocar el código
para las capturas.

Los arrastres sintéticos no son fieles (un rectángulo salió más chico que el arrastre y el primer «Deshacer» solo
activó la ventana): sirven para ver la interfaz, no para juzgar el arrastre. Eso va en la lista de abajo.

### Corregido durante la verificación (con la prueba primero)

1. **La copia editada se guardaba sin comprimir** lo nuevo (letras incluidas, contenido rehecho de la página, imagen
   tapada): la muestra pasaba de 62 KB a 189 KB. Ahora se escribe comprimido (111 KB). Prueba
   `copia_editada_comprimida` (falló antes: la tabla `glyf` de la Noto se veía en el archivo).
2. **Lo tapado o editado seguía en el texto alternativo de PDF etiquetados** (ver arriba). Las pruebas de la tapa
   fallaron antes de la corrección («0042» y «SECRETO-…» en el texto extraído); la del párrafo editado ya pasaba
   (MuPDF quitaba ese `/Alt`) y queda como resguardo.
3. **Revisión de la corrección 2**: el lector del contenido fallaba abierto (si no entendía algo, dejaba la página
   como estaba, con su `/ActualText`) y leía un nombre `/ID` (p. ej. un estado gráfico `/ID gs`) como el comienzo de
   una imagen en línea. Ahora distingue «nada que quitar» de «no se pudo leer» y en ese caso falla cerrado; los
   nombres se leen enteros y con escapes `#xx`. El árbol de números de la estructura se recorría sin recordar los
   nodos vistos: un `/Kids [yo yo]` hacía unos 2^32 recorridos; ahora cada nodo se visita una vez y se usan los
   `/Limits`. Pruebas (fallaron antes): `tapar_con_recurso_llamado_id`, `arbol_de_estructura_circular` (antes no
   terminaba), y unitarias de `etiquetas.rs` (cadena sin cerrar, `{` como valor, imagen en línea sin `EI`, `/ID`,
   claves con `#`). `copia_editada_comprimida` ahora mira el `/Filter` de los flujos de contenido.

## Falta probar a mano

- [ ] **Arrastrar marcas, tapas y cuadros** con el ratón y el trackpad (mover, cambiar el ancho de un cuadro, las
  esquinas de un rectángulo, los extremos de una flecha): que sigan al puntero y queden donde se soltaron.
- [ ] **⌘Z y ⇧⌘Z mientras se escribe** en un cuadro o en un párrafo (deshacer letras dentro del texto) y fuera del
  texto (deshacer pasos: agregar, mover, tapar).
- [ ] **Foco después de hacer clic en una marca** (WebKit): las flechas del teclado deberían moverla y Supr quitarla sin
  tener que hacer clic antes en la página.
- [ ] **Doble clic en un párrafo** sin herramienta elegida: se abre para editar.
- [ ] **Vista previa contra lo guardado** con varios documentos: alineación justificada y centrada, párrafo que crece
  y pisa lo que sigue, espacios al principio, letras Noto, tamaños chicos. La vista previa usa letras del sistema y
  puede diferir un poco; lo guardado usa las métricas reales.
- [ ] La copia editada en **Adobe Acrobat Reader y Vista Previa**: texto nuevo con acentos, marcas visibles y
  editables (mover, cambiar el color, abrir la nota), y que copiar o buscar no encuentre lo tapado.
- [ ] Un PDF **hecho con Word** (no con LibreOffice), con letras Calibri/Arial recortadas y etiquetado: editar un
  párrafo, tapar; revisar con `pdftotext` y buscar `/ActualText` en el resultado.
- [ ] **PDF firmado digitalmente**: solo marcas, guardado incremental; en Acrobat las firmas siguen válidas.
- [ ] **PDF con restricciones** (sin permiso de modificar o de anotar) y **con contraseña de apertura** (la copia la
  conserva).
- [ ] **«Solo cubrir»**: el aviso antes de guardar, y que no quede marcado para la próxima tapa al reabrir la app.
- [ ] Una **tapa un poco más grande que el texto**: MuPDF quita cualquier carácter que la toque aunque sea en parte (en
  la muestra se fue el punto que seguía al número). Ver si molesta en la práctica.
- [ ] También quedan pendientes los puntos manuales de las etapas 1 a 4.

## Decisiones tomadas durante la construcción

- **Tapar = borrar de verdad** con la redacción de MuPDF (texto quitado, píxeles de imágenes en blanco, trazos
  cubiertos por completo quitados) y un rectángulo del color del fondo detectado. Además se quitan del archivo las
  anotaciones y los campos de formulario bajo la tapa (un campo con varios widgets pierde solo el tapado; su valor
  queda), las respuestas a esas anotaciones, sus referencias en el árbol de estructura y las miniaturas (`/Thumb`) de
  la página. Los trazos cubiertos solo en parte se conservan (la interfaz lo dice).
- **«Solo cubrir»** es una opción por tapa, no se recuerda entre sesiones y se confirma al guardar (revisión final: el
  diseño pone la fuga de datos como antiobjetivo).
- **Editar un párrafo** quita su texto con franjas de redacción solo de texto (por línea, con el alto del tamaño
  dominante) y lo escribe de nuevo con un solo estilo, el dominante. Si la letra original (recortada) no tiene todos
  los caracteres, se usa Helvetica, Times o Courier según su nombre, con aviso antes de guardar. Se conservan los
  vínculos y anotaciones del párrafo; se quitan la miniatura y `/PieceInfo` de la página.
- **Letras nuevas**: base 14 sin incrustar y Noto Sans/Serif incrustadas, recortadas a WinAnsi; cada letra se incluye
  una sola vez por archivo. Lo que WinAnsi no tiene sale «?» y se avisa antes.
- **PDF firmado**: el contenido no se toca; las marcas van en un guardado incremental, salvo certificación DocMDP P=1
  o P=2 (también una certificación sin referencia explícita cuenta como certificado). **Restricciones del autor**
  respetadas; un PDF con contraseña de apertura se edita y la copia conserva la protección.
- **Coordenadas de vista** entre la interfaz y el motor, llevadas al espacio PDF con la inversa de la matriz de la
  página (probado con `/MediaBox` con origen distinto de cero y `/CropBox`).
- **Marcas** como anotaciones estándar con apariencia (`/AP`): resaltado, subrayado, tachado, rectángulo, línea o
  flecha, trazo y nota.
- **Interfaz**: vista previa con letras del sistema (la primera línea base a 0,8 × tamaño, igual que el motor); las
  tapas se dibujan en el orden en que se guardan; arrastrar marcas con el puntero; Intro y Esc respetan los botones
  con foco.
- **Copia comprimida** (corrección de esta verificación).
- **PDF etiquetados**: en una página tapada o con un párrafo editado se quita todo su texto alternativo (`/ActualText`,
  `/Alt`, `/E`) del contenido, de `/Properties` y de la estructura (corrección de esta verificación; se pierde
  accesibilidad en esa página y en lo que otras compartan con ella); si el contenido no se puede leer, la edición
  falla.
- **TDD**: en el motor las pruebas se escribieron primero y fallaron; en la interfaz, prueba y código en el mismo paso
  en varios casos.

## Revisión final (revisor independiente)

Hecha antes de esta verificación sobre toda la rama (7cba27a..2ae12ab): 4 importantes (miniatura y `/PieceInfo` después
de editar un bloque; referencias `/IRT` y `/OBJR` colgando de anotaciones quitadas; orden de las tapas en la vista
previa; «Solo cubrir» recordado sin aviso al guardar), arreglos antes de unir (respuestas `/IRT`, comprobación de fugas
con el archivo descomprimido) y menores (anotación nula en `/Annots`, prueba con `/MediaBox`/`/CropBox`, entre otros).
Corregidos los 13 en 851605c; la nueva revisión salió limpia.

**Menores que quedan pendientes** (también en `docs/ideas-1.1.md`):
- Texto alternativo dentro de un XObject de formulario de una página tapada (lo de la página y la estructura ya se quita).
- Espacios al principio de un párrafo que además desborda: la vista previa y el motor pueden cortar distinto.
- Anotaciones vaciadas sin `/Rect` siguen referidas desde el árbol de estructura (`/OBJR`).
- Respuestas (`/IRT`) en otras páginas a una anotación tapada conservan su propio texto.
- ⌘Z dentro del texto depende de `execCommand` de WebKit; la caché de párrafos de un documento no se limpia al cerrarlo.
- Seleccionar para resaltar desde más de 36 pt del texto no selecciona nada.
- **Tablas**: MuPDF lee una fila entera (y a veces el párrafo siguiente) como un solo bloque: en la muestra, «Soporte
  1 mes $ 120.000 Imagen de prueba:». Editarlo junta las celdas en un párrafo.

**Otra observación (etapa 3)**: en la muestra no se detectó el lugar de firma de «Firma del cliente: ____ Fecha: ____»
(guiones bajos de texto con dos etiquetas en la misma línea). Anotado en las ideas.

## Lo que no hace esta etapa

- Copia sin firmas para editar el contenido de un PDF firmado, letras compatibles en métricas (Carlito, Liberation),
  letras con todo Unicode, párrafos con estilos mezclados, mover lo que sigue cuando un párrafo crece. Anotado en
  `docs/ideas-1.1.md`.
