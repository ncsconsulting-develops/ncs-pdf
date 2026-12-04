// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { cajaDibujo } from "./recorte";

function lienzo(w: number, h: number, pintados: Array<[number, number]>): Uint8ClampedArray {
  const d = new Uint8ClampedArray(w * h * 4);
  for (const [x, y] of pintados) d[(y * w + x) * 4 + 3] = 255;
  return d;
}

test("lienzo vacío: null", () => {
  expect(cajaDibujo(lienzo(10, 10, []), 10, 10, 2)).toBeNull();
});

test("caja de lo dibujado con margen, dentro del lienzo", () => {
  expect(cajaDibujo(lienzo(20, 10, [[5, 3], [12, 6]]), 20, 10, 2)).toEqual({ x: 3, y: 1, ancho: 12, alto: 8 });
  expect(cajaDibujo(lienzo(20, 10, [[0, 0], [19, 9]]), 20, 10, 4)).toEqual({ x: 0, y: 0, ancho: 20, alto: 10 });
});
