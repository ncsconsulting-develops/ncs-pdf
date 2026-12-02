// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Rangos para separar: «1-3, 5, 8-» (base 1 en el texto, base 0 en el resultado).

export type Rangos = { grupos: number[][] } | { error: "vacio" | "formato" | "fuera"; detalle?: string };

export function parsearRangos(texto: string, total: number): Rangos {
  const limpio = texto.replace(/[–—]/g, "-").trim();
  if (!limpio) return { error: "vacio" };
  const grupos: number[][] = [];
  for (const parte of limpio.split(/[,;]/)) {
    const p = parte.replace(/\s+/g, "");
    const m = /^(\d+)(?:-(\d*))?$/.exec(p);
    if (!m) return { error: "formato", detalle: parte.trim() };
    const desde = Number(m[1]);
    const hasta = m[2] === undefined ? desde : m[2] === "" ? total : Number(m[2]);
    if (hasta < desde) return { error: "formato", detalle: parte.trim() };
    if (desde < 1 || hasta > total) return { error: "fuera", detalle: parte.trim() };
    grupos.push(Array.from({ length: hasta - desde + 1 }, (_, k) => desde - 1 + k));
  }
  return { grupos };
}

export function cadaN(total: number, n: number): number[][] {
  if (!Number.isInteger(n) || n <= 0) return [];
  const grupos: number[][] = [];
  for (let i = 0; i < total; i += n) grupos.push(Array.from({ length: Math.min(n, total - i) }, (_, k) => i + k));
  return grupos;
}

export const cadaPagina = (total: number) => cadaN(total, 1);
