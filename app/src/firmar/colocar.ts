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

/** Grados en [0, 360), enteros salvo que se pidan decimales (lo que no es un número vale 0). */
export function normalizarGrados(g: number): number {
  if (!Number.isFinite(g)) return 0;
  const r = Math.round(g * 10) / 10;
  const n = ((r % 360) + 360) % 360;
  return n >= 359.5 ? 0 : Math.round(n);
}

/**
 * Lo que se ve de una firma girada `grados` (horario) alrededor de su centro: la caja que la contiene.
 * La firma se guarda como su caja sin girar más el giro (así la ve el motor).
 */
export function cajaGirada(c: Caja, grados: number): Caja {
  const g = normalizarGrados(grados);
  if (g === 0 || g === 180) return c;
  const rad = (g * Math.PI) / 180;
  const [cos, sen] = g === 90 || g === 270 ? [0, 1] : [Math.abs(Math.cos(rad)), Math.abs(Math.sin(rad))];
  const ancho = c.ancho * cos + c.alto * sen;
  const alto = c.ancho * sen + c.alto * cos;
  const cx = c.x + c.ancho / 2;
  const cy = c.y + c.alto / 2;
  return { x: cx - ancho / 2, y: cy - alto / 2, ancho, alto };
}

/** Lleva la caja dentro de la página sin cambiar su tamaño (con giro: que se vea entera). */
function dentro(c: Caja, p: Tam, grados = 0): Caja {
  const v = cajaGirada(c, grados);
  const dx = entre(v.x, 0, p.width - v.ancho) - v.x;
  const dy = entre(v.y, 0, p.height - v.alto) - v.y;
  return { ...c, x: c.x + dx, y: c.y + dy };
}

/** Gira la firma (mismo centro) y la corre lo justo para que se vea entera en la página. */
export const girarCaja = (c: Caja, grados: number, p: Tam): Caja => dentro(c, p, grados);

/**
 * Ángulo de la manija de girar, que está arriba de la firma: 0° con el puntero justo encima del centro, 90° a la
 * derecha. Con `paso` (⇧), de a 15°.
 */
export function anguloArrastre(cx: number, cy: number, x: number, y: number, paso: boolean): number {
  const g = (Math.atan2(x - cx, cy - y) * 180) / Math.PI;
  return normalizarGrados(paso ? Math.round(g / 15) * 15 : g);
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

export function mover(c: Caja, dx: number, dy: number, p: Tam, grados = 0): Caja {
  return dentro({ ...c, x: c.x + dx, y: c.y + dy }, p, grados);
}

/** Cambia el ancho manteniendo la proporción y la esquina superior izquierda (si cabe). */
export function escalar(c: Caja, nuevoAncho: number, p: Tam, grados = 0): Caja {
  const proporcion = c.ancho / c.alto;
  const ancho = entre(nuevoAncho, ANCHO_MIN, anchoMax(proporcion, p));
  return dentro({ x: c.x, y: c.y, ancho, alto: ancho / proporcion }, p, grados);
}

export const aRect = (c: Caja): RectPt => ({ x0: c.x, y0: c.y, x1: c.x + c.ancho, y1: c.y + c.alto });
