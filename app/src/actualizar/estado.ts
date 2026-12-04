// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

/** Preferencias del actualizador, guardadas en esta computadora. */
export const CLAVE_ACTUALIZAR = "ncs-pdf.actualizar";

export interface PrefActualizar {
  /** Buscar actualizaciones al abrir (como mucho una vez cada 24 h). */
  automatica: boolean;
  /** Última búsqueda (ms desde 1970); 0 = nunca. */
  ultima: number;
}

export const PREF_ACTUALIZAR_DEFECTO: PrefActualizar = { automatica: true, ultima: 0 };
export const INTERVALO_BUSQUEDA = 24 * 3600_000;

/** ¿Toca buscar sola? Si está encendida y pasaron 24 h (o la última búsqueda quedó en el futuro: reloj cambiado). */
export function tocaBuscar(pref: PrefActualizar, ahora: number): boolean {
  if (!pref.automatica) return false;
  return pref.ultima > ahora || ahora - pref.ultima >= INTERVALO_BUSQUEDA;
}

/** Lee las preferencias guardadas; lo que falte o no sirva toma el valor por defecto. */
export function leerPrefActualizar(texto: string | null): PrefActualizar {
  let v: unknown = null;
  try {
    v = JSON.parse(texto ?? "null");
  } catch {
    return { ...PREF_ACTUALIZAR_DEFECTO };
  }
  if (!v || typeof v !== "object" || Array.isArray(v)) return { ...PREF_ACTUALIZAR_DEFECTO };
  const o = v as Record<string, unknown>;
  return {
    automatica: typeof o.automatica === "boolean" ? o.automatica : PREF_ACTUALIZAR_DEFECTO.automatica,
    ultima: typeof o.ultima === "number" && Number.isFinite(o.ultima) && o.ultima >= 0 ? o.ultima : PREF_ACTUALIZAR_DEFECTO.ultima,
  };
}
