// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { DocId, DocInfo, EngineError } from "../api";

export interface Pestana {
  /** Clave local de la pestaña (el id del motor llega después de abrir). */
  clave: string;
  id: DocId | null;
  ruta: string;
  titulo: string;
  estado: "cargando" | "bloqueada" | "lista" | "error";
  error?: EngineError;
  info?: DocInfo;
  /** Página actual, base 0. */
  pagina: number;
  zoom: number;
  /** Sube cada vez que hay que llevar el visor a `pagina` (miniatura, búsqueda, campo de página). */
  salto: number;
}

export interface Estado {
  pestanas: Pestana[];
  activa: string | null;
}

export type Accion =
  | { tipo: "abrir"; clave: string; ruta: string }
  | { tipo: "bloqueada"; clave: string; id: DocId }
  | { tipo: "lista"; clave: string; id: DocId; info: DocInfo }
  | { tipo: "error"; clave: string; error: EngineError }
  | { tipo: "cerrar"; clave: string }
  | { tipo: "activar"; clave: string }
  | { tipo: "irAPagina"; clave: string; pagina: number; saltar?: boolean }
  | { tipo: "zoom"; clave: string; zoom: number };

export const inicial: Estado = { pestanas: [], activa: null };

const nombreArchivo = (ruta: string) => ruta.split(/[\\/]/).pop() || ruta;

function cambiar(e: Estado, clave: string, f: (p: Pestana) => Pestana): Estado {
  return { ...e, pestanas: e.pestanas.map((p) => (p.clave === clave ? f(p) : p)) };
}

export function reducir(e: Estado, a: Accion): Estado {
  switch (a.tipo) {
    case "abrir":
      return {
        pestanas: [
          ...e.pestanas,
          { clave: a.clave, id: null, ruta: a.ruta, titulo: nombreArchivo(a.ruta), estado: "cargando", pagina: 0, zoom: 1, salto: 0 },
        ],
        activa: a.clave,
      };
    case "bloqueada":
      return cambiar(e, a.clave, (p) => ({ ...p, id: a.id, estado: "bloqueada" }));
    case "lista":
      return cambiar(e, a.clave, (p) => ({ ...p, id: a.id, info: a.info, estado: "lista", error: undefined }));
    case "error":
      return cambiar(e, a.clave, (p) => ({ ...p, estado: "error", error: a.error }));
    case "activar":
      return e.pestanas.some((p) => p.clave === a.clave) ? { ...e, activa: a.clave } : e;
    case "cerrar": {
      const i = e.pestanas.findIndex((p) => p.clave === a.clave);
      if (i < 0) return e;
      const pestanas = e.pestanas.filter((p) => p.clave !== a.clave);
      let activa = e.activa;
      if (e.activa === a.clave) activa = (pestanas[i - 1] ?? pestanas[i] ?? null)?.clave ?? null;
      return { pestanas, activa };
    }
    case "irAPagina":
      return cambiar(e, a.clave, (p) => {
        const max = (p.info?.page_count ?? 1) - 1;
        return { ...p, pagina: Math.max(0, Math.min(max, Math.round(a.pagina))), salto: p.salto + (a.saltar ? 1 : 0) };
      });
    case "zoom":
      return cambiar(e, a.clave, (p) => ({ ...p, zoom: a.zoom }));
  }
}

export const existe = (e: Estado, clave: string) => e.pestanas.some((p) => p.clave === clave);
