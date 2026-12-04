// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import es from "../locales/es.json";
import en from "../locales/en.json";
import { aplanar, traducir } from "../i18n";
import { definicionMenu, type Item } from "./definicion";

const items = (d: ReturnType<typeof definicionMenu>): Item[] => d.flatMap((s) => s.items).filter((i): i is Item => "id" in i);

for (const [nombre, dic] of [["es", es], ["en", en]] as const) {
  const t = (k: string, v?: Record<string, string | number>) => traducir(aplanar(dic), k, v);
  test(`menú en ${nombre}: todo traducido`, () => {
    const d = definicionMenu(t);
    for (const s of d) expect(s.titulo).not.toMatch(/^menu\./);
    for (const i of items(d)) expect(i.texto).not.toMatch(/^menu\./);
  });
}

test("atajos únicos y los esperados", () => {
  const d = definicionMenu((k) => k);
  const atajos = items(d).map((i) => i.atajo).filter(Boolean);
  expect(new Set(atajos).size).toBe(atajos.length);
  const por = Object.fromEntries(items(d).map((i) => [i.id, i.atajo]));
  expect(por).toMatchObject({ abrir: "CmdOrCtrl+O", imprimir: "CmdOrCtrl+P", cerrar: "CmdOrCtrl+W", buscar: "CmdOrCtrl+F", acercar: "CmdOrCtrl+Plus", alejar: "CmdOrCtrl+-", ajustar: "CmdOrCtrl+0" });
});

test("acerca de está en el primer submenú", () => {
  expect(definicionMenu((k) => k)[0].items.some((i) => "id" in i && i.id === "acerca")).toBe(true);
});

test("organizar: atajos nuevos", () => {
  const por = Object.fromEntries(items(definicionMenu((k) => k)).map((i) => [i.id, i.atajo]));
  expect(por).toMatchObject({
    juntar: "CmdOrCtrl+Shift+J",
    guardarComo: "CmdOrCtrl+Shift+S",
    organizar: "CmdOrCtrl+Alt+O",
    deshacer: "CmdOrCtrl+Z",
    rehacer: "CmdOrCtrl+Shift+Z",
  });
});

test("Edición usa deshacer y rehacer propios, no los predefinidos", () => {
  const edicion = definicionMenu((k) => k).find((s) => s.titulo === "menu.edicion")!;
  const predef = edicion.items.filter((i) => "predef" in i).map((i) => ("predef" in i ? i.predef : ""));
  expect(predef).not.toContain("Undo");
  expect(predef).not.toContain("Redo");
  const ids = edicion.items.filter((i): i is Item => "id" in i).map((i) => i.id);
  expect(ids.slice(0, 2)).toEqual(["deshacer", "rehacer"]);
});

test("Salir es propio (⌘Q pasa por la confirmación de cambios sin guardar)", () => {
  const d = definicionMenu((k) => k);
  expect(d[0].items.some((i) => "predef" in i && i.predef === "Quit")).toBe(false);
  expect(items(d).find((i) => i.id === "salir")?.atajo).toBe("CmdOrCtrl+Q");
});

test("cinta: pestañas con atajo y menú Firmar", () => {
  const d = definicionMenu((k) => k);
  const por = Object.fromEntries(items(d).map((i) => [i.id, i.atajo]));
  expect(por).toMatchObject({ cintaInicio: "CmdOrCtrl+Alt+1", organizar: "CmdOrCtrl+Alt+O", cintaFirmar: "CmdOrCtrl+Alt+S" });
  const firmar = d.find((s) => s.titulo === "menu.firmar")!;
  expect(firmar.items.filter((i): i is Item => "id" in i).map((i) => i.id)).toEqual(["dibujarFirma", "importarFirma", "lugaresFirma", "guardarFirmado", "firmaDigital", "verificarFirmas"]);
});

test("cinta Editar con atajo y menú Editar PDF con las mismas herramientas", () => {
  const d = definicionMenu((k) => k);
  const por = Object.fromEntries(items(d).map((i) => [i.id, i.atajo]));
  expect(por).toMatchObject({ cintaEditar: "CmdOrCtrl+Alt+E", agregarTexto: "CmdOrCtrl+Alt+T" });
  const editar = d.find((s) => s.titulo === "menu.editarPdf")!;
  expect(editar.items.filter((i): i is Item => "id" in i).map((i) => i.id)).toEqual([
    "agregarTexto", "editarTexto", "tapar", "resaltar", "subrayar", "tachar", "rectangulo", "linea", "flecha", "lapiz", "nota", "guardarEditado",
  ]);
});

test("convertir: en Archivo después de «Guardar como…», y la pestaña de la cinta con atajo", () => {
  const d = definicionMenu((k) => k);
  const archivo = d.find((s) => s.titulo === "menu.archivo")!;
  const ids = archivo.items.filter((i): i is Item => "id" in i).map((i) => i.id);
  const desde = ids.indexOf("guardarComo");
  expect(ids.slice(desde + 1, desde + 5)).toEqual(["convertirWord", "convertirImagenes", "convertirTexto", "convertirAPdf"]);
  const i = archivo.items.findIndex((x) => "id" in x && x.id === "convertirWord");
  expect(archivo.items[i - 1]).toEqual({ predef: "Separator" });
  const por = Object.fromEntries(items(d).map((x) => [x.id, x.atajo]));
  expect(por.cintaConvertir).toBe("CmdOrCtrl+Alt+C");
});

for (const [nombre, dic] of [["es", es], ["en", en]] as const) {
  test(`convertir: los textos nuevos del menú existen en ${nombre}`, () => {
    const plano = aplanar(dic);
    for (const id of ["convertirWord", "convertirImagenes", "convertirTexto", "convertirAPdf", "cintaConvertir"]) expect(plano[`menu.${id}`], id).toBeTruthy();
  });
}
