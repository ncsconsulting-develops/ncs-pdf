# NCS PDF

Programa de escritorio libre y gratuito para leer, imprimir, organizar, firmar y convertir PDF.
Hecho por **NCS Developer**, sin depender de software comercial.

> **Versión 0.2.2** para macOS 12+ (Apple Silicon e Intel), Windows 10/11 (64 bits) y Linux (x86_64 y ARM64, AppImage). Descarga:
> https://www.ncsconsulting.cl/pdf.php o las [releases de GitHub](https://github.com/ncsconsulting-develops/ncs-pdf/releases).
> Cambios de cada versión: `CHANGELOG.md`.

## Etapas

1. Lector e impresión.
2. Organizar páginas (juntar, separar, reordenar, rotar, borrar).
3. Cinta de herramientas por tarea y firma visual (dibujada o con un timbre de imagen, con lugar de firma detectado).
4. Firma digital con certificado (.p12/.pfx, Llavero de macOS, token USB PKCS#11) y verificación.
5. Escribir y editar (cuadros de texto, editar el texto existente, tapar, resaltar, notas).
6. Conversiones (PDF ↔ Word, imágenes, texto; documentos de oficina → PDF).
7. Terminación (inglés, actualizador, rendimiento).

## Compilar (macOS)

Requisitos: Rust 1.100+, Node 22+, Xcode Command Line Tools.

```bash
source scripts/entorno.sh   # compila en ~/ncs-build/ncs-pdf (fuera de iCloud)
cargo test --workspace
cd app && npm install && npx tauri dev
```

La primera compilación de MuPDF tarda varios minutos.

Instalador (`.app` y `.dmg` en `~/ncs-build/ncs-pdf/target/release/bundle/`):

```bash
bash scripts/empaquetar.sh
```

La app está firmada ad hoc y sin notarizar: la primera vez macOS avisa que no puede verificarla; se abre desde
Ajustes del Sistema → Privacidad y seguridad → «Abrir igualmente» (en macOS 14 o anterior, también clic derecho → Abrir).

## Windows y Linux

El CI de GitHub (`.github/workflows/compilar.yml`) prueba y compila en cada push a `main` y a las ramas `etapa*`: el
instalador NSIS de Windows (`…_x64-setup.exe`) y el `.AppImage` de Linux quedan como artefactos de la ejecución. Para
compilar a mano: en Windows hacen falta Visual Studio Build Tools (C++) y LLVM; en Linux, los paquetes de
`compilar.yml` (WebKitGTK 4.1, etc.); después `cd app && npm ci && npx tauri build --bundles nsis` (o `appimage`).

Lo que cambia fuera de macOS: imprime desde la ventana de la app (las páginas van como imágenes al diálogo del sistema);
no hay firma con el Llavero (sí con .p12/.pfx y token PKCS#11) ni conversión de HEIC; la confianza de los certificados
de firmas ajenas queda «no comprobada»; LibreOffice se usa si está instalado (no se descarga desde la app). El
instalador de Windows no está firmado con un certificado de código: SmartScreen avisa la primera vez («Más
información» → «Ejecutar de todas formas»).

## Firma digital

NCS PDF firma en **PAdES** (`ETSI.CAdES.detached`, SHA-256), siempre en una copia (`<nombre>-firmado.pdf`) y con un
guardado incremental: las firmas anteriores siguen valiendo y varias personas pueden firmar en orden. El certificado
puede venir de un archivo `.p12`/`.pfx`, del **Llavero de macOS** o de un **token USB** (PKCS#11). La contraseña y el
PIN no se guardan.

- Sin configurar nada, la firma es **B-B** y no usa la red.
- Con un servidor de sello de tiempo (TSA, en «Ajustes de la firma digital»), **B-T**.
- Con TSA y «Agregar información de revocación (LTV)», **B-LT** (OCSP/CRL en el `/DSS`) cuando los servidores del
  certificado responden; si no, queda B-T con un aviso.

«Firmas digitales» (pestaña Firmar) muestra quién firmó, cuándo, si el documento cambió después y si el certificado
es de confianza para este Mac. El visto verde de Adobe Acrobat Reader depende de que el emisor del certificado esté en
la lista de confianza de Adobe (AATL).

Pruebas de la firma: crean una PKI desechable con `openssl` y validan con `pdfsig`, `qpdf` y pyHanko (venv en
`~/ncs-build/ncs-pdf/venv-pruebas`: `python3 -m venv … && pip install pyhanko pyhanko-cli`). El token se prueba con
SoftHSM2 (`brew install softhsm`). Las que no encuentran su herramienta se saltean.

## Escribir y editar

La pestaña **Editar** escribe cuadros de texto nuevos, cambia párrafos del documento en su lugar, tapa zonas y agrega
marcas (resaltar, subrayar, tachar, rectángulo, línea, flecha, lápiz y notas). Todo se guarda en una copia
(`<nombre>-editado.pdf`); el original no se toca.

- **Texto**: con la letra original del párrafo si tiene todos los caracteres; si no, con una parecida (Helvetica,
  Times o Courier) y un aviso. Para lo nuevo: Helvetica, Times, Courier, Noto Sans o Noto Serif (estas dos se
  incrustan). Un párrafo editado queda con un solo estilo (el que más usa).
- **Tapar borra de verdad**: el texto, las imágenes (sus píxeles), los trazos cubiertos, las notas y los campos de
  formulario que quedan debajo se quitan del archivo; copiar o buscar en la copia ya no los encuentra. En un PDF
  etiquetado (accesible) también se quita el texto alternativo de esa página. Con
  **«Solo cubrir»** el rectángulo solo tapa: el contenido sigue en el archivo y otro programa puede copiarlo o quitar
  el rectángulo (la app lo advierte antes de guardar).
- **Marcas** como anotaciones estándar, que Acrobat y Vista Previa muestran y permiten editar.
- En un PDF con **firmas digitales** el contenido no se cambia (las firmas dejarían de valer): solo se agregan marcas,
  en un guardado incremental. Se respetan las **restricciones del autor** (permiso de modificar y de anotar).

## Conversiones

La pestaña **Convertir** (también en la pantalla de inicio, el menú Archivo y soltando archivos en la ventana) hace:

- **PDF a Word** (`.docx`), **a texto** (`.txt`, UTF-8) y **a imágenes** (PNG o JPG a 72, 150 o 300 ppp, todas las
  páginas o un rango; un archivo por página, sin pisar nada sin preguntar). Respeta el permiso de copiar del autor y no
  toca el documento abierto. **Límites del Word**: lleva todo el texto (con letra, tamaño, color, negrita y cursiva) y las
  imágenes, pero el diseño es aproximado: un párrafo por bloque de texto, sin columnas ni tablas de verdad (una tabla
  sale como párrafos sueltos) y sin posiciones exactas; sirve para recuperar y reeditar el contenido, no el diseño. Si el PDF es un
  escaneo, el texto sale vacío (no hay OCR).
- **A PDF**: varias imágenes (PNG, JPG, TIFF y las fotos HEIC del iPhone, derechas según su orientación) en un solo PDF,
  una por página y en el orden elegido; o **un documento de oficina** (Word, Excel, PowerPoint, OpenDocument, RTF).
- Todo ocurre en esta computadora. La conversión puede cancelarse y no deja archivos a medias.

**LibreOffice bajo demanda.** Los documentos de oficina los convierte LibreOffice, que NCS PDF no incluye. Si ya lo
tiene en `/Applications`, lo usa. Si no, ofrece bajarlo (unos 300 MB, solo con su OK): lo descarga por https de
`downloadarchive.documentfoundation.org`, comprueba su SHA-256 y que esté firmado por The Document Foundation, y lo
guarda en `~/Library/Application Support/NCS PDF/libreoffice/` (se borra desde ahí). Es la única conexión de red de esta
etapa; convertir nunca usa la red.

## Idiomas

Español e inglés. Por omisión NCS PDF sigue el idioma del Mac («Sistema»: inglés si el Mac está en inglés, español en
cualquier otro caso). Se cambia en el menú **NCS PDF → Idioma** (Sistema, Español, English) y se aplica al volver a
abrir la app (si hay cambios sin guardar, pregunta antes de reiniciar). Los textos están en `app/src/locales/es.json`
y `en.json`; las pruebas exigen que los dos tengan las mismas claves y que no haya textos sueltos en el código.

## Actualizaciones

- **Qué se conecta**: al abrir (y cada hora, pero como mucho una vez cada 24 horas) NCS PDF consulta
  `https://github.com/ncsconsulting-develops/ncs-pdf/releases/latest/download/latest.json` y, si GitHub no responde,
  `https://www.ncsconsulting.cl/descargas/pdf/latest.json` (la misma información), solo por https. Si hay una
  versión nueva, muestra sus notas; solo si usted elige «Instalar y reiniciar» la baja (de donde respondió).
  No envía nada suyo: es una descarga como la de cualquier página.
- **Cómo apagarlo**: **Acerca de NCS PDF** → desmarcar «Buscar actualizaciones al abrir». Así NCS PDF no se conecta a
  nada salvo que usted pulse «Buscar actualizaciones» (en Acerca de o en el menú de la app).
- Si no hay red, la búsqueda automática no muestra nada y no reintenta en bucle; la manual dice por qué no pudo.
- Si tiene cambios sin guardar, «Instalar y reiniciar» pregunta antes; si no reinicia, la versión nueva se usa la
  próxima vez que abra NCS PDF.

### Cómo se firman las versiones

Cada actualización va firmada con una clave **minisign propia de NCS PDF** (id `0A7D7A123A0ADD9F`); la app trae la
clave pública (`app/src-tauri/tauri.conf.json` → `plugins.updater.pubkey`) y rechaza cualquier archivo que no esté
firmado con la privada, que nunca entra al repositorio (vive en `~/.config/ncs-pdf/actualizador.key`, con su
contraseña en el Llavero). Sin la clave privada no se pueden publicar actualizaciones que la app acepte: hay que tener
un respaldo de las dos cosas.

`bash scripts/empaquetar.sh`, si encuentra la clave, arma además `target/release/bundle/actualizacion/`: el
`NCS-PDF_<versión>_aarch64.app.tar.gz`, su `.sig`, el `latest.json` (urls de GitHub) y el `latest-sitio.json` (urls del
sitio), con `scripts/latest-json.mjs`, y verifica después
de compilar que el artefacto valida con la clave pública. No publica nada. Para publicar una versión:

1. Subir la versión en `app/src-tauri/tauri.conf.json`, `app/package.json` y `Cargo.toml`, anotarla en `CHANGELOG.md`,
   empujar y esperar el CI en verde; empaquetar la de macOS (`bash scripts/empaquetar.sh`).
2. Firmar los instaladores de Windows y Linux del CI en esta Mac: `bash scripts/firmar-externos.sh <id de la ejecución>
   <carpeta>`, y armar el `latest.json` con las tres plataformas: `node scripts/latest-json.mjs <versión>
   <mac.app.tar.gz> <.sig> <x64-setup.exe> <.sig> <amd64.AppImage> <.sig> "<notas>"` (en la carpeta del primero).
3. Crear la release con la etiqueta `v<versión>` y subirle el `.dmg`, el `.app.tar.gz`, el `.exe`, el `.AppImage`, sus
   `.sig` y el `latest.json`.
4. Subir al sitio (`/descargas/pdf/`) los mismos instaladores y el `latest-sitio.json` **con el nombre `latest.json`**
   (el `latest.json` del sitio va al final, cuando lo demás ya está), y agregar la versión a `pdf.php`.

**Regla (`requireSignedVersion`)**: la versión de `tauri.conf.json` = la etiqueta de la release = la `version` del
`latest.json`. La firma lleva la versión adentro y la app rechaza una actualización cuyo `latest.json` anuncie otra
(así nadie puede presentar una versión vieja como nueva). Para volver a firmar un artefacto, solo con `tauri build`
(lo que hace `empaquetar.sh`) o con `tauri signer sign --app-version <versión>`; sin `--app-version` la app lo rechaza.

### Firma de Apple y notarización (macOS)

Si el Llavero de la Mac que empaqueta tiene un certificado **Developer ID Application**, `empaquetar.sh` firma la .app
con él (con «hardened runtime»), Tauri la manda a notarizar a Apple y le engrapa el resultado, y después el script
firma, notariza y engrapa también el `.dmg`; al final comprueba con `spctl` que Gatekeeper los acepta como
«Notarized Developer ID». Sin ese certificado la firma es ad hoc (macOS avisa «desarrollador no identificado»).

Preparación, una sola vez por Mac:

1. Xcode → Settings → Accounts → (cuenta del equipo) → Manage Certificates → «+» → **Developer ID Application**.
   Queda en el Llavero con su clave privada (respaldarla: Llavero → Exportar → .p12).
2. En [appleid.apple.com](https://appleid.apple.com) → Inicio de sesión y seguridad → **Contraseñas específicas para
   apps** → crear una («NCS PDF notarización»).
3. Guardarla en el Llavero (la pide sin mostrarla; la cuenta es el Apple ID):
   `security add-generic-password -a "<apple id>" -s "NCS PDF notarización" -w`

4. Y el perfil de `notarytool` para el `.dmg` (pide la misma contraseña, sin mostrarla):
   `xcrun notarytool store-credentials ncs-pdf-notarizacion --apple-id "<apple id>" --team-id <Team ID>`

Tauri lee la contraseña del ítem del Llavero (por el entorno de la compilación) y `notarytool`, del perfil; ninguna va
en la línea de comandos. Si se cambia la contraseña específica para apps, hay que actualizar los dos (`-U` en el
paso 3). El equipo (Team ID) sale del nombre del certificado. Ninguna de estas credenciales entra al repositorio ni a GitHub.

## Privacidad

NCS PDF no envía sus documentos a ningún lado: no tiene telemetría, analítica ni nube. La firma digital solo se
conecta a la TSA y a los servidores de revocación que usted configure (se envía un resumen, nunca el documento). Las
otras conexiones son la búsqueda de actualizaciones (que se puede apagar, ver arriba) y la descarga de LibreOffice,
solo si usted la acepta. Las firmas y timbres que
guarde quedan solo en esta computadora (`~/Library/Application Support/NCS PDF/firmas/`).

## Licencia

© 2026 NCS Developer. NCS PDF es software libre: usted puede redistribuirlo y modificarlo bajo los términos de la
**GNU Affero General Public License, versión 3 o posterior** (ver [LICENSE](LICENSE)).
Usa [MuPDF](https://mupdf.com) de Artifex (AGPL-3.0). Avisos de terceros en
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) (el codificador de JPG, `jpeg-encoder`, lleva código del Independent JPEG
Group: este software se basa en parte en el trabajo del Independent JPEG Group).
