// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { RectPt, SearchHit } from "../api";

export interface Resultado {
  page: number;
  rect: RectPt;
}

/** Un resultado por rectángulo, en orden de lectura. */
export function aplanar(hits: SearchHit[]): Resultado[] {
  return hits.flatMap((h) => h.rects.map((rect) => ({ page: h.page, rect })));
}

export const siguiente = (i: number, total: number) => (total === 0 ? -1 : (i + 1) % total);
export const anterior = (i: number, total: number) => (total === 0 ? -1 : (i - 1 + total) % total);
