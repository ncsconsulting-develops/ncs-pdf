// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { agregarReciente, leerRecientes, MAX_RECIENTES, quitarReciente } from "./recientes";

test("agregar pone primero y no repite", () => {
  let l = agregarReciente([], "/a.pdf");
  l = agregarReciente(l, "/b.pdf");
  l = agregarReciente(l, "/a.pdf");
  expect(l).toEqual(["/a.pdf", "/b.pdf"]);
});

test("se guardan como máximo MAX_RECIENTES", () => {
  let l: string[] = [];
  for (let i = 0; i < MAX_RECIENTES + 5; i++) l = agregarReciente(l, `/${i}.pdf`);
  expect(l.length).toBe(MAX_RECIENTES);
  expect(l[0]).toBe(`/${MAX_RECIENTES + 4}.pdf`);
});

test("quitar", () => {
  expect(quitarReciente(["/a.pdf", "/b.pdf"], "/a.pdf")).toEqual(["/b.pdf"]);
});

test("leer tolera datos rotos o ajenos", () => {
  expect(leerRecientes(null)).toEqual([]);
  expect(leerRecientes("no es json")).toEqual([]);
  expect(leerRecientes('{"a":1}')).toEqual([]);
  expect(leerRecientes('["/a.pdf", 3, "", "/b.pdf"]')).toEqual(["/a.pdf", "/b.pdf"]);
});
