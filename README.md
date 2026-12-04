# NCS PDF

Programa de escritorio libre y gratuito para leer, imprimir, organizar, firmar y convertir PDF.
Hecho por **NCS Developer**, sin depender de software comercial.

> Estado: en construcción. Listas: etapa 1 (lector e impresión), etapa 2 (organizar páginas), etapa 3 (cinta de
> herramientas y firma visual), etapa 4 (firma digital con certificado y verificación) y etapa 5 (escribir y editar).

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

La app está firmada ad hoc y sin notarizar: la primera vez, clic derecho → Abrir.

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

## Privacidad

NCS PDF no envía sus documentos a ningún lado: no tiene telemetría, analítica ni nube. La firma digital solo se
conecta a la TSA y a los servidores de revocación que usted configure (se envía un resumen, nunca el documento). Las firmas y timbres que
guarde quedan solo en esta computadora (`~/Library/Application Support/NCS PDF/firmas/`).

## Licencia

© 2026 NCS Developer. NCS PDF es software libre: puedes redistribuirlo y modificarlo bajo los términos de la
**GNU Affero General Public License, versión 3 o posterior** (ver [LICENSE](LICENSE)).
Usa [MuPDF](https://mupdf.com) de Artifex (AGPL-3.0). Avisos de terceros en
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
