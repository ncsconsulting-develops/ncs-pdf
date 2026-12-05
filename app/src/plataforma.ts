// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// En qué sistema corre la app y qué funciones tiene en él. La fuente es el comando `plataforma` (Rust,
// `std::env::consts::OS`), leído una vez antes de mostrar la interfaz (main.tsx); el agente de usuario es solo el
// respaldo (WebKitGTK puede presentarse como Safari de Mac).
import { invoke } from "@tauri-apps/api/core";

export type Plataforma = "macos" | "windows" | "linux";

/** Qué ofrece la interfaz en cada sistema. */
export interface Funciones {
  /** Imprimir con PDFKit (macOS); si no, la interfaz arma las páginas y llama a `window.print()`. */
  imprimirNativo: boolean;
  /** Firmar con un certificado del Llavero. */
  llavero: boolean;
  /** Fotos HEIC/HEIF a PDF (con `sips`). */
  heic: boolean;
  /** Extensiones de la biblioteca PKCS#11 para el diálogo de elegir (null: sin filtro; en Linux suelen tener versión, `.so.1`). */
  extensionesPkcs11: string[] | null;
}

/** La plataforma según el comando (si respondió) o, si no, según el agente de usuario. Ante la duda, macOS. */
export function plataformaDe(so: unknown, agente: string): Plataforma {
  if (so === "macos" || so === "windows" || so === "linux") return so;
  if (/Windows/.test(agente)) return "windows";
  if (/Macintosh|Mac OS X/.test(agente)) return "macos";
  if (/Linux|X11/.test(agente)) return "linux";
  return "macos";
}

export function funcionesDe(p: Plataforma): Funciones {
  const mac = p === "macos";
  return {
    imprimirNativo: mac,
    llavero: mac,
    heic: mac,
    extensionesPkcs11: mac ? ["dylib", "so"] : p === "windows" ? ["dll"] : null,
  };
}

let actual: Plataforma = plataformaDe(null, typeof navigator !== "undefined" ? navigator.userAgent : "");

/** Pregunta la plataforma al proceso (una vez, al arrancar). Si falla, queda la del agente de usuario. */
export async function cargarPlataforma(): Promise<Plataforma> {
  try {
    actual = plataformaDe(await invoke<string>("plataforma"), typeof navigator !== "undefined" ? navigator.userAgent : "");
  } catch {
    // Sin el proceso (pruebas, vista previa): queda la del agente de usuario.
  }
  return actual;
}

export const plataforma = (): Plataforma => actual;
export const funciones = (): Funciones => funcionesDe(actual);
