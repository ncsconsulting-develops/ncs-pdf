// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Cuentas de la cuadrícula del organizador (puras, para poder probarlas).

export const CAJA = 140; // lado de la caja de la miniatura (px)
export const CELDA_ANCHO = CAJA + 32;
export const CELDA_ALTO = CAJA + 58;

/** Columnas que entran en `ancho` px (al menos 1). */
export const columnas = (ancho: number) => Math.max(1, Math.floor((ancho - 16) / CELDA_ANCHO));

/**
 * Tamaño de la imagen (sin rotar) y escala para que, girada `rotacion` grados, entre en la caja.
 * `w`/`h`: medidas de la página en puntos.
 */
export function encajar(w: number, h: number, rotacion: number): { ancho: number; alto: number; escala: number } {
  const girada = rotacion % 180 !== 0;
  const [vw, vh] = girada ? [h, w] : [w, h];
  const escala = Math.min(CAJA / Math.max(vw, 1), CAJA / Math.max(vh, 1));
  return { ancho: w * escala, alto: h * escala, escala };
}

/** Índice de inserción (0..n) para un punto (x, y) en coordenadas del contenido de la cuadrícula. */
export function indiceInsercion(x: number, y: number, cols: number, n: number): number {
  const fila = Math.max(0, Math.floor((y - 8) / CELDA_ALTO));
  const xr = x - 8;
  const col = Math.max(0, Math.min(cols - 1, Math.floor(xr / CELDA_ANCHO)));
  const mitad = xr - col * CELDA_ANCHO > CELDA_ANCHO / 2 ? 1 : 0;
  return Math.max(0, Math.min(n, fila * cols + col + mitad));
}
