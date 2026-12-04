// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

/**
 * Caja de lo dibujado en un lienzo (píxeles con alfa > 0), agrandada en `margen` y dentro del lienzo.
 * `datos` son los RGBA de `getImageData`. `null` si no hay nada dibujado.
 */
export function cajaDibujo(datos: Uint8ClampedArray, ancho: number, alto: number, margen: number) {
  let [x0, y0, x1, y1] = [ancho, alto, -1, -1];
  for (let y = 0; y < alto; y++) {
    for (let x = 0; x < ancho; x++) {
      if (datos[(y * ancho + x) * 4 + 3] > 0) {
        if (x < x0) x0 = x;
        if (x > x1) x1 = x;
        if (y < y0) y0 = y;
        if (y > y1) y1 = y;
      }
    }
  }
  if (x1 < 0) return null;
  const x = Math.max(0, x0 - margen);
  const y = Math.max(0, y0 - margen);
  return { x, y, ancho: Math.min(ancho, x1 + 1 + margen) - x, alto: Math.min(alto, y1 + 1 + margen) - y };
}
