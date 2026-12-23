#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 NCS Developer
#
# Compila NCS PDF para macOS: verifica licencias y pruebas, arma la .app y el .dmg y, si la clave del actualizador está
# en esta máquina, los archivos firmados del actualizador y su latest.json (no publica nada).
# Si el Llavero tiene un certificado «Developer ID Application», la .app y el .dmg se firman con él y Apple los notariza
# (credenciales en el Llavero: ver README → «Firma de Apple y notarización»); si no, la firma es ad hoc.
# Uso: bash scripts/empaquetar.sh               (Apple Silicon)
#      ARQ=x86_64 bash scripts/empaquetar.sh    (Mac Intel)
set -euo pipefail
raiz="$(cd "$(dirname "$0")/.." && pwd)"
cd "$raiz"
source scripts/entorno.sh
arq="${ARQ:-aarch64}"
case "$arq" in
  aarch64) destino=(); salida_cargo="$CARGO_TARGET_DIR/release" ;;
  x86_64) destino=(--target x86_64-apple-darwin); salida_cargo="$CARGO_TARGET_DIR/x86_64-apple-darwin/release" ;;
  *) echo "ARQ debe ser aarch64 o x86_64 (dice «$arq»)." >&2; exit 1 ;;
esac
export RUSTFLAGS="--remap-path-prefix=$HOME=~"

echo "→ Avisos de terceros y licencias"
(cd app && npm ci --silent && npm run --silent licencias)
cargo deny check licenses

echo "→ Pruebas"
cargo test --workspace --quiet ${destino[@]+"${destino[@]}"}
(cd app && npx vitest run)
node --test scripts/latest-json.test.mjs

echo "→ Identidad de Apple"
identidad="$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: .*\)"$/\1/p' | head -1)"
if [[ -n "$identidad" ]]; then
  equipo="${identidad##*(}"; equipo="${equipo%)}"
  # Cuenta de Apple (atributo «acct») del ítem del Llavero; la contraseña específica para apps no sale de él hasta el
  # subshell de la compilación.
  apple_id="$(security find-generic-password -s "NCS PDF notarización" 2>/dev/null | sed -n 's/.*"acct"<blob>="\(.*\)"$/\1/p')"
  if [[ -z "$apple_id" ]] || ! xcrun notarytool history --keychain-profile "ncs-pdf-notarizacion" >/dev/null 2>&1; then
    echo "Hay un certificado Developer ID pero falta el ítem «NCS PDF notarización» o el perfil «ncs-pdf-notarizacion» (README)." >&2
    exit 1
  fi
  echo "Firma: $identidad; notarización con la cuenta del equipo $equipo"
  firma=(--config "{\"bundle\":{\"macOS\":{\"signingIdentity\":\"$identidad\"}}}")
else
  echo "AVISO: no hay certificado «Developer ID Application» en el Llavero: firma ad hoc, sin notarizar."
  firma=()
fi

# Credenciales de Apple solo en el entorno del subshell que las usa.
con_apple() {
  if [[ -n "$identidad" ]]; then
    APPLE_SIGNING_IDENTITY="$identidad"
    APPLE_ID="$apple_id"
    APPLE_TEAM_ID="$equipo"
    APPLE_PASSWORD="$(security find-generic-password -s "NCS PDF notarización" -w)"
    export APPLE_SIGNING_IDENTITY APPLE_ID APPLE_TEAM_ID APPLE_PASSWORD
  fi
  "$@"
}

echo "→ Compilación"
bundle="$salida_cargo/bundle"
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
    cd app && con_apple npx tauri build ${destino[@]+"${destino[@]}"} ${firma[@]+"${firma[@]}"}
  )
else
  echo "AVISO: no está la clave del actualizador ($clave): se compila sin los archivos del actualizador."
  (set +x; cd app && con_apple npx tauri build ${destino[@]+"${destino[@]}"} --config '{"bundle":{"createUpdaterArtifacts":false}}' ${firma[@]+"${firma[@]}"})
fi

app="$bundle/macos/NCS PDF.app"
echo "→ Firma"
codesign --verify --deep --strict --verbose=2 "$app"
dmg="$(ls -1 "$bundle/dmg/"*.dmg | head -1)"
echo "$dmg"
if [[ -n "$identidad" ]]; then
  echo "→ Notarización del .dmg"
  # Tauri ya notarizó y engrapó la .app (y con ella el .app.tar.gz del actualizador); falta el .dmg que la contiene.
  codesign --force --sign "$identidad" --timestamp "$dmg"
  # Con el perfil de notarytool (README): la contraseña no aparece en la línea de comandos (`ps`).
  xcrun notarytool submit "$dmg" --keychain-profile "ncs-pdf-notarizacion" --wait
  xcrun stapler staple "$dmg"
  echo "→ Gatekeeper"
  xcrun stapler validate "$app"
  xcrun stapler validate "$dmg"
  spctl --assess --type execute --verbose=2 "$app" 2>&1 | tee /dev/stderr | grep -q "source=Notarized Developer ID"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg" 2>&1 | tee /dev/stderr | grep -q "source=Notarized Developer ID"
fi

if [[ -f "$clave" ]]; then
  echo "→ Actualizador (sin publicar)"
  version="$(node -p 'require("./app/src-tauri/tauri.conf.json").version')"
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
