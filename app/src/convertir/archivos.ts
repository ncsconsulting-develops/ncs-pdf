// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Qué se puede convertir y cómo se llaman los archivos que salen (etapa 6). Puro: lo usan los flujos de
// `usarConvertir.ts`. Las extensiones son las mismas que acepta `convertir_a_pdf` (app/src-tauri/src/convertir.rs).

export const EXT_IMAGEN = ["png", "jpg", "jpeg", "tif", "tiff", "heic", "heif"];
export const EXT_OFICINA = ["doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "ppt", "pptx", "odp"];
/** Fotos HEIC/HEIF: solo se convierten en macOS (con `sips`). */
export const EXT_HEIC = ["heic", "heif"];

/** Extensiones del diálogo de elegir qué pasar a PDF (sin HEIC donde no se puede). */
export const extensionesAPdf = (heic: boolean) => [...EXT_IMAGEN.filter((e) => heic || !EXT_HEIC.includes(e)), ...EXT_OFICINA];

export type TipoArchivo = "pdf" | "imagen" | "oficina" | "otro";
export type FormatoImagen = "png" | "jpg";
/** Avance de una conversión (páginas o archivos) o de la descarga de LibreOffice (bytes). */
export interface Avance { hecho: number; total: number }

/** Nombre del archivo (sin carpeta), con barras de macOS o de Windows. */
export const nombreArchivo = (ruta: string) => ruta.split(/[\\/]/).pop() ?? ruta;

const extension = (ruta: string) => {
  const nombre = nombreArchivo(ruta);
  const i = nombre.lastIndexOf(".");
  return i > 0 ? nombre.slice(i + 1).toLowerCase() : "";
};

export function tipoArchivo(ruta: string): TipoArchivo {
  const ext = extension(ruta);
  if (ext === "pdf") return "pdf";
  if (EXT_IMAGEN.includes(ext)) return "imagen";
  if (EXT_OFICINA.includes(ext)) return "oficina";
  return "otro";
}

export type PlanAPdf =
  | { tipo: "imagenes"; rutas: string[] }
  | { tipo: "oficina"; ruta: string }
  | { error: "mezcla" | "variasOficina" | "noAdmitido" | "heic"; nombre?: string };

/**
 * Qué se hace con los archivos elegidos: varias imágenes en un PDF, o un documento de oficina. Sin `heic` (Windows y
 * Linux), una foto HEIC/HEIF da el error `heic` en vez de fallar al convertir.
 */
export function planAPdf(rutas: string[], heic = true): PlanAPdf {
  if (!rutas.length) return { error: "noAdmitido" };
  const foto = heic ? -1 : rutas.findIndex((r) => EXT_HEIC.includes(extension(r)));
  if (foto >= 0) return { error: "heic", nombre: nombreArchivo(rutas[foto]) };
  const tipos = rutas.map(tipoArchivo);
  const otro = tipos.findIndex((x) => x !== "imagen" && x !== "oficina");
  if (otro >= 0) return { error: "noAdmitido", nombre: nombreArchivo(rutas[otro]) };
  const oficina = tipos.filter((x) => x === "oficina").length;
  if (oficina === 0) return { tipo: "imagenes", rutas };
  if (oficina < rutas.length) return { error: "mezcla" };
  if (oficina > 1) return { error: "variasOficina" };
  return { tipo: "oficina", ruta: rutas[0] };
}

/** Nombre sin la última extensión (`Contrato.final.docx` → `Contrato.final`). */
export function sinExtension(ruta: string): string {
  const nombre = nombreArchivo(ruta);
  const i = nombre.lastIndexOf(".");
  return i > 0 ? nombre.slice(0, i) : nombre;
}

/** Nombre propuesto para el archivo convertido: el mismo, con la extensión `ext`. */
export const nombreDestino = (ruta: string, ext: string) => `${sinExtension(ruta)}.${ext}`;

/** 0–100, entero (redondeado hacia abajo: 100 solo al terminar). Sin total, 0. */
export function porcentaje({ hecho, total }: Avance): number {
  if (total <= 0) return 0;
  return Math.min(100, Math.max(0, Math.floor((hecho / total) * 100)));
}

/** Los nombres que va a escribir `convertir_a_imagenes` (como `nombres_imagenes` del motor). `paginas` base 0; vacío = todas. */
export function nombresImagenes(base: string, paginas: number[], total: number, formato: FormatoImagen): string[] {
  const ancho = String(Math.max(1, total)).length;
  const lista = paginas.length ? paginas : Array.from({ length: total }, (_, i) => i);
  return lista.map((p) => `${base}-${String(p + 1).padStart(ancho, "0")}.${formato}`);
}

/** Las páginas de varios rangos, sin repetir y en orden (cada una se escribe una sola vez). */
export const paginasUnicas = (grupos: number[][]) => [...new Set(grupos.flat())].sort((a, b) => a - b);
