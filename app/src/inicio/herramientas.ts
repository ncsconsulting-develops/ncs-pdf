// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Herramientas de la pantalla de inicio, agrupadas por tarea. Las de etapas futuras se muestran desactivadas.

export type IdHerramienta =
  | "abrir" | "imprimir"
  | "juntar" | "organizar" | "separar" | "extraer" | "rotar"
  | "firmaDibujada" | "timbre" | "firmaDigital"
  | "aWord" | "aPdf";

export interface Grupo {
  id: "leer" | "organizar" | "firmar" | "convertir";
  proximamente: boolean;
  herramientas: { id: IdHerramienta }[];
}

const h = (...ids: IdHerramienta[]) => ids.map((id) => ({ id }));

export const GRUPOS: Grupo[] = [
  { id: "leer", proximamente: false, herramientas: h("abrir", "imprimir") },
  { id: "organizar", proximamente: false, herramientas: h("juntar", "organizar", "separar", "extraer", "rotar") },
  { id: "firmar", proximamente: true, herramientas: h("firmaDibujada", "timbre", "firmaDigital") },
  { id: "convertir", proximamente: true, herramientas: h("aWord", "aPdf") },
];
