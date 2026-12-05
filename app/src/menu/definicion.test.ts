// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import es from "../locales/es.json";
import en from "../locales/en.json";
import { aplanar, traducir } from "../i18n";
import { definicionMenu, type Item, type Predefinido, type Submenu } from "./definicion";

const todos = (s: Submenu): Item[] => s.items.flatMap((i) => ("id" in i ? [i] : "titulo" in i ? todos(i) : []));
const items = (d: ReturnType<typeof definicionMenu>): Item[] => d.flatMap(todos);

for (const [nombre, dic] of [["es", es], ["en", en]] as const) {
  const t = (k: string, v?: Record<string, string | number>) => traducir(aplanar(dic), k, v);
  test(`menú en ${nombre}: todo traducido`, () => {
    const d = definicionMenu(t);
    const titulos = (s: Submenu): string[] => [s.titulo, ...s.items.flatMap((i) => ("titulo" in i ? titulos(i) : []))];
    for (const x of d.flatMap(titulos)) expect(x).not.toMatch(/^menu\./);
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

test("idioma: submenú después de «Acerca de» con sistema, español e inglés; el elegido marcado", () => {
  for (const pref of ["sistema", "es", "en"] as const) {
    const app = definicionMenu((k) => k, pref)[0];
    const i = app.items.findIndex((x) => "id" in x && x.id === "acerca");
    const sub = app.items[i + 1];
    expect(sub && "titulo" in sub && sub.titulo).toBe("menu.idioma");
    const opciones = (sub as Submenu).items as Item[];
    expect(opciones.map((o) => o.id)).toEqual(["idiomaSistema", "idiomaEs", "idiomaEn"]);
    const elegido = { sistema: "idiomaSistema", es: "idiomaEs", en: "idiomaEn" }[pref];
    expect(opciones.filter((o) => o.marcado).map((o) => o.id)).toEqual([elegido]);
    expect(opciones.every((o) => typeof o.marcado === "boolean")).toBe(true);
  }
});

for (const [nombre, dic] of [["es", es], ["en", en]] as const) {
  test(`idioma: textos del submenú en ${nombre}`, () => {
    const plano = aplanar(dic);
    for (const k of ["idioma", "idiomaSistema", "idiomaEs", "idiomaEn"]) expect(plano[`menu.${k}`], k).toBeTruthy();
  });
}

test("buscar actualizaciones: en el menú de la app, después del idioma, con texto en es y en", () => {
  const app = definicionMenu((k) => k)[0];
  const i = app.items.findIndex((x) => "titulo" in x && x.titulo === "menu.idioma");
  const item = app.items[i + 1];
  expect(item && "id" in item && item.id).toBe("buscarActualizaciones");
  expect((item as Item).texto).toBe("menu.buscarActualizaciones");
  expect(aplanar(es)["menu.buscarActualizaciones"]).toBe("Buscar actualizaciones…");
  expect(aplanar(en)["menu.buscarActualizaciones"]).toBeTruthy();
});

const predefinidos = (d: ReturnType<typeof definicionMenu>): Predefinido[] => {
  const de = (s: Submenu): Predefinido[] => s.items.flatMap((i) => ("predef" in i ? [i] : "titulo" in i ? de(i) : []));
  return d.flatMap(de);
};

test("predefinidos del sistema: todos menos el separador llevan texto propio (muda los deja en inglés si no)", () => {
  const lista = predefinidos(definicionMenu((k) => k)).filter((p) => p.predef !== "Separator");
  expect(lista.length).toBeGreaterThan(0);
  for (const p of lista) expect(p.texto, p.predef).toMatch(/^menu\.sistema\./);
});

for (const [nombre, dic] of [["es", es], ["en", en]] as const) {
  test(`predefinidos del sistema: textos en ${nombre}`, () => {
    const plano = aplanar(dic);
    for (const p of predefinidos(definicionMenu((k) => k)).filter((x) => x.predef !== "Separator")) expect(plano[p.texto!], p.texto).toBeTruthy();
    const t = (k: string, v?: Record<string, string | number>) => traducir(plano, k, v);
    for (const p of predefinidos(definicionMenu(t)).filter((x) => x.predef !== "Separator")) {
      expect(p.texto, p.predef).not.toMatch(/^menu\.|\{/);
    }
  });
}

test("predefinidos del sistema: etiquetas de macOS en español", () => {
  const t = (k: string, v?: Record<string, string | number>) => traducir(aplanar(es), k, v);
  const por = Object.fromEntries(predefinidos(definicionMenu(t)).filter((p) => p.predef !== "Separator").map((p) => [p.predef, p.texto]));
  expect(por).toMatchObject({
    Services: "Servicios",
    Hide: "Ocultar NCS PDF",
    HideOthers: "Ocultar otros",
    ShowAll: "Mostrar todo",
    Cut: "Cortar",
    Copy: "Copiar",
    Paste: "Pegar",
    SelectAll: "Seleccionar todo",
    Minimize: "Minimizar",
    Fullscreen: "Pantalla completa",
    CloseWindow: "Cerrar ventana",
  });
});

test("fuera de macOS: sin Servicios, Ocultar ni Pantalla completa, y sin separadores sobrantes", () => {
  const pc = definicionMenu((k) => k, "sistema", false);
  const todos = (s: { items: unknown[] }[]): unknown[] => s.flatMap((x) => x.items.flatMap((i) => (typeof i === "object" && i && "items" in i ? [i, ...todos([i as { items: unknown[] }])] : [i])));
  const predef = todos(pc).filter((i): i is { predef: string } => typeof i === "object" && i !== null && "predef" in i).map((i) => i.predef);
  for (const p of ["Services", "Hide", "HideOthers", "ShowAll", "Fullscreen"]) expect(predef).not.toContain(p);
  for (const s of pc) {
    const es = (i: unknown) => typeof i === "object" && i !== null && "predef" in i && (i as { predef: string }).predef === "Separator";
    expect(es(s.items[0])).toBe(false);
    expect(es(s.items[s.items.length - 1])).toBe(false);
    s.items.forEach((i, n) => expect(es(i) && es(s.items[n + 1])).toBe(false));
  }
  // Lo demás sigue: salir, copiar/pegar y minimizar.
  expect(predef).toEqual(expect.arrayContaining(["Copy", "Paste", "Minimize"]));
  expect(pc[0].items.some((i) => "id" in i && i.id === "salir")).toBe(true);
  // En Mac no cambia.
  expect(definicionMenu((k) => k)).toEqual(definicionMenu((k) => k, "sistema", true));
});
