// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import type { BloqueTexto, DocInfo, EstiloTexto } from "../api";
import {
  agregar, cajaDe, conEstilo, conMarca, conTapa, conTexto, crearMarca, deshacer, editarBloque, editarElemento, leerPref, mover,
  cambiarCaja, hayCambios, moverDesde, paraGuardar, permisos, PREF_DEFECTO, quitar, rehacer, seleccionar, terminarEdicion, vacio, type Elemento,
  HOLGURA_CORTE, motivoBloqueo, ordenVista, paraRecordar, tapasSoloCubren,
} from "./estado";
import aplicarRs from "../../../crates/ncs-pdf-core/src/editar/aplicar.rs?raw";

const estilo: EstiloTexto = { familia: "helvetica", negrita: false, cursiva: false, tamano: 12, color: [0, 0, 0], alineacion: "izquierda" };
const A4 = { width: 595, height: 842 };

const texto = (clave: string, t = "Hola", x = 100, y = 100): Elemento => ({ clave, tipo: "texto", pagina: 0, x, y, ancho: 200, texto: t, estilo });
const tapa = (clave: string): Elemento => ({ clave, tipo: "tapa", pagina: 1, rect: { x0: 10, y0: 20, x1: 110, y1: 60 }, color: [255, 255, 255], borrar: true });

const bloque: BloqueTexto = {
  pagina: 0,
  indice: 3,
  rect: { x0: 72, y0: 100, x1: 300, y1: 130 },
  lineas: [
    { rect: { x0: 72, y0: 100, x1: 300, y1: 114 }, base: 111, texto: "Primera línea" },
    { rect: { x0: 72, y0: 116, x1: 200, y1: 130 }, base: 127, texto: "segunda" },
  ],
  texto: "Primera línea segunda",
  fuente: "Calibri-Bold",
  familia: "helvetica",
  negrita: true,
  cursiva: false,
  tamano: 11,
  color: [20, 20, 20],
  interlineado: 16,
  alineacion: "izquierda",
  disponibles: "Primeralínsgud ",
  fondo: [255, 255, 255],
};

const info = (cambios: Partial<DocInfo> = {}): DocInfo => ({
  page_count: 1, pages: [{ ...A4, rotacion: 0 }], title: null, path: "/a.pdf", firmado: false, anotaciones: false, cifrado: false,
  firmas_digitales: false, permite_editar: true, permite_anotar: true, permite_imprimir: true, docmdp: null, ...cambios,
});

test("agregar selecciona; con editar queda editándose", () => {
  let f = agregar(vacio(), texto("a"));
  expect(f.seleccion).toBe("a");
  expect(f.editando).toBeNull();
  f = agregar(f, texto("b", ""), { editar: true });
  expect(f.seleccion).toBe("b");
  expect(f.editando).toBe("b");
});

test("un cuadro nuevo que queda vacío desaparece sin dejar un paso en el historial", () => {
  let f = agregar(vacio(), tapa("t"));
  f = agregar(f, texto("a", ""), { editar: true });
  f = terminarEdicion(f);
  expect(f.elementos.map((e) => e.clave)).toEqual(["t"]);
  expect(f.pasado).toHaveLength(1);
  expect(f.editando).toBeNull();
});

test("hay cambios: un cuadro vacío o un párrafo sin tocar, mientras se escriben, no cuentan", () => {
  expect(hayCambios(agregar(vacio(), texto("a", ""), { editar: true }))).toBe(false);
  expect(hayCambios(editarBloque(vacio(), bloque, "b"))).toBe(false);
  expect(hayCambios(agregar(vacio(), texto("a", "x"), { editar: true }))).toBe(true);
  expect(hayCambios(agregar(vacio(), tapa("t")))).toBe(true);
});

test("escribir en un cuadro nuevo es un solo paso con su creación", () => {
  let f = agregar(vacio(), texto("a", ""), { editar: true });
  f = conTexto(f, "a", "H");
  f = conTexto(f, "a", "Ho");
  f = conTexto(f, "a", "Hola");
  f = terminarEdicion(f);
  expect(f.elementos[0]).toMatchObject({ texto: "Hola" });
  expect(f.pasado).toHaveLength(1);
  f = deshacer(f);
  expect(f.elementos).toEqual([]);
  f = rehacer(f);
  expect(f.elementos[0]).toMatchObject({ texto: "Hola" });
});

test("editar un bloque toma su estilo; sin cambios se descarta al terminar", () => {
  let f = editarBloque(vacio(), bloque, "b1");
  const e = f.elementos[0];
  expect(e).toMatchObject({ tipo: "bloque", texto: "Primera línea segunda", pagina: 0 });
  if (e.tipo !== "bloque") throw new Error();
  expect(e.estilo).toEqual({ familia: "original", negrita: true, cursiva: false, tamano: 11, color: [20, 20, 20], alineacion: "izquierda", interlineado: 16 });
  expect(f.editando).toBe("b1");
  f = terminarEdicion(f);
  expect(f.elementos).toEqual([]);
  expect(f.pasado).toEqual([]);
});

test("un bloque ya editado se vuelve a abrir (no se duplica)", () => {
  let f = editarBloque(vacio(), bloque, "b1");
  f = conTexto(f, "b1", "Otro texto");
  f = terminarEdicion(f);
  f = editarBloque(f, bloque, "b2");
  expect(f.elementos.map((e) => e.clave)).toEqual(["b1"]);
  expect(f.editando).toBe("b1");
});

test("letra Original: negrita y cursiva son las del bloque; un cuadro nuevo no usa Original", () => {
  let f = editarBloque(vacio(), bloque, "b1");
  f = conEstilo(f, "b1", { familia: "times", negrita: false });
  let e = f.elementos[0];
  expect(e.tipo === "bloque" && e.estilo).toMatchObject({ familia: "times", negrita: false });
  f = conEstilo(f, "b1", { familia: "original" });
  e = f.elementos[0];
  expect(e.tipo === "bloque" && e.estilo).toMatchObject({ familia: "original", negrita: true, cursiva: false });
  let g = agregar(vacio(), texto("a"));
  g = conEstilo(g, "a", { familia: "original" });
  expect(g.elementos[0].tipo === "texto" && g.elementos[0].estilo.familia).toBe("helvetica");
});

test("cambiar el tamaño escala el interlineado", () => {
  let f = editarBloque(vacio(), bloque, "b1");
  f = conEstilo(f, "b1", { tamano: 22 });
  const e = f.elementos[0];
  expect(e.tipo === "bloque" && e.estilo).toMatchObject({ tamano: 22, interlineado: 32 });
});

test("mover queda dentro de la página; un arrastre es un paso", () => {
  let f = agregar(vacio(), tapa("t"));
  for (let i = 1; i <= 20; i++) f = mover(f, "t", 1, 1, A4, "arr-1");
  expect(f.elementos[0]).toMatchObject({ rect: { x0: 30, y0: 40, x1: 130, y1: 80 } });
  expect(f.pasado).toHaveLength(2);
  f = mover(f, "t", -1000, 0, A4);
  expect(f.elementos[0]).toMatchObject({ rect: { x0: 0, x1: 100 } });
  f = deshacer(deshacer(f));
  expect(f.elementos[0]).toMatchObject({ rect: { x0: 10, y0: 20 } });
});

test("mover marcas: línea, trazo, resaltado y nota", () => {
  const ms: Elemento[] = [
    { clave: "l", tipo: "marca", marca: { tipo: "linea", pagina: 0, a: [10, 10], b: [50, 30], flecha: true, color: [0, 0, 0], grosor: 2, opacidad: 1 } },
    { clave: "p", tipo: "marca", marca: { tipo: "trazo", pagina: 0, trazos: [[[10, 10], [20, 20]]], color: [0, 0, 0], grosor: 2, opacidad: 1 } },
    { clave: "r", tipo: "marca", marca: { tipo: "resaltado", pagina: 0, quads: [[10, 10, 50, 10, 10, 20, 50, 20]], color: [255, 255, 0], opacidad: 1 } },
    { clave: "n", tipo: "marca", marca: { tipo: "nota", pagina: 0, x: 10, y: 10, texto: "", color: [255, 200, 0] } },
  ];
  let f = vacio();
  for (const m of ms) f = agregar(f, m);
  for (const m of ms) f = mover(f, m.clave, 5, 7, A4);
  const por = Object.fromEntries(f.elementos.map((e) => [e.clave, e.tipo === "marca" ? e.marca : null]));
  expect(por.l).toMatchObject({ a: [15, 17], b: [55, 37] });
  expect(por.p).toMatchObject({ trazos: [[[15, 17], [25, 27]]] });
  expect(por.r).toMatchObject({ quads: [[15, 17, 55, 17, 15, 27, 55, 27]] });
  expect(por.n).toMatchObject({ x: 15, y: 17 });
});

test("moverDesde cuenta desde donde empezó el arrastre (acotado a la página)", () => {
  let f = agregar(vacio(), tapa("t"));
  const desde = f.elementos[0];
  f = moverDesde(f, desde, 5, 5, A4, "a");
  f = moverDesde(f, desde, 12, -3, A4, "a");
  expect(f.elementos[0]).toMatchObject({ rect: { x0: 22, y0: 17, x1: 122, y1: 57 } });
  f = moverDesde(f, desde, 0, -500, A4, "a");
  expect(f.elementos[0]).toMatchObject({ rect: { y0: 0, y1: 40 } });
  expect(f.pasado).toHaveLength(2);
});

test("los bloques editados no se mueven", () => {
  let f = editarBloque(vacio(), bloque, "b1");
  f = conTexto(f, "b1", "x");
  expect(mover(f, "b1", 5, 5, A4)).toBe(f);
});

test("cajaDe: texto, tapa, línea y nota", () => {
  expect(cajaDe(tapa("t"))).toEqual({ x: 10, y: 20, ancho: 100, alto: 40 });
  // Dos líneas de 12 pt con interlineado 1,2.
  expect(cajaDe(texto("a", "uno\ndos"))).toEqual({ x: 100, y: 100, ancho: 200, alto: 28.8 });
  expect(cajaDe({ clave: "l", tipo: "marca", marca: { tipo: "linea", pagina: 0, a: [50, 30], b: [10, 10], flecha: false, color: [0, 0, 0], grosor: 2, opacidad: 1 } })).toEqual({ x: 10, y: 10, ancho: 40, alto: 20 });
  expect(cajaDe({ clave: "n", tipo: "marca", marca: { tipo: "nota", pagina: 0, x: 5, y: 6, texto: "", color: [0, 0, 0] } })).toEqual({ x: 5, y: 6, ancho: 20, alto: 20 });
});

test("cambiarCaja: ancho del texto, tamaño de la tapa y del rectángulo", () => {
  let f = agregar(agregar(vacio(), texto("a")), tapa("t"));
  f = cambiarCaja(f, "a", { x: 100, y: 100, ancho: 5, alto: 0 });
  expect(f.elementos[0]).toMatchObject({ ancho: 20 });
  f = cambiarCaja(f, "t", { x: 10, y: 20, ancho: 50, alto: 10 });
  expect(f.elementos[1]).toMatchObject({ rect: { x0: 10, y0: 20, x1: 60, y1: 30 } });
});

test("tapa, marca, quitar y seleccionar", () => {
  let f = agregar(vacio(), tapa("t"));
  f = conTapa(f, "t", { borrar: false, color: [0, 0, 0] });
  expect(f.elementos[0]).toMatchObject({ borrar: false, color: [0, 0, 0] });
  f = agregar(f, { clave: "m", tipo: "marca", marca: { tipo: "rectangulo", pagina: 0, rect: { x0: 0, y0: 0, x1: 10, y1: 10 }, color: [0, 0, 0], grosor: 1, opacidad: 1 } });
  f = conMarca(f, "m", { grosor: 4, opacidad: 0.5 });
  expect(f.elementos[1]).toMatchObject({ marca: { grosor: 4, opacidad: 0.5 } });
  f = seleccionar(f, "t");
  f = quitar(f, "t");
  expect(f.seleccion).toBeNull();
  expect(quitar(f, "nada")).toBe(f);
  expect(conMarca(f, "m", { grosor: 4 })).toBe(f);
});

test("seleccionar otro termina la edición en curso", () => {
  let f = agregar(vacio(), tapa("t"));
  f = agregar(f, texto("a", ""), { editar: true });
  f = seleccionar(f, "t");
  expect(f.editando).toBeNull();
  expect(f.elementos.map((e) => e.clave)).toEqual(["t"]);
  f = editarElemento(f, "t");
  expect(f.editando).toBeNull(); // una tapa no se escribe
});

test("paraGuardar arma las ediciones del motor", () => {
  let f = agregar(vacio(), texto("a", "Nuevo"));
  f = agregar(f, texto("vacio", "   "));
  f = editarBloque(f, bloque, "b1");
  f = conTexto(f, "b1", "Cambiado");
  f = terminarEdicion(f);
  f = agregar(f, tapa("t"));
  f = agregar(f, { clave: "n", tipo: "marca", marca: { tipo: "nota", pagina: 0, x: 1, y: 2, texto: "ojo", color: [1, 2, 3] } });
  const ed = paraGuardar(f);
  expect(ed.textos).toEqual([{ pagina: 0, rect: { x0: 100, y0: 100, x1: 300, y1: 114.4 }, texto: "Nuevo", estilo }]);
  expect(ed.bloques).toEqual([
    {
      pagina: 0, indice: 3, rect: bloque.rect, texto: "Cambiado",
      estilo: { familia: "original", negrita: true, cursiva: false, tamano: 11, color: [20, 20, 20], alineacion: "izquierda", interlineado: 16 },
    },
  ]);
  expect(ed.tapas).toEqual([{ pagina: 1, rect: { x0: 10, y0: 20, x1: 110, y1: 60 }, color: [255, 255, 255], borrar: true }]);
  expect(ed.marcas).toEqual([{ tipo: "nota", pagina: 0, x: 1, y: 2, texto: "ojo", color: [1, 2, 3] }]);
});

test("crearMarca según la herramienta, con las preferencias", () => {
  const p = PREF_DEFECTO;
  expect(crearMarca("resaltar", 0, { quads: [[0, 0, 1, 0, 0, 1, 1, 1]] }, p)).toMatchObject({ tipo: "resaltado", color: p.marcas.resaltar.color });
  expect(crearMarca("subrayar", 0, { quads: [] }, p)).toBeNull();
  expect(crearMarca("flecha", 2, { a: [0, 0], b: [10, 10] }, p)).toMatchObject({ tipo: "linea", flecha: true, pagina: 2 });
  expect(crearMarca("linea", 0, { a: [0, 0], b: [10, 0] }, p)).toMatchObject({ tipo: "linea", flecha: false });
  expect(crearMarca("linea", 0, { a: [0, 0], b: [1, 1] }, p)).toBeNull();
  expect(crearMarca("rectangulo", 0, { rect: { x0: 30, y0: 30, x1: 10, y1: 10 } }, p)).toMatchObject({ rect: { x0: 10, y0: 10, x1: 30, y1: 30 } });
  expect(crearMarca("rectangulo", 0, { rect: { x0: 0, y0: 0, x1: 2, y1: 50 } }, p)).toBeNull();
  expect(crearMarca("lapiz", 0, { puntos: [[0, 0], [5, 5]] }, p)).toMatchObject({ tipo: "trazo", trazos: [[[0, 0], [5, 5]]] });
  expect(crearMarca("nota", 0, { x: 3, y: 4 }, p)).toMatchObject({ tipo: "nota", x: 3, y: 4, texto: "" });
});

test("permisos: firmado, certificado y restricciones del autor", () => {
  expect(permisos(info())).toEqual({ contenido: null, marcas: null, incremental: false });
  expect(permisos(info({ firmas_digitales: true }))).toEqual({ contenido: "firmado", marcas: null, incremental: true });
  expect(permisos(info({ docmdp: 3 }))).toEqual({ contenido: "firmado", marcas: null, incremental: true });
  expect(permisos(info({ docmdp: 2, firmas_digitales: true }))).toEqual({ contenido: "firmado", marcas: "certificado", incremental: true });
  expect(permisos(info({ docmdp: 1 })).marcas).toBe("certificado");
  expect(permisos(info({ permite_editar: false, permite_anotar: false }))).toEqual({ contenido: "restringido", marcas: "restringido", incremental: false });
});

test("preferencias: lo inválido vuelve al valor por defecto", () => {
  expect(leerPref(null)).toEqual(PREF_DEFECTO);
  expect(leerPref("{basura")).toEqual(PREF_DEFECTO);
  const p = leerPref(JSON.stringify({ estilo: { ...PREF_DEFECTO.estilo, tamano: 18, familia: "times" }, tapa: { color: [1, 2, 3], borrar: false } }));
  expect(p.estilo).toMatchObject({ tamano: 18, familia: "times" });
  // «Solo cubrir» no se recuerda: cada vez se empieza borrando de verdad.
  expect(p.tapa).toEqual({ color: [1, 2, 3], borrar: true });
  expect(leerPref(JSON.stringify({ estilo: { familia: "comic", tamano: -3 } })).estilo).toEqual(PREF_DEFECTO.estilo);
});

test("vaciar un cuadro que ya existía lo quita (no vuelve al texto viejo) y se deshace al texto anterior", () => {
  let f = agregar(vacio(), texto("a", ""), { editar: true });
  f = conTexto(f, "a", "hola");
  f = terminarEdicion(f);
  f = editarElemento(f, "a");
  f = conTexto(f, "a", "");
  f = terminarEdicion(f);
  expect(f.elementos).toEqual([]);
  f = deshacer(f);
  expect(f.elementos.map((e) => e.tipo === "texto" && e.texto)).toEqual(["hola"]);
});

test("un párrafo reabierto que vuelve al texto original se quita; deshacer trae lo editado", () => {
  let f = editarBloque(vacio(), bloque, "b1");
  f = conTexto(f, "b1", "Otro");
  f = terminarEdicion(f);
  f = editarBloque(f, bloque, "b2");
  f = conTexto(f, "b1", bloque.texto);
  f = terminarEdicion(f);
  expect(f.elementos).toEqual([]);
  f = deshacer(f);
  expect(f.elementos.map((e) => e.tipo === "bloque" && e.texto)).toEqual(["Otro"]);
});

test("paraGuardar no manda párrafos sin cambios (p. ej., después de deshacer)", () => {
  let f = editarBloque(vacio(), bloque, "b1");
  f = conTexto(f, "b1", "Otro");
  f = terminarEdicion(f);
  f = conEstilo(f, "b1", { tamano: 20 });
  f = conTexto(f, "b1", bloque.texto);
  f = conEstilo(f, "b1", { tamano: 11 });
  expect(paraGuardar(f).bloques).toEqual([]);
});

test("«solo cubrir» no se guarda en las preferencias", () => {
  const p = { ...PREF_DEFECTO, tapa: { color: [9, 9, 9] as [number, number, number], borrar: false } };
  expect(paraRecordar(p).tapa).toEqual({ color: [9, 9, 9], borrar: true });
  expect(leerPref(JSON.stringify(paraRecordar(p))).tapa.borrar).toBe(true);
});

test("tapasSoloCubren cuenta las tapas que dejan el contenido en el archivo", () => {
  let f = agregar(vacio(), tapa("t1"));
  expect(tapasSoloCubren(f)).toBe(0);
  f = agregar(f, { ...tapa("t2"), borrar: false } as Elemento);
  f = agregar(f, { ...tapa("t3"), borrar: false } as Elemento);
  expect(tapasSoloCubren(f)).toBe(2);
});

test("las notas vacías no se guardan ni cuentan como cambios", () => {
  const nota = (clave: string, t: string): Elemento => ({ clave, tipo: "marca", marca: { tipo: "nota", pagina: 0, x: 1, y: 2, texto: t, color: [1, 2, 3] } });
  let f = agregar(vacio(), nota("n1", ""));
  f = agregar(f, nota("n2", "  \n "));
  expect(hayCambios(f)).toBe(false);
  expect(paraGuardar(f).marcas).toEqual([]);
  f = agregar(f, nota("n3", "ojo"));
  expect(hayCambios(f)).toBe(true);
  expect(paraGuardar(f).marcas).toEqual([{ tipo: "nota", pagina: 0, x: 1, y: 2, texto: "ojo", color: [1, 2, 3] }]);
});

test("ordenVista: como el motor, primero todas las tapas y después el texto (el fondo de un párrafo, debajo de todo)", () => {
  let f = agregar(vacio(), texto("a"));
  f = editarBloque(f, bloque, "b1");
  f = conTexto(f, "b1", "Otro");
  f = terminarEdicion(f);
  f = agregar(f, tapa("t"));
  const o = ordenVista(f.elementos);
  expect(o.fondos.map((e) => e.clave)).toEqual(["b1"]);
  expect(o.tapas.map((e) => e.clave)).toEqual(["t"]);
  expect(o.escritos.map((e) => e.clave)).toEqual(["a", "b1"]);
});

test("la holgura del corte de un párrafo es la del motor", () => {
  const m = /const HOLGURA_CORTE: f32 = ([\d.]+);/.exec(aplicarRs);
  expect(m).not.toBeNull();
  expect(HOLGURA_CORTE).toBe(Number(m![1]));
});

test("motivoBloqueo: por qué no se puede usar una herramienta", () => {
  expect(motivoBloqueo(info(), "tapar")).toBeNull();
  expect(motivoBloqueo(info({ firmas_digitales: true }), "tapar")).toBe("editar.avisoFirmadoBreve");
  expect(motivoBloqueo(info({ firmas_digitales: true }), "resaltar")).toBeNull();
  expect(motivoBloqueo(info({ permite_editar: false }), "editarTexto")).toBe("editar.avisoRestringido");
  expect(motivoBloqueo(info({ docmdp: 1 }), "resaltar")).toBe("editar.avisoFirmadoSinMarcas");
  expect(motivoBloqueo(info({ docmdp: 2 }), "agregarTexto")).toBe("editar.avisoFirmadoSinMarcas");
  expect(motivoBloqueo(info({ permite_anotar: false }), "nota")).toBe("editar.avisoSinAnotar");
  expect(motivoBloqueo(info({ permite_anotar: false }), "agregarTexto")).toBeNull();
});
