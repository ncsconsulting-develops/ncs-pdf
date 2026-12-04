// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { anguloArrastre, cajaGirada, encajar, enPunto, escalar, girarCaja, mover, normalizarGrados } from "./colocar";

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

test("caja girada: la que se ve, con el mismo centro", () => {
  const c = { x: 100, y: 200, ancho: 150, alto: 50 };
  expect(cajaGirada(c, 0)).toEqual(c);
  expect(cajaGirada(c, 90)).toEqual({ x: 150, y: 150, ancho: 50, alto: 150 });
  expect(cajaGirada(c, 180)).toEqual(c);
  const g = cajaGirada(c, 45);
  expect(g.x + g.ancho / 2).toBeCloseTo(175);
  expect(g.ancho).toBeCloseTo((150 + 50) * Math.SQRT1_2);
});

test("girada: mover y escalar dejan dentro de la página lo que se ve", () => {
  const c = { x: 100, y: 0, ancho: 150, alto: 50 };
  // Girada 90°, lo que se ve va de y −50 a 100: se corre hacia abajo.
  const g = girarCaja(c, 90, A4);
  expect(cajaGirada(g, 90).y).toBe(0);
  expect(mover(g, 0, -100, A4, 90)).toEqual(g);
  const lejos = mover(g, 1000, 1000, A4, 90);
  const v = cajaGirada(lejos, 90);
  expect(v.x + v.ancho).toBeCloseTo(595);
  expect(v.y + v.alto).toBeCloseTo(842);
  const e = cajaGirada(escalar({ x: 0, y: 700, ancho: 100, alto: 50 }, 200, A4, 90), 90);
  expect(e.y + e.alto).toBeLessThanOrEqual(842.0001);
  expect(e.x).toBeGreaterThanOrEqual(-0.0001);
});

test("grados normalizados y ángulo al arrastrar la manija (arriba = 0°)", () => {
  expect(normalizarGrados(-90)).toBe(270);
  expect(normalizarGrados(450)).toBe(90);
  expect(normalizarGrados(359.6)).toBe(0);
  expect(normalizarGrados(Number.NaN)).toBe(0);
  // Centro (0, 0): la manija arriba es 0°, a la derecha 90°, abajo 180°.
  expect(anguloArrastre(0, 0, 0, -10, false)).toBe(0);
  expect(anguloArrastre(0, 0, 10, 0, false)).toBe(90);
  expect(anguloArrastre(0, 0, 0, 10, false)).toBe(180);
  expect(anguloArrastre(0, 0, -10, 0, false)).toBe(270);
  // Con ⇧, de a 15°.
  expect(anguloArrastre(0, 0, 10, -9, true)).toBe(45);
  expect(anguloArrastre(0, 0, 10, -8.5, false)).toBe(50);
});
