#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 NCS Developer
#
# Regenera las letras incluidas (crates/ncs-pdf-core/fuentes/): Noto Sans y Noto Serif (OFL-1.1, sin nombre reservado)
# recortadas a los caracteres de WinAnsi (Latin-1 + — – “ ” ‘ ’ € … •), sin hinting ni tablas de composición.
# Necesita fonttools (pyftsubset) y red para bajar los originales. Uso: bash scripts/fuentes.sh
set -euo pipefail
raiz="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
unicodes="U+0020-007E,U+00A0-00FF,U+0152-0153,U+0160-0161,U+0178,U+017D-017E,U+0192,U+02C6,U+02DC,U+2013-2014,U+2018-201A,U+201C-201E,U+2020-2022,U+2026,U+2030,U+2039-203A,U+20AC,U+2122"
for fam in NotoSans NotoSerif; do
  for estilo in Regular Bold Italic BoldItalic; do
    curl -sSfL -o "$tmp/$fam-$estilo.ttf" "https://github.com/notofonts/notofonts.github.io/raw/main/fonts/$fam/unhinted/ttf/$fam-$estilo.ttf"
    pyftsubset "$tmp/$fam-$estilo.ttf" --unicodes="$unicodes" --layout-features='' --no-hinting --desubroutinize \
      --name-IDs='*' --output-file="$raiz/crates/ncs-pdf-core/fuentes/$fam-$estilo.ttf"
  done
done
curl -sSfL -o "$raiz/crates/ncs-pdf-core/fuentes/OFL.txt" https://raw.githubusercontent.com/notofonts/latin-greek-cyrillic/main/OFL.txt
echo "Listo."
