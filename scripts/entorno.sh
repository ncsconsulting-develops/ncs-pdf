# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 NCS Developer
# Uso: source scripts/entorno.sh
# Compila fuera de iCloud: dentro de una carpeta sincronizada la firma del .app se rompe.
export CARGO_TARGET_DIR="$HOME/ncs-build/ncs-pdf/target"
mkdir -p "$CARGO_TARGET_DIR"
