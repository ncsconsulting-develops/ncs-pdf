# Etapa 1 — Verificación

Mac: Apple Silicon, macOS 27.2. Versión 0.1.0. Fecha: 2026-12-01.

## Automática (`bash scripts/empaquetar.sh`)

| Punto | Resultado |
|---|---|
| Licencias Rust (`cargo deny`) y npm | OK |
| Pruebas Rust (motor + app) | OK |
| Pruebas de interfaz (vitest) | OK |
| `.app` y `.dmg` (6,9 MB) firmados ad hoc, `codesign --verify --deep --strict` | OK |
| PDF de 500 páginas: abrir + primera página (release) | 20 ms |

## Manual hecha por el agente (capturas de la ventana)

| Punto | Resultado |
|---|---|
| Abrir un PDF desde el sistema (`open -a "NCS PDF" archivo.pdf`, igual que el Finder) | OK |
| Manual de Studio (114 págs.): visor, miniaturas, zoom, indicador de página | OK |
| Archivo dañado (`roto.pdf`) junto a uno sano: error solo en su pestaña | OK |
| Conexiones de red de la app abierta (`lsof -i`) | 0 |

## Pendiente de probar a mano (requiere clics o teclado en la ventana)

- [ ] Instalar desde el `.dmg` (clic derecho → Abrir la primera vez: firma ad hoc sin notarizar).
- [ ] Doble clic en un PDF del Finder con «Abrir con → NCS PDF».
- [ ] Arrastrar uno o varios PDF a la ventana.
- [ ] PDF con contraseña: una mala (vuelve a pedir) y la buena (abre).
- [ ] ⌘F: buscar «contraseña» y una palabra en MAYÚSCULAS; ↩ / ⇧↩ recorren y resaltan.
- [ ] Índice: en un PDF con marcadores aparece la pestaña «Índice» del panel lateral y salta a la página.
- [ ] ⌘P: diálogo de impresión de macOS con vista previa; también en un PDF con contraseña.
- [ ] Mover o borrar el archivo con la pestaña abierta: las páginas siguen viéndose.
- [ ] Menú NCS PDF → Acerca de: versión, licencia, «Código fuente», «Componentes de terceros».
- [ ] Idioma del sistema en inglés → interfaz y menú en inglés.

## Decisiones tomadas durante la construcción

- Task 2: Ruling: EngineError se serializa con #[serde(tag="tipo", content="detalle")] para que la interfaz traduzca por tipo — si la UI esperara otra forma, se ajusta en api.ts. Se sumó la prueba close_then_info_is_no_such_doc. Fixtures devuelven (TempDir, PathBuf) para que la carpeta viva lo que la prueba — costo nulo.
- Task 3: Ruling: cache_is_bounded va como prueba unitaria dentro de cache.rs (Cache es pub(crate), no API pública) y se sumaron quitar_doc_libera_sus_paginas, pagina_mas_grande_que_el_tope_no_se_guarda, render_locked_is_locked, render_extreme_scale_is_clamped — costo nulo. perf_500 en release: 20 ms (<1 s).
- Task 5: Ruling: responder() se escribió antes que su prueba; se agregó responder_png_404_y_400 y se comprobó que falla con una mutación (200→201) — costo nulo.
- Task 5: Ruling: paso manual (abrir desde la consola de la ventana) reemplazado por la prueba automática de responder con el motor real; la prueba visual queda para la Task 6 — si el webview no carga ncspdf:// se verá ahí.
- Task 5: Ruling: archivos abiertos desde el Finder llegan por RunEvent::Opened → evento «abrir-archivos» + comando archivos_pendientes (por si la interfaz aún no escucha) — sumado a la interfaz de la Task 5.
- Task 5: Ruling: ícono provisional generado por script (hoja con franja roja); la versión final la define Fabiola — costo: ícono feo hasta entonces.
- Task 6: Ruling: el estado de pestañas usa `clave` local (string) además de `id` del motor, porque el id llega después de abrir — las acciones llevan `clave`; costo nulo.
- Task 6: Ruling: se sumó pdfs_de_argumentos (PDF pasados como argumentos → Pendientes) con prueba RED→GREEN; sirve para Windows/Linux y para probar la ventana.
- Task 6: Ruling: prueba manual hecha con el manual de Studio (114 págs.) y un roto.pdf: visor, miniaturas y error aislado en su pestaña OK (captura de la ventana sola). PDF cifrado en la ventana NO probado a mano (cubierto por pruebas del motor y del reductor) — queda para la verificación de la Task 9.
- Task 6: Ruling: pendientes de Fabiola (botón Reintentar, íconos SVG, foco atrapado en el diálogo, medir contraste del tema claro) → menores diferidos.
- Task 8: Ruling: además de bytes_returns_original se probó documento() de PDFKit (normal, cifrado con contraseña mala/buena, basura) RED→GREEN; si el PDF prohíbe imprimir se avisa. El diálogo en sí NO se probó a mano (sin permiso de accesibilidad para pulsar ⌘P) → va a la verificación manual de la Task 9 — costo si falla: ⌘P no abre nada.
- Task 8: Ruling: no hay menú Archivo todavía (llega en la Task 9 con «Acerca de»); ⌘P funciona por atajo de la ventana y botón «Imprimir» en la barra.
- Task 7: Ruling: tareas 7 y 8 se hicieron en orden 8→7 (la 8 en paralelo a la revisión de Fabiola) — sin efecto. Búsqueda e índice en la ventana NO probados a mano (sin permiso para hacer clic; el manual de prueba no tiene índice) → verificación manual de la Task 9; lógica cubierta por pruebas del motor (buscar.rs) y resultados.test.ts.
- Task 9: Ruling: el menú se arma desde la interfaz (definicionMenu pura + construir.ts con la API de Tauri) para usar los mismos textos traducidos; se quitó el manejador de teclado de la ventana (los atajos los da el menú) salvo ⌘= como «acercar» para teclados de EE. UU. — costo si falla: atajos dobles o ausentes.
- Task 9: Ruling: THIRD-PARTY-NOTICES.md se incrusta en la interfaz con `?raw` (sin plugin de archivos) — costo: hay que recompilar para actualizarlo, cosa que empaquetar.sh ya hace.
- Task 9: Ruling: verificación manual que requiere clics/teclado (contraseña, búsqueda, índice, ⌘P, arrastrar, idioma) queda como lista para Nico en docs/etapa1-verificacion.md; lo automatizable quedó verificado (open -a, 0 conexiones, firma).
- Final: Ruling: búsqueda sin plegar acentos («accion» no encuentra «acción») — comportamiento igual a Adobe/Preview por defecto; se decide en una etapa posterior — costo: el usuario debe escribir el acento.

## Menores diferidos (revisión final)

- M-1 motor de un solo hilo sin cancelación (búsqueda larga o scroll rápido frena el dibujo)
- M-2 bytes del PDF en memoria dos veces (motor + MuPDF)
- M-3 una página ilegible rechaza el documento entero
- M-4b fallos dentro del hilo principal al imprimir no llegan a la interfaz
- M-5 misma ruta dos veces en un lote abre dos pestañas; rutas NFD/NFC no se igualan
- M-6 CSP de producción permite ws://localhost:1430
- M-8 página de tamaño cero sin manejo explícito
