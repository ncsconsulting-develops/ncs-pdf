// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { Caja } from "./colocar";

export type FormatoFecha = "dd-mm-aaaa" | "d de mes de aaaa" | "aaaa-mm-dd";
export const FORMATOS_FECHA: FormatoFecha[] = ["dd-mm-aaaa", "d de mes de aaaa", "aaaa-mm-dd"];
/** Tamaño de letra de la fecha, en puntos. */
export const TAMANO_FECHA = 9;

const MESES = {
  es: ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
  en: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
};

const dos = (n: number) => String(n).padStart(2, "0");

export function formatearFecha(d: Date, f: FormatoFecha, idioma: "es" | "en"): string {
  const [a, m, dia] = [d.getFullYear(), d.getMonth(), d.getDate()];
  switch (f) {
    case "dd-mm-aaaa":
      return `${dos(dia)}-${dos(m + 1)}-${a}`;
    case "aaaa-mm-dd":
      return `${a}-${dos(m + 1)}-${dos(dia)}`;
    case "d de mes de aaaa":
      return idioma === "en" ? `${MESES.en[m]} ${dia}, ${a}` : `${dia} de ${MESES.es[m]} de ${a}`;
  }
}

/** Comienzo de la línea base de la fecha: debajo de la firma, alineada a la izquierda. */
export function posicionFecha(c: Caja, tamano: number): { x: number; y: number } {
  return { x: c.x, y: c.y + c.alto + tamano };
}
