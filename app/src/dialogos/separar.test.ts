// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { gruposPara } from "./DialogoSeparar";

test("cada página", () => {
  expect(gruposPara("cada", "", "", 3)).toEqual({ grupos: [[0], [1], [2]] });
});

test("cada N", () => {
  expect(gruposPara("cadaN", "2", "", 5)).toEqual({ grupos: [[0, 1], [2, 3], [4]] });
  expect(gruposPara("cadaN", "0", "", 5)).toHaveProperty("error");
  expect(gruposPara("cadaN", "abc", "", 5)).toHaveProperty("error");
});

test("rangos con error legible", () => {
  expect(gruposPara("rangos", "", "1-2, 4-", 5)).toEqual({ grupos: [[0, 1], [3, 4]] });
  const r = gruposPara("rangos", "", "7", 5);
  expect(r).toHaveProperty("error");
  expect("error" in r && r.error).toMatch(/7/);
});
