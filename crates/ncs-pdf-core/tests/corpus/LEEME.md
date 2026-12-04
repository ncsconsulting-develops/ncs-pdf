# Corpus de PDF de prueba

PDF chicos para la prueba de humo (`crates/ncs-pdf-core/tests/humo.rs`): cada uno pasa por todas las funciones del
motor. Los genera `scripts/corpus.sh` (desde la raíz del repo; necesita qpdf, LibreOffice, openssl y python3) y se
guardan en el repo tal como salieron: no hace falta regenerarlos para correr las pruebas.

## Origen y licencia

Todos los archivos son de **NCS Developer**: generados por nuestros propios programas y scripts a partir de textos
escritos para esto, sin contenido de terceros. Se distribuyen bajo la licencia del repositorio (AGPL-3.0-or-later) y,
además, se dedican al dominio público con **CC0 1.0**: se pueden usar para cualquier cosa, sin condiciones.
La única pieza ajena es la letra Liberation Serif incrustada (en subconjunto) en `pdfa.pdf` por LibreOffice, bajo la
SIL Open Font License 1.1, que permite incrustarla.

## Archivos

| Archivo | Qué es | Cómo se hizo |
| --- | --- | --- |
| `firmado.pdf` | 3 páginas con texto y una **firma digital PAdES B-B** visible (campo «Firma 1», página 1) | `ncs-pdf-firma/tests/corpus.rs` (prueba ignorada `generar_firmado`): firma la base con NCS PDF y el certificado RSA 2048 «José Pérez Prueba» de la PKI de prueba desechable (`tests/common` de `ncs-pdf-firma` y `scripts/pki-prueba.py`), sin sello de tiempo. La firma es válida (pdfsig: «Signature is Valid»), pero el emisor no es de confianza: la raíz de prueba se borra al terminar y ninguna clave queda en el repo. |
| `cifrado.pdf` | La base cifrada con AES-256, **contraseña de apertura `prueba`** | `qpdf --encrypt --user-password=prueba --owner-password=propietario-cifrado --bits=256` |
| `restringido.pdf` | La base cifrada con AES-256 **sin contraseña de apertura**, sin permiso de modificar, copiar, anotar, llenar formularios ni armar páginas (`/P -1340`) | `qpdf --encrypt --user-password= --owner-password=propietario-restringido --bits=256 --modify=none --extract=n --annotate=n --form=n --assemble=n` |
| `escaneado.pdf` | 2 páginas que son **solo una imagen** cada una (sin texto) | `humo.rs` (prueba ignorada `generar_corpus`): dos páginas con texto dibujadas por el motor a PNG y vueltas a armar con «imágenes a PDF» (`imagenes_a_pdf`) |
| `formulario.pdf` | 1 página con un **AcroForm**: campos de texto «nombre» (con valor) y «rut» (vacío), casilla «acepta» y un **campo de firma vacío** «Firma solicitante» | `generar_corpus` con `common::pdf_formulario()` |
| `pdfa.pdf` | 2 páginas, **PDF/A-2b**, con letras incrustadas, acentos y eñes, e índice (dos títulos) | LibreOffice (`soffice --headless --convert-to 'pdf:writer_pdf_Export:{"SelectPdfVersion":{"type":"long","value":"2"}}'`, con un perfil temporal) desde un `.fodt` que escribe el script |
| `girado.pdf` | 2 páginas con **`/Rotate` 90 y 270** | `generar_corpus` con `common::pdf_paginas_giradas()` |
| `indice.pdf` | 3 páginas con **marcadores** («Uno», «Dos» con hijo «Dos.a») | `generar_corpus` con `common::pdf_con_indice()` |

La **base** de `firmado`, `cifrado` y `restringido` es un contrato de 3 páginas («Contrato de arriendo», «Cláusula
segunda: el arriendo se paga el día 5», «Firma del arrendatario») hecho con `common::pdf_con_texto()`; el script la
borra al terminar.

El PDF de **500 páginas** no se guarda: `humo_500_paginas` lo genera al correr. El de 500 páginas con fotos y letras
incrustadas de la prueba de rendimiento (`tests/rendimiento.rs`) también se arma al correr, con LibreOffice.

Regenerar cambia los bytes (las claves de la PKI y el cifrado son aleatorios); las pruebas no dependen de ellos.
`corpus_completo_y_chico` comprueba que estén todos, que cada uno pese menos de 200 KB y que pasen `qpdf --check`.
