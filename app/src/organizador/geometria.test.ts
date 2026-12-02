// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { CAJA, CELDA_ALTO, CELDA_ANCHO, columnas, encajar, indiceInsercion } from "./geometria";

test("columnas", () => {
  expect(columnas(0)).toBe(1);
  expect(columnas(16 + CELDA_ANCHO * 4 + 5)).toBe(4);
});

test("encajar respeta la rotación", () => {
  const vertical = encajar(595, 842, 0);
  expect(vertical.alto).toBeCloseTo(CAJA);
  const girada = encajar(595, 842, 90);
  // Girada, la página A4 queda apaisada: su alto (842) pasa a ser el ancho visible.
  expect(girada.alto).toBeCloseTo(CAJA);
  expect(girada.ancho).toBeLessThan(CAJA);
  expect(encajar(595, 842, 270)).toEqual(girada);
});

test("indiceInsercion", () => {
  expect(indiceInsercion(8 + 10, 8 + 10, 4, 10)).toBe(0);
  expect(indiceInsercion(8 + CELDA_ANCHO - 10, 8 + 10, 4, 10)).toBe(1);
  expect(indiceInsercion(8 + 10, 8 + CELDA_ALTO + 10, 4, 10)).toBe(4);
  expect(indiceInsercion(9999, 9999, 4, 10)).toBe(10);
});
