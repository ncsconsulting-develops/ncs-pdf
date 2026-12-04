// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { Familia, Rgb } from "../api";
import type { Elemento } from "./estado";

// Texto de la vista previa y avisos de letras. La vista previa usa letras del sistema (es aproximada); el motor
// maqueta al guardar con las métricas reales.

/** Lo que la codificación WinAnsi agrega a ASCII y Latin-1 (posiciones 0x80–0x9F). */
const WINANSI_EXTRA = new Set("€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ");
const enWinAnsi = (c: string) => {
  const n = c.codePointAt(0)!;
  return (n >= 0x20 && n <= 0x7e) || (n >= 0xa0 && n <= 0xff) || WINANSI_EXTRA.has(c);
};
const espacio = (c: string) => c === "\n" || c === "\r" || c === "\t";
const unicos = (cs: Iterable<string>) => [...new Set(cs)].join("");

/** Caracteres del texto que WinAnsi no tiene (sin repetir, en orden). */
export const fueraDeWinAnsi = (texto: string) => unicos([...texto].filter((c) => !espacio(c) && !enWinAnsi(c)));

/**
 * Caracteres que saldrán «?». Con la letra Original y todos sus caracteres disponibles, ninguno; si no, se escribe con
 * una letra incluida (base 14 o Noto, en WinAnsi) y sale «?» lo que WinAnsi no tiene.
 */
export function sinLetra(texto: string, familia: Familia, disponibles: string | null): string {
  if (familia === "original" && disponibles !== null) {
    const hay = new Set(disponibles);
    if ([...texto].every((c) => espacio(c) || c === " " || hay.has(c))) return "";
  }
  return fueraDeWinAnsi(texto);
}

/** Aviso discreto de un párrafo con la letra Original: no se puede reutilizar, o le faltan letras. */
export function avisoLetra(e: Elemento): null | { tipo: "noSirve" } | { tipo: "faltan"; letras: string } {
  if (e.tipo !== "bloque" || e.estilo.familia !== "original") return null;
  if (e.bloque.disponibles === null) return { tipo: "noSirve" };
  const hay = new Set(e.bloque.disponibles);
  const faltan = unicos([...e.texto].filter((c) => !espacio(c) && c !== " " && !hay.has(c)));
  return faltan ? { tipo: "faltan", letras: faltan } : null;
}

/** Todos los caracteres que saldrán «?» en lo escrito (para avisar antes de guardar). */
export function caracteresSinLetra(elementos: Elemento[]): string {
  const todos: string[] = [];
  for (const e of elementos) {
    if (e.tipo === "texto") todos.push(...sinLetra(e.texto, e.estilo.familia, null));
    else if (e.tipo === "bloque") todos.push(...sinLetra(e.texto, e.estilo.familia, e.bloque.disponibles));
  }
  return unicos(todos);
}

/** Nombre de familia CSS de una letra del PDF: sin el prefijo de subconjunto ni el estilo (`ABCDEF+Arial-BoldMT` → `Arial`). */
export function nombreCss(fuente: string): string {
  return fuente.replace(/^[A-Z]{6}\+/, "").split(/[-,]/)[0].replace(/(PSMT|MT|PS)$/, "");
}

const CSS: Record<Exclude<Familia, "original">, string> = {
  helvetica: 'Helvetica, Arial, "Liberation Sans", sans-serif',
  times: '"Times New Roman", Times, "Liberation Serif", serif',
  courier: '"Courier New", Courier, "Liberation Mono", monospace',
  notosans: '"Noto Sans", Helvetica, Arial, sans-serif',
  notoserif: '"Noto Serif", "Times New Roman", Times, serif',
};

/**
 * Letra CSS de la vista previa. Con Original, primero la del PDF por su nombre (si el sistema la tiene) y después la
 * parecida que usaría el motor.
 */
export function familiaCss(familia: Familia, original?: { fuente: string; familia: Familia; disponibles?: string | null }): string {
  if (familia !== "original") return CSS[familia];
  const respaldo = CSS[original && original.familia !== "original" ? original.familia : "helvetica"];
  // Si la letra original no se puede reutilizar, el motor escribe con la de respaldo: la vista previa también.
  const nombre = original && original.disponibles !== null ? nombreCss(original.fuente).replace(/["\\]/g, "") : "";
  return nombre ? `"${nombre}", ${respaldo}` : respaldo;
}

/** Primera línea base de un cuadro nuevo: a 0,8 × tamaño de su borde de arriba (como el motor). */
export const primeraBase = (arriba: number, tamano: number) => arriba + 0.8 * tamano;

/** Ascenso y descenso de la letra, en veces el tamaño. */
export interface Metricas { asc: number; desc: number }

/**
 * Borde de arriba (pt) de un área de texto CSS con `line-height` = `interlineado` para que su primera línea base quede
 * en `base`. En CSS la base de la primera línea está a `(interlineado − (asc + desc) × tamaño) / 2 + asc × tamaño`.
 */
export function topCss(base: number, tamano: number, interlineado: number, m: Metricas = { asc: 0.8, desc: 0.2 }): number {
  return base - ((interlineado - (m.asc + m.desc) * tamano) / 2 + m.asc * tamano);
}

export const aHex = (c: Rgb) => `#${c.map((v) => v.toString(16).padStart(2, "0")).join("")}`;
export function deHex(h: string): Rgb | null {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(h);
  return m ? [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)] : null;
}
export const aCss = (c: Rgb) => `rgb(${c[0]}, ${c[1]}, ${c[2]})`;
