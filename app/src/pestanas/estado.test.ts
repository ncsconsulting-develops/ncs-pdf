// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { describe, expect, test } from "vitest";
import { borrar, desdeDocumento, seleccionar } from "../organizador/receta";
import { cambiosEditar, cambiosFirmar, cambiosOrganizar, conCambios, existe, inicial, otrasConCambios, reducir, type Estado } from "./estado";
import type { DocInfo } from "../api";
import { vacio as firmarVacio } from "../firmar/estado";
import { agregar as agregarEdicion, vacio as editarVacio } from "../editar/estado";

const info: DocInfo = { page_count: 2, pages: [{ width: 595, height: 842, rotacion: 0 }, { width: 595, height: 842, rotacion: 0 }], title: null, path: "/a.pdf", firmado: false, anotaciones: false, cifrado: false, firmas_digitales: false, permite_editar: true, permite_anotar: true, permite_imprimir: true, docmdp: null };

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

describe("organizar", () => {
  const lista = () => con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "lista", clave: "a", id: 1, info });
  const pa = (e: Estado) => e.pestanas.find((p) => p.clave === "a")!;

  test("organizar crea la receta una sola vez", () => {
    let e = reducir(lista(), { tipo: "organizar", clave: "a" });
    expect(pa(e).modo).toBe("organizar");
    expect(pa(e).organizar?.paginas.length).toBe(2);
    const cambiada = borrar(seleccionar(pa(e).organizar!, 0, "solo"));
    e = reducir(e, { tipo: "receta", clave: "a", organizar: cambiada });
    e = reducir(e, { tipo: "leer", clave: "a" });
    expect(pa(e).modo).toBe("leer");
    e = reducir(e, { tipo: "organizar", clave: "a" });
    expect(pa(e).organizar).toBe(cambiada);
  });

  test("organizar sin documento listo no hace nada", () => {
    const e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" });
    expect(reducir(e, { tipo: "organizar", clave: "a" })).toEqual(e);
  });

  test("extras se acumulan", () => {
    let e = reducir(lista(), { tipo: "extras", clave: "a", id: 5 });
    e = reducir(e, { tipo: "extras", clave: "a", id: 6 });
    expect(pa(e).extras).toEqual([5, 6]);
  });

  test("guardado limpia la receta", () => {
    let e = reducir(lista(), { tipo: "organizar", clave: "a" });
    e = reducir(e, { tipo: "guardado", clave: "a" });
    expect(pa(e).organizar).toBeNull();
    expect(pa(e).modo).toBe("leer");
  });

  test("receta de otra pestaña no cambia la activa", () => {
    let e = reducir(lista(), { tipo: "organizar", clave: "a" });
    e = reducir(e, { tipo: "abrir", clave: "b", ruta: "/b.pdf" });
    const otra = desdeDocumento(9, 1);
    e = reducir(e, { tipo: "receta", clave: "a", organizar: otra });
    expect(e.activa).toBe("b");
    expect(pa(e).organizar).toBe(otra);
    expect(e.pestanas.find((p) => p.clave === "b")!.organizar).toBeNull();
  });

  test("composición nueva abre una pestaña en modo organizar", () => {
    const o = desdeDocumento(3, 2);
    const e = reducir(inicial, { tipo: "composicion", clave: "c", titulo: "Sin título", organizar: o, extras: [3, 4] });
    const p = e.pestanas[0];
    expect(e.activa).toBe("c");
    expect(p).toMatchObject({ modo: "organizar", organizar: o, extras: [3, 4], estado: "lista", id: null, ruta: "" });
    expect(reducir(e, { tipo: "leer", clave: "c" })).toEqual(e);
  });
});

test("recargar vuelve a cargando, limpia la receta y conserva el zoom", () => {
  let e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "lista", clave: "a", id: 1, info }, { tipo: "zoom", clave: "a", zoom: 2 });
  e = reducir(e, { tipo: "irAPagina", clave: "a", pagina: 1 });
  e = reducir(e, { tipo: "organizar", clave: "a" });
  e = reducir(e, { tipo: "extras", clave: "a", id: 7 });
  e = reducir(e, { tipo: "recargar", clave: "a" });
  expect(e.pestanas[0]).toMatchObject({ estado: "cargando", id: null, info: undefined, organizar: null, modo: "leer", extras: [], zoom: 2, pagina: 0 });
});

test("conCambios: sin receta no; receta igual al original no; composición nueva sí", () => {
  let e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "lista", clave: "a", id: 1, info });
  expect(conCambios(e.pestanas[0])).toBe(false);
  e = reducir(e, { tipo: "organizar", clave: "a" });
  expect(conCambios(e.pestanas[0])).toBe(false);
  e = reducir(e, { tipo: "receta", clave: "a", organizar: borrar(seleccionar(e.pestanas[0].organizar!, 0, "solo")) });
  expect(conCambios(e.pestanas[0])).toBe(true);
  const c = reducir(inicial, { tipo: "composicion", clave: "c", titulo: "x", organizar: desdeDocumento(3, 1), extras: [3] });
  expect(conCambios(c.pestanas[0])).toBe(true);
});

test("otrasConCambios: pestañas de esa ruta con cambios, salvo la indicada", () => {
  let e = con(
    { tipo: "abrir", clave: "a", ruta: "/a.pdf" },
    { tipo: "lista", clave: "a", id: 1, info },
    { tipo: "abrir", clave: "b", ruta: "/b.pdf" },
    { tipo: "lista", clave: "b", id: 2, info },
  );
  expect(otrasConCambios(e, "/a.pdf")).toEqual([]);
  e = reducir(e, { tipo: "organizar", clave: "a" });
  e = reducir(e, { tipo: "receta", clave: "a", organizar: borrar(seleccionar(e.pestanas[0].organizar!, 0, "solo")) });
  expect(otrasConCambios(e, "/a.pdf").map((p) => p.clave)).toEqual(["a"]);
  expect(otrasConCambios(e, "/a.pdf", "a")).toEqual([]);
  expect(otrasConCambios(e, "/b.pdf")).toEqual([]);
});

test("inicio muestra la pantalla de herramientas sin cerrar pestañas; activar vuelve", () => {
  let e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" });
  e = reducir(e, { tipo: "inicio" });
  expect(e.activa).toBeNull();
  expect(e.pestanas.length).toBe(1);
  e = reducir(e, { tipo: "activar", clave: "a" });
  expect(e.activa).toBe("a");
});

describe("firmar", () => {
  const lista = () => con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "lista", clave: "a", id: 1, info });
  const colocada = { clave: "c1", firma: "f1", pagina: 0, caja: { x: 1, y: 2, ancho: 30, alto: 10 }, fecha: false, rotacion: 0 };

  test("entrar a firmar: modo firmar con las firmas vacías", () => {
    const e = reducir(lista(), { tipo: "firmar", clave: "a" });
    expect(e.pestanas[0].modo).toBe("firmar");
    expect(e.pestanas[0].firmar).toEqual(firmarVacio());
  });

  test("una pestaña que no está lista no entra a firmar", () => {
    const e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "firmar", clave: "a" });
    expect(e.pestanas[0].modo).toBe("leer");
  });

  test("las firmas colocadas cuentan como cambios y se conservan al cambiar de pestaña de la cinta", () => {
    let e = reducir(lista(), { tipo: "firmar", clave: "a" });
    expect(conCambios(e.pestanas[0])).toBe(false);
    e = reducir(e, { tipo: "firmas", clave: "a", firmar: { ...firmarVacio(), colocadas: [colocada], seleccion: "c1" } });
    expect(conCambios(e.pestanas[0])).toBe(true);
    e = reducir(e, { tipo: "leer", clave: "a" });
    expect(e.pestanas[0].firmar?.colocadas).toHaveLength(1);
    e = reducir(e, { tipo: "firmar", clave: "a" });
    expect(e.pestanas[0].firmar?.colocadas).toHaveLength(1);
  });

  test("firmado y recargar vacían las firmas", () => {
    let e = reducir(lista(), { tipo: "firmar", clave: "a" });
    e = reducir(e, { tipo: "firmas", clave: "a", firmar: { ...firmarVacio(), colocadas: [colocada] } });
    expect(reducir(e, { tipo: "firmado", clave: "a" }).pestanas[0].firmar?.colocadas).toEqual([]);
    const r = reducir(e, { tipo: "recargar", clave: "a" }).pestanas[0];
    expect(r.firmar).toBeNull();
    expect(conCambios(r)).toBe(false);
  });

  test("guardar lo organizado no toca las firmas", () => {
    let e = reducir(lista(), { tipo: "firmar", clave: "a" });
    e = reducir(e, { tipo: "firmas", clave: "a", firmar: { ...firmarVacio(), colocadas: [colocada] } });
    e = reducir(e, { tipo: "organizar", clave: "a" });
    e = reducir(e, { tipo: "guardado", clave: "a" });
    expect(e.pestanas[0].firmar?.colocadas).toHaveLength(1);
  });
});

test("cambios de cada tipo por separado (para no perder unos al guardar los otros)", () => {
  let e = con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "lista", clave: "a", id: 1, info }, { tipo: "organizar", clave: "a" });
  expect([cambiosOrganizar(e.pestanas[0]), cambiosFirmar(e.pestanas[0])]).toEqual([false, false]);
  e = reducir(e, { tipo: "receta", clave: "a", organizar: borrar(seleccionar(e.pestanas[0].organizar!, 0, "solo")) });
  e = reducir(e, { tipo: "firmar", clave: "a" });
  expect([cambiosOrganizar(e.pestanas[0]), cambiosFirmar(e.pestanas[0])]).toEqual([true, false]);
  e = reducir(e, { tipo: "firmas", clave: "a", firmar: { ...firmarVacio(), colocadas: [{ clave: "c", firma: "f", pagina: 0, caja: { x: 0, y: 0, ancho: 1, alto: 1 }, fecha: false, rotacion: 0 }] } });
  expect([cambiosOrganizar(e.pestanas[0]), cambiosFirmar(e.pestanas[0])]).toEqual([true, true]);
});

describe("editar", () => {
  const lista = () => con({ tipo: "abrir", clave: "a", ruta: "/a.pdf" }, { tipo: "lista", clave: "a", id: 1, info });
  const tapa = { clave: "t1", tipo: "tapa" as const, pagina: 0, rect: { x0: 0, y0: 0, x1: 10, y1: 10 }, color: [255, 255, 255] as [number, number, number], borrar: true };

  test("entrar a editar: modo editar con las ediciones vacías", () => {
    const e = reducir(lista(), { tipo: "editar", clave: "a" });
    expect(e.pestanas[0].modo).toBe("editar");
    expect(e.pestanas[0].editar).toEqual(editarVacio());
    expect(reducir(con({ tipo: "abrir", clave: "b", ruta: "/b.pdf" }), { tipo: "editar", clave: "b" }).pestanas[0].modo).toBe("leer");
  });

  test("lo editado cuenta como cambios, se conserva al cambiar de pestaña y se vacía al guardar o recargar", () => {
    let e = reducir(lista(), { tipo: "editar", clave: "a" });
    expect(conCambios(e.pestanas[0])).toBe(false);
    e = reducir(e, { tipo: "ediciones", clave: "a", editar: agregarEdicion(editarVacio(), tapa) });
    expect(cambiosEditar(e.pestanas[0])).toBe(true);
    expect(conCambios(e.pestanas[0])).toBe(true);
    expect([cambiosOrganizar(e.pestanas[0]), cambiosFirmar(e.pestanas[0])]).toEqual([false, false]);
    e = reducir(e, { tipo: "leer", clave: "a" });
    e = reducir(e, { tipo: "editar", clave: "a" });
    expect(e.pestanas[0].editar?.elementos).toHaveLength(1);
    expect(reducir(e, { tipo: "editado", clave: "a" }).pestanas[0].editar?.elementos).toEqual([]);
    const r = reducir(e, { tipo: "recargar", clave: "a" }).pestanas[0];
    expect(r.editar).toBeNull();
    expect(conCambios(r)).toBe(false);
  });

  test("una composición nueva no se edita", () => {
    const e = con({ tipo: "composicion", clave: "c", titulo: "x", organizar: { ...desdeDocumento(0, 0) }, extras: [] }, { tipo: "editar", clave: "c" });
    expect(e.pestanas[0].modo).toBe("organizar");
  });
});
