// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { Fuente } from "./Organizador";

export type Aviso = "firmas" | "contrasena" | "anotaciones";

/**
 * Qué avisar antes de escribir una copia armada con páginas de `fuentes` (guardar, extraer, separar).
 * Un documento firmado ya tiene anotaciones (el campo de firma): con avisar de las firmas alcanza.
 */
export function avisosAntesDeCopiar(fuentes: Fuente[]): Aviso[] {
  const firmas = fuentes.some((f) => f.info.firmado);
  const avisos: Aviso[] = [];
  if (firmas) avisos.push("firmas");
  if (fuentes.some((f) => f.cifrado)) avisos.push("contrasena");
  if (fuentes.some((f) => f.info.anotaciones && !f.info.firmado)) avisos.push("anotaciones");
  return avisos;
}
