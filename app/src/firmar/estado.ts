// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { EstampaUi, TextoFecha } from "../api";
import { aRect, type Caja } from "./colocar";
import { formatearFecha, posicionFecha, type FormatoFecha, type LadoFecha } from "./fecha";
import type { Tam } from "./colocar";

/** Una firma colocada en una página, todavía sin guardar. */
export interface Colocada {
  clave: string;
  /** Id de la firma en la biblioteca. */
  firma: string;
  pagina: number;
  caja: Caja;
  /** ¿Lleva la fecha debajo? */
  fecha: boolean;
}

/** Firmas colocadas en un documento (una pestaña) y la seleccionada. */
export interface Firmar {
  colocadas: Colocada[];
  seleccion: string | null;
}

export const vacio = (): Firmar => ({ colocadas: [], seleccion: null });

export const agregar = (f: Firmar, c: Colocada): Firmar => ({ colocadas: [...f.colocadas, c], seleccion: c.clave });

export function actualizar(f: Firmar, clave: string, caja: Caja): Firmar {
  return { ...f, colocadas: f.colocadas.map((c) => (c.clave === clave ? { ...c, caja } : c)) };
}

export function quitar(f: Firmar, clave: string): Firmar {
  if (!f.colocadas.some((c) => c.clave === clave)) return f;
  return { colocadas: f.colocadas.filter((c) => c.clave !== clave), seleccion: f.seleccion === clave ? null : f.seleccion };
}

export const seleccionar = (f: Firmar, clave: string | null): Firmar => (f.seleccion === clave ? f : { ...f, seleccion: clave });

export function conFecha(f: Firmar, clave: string, fecha: boolean): Firmar {
  return { ...f, colocadas: f.colocadas.map((c) => (c.clave === clave ? { ...c, fecha } : c)) };
}

/** Quita las colocaciones de una firma que se borró de la biblioteca. */
export function quitarFirma(f: Firmar, id: string): Firmar {
  const colocadas = f.colocadas.filter((c) => c.firma !== id);
  const seleccion = colocadas.some((c) => c.clave === f.seleccion) ? f.seleccion : null;
  return { colocadas, seleccion };
}

/** Lo que se manda al motor para guardar: las firmas y una fecha por cada firma que la lleva. */
export function paraGuardar(
  f: Firmar,
  fecha: { formato: FormatoFecha; lado: LadoFecha; idioma: "es" | "en"; hoy: Date; tamano: number },
  paginas: Tam[],
): { estampas: EstampaUi[]; textos: TextoFecha[] } {
  const { tamano } = fecha;
  const texto = formatearFecha(fecha.hoy, fecha.formato, fecha.idioma);
  return {
    estampas: f.colocadas.map((c) => ({ pagina: c.pagina, firma: c.firma, rect: aRect(c.caja) })),
    textos: f.colocadas
      .filter((c) => c.fecha)
      .map((c) => ({ pagina: c.pagina, ...posicionFecha(c.caja, tamano, fecha.lado, texto, paginas[c.pagina]), tamano, texto })),
  };
}
