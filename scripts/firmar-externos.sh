#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 NCS Developer
#
# Baja los instaladores de Windows y Linux que compiló el CI (workflow «compilar») y los firma para el actualizador con
# la clave del proyecto, que nunca sale de esta máquina. No publica nada.
# Uso: bash scripts/firmar-externos.sh <id de la ejecución del CI> <carpeta destino>
# Deja en la carpeta NCS-PDF_<v>_x64-setup.exe, NCS-PDF_<v>_amd64.AppImage y NCS-PDF_<v>_aarch64.AppImage, cada uno con su .sig, verificados con la
# pubkey de tauri.conf.json. Después: node scripts/latest-json.mjs <v> <mac.tar.gz> <.sig> <.exe> <.sig> <.AppImage> <.sig> [notas]
set -euo pipefail
raiz="$(cd "$(dirname "$0")/.." && pwd)"
cd "$raiz"
source scripts/entorno.sh

[[ $# -eq 2 ]] || { echo "Uso: bash scripts/firmar-externos.sh <id de ejecución> <carpeta destino>" >&2; exit 1; }
ejecucion="$1"
destino="$(mkdir -p "$2" && cd "$2" && pwd)"
clave="$HOME/.config/ncs-pdf/actualizador.key"
[[ -f "$clave" ]] || { echo "No está la clave del actualizador ($clave)." >&2; exit 1; }
version="$(node -p 'require("./app/src-tauri/tauri.conf.json").version')"

crudo="$(mktemp -d)"
trap 'rm -rf "$crudo"' EXIT
echo "→ Artefactos de la ejecución $ejecucion"
gh run download "$ejecucion" --dir "$crudo"

# Nombre de compilación → nombre de publicación (sin espacios, con la versión de tauri.conf.json).
copiar() {
  local origen nombre
  origen="$(find "$crudo" -type f -name "$1" | head -n 1)"
  nombre="$2"
  [[ -n "$origen" ]] || { echo "No vino $1 (¿otra versión? tauri.conf.json dice $version)." >&2; exit 1; }
  cp "$origen" "$destino/$nombre"
  echo "$destino/$nombre"
}
exe="$(copiar "NCS PDF_${version}_x64-setup.exe" "NCS-PDF_${version}_x64-setup.exe")"
appimage="$(copiar "NCS PDF_${version}_amd64.AppImage" "NCS-PDF_${version}_amd64.AppImage")"
appimage_arm="$(copiar "NCS PDF_${version}_aarch64.AppImage" "NCS-PDF_${version}_aarch64.AppImage")"
chmod +x "$appimage" "$appimage_arm"

echo "→ Firma del actualizador"
(
  set +x
  TAURI_SIGNING_PRIVATE_KEY_PATH="$clave"
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(security find-generic-password -a ncs-pdf -s "NCS PDF actualizador" -w)"
  export TAURI_SIGNING_PRIVATE_KEY_PATH TAURI_SIGNING_PRIVATE_KEY_PASSWORD
  cd app
  for f in "$exe" "$appimage" "$appimage_arm"; do
    rm -f "$f.sig"
    # --app-version: la firma lleva la versión adentro (requireSignedVersion); sin ella la app la rechaza.
    npx tauri signer sign --app-version "$version" "$f" > /dev/null
    [[ -s "$f.sig" ]] || { echo "No se generó $f.sig" >&2; exit 1; }
  done
)

echo "→ Verificación con la pubkey del proyecto"
NCS_PDF_ARTEFACTOS="$destino" cargo test -p ncs-pdf-app --quiet artefactos_empaquetados_verifican -- --nocapture
(cd "$destino" && shasum -a 256 "$(basename "$exe")" "$(basename "$appimage")" "$(basename "$appimage_arm")")
echo "Listo."
