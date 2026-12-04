// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { encajar, enPunto, escalar, mover } from "./colocar";

const A4 = { width: 595, height: 842 };

test("encajar: cabe en el lugar, centrada y apoyada abajo", () => {
  expect(encajar(3, { x0: 100, y0: 100, x1: 250, y1: 150 })).toEqual({ x: 100, y: 100, ancho: 150, alto: 50 });
  expect(encajar(1, { x0: 100, y0: 100, x1: 250, y1: 150 })).toEqual({ x: 150, y: 100, ancho: 50, alto: 50 });
  // Más ancha que el lugar: manda el ancho y se apoya en la línea de abajo.
  expect(encajar(10, { x0: 0, y0: 0, x1: 100, y1: 50 })).toEqual({ x: 0, y: 40, ancho: 100, alto: 10 });
});

test("enPunto: centrada en el clic y dentro de la página", () => {
  expect(enPunto(2, 150, 300, 400, A4)).toEqual({ x: 225, y: 362.5, ancho: 150, alto: 75 });
  expect(enPunto(2, 150, 5, 5, A4)).toEqual({ x: 0, y: 0, ancho: 150, alto: 75 });
  expect(enPunto(2, 150, 594, 841, A4)).toEqual({ x: 445, y: 767, ancho: 150, alto: 75 });
  // Más grande que la página: se achica.
  expect(enPunto(1, 2000, 300, 400, A4).ancho).toBe(595);
});

test("mover: no sale de la página", () => {
  const c = { x: 100, y: 100, ancho: 100, alto: 50 };
  expect(mover(c, 10, -20, A4)).toEqual({ x: 110, y: 80, ancho: 100, alto: 50 });
  expect(mover(c, -500, -500, A4)).toEqual({ x: 0, y: 0, ancho: 100, alto: 50 });
  expect(mover(c, 1000, 1000, A4)).toEqual({ x: 495, y: 792, ancho: 100, alto: 50 });
});

test("escalar: mantiene la proporción, mínimo 20 y nunca más que la página", () => {
  const c = { x: 100, y: 100, ancho: 100, alto: 50 };
  expect(escalar(c, 200, A4)).toEqual({ x: 100, y: 100, ancho: 200, alto: 100 });
  expect(escalar(c, 5, A4)).toEqual({ x: 100, y: 100, ancho: 20, alto: 10 });
  const grande = escalar(c, 5000, A4);
  expect(grande.ancho).toBe(595);
  expect(grande.x).toBe(0);
  // Cerca del borde: crece y se corre para quedar dentro.
  expect(escalar({ x: 500, y: 100, ancho: 80, alto: 40 }, 120, A4)).toEqual({ x: 475, y: 100, ancho: 120, alto: 60 });
});
