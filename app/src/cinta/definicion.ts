// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Cinta de herramientas al abrir un documento (spec §2.9). Es solo datos: cada etapa suma sus pestañas o
// herramientas aquí (etapa 4: firma digital en «firmar»; etapa 5: «editar»; etapa 6: «convertir»), con su
// ícono en `Iconos.tsx` y sus textos en `cinta.*` de los locales. Una pestaña sin herramientas no se muestra.

export type IdPestanaCinta = "inicio" | "organizar" | "firmar" | "editar" | "convertir";

export type IdHerramientaCinta =
  // Inicio
  | "abrir" | "guardarComo" | "imprimir" | "buscar" | "alejar" | "acercar" | "ajustar" | "miniaturas"
  // Organizar
  | "rotarIzq" | "rotarDer" | "borrar" | "insertar" | "extraer" | "separar" | "juntar" | "deshacer" | "rehacer" | "guardar"
  // Firmar
  | "colocar" | "dibujar" | "importar" | "iniciales" | "lugares" | "deshacerFirmas" | "rehacerFirmas" | "quitarTodas" | "guardarFirmado"
  // Firmar, etapa 4 (firma digital con certificado)
  | "verificarFirmas" | "firmaDigital"
  // Editar (etapa 5)
  | "agregarTexto" | "editarTexto" | "tapar" | "resaltar" | "subrayar" | "tachar" | "rectangulo" | "linea" | "flecha" | "lapiz" | "nota"
  | "deshacerEdicion" | "rehacerEdicion" | "guardarEditado"
  // Convertir (etapa 6)
  | "aWord" | "aImagenes" | "aTexto" | "aPdf";

export interface HerramientaCinta {
  id: IdHerramientaCinta;
  /** Herramientas del mismo grupo van juntas; entre grupos hay un separador. */
  grupo: number;
  /** Acción principal de la pestaña (va al final, destacada). */
  principal?: boolean;
}

export interface PestanaCinta {
  id: IdPestanaCinta;
  herramientas: HerramientaCinta[];
}

const g = (grupo: number, ...ids: IdHerramientaCinta[]): HerramientaCinta[] => ids.map((id) => ({ id, grupo }));

export const PESTANAS_CINTA: PestanaCinta[] = [
  {
    id: "inicio",
    herramientas: [...g(0, "abrir", "guardarComo", "imprimir"), ...g(1, "buscar"), ...g(2, "alejar", "acercar", "ajustar"), ...g(3, "miniaturas")],
  },
  {
    id: "organizar",
    herramientas: [
      ...g(0, "rotarIzq", "rotarDer", "borrar"),
      ...g(1, "insertar", "extraer", "separar", "juntar"),
      ...g(2, "deshacer", "rehacer"),
      { id: "guardar", grupo: 3, principal: true },
    ],
  },
  {
    id: "firmar",
    herramientas: [
      ...g(0, "colocar", "dibujar", "importar", "iniciales"),
      ...g(1, "lugares"),
      ...g(2, "deshacerFirmas", "rehacerFirmas", "quitarTodas"),
      ...g(3, "verificarFirmas"),
      { id: "guardarFirmado", grupo: 4, principal: true },
      { id: "firmaDigital", grupo: 4, principal: true },
    ],
  },
  {
    id: "editar",
    herramientas: [
      ...g(0, "agregarTexto", "editarTexto", "tapar"),
      ...g(1, "resaltar", "subrayar", "tachar"),
      ...g(2, "rectangulo", "linea", "flecha", "lapiz", "nota"),
      ...g(3, "deshacerEdicion", "rehacerEdicion"),
      { id: "guardarEditado", grupo: 4, principal: true },
    ],
  },
  {
    // El documento se muestra para leer (`modoDePestana`); «A PDF» no usa el documento abierto.
    id: "convertir",
    herramientas: [...g(0, "aWord", "aImagenes", "aTexto"), { id: "aPdf", grupo: 1, principal: true }],
  },
];

/** Las pestañas que se muestran: las que tienen herramientas. */
export function pestanasVisibles(todas: PestanaCinta[] = PESTANAS_CINTA): PestanaCinta[] {
  return todas.filter((p) => p.herramientas.length > 0);
}

/** Clave de `localStorage` con la última pestaña usada. */
export const CLAVE_CINTA = "ncs-pdf.cinta";

export function leerCinta(texto: string | null): IdPestanaCinta {
  return pestanasVisibles().find((p) => p.id === texto)?.id ?? "inicio";
}

/** Modo de una pestaña de documento: cada pestaña de la cinta muestra el documento de una forma. */
export type ModoDocumento = "leer" | "organizar" | "firmar" | "editar";

export const pestanaDeModo = (m: ModoDocumento): IdPestanaCinta => (m === "leer" ? "inicio" : m);
export const modoDePestana = (p: IdPestanaCinta): ModoDocumento => (p === "organizar" || p === "firmar" || p === "editar" ? p : "leer");
