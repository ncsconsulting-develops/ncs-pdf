// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import {
  actualizar, agregar, agregarVarias, conFecha, conFormatoFecha, deshacer, girar, paraGuardar, quitar, quitarFirma, quitarTodas, rehacer,
  seleccionar, vacio, type Colocada,
} from "./estado";

const c = (clave: string, firma = "f1", pagina = 0, fecha = false): Colocada => ({
  clave, firma, pagina, fecha, rotacion: 0, caja: { x: 100, y: 200, ancho: 150, alto: 50 },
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
    { pagina: 0, firma: "f1", rect: { x0: 100, y0: 200, x1: 250, y1: 250 }, rotacion: 0 },
    { pagina: 2, firma: "f2", rect: { x0: 100, y0: 200, x1: 250, y1: 250 }, rotacion: 0 },
  ]);
  expect(r.textos).toEqual([{ pagina: 0, x: 100, y: 260, tamano: 10, texto: "04-12-2026" }]);
});

test("deshacer y rehacer: colocar, mover, girar, fecha y quitar", () => {
  let f = agregar(vacio(), c("a"));
  f = actualizar(f, "a", { x: 10, y: 20, ancho: 150, alto: 50 });
  f = girar(f, "a", 90);
  f = conFecha(f, "a", true);
  f = quitar(f, "a");
  expect(f.colocadas).toEqual([]);
  f = deshacer(f);
  expect(f.colocadas[0]).toMatchObject({ fecha: true, rotacion: 90, caja: { x: 10, y: 20 } });
  f = deshacer(f);
  expect(f.colocadas[0]).toMatchObject({ fecha: false, rotacion: 90 });
  f = deshacer(f);
  expect(f.colocadas[0].rotacion).toBe(0);
  f = deshacer(f);
  expect(f.colocadas[0].caja.x).toBe(100);
  f = deshacer(f);
  expect(f.colocadas).toEqual([]);
  expect(deshacer(f)).toBe(f);
  f = rehacer(rehacer(f));
  expect(f.colocadas[0].caja.x).toBe(10);
  // Un cambio nuevo borra lo que se podía rehacer.
  f = conFecha(f, "a", true);
  expect(f.futuro).toEqual([]);
  expect(rehacer(f)).toBe(f);
});

test("un arrastre (mismo grupo) es un solo paso; seleccionar no cuenta", () => {
  let f = agregar(vacio(), c("a"));
  for (let x = 101; x <= 140; x++) f = actualizar(f, "a", { x, y: 200, ancho: 150, alto: 50 }, "arrastre-1");
  f = seleccionar(f, null);
  f = actualizar(f, "a", { x: 300, y: 200, ancho: 150, alto: 50 }, "arrastre-2");
  expect(f.pasado).toHaveLength(3);
  f = deshacer(f);
  expect(f.colocadas[0].caja.x).toBe(140);
  f = deshacer(f);
  expect(f.colocadas[0].caja.x).toBe(100);
});

test("deshacer conserva la selección si la firma sigue; quitar todas se deshace de una vez", () => {
  let f = agregar(agregar(vacio(), c("a")), c("b"));
  f = seleccionar(f, "a");
  f = conFecha(f, "b", true);
  f = deshacer(f);
  expect(f.seleccion).toBe("a");
  f = quitarTodas(f);
  expect(f.colocadas).toEqual([]);
  expect(f.seleccion).toBeNull();
  f = deshacer(f);
  expect(f.colocadas.map((x) => x.clave)).toEqual(["a", "b"]);
  expect(quitarTodas(vacio()).pasado).toEqual([]);
});

test("formato y posición de la fecha del documento se deshacen", () => {
  let f = agregar(vacio(), c("a", "f1", 0, true));
  expect(f.fecha).toBeUndefined();
  f = conFormatoFecha(f, { formato: "aaaa-mm-dd", lado: "debajo" }, undefined);
  expect(f.fecha).toEqual({ formato: "aaaa-mm-dd", lado: "debajo" });
  f = deshacer(f);
  expect(f.fecha).toBeUndefined();
  f = rehacer(f);
  expect(f.fecha?.lado).toBe("debajo");
});

test("borrar una firma de la biblioteca la saca también del historial", () => {
  let f = agregar(vacio(), c("a", "f1"));
  f = agregar(f, c("b", "f2"));
  f = quitarFirma(f, "f1");
  expect(f.colocadas.map((x) => x.clave)).toEqual(["b"]);
  for (const paso of f.pasado) expect(paso.colocadas.every((x) => x.firma !== "f1")).toBe(true);
  f = deshacer(deshacer(f));
  expect(f.colocadas.every((x) => x.firma !== "f1")).toBe(true);
});

test("agregar varias (iniciales) es un solo paso y deja seleccionada la primera", () => {
  let f = agregarVarias(vacio(), [c("a", "f1", 0), c("b", "f1", 1), c("c", "f1", 2)]);
  expect(f.colocadas).toHaveLength(3);
  expect(f.seleccion).toBe("a");
  f = deshacer(f);
  expect(f.colocadas).toEqual([]);
  expect(agregarVarias(vacio(), []).pasado).toEqual([]);
});

test("paraGuardar manda el giro y ubica la fecha junto a la firma girada", () => {
  let f = agregar(vacio(), c("a", "f1", 0, true));
  f = girar(f, "a", 90);
  const A4 = { width: 595, height: 842 };
  const r = paraGuardar(f, { formato: "dd-mm-aaaa", lado: "debajo", idioma: "es", hoy: new Date(2026, 11, 4), tamano: 10 }, [A4]);
  expect(r.estampas[0]).toEqual({ pagina: 0, firma: "f1", rect: { x0: 100, y0: 200, x1: 250, y1: 250 }, rotacion: 90 });
  // Girada 90°, la firma de 150 × 50 ocupa 50 × 150 con centro (175, 225): de y 150 a 300. La fecha va debajo.
  expect(r.textos[0]).toMatchObject({ x: 150, y: 310 });
});

test("el primer cambio de formato de fecha se deshace a la fecha que regía (no a «sin elegir»)", () => {
  const pref = { formato: "dd-mm-aaaa" as const, lado: "derecha" as const };
  let f = conFormatoFecha(agregar(vacio(), c("a")), { formato: "aaaa-mm-dd", lado: "derecha" }, pref);
  f = deshacer(f);
  expect(f.fecha).toEqual(pref);
  // Elegir lo mismo que ya rige no suma un paso.
  expect(conFormatoFecha(f, pref, pref)).toBe(f);
});

test("cambios que no cambian nada no suman pasos", () => {
  const f = girar(agregar(vacio(), c("a")), "a", 90);
  expect(girar(f, "a", 450)).toBe(f);
  expect(conFecha(f, "a", false)).toBe(f);
  expect(actualizar(f, "a", { ...f.colocadas[0].caja })).toBe(f);
});

test("firmar un documento que no permite modificaciones avisa (no bloquea)", async () => {
  const { avisosAlFirmar } = await import("./estado");
  const base = {
    page_count: 1, pages: [], title: null, path: "/x.pdf", firmado: false, anotaciones: true, cifrado: false,
    firmas_digitales: false, permite_editar: true, permite_anotar: true, permite_imprimir: true, docmdp: null,
  };
  expect(avisosAlFirmar(base)).toEqual([]);
  expect(avisosAlFirmar({ ...base, cifrado: true, permite_editar: false })).toEqual(["restringido"]);
  expect(avisosAlFirmar({ ...base, firmas_digitales: true })).toEqual(["digital"]);
  expect(avisosAlFirmar({ ...base, firmas_digitales: true, permite_editar: false })).toEqual(["digital", "restringido"]);
});

test("textos del aviso de documento restringido al firmar (es con usted, en)", async () => {
  const { aplanar } = await import("../i18n");
  const es = aplanar((await import("../locales/es.json")).default);
  const en = aplanar((await import("../locales/en.json")).default);
  expect(es["firmar.avisoRestringidoTexto"]).toBe(
    "Este documento no permite modificaciones. La firma se agrega igual, pero otros programas pueden marcarla como no autorizada. ¿Continuar?",
  );
  expect(es["firmar.avisoRestringidoTitulo"]).toBeTruthy();
  expect(en["firmar.avisoRestringidoTexto"]).toBeTruthy();
  expect(en["firmar.avisoRestringidoTitulo"]).toBeTruthy();
});
