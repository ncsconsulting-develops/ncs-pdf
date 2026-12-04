// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Herramientas de la pantalla de inicio, agrupadas por tarea. Las de etapas futuras se muestran desactivadas
// («próximamente»).

export type IdHerramienta =
  | "abrir" | "imprimir"
  | "juntar" | "organizar" | "separar" | "extraer" | "rotar"
  | "firmaDibujada" | "timbre" | "firmaDigital"
  | "editarTexto" | "agregarTexto" | "anotar"
  | "aWord" | "aPdf";

export interface Herramienta {
  id: IdHerramienta;
  proximamente?: boolean;
}

export interface Grupo {
  id: "leer" | "organizar" | "firmar" | "editar" | "convertir";
  herramientas: Herramienta[];
}

const h = (...ids: IdHerramienta[]): Herramienta[] => ids.map((id) => ({ id }));
const prox = (...ids: IdHerramienta[]): Herramienta[] => ids.map((id) => ({ id, proximamente: true }));

export const GRUPOS: Grupo[] = [
  { id: "leer", herramientas: h("abrir", "imprimir") },
  { id: "organizar", herramientas: h("juntar", "organizar", "separar", "extraer", "rotar") },
  { id: "firmar", herramientas: h("firmaDibujada", "timbre", "firmaDigital") },
  { id: "editar", herramientas: h("editarTexto", "agregarTexto", "anotar") },
  { id: "convertir", herramientas: prox("aWord", "aPdf") },
];

/** Un grupo es «próximamente» si ninguna de sus herramientas está disponible todavía. */
export const grupoProximamente = (g: Grupo) => g.herramientas.every((x) => x.proximamente);
