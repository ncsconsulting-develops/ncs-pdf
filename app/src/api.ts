// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Puente con el motor (Rust). Los tipos son espejo de ncs-pdf-core.
import { invoke } from "@tauri-apps/api/core";

export type DocId = number;
export interface OpenOutcome { id: DocId; locked: boolean }
/** `rotacion`: /Rotate original de la página (0, 90, 180 o 270); `width`/`height` ya rotados. */
export interface PageSize { width: number; height: number; rotacion: number }
export interface DocInfo { page_count: number; pages: PageSize[]; title: string | null; path: string; firmado: boolean; anotaciones: boolean; cifrado: boolean }
/** Una página de una receta. `rotacion`: la agregada por el usuario (múltiplo de 90). */
export interface PaginaRef { doc: DocId; page: number; rotacion: number }
export interface RectPt { x0: number; y0: number; x1: number; y1: number }
export interface SearchHit { page: number; rects: RectPt[] }
export interface OutlineItem { title: string; page: number | null; children: OutlineItem[] }
export type TipoError = "NotFound" | "NotAPdf" | "Corrupt" | "Locked" | "NoSuchDoc" | "PageOutOfRange" | "SinPaginas" | "Escritura" | "Internal";
export interface EngineError { tipo: TipoError; detalle?: unknown }

export const abrirDocumento = (ruta: string) => invoke<OpenOutcome>("abrir_documento", { ruta });
export const desbloquear = (id: DocId, contrasena: string) => invoke<boolean>("desbloquear", { id, contrasena });
export const infoDocumento = (id: DocId) => invoke<DocInfo>("info_documento", { id });
export const buscar = (id: DocId, texto: string) => invoke<SearchHit[]>("buscar", { id, texto });
export const indice = (id: DocId) => invoke<OutlineItem[]>("indice", { id });
export const cerrarDocumento = (id: DocId) => invoke<void>("cerrar_documento", { id });
export const imprimir = (id: DocId, contrasena: string | null) => invoke<void>("imprimir", { id, contrasena });
/** Copia byte a byte del archivo abierto (conserva anotaciones, formularios, firmas y contraseña). */
export const guardarCopia = (id: DocId, destino: string) => invoke<void>("guardar_copia", { id, destino });
export const componer = (paginas: PaginaRef[], destino: string) => invoke<void>("componer", { paginas, destino });
/** Partes escritas en orden; si una falló, `error` (las anteriores quedan guardadas). */
export interface Separado { rutas: string[]; error: EngineError | null }
export const separar = (grupos: PaginaRef[][], carpeta: string, base: string) =>
  invoke<Separado>("separar", { grupos, carpeta, base });
/** Avisa al proceso si hay cambios sin guardar (para frenar la salida desde el Dock). */
export const marcarCambios = (hay: boolean) => invoke<void>("marcar_cambios", { hay });
export const existe = (ruta: string) => invoke<boolean>("existe", { ruta });
export const archivosPendientes = () => invoke<string[]>("archivos_pendientes");

const enWindows = typeof navigator !== "undefined" && /Windows/.test(navigator.userAgent);

/** URL de la imagen de una página (base 0). `escala` = píxeles por punto PDF. */
export function urlPagina(id: DocId, pagina: number, escala: number): string {
  const base = enWindows ? "http://ncspdf.localhost" : "ncspdf://localhost";
  return `${base}/pagina/${id}/${pagina}?escala=${escala.toFixed(2)}`;
}

/** Texto para mostrar un error del motor. El de escritura suma el detalle del sistema (disco lleno, permisos…). */
export function mensajeError(e: EngineError, t: (clave: string) => string): string {
  const base = t(`errores.${e.tipo}`);
  return e.tipo === "Escritura" && typeof e.detalle === "string" && e.detalle ? `${base} (${e.detalle})` : base;
}

/** Los errores del motor llegan como { tipo, detalle }; cualquier otra cosa se trata como interna. */
export function comoError(e: unknown): EngineError {
  if (e && typeof e === "object" && "tipo" in e) return e as EngineError;
  return { tipo: "Internal", detalle: String(e) };
}
