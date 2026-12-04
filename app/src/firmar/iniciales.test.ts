// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { cajasIniciales, MARGEN_INICIALES, paginasIniciales } from "./iniciales";

const A4 = { width: 595, height: 842 };
const CARTA = { width: 612, height: 792 };

test("misma posición relativa en cada hoja: por defecto abajo a la derecha, dentro del margen", () => {
  const r = cajasIniciales([A4, CARTA, A4], [0, 1, 2], 2, 60, "abajoDerecha");
  expect(r.map((x) => x.pagina)).toEqual([0, 1, 2]);
  expect(r[0].caja).toEqual({ x: 595 - MARGEN_INICIALES - 60, y: 842 - MARGEN_INICIALES - 30, ancho: 60, alto: 30 });
  // En una hoja de otro tamaño queda pegada a la misma esquina.
  expect(r[1].caja).toEqual({ x: 612 - MARGEN_INICIALES - 60, y: 792 - MARGEN_INICIALES - 30, ancho: 60, alto: 30 });
});

test("las cuatro esquinas", () => {
  const [ai] = cajasIniciales([A4], [0], 1, 40, "arribaIzquierda");
  expect(ai.caja).toEqual({ x: MARGEN_INICIALES, y: MARGEN_INICIALES, ancho: 40, alto: 40 });
  const [ad] = cajasIniciales([A4], [0], 1, 40, "arribaDerecha");
  expect(ad.caja.x).toBe(595 - MARGEN_INICIALES - 40);
  const [bi] = cajasIniciales([A4], [0], 1, 40, "abajoIzquierda");
  expect(bi.caja).toEqual({ x: MARGEN_INICIALES, y: 842 - MARGEN_INICIALES - 40, ancho: 40, alto: 40 });
});

test("una hoja muy chica: se achica para caber", () => {
  const [r] = cajasIniciales([{ width: 50, height: 50 }], [0], 2, 60, "abajoDerecha");
  expect(r.caja.x).toBeGreaterThanOrEqual(0);
  expect(r.caja.x + r.caja.ancho).toBeLessThanOrEqual(50);
  expect(r.caja.ancho / r.caja.alto).toBeCloseTo(2);
});

test("páginas: todas o un rango (base 1 en el texto), sin repetir y en orden", () => {
  expect(paginasIniciales("todas", "", 4)).toEqual({ paginas: [0, 1, 2, 3] });
  expect(paginasIniciales("rango", "3-4, 1, 3", 4)).toEqual({ paginas: [0, 2, 3] });
  expect(paginasIniciales("rango", "2-", 4)).toEqual({ paginas: [1, 2, 3] });
  expect(paginasIniciales("rango", "", 4)).toEqual({ error: "vacio" });
  expect(paginasIniciales("rango", "9", 4)).toEqual({ error: "fuera", detalle: "9" });
  expect(paginasIniciales("rango", "a-b", 4)).toEqual({ error: "formato", detalle: "a-b" });
});
