// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { Caja, Tam } from "./colocar";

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

/** Dónde va la fecha respecto de la firma. */
export type LadoFecha = "derecha" | "debajo";
export const LADOS_FECHA: LadoFecha[] = ["derecha", "debajo"];

/** Ancho aproximado (algo holgado) de `texto` en Helvetica a `tamano` puntos. */
export function anchoTexto(texto: string, tamano: number): number {
  let em = 0;
  for (const ch of texto) {
    if (/[0-9]/.test(ch)) em += 0.556;
    else if (ch === " " || ch === "," || ch === ".") em += 0.278;
    else if (ch === "-") em += 0.333;
    else if (/[A-ZÁÉÍÓÚÑ]/.test(ch)) em += 0.68;
    else em += 0.53;
  }
  return em * tamano * 1.1;
}

/**
 * Comienzo de la línea base de la fecha. A la derecha: sobre la línea de la firma (si no cabe en la página,
 * va debajo). Debajo: alineada a la izquierda, bajo la firma.
 */
export function posicionFecha(c: Caja, tamano: number, lado: LadoFecha, texto: string, pagina: Tam): { x: number; y: number } {
  if (lado === "derecha") {
    const x = c.x + c.ancho + 6;
    if (x + anchoTexto(texto, tamano) <= pagina.width - 4) return { x, y: c.y + c.alto - 2 };
  }
  return { x: c.x, y: c.y + c.alto + tamano };
}
