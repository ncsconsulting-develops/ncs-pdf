// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

/**
 * La app muestra una sola confirmación a la vez. Si llega otra mientras hay una pendiente (por ejemplo, desde el menú
 * nativo mientras la actualización espera su confirmación de reinicio), la anterior se responde «no» antes de
 * reemplazarla, para que quien la pidió no quede esperando para siempre.
 */
export function reemplazarConfirmacion<C extends object>(
  anterior: { resolver: (si: boolean) => void } | null,
  nueva: C,
  resolver: (si: boolean) => void,
): C & { resolver: (si: boolean) => void } {
  anterior?.resolver(false);
  return { ...nueva, resolver };
}
