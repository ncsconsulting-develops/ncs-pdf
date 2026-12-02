// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Archivos abiertos hace poco. Solo rutas, guardadas en esta computadora (almacenamiento local de la app).

export const MAX_RECIENTES = 8;
export const CLAVE_RECIENTES = "ncs-pdf.recientes";

export function agregarReciente(lista: string[], ruta: string): string[] {
  return [ruta, ...lista.filter((r) => r !== ruta)].slice(0, MAX_RECIENTES);
}

export const quitarReciente = (lista: string[], ruta: string) => lista.filter((r) => r !== ruta);

/** Lee la lista guardada; cualquier dato roto o ajeno cuenta como vacío. */
export function leerRecientes(guardado: string | null): string[] {
  try {
    const v: unknown = JSON.parse(guardado ?? "[]");
    return Array.isArray(v) ? v.filter((r): r is string => typeof r === "string" && r.length > 0).slice(0, MAX_RECIENTES) : [];
  } catch {
    return [];
  }
}
