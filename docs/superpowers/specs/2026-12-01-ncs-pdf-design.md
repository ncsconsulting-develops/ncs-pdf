# NCS PDF — Diseño (2026-12-01)

> Nombre provisional: **NCS PDF** (repo `ncs-pdf`). Se puede cambiar antes de la primera publicación.

## 1. Intención

Nico quiere un programa de PDF propio, al estilo de Foxit, para **no depender de licencias ni de software
comercial de terceros** (Foxit, Adobe). **No se cobra**: es **gratuito y de código abierto**, publicado bajo la
marca **NCS Developer**. El uso principal es el suyo del día a día (firmar contratos, armar y desarmar PDF,
convertir), pero cualquiera puede bajarlo y usarlo.

Éxito = Nico deja de abrir Foxit/Adobe para firmar, juntar, separar y convertir, y los PDF firmados con
certificado salen **válidos al abrirlos en Adobe Acrobat Reader** de la otra parte.

## 2. Objetivos (versión 1)

1. **Leer**: abrir PDF, miniaturas, zoom, búsqueda de texto, varias pestañas, arrastrar y soltar archivos.
2. **Imprimir**: con el diálogo de impresión del sistema (impresora, rango, copias, a doble cara).
3. **Organizar**: juntar varios PDF, separar por páginas o rangos, reordenar, rotar y borrar páginas.
4. **Convertir desde PDF**: a Word (.docx), a imágenes (PNG/JPG, una por página) y a texto (.txt).
5. **Convertir a PDF**: desde Word, Excel, PowerPoint, OpenDocument, RTF e imágenes (PNG/JPG/HEIC/TIFF).
6. **Firmar visualmente**:
   - **Con el mouse/trackpad**: dibujar la firma en un lienzo y colocarla en la página.
   - **Con timbre de imagen**: subir la imagen de la firma o del timbre de la empresa (PNG con transparencia),
     guardarla en una biblioteca local y reutilizarla.
   - Mover, escalar y colocar en cualquier página; poner la fecha opcional junto a la firma.
   - **Lugar de la firma detectado** (2026-12-04): campos de firma del PDF, textos como «Firma», «Firma del
     trabajador», «p.p.», «Signature», y líneas `____` cerca de un nombre o RUT. Se marcan en la página y la firma
     se coloca ahí con un clic; colocarla a mano sigue siendo posible.
7. **Firma digital con certificado** (PAdES), con el **origen elegido por el usuario**:
   - Archivo **.p12 / .pfx** (con contraseña).
   - Certificados del **Llavero de macOS**.
   - **Token USB** vía **PKCS#11** (cualquier marca que traiga su biblioteca PKCS#11).
   - La firma digital puede llevar apariencia visible (la firma dibujada o el timbre) o ser invisible.
   - Sello de tiempo (TSA) opcional, con una URL configurable.
   - **Verificar** firmas de un PDF abierto: quién firmó, cuándo, y si el documento cambió después.
8. **Escribir y editar** (2026-12-04, pedido de Nico; el resultado es un PDF real, no una capa aparte):
   - Cuadros de texto nuevos: tipo de letra, tamaño, color, negrita/cursiva, alineación.
   - **Editar el texto existente** por párrafo (doble clic): se reemplaza el bloque en el contenido de la página
     con la letra original si el PDF la trae completa; si faltan caracteres, con la más parecida disponible. El
     texto se reacomoda dentro del bloque, no entre páginas.
   - Tapar (rectángulo de color de fondo), resaltar, subrayar, tachar, rectángulos, líneas y notas.
   - Al guardar, lo escrito y editado queda **en el contenido de la página** (cualquier lector lo ve igual y no
     se puede quitar como un comentario); resaltados y notas, como anotaciones estándar. Siempre en una copia
     salvo que se elija sobrescribir. Un PDF con firma digital no se edita (se avisa: invalidaría la firma).
9. **Cinta de herramientas al abrir un documento** (2026-12-04, pedido de Nico), al estilo de Acrobat/Foxit:
   - Pestañas por tarea arriba del documento: **Inicio** (ver, zoom, buscar, imprimir), **Organizar**, **Firmar**,
     **Editar**, **Convertir**. Cada pestaña muestra sus herramientas con ícono y nombre.
   - **Barra de propiedades contextual**: al elegir una herramienta o seleccionar un elemento aparecen sus opciones
     (letra, tamaño, color, alineación; grosor y color de línea; tamaño y fecha de la firma).
   - Atajos de teclado y menú del sistema con las mismas acciones; la última pestaña usada se recuerda.
   - Se construye en la etapa 3 y cada etapa siguiente suma sus herramientas; una pestaña sin herramientas todavía
     no se muestra (nada de botones que no hacen nada).
10. Interfaz en **español** (rioplatense/chileno neutro, como NCS Studio) e **inglés**.

## 3. Fuera de la versión 1 (no-objetivos)

- Rellenar formularios (AcroForm/XFA).
- OCR de documentos escaneados.
- Firma con servicios en línea (E-Sign, Acepta, FirmaGob…): la arquitectura de firmas deja un punto de
  conexión (§6.4) para sumarlos uno por uno más adelante, sin rehacer nada.
- **Windows y Linux**: se compila primero para Mac; el código no debe atarse a Mac salvo en los módulos de
  plataforma (Llavero, impresión), para que Windows sea un paso posterior.
- Cuentas, nube, sincronización.

## 4. Anti-objetivos (aunque funcione, sería un fracaso)

- **Que un documento salga de la computadora.** Nada de telemetría, analítica, nube ni conversiones en
  servidores. La única conexión de red permitida es: buscar actualizaciones, bajar el componente de conversión
  (§6.3) y el sello de tiempo si el usuario lo activa.
- **Firmas que se ven válidas en NCS PDF pero Adobe marca como rotas o inválidas.** La prueba de verdad es
  Adobe Acrobat Reader.
- **Que firmar o guardar modifique el original sin querer.** Por defecto se guarda una copia
  (`contrato-firmado.pdf`); sobrescribir es una elección explícita.
- **Dependencias comerciales o de pago**, o con licencias incompatibles con AGPL.
- Un instalador inflado: el instalador base no lleva LibreOffice (§6.3).

## 5. Restricciones

- **Licencia del proyecto: AGPL-3.0-or-later**, copyright «NCS Developer». Es la que exige MuPDF y además impide
  que un tercero cierre el programa. «Licencia NCS Developer» = marca y titular, no una licencia propia. Cada
  archivo fuente lleva cabecera SPDX. `THIRD-PARTY-NOTICES` con todas las dependencias y sus licencias.
- Dependencias: solo licencias compatibles con AGPL-3.0 (MIT, Apache-2.0, BSD, MPL-2.0, LGPL, GPL-3.0, AGPL-3.0).
  Verificación automática en CI (estilo `check-license-gates.mjs` de Studio).
- Sin claves, cuentas ni datos personales en el repositorio (el repo será público).
- **Compilar fuera de iCloud** (`~/ncs-build/ncs-pdf`): ver la lección 65 de Studio (firma rota dentro de iCloud).
- Firma del programa en Mac: **ad hoc** (`signingIdentity: "-"`) como Studio; sin notarización por ahora
  (aviso de Gatekeeper la primera vez).

## 6. Enfoques y decisiones

### 6.1 Enfoques considerados

| Enfoque | A favor | En contra |
|---|---|---|
| **A. Tauri 2 (Rust + interfaz web), MuPDF y LibreOffice** — **elegido por Nico** | Reutiliza la experiencia y el pipeline de NCS Studio (instaladores, actualizador, firma ad hoc). Interfaz rápida de diseñar. Mismo código para Windows después. | Enlazar MuPDF desde Rust cuesta algo al principio. |
| B. Swift nativo con PDFKit de Apple | Muy «Mac», leer e imprimir casi gratis. | Solo Mac; depende del motor de Apple (justo lo que se quiere evitar); PDFKit no firma digitalmente. |
| C. Qt/C++ con MuPDF | Sólido y multiplataforma. | Tecnología nueva para el estudio, nada reutilizable. |

Descartado: partir de un lector abierto existente (Okular, etc.): arrastra su arquitectura y su marca.

### 6.2 Pila (llamada del diseñador salvo donde se indica)

- **Tauri 2 + React 19 + Vite + TypeScript** en la interfaz, igual que NCS Studio (llamada mía, por reutilizar).
- **Rust** (edición 2024, workspace de crates como Studio).
- **MuPDF** (AGPL, Artifex) como motor: dibujar páginas, buscar texto, juntar/separar/rotar, insertar
  imágenes, guardar incremental, y **PDF → DOCX / imágenes / texto** (MuPDF trae escritor DOCX). Enlace vía el
  crate `mupdf` (mupdf-rs) o FFI propio si al crate le falta algo; MuPDF compilado estático.
- Las páginas se dibujan en Rust (MuPDF → imagen) y se muestran en la interfaz; se dibujan solo las visibles y
  a la resolución de pantalla (Retina), con caché.

### 6.3 Conversión a PDF (LibreOffice bajo demanda)

- Imágenes → PDF: con MuPDF, sin LibreOffice.
- Word/Excel/PowerPoint/OpenDocument/RTF → PDF: **LibreOffice en modo sin ventana** (`soffice --headless
  --convert-to pdf`).
- LibreOffice **no va en el instalador**: la primera vez que se pide una conversión de oficina, NCS PDF ofrece
  bajarlo (~300 MB) desde los servidores oficiales de LibreOffice, verifica su firma o suma de control y lo deja
  en `~/Library/Application Support/NCS PDF/libreoffice/`. Si ya está instalado en `/Applications`, se usa ese
  (llamada mía: mantiene el instalador chico).

### 6.4 Firmas

- **Visual** (mouse o timbre): se incrusta como imagen en el contenido de la página (no como anotación
  editable), en una copia del documento.
- **Digital**: **PAdES Baseline B-B** (y **B-T** si hay sello de tiempo), `SubFilter ETSI.CAdES.detached`,
  SHA-256, firma en **guardado incremental** para no invalidar firmas anteriores (varias personas pueden firmar
  el mismo contrato en orden).
- Origen de la clave detrás de una interfaz común `Firmante` (obtener certificado y cadena; firmar un hash):
  - `ArchivoP12` (crates RustCrypto o OpenSSL).
  - `LlaveroMac` (Security.framework: la clave privada **no sale** del Llavero; macOS pide permiso).
  - `TokenPkcs11` (crate `cryptoki`; el usuario indica la biblioteca `.dylib` del token o se detectan las
    rutas habituales).
  - Futuro: un `Firmante` por servicio en línea.
- **Verificar**: lista de firmas del documento con firmante, fecha, integridad (¿cambió después?) y estado de
  confianza del certificado (cadena contra el Llavero del sistema).
- La biblioteca de firmas dibujadas y timbres vive en `~/Library/Application Support/NCS PDF/firmas/`, nunca
  se envía a ningún lado. Las contraseñas de .p12 y PIN de token **no se guardan**.

### 6.5 Impresión

- Diálogo de impresión **nativo del sistema**, alimentado con las páginas que dibuja MuPDF (en Mac,
  `NSPrintOperation` desde el módulo de plataforma). Detalles al constructor.

### 6.6 Distribución y actualizaciones

- Repositorio **público en GitHub** (organización por definir, ver §8), releases ahí mismo.
- Actualizador de Tauri con **clave minisign nueva y propia** (no la de Studio) y `latest.json` en las releases
  de GitHub. La clave privada fuera del repo.
- Primero Mac Apple Silicon (`aarch64`); Intel si sale sin costo extra (llamada del constructor).
- Ventana «Acerca de» con versión, licencia AGPL, enlace al código fuente (lo exige AGPL) y avisos de terceros.

## 7. Calidad y pruebas

- Corpus de PDF de prueba en el repo (generados o con licencia libre): con firmas previas, cifrados con
  contraseña, escaneados, grandes (500+ páginas), formularios, PDF/A.
- Pruebas automáticas: juntar/separar conservan páginas y contenido; conversiones producen archivos que se
  abren; firma digital validada con una herramienta independiente (p. ej. `pyHanko validate` o `qpdf`+OpenSSL en
  CI) y **prueba manual en Adobe Acrobat Reader** antes de cada versión.
- Un PDF con contraseña de apertura: se pide la contraseña y se abre; con restricciones de edición, se avisa.
- Rendimiento: abrir un PDF de 500 páginas y mostrar la primera en < 1 s en un Mac Apple Silicon.

## 8. Decisiones (revisión del constructor, 2026-12-01)

### De Nico («dale con todo»)
- **Los tres orígenes de certificado** (.p12, Llavero, token PKCS#11) entran en la v1. No se sabe aún qué
  certificado/emisor usa Nico: se prueba con certificados de prueba propios (CA de prueba generada en CI) y, en
  cuanto Nico pase uno real, con ese.
- **PDF → Word básico** (escritor DOCX de MuPDF): texto e imágenes, maquetación aproximada. Aceptado para la v1.
- **Nombre: NCS PDF.** Repo público en la organización de GitHub **`ncsconsulting-develops`** (`ncs-pdf`).
  **Nada se publica** (repo, releases) sin el OK explícito de Nico en ese momento.
- Identificador del paquete: `com.ncsdeveloper.pdf` (llamada mía; difícil de cambiar después).

### Llamadas mías
- **«Válido en Adobe»** = Adobe confirma que el documento **no cambió desde la firma** y muestra el firmante.
  El visto verde depende de que el emisor esté en la lista de confianza de Adobe (AATL), algo fuera de nuestro
  alcance; se documenta en la ayuda. Para evitar el aviso «LTV no habilitado», la v1 apunta a **PAdES B-LT**
  (incrusta cadena, OCSP/CRL en un DSS) cuando la información de revocación esté disponible; si no, B-T/B-B con
  aviso. Prueba de versión: Adobe Reader no debe marcar el documento como alterado ni la firma como inválida.
- **Firma visual sobre un PDF ya firmado digitalmente**: no se toca el contenido de las páginas; la imagen va
  como anotación de sello en un **guardado incremental** (no invalida firmas anteriores) y se avisa. En PDF sin
  firmas, se incrusta en el contenido (§6.4).
- **Entrega por etapas**, cada una usable: (1) lector + impresión, (2) organizar páginas, (3) cinta de herramientas +
  firma visual con lugar de firma detectado, (4) firma digital + verificación, (5) escribir y editar, (6) conversiones,
  (7) terminación (inglés, actualizador, rendimiento). Prioridad de Nico (2026-12-04): asegurar la firma
  (visual y digital) y poder escribir y editar con resultado de PDF real. Etapas 1 y 2 hechas.
- **Lista cerrada** (2026-12-04): las ideas nuevas no entran a la etapa en curso; van a `docs/ideas-1.1.md` y se
  revisan al cerrar cada etapa. Cada etapa: plan → construcción con pruebas → revisión independiente →
  instalador en el Mac de Nico.
- **No se copia código de NCS Studio** (es de pago y cerrado): se reutilizan la experiencia, las lecciones y los
  plugins oficiales de Tauri (actualizador, diálogos); los scripts necesarios se escriben de nuevo en este repo.

## 9. Lo que queda al constructor

- Estructura de crates y de la interfaz, diseño visual (con revisión de Fabiola, `12-diseno-ux-ui`).
- Cómo enlazar MuPDF (crate o FFI propio) y cómo implementar PAdES (crates disponibles vs. propio).
- Detalles del diálogo de impresión y de la descarga de LibreOffice.
