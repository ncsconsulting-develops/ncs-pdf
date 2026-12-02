// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Operaciones puras sobre la receta de páginas del organizador. Nada de esto toca los documentos:
// al guardar, el motor arma un PDF nuevo con la receta.
import type { DocId, PaginaRef } from "../api";

export interface Organizar {
  paginas: PaginaRef[];
  /** Índices seleccionados, ascendentes y sin repetir. */
  seleccion: number[];
  ancla: number | null;
  pasado: PaginaRef[][];
  futuro: PaginaRef[][];
}

const MAX_HISTORIAL = 100;

export function desdeDocumento(doc: DocId, n: number): Organizar {
  return {
    paginas: Array.from({ length: n }, (_, page) => ({ doc, page, rotacion: 0 })),
    seleccion: [],
    ancla: null,
    pasado: [],
    futuro: [],
  };
}

/** Aplica un cambio de páginas guardando la lista anterior en el historial. */
function cambiar(o: Organizar, paginas: PaginaRef[], seleccion: number[]): Organizar {
  const pasado = [...o.pasado, o.paginas].slice(-MAX_HISTORIAL);
  return { paginas, seleccion, ancla: seleccion[0] ?? null, pasado, futuro: [] };
}

const ordenar = (xs: number[]) => [...new Set(xs)].sort((a, b) => a - b);

export function seleccionar(o: Organizar, i: number, modo: "solo" | "alternar" | "rango"): Organizar {
  if (i < 0 || i >= o.paginas.length) return o;
  if (modo === "rango" && o.ancla !== null) {
    const [a, b] = o.ancla <= i ? [o.ancla, i] : [i, o.ancla];
    return { ...o, seleccion: Array.from({ length: b - a + 1 }, (_, k) => a + k) };
  }
  if (modo === "alternar") {
    const sel = o.seleccion.includes(i) ? o.seleccion.filter((x) => x !== i) : ordenar([...o.seleccion, i]);
    return { ...o, seleccion: sel, ancla: i };
  }
  return { ...o, seleccion: [i], ancla: i };
}

export const seleccionarTodo = (o: Organizar): Organizar => ({ ...o, seleccion: o.paginas.map((_, i) => i) });
export const limpiarSeleccion = (o: Organizar): Organizar => ({ ...o, seleccion: [], ancla: null });

const normalizar = (r: number) => ((r % 360) + 360) % 360;

export function rotar(o: Organizar, grados: 90 | -90): Organizar {
  if (o.seleccion.length === 0) return o;
  const sel = new Set(o.seleccion);
  const paginas = o.paginas.map((p, i) => (sel.has(i) ? { ...p, rotacion: normalizar(p.rotacion + grados) } : p));
  return { ...cambiar(o, paginas, o.seleccion), ancla: o.ancla };
}

export function borrar(o: Organizar): Organizar {
  if (o.seleccion.length === 0) return o;
  const sel = new Set(o.seleccion);
  return cambiar(o, o.paginas.filter((_, i) => !sel.has(i)), []);
}

/** Lleva la selección, en su orden, a quedar antes del índice `destino` (0..n) de la lista actual. */
export function mover(o: Organizar, destino: number): Organizar {
  if (o.seleccion.length === 0) return o;
  const sel = new Set(o.seleccion);
  const movidas = o.seleccion.map((i) => o.paginas[i]);
  const resto = o.paginas.filter((_, i) => !sel.has(i));
  const k = o.paginas.slice(0, Math.max(0, Math.min(destino, o.paginas.length))).filter((_, i) => !sel.has(i)).length;
  const paginas = [...resto.slice(0, k), ...movidas, ...resto.slice(k)];
  if (paginas.every((p, i) => p === o.paginas[i])) return o;
  return cambiar(o, paginas, movidas.map((_, j) => k + j));
}

/** Soltar un arrastre: si la página agarrada no estaba seleccionada (⌘ o ⇧ al agarrar), se suma. */
export function moverArrastrando(o: Organizar, agarrada: number, destino: number): Organizar {
  const base = o.seleccion.includes(agarrada) ? o : seleccionar(o, agarrada, "alternar");
  const r = mover(base, destino);
  return r === base ? o : r;
}

export function insertar(o: Organizar, en: number, refs: PaginaRef[]): Organizar {
  if (refs.length === 0) return o;
  const k = Math.max(0, Math.min(en, o.paginas.length));
  const paginas = [...o.paginas.slice(0, k), ...refs, ...o.paginas.slice(k)];
  return cambiar(o, paginas, refs.map((_, j) => k + j));
}

export function deshacer(o: Organizar): Organizar {
  const previa = o.pasado[o.pasado.length - 1];
  if (!previa) return o;
  return { paginas: previa, seleccion: [], ancla: null, pasado: o.pasado.slice(0, -1), futuro: [...o.futuro, o.paginas] };
}

export function rehacer(o: Organizar): Organizar {
  const siguiente = o.futuro[o.futuro.length - 1];
  if (!siguiente) return o;
  return { paginas: siguiente, seleccion: [], ancla: null, pasado: [...o.pasado, o.paginas], futuro: o.futuro.slice(0, -1) };
}

export function hayCambios(o: Organizar, original: PaginaRef[]): boolean {
  if (o.paginas.length !== original.length) return true;
  return o.paginas.some((p, i) => {
    const q = original[i];
    return p.doc !== q.doc || p.page !== q.page || normalizar(p.rotacion) !== normalizar(q.rotacion);
  });
}
