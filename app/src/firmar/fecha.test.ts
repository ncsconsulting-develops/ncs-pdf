// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { FORMATOS_FECHA, formatearFecha, posicionFecha } from "./fecha";

const d = new Date(2026, 11, 4);

test("formatos en español", () => {
  expect(formatearFecha(d, "dd-mm-aaaa", "es")).toBe("04-12-2026");
  expect(formatearFecha(d, "d de mes de aaaa", "es")).toBe("4 de diciembre de 2026");
  expect(formatearFecha(d, "aaaa-mm-dd", "es")).toBe("2026-12-04");
  expect(formatearFecha(new Date(2027, 0, 15), "d de mes de aaaa", "es")).toBe("15 de enero de 2027");
});

test("formatos en inglés", () => {
  expect(formatearFecha(d, "dd-mm-aaaa", "en")).toBe("04-12-2026");
  expect(formatearFecha(d, "d de mes de aaaa", "en")).toBe("December 4, 2026");
  expect(formatearFecha(d, "aaaa-mm-dd", "en")).toBe("2026-12-04");
});

test("lista de formatos", () => {
  expect(FORMATOS_FECHA).toEqual(["dd-mm-aaaa", "d de mes de aaaa", "aaaa-mm-dd"]);
});

test("la fecha va debajo de la firma, alineada a la izquierda", () => {
  expect(posicionFecha({ x: 100, y: 200, ancho: 150, alto: 50 }, 10)).toEqual({ x: 100, y: 260 });
});
