// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { acercar, alejar, ajustarAncho, escalaReal } from "./zoom";

test("acercar sube al siguiente nivel", () => {
  expect(acercar(1)).toBe(1.25);
  expect(acercar(4)).toBe(4);
  expect(acercar(1.1)).toBe(1.25);
});
test("alejar baja", () => {
  expect(alejar(1)).toBe(0.75);
  expect(alejar(0.5)).toBe(0.5);
  expect(alejar(1.1)).toBe(1);
});
test("ajustarAncho deja 24 px de margen", () => {
  expect(ajustarAncho(619, 595)).toBeCloseTo(1);
  expect(ajustarAncho(10, 595)).toBe(0.25);
});
test("escalaReal multiplica por la densidad de pantalla y redondea", () => {
  expect(escalaReal(1.25, 2)).toBe(2.5);
  expect(escalaReal(1 / 3, 2)).toBe(0.67);
});
