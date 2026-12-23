// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { idDeTecla, recargaLaVista, textoConAtajo, type Tecla } from "./atajos";
import { definicionMenu } from "./definicion";

const menu = definicionMenu((c) => c, "sistema", false);
const tecla = (key: string, code: string, m: Partial<Tecla> = {}): Tecla => ({ key, code, ctrlKey: false, shiftKey: false, altKey: false, metaKey: false, altGr: false, enCampo: false, ...m });
const id = (t: Tecla) => idDeTecla(menu, t);
const ctrl = { ctrlKey: true };

test("los atajos del menú encuentran su opción", () => {
  expect(id(tecla("f", "KeyF", ctrl))).toBe("buscar");
  expect(id(tecla("p", "KeyP", ctrl))).toBe("imprimir");
  expect(id(tecla("o", "KeyO", ctrl))).toBe("abrir");
  expect(id(tecla("S", "KeyS", { ctrlKey: true, shiftKey: true }))).toBe("guardarComo");
  expect(id(tecla("z", "KeyZ", ctrl))).toBe("deshacer");
  expect(id(tecla("Z", "KeyZ", { ctrlKey: true, shiftKey: true }))).toBe("rehacer");
  expect(id(tecla("F", "KeyF", ctrl))).toBe("buscar"); // con Bloq Mayús
});

test("zoom: teclado principal y numérico", () => {
  expect(id(tecla("+", "BracketRight", ctrl))).toBe("acercar");
  expect(id(tecla("+", "Equal", { ctrlKey: true, shiftKey: true }))).toBe("acercar");
  expect(id(tecla("+", "NumpadAdd", ctrl))).toBe("acercar");
  expect(id(tecla("-", "Minus", ctrl))).toBe("alejar");
  expect(id(tecla("-", "NumpadSubtract", ctrl))).toBe("alejar");
  expect(id(tecla("0", "Numpad0", ctrl))).toBe("ajustar");
});

test("Ctrl+Alt y AltGr", () => {
  expect(id(tecla("e", "KeyE", { ctrlKey: true, altKey: true }))).toBe("cintaEditar");
  expect(id(tecla("1", "Digit1", { ctrlKey: true, altKey: true }))).toBe("cintaInicio");
  // En teclado español Windows convierte Ctrl+Alt+E en AltGr+E (€): fuera de un campo es el atajo; dentro, se escribe.
  expect(id(tecla("€", "KeyE", { altGr: true }))).toBe("cintaEditar");
  expect(id(tecla("€", "KeyE", { altGr: true, enCampo: true }))).toBeNull();
});

test("lo demás no es un atajo", () => {
  expect(id(tecla("f", "KeyF"))).toBeNull();
  expect(id(tecla("c", "KeyC", ctrl))).toBeNull();
  expect(id(tecla("a", "KeyA", ctrl))).toBeNull();
  expect(id(tecla("f", "KeyF", { ctrlKey: true, shiftKey: true }))).toBeNull();
  expect(id(tecla("f", "KeyF", { ctrlKey: true, metaKey: true }))).toBeNull();
});

test("las teclas que recargan la vista (cerrarían los documentos)", () => {
  expect(recargaLaVista(tecla("F5", "F5"))).toBe(true);
  expect(recargaLaVista(tecla("F5", "F5", ctrl))).toBe(true);
  expect(recargaLaVista(tecla("r", "KeyR", ctrl))).toBe(true);
  expect(recargaLaVista(tecla("R", "KeyR", { ctrlKey: true, shiftKey: true }))).toBe(true);
  expect(recargaLaVista(tecla("r", "KeyR"))).toBe(false);
});

test("texto del menú en Windows", () => {
  expect(textoConAtajo("Buscar", "CmdOrCtrl+F")).toBe("Buscar\tCtrl+F");
  expect(textoConAtajo("Acercar", "CmdOrCtrl+Plus")).toBe("Acercar\tCtrl++");
  expect(textoConAtajo("Acerca de")).toBe("Acerca de");
});
