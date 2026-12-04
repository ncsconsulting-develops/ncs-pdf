#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 NCS Developer
#
# Compila NCS PDF para macOS: verifica licencias y pruebas, arma la .app y el .dmg (firma ad hoc) y, si la clave del
# actualizador está en esta máquina, los archivos firmados del actualizador y su latest.json (no publica nada).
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
node --test scripts/latest-json.test.mjs

echo "→ Compilación"
bundle="$CARGO_TARGET_DIR/release/bundle"
actualizacion="$bundle/actualizacion"
clave="$HOME/.config/ncs-pdf/actualizador.key"
rm -rf "$actualizacion" "$bundle/macos/"*.app.tar.gz "$bundle/macos/"*.app.tar.gz.sig
if [[ -f "$clave" ]]; then
  # A `tauri build` se le pasa la RUTA de la clave (para `build` y `bundle`, TAURI_SIGNING_PRIVATE_KEY acepta una ruta;
  # TAURI_SIGNING_PRIVATE_KEY_PATH solo lo lee `tauri signer sign`): el contenido de la clave no pasa por este script.
  # La contraseña (del Llavero) va solo al entorno de este subshell: ni eco ni `set -x`.
  (
    set +x
    TAURI_SIGNING_PRIVATE_KEY="$clave"
    TAURI_SIGNING_PRIVATE_KEY_PATH="$clave"
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(security find-generic-password -a ncs-pdf -s "NCS PDF actualizador" -w)"
    export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PATH TAURI_SIGNING_PRIVATE_KEY_PASSWORD
    cd app && npx tauri build
  )
else
  echo "AVISO: no está la clave del actualizador ($clave): se compila sin los archivos del actualizador."
  (cd app && npx tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}')
fi

app="$bundle/macos/NCS PDF.app"
echo "→ Firma"
codesign --verify --deep --strict --verbose=2 "$app"
ls -1 "$bundle/dmg/"*.dmg

if [[ -f "$clave" ]]; then
  echo "→ Actualizador (sin publicar)"
  version="$(node -p 'require("./app/src-tauri/tauri.conf.json").version')"
  case "$(uname -m)" in
    arm64 | aarch64) arq=aarch64 ;;
    x86_64) arq=x86_64 ;;
    *) echo "arquitectura no prevista: $(uname -m)" >&2; exit 1 ;;
  esac
  nombre="NCS-PDF_${version}_${arq}.app.tar.gz"
  mkdir -p "$actualizacion"
  cp "$bundle/macos/NCS PDF.app.tar.gz" "$actualizacion/$nombre"
  cp "$bundle/macos/NCS PDF.app.tar.gz.sig" "$actualizacion/$nombre.sig"
  node scripts/latest-json.mjs "$version" "$actualizacion/$nombre" "$actualizacion/$nombre.sig"
  ls -1 "$actualizacion"

  echo "→ Verificación de lo recién empaquetado"
  # Después de compilar (no antes): el artefacto de esta compilación verifica con la pubkey de tauri.conf.json, una firma
  # ajena no, y la clave del proyecto (por ruta; contraseña del Llavero) firma algo que verifica.
  NCS_PDF_PROBAR_CLAVE=1 NCS_PDF_ARTEFACTOS="$actualizacion" \
    cargo test -p ncs-pdf-app --quiet actualizador -- --nocapture --test-threads=1
fi
echo "Listo."
