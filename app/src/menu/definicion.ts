// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

export type IdMenu = "acerca" | "abrir" | "imprimir" | "cerrar" | "buscar" | "acercar" | "alejar" | "ajustar" | "lateral";
export interface Item {
  id: IdMenu;
  texto: string;
  atajo?: string;
}
/** Elementos del sistema (los nombres son los de PredefinedMenuItem de Tauri). */
export interface Predefinido {
  predef: "Separator" | "Services" | "Hide" | "HideOthers" | "ShowAll" | "Quit" | "Undo" | "Redo" | "Cut" | "Copy" | "Paste" | "SelectAll" | "Minimize" | "Fullscreen" | "CloseWindow";
}
export interface Submenu {
  titulo: string;
  items: Array<Item | Predefinido>;
}

type T = (clave: string, vars?: Record<string, string | number>) => string;

/** Menú de la app. Pura: la arma `construir.ts` con la API de Tauri. */
export function definicionMenu(t: T): Submenu[] {
  return [
    {
      titulo: t("app.nombre"),
      items: [
        { id: "acerca", texto: t("menu.acerca") },
        { predef: "Separator" },
        { predef: "Services" },
        { predef: "Separator" },
        { predef: "Hide" },
        { predef: "HideOthers" },
        { predef: "ShowAll" },
        { predef: "Separator" },
        { predef: "Quit" },
      ],
    },
    {
      titulo: t("menu.archivo"),
      items: [
        { id: "abrir", texto: t("menu.abrir"), atajo: "CmdOrCtrl+O" },
        { predef: "Separator" },
        { id: "imprimir", texto: t("menu.imprimir"), atajo: "CmdOrCtrl+P" },
        { predef: "Separator" },
        { id: "cerrar", texto: t("menu.cerrar"), atajo: "CmdOrCtrl+W" },
      ],
    },
    {
      titulo: t("menu.edicion"),
      items: [
        { predef: "Undo" },
        { predef: "Redo" },
        { predef: "Separator" },
        { predef: "Cut" },
        { predef: "Copy" },
        { predef: "Paste" },
        { predef: "SelectAll" },
        { predef: "Separator" },
        { id: "buscar", texto: t("menu.buscar"), atajo: "CmdOrCtrl+F" },
      ],
    },
    {
      titulo: t("menu.ver"),
      items: [
        { id: "acercar", texto: t("menu.acercar"), atajo: "CmdOrCtrl+Plus" },
        { id: "alejar", texto: t("menu.alejar"), atajo: "CmdOrCtrl+-" },
        { id: "ajustar", texto: t("menu.ajustar"), atajo: "CmdOrCtrl+0" },
        { predef: "Separator" },
        { id: "lateral", texto: t("menu.lateral") },
        { predef: "Separator" },
        { predef: "Fullscreen" },
      ],
    },
    { titulo: t("menu.ventana"), items: [{ predef: "Minimize" }, { predef: "CloseWindow" }] },
  ];
}
