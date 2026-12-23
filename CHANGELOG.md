# Historial de versiones · Version history

Cada versión publicada tiene su release en GitHub (`v<versión>`) con el instalador, el paquete de actualización
firmado y su `latest.json`. Las mismas copias están en https://www.ncsconsulting.cl/pdf.php.

Each published version has its GitHub release (`v<version>`) with the installer, the signed update package and its
`latest.json`. The same copies are at https://www.ncsconsulting.cl/pdf.php.

## 0.2.2 — 2026-12-23

- **macOS Intel:** instalador para Mac con procesador Intel (macOS 12 o posterior), firmado y notarizado por Apple.
- **Linux ARM64:** AppImage para equipos ARM; la firma con token USB busca las bibliotecas en las rutas de ARM64.
- **Windows:** los atajos del menú ya funcionan (`Ctrl+F`, `Ctrl+P`, `Ctrl+O`, `Ctrl+Z`, zoom y los demás). Antes
  `Ctrl+F` abría el buscador de Edge, `Ctrl+P` imprimía la ventana en vez del documento y `F5` cerraba los documentos
  abiertos.
- macOS con Apple Silicon y Linux x86_64: sin cambios de funciones.

- **macOS Intel:** installer for Intel Macs (macOS 12 or later), signed and notarized by Apple.
- **Linux ARM64:** AppImage for ARM computers; USB token signing looks for libraries in the ARM64 paths.
- **Windows:** menu shortcuts now work (`Ctrl+F`, `Ctrl+P`, `Ctrl+O`, `Ctrl+Z`, zoom and the rest). Previously `Ctrl+F`
  opened the Edge find bar, `Ctrl+P` printed the window instead of the document, and `F5` closed the open documents.
- macOS on Apple Silicon and Linux x86_64: no feature changes.

## 0.2.1 — 2026-12-07

- macOS: la app y el instalador van firmados con el certificado Developer ID de NCS y **notarizados por Apple**; macOS
  ya no avisa «desarrollador no identificado» al abrirla.
- Windows y Linux: sin cambios.

- macOS: the app and the installer are signed with NCS's Developer ID certificate and **notarized by Apple**; macOS no
  longer warns about an "unidentified developer" when opening it.
- Windows and Linux: no changes.

## 0.2.0 — 2026-12-05

Ahora también para **Windows 10/11** (64 bits, instalador) y **Linux** (x86_64, AppImage).

- En Windows y Linux se imprime con el diálogo del sistema, se abre un PDF con doble clic (si la app ya está abierta,
  llega a la misma ventana) y los atajos se muestran como Ctrl+….
- Convertir documentos de oficina usa el LibreOffice instalado; si falta, la app indica dónde bajarlo.
- Firma digital con .p12/.pfx o token USB; la firma con el Llavero y la conversión de HEIC siguen siendo solo de macOS.
- macOS: sin cambios visibles.

Now also for **Windows 10/11** (64-bit, installer) and **Linux** (x86_64, AppImage).

- On Windows and Linux you print with the system dialog, open a PDF by double-clicking it (if the app is already open,
  it goes to the same window), and shortcuts show as Ctrl+….
- Converting office documents uses the installed LibreOffice; if it is missing, the app tells you where to get it.
- Digital signature with a .p12/.pfx file or a USB token; Keychain signing and HEIC conversion remain macOS-only.
- macOS: no visible changes.

## 0.1.0 — 2026-12-04

Primera versión pública. macOS 12 o posterior, Apple Silicon.

- **Leer e imprimir**: visor rápido (un PDF de 500 páginas muestra la primera en ~0,1 s), miniaturas, índice,
  búsqueda, pestañas, archivos recientes, PDF con contraseña.
- **Organizar páginas**: juntar, separar, reordenar, rotar y borrar.
- **Firma visual**: dibujada o con un timbre de imagen, con detección del lugar de firma.
- **Firma digital** PAdES (B-B, B-T y B-LT) con certificado .p12/.pfx, Llavero de macOS o token USB (PKCS#11);
  verificación de firmas existentes.
- **Escribir y editar**: cuadros de texto, editar el texto existente, tapar (borrando de verdad lo de debajo),
  resaltar, subrayar, tachar, formas y notas. Siempre en una copia.
- **Convertir**: PDF a Word, a imágenes (PNG/JPG) y a texto; imágenes (incluido HEIC) y documentos de oficina a PDF
  (estos últimos con LibreOffice, que la app ofrece descargar verificado).
- **Español e inglés**, a elección en el menú NCS PDF → Idioma.
- **Actualizaciones firmadas**: la app avisa cuando hay una versión nueva (se puede apagar en «Acerca de»).

First public version. macOS 12 or later, Apple Silicon.

- **Read and print**: fast viewer (a 500-page PDF shows its first page in ~0.1 s), thumbnails, outline, search, tabs,
  recent files, password-protected PDFs.
- **Organize pages**: merge, split, reorder, rotate and delete.
- **Visual signature**: drawn or from an image stamp, with signature-field detection.
- **Digital signature** PAdES (B-B, B-T and B-LT) with a .p12/.pfx certificate, the macOS Keychain or a USB token
  (PKCS#11); verification of existing signatures.
- **Write and edit**: text boxes, edit existing text, redact (truly removing what lies underneath), highlight,
  underline, strikeout, shapes and notes. Always on a copy.
- **Convert**: PDF to Word, images (PNG/JPG) and text; images (HEIC included) and office documents to PDF (the
  latter through LibreOffice, which the app offers to download and verify).
- **Spanish and English**, selectable in the NCS PDF → Language menu.
- **Signed updates**: the app tells you when a new version is out (can be turned off in “About”).
