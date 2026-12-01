// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

/**
 * Qué páginas montar: las que se ven más `margen` arriba y abajo.
 * `altos` en píxeles de pantalla; `separacion` entre páginas. Índices inclusivos; vacío = { 0, -1 }.
 */
export function rangoVisible(
  altos: number[],
  separacion: number,
  scrollTop: number,
  altoVista: number,
  margen = 1,
): { desde: number; hasta: number } {
  const n = altos.length;
  if (n === 0) return { desde: 0, hasta: -1 };
  const fin = scrollTop + altoVista;
  let desde = -1;
  let hasta = -1;
  let arriba = 0;
  for (let i = 0; i < n; i++) {
    const abajo = arriba + altos[i];
    if (desde < 0 && abajo > scrollTop) desde = i;
    if (arriba < fin) hasta = i;
    arriba = abajo + separacion;
  }
  if (desde < 0) desde = n - 1;
  hasta = Math.max(hasta, desde);
  return { desde: Math.max(0, desde - margen), hasta: Math.min(n - 1, hasta + margen) };
}
