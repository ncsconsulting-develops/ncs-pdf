// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { describe, expect, test } from "vitest";
import type { PaginaRef } from "../api";
import {
  borrar, deshacer, desdeDocumento, hayCambios, insertar, limpiarSeleccion, mover, moverArrastrando, rehacer, rotar, seleccionar,
  seleccionarTodo, type Organizar,
} from "./receta";

const pags = (o: Organizar) => o.paginas.map((p) => p.page);
const conSel = (o: Organizar, ...i: number[]) => i.reduce((a, x) => seleccionar(a, x, "alternar"), limpiarSeleccion(o));

describe("receta", () => {
  test("desdeDocumento arma una página por página sin rotación", () => {
    const o = desdeDocumento(7, 3);
    expect(o.paginas).toEqual([0, 1, 2].map((page) => ({ doc: 7, page, rotacion: 0 })));
    expect(o.seleccion).toEqual([]);
  });

  test("rotar suma y normaliza", () => {
    let o = conSel(desdeDocumento(1, 2), 0);
    o = rotar(rotar(rotar(o, 90), 90), 90);
    expect(o.paginas[0].rotacion).toBe(270);
    o = rotar(o, 90);
    expect(o.paginas[0].rotacion).toBe(0);
    o = rotar(o, -90);
    expect(o.paginas[0].rotacion).toBe(270);
    expect(o.paginas[1].rotacion).toBe(0);
  });

  test("borrar quita la selección", () => {
    const o = borrar(conSel(desdeDocumento(1, 4), 1, 3));
    expect(pags(o)).toEqual([0, 2]);
    expect(o.seleccion).toEqual([]);
  });

  test("mover hacia adelante y hacia atrás", () => {
    const base = desdeDocumento(1, 5); // a b c d e = 0 1 2 3 4
    const adelante = mover(conSel(base, 1, 3), 5);
    expect(pags(adelante)).toEqual([0, 2, 4, 1, 3]);
    expect(adelante.seleccion).toEqual([3, 4]);
    const atras = mover(conSel(base, 3), 0);
    expect(pags(atras)).toEqual([3, 0, 1, 2, 4]);
    expect(atras.seleccion).toEqual([0]);
    const dentro = conSel(base, 1, 2);
    expect(mover(dentro, 2)).toBe(dentro);
    expect(mover(dentro, 3)).toBe(dentro);
    expect(mover(dentro, 1)).toBe(dentro);
  });

  test("insertar en el medio", () => {
    const nuevas: PaginaRef[] = [{ doc: 2, page: 0, rotacion: 0 }, { doc: 2, page: 1, rotacion: 0 }];
    const o = insertar(desdeDocumento(1, 3), 1, nuevas);
    expect(o.paginas.map((p) => `${p.doc}:${p.page}`)).toEqual(["1:0", "2:0", "2:1", "1:1", "1:2"]);
    expect(o.seleccion).toEqual([1, 2]);
  });

  test("deshacer y rehacer", () => {
    let o = desdeDocumento(1, 4);
    o = borrar(conSel(o, 0)); // 1 2 3
    o = borrar(conSel(o, 0)); // 2 3
    o = rotar(conSel(o, 0), 90);
    o = deshacer(deshacer(o));
    expect(pags(o)).toEqual([1, 2, 3]);
    o = rehacer(o);
    expect(pags(o)).toEqual([2, 3]);
    expect(o.futuro.length).toBe(1);
    o = borrar(conSel(o, 1));
    expect(o.futuro).toEqual([]);
    expect(rehacer(o)).toBe(o);
  });

  test("sin selección no ensucia el historial", () => {
    const o = desdeDocumento(1, 3);
    expect(rotar(o, 90)).toBe(o);
    expect(borrar(o)).toBe(o);
    expect(mover(o, 0)).toBe(o);
    expect(insertar(o, 0, [])).toBe(o);
    expect(deshacer(o)).toBe(o);
  });

  test("selección por rango con shift", () => {
    let o = seleccionar(desdeDocumento(1, 6), 1, "solo");
    o = seleccionar(o, 4, "rango");
    expect(o.seleccion).toEqual([1, 2, 3, 4]);
    o = seleccionar(o, 2, "alternar");
    expect(o.seleccion).toEqual([1, 3, 4]);
    expect(seleccionar(desdeDocumento(1, 3), 2, "rango").seleccion).toEqual([2]);
    expect(seleccionarTodo(o).seleccion).toEqual([0, 1, 2, 3, 4, 5]);
  });

  test("historial acotado a 100", () => {
    let o = conSel(desdeDocumento(1, 1), 0);
    for (let i = 0; i < 150; i++) o = rotar(o, 90);
    expect(o.pasado.length).toBe(100);
  });

  test("hayCambios", () => {
    const o = desdeDocumento(1, 2);
    const original = o.paginas;
    expect(hayCambios(o, original)).toBe(false);
    const rotada = rotar(conSel(o, 0), 90);
    expect(hayCambios(rotada, original)).toBe(true);
    expect(hayCambios(rotar(rotada, -90), original)).toBe(false);
  });
});

describe("arrastrar", () => {
  test("arrastrar una página no seleccionada (con ⌘ o ⇧) la suma a la selección que se mueve", () => {
    const base = conSel(desdeDocumento(1, 5), 0); // seleccionada la 0; se arrastra la 3 con ⌘
    const o = moverArrastrando(base, 3, 5);
    expect(pags(o)).toEqual([1, 2, 4, 0, 3]);
  });
  test("arrastrar una página ya seleccionada mueve la selección tal cual", () => {
    const base = conSel(desdeDocumento(1, 5), 1, 2);
    expect(pags(moverArrastrando(base, 2, 0))).toEqual([1, 2, 0, 3, 4]);
  });
});
