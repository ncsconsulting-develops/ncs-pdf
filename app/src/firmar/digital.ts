// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Lógica pura de la firma digital en la interfaz: apariencia visible, campo de firma, resumen de la verificación
// y qué conexiones hará la firma según los ajustes.
import type { AjustesFirma, EstadoFirma, LugarFirma, Origen, RectPt } from "../api";
import type { Caja, Tam } from "./colocar";

/** Alto de cada línea de texto bajo la firma (puntos) y margen de la banda. */
const LINEA = 8;
const MARGEN = 4;

/** Rectángulo de la firma visible: la caja de la firma colocada más una banda con `lineas` líneas debajo. Si no
 * cabe en la página, sube. */
export function rectApariencia(c: Caja, p: Tam, lineas: number): RectPt {
  const banda = lineas > 0 ? lineas * LINEA + MARGEN : 0;
  const alto = c.alto + banda;
  const y0 = Math.max(0, Math.min(c.y, p.height - alto));
  return { x0: c.x, y0, x1: c.x + c.ancho, y1: y0 + alto };
}

const dos = (n: number) => String(n).padStart(2, "0");

/** Fecha y hora local con la zona: «2026-12-04 09:05 -03:00». */
export function fechaFirma(d: Date): string {
  const off = -d.getTimezoneOffset();
  const signo = off >= 0 ? "+" : "-";
  const a = Math.abs(off);
  return `${d.getFullYear()}-${dos(d.getMonth() + 1)}-${dos(d.getDate())} ${dos(d.getHours())}:${dos(d.getMinutes())} ${signo}${dos(Math.floor(a / 60))}:${dos(a % 60)}`;
}

/** Texto de la firma visible: «Firmado digitalmente por …» y la fecha. */
export function lineasApariencia(prefijo: string, nombre: string, d: Date): string[] {
  return [`${prefijo} ${nombre}`, fechaFirma(d)];
}

/** Si la firma colocada cae sobre un campo de firma vacío del PDF, el nombre de ese campo. */
export function campoDeColocada(c: { pagina: number; caja: Caja }, lugares: LugarFirma[]): string | null {
  const cx = c.caja.x + c.caja.ancho / 2;
  const cy = c.caja.y + c.caja.alto / 2;
  const l = lugares.find((l) => l.tipo === "campo" && l.pagina === c.pagina && cx >= l.rect.x0 && cx <= l.rect.x1 && cy >= l.rect.y0 && cy <= l.rect.y1);
  return l ? (l.campo ?? l.etiqueta) : null;
}

export type Resumen = "valida" | "advertencia" | "ilegible" | "invalida";

/** Válida: intacta, de confianza y sin cambios después (salvo otras firmas o datos de validación). Ilegible: no se
 * pudo leer (no quiere decir que el documento haya cambiado). */
export function resumenEstado(e: EstadoFirma): Resumen {
  if (e.integridad === "alterada") return "invalida";
  if (e.integridad === "ilegible") return "ilegible";
  if (e.confianza.estado !== "confiable" || e.otros_cambios_despues > 0 || e.sello_valido === false || e.sello_confiable === false) return "advertencia";
  return "valida";
}

/** Resumen de todas las firmas: la peor de ellas. */
export function resumenGeneral(estados: EstadoFirma[]): Resumen {
  const orden: Resumen[] = ["invalida", "ilegible", "advertencia"];
  const rs = estados.map(resumenEstado);
  return orden.find((r) => rs.includes(r)) ?? "valida";
}

export type RedFirma = "ninguna" | "tsa" | "tsaLtv" | "ltv";

/** Qué conexiones hará la firma: ninguna salvo que el usuario haya configurado TSA o LTV. */
export function redDeAjustes(a: AjustesFirma): RedFirma {
  const tsa = a.tsa.trim() !== "";
  if (tsa) return a.ltv ? "tsaLtv" : "tsa";
  return a.ltv ? "ltv" : "ninguna";
}

/** De dónde puede salir la clave en este sistema: el Llavero solo existe en macOS. */
export function origenesFirma(llavero: boolean): Array<Origen["tipo"]> {
  return llavero ? ["p12", "llavero", "token"] : ["p12", "token"];
}
