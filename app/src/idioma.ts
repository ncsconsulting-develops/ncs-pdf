// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

/** Idioma elegido en el menú: el del sistema, español o inglés. Se aplica al volver a abrir la app. */
export type PreferenciaIdioma = "sistema" | "es" | "en";
export const CLAVE_IDIOMA = "ncs-pdf.idioma";

/** Idioma de la interfaz: el elegido; con «sistema», inglés si el sistema está en inglés y si no, español. */
export function resolverIdioma(pref: PreferenciaIdioma, sistema: string): "es" | "en" {
  if (pref !== "sistema") return pref;
  return /^en\b/i.test(sistema) ? "en" : "es";
}

/** Lee la preferencia guardada; cualquier otra cosa (o nada) es «sistema». */
export function leerPreferencia(texto: string | null): PreferenciaIdioma {
  return texto === "es" || texto === "en" || texto === "sistema" ? texto : "sistema";
}
