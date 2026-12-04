// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { Fuente } from "./Organizador";

export type Aviso = "firmas" | "contrasena";

/**
 * Qué avisar antes de escribir una copia armada con páginas de `fuentes` (los orígenes distintos usados).
 * Las anotaciones, los formularios, los enlaces y el índice se conservan; un solo origen conserva también
 * la contraseña. Lo que se pierde: la validez de las firmas, y la contraseña y las restricciones del autor al juntar
 * varios documentos.
 */
export function avisosAntesDeCopiar(fuentes: Fuente[]): Aviso[] {
  const avisos: Aviso[] = [];
  if (fuentes.some((f) => f.info.firmado)) avisos.push("firmas");
  const protegido = (f: Fuente) => f.cifrado || !f.info.permite_editar || !f.info.permite_anotar;
  if (fuentes.length > 1 && fuentes.some(protegido)) avisos.push("contrasena");
  return avisos;
}
