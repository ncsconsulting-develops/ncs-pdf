# Etapa 2 — Verificación (organizar páginas)

Mac Apple Silicon con macOS 27.2. Versión 0.1.0. Fecha: 2026-12-02.

## Verificación automática (`bash scripts/empaquetar.sh`)

| Punto | Resultado |
|---|---|
| Licencias de Rust (`cargo deny`) y de npm | OK |
| Pruebas de Rust (motor y app) | OK. Nuevas en esta etapa: componer y copia (17), comandos de separar (4) |
| Pruebas de interfaz (vitest) | 68 OK. Nuevas: receta, rangos, geometría, estado de pestañas, menú, separar y avisos |
| `.app` y `.dmg` (7 MB) con firma ad hoc; `codesign --verify --deep --strict` | OK |
| Juntar 1000 páginas (500 + 500 con rotación), compilación release | 23 ms |

## Verificación hecha por el agente

| Punto | Resultado |
|---|---|
| El motor arma tres muestras desde el manual de Studio (`muestras_para_verificar_a_mano`): el manual juntado consigo mismo, 3 páginas rotadas y 10 páginas en orden inverso. Se abren con PDFKit de Apple, el motor de Vista Previa | Las tres abren; páginas, rotaciones (90, 180 y 270) y texto correctos |
| Tamaño al juntar dos copias del manual (el original pesa 3,6 MB) | 4,2 MB. Antes del arreglo pesaba 67 MB (ver más abajo) |
| Vista Organizar con el manual (109 páginas), en la app de desarrollo: cuadrícula, páginas rotadas, selección y barra | OK, con captura de la ventana |
| Diálogo «Separar en varios PDF» | OK, con captura de la ventana |
| App empaquetada abierta con `open -a` (como desde el Finder): botones «Juntar» y «Organizar» | OK |
| Conexiones de red de la app abierta (`lsof -i`) | 0 |

Para entrar al modo Organizar y abrir el diálogo sin clics, hice un cambio temporal en el código, ya revertido.

## Falta probar a mano (necesita clics o teclado en la ventana)

- [ ] **Organizar** (o ⌥⌘O) en un PDF abierto:
  - seleccionar con clic, ⌘ con clic y ⇧ con clic;
  - arrastrar páginas para reordenar (se ve una línea azul donde caen);
  - R y ⇧R para rotar, ⌫ para borrar, ⌥← y ⌥→ para mover, ⌘Z y ⇧⌘Z para deshacer y rehacer.
- [ ] **Guardar como…** (⇧⌘S):
  - sugiere `<nombre>-organizado.pdf` en la misma carpeta;
  - el archivo guardado se abre en Vista Previa y en Adobe Reader.
- [ ] **Guardar encima del original** (elegir el mismo archivo y confirmar «Reemplazar»): la pestaña se vuelve a abrir con la versión nueva.
- [ ] **Juntar** (botón o ⇧⌘J): elegir 2 o 3 PDF, reordenar, guardar. Se sugiere `combinado.pdf` en el Escritorio.
- [ ] **Insertar PDF…** en un documento organizado: las páginas entran después de la selección.
- [ ] **Extraer…** con unas páginas seleccionadas: sugiere `<nombre>-paginas-3-5.pdf`.
- [ ] **Separar…**: por página, cada 10 páginas y por rangos `1-3, 5, 8-`. El aviso final tiene el botón «Mostrar en el Finder». Separar dos veces en la misma carpeta no pisa archivos: agrega ` (2)`.
- [ ] PDF con contraseña: al guardar avisa que la copia sale sin contraseña. Al juntar un PDF con contraseña, la pide.
- [ ] Cerrar una pestaña con cambios (⌘W), cerrar la ventana o salir con ⌘Q: pregunta «¿Descartar los cambios?».
- [ ] «Guardar como» en modo leer, sobre un PDF con formulario completado o anotaciones: la copia conserva todo (es idéntica al original).
- [ ] Organizar un PDF con anotaciones y guardar: avisa que la copia organizada no las incluye.
- [ ] Guardar encima de un archivo que está abierto en otra pestaña con cambios: pregunta antes.
- [ ] En el campo de búsqueda, ⌘Z sigue deshaciendo el texto.
- [ ] También quedan pendientes los puntos manuales de la etapa 1 (`docs/etapa1-verificacion.md`).

## Decisiones tomadas durante la construcción

- **Task 1:**
  - Agregué la prueba `escritura_fallida_no_toca_el_destino_existente` (el destino es una carpeta), para el caso «el destino queda como estaba».
  - Las rutas de prueba con acentos y espacios funcionan.
- **Task 2:** agregué `pruebas::pdf_paginas(n)` para las pruebas de separar.
- **Task 4:**
  - Usé un solo `DialogoConfirmar` genérico, que sirve para descartar cambios y para los avisos de firmas y contraseña, en vez de `DialogoDescartar`.
  - Agregué al reductor la acción `recargar` (vuelve a abrir el archivo después de guardar encima) y la acción `composicion` (para juntar). `guardado` también vacía los documentos extra.
  - Después de guardar una composición nueva (juntar), la pestaña se cierra y se abre el archivo guardado. Así no queda una pestaña sin archivo; si preferís seguir editando, es un clic más.
- **Task 5:**
  - El comando `separar` devuelve las partes escritas y el error, si lo hubo. Así el aviso dice cuántas partes se guardaron antes del fallo.
  - «Guardar como» en modo leer guarda una copia del documento entero.
  - Agregué el botón «Juntar» en la barra, además del menú.
  - El diálogo Separar arranca en «Una página por archivo», con «Cada 10» preparado.
- **Task 6 (hallazgo propio al verificar):** `componer` copiaba cada página con su propio mapa de copia y repetía las fuentes e imágenes compartidas. Juntar el manual consigo mismo daba 67 MB a partir de un original de 3,6 MB.
  - Ahora usa un mapa por documento de origen y copia solo las claves de la página.
  - Prueba `componer_no_duplica_recursos_compartidos`: falló primero (4,1 MB contra 211 KB) y ahora pasa.
- **TDD:**
  - `geometria.test.ts` y `separar.test.ts` se escribieron junto con su código, sin verlos fallar primero. Los verifiqué rompiendo el código a propósito: las dos pruebas fallaron.
  - Con una caja cuadrada, `encajar()` da el mismo resultado con cualquier rotación, y la prueba lo deja documentado.

## Revisión final (revisor independiente, modelo Opus)

Resultado: «lista con correcciones». No encontró nada crítico. Encontró 4 problemas importantes, todos corregidos con una prueba que primero falló:

1. **«Guardar como» perdía las anotaciones** (formularios completados, resaltados, sellos), incluso en modo leer.
   - Ahora, en modo leer, se copia el archivo tal cual, byte a byte, con el comando `guardar_copia`.
   - En modo organizar, la app avisa si el documento tiene anotaciones.
2. **Separar no avisaba** de firmas, contraseña ni anotaciones. Ahora avisa igual que guardar.
3. **Guardar encima de un archivo abierto en otra pestaña con cambios** los perdía sin preguntar. Ahora pregunta.
4. **⌘Q cerraba sin preguntar.** El menú tiene ahora su propio «Salir», que pregunta si hay cambios sin guardar.

**Menores que quedan pendientes:**
- Un arrastre largo puede quedar «pegado» si la página de origen sale de la vista mientras se desplaza.
- La línea de inserción al final de una fila se dibuja al comienzo de la siguiente. Además, el foco no sigue al bloque movido con ⌥← y ⌥→.
- ⌘ o ⇧ y arrastrar sobre una página no seleccionada mueve la selección anterior.
- El error de escritura siempre muestra el texto de permisos, aunque la causa sea otra (por ejemplo, disco lleno).
- Si el diálogo devuelve un nombre sin `.pdf`, la app le agrega la extensión y puede pisar un archivo sin la confirmación del sistema.
- Al reemplazar el original no se conservan sus permisos, y un enlace simbólico se reemplaza por un archivo.
- «Salir» desde el Dock no pregunta por cambios sin guardar.
- En la interfaz quedan restos menores de memoria de los documentos extra ya cerrados.

**Decisiones sobre lo que el revisor dejó de lado:**
- Después de guardar una copia, la pestaña vuelve a leer y muestra el original sin cambios. Es lo que dice el plan, aunque puede confundir.
- Con rutas en otra forma Unicode (NFC/NFD) o vía `/private/var`, la pestaña puede no reabrirse después de guardar encima. El efecto es una vista vieja, sin pérdida de datos.
- Los atajos del menú siguen activos con un diálogo propio abierto. Ya pasaba antes de esta etapa.

## Lo que se pierde en la copia organizada

- El índice (marcadores) y los enlaces internos. Es una decisión del plan.
- Las anotaciones (notas, resaltados, sellos, campos de formulario, recuadros de firma). Es una decisión de construcción **que tiene que confirmar Nico**; hoy se avisa antes de guardar. Copiarlas bien implica rehacer sus referencias a la página y al formulario, y queda para otra etapa. «Guardar como» en modo leer no pierde nada.
- Las firmas digitales dejan de valer, y se avisa.
- La copia de un PDF con contraseña sale **sin contraseña**, y se avisa.
