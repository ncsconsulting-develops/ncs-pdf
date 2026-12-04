#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 NCS Developer
#
# Regenera el corpus de PDF de prueba (crates/ncs-pdf-core/tests/corpus/, ver su LEEME.md).
# Uso: scripts/corpus.sh   (desde la raíz del repo; necesita qpdf, LibreOffice, openssl y python3)
#
# - indice, girado, formulario, escaneado (y la base de los demás): generadores de las pruebas (humo.rs, ignorada).
# - cifrado: qpdf, AES-256, contraseña de apertura «prueba».
# - restringido: qpdf, AES-256, sin contraseña de apertura, sin permiso de modificar, copiar ni anotar.
# - firmado: firma PAdES B-B visible con la PKI de prueba (ncs-pdf-firma/tests/corpus.rs, ignorada).
# - pdfa: LibreOffice, PDF/A-2b, desde un documento .fodt escrito aquí.
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RAIZ"
# shellcheck source=/dev/null
source scripts/entorno.sh

CORPUS="$RAIZ/crates/ncs-pdf-core/tests/corpus"
QPDF="$(command -v qpdf || echo /opt/homebrew/bin/qpdf)"
SOFFICE="/Applications/LibreOffice.app/Contents/MacOS/soffice"
command -v "$SOFFICE" >/dev/null 2>&1 || SOFFICE="$(command -v soffice)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$CORPUS"

echo "› generadores de las pruebas"
NCS_CORPUS_SALIDA="$CORPUS" cargo test -q -p ncs-pdf-core --test humo -- --ignored --exact generar_corpus
mv "$CORPUS/base.pdf" "$TMP/base.pdf"

echo "› qpdf: cifrado y restringido"
"$QPDF" --encrypt --user-password=prueba --owner-password=propietario-cifrado --bits=256 -- \
  "$TMP/base.pdf" "$CORPUS/cifrado.pdf"
"$QPDF" --encrypt --user-password= --owner-password=propietario-restringido --bits=256 \
  --modify=none --extract=n --annotate=n --form=n --assemble=n -- \
  "$TMP/base.pdf" "$CORPUS/restringido.pdf"

echo "› firma digital con la PKI de prueba"
NCS_CORPUS_BASE="$TMP/base.pdf" NCS_CORPUS_FIRMADO="$CORPUS/firmado.pdf" \
  cargo test -q -p ncs-pdf-firma --test corpus -- --ignored --exact generar_firmado

echo "› LibreOffice: PDF/A-2b"
cat >"$TMP/pdfa.fodt" <<'FODT'
<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
  xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
  xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"
  xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"
  xmlns:dc="http://purl.org/dc/elements/1.1/"
  xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0"
  office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.text">
 <office:meta><dc:title>Política de conservación de documentos</dc:title></office:meta>
 <office:automatic-styles>
  <style:style style:name="Salto" style:family="paragraph" style:parent-style-name="Heading_20_1">
   <style:paragraph-properties fo:break-before="page"/>
  </style:style>
 </office:automatic-styles>
 <office:body>
  <office:text>
   <text:h text:style-name="Heading_20_1" text:outline-level="1">Política de conservación</text:h>
   <text:p>Este documento de prueba de NCS PDF se exporta como PDF/A-2b para comprobar que un archivo pensado para
   la conservación a largo plazo se abre, se busca, se junta, se firma y se convierte sin perder nada.</text:p>
   <text:p>Las letras van incrustadas y los colores, con su perfil: así lo exige la norma ISO 19005-2.</text:p>
   <text:h text:style-name="Salto" text:outline-level="1">Plazos</text:h>
   <text:p>Los contratos se guardan diez años; las boletas, seis. Año, señal, pingüino y acción: acentos y eñes.</text:p>
  </office:text>
 </office:body>
</office:document>
FODT
"$SOFFICE" -env:UserInstallation="file://$TMP/perfil" --headless --norestore \
  --convert-to 'pdf:writer_pdf_Export:{"SelectPdfVersion":{"type":"long","value":"2"}}' \
  --outdir "$TMP" "$TMP/pdfa.fodt" >/dev/null
mv "$TMP/pdfa.pdf" "$CORPUS/pdfa.pdf"

echo "› qpdf --check"
for f in "$CORPUS"/*.pdf; do
  pw=()
  [[ "$(basename "$f")" == cifrado.pdf ]] && pw=(--password=prueba)
  "$QPDF" "${pw[@]+"${pw[@]}"}" --check "$f" >/dev/null || { echo "qpdf --check falló: $f" >&2; exit 1; }
done
ls -l "$CORPUS"
