// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { actualizar, agregar, conFecha, paraGuardar, quitar, quitarFirma, seleccionar, vacio, type Colocada } from "./estado";

const c = (clave: string, firma = "f1", pagina = 0, fecha = false): Colocada => ({
  clave, firma, pagina, fecha, caja: { x: 100, y: 200, ancho: 150, alto: 50 },
});

test("agregar selecciona la nueva", () => {
  const f = agregar(vacio(), c("a"));
  expect(f.colocadas.map((x) => x.clave)).toEqual(["a"]);
  expect(f.seleccion).toBe("a");
});

test("actualizar, quitar y seleccionar", () => {
  let f = agregar(agregar(vacio(), c("a")), c("b"));
  f = actualizar(f, "a", { x: 1, y: 2, ancho: 3, alto: 4 });
  expect(f.colocadas[0].caja).toEqual({ x: 1, y: 2, ancho: 3, alto: 4 });
  f = seleccionar(f, "a");
  f = quitar(f, "a");
  expect(f.colocadas.map((x) => x.clave)).toEqual(["b"]);
  expect(f.seleccion).toBeNull();
  expect(quitar(f, "zzz")).toBe(f);
});

test("conFecha y quitarFirma", () => {
  let f = agregar(agregar(agregar(vacio(), c("a", "f1")), c("b", "f2")), c("c", "f1"));
  f = conFecha(f, "b", true);
  expect(f.colocadas.find((x) => x.clave === "b")!.fecha).toBe(true);
  f = seleccionar(f, "c");
  f = quitarFirma(f, "f1");
  expect(f.colocadas.map((x) => x.clave)).toEqual(["b"]);
  expect(f.seleccion).toBeNull();
});

test("paraGuardar: estampas y una fecha por cada colocada con fecha", () => {
  const f = agregar(agregar(vacio(), c("a", "f1", 0, true)), c("b", "f2", 2, false));
  const A4 = { width: 595, height: 842 };
  const r = paraGuardar(f, { formato: "dd-mm-aaaa", lado: "debajo", idioma: "es", hoy: new Date(2026, 11, 4), tamano: 10 }, [A4, A4, A4]);
  expect(r.estampas).toEqual([
    { pagina: 0, firma: "f1", rect: { x0: 100, y0: 200, x1: 250, y1: 250 } },
    { pagina: 2, firma: "f2", rect: { x0: 100, y0: 200, x1: 250, y1: 250 } },
  ]);
  expect(r.textos).toEqual([{ pagina: 0, x: 100, y: 260, tamano: 10, texto: "04-12-2026" }]);
});
