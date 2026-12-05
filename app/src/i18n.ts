// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import es from "./locales/es.json";
import en from "./locales/en.json";
import { CLAVE_IDIOMA, leerPreferencia, resolverIdioma } from "./idioma";
import { plataforma } from "./plataforma";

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

/**
 * Texto de `clave` con sus variables. Con `pc` (Windows y Linux): si existe `clave@pc` se usa esa variante (sin
 * Finder, Llavero ni «su Mac») y los atajos de Mac pasan a los de PC (`⇧⌘S` → `Ctrl+Shift+S`).
 */
export function traducir(dic: Diccionario, clave: string, vars?: Record<string, string | number>, pc = false): string {
  const plantilla = (pc ? dic[`${clave}@pc`] : undefined) ?? dic[clave] ?? clave;
  const texto = plantilla.replace(/\{(\w+)\}/g, (m, nombre: string) => (vars && nombre in vars ? String(vars[nombre]) : m));
  return pc ? atajosDePc(texto) : texto;
}

/** `⌘P` → `Ctrl+P`, `⇧⌘Z` → `Ctrl+Shift+Z`, `⌥⌘O` → `Ctrl+Alt+O`, `⌘-clic` → `Ctrl+clic`, `⌘ o ⇧` → `Ctrl o Shift`. */
export function atajosDePc(texto: string): string {
  const combinar = (nombres: string[], sig: string) => (sig ? `${nombres.join("+")}+${sig}` : nombres.join("+"));
  return texto
    .replace(/([⌥⇧]*)⌘-?(\S?)/gu, (_m, mods: string, sig: string) =>
      combinar(["Ctrl", ...(mods.includes("⌥") ? ["Alt"] : []), ...(mods.includes("⇧") ? ["Shift"] : [])], sig),
    )
    .replace(/⇧-?(\S?)/gu, (_m, sig: string) => combinar(["Shift"], sig));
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

export const t = (clave: string, vars?: Record<string, string | number>) => traducir(actual, clave, vars, plataforma() !== "macos");
