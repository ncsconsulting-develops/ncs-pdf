// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { RectPt } from "../api";

// Geometría de una firma colocada, en puntos de la página tal como se ve (origen arriba a la izquierda).

export interface Caja { x: number; y: number; ancho: number; alto: number }
export interface Tam { width: number; height: number }

/** Ancho mínimo de una firma, en puntos (~7 mm). */
export const ANCHO_MIN = 20;
/** Ancho con que se coloca una firma a mano, en puntos (~53 mm). */
export const ANCHO_INICIAL = 150;

const entre = (v: number, min: number, max: number) => Math.min(Math.max(v, min), Math.max(min, max));

/** Ancho máximo para que la firma (con su `proporcion` ancho/alto) quepa en la página. */
const anchoMax = (proporcion: number, p: Tam) => Math.min(p.width, p.height * proporcion);

/** Lleva la caja dentro de la página sin cambiar su tamaño. */
function dentro(c: Caja, p: Tam): Caja {
  return { ...c, x: entre(c.x, 0, p.width - c.ancho), y: entre(c.y, 0, p.height - c.alto) };
}

/** La firma más grande que cabe en `lugar`, centrada en horizontal y apoyada abajo (sobre la línea). */
export function encajar(proporcion: number, lugar: RectPt): Caja {
  const w = lugar.x1 - lugar.x0;
  const h = lugar.y1 - lugar.y0;
  const ancho = Math.min(w, h * proporcion);
  const alto = ancho / proporcion;
  return { x: lugar.x0 + (w - ancho) / 2, y: lugar.y1 - alto, ancho, alto };
}

/** Firma de `ancho` puntos centrada en (x, y), dentro de la página. */
export function enPunto(proporcion: number, ancho: number, x: number, y: number, p: Tam): Caja {
  const a = Math.min(ancho, anchoMax(proporcion, p));
  const alto = a / proporcion;
  return dentro({ x: x - a / 2, y: y - alto / 2, ancho: a, alto }, p);
}

export function mover(c: Caja, dx: number, dy: number, p: Tam): Caja {
  return dentro({ ...c, x: c.x + dx, y: c.y + dy }, p);
}

/** Cambia el ancho manteniendo la proporción y la esquina superior izquierda (si cabe). */
export function escalar(c: Caja, nuevoAncho: number, p: Tam): Caja {
  const proporcion = c.ancho / c.alto;
  const ancho = entre(nuevoAncho, ANCHO_MIN, anchoMax(proporcion, p));
  return dentro({ x: c.x, y: c.y, ancho, alto: ancho / proporcion }, p);
}

export const aRect = (c: Caja): RectPt => ({ x0: c.x, y0: c.y, x1: c.x + c.ancho, y1: c.y + c.alto });
