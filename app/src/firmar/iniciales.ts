// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { parsearRangos } from "../organizador/rangos";
import type { Caja, Tam } from "./colocar";

// «Iniciales en cada hoja»: la misma firma (o unas iniciales) en todas las páginas, o en un rango, a la misma
// distancia de una esquina. Cada una queda como una firma colocada más (se puede mover o quitar antes de guardar);
// al guardar, la imagen se incrusta una sola vez.

export type Esquina = "abajoDerecha" | "abajoIzquierda" | "arribaDerecha" | "arribaIzquierda";
export const ESQUINAS: Esquina[] = ["abajoDerecha", "abajoIzquierda", "arribaDerecha", "arribaIzquierda"];

/** Distancia al borde de la hoja, en puntos (~10 mm). */
export const MARGEN_INICIALES = 28;
/** Ancho inicial de las iniciales, en puntos (~25 mm). */
export const ANCHO_INICIALES = 70;

/** Cajas de las iniciales en `paginas` (base 0), con su `proporcion` ancho/alto, junto a la `esquina`. */
export function cajasIniciales(tams: Tam[], paginas: number[], proporcion: number, ancho: number, esquina: Esquina): { pagina: number; caja: Caja }[] {
  return paginas
    .filter((n) => tams[n])
    .map((pagina) => {
      const t = tams[pagina];
      const margen = Math.min(MARGEN_INICIALES, t.width / 10, t.height / 10);
      const a = Math.max(1, Math.min(ancho, t.width - 2 * margen, (t.height - 2 * margen) * proporcion));
      const alto = a / proporcion;
      const derecha = esquina === "abajoDerecha" || esquina === "arribaDerecha";
      const abajo = esquina === "abajoDerecha" || esquina === "abajoIzquierda";
      return {
        pagina,
        caja: { x: derecha ? t.width - margen - a : margen, y: abajo ? t.height - margen - alto : margen, ancho: a, alto },
      };
    });
}

/** Páginas elegidas (base 0, en orden y sin repetir): todas o un rango como «1-3, 5, 8-». */
export function paginasIniciales(
  modo: "todas" | "rango",
  texto: string,
  total: number,
): { paginas: number[] } | { error: "vacio" | "formato" | "fuera"; detalle?: string } {
  if (modo === "todas") return { paginas: Array.from({ length: total }, (_, i) => i) };
  const r = parsearRangos(texto, total);
  if ("error" in r) return r;
  return { paginas: [...new Set(r.grupos.flat())].sort((a, b) => a - b) };
}
