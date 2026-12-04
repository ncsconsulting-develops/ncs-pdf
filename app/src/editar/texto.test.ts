// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import type { BloqueTexto, EstiloTexto } from "../api";
import type { Elemento } from "./estado";
import { aHex, avisoLetra, caracteresSinLetra, deHex, familiaCss, fueraDeWinAnsi, nombreCss, primeraBase, sinLetra, topCss } from "./texto";

const estilo: EstiloTexto = { familia: "helvetica", negrita: false, cursiva: false, tamano: 10, color: [0, 0, 0], alineacion: "izquierda" };
const bloque = (disponibles: string | null): BloqueTexto => ({
  pagina: 0, indice: 0, rect: { x0: 0, y0: 0, x1: 100, y1: 20 }, lineas: [{ rect: { x0: 0, y0: 0, x1: 100, y1: 20 }, base: 15, texto: "Hola" }],
  texto: "Hola", fuente: "ArialMT", familia: "helvetica", negrita: false, cursiva: false, tamano: 10, color: [0, 0, 0], interlineado: 12,
  alineacion: "izquierda", disponibles, fondo: [255, 255, 255],
});
const editado = (texto: string, disponibles: string | null, familia: EstiloTexto["familia"] = "original"): Elemento => ({
  clave: "b", tipo: "bloque", pagina: 0, bloque: bloque(disponibles), texto, estilo: { ...estilo, familia },
});

test("WinAnsi cubre el español y los signos comunes; lo demás no", () => {
  expect(fueraDeWinAnsi("Ñandú, «ñ», ¿qué? ¡sí! € – — “” ‘’ … •\n\tº ª")).toBe("");
  expect(fueraDeWinAnsi("Łódź → 漢字 ł Ł")).toBe("Łź→漢字ł");
});

test("con la letra original completa no se pierde nada; si no, lo que no está en WinAnsi sale «?»", () => {
  expect(sinLetra("Hola →", "original", "Hola →")).toBe("");
  expect(sinLetra("Hola →", "original", "Hola")).toBe("→");
  expect(sinLetra("Hola →", "original", null)).toBe("→");
  expect(sinLetra("Hola →", "times", "Hola →")).toBe("→");
});

test("aviso de letra original: no sirve, faltan letras o nada", () => {
  expect(avisoLetra(editado("Hola", "Hola"))).toBeNull();
  expect(avisoLetra(editado("Hola", null))).toEqual({ tipo: "noSirve" });
  expect(avisoLetra(editado("Hoja", "Hola"))).toEqual({ tipo: "faltan", letras: "j" });
  expect(avisoLetra(editado("Hoja", "Hola", "times"))).toBeNull();
});

test("caracteres sin letra de todo lo escrito (sin repetir)", () => {
  const els: Elemento[] = [
    editado("a → b", "ab →"),
    editado("c → d", null),
    { clave: "t", tipo: "texto", pagina: 0, x: 0, y: 0, ancho: 100, texto: "漢 →", estilo },
  ];
  expect(caracteresSinLetra(els)).toBe("→漢");
});

test("letras de la vista previa: las del sistema más parecidas", () => {
  expect(familiaCss("helvetica")).toMatch(/Helvetica/);
  expect(familiaCss("times")).toMatch(/Times/);
  expect(familiaCss("courier")).toMatch(/Courier/);
  expect(familiaCss("notosans")).toMatch(/^"Noto Sans"/);
  expect(familiaCss("notoserif")).toMatch(/^"Noto Serif"/);
  expect(familiaCss("original", { fuente: "TimesNewRomanPS-BoldMT", familia: "times" })).toMatch(/^"TimesNewRoman", .*Times/);
  expect(familiaCss("original")).toMatch(/Helvetica/);
  expect(nombreCss("ABCDEF+Calibri-Bold")).toBe("Calibri");
  expect(nombreCss("ArialMT")).toBe("Arial");
  expect(nombreCss("Garamond,Italic")).toBe("Garamond");
});

test("la primera línea base va a 0,8 × tamaño del borde de arriba (como el motor)", () => {
  expect(primeraBase(100, 10)).toBe(108);
  // Línea de 12 pt, letra de 10 pt con ascenso 0,8 y descenso 0,2: la base queda a 1 + 8 pt del borde de la línea.
  expect(topCss(108, 10, 12)).toBeCloseTo(99);
  expect(topCss(108, 10, 12, { asc: 0.9, desc: 0.25 })).toBeCloseTo(108 - (0.25 + 9));
});

test("colores: rgb ↔ #rrggbb", () => {
  expect(aHex([255, 0, 16])).toBe("#ff0010");
  expect(deHex("#FF0010")).toEqual([255, 0, 16]);
  expect(deHex("rojo")).toBeNull();
});

test("vista previa con letra Original que no sirve: la de respaldo, no el nombre de la del PDF", () => {
  expect(familiaCss("original", { fuente: "Calibri", familia: "times", disponibles: null })).toMatch(/^"Times New Roman"/);
  expect(familiaCss("original", { fuente: "Calibri", familia: "times", disponibles: "abc" })).toMatch(/^"Calibri"/);
});
