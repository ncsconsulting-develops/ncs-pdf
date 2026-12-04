// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { CLAVE_ACTUALIZAR, leerPrefActualizar, tocaBuscar } from "./estado";

const H = 3600_000;
const ahora = Date.UTC(2026, 11, 4, 12);

test("la clave de las preferencias", () => {
  expect(CLAVE_ACTUALIZAR).toBe("ncs-pdf.actualizar");
});

test("tocaBuscar: apagada, nunca", () => {
  expect(tocaBuscar({ automatica: false, ultima: 0 }, ahora)).toBe(false);
});

test("tocaBuscar: 23 h no, 24 h sí", () => {
  expect(tocaBuscar({ automatica: true, ultima: ahora - 23 * H }, ahora)).toBe(false);
  expect(tocaBuscar({ automatica: true, ultima: ahora - 24 * H }, ahora)).toBe(true);
  expect(tocaBuscar({ automatica: true, ultima: 0 }, ahora)).toBe(true);
});

test("tocaBuscar: con `ultima` en el futuro (reloj cambiado) busca", () => {
  expect(tocaBuscar({ automatica: true, ultima: ahora + H }, ahora)).toBe(true);
});

test("preferencias inválidas o ausentes: por defecto (automática, nunca buscó)", () => {
  const def = { automatica: true, ultima: 0 };
  for (const x of [null, "", "{", "null", "3", "[]", '{"automatica":"no"}', '{"automatica":true,"ultima":"ayer"}', '{"ultima":-5}'])
    expect(leerPrefActualizar(x), String(x)).toEqual(def);
});

test("preferencias válidas se leen tal cual", () => {
  expect(leerPrefActualizar(JSON.stringify({ automatica: false, ultima: 123 }))).toEqual({ automatica: false, ultima: 123 });
  // Un campo malo cae a su valor por defecto; el bueno se conserva.
  expect(leerPrefActualizar(JSON.stringify({ automatica: false, ultima: "x" }))).toEqual({ automatica: false, ultima: 0 });
});
