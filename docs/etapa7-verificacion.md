# Etapa 7 — Verificación (terminación: inglés, actualizador, rendimiento)

Mac Apple Silicon con macOS 27.2. Versión 0.1.0 (sin cambio de número). Fecha: 2026-12-04. Rama `etapa7-terminacion`.

## Verificación automática (`bash scripts/empaquetar.sh`)

| Punto | Resultado |
|---|---|
| Licencias de Rust (`cargo deny check`: advisories, bans, licencias y fuentes) y de npm (`npm run licencias`) | OK. Dependencias nuevas de la etapa: `tauri-plugin-process` 2.4.0, `tauri-plugin-updater` (con `native-tls`: el `rustls-tls` por defecto traía `webpki-root-certs`, CDLA-Permissive-2.0, que `cargo deny` rechaza) y, en npm, `@tauri-apps/plugin-process` y `@tauri-apps/plugin-updater`. `THIRD-PARTY-NOTICES.md` al día (la verificación de `avisos-terceros.mjs --verificar` pasa sin regenerar) |
| Pruebas de Rust (motor, firma y app) | **354 OK, 0 fallan, 16 ignoradas a propósito** (rendimiento, muestras, regenerar el corpus, la PKI para revisar a mano, `descarga_real` de LibreOffice…). En la etapa 6 eran 332: 22 nuevas (idioma e impresión con códigos, actualizador, corpus y prueba de humo de los 9 PDF, compresión de imágenes, caché de 128 MB, la firma digital intacta después de una firma visual) |
| Pruebas de interfaz (vitest) | **238 OK en 30 archivos** (eran 200). Nuevas: idioma (preferencia, menú, reinicio), textos sueltos fuera de `locales/`, actualizador (búsqueda automática y manual, «buscando…», instalar y reiniciar con cambios sin guardar), avisos al firmar un documento restringido y al juntar uno protegido |
| `scripts/latest-json.test.mjs` (node:test) | 3 OK |
| `.app` (26 MB) y `.dmg` (10,1 MB) con firma ad hoc; `codesign --verify --deep --strict` | OK |
| Archivos del actualizador (`target/release/bundle/actualizacion/`, **sin publicar**) | `NCS-PDF_0.1.0_aarch64.app.tar.gz` (10,4 MB), su `.sig` (firmado con la clave del proyecto, id `0A7D7A123A0ADD9F`, `version:0.1.0` en el comentario de confianza) y `latest.json` (`darwin-aarch64`, url de la release `v0.1.0`) |
| Verificación de lo recién empaquetado (paso nuevo, **después** de compilar) | `NCS_PDF_PROBAR_CLAVE=1 NCS_PDF_ARTEFACTOS=… cargo test -p ncs-pdf-app actualizador`: 5 OK. El `.app.tar.gz` de esta compilación verifica con la pubkey de `tauri.conf.json`; una firma de otra clave no; la clave del proyecto firma algo que verifica |
| La clave privada no aparece en la salida | `empaquetar.log`: 0 líneas con `PRIVATE`, `secret key`, `rsign encrypted` o `PASSWORD=`. A `tauri build` se le pasa la **ruta** de la clave, no su contenido; la contraseña sale del Llavero solo al entorno de ese subshell |
| Instalada en `/Applications/NCS PDF.app` (`ditto`; `codesign --verify --deep --strict` OK, idéntica al compilado con `diff -rq`, firma ad hoc) | OK, sin abrir la interfaz |
| `cargo clippy --workspace --all-targets` | Sin avisos nuevos: las ubicaciones de los avisos de `ncs-pdf-core` y `ncs-pdf-firma` son las mismas que en `babfa3a` (comparado con una copia de ese commit); en la app queda el de antes (`firma_digital.rs:189`, demasiados argumentos) |

## Rendimiento (spec §7: la primera página de un PDF de 500 páginas en menos de 1 s)

Muestra: `~/ncs-build/ncs-pdf/muestras-etapa7/grande-500.pdf` (500 páginas A4, 43,7 MB, letras TrueType incrustadas,
una foto JPEG de 1280 × 960 por página, índice de 500 entradas; la arma LibreOffice). `cargo test --release -p
ncs-pdf-core --test rendimiento -- --ignored --nocapture --test-threads=1`, con el archivo en la caché del sistema.

| Medida | Caché de páginas de 256 MB | **128 MB** (esta etapa) |
|---|---|---|
| Primera página con la secuencia de la interfaz (abrir → info → índice → 5 miniaturas → páginas 0 y 1), modo Leer | 118–119 ms | 119–120 ms |
| Igual, modo Firmar (con la detección de lugares de firma en tandas) | 117 ms | 117–118 ms |
| Abrir (leer el archivo e info de las 500 páginas) / página 0 a escala 2 | 13 / 56 ms | 14 / 54 ms |
| RSS con el PDF abierto | 89 MB | 89 MB |
| RSS después de recorrer las 500 miniaturas (dos vueltas; la segunda no suma) | 207 MB | 207 MB |
| **Meseta de RSS al recorrer las 500 páginas a escala 2** | **920 MB** (desde la página ~200; malloc en uso 748) | **740 MB** (desde la página ~100; en uso 620) |

Con la caché a 128 MB la memoria al recorrer el documento entero baja 180 MB y la primera página no cambia. El costo:
volver atrás más de ~90 páginas grandes vuelve a dibujarlas (~50 ms cada una). Lo que queda de la meseta es el archivo
dos veces en memoria (la copia del motor y la de MuPDF) y el store de MuPDF (256 MB): ver `docs/ideas-1.1.md`.

## Verificación hecha por el agente

- **Idioma** (Task 1): todos los textos en `locales/es.json` y `en.json` con las mismas claves (prueba de paridad);
  una prueba recorre todos los `.tsx` y falla si hay un texto suelto fuera de los archivos de idioma; elegir idioma
  guarda la preferencia y ofrece reiniciar (con cambios sin guardar, pregunta antes).
- **Actualizador** (Task 2): pubkey del proyecto y endpoint de GitHub en `tauri.conf.json`, `requireSignedVersion`
  (una versión firmada no se puede presentar como otra); una firma ajena se rechaza; la búsqueda automática calla los
  errores y no reintenta en bucle; la manual informa; instalar con cambios sin guardar pregunta antes de reiniciar.
- **Rendimiento** (Task 3 y esta): arriba.
- **Corpus y humo** (Task 4): 9 PDF (firmado, cifrado, restringido, escaneado, formulario, PDF/A, girado, con índice y
  uno de 500 páginas armado en la prueba) por todas las funciones del motor; cada PDF escrito pasa `qpdf --check`.

### Correcciones de esta tarea (cada una con su prueba primero)

1. **Caché de páginas de 256 a 128 MB** (`cache.rs`; prueba `tope_de_128_mb`). Medidas arriba.
2. **`empaquetar.sh`**: la clave del actualizador se pasa por **ruta** (para `tauri build` la variable
   `TAURI_SIGNING_PRIVATE_KEY` acepta una ruta; `TAURI_SIGNING_PRIVATE_KEY_PATH` también queda puesta, la usa `tauri
   signer sign`), así el contenido de la clave no pasa por el script. Las pruebas de antes de compilar ya no verifican
   el artefacto de la compilación anterior: hay un paso nuevo **después** de compilar (prueba
   `artefactos_empaquetados_verifican`, con `NCS_PDF_ARTEFACTOS`, y `artefactos_de_la_carpeta_pedida`).
3. **`firma_ajena_se_rechaza`**: la mitad que firma con la clave del proyecto corre solo con `NCS_PDF_PROBAR_CLAVE=1`
   (sin eso se salta con un aviso; un `cargo test` común ya no le pide la contraseña al Llavero); la mitad con una clave
   descartable corre siempre. `empaquetar.sh` la pone en su paso posterior. Prueba
   `la_clave_del_proyecto_se_prueba_solo_si_se_pide`.
4. **«Buscar actualizaciones» mientras ya se busca** ya no queda en silencio: muestra «Buscando actualizaciones…»
   (diálogo con «Cerrar»; en «Acerca de», el botón dice lo mismo y se apaga) e informa el resultado al terminar, aunque
   la búsqueda en curso fuera la automática. Pruebas: `alBuscarAMano`, «una búsqueda automática en curso informa si
   mientras tanto se pidió a mano», textos en es y en.
5. **Avisos de restricciones** (spec §7, «con restricciones de edición, se avisa»; avisos, no bloqueos):
   - Guardar una firma visual en un documento que no permite modificaciones: «Este documento no permite
     modificaciones. La firma se agrega igual, pero otros programas pueden marcarla como no autorizada. ¿Continuar?»
     (Continuar / Cancelar). Si además tiene firmas digitales, primero va el aviso de siempre. Función pura
     `avisosAlFirmar` con su prueba.
   - Juntar documentos cuando uno tiene contraseña **o restricciones**: ya existía el aviso «Uno de los PDF tiene
     contraseña o restricciones de uso. El documento combinado se guarda sin ellas.» para los cifrados; ahora también
     sale si un origen tiene restricciones sin figurar como cifrado (`avisosAntesDeCopiar`, prueba nueva).
6. **Prueba de humo**: si no está `qpdf`, lo dice una vez (`AVISO: no está qpdf…`) en vez de saltarse en silencio.
   Después de estampar una firma visual en `firmado.pdf` se comprueba que la firma digital sigue intacta: en el motor,
   misma `/ByteRange` y `/Contents`, que cubre todo el original, y los mismos bytes firmados
   (`firma_digital_intacta`); y en `ncs-pdf-firma` la verificación criptográfica completa da `Intacta`
   (`firma_visual_sobre_firmado_sigue_intacta`, corre siempre).

### Lo que no se pudo verificar sin abrir la interfaz

- **Red durante una búsqueda de actualizaciones** (`lsof -i` del proceso): hace falta abrir la app; queda abajo.
- La interfaz en inglés, los diálogos nuevos y una actualización de punta a punta: abajo.

## Falta probar a mano

- [ ] **Respaldar la clave del actualizador (importante).** Sin ella no se pueden publicar actualizaciones que las
  copias instaladas acepten: habría que pedir a todos que instalen a mano una versión nueva con otra clave. Copiar a un
  lugar seguro y fuera de esta Mac (por ejemplo, un gestor de contraseñas o un disco cifrado):
  - el archivo `~/.config/ncs-pdf/actualizador.key` (la clave privada, cifrada con contraseña; la pública está al lado,
    `actualizador.key.pub`, y en `tauri.conf.json`);
  - su contraseña, que está en el **Llavero** de esta Mac: Acceso a Llaveros → buscar «NCS PDF actualizador» (cuenta
    `ncs-pdf`) → Mostrar contraseña.
  Las dos cosas juntas; no las suba al repositorio ni las mande por correo.
- [ ] **La interfaz en inglés**: menú NCS PDF → Idioma → English (con la interfaz en inglés, NCS PDF → Language →
  Español para volver; o un Mac en inglés con «Sistema»),
  reiniciar, y recorrer las pestañas, los menús y los diálogos: que no quede nada en español ni una clave cruda, y que
  el inglés suene natural. Volver a «Sistema» y comprobar que sigue al Mac.
- [ ] **Los ítems del sistema en el menú**, en los dos idiomas: Servicios, Ocultar NCS PDF, Ocultar otros, Mostrar todo
  (menú NCS PDF), Cortar, Copiar, Pegar, Seleccionar todo (Edición), Pantalla completa (Ver), Minimizar y
  Cerrar ventana (Ventana). Los textos los pone la app (`menu.sistema.*`): el `Info.plist` no traduce estos ítems.
- [x] **Una actualización de punta a punta** — hecha por Nico el 2026-12-07 con las versiones publicadas: 0.1.0 →
  0.2.1 desde «Buscar actualizaciones…»; la app instalada quedó idéntica a la publicada y notarizada. Falta probar la
  pestaña con cambios sin guardar y «Más tarde». Texto original:: instalar la 0.1.0; compilar una 0.1.1 (versión en `tauri.conf.json` y
  `package.json`), servirla con un `latest.json` firmado (por ejemplo, un servidor local con el `endpoints` cambiado
  solo para la prueba, o una release de prueba privada), «Buscar actualizaciones…» → «Instalar y reiniciar» → que
  abra la 0.1.1. Probar también con una pestaña con cambios sin guardar (tiene que preguntar) y «Más tarde».
- [ ] **Red**: con la app abierta, «Buscar actualizaciones…» y `lsof -nP -i -a -p $(pgrep -f "NCS PDF.app/Contents/MacOS")`:
  solo `github.com` / `objects.githubusercontent.com` por el puerto 443. Con «Buscar actualizaciones al abrir»
  apagada, abrir la app no conecta a nada. Mientras el repositorio no sea público, la búsqueda manual dice «No se pudo
  buscar actualizaciones: …» y la automática no muestra nada.
- [ ] «Buscar actualizaciones» dos veces seguidas (o justo al abrir la app): se ve «Buscando actualizaciones…» y
  después el resultado.
- [ ] Firmar `crates/ncs-pdf-core/tests/corpus/restringido.pdf` (se abre sin contraseña) → al guardar, el aviso de
  documento sin modificaciones; juntarlo con otro PDF en Organizar → el aviso de que el resultado sale sin
  restricciones.
- [ ] Abrir un PDF grande real suyo (cientos de páginas) y recorrerlo: la primera página enseguida, y la memoria del
  proceso (Monitor de Actividad) no crece sin tope.
- [ ] También quedan pendientes los puntos manuales de las etapas 1 a 6 (entre ellos, la firma digital en Adobe
  Acrobat Reader y el Word convertido en Microsoft Word).

## Decisiones tomadas durante la construcción

- **Idioma**: «Sistema» (por omisión), «Español» o «English», en el menú de la app; el cambio se aplica al reiniciar
  (con confirmación si hay cambios sin guardar). Una clave que faltara en inglés cae al español, nunca a la clave cruda.
- **Actualizador**: el plugin oficial de Tauri con clave minisign propia (no la de Studio), `latest.json` en las
  releases de GitHub, `requireSignedVersion`, búsqueda automática al abrir y cada hora (como mucho una vez cada 24 h),
  que se puede apagar. Si el usuario no reinicia, la versión nueva ya quedó instalada y se usa al volver a abrir.
- **Solo Apple Silicon** en el `latest.json` por ahora (`latest-json.mjs` ya acepta un par `x86_64`).
- **Caché de páginas de 128 MB** (ver Rendimiento).
- **Corpus chico en el repo** (88 KB) y el PDF de 500 páginas armado por la prueba; las imágenes nuevas se guardan
  comprimidas (antes una firma PNG sumaba ~3 MB a cada copia firmada).
- **Restricciones del autor**: firmar y juntar avisan y dejan seguir; editar y convertir a texto o Word lo niegan,
  como antes.

## Cómo se publica una versión (para cuando Nico dé el OK)

Regla de `requireSignedVersion`: **la versión de `tauri.conf.json` = la etiqueta de la release (`v<versión>`) = la
`version` de `latest.json`**, porque la firma lleva la versión adentro y la app rechaza un artefacto cuya firma diga
otra. Para volver a firmar un artefacto, solo con `tauri build` (lo hace `empaquetar.sh`) o con
`tauri signer sign --app-version <versión>`; un `signer sign` sin `--app-version` produce una firma que la app
rechaza. Detalle en el README.

## Revisiones por tarea

Las tareas 1 a 4 tuvieron su revisión independiente, todas cerradas sin importantes; los menores pasaron a esta tarea
(las seis correcciones de arriba) o a `docs/ideas-1.1.md`.

## Lo que no hace esta etapa

- Publicar: no se creó el repositorio público ni releases, ni se subió el `latest.json` (spec §8).
- Notarizar (firma ad hoc, spec §5) ni compilar para Intel, Windows o Linux (los instaladores van después).
