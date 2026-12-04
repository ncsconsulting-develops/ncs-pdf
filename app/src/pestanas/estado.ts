// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { DocId, DocInfo, EngineError } from "../api";
import type { ModoDocumento } from "../cinta/definicion";
import { hayCambios as hayEdiciones, vacio as editarVacio, type Editar } from "../editar/estado";
import { vacio as firmarVacio, type Firmar } from "../firmar/estado";
import { desdeDocumento, hayCambios, type Organizar } from "../organizador/receta";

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
  /** Pestaña de la cinta en uso: leer (Inicio), organizar, firmar o editar. */
  modo: ModoDocumento;
  /** Receta del organizador (null hasta que se entra a organizar, y otra vez después de guardar). */
  organizar: Organizar | null;
  /** Documentos abiertos solo para esta receta (insertados o juntados): se cierran con la pestaña. */
  extras: DocId[];
  /** Firmas colocadas y todavía no guardadas (null hasta que se entra a firmar). */
  firmar: Firmar | null;
  /** Lo escrito y editado todavía sin guardar (null hasta que se entra a editar). */
  editar: Editar | null;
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
  | { tipo: "inicio" }
  | { tipo: "irAPagina"; clave: string; pagina: number; saltar?: boolean }
  | { tipo: "zoom"; clave: string; zoom: number }
  | { tipo: "organizar"; clave: string }
  | { tipo: "leer"; clave: string }
  | { tipo: "receta"; clave: string; organizar: Organizar }
  | { tipo: "firmar"; clave: string }
  | { tipo: "firmas"; clave: string; firmar: Firmar }
  | { tipo: "firmado"; clave: string }
  | { tipo: "editar"; clave: string }
  | { tipo: "ediciones"; clave: string; editar: Editar }
  | { tipo: "editado"; clave: string }
  | { tipo: "extras"; clave: string; id: DocId }
  | { tipo: "guardado"; clave: string }
  | { tipo: "recargar"; clave: string }
  | { tipo: "composicion"; clave: string; titulo: string; organizar: Organizar; extras: DocId[] };

export const inicial: Estado = { pestanas: [], activa: null };

const nombreArchivo = (ruta: string) => ruta.split(/[\\/]/).pop() || ruta;

function cambiar(e: Estado, clave: string, f: (p: Pestana) => Pestana): Estado {
  return { ...e, pestanas: e.pestanas.map((p) => (p.clave === clave ? f(p) : p)) };
}

const base: Pick<Pestana, "id" | "pagina" | "zoom" | "salto" | "modo" | "organizar" | "extras" | "firmar" | "editar"> = {
  id: null, pagina: 0, zoom: 1, salto: 0, modo: "leer", organizar: null, extras: [], firmar: null, editar: null,
};

export function reducir(e: Estado, a: Accion): Estado {
  switch (a.tipo) {
    case "abrir":
      return {
        pestanas: [
          ...e.pestanas,
          { ...base, clave: a.clave, ruta: a.ruta, titulo: nombreArchivo(a.ruta), estado: "cargando" },
        ],
        activa: a.clave,
      };
    case "bloqueada":
      return cambiar(e, a.clave, (p) => ({ ...p, id: a.id, estado: "bloqueada" }));
    case "lista":
      return cambiar(e, a.clave, (p) => ({ ...p, id: a.id, info: a.info, estado: "lista", error: undefined }));
    case "error":
      return cambiar(e, a.clave, (p) => ({ ...p, estado: "error", error: a.error }));
    case "inicio":
      return { ...e, activa: null };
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
    case "organizar": {
      const p = e.pestanas.find((x) => x.clave === a.clave);
      if (!p || p.estado !== "lista" || !p.info || p.id == null) return e;
      const organizar = p.organizar ?? desdeDocumento(p.id, p.info.page_count);
      return cambiar(e, a.clave, (x) => ({ ...x, modo: "organizar", organizar }));
    }
    case "leer": {
      const p = e.pestanas.find((x) => x.clave === a.clave);
      // Una composición nueva (juntar) no tiene documento propio para leer.
      if (!p || p.id == null) return e;
      return cambiar(e, a.clave, (x) => ({ ...x, modo: "leer" }));
    }
    case "receta":
      return cambiar(e, a.clave, (p) => ({ ...p, organizar: a.organizar }));
    case "firmar": {
      const p = e.pestanas.find((x) => x.clave === a.clave);
      if (!p || p.estado !== "lista" || !p.info || p.id == null) return e;
      return cambiar(e, a.clave, (x) => ({ ...x, modo: "firmar", firmar: x.firmar ?? firmarVacio() }));
    }
    case "firmas":
      return cambiar(e, a.clave, (p) => ({ ...p, firmar: a.firmar }));
    case "firmado":
      return cambiar(e, a.clave, (p) => ({ ...p, firmar: firmarVacio() }));
    case "editar": {
      const p = e.pestanas.find((x) => x.clave === a.clave);
      if (!p || p.estado !== "lista" || !p.info || p.id == null) return e;
      return cambiar(e, a.clave, (x) => ({ ...x, modo: "editar", editar: x.editar ?? editarVacio() }));
    }
    case "ediciones":
      return cambiar(e, a.clave, (p) => ({ ...p, editar: a.editar }));
    case "editado":
      return cambiar(e, a.clave, (p) => ({ ...p, editar: editarVacio() }));
    case "extras":
      return cambiar(e, a.clave, (p) => ({ ...p, extras: [...p.extras, a.id] }));
    case "guardado":
      return cambiar(e, a.clave, (p) => ({ ...p, organizar: null, modo: "leer", extras: [] }));
    case "recargar":
      return cambiar(e, a.clave, (p) => ({ ...p, ...base, estado: "cargando", info: undefined, error: undefined, zoom: p.zoom }));
    case "composicion":
      return {
        pestanas: [
          ...e.pestanas,
          { ...base, clave: a.clave, ruta: "", titulo: a.titulo, estado: "lista", modo: "organizar", organizar: a.organizar, extras: a.extras },
        ],
        activa: a.clave,
      };
  }
}

export const existe = (e: Estado, clave: string) => e.pestanas.some((p) => p.clave === clave);

/** ¿La pestaña tiene cambios sin guardar (páginas organizadas, firmas colocadas o texto y marcas)? */
export function conCambios(p: Pestana): boolean {
  return cambiosFirmar(p) || cambiosOrganizar(p) || cambiosEditar(p);
}

/** ¿Hay texto, tapas o marcas sin guardar? */
export const cambiosEditar = (p: Pestana) => (p.editar ? hayEdiciones(p.editar) : false);

/** ¿Hay firmas colocadas sin guardar? */
export const cambiosFirmar = (p: Pestana) => (p.firmar?.colocadas.length ?? 0) > 0;

/** ¿La receta del organizador cambió y no se guardó? */
export function cambiosOrganizar(p: Pestana): boolean {
  if (!p.organizar) return false;
  const original = p.id != null && p.info ? desdeDocumento(p.id, p.info.page_count).paginas : [];
  return hayCambios(p.organizar, original);
}

/** Pestañas que muestran `ruta` y tienen cambios sin guardar (salvo `excepto`): se perderían al escribir encima. */
export function otrasConCambios(e: Estado, ruta: string, excepto?: string): Pestana[] {
  return e.pestanas.filter((p) => p.ruta === ruta && p.clave !== excepto && conCambios(p));
}
