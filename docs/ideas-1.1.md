# Ideas para después de la 1.0

Las ideas que surgen mientras se construye una etapa van aquí, no a la etapa en curso (regla del diseño, §8).
Se revisan al cerrar cada etapa; Nico decide si alguna sube.

**Revisión de cierre de la etapa 7 (2026-12-04, última de la v1).** Ninguna idea pendiente subió a la etapa 7 (lista
cerrada): las de abajo marcadas «Pendiente» quedan para que Nico decida cuáles van a la 1.1. Las ideas que salieron de
la etapa 7 están al final. Hechas en la etapa 7 a partir de revisiones (no estaban en esta lista): avisos al firmar un
documento restringido y al juntar uno protegido (spec §7), caché de páginas de 128 MB, «Buscando actualizaciones…» al
pedir una búsqueda mientras ya hay una.

| Fecha | Idea | Decisión |
|---|---|---|
| 2026-12-04 | Detectar lugares de firma también en líneas dibujadas (trazos vectoriales), no solo en guiones de texto. | Hecho (mejoras etapa 3) |
| 2026-12-04 | Deshacer y rehacer (⌘Z) en el modo Firmar. | Hecho (mejoras etapa 3) |
| 2026-12-04 | Rotar una firma colocada. | Hecho (mejoras etapa 3) |
| 2026-12-04 | Firmar todas las páginas de una vez («iniciales en cada hoja»). | Hecho (mejoras etapa 3) |
| 2026-12-04 | Lugares de firma en escaneos sin texto (necesita OCR, fuera de la v1). | Pendiente |
| 2026-12-04 | Detectar los lugares de firma sin frenar el dibujo de las páginas en PDF largos (menor de la revisión de la etapa 3). | Hecho (mejoras etapa 3) |
| 2026-12-04 | No volver a marcar un lugar que ya tiene una firma incrustada (menor de la revisión de la etapa 3). | Hecho (mejoras etapa 3) |
| 2026-12-04 | Firma de certificación (DocMDP, «certificar el documento») además de la firma de aprobación. | Pendiente |
| 2026-12-04 | Motivo y lugar de la firma (`/Reason`, `/Location`) en el diálogo de firma digital. | Pendiente |
| 2026-12-04 | PAdES B-LTA: sello de tiempo del documento después del `/DSS`, y renovarlo antes de que venza. | Pendiente |
| 2026-12-04 | Lista de TSA conocidas (gratuitas y de proveedores chilenos) para elegir en vez de escribir la URL. | Pendiente |
| 2026-12-04 | Análisis fino de los cambios posteriores a una firma (qué objetos cambiaron, como pyHanko) en vez de contar revisiones. | Pendiente |
| 2026-12-04 | Verificar la revocación al validar (con permiso del usuario para usar la red). | Pendiente |
| 2026-12-04 | Firma digital visible con una firma colocada girada: hoy la apariencia de la firma digital se dibuja derecha (se ignora el giro). | Pendiente |
| 2026-12-04 | Tapar y editar en PDF etiquetados: quitar también el `/ActualText`/`/Alt`/`/E` del contenido, de `/Properties` y de la estructura (MuPDF solo corregía la estructura, con un error). | Hecho (etapa 5): se quita de toda la página tocada (se pierde su texto alternativo) |
| 2026-12-04 | Quitar el texto alternativo solo de lo que cae bajo la tapa (hoy, de toda la página tocada) y también dentro de los XObject de formulario. | Pendiente |
| 2026-12-04 | Editar un PDF con firmas digitales haciendo una «copia sin firmas» (hoy solo se le agregan marcas). | Pendiente |
| 2026-12-04 | Letras compatibles en métricas (Carlito por Calibri, Liberation por Arial/Times New Roman) cuando la letra original de un párrafo no sirve, en vez de Helvetica/Times/Courier. | Pendiente |
| 2026-12-04 | Letras con todo Unicode (Identity-H) para escribir lo que WinAnsi no tiene (hoy sale «?», con aviso previo). | Pendiente |
| 2026-12-04 | Editar un párrafo conservando estilos mezclados (una palabra en negrita, un superíndice); hoy queda con el estilo dominante. | Pendiente |
| 2026-12-04 | Separar en bloques las celdas de una tabla y lo que sigue debajo: hoy una fila (y a veces el párrafo siguiente) se lee como un solo párrafo, y editarla junta las celdas. | Pendiente |
| 2026-12-04 | Cuando un párrafo editado crece, mover lo que sigue (o al menos avisar que lo pisa); hoy se ve solo en la vista previa. | Pendiente |
| 2026-12-04 | Tapar: recortar los trazos cubiertos en parte (hoy se conservan enteros; los cubiertos por completo sí se borran). | Pendiente |
| 2026-12-04 | Resaltar/subrayar arrastrando desde un margen lejano (más de 36 pt del texto): hoy no selecciona nada. | Pendiente |
| 2026-12-04 | ⌘Z mientras se escribe en un cuadro o párrafo: hoy depende de `execCommand` de WebKit y puede no deshacer letra por letra. | Pendiente |
| 2026-12-04 | Tapar una anotación con respuestas en otras páginas: las respuestas conservan su propio texto (la principal sí se vacía). | Pendiente |
| 2026-12-04 | Lugar de firma en «Firma del cliente: ____ Fecha: ____» (guiones bajos de texto con dos etiquetas en la misma línea, como lo escribe LibreOffice): hoy no se detecta. | Pendiente |
| 2026-12-04 | Quitar el texto alternativo también de diccionarios anidados dentro de un diccionario de propiedades del contenido (`<< /MCID 1 /X << /ActualText (…) >> >> BDC`); hoy se copian tal cual. | Pendiente |
| 2026-12-04 | No quitar el texto alternativo de otras páginas: hoy se quita de `/Properties` compartidos y de los elementos de estructura ancestros (sección, tabla) de la página tocada, que pueden abarcar otras páginas (pérdida de accesibilidad allí). | Pendiente |
| 2026-12-04 | PDF a Word: MuPDF no exporta las imágenes (escribe muestras en bruto que ningún lector abre; NCS PDF las quita) y pierde el texto que sigue a una imagen en la misma página. Probar otra ruta (p. ej. LibreOffice `--infilter=writer_pdf_import`, con la descarga bajo demanda) o escribir el .docx con nuestro propio generador. | Hecho (etapa 6, Task 7: escritor de Word propio desde el texto estructurado de MuPDF; lleva todo el texto y las imágenes) |
| 2026-12-04 | PDF a Word: el diseño es aproximado (una tabla sale como párrafos sueltos, sin columnas ni posiciones exactas). Avisarlo en el diálogo antes de convertir. | Pendiente |
| 2026-12-04 | PDF a Word: una palabra cortada al final de la línea se une si la línea termina en `-` y la siguiente empieza en minúscula, así que un guion de verdad se pierde («franco-⏎chileno» → «francochileno»); si la siguiente empieza con otra cosa queda el guion y un espacio («2020-⏎2021» → «2020- 2021»). Distinguir con el diccionario o con el guion blando (`U+00AD`) del PDF. | Pendiente |
| 2026-12-04 | PDF a Word: una imagen con transparencia se aplana sobre blanco (sin alfa) y, si es grande (más de un megapíxel a 200 ppp), se guarda en JPG; sobre un fondo de color en Word se ve el recuadro blanco. Guardarla en PNG con alfa cuando la tenga. | Pendiente |
| 2026-12-04 | PDF a Word: una imagen girada o inclinada va derecha, con el tamaño del rectángulo que la contiene (la caja de MuPDF), así que se ve deformada. Usar la matriz del bloque (`ctm`) para dibujarla girada o rotar el dibujo en Word. | Pendiente |
| 2026-12-04 | PDF a Word: las imágenes en Lab, `Separation` o `DeviceN` se pasan a RGB al dibujarlas (colores aproximados; una tinta plana deja de serlo); las máscaras de esténcil (`/ImageMask`: firmas, sellos) salen en negro porque el texto estructurado no guarda el color con que se pintaron. Sin muestras reales para comparar. | Pendiente |
| 2026-12-04 | PDF a Word: tablas de verdad (`w:tbl`) y columnas, reconociendo la grilla con los bloques de MuPDF (`COLLECT_VECTORS`/`Grid`); hoy cada bloque es un párrafo. | Pendiente |
| 2026-12-04 | PDF a Word: una imagen que se repite (un logo en cada hoja) se guarda una vez por aparición; compartirla por su contenido achica el .docx. Las imágenes de más de 50 millones de píxeles se dejan afuera (MuPDF ya las dibuja reducidas; se podría subir el tope). | Pendiente |
| 2026-12-04 | Convertir con cambios sin guardar en la pestaña: hoy convierte el archivo guardado sin avisar. Avisar o convertir lo que se ve. | Aviso hecho (etapa 6: «Se convierte el archivo guardado…», con la opción de no seguir); convertir lo que se ve, pendiente |
| 2026-12-04 | Imágenes a PDF: la orientación en TIFF y en el `eXIf` de un PNG se ignora (solo JPG); PNG y JPG no tienen tope de píxeles contra imágenes-bomba; un cuerpo dañado da un error genérico en vez de «formato no admitido». | Pendiente |
| 2026-12-04 | Imágenes a PDF: el tamaño de página de un PNG (96 ppp supuestos) y de una HEIC (JPG sin densidad) salen distintos para la misma foto; unificar. | Pendiente |
| 2026-12-04 | Al convertir a imágenes se escriben las páginas directo en la carpeta: si se cancela o falla, las que pisaron un archivo existente no se restauran (se confirma antes de pisar). Escribir primero en una carpeta temporal. | Pendiente |
| 2026-12-04 | PDF a imágenes: en JPG, una página de más de 65.535 px de lado (una hoja enorme a mucha resolución) falla con «imagen demasiado grande» (`pagina_a_imagen`, límite del formato JPG), mientras en PNG sí sale. Achicarla hasta el tope o avisar antes de empezar. | Pendiente |
| 2026-12-04 | LibreOffice bajado: reemplazar una instalación previa no es atómico (borra y luego renombra); sin guardias (`Drop`) un cierre brusco puede dejar un `.part`, un `.tmp` o el volumen montado; no se mira el espacio libre antes de bajar 300 MB; cancelar puede tardar hasta 30 s si la lectura se atasca y no se puede durante `hdiutil`/`ditto`/`codesign`. | Pendiente |
| 2026-12-04 | Convertir: los ítems del menú no se apagan mientras hay una conversión en curso (avisan «Ocupado»); un clic en «Cancelar» tardío durante la instalación se ignora; cerrar la pestaña a mitad de la conversión da «No se pudo convertir»; soltar una mezcla de PDF y otros archivos ignora los que no son PDF sin avisar. | Pendiente |
| 2026-12-04 | Convertir: un `soffice` huérfano si se mata la app a mitad (se lanza con un perfil propio y con tiempo máximo, pero no se limpia al volver a abrir); el destino puede ser el mismo PDF abierto (no se comprueba). | Pendiente |
| 2026-12-04 | Descargar LibreOffice: mostrar la versión y el tamaño reales leídos de la TDF (hoy van fijos: 26.8.3.1, «unos 300 MB») y avisar cuando salga una versión corregida. | Pendiente |
| 2026-12-04 | Memoria: el PDF abierto está dos veces en memoria (la copia del motor y la de `PdfDocument::from_bytes` de mupdf-rs); con un PDF de 200 MB son 200 MB de más. Abrir desde un `fz_buffer` compartido (necesita FFI con `mupdf-sys`). | Pendiente |
| 2026-12-04 | Memoria: el store de MuPDF usa su tope por omisión (256 MB) además de la caché de páginas (128 MB); con 500 páginas grandes la meseta queda en ~740 MB. Bajar el store o ajustarlo según la memoria del Mac. | Pendiente |
| 2026-12-04 | Rendimiento: medir un PDF de 500 páginas **con firmas digitales** (la verificación de firmas no se midió con uno grande). | Pendiente |
| 2026-12-04 | Actualizador: también Intel (`darwin-x86_64`) o un binario universal en el `latest.json` (`latest-json.mjs` ya acepta el par). | Pendiente |
| 2026-12-04 | Actualizador: el permiso `updater:default` es más amplio de lo que se usa; dejar solo buscar, bajar e instalar. | Pendiente |
| 2026-12-04 | Actualizador: hacer la prueba de punta a punta (0.1.0 → 0.1.1 con un servidor local) automática, sin abrir la interfaz. | Pendiente |
| 2026-12-04 | Preferencias (idioma, actualizaciones): `localStorage.setItem` sin `try` (si falla, el error sale sin manejar). | Pendiente |
| 2026-12-04 | Juntar documentos con contraseña o restricciones: ofrecer aplicar al resultado la contraseña o las restricciones del original, en vez de solo avisar que se pierden. | Pendiente |
| 2026-12-04 | Firma visual en un documento restringido: hoy se escribe en el contenido (con aviso); probar si un guardado incremental como sello lo hace menos «no autorizado» para otros lectores. | Pendiente |
| 2026-12-04 | Caché de páginas: cada acierto clona el PNG (1,4 MB a escala 2) para devolverlo; compartirlo sin copiar. | Pendiente |
