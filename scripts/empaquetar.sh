#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 NCS Developer
#
# Compila NCS PDF para macOS: verifica licencias y pruebas, arma la .app y el .dmg (firma ad hoc).
# Uso: bash scripts/empaquetar.sh
set -euo pipefail
raiz="$(cd "$(dirname "$0")/.." && pwd)"
cd "$raiz"
source scripts/entorno.sh
export RUSTFLAGS="--remap-path-prefix=$HOME=~"

echo "→ Avisos de terceros y licencias"
(cd app && npm ci --silent && npm run --silent licencias)
cargo deny check licenses

echo "→ Pruebas"
cargo test --workspace --quiet
(cd app && npx vitest run)

echo "→ Compilación"
(cd app && npx tauri build)

app="$CARGO_TARGET_DIR/release/bundle/macos/NCS PDF.app"
echo "→ Firma"
codesign --verify --deep --strict --verbose=2 "$app"
ls -1 "$CARGO_TARGET_DIR/release/bundle/dmg/"*.dmg
echo "Listo."
