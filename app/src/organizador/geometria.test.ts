// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { CAJA, CELDA_ALTO, CELDA_ANCHO, columnas, encajar, insercionEn } from "./geometria";

test("columnas", () => {
  expect(columnas(0)).toBe(1);
  expect(columnas(16 + CELDA_ANCHO * 4 + 5)).toBe(4);
});

test("encajar respeta la rotación", () => {
  const vertical = encajar(595, 842, 0);
  expect(vertical.alto).toBeCloseTo(CAJA);
  const girada = encajar(595, 842, 90);
  expect(girada.alto).toBeCloseTo(CAJA);
  expect(girada.ancho).toBeLessThan(CAJA);
  expect(encajar(595, 842, 270)).toEqual(girada);
});

const x = (col: number, derecha = false) => 8 + col * CELDA_ANCHO + (derecha ? CELDA_ANCHO - 10 : 10);
const y = (fila: number) => 8 + fila * CELDA_ALTO + 10;

test("insercionEn: índice y lugar de la línea", () => {
  expect(insercionEn(x(0), y(0), 4, 10)).toEqual({ indice: 0, fila: 0, borde: 0 });
  expect(insercionEn(x(0, true), y(0), 4, 10)).toEqual({ indice: 1, fila: 0, borde: 1 });
  expect(insercionEn(x(0), y(1), 4, 10)).toEqual({ indice: 4, fila: 1, borde: 0 });
});

test("insercionEn: a la derecha de la última columna, la línea queda en esa fila (no al inicio de la siguiente)", () => {
  expect(insercionEn(x(3, true), y(0), 4, 10)).toEqual({ indice: 4, fila: 0, borde: 4 });
});

test("insercionEn: más allá de la última página, la línea va después de la última", () => {
  // 10 páginas en 4 columnas: la última está en fila 2, columna 1.
  expect(insercionEn(9999, 9999, 4, 10)).toEqual({ indice: 10, fila: 2, borde: 2 });
  expect(insercionEn(x(3), y(2), 4, 10)).toEqual({ indice: 10, fila: 2, borde: 2 });
});
