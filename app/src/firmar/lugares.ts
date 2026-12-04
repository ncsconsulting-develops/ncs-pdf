// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { LugarFirma } from "../api";

// Detección progresiva de lugares de firma: el motor analiza de a pocas páginas (primero las que se ven), así un
// PDF de cientos de páginas no frena el dibujo de las páginas al entrar a Firmar. Cada documento abierto (un DocId)
// es una revisión: al guardar firmado, la pestaña vuelve a abrir el archivo con otro id y se detecta de nuevo.

/** Lugares por página: `undefined` = todavía sin analizar. */
export interface Lugares {
  porPagina: (LugarFirma[] | undefined)[];
}

/** Páginas alrededor de la actual que se piden primero (una antes y tres desde la actual). */
const ANTES = 1;
const VISIBLES = 4;
/** Páginas por pedido para el resto del documento. */
export const TANDA = 8;

export const nuevos = (n: number): Lugares => ({ porPagina: Array.from({ length: n }, () => undefined) });

/** Guarda lo que devolvió el motor para las páginas `[desde, hasta)`: las que no tienen lugares quedan vacías. */
export function registrar(d: Lugares, desde: number, hasta: number, ls: LugarFirma[]): Lugares {
  const porPagina = d.porPagina.slice();
  const fin = Math.min(hasta, porPagina.length);
  for (let i = Math.max(0, desde); i < fin; i++) porPagina[i] = [];
  for (const l of ls) if (l.pagina >= desde && l.pagina < fin) porPagina[l.pagina] = [...porPagina[l.pagina]!, l];
  return { porPagina };
}

/** Próximo rango `[desde, hasta)` a pedir, con la página `actual` en pantalla; `null` si ya está todo. */
export function siguienteTanda(d: Lugares, actual: number): [number, number] | null {
  const n = d.porPagina.length;
  const falta = (i: number) => d.porPagina[i] === undefined;
  const corrida = (desde: number, tope: number): [number, number] => {
    let hasta = desde;
    while (hasta < tope && falta(hasta)) hasta++;
    return [desde, hasta];
  };
  const a = Math.max(0, Math.min(actual - ANTES, n));
  const b = Math.min(n, Math.max(0, actual) + VISIBLES - ANTES);
  for (let i = a; i < b; i++) if (falta(i)) return corrida(i, b);
  for (let k = 0; k < n; k++) {
    const i = (Math.max(0, Math.min(actual, n - 1)) + k) % n;
    if (falta(i)) return corrida(i, Math.min(n, i + TANDA));
  }
  return null;
}

/** Una tanda que el motor no pudo analizar queda sin lugares; la búsqueda sigue con el resto. */
export const fallo = (d: Lugares, desde: number, hasta: number): Lugares => registrar(d, desde, hasta, []);

export const de = (d: Lugares, pagina: number): LugarFirma[] => d.porPagina[pagina] ?? [];
export const todos = (d: Lugares): LugarFirma[] => d.porPagina.flatMap((x) => x ?? []);
export const analizadas = (d: Lugares): number => d.porPagina.filter((x) => x !== undefined).length;
export const completo = (d: Lugares): boolean => analizadas(d) === d.porPagina.length;
