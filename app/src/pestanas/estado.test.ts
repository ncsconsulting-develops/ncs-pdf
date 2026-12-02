// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { existe, inicial, reducir, type Estado } from "./estado";
import type { DocInfo } from "../api";

const info: DocInfo = { page_count: 2, pages: [{ width: 595, height: 842, rotacion: 0 }, { width: 595, height: 842, rotacion: 0 }], title: null, path: "/a.pdf", firmado: false };

function con(...acciones: Parameters<typeof reducir>[1][]): Estado {
  return acciones.reduce(reducir, inicial);
}

test("abrir crea una pestaña cargando y la activa", () => {
  const e = con({ tipo: "abrir", clave: "k1", ruta: "/x/Contrato.pdf" });
  expect(e.pestanas).toHaveLength(1);
  expect(e.pestanas[0]).toMatchObject({ clave: "k1", titulo: "Contrato.pdf", estado: "cargando", pagina: 0, zoom: 1 });
  expect(e.activa).toBe("k1");
});
test("error en una pestaña no toca las otras", () => {
  const e = con(
    { tipo: "abrir", clave: "a", ruta: "/a.pdf" },
    { tipo: "lista", clave: "a", id: 1, info },
    { tipo: "abrir", clave: "b", ruta: "/b.pdf" },
    { tipo: "error", clave: "b", error: { tipo: "Corrupt", detalle: "x" } },
  );
  expect(e.pestanas.find((p) => p.clave === "a")!.estado).toBe("lista");
  expect(e.pestanas.find((p) => p.clave === "b")!.estado).toBe("error");
});
test("bloqueada guarda el id y luego lista", () => {
  const e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "bloqueada", clave: "a", id: 7 });
  expect(e.pestanas[0]).toMatchObject({ estado: "bloqueada", id: 7 });
  const f = reducir(e, { tipo: "lista", clave: "a", id: 7, info });
  expect(f.pestanas[0]).toMatchObject({ estado: "lista", id: 7, info });
});
test("cerrar la activa activa la de la izquierda", () => {
  const e = con(
    { tipo: "abrir", clave: "a", ruta: "/a.pdf" },
    { tipo: "abrir", clave: "b", ruta: "/b.pdf" },
    { tipo: "abrir", clave: "c", ruta: "/c.pdf" },
    { tipo: "activar", clave: "b" },
    { tipo: "cerrar", clave: "b" },
  );
  expect(e.pestanas.map((p) => p.clave)).toEqual(["a", "c"]);
  expect(e.activa).toBe("a");
});
test("cerrar la primera activa la siguiente; cerrar la última deja null", () => {
  let e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "abrir", clave: "b", ruta: "/b.pdf" }, { tipo: "activar", clave: "a" }, { tipo: "cerrar", clave: "a" });
  expect(e.activa).toBe("b");
  e = reducir(e, { tipo: "cerrar", clave: "b" });
  expect(e.activa).toBeNull();
});
test("irAPagina se acota al documento", () => {
  const e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "lista", clave: "a", id: 1, info }, { tipo: "irAPagina", clave: "a", pagina: 99 });
  expect(e.pestanas[0].pagina).toBe(1);
});
test("zoom cambia solo esa pestaña", () => {
  const e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "abrir", clave: "b", ruta: "/b.pdf" }, { tipo: "zoom", clave: "a", zoom: 2 });
  expect(e.pestanas.map((p) => p.zoom)).toEqual([2, 1]);
});
test("buscarPorRuta encuentra una pestaña ya abierta", () => {
  const e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" });
  expect(e.pestanas.find((p) => p.ruta === "/a.pdf")?.clave).toBe("a");
});

test("saltar en una pestaña no mueve las otras", () => {
  const e = con(
    { tipo: "abrir", clave: "a", ruta: "/a.pdf" },
    { tipo: "lista", clave: "a", id: 1, info },
    { tipo: "abrir", clave: "b", ruta: "/b.pdf" },
    { tipo: "lista", clave: "b", id: 2, info },
    { tipo: "irAPagina", clave: "a", pagina: 1, saltar: true },
  );
  const a = e.pestanas.find((p) => p.clave === "a")!;
  const b = e.pestanas.find((p) => p.clave === "b")!;
  expect(a.salto).toBe(1);
  expect(b.salto).toBe(0);
  expect(b.pagina).toBe(0);
});
test("seguir el desplazamiento no cuenta como salto", () => {
  const e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "lista", clave: "a", id: 1, info }, { tipo: "irAPagina", clave: "a", pagina: 1 });
  expect(e.pestanas[0].salto).toBe(0);
});
test("existe dice si la pestaña sigue abierta", () => {
  const e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "cerrar", clave: "a" });
  expect(existe(e, "a")).toBe(false);
  expect(existe(con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }), "a")).toBe(true);
});
