// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import es from "./locales/es.json";
import en from "./locales/en.json";

type Arbol = { [k: string]: string | Arbol };
export type Diccionario = Record<string, string>;

export function aplanar(arbol: Arbol, prefijo = ""): Diccionario {
  const out: Diccionario = {};
  for (const [k, v] of Object.entries(arbol)) {
    const clave = prefijo ? `${prefijo}.${k}` : k;
    if (typeof v === "string") out[clave] = v;
    else Object.assign(out, aplanar(v, clave));
  }
  return out;
}

export function traducir(dic: Diccionario, clave: string, vars?: Record<string, string | number>): string {
  const plantilla = dic[clave] ?? clave;
  return plantilla.replace(/\{(\w+)\}/g, (m, nombre: string) => (vars && nombre in vars ? String(vars[nombre]) : m));
}

/** Idioma: inglés si el sistema está en inglés; si no, español. */
export const idioma: "es" | "en" =
  typeof navigator !== "undefined" && /^en\b/i.test(navigator.language) ? "en" : "es";

const actual = aplanar((idioma === "en" ? en : es) as Arbol);

export const t = (clave: string, vars?: Record<string, string | number>) => traducir(actual, clave, vars);
