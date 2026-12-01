// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

export const NIVELES = [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4] as const;
const MIN = NIVELES[0];
const MAX = NIVELES[NIVELES.length - 1];
const EPS = 1e-6;

export function acercar(z: number): number {
  return NIVELES.find((n) => n > z + EPS) ?? MAX;
}

export function alejar(z: number): number {
  return [...NIVELES].reverse().find((n) => n < z - EPS) ?? MIN;
}

/** Zoom para que la página entre a lo ancho, con 24 px de margen. */
export function ajustarAncho(anchoVista: number, anchoPaginaPt: number): number {
  const z = (anchoVista - 24) / anchoPaginaPt;
  return Math.min(MAX, Math.max(0.25, z));
}

/** Escala que se pide al motor: zoom × densidad de la pantalla (Retina = 2), con 2 decimales. */
export function escalaReal(zoom: number, dpr: number): number {
  return Math.round(zoom * dpr * 100) / 100;
}
