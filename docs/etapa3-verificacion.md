# Etapa 3 — Verificación (cinta de herramientas y firma visual)

Mac Apple Silicon con macOS 27.2. Versión 0.1.0 (sin cambio de número). Fecha: 2026-12-04.

## Verificación automática (`bash scripts/empaquetar.sh`)

| Punto | Resultado |
|---|---|
| Licencias de Rust (`cargo deny`) y de npm | OK. No se agregaron dependencias (avisos de terceros sin cambios) |
| Pruebas de Rust (motor y app) | 116 OK (y 5 ignoradas a propósito: rendimiento y muestras). Nuevas en esta etapa: lugares (10), estampar (13), imagen (7), unitarias del motor (geometría, etiquetas, RUT, nombres, imagen, WinAnsi), biblioteca de firmas (5), protocolo (2) y comandos (1) |
| Pruebas de interfaz (vitest) | 114 OK. Nuevas: cinta, colocar, fecha, estado de firmas, recorte, estado de pestañas, menú, herramientas del inicio y una prueba que impide voseo y tuteo en `es.json` |
| `qpdf --check` de cada PDF que escriben las pruebas de estampar | OK (qpdf 12 de Homebrew; la prueba falla si qpdf reprueba la salida) |
| `.app` y `.dmg` (7 MB) con firma ad hoc; `codesign --verify --deep --strict` | OK |

## Verificación hecha por el agente

| Punto | Resultado |
|---|---|
| Muestras (`cargo test -p ncs-pdf-core --test estampar -- --ignored muestras`, en `~/ncs-build/ncs-pdf/muestras-etapa3/`): contrato sin firmas, PDF ya firmado y PDF firmado con la página rotada 90° | Las tres pasan `qpdf --check` y se abren con PDFKit (el motor de Vista Previa). En el contrato, la firma va en el contenido y no hay anotaciones; en los firmados, dos sellos `/Stamp`; en la rotada, la firma y la fecha salen derechas |
| **PDF con una firma digital real** (CMS SHA-256 con un certificado de prueba desechable, hecho con `openssl cms`): firma visual en el lugar detectado | `pdfsig`: antes y después «Signature is Valid»; después, «Not total document signed» (es lo esperable: se agregó una actualización). Los bytes originales quedan intactos como prefijo del archivo. PDFKit lo abre con la firma visual en su lugar |
| App de desarrollo con un contrato de prueba: pestaña Inicio de la cinta | OK, con captura de la ventana |
| Pestaña Firmar: biblioteca, lugares detectados («Firmar aquí»), dos firmas colocadas en lugares detectados, barra de propiedades, fecha a la derecha | OK, con captura de la ventana. Los lugares ocupados por una firma dejan de marcarse |
| App empaquetada instalada en `/Applications` (con `ditto`) y abierta con `open -a` y un PDF | OK: firma ad hoc válida, abre en la pestaña Inicio de la cinta, con captura de la ventana. Conexiones de red (`lsof -i`): 0 |

Para entrar a Firmar y colocar firmas sin clics, hice un cambio temporal en el código (ya revertido) y dejé una firma de prueba en la biblioteca; la borré al terminar (la carpeta `NCS PDF` de Application Support no queda). La app instalada abre en Inicio.

## Falta probar a mano (necesita clics, teclado o el trackpad)

- [ ] **Cinta**: Inicio, Organizar y Firmar con clic y con ⌥⌘1, ⌥⌘O y ⌥⌘S. Cerrar y volver a abrir la app: el documento abre en la última pestaña usada. Todas las herramientas de Organizar de la etapa 2 siguen funcionando desde la cinta.
- [ ] **Dibujar** (cinta o menú Firmar → Dibujar una firma…): firmar con el trackpad y con el mouse, en negro y en azul; Borrar el dibujo; Guardar. La firma aparece en la biblioteca y queda elegida.
- [ ] **Importar imagen**: un PNG con transparencia y una foto JPG de una firma en papel. Con «Quitar el fondo blanco» la vista previa muestra el cuadriculado detrás del trazo.
- [ ] **Biblioteca**: renombrar (↩ guarda, Esc cancela) y borrar (pregunta). Los archivos están en `~/Library/Application Support/NCS PDF/firmas/`.
- [ ] **Lugares detectados** en un contrato real (laboral, arriendo, poder): se marcan en azul punteado; un clic firma ahí, a la medida. Falsos positivos o lugares que falten: anotarlos.
- [ ] **Colocar a mano**: «Colocar firma» y clic en la página. Mover arrastrando, escalar desde la esquina (mantiene la proporción), flechas (⇧ para 10 pt), ⌫ para quitar, Esc para deseleccionar.
- [ ] **Propiedades**: ancho en mm (se aplica con ↩), «Agregar la fecha», formato y posición (a la derecha o debajo).
- [ ] **Guardar firmado**: sugiere `<nombre>-firmado.pdf`; la copia se abre en otra pestaña; «Mostrar en el Finder». Abrirla en Vista Previa y en **Adobe Acrobat Reader**: la firma es parte de la página (no se puede seleccionar ni borrar como un comentario).
- [ ] **Guardar encima del original**: elegir el mismo archivo y confirmar «Reemplazar»; la pestaña se vuelve a abrir firmada.
- [ ] **PDF con firma digital real** (por ejemplo, uno firmado por otra persona con certificado): aparece el aviso; después de guardar, Adobe Reader muestra la firma anterior como válida y la firma visual como un sello agregado después.
- [ ] PDF con contraseña: la copia firmada pide la misma contraseña.
- [ ] Cerrar la pestaña o salir con firmas colocadas sin guardar: pregunta «¿Descartar los cambios?».
- [ ] Pantalla de inicio: «Firma a mano» y «Timbre o firma escaneada» abren un PDF y entran a Firmar; «Firma digital» sigue «Próximamente».
- [ ] También quedan pendientes los puntos manuales de las etapas 1 y 2.

## Decisiones tomadas durante la construcción

- **Español con «usted» en toda la app**, no solo en lo nuevo: los textos de las etapas 1 y 2 tenían voseo («Abrí», «podés»…). Los pasé todos a «usted» para que la app sea pareja, y agregué una prueba que lo vigila. Si Nico prefería mantener el voseo en lo anterior, es revertir un commit (`fix(ui): textos en español con «usted»`).
- **Una firma visual con fecha**: la fecha es texto real (Helvetica, 9 pt) y va **a la derecha** de la firma, sobre su línea, por defecto; si no cabe en la página, va debajo. Debajo solía pisar la etiqueta («Firma del trabajador»). La posición se elige en la barra de propiedades.
- **El formato y la posición de la fecha son comunes** a todas las firmas del documento; el ancho y si lleva fecha son de cada firma. Los valores para la próxima firma se recuerdan.
- **Cada fecha en un PDF ya firmado digitalmente es su propio sello**, separado del de la firma.
- **Después de guardar la copia firmada, se abre en una pestaña nueva** (en la etapa 2, la copia organizada no se abría). Es lo que uno quiere revisar después de firmar.
- **Tinta azul** además de negra al dibujar: es habitual firmar en azul en Chile.
- **Importar un JPG marca «Quitar el fondo blanco» por defecto**; un PNG, no (suele traer transparencia).
- **Lugares de firma**: una línea de guiones es lugar de firma si sigue a una etiqueta («Firma: ____») o si justo debajo hay una etiqueta, «Nombre», «RUT», un RUT o un nombre propio, en un texto que no es otro campo para llenar. «Nombre: ____» o «RUT: ____» solos no son lugares (corrección de la revisión). Una etiqueta sin línea («p.p. Empresa») da un lugar encima. Dos firmas lado a lado en la misma línea dan dos lugares.
- **PDF certificado** (DocMDP P=1 o P=2): no se firma visualmente (se invalidaría la certificación) y se explica. Con P=3 o firmas comunes, va como sello incremental.
- **La biblioteca vive en `~/Library/Application Support/NCS PDF/firmas/`** (la ruta del diseño), no en la carpeta de datos con el identificador del paquete.
- **La cinta y el modo del documento son lo mismo**: Inicio = leer, Organizar = organizar, Firmar = firmar. Una composición nueva (juntar) solo tiene Organizar. ⌥⌘O y ⌥⌘S alternan con Inicio, como el ⌥⌘O de la etapa 2.
- La barra de cabecera quedó solo con Abrir y Juntar; la página, el zoom, buscar e imprimir pasaron a la pestaña Inicio de la cinta.
- Los archivos duplicados por iCloud en `app/src/inicio/` («… 2.tsx», idénticos a los originales y sin seguimiento en git) se borraron.
- **TDD**: en las tasks 3, 6 y parte de la 7 escribí la prueba y el código en el mismo paso, sin verla fallar antes. Las correcciones de la revisión sí se hicieron con la prueba fallando primero.

## Revisión final (revisor independiente, modelo Opus)

Resultado: sin problemas críticos; 2 importantes y 7 menores. Corregidos:

1. **Campos de datos detectados como lugares de firma** («Nombre: ___», «RUT: ___», campos apilados). Prueba `campos_de_datos_no_son_lugares_de_firma`, que falló primero.
2. **Guardar encima del propio archivo perdía cambios de la misma pestaña** (las páginas reorganizadas al guardar firmado, o las firmas colocadas al guardar organizado). Ahora pregunta. Prueba en `estado.test.ts`.
3. PDF certificado: ahora no se firma y se avisa (`certificado_sin_cambios_permitidos_es_error`).
4. `/Perms /UR3` se quita al firmar en el contenido (`contenido_quita_derechos_de_reader`).
5. Imágenes de más de 50 MP se rechazan antes de decodificarlas (`imagen_gigante_se_rechaza_antes_de_decodificarla`).
6. ⇧⌘S en Firmar siempre guarda la copia firmada.
7. El ancho en mm se aplica al confirmar el campo, no a cada tecla.

Además agregué la prueba `recursos_heredados_indirectos_y_compartidos` (recursos en el árbol de páginas, compartidos por dos páginas y con un nombre ya usado).

**Menores que quedan pendientes:**
- Detectar los lugares de firma recorre todas las páginas la primera vez que un documento entra a Firmar, en el hilo del motor: en un PDF de cientos de páginas, las páginas tardan unos segundos en dibujarse esa vez.
- Al abrir la copia firmada en Firmar, los lugares detectados por texto vuelven a marcarse encima de la firma ya incrustada.
- Deshacer (⌘Z) no aplica a las firmas colocadas (anotado en `docs/ideas-1.1.md`).
- Con varias firmas en un PDF ya firmado, cada una es un sello aparte que Acrobat permite mover o borrar (es lo que pide el diseño para no invalidar las firmas digitales).

## Lo que no hace esta etapa

- Firma digital con certificado (etapa 4: se suma a la pestaña Firmar).
- Lugares de firma en escaneos sin texto (necesita OCR) o en líneas dibujadas como trazo (anotado en ideas).

## Mejoras posteriores (rama `mejoras-firma`, 2026-12-04)

Hechas a partir de los menores pendientes y de las ideas de `docs/ideas-1.1.md` (el OCR sigue pendiente).

**Qué cambió**

- **Lugares de firma sin frenar el dibujo**: el motor analiza cada página una vez (caché por documento abierto; al guardar firmado, la pestaña reabre el archivo con otro id y se vuelve a detectar). La interfaz pide primero las páginas que se ven y después el resto en tandas de 8, así los dibujos de página se intercalan. El panel muestra «Buscando en el resto del documento… (n de N páginas)». En un PDF de 300 páginas (versión optimizada): 4 páginas en ~2 ms y el documento entero en ~100 ms.
- **No se vuelve a marcar un lugar ya firmado**: una imagen de al menos 10 pt de lado (en el contenido o en una anotación) o un sello `/Stamp` o trazo `/Ink` que tape el lugar lo da por firmado. No cuentan las imágenes que cubren media hoja o más (escaneos de fondo), las reglas hechas con imagen, las viñetas ni las máscaras. Probado con la copia `-firmado.pdf` de la propia app, en el contenido y como sellos.
- **Líneas dibujadas** (trazos y rectángulos rellenos muy finos, sacados con un dispositivo de MuPDF): valen las mismas reglas que los guiones de texto. Se descartan las reglas de lado a lado (más del 60 % del ancho), las cortas (menos de 50 pt) o gruesas, las que tocan bordes verticales (tablas, recuadros), los renglones juntos (salvo la línea con «Firma:» a la izquierda) y los subrayados (texto encima a menos de 18 pt). «Nombre: ___» y «RUT: ___» siguen sin ser lugares.
- **Deshacer y rehacer en Firmar** (⌘Z, ⇧⌘Z y botones en la cinta): colocar, mover, escalar, girar, quitar, quitar todas, iniciales, la fecha de cada firma y el formato y la posición de la fecha del documento. Un arrastre o una serie de flechas es un solo paso; seleccionar no cuenta. El formato y la posición de la fecha pasan a ser del documento (se deshacen) y siguen quedando como preferencia para el próximo.
- **Girar una firma**: manija redonda arriba de la firma (⇧ de a 15°), botones ↺ ↻ de 90° y campo en grados en la barra de propiedades, y R / ⇧R. Se guarda girada en el contenido (matriz `cm`) y en los sellos (la caja de la anotación contiene la firma girada). La fecha va junto a la caja girada, sin girar.
- **Iniciales en cada hoja** (cinta → Iniciales): elegir la firma, todas las páginas o un rango («1-3, 5, 8-»), la esquina (abajo a la derecha por defecto, a ~10 mm del borde) y el ancho. Cada una queda como una firma colocada (se mueve o se quita antes de guardar); la imagen se incrusta una sola vez.

**Verificación automática**: Rust 132 pruebas OK (6 ignoradas a propósito), vitest 135 OK, `tsc --noEmit` OK. Las salidas de las pruebas de estampar pasan `qpdf --check`. Las muestras (`cargo test -p ncs-pdf-core --test estampar -- --ignored muestras_mejoras --nocapture`, en `~/ncs-build/ncs-pdf-mejoras-muestras/`) se abren con PDFKit y las firmas giradas (0, 90 y 30°) se ven iguales en el contenido y como sellos. Captura de la app de desarrollo: Firmar en un PDF de 300 páginas con lugares en líneas dibujadas, cinta nueva y una firma girada 15° con su manija (se usó un cambio temporal para colocar sin clics, ya revertido, y una firma de prueba en la biblioteca, ya borrada).

**Revisión** (revisor independiente): sin críticos; 4 importantes corregidos con prueba (deshacer el primer cambio de formato de fecha, líneas alineadas en bloques «Firma / Nombre / RUT», imágenes chicas que tapaban lugares, ⌘Z con el foco en una casilla) y algunos menores.

**Menores que quedan pendientes**

- Detectar una página la carga varias veces y recorre su contenido dos veces (texto y dibujo): se puede cargar una vez.
- Con una firma girada, R seguido de ⇧R junto al borde no vuelve exactamente al lugar (se corre para quedar dentro); escalar una firma girada mantiene fija la esquina sin girar, no la que se ve; el lugar detectado deja de marcarse según la caja sin girar.
- Rectángulos finos blancos (invisibles) cuentan como líneas; una línea con marcas en los extremos de más de 3 pt se toma por recuadro.
- La caché de lugares de la interfaz no borra los documentos cerrados (poca memoria).

**Falta probar a mano**

- [ ] Abrir un PDF de cientos de páginas y entrar a Firmar: las páginas se dibujan enseguida y el panel muestra el avance de la búsqueda.
- [ ] Contratos reales con líneas dibujadas (Word, generadores de RR. HH.): anotar falsos positivos (tablas, subrayados) y lugares que falten.
- [ ] Guardar firmado y volver a entrar a Firmar en la copia: el lugar firmado ya no se marca; los demás sí.
- [ ] ⌘Z / ⇧⌘Z y los botones Deshacer/Rehacer de la cinta después de colocar, arrastrar, escalar, girar, quitar, «Quitar todas», iniciales, marcar la fecha y cambiar formato o posición.
- [ ] Girar con la manija (con y sin ⇧), con ↺ ↻, con el campo en grados y con R / ⇧R; guardar y abrir en Vista Previa y en **Adobe Acrobat Reader**: la firma girada se ve igual. También en un PDF ya firmado digitalmente (sellos).
- [ ] Iniciales en cada hoja: todas las páginas y un rango, las cuatro esquinas, en un documento con hojas de distinto tamaño o apaisadas; mover o quitar una antes de guardar; deshacer las quita todas de una vez.
