// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { anterior, aplanar, siguiente, vigente } from "./resultados";

const r = (x: number) => ({ x0: x, y0: 0, x1: x + 1, y1: 1 });

test("aplanar conserva el orden de páginas y rectángulos", () => {
  const plano = aplanar([
    { page: 0, rects: [r(1), r(2)] },
    { page: 3, rects: [r(5)] },
  ]);
  expect(plano).toEqual([
    { page: 0, rect: r(1) },
    { page: 0, rect: r(2) },
    { page: 3, rect: r(5) },
  ]);
});
test("siguiente y anterior dan la vuelta", () => {
  expect(siguiente(2, 3)).toBe(0);
  expect(siguiente(0, 3)).toBe(1);
  expect(anterior(0, 3)).toBe(2);
  expect(anterior(2, 3)).toBe(1);
});
test("sin resultados devuelve -1", () => {
  expect(siguiente(0, 0)).toBe(-1);
  expect(anterior(0, 0)).toBe(-1);
});

test("un resultado solo vale para la búsqueda y pestaña que lo pidieron", () => {
  expect(vigente({ clave: "a", seq: 3 }, { activa: "a", seq: 3 })).toBe(true);
  expect(vigente({ clave: "a", seq: 3 }, { activa: "b", seq: 3 })).toBe(false);
  expect(vigente({ clave: "a", seq: 3 }, { activa: "a", seq: 4 })).toBe(false);
});
