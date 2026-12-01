// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { rangoVisible } from "./rangoVisible";

test("solo las visibles más el margen", () => {
  expect(rangoVisible(Array(500).fill(842), 8, 850 * 10, 900, 1)).toEqual({ desde: 9, hasta: 12 });
});
test("arriba del todo", () => {
  expect(rangoVisible(Array(500).fill(842), 8, 0, 900, 1)).toEqual({ desde: 0, hasta: 2 });
});
test("al final no se pasa", () => {
  expect(rangoVisible(Array(3).fill(842), 8, 5000, 900, 1)).toEqual({ desde: 1, hasta: 2 });
});
test("páginas de distinto alto", () => {
  expect(rangoVisible([100, 1000, 100, 100], 0, 150, 50, 0)).toEqual({ desde: 1, hasta: 1 });
});
test("documento vacío", () => {
  expect(rangoVisible([], 8, 0, 900)).toEqual({ desde: 0, hasta: -1 });
});
