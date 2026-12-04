// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Puente con el motor (Rust). Los tipos son espejo de ncs-pdf-core.
import { invoke } from "@tauri-apps/api/core";

export type DocId = number;
export interface OpenOutcome { id: DocId; locked: boolean }
/** `rotacion`: /Rotate original de la página (0, 90, 180 o 270); `width`/`height` ya rotados. */
export interface PageSize { width: number; height: number; rotacion: number }
export interface DocInfo { page_count: number; pages: PageSize[]; title: string | null; path: string; firmado: boolean; anotaciones: boolean; cifrado: boolean; firmas_digitales: boolean }
/** Una página de una receta. `rotacion`: la agregada por el usuario (múltiplo de 90). */
export interface PaginaRef { doc: DocId; page: number; rotacion: number }
export interface RectPt { x0: number; y0: number; x1: number; y1: number }
export interface SearchHit { page: number; rects: RectPt[] }
export interface OutlineItem { title: string; page: number | null; children: OutlineItem[] }
export type TipoError = "NotFound" | "NotAPdf" | "Corrupt" | "Locked" | "NoSuchDoc" | "PageOutOfRange" | "SinPaginas" | "Escritura" | "Certificado" | "ImagenGrande" | "Internal";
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

/** Lugar donde parece que va una firma. `rect` en puntos de la página tal como se ve (como la búsqueda). */
export interface LugarFirma { pagina: number; rect: RectPt; tipo: "campo" | "texto" | "linea"; etiqueta: string }
export interface FirmaGuardada { id: string; nombre: string; tipo: "dibujada" | "imagen"; ancho: number; alto: number }
/** Una firma colocada: qué firma de la biblioteca, en qué página y dónde (puntos de vista). */
export interface EstampaUi { pagina: number; rect: RectPt; firma: string }
/** Una línea de texto (la fecha): `x, y` = comienzo de la línea base, en puntos de vista. */
export interface TextoFecha { pagina: number; x: number; y: number; tamano: number; texto: string }
export type ModoFirma = "contenido" | "incremental";

/** Lugares de firma de las páginas `[desde, hasta)` (base 0). */
export const lugaresFirma = (id: DocId, desde: number, hasta: number) => invoke<LugarFirma[]>("lugares_firma", { id, desde, hasta });
export const firmasListar = () => invoke<FirmaGuardada[]>("firmas_listar");
export const firmasGuardarDibujo = (nombre: string, png: Uint8Array) =>
  invoke<FirmaGuardada>("firmas_guardar_dibujo", { nombre, png: Array.from(png) });
export const firmasImportar = (ruta: string, nombre: string, quitarFondo: boolean) =>
  invoke<FirmaGuardada>("firmas_importar", { ruta, nombre, quitarFondo });
export const firmasRenombrar = (id: string, nombre: string) => invoke<FirmaGuardada>("firmas_renombrar", { id, nombre });
export const firmasBorrar = (id: string) => invoke<void>("firmas_borrar", { id });
export const firmar = (id: DocId, estampas: EstampaUi[], textos: TextoFecha[], destino: string) =>
  invoke<ModoFirma>("firmar", { id, estampas, textos, destino });

const enWindows = typeof navigator !== "undefined" && /Windows/.test(navigator.userAgent);

/** URL de la imagen de una página (base 0). `escala` = píxeles por punto PDF. */
export function urlPagina(id: DocId, pagina: number, escala: number): string {
  const base = enWindows ? "http://ncspdf.localhost" : "ncspdf://localhost";
  return `${base}/pagina/${id}/${pagina}?escala=${escala.toFixed(2)}`;
}

const baseProtocolo = () => (enWindows ? "http://ncspdf.localhost" : "ncspdf://localhost");
/** URL del PNG de una firma de la biblioteca. */
export const urlFirma = (id: string) => `${baseProtocolo()}/firma/${id}`;
/** URL de la vista previa de una imagen a importar (con o sin fondo blanco). */
export const urlVistaImagen = (ruta: string, quitarFondo: boolean) =>
  `${baseProtocolo()}/vista?ruta=${encodeURIComponent(ruta)}&fondo=${quitarFondo ? 1 : 0}`;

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
