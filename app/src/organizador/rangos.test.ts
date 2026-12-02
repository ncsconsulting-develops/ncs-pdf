// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { cadaN, cadaPagina, parsearRangos } from "./rangos";

test("«1-3, 5, 8-» con 10 páginas", () => {
  expect(parsearRangos("1-3, 5, 8-", 10)).toEqual({ grupos: [[0, 1, 2], [4], [7, 8, 9]] });
});

test("espacios y punto y coma", () => {
  expect(parsearRangos(" 2 - 3 ; 1 ", 5)).toEqual({ grupos: [[1, 2], [0]] });
});

test("«3-1» es formato", () => {
  expect(parsearRangos("3-1", 5)).toMatchObject({ error: "formato" });
});

test("«0» y «11» son fuera", () => {
  expect(parsearRangos("0", 10)).toMatchObject({ error: "fuera" });
  expect(parsearRangos("11", 10)).toMatchObject({ error: "fuera" });
  expect(parsearRangos("9-12", 10)).toMatchObject({ error: "fuera" });
});

test("vacío y «a-b» son formato", () => {
  expect(parsearRangos("  ", 10)).toMatchObject({ error: "vacio" });
  expect(parsearRangos("a-b", 10)).toMatchObject({ error: "formato" });
  expect(parsearRangos("1,,2", 10)).toMatchObject({ error: "formato" });
  expect(parsearRangos("1.5", 10)).toMatchObject({ error: "formato" });
});

test("«2–4» con guion largo", () => {
  expect(parsearRangos("2–4", 5)).toEqual({ grupos: [[1, 2, 3]] });
});

test("cadaN", () => {
  expect(cadaN(7, 3)).toEqual([[0, 1, 2], [3, 4, 5], [6]]);
  expect(cadaN(5, 0)).toEqual([]);
  expect(cadaN(5, -1)).toEqual([]);
  expect(cadaPagina(3)).toEqual([[0], [1], [2]]);
});
