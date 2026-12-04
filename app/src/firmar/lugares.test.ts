// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import type { LugarFirma } from "../api";
import { analizadas, completo, de, fallo, nuevos, registrar, siguienteTanda, todos } from "./lugares";

const l = (pagina: number): LugarFirma => ({ pagina, rect: { x0: 0, y0: 0, x1: 10, y1: 10 }, tipo: "linea", etiqueta: "" });

test("primero las páginas que se ven, después el resto en tandas desde el principio", () => {
  let d = nuevos(300);
  // Página actual 120: la tanda empieza una antes y es corta (lo visible primero).
  expect(siguienteTanda(d, 120)).toEqual([119, 123]);
  d = registrar(d, 119, 123, []);
  // Lo visible ya está: sigue hacia adelante desde la página actual, en tandas más largas.
  expect(siguienteTanda(d, 120)).toEqual([123, 131]);
  d = registrar(d, 123, 131, []);
  // Si el usuario salta a otra página, esa va primero.
  expect(siguienteTanda(d, 10)).toEqual([9, 13]);
});

test("recorre todo el documento y termina", () => {
  let d = nuevos(20);
  let vueltas = 0;
  for (let t = siguienteTanda(d, 5); t; t = siguienteTanda(d, 5)) {
    expect(t[1]).toBeGreaterThan(t[0]);
    d = registrar(d, t[0], t[1], t[0] === 0 ? [l(0), l(0)] : []);
    if (++vueltas > 50) throw new Error("no termina");
  }
  expect(completo(d)).toBe(true);
  expect(analizadas(d)).toBe(20);
  expect(todos(d)).toHaveLength(2);
});

test("registrar ubica cada lugar en su página y marca analizadas las vacías", () => {
  let d = nuevos(4);
  d = registrar(d, 1, 3, [l(2)]);
  expect(de(d, 1)).toEqual([]);
  expect(de(d, 2)).toEqual([l(2)]);
  expect(de(d, 0)).toEqual([]);
  expect(analizadas(d)).toBe(2);
  expect(completo(d)).toBe(false);
  // Fuera de rango no rompe.
  d = registrar(d, 3, 99, []);
  expect(analizadas(d)).toBe(3);
});

test("documento vacío: nada que pedir", () => {
  expect(siguienteTanda(nuevos(0), 0)).toBeNull();
  expect(completo(nuevos(0))).toBe(true);
});

test("una tanda que falla queda vacía y la búsqueda sigue con el resto", () => {
  let d = nuevos(20);
  d = fallo(d, 0, 4);
  expect(analizadas(d)).toBe(4);
  expect(siguienteTanda(d, 0)).toEqual([4, 12]);
});
