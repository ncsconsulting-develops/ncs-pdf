// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import es from "./locales/es.json";
import en from "./locales/en.json";
import { CLAVE_IDIOMA, leerPreferencia, resolverIdioma } from "./idioma";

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

function preferenciaGuardada(): string | null {
  try {
    return typeof localStorage !== "undefined" ? localStorage.getItem(CLAVE_IDIOMA) : null;
  } catch {
    return null;
  }
}

/** Idioma de la interfaz: el elegido en el menú o, con «Sistema», el del sistema. Cambia al volver a abrir la app. */
export const idioma: "es" | "en" = resolverIdioma(
  leerPreferencia(preferenciaGuardada()),
  typeof navigator !== "undefined" ? navigator.language : "",
);

/** En inglés, una clave que faltara cae al español (nunca se muestra la clave cruda). */
const actual: Diccionario =
  idioma === "en" ? { ...aplanar(es as Arbol), ...aplanar(en as Arbol) } : aplanar(es as Arbol);

export const t = (clave: string, vars?: Record<string, string | number>) => traducir(actual, clave, vars);
