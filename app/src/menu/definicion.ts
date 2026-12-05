// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { PreferenciaIdioma } from "../idioma";

export type IdMenu =
  | "acerca" | "buscarActualizaciones" | "idiomaSistema" | "idiomaEs" | "idiomaEn" | "abrir" | "juntar" | "guardarComo" | "imprimir" | "cerrar" | "deshacer" | "rehacer" | "buscar"
  | "acercar" | "alejar" | "ajustar" | "lateral" | "organizar" | "salir"
  | "cintaInicio" | "cintaFirmar" | "dibujarFirma" | "importarFirma" | "lugaresFirma" | "guardarFirmado"
  | "firmaDigital" | "verificarFirmas"
  | "cintaEditar" | "agregarTexto" | "editarTexto" | "tapar" | "resaltar" | "subrayar" | "tachar" | "rectangulo" | "linea" | "flecha"
  | "lapiz" | "nota" | "guardarEditado"
  | "convertirWord" | "convertirImagenes" | "convertirTexto" | "convertirAPdf" | "cintaConvertir";
export interface Item {
  id: IdMenu;
  texto: string;
  atajo?: string;
  /** Opción con casilla (marcada o no). */
  marcado?: boolean;
}
/** Elementos del sistema (los nombres son los de PredefinedMenuItem de Tauri). */
export interface Predefinido {
  predef: "Separator" | "Services" | "Hide" | "HideOthers" | "ShowAll" | "Quit" | "Undo" | "Redo" | "Cut" | "Copy" | "Paste" | "SelectAll" | "Minimize" | "Fullscreen" | "CloseWindow";
  /** Texto ya traducido. Sin él, muda pone la etiqueta fija en inglés (AppKit no la traduce). Todos menos Separator. */
  texto?: string;
}
export interface Submenu {
  titulo: string;
  items: Array<Item | Predefinido | Submenu>;
}

type T = (clave: string, vars?: Record<string, string | number>) => string;

/** Elementos del sistema que solo existen en macOS (en Windows y Linux muda no los implementa). */
const SOLO_MAC: ReadonlySet<Predefinido["predef"]> = new Set(["Services", "Hide", "HideOthers", "ShowAll", "Fullscreen"]);

/** Quita los elementos solo de macOS y los separadores que quedan sobrando (al principio, al final o repetidos). */
function sinLoDeMac(s: Submenu): Submenu {
  const items: Submenu["items"] = [];
  for (const i of s.items) {
    if ("predef" in i && SOLO_MAC.has(i.predef)) continue;
    const sep = "predef" in i && i.predef === "Separator";
    const anterior = items[items.length - 1];
    if (sep && (!anterior || ("predef" in anterior && anterior.predef === "Separator"))) continue;
    items.push("titulo" in i ? sinLoDeMac(i) : i);
  }
  const ultimo = items[items.length - 1];
  if (ultimo && "predef" in ultimo && ultimo.predef === "Separator") items.pop();
  return { ...s, items };
}

/** Menú de la app. Pura: la arma `construir.ts` con la API de Tauri. `mac = false`: sin lo propio de macOS. */
export function definicionMenu(t: T, idioma: PreferenciaIdioma = "sistema", mac = true): Submenu[] {
  const menu = definicionCompleta(t, idioma);
  return mac ? menu : menu.map(sinLoDeMac);
}

function definicionCompleta(t: T, idioma: PreferenciaIdioma): Submenu[] {
  const sis = (predef: Exclude<Predefinido["predef"], "Separator">, clave: string): Predefinido => ({
    predef,
    texto: t(`menu.sistema.${clave}`, { app: t("app.nombre") }),
  });
  return [
    {
      titulo: t("app.nombre"),
      items: [
        { id: "acerca", texto: t("menu.acerca") },
        // El idioma elegido se aplica al volver a abrir la app.
        {
          titulo: t("menu.idioma"),
          items: [
            { id: "idiomaSistema", texto: t("menu.idiomaSistema"), marcado: idioma === "sistema" },
            { id: "idiomaEs", texto: t("menu.idiomaEs"), marcado: idioma === "es" },
            { id: "idiomaEn", texto: t("menu.idiomaEn"), marcado: idioma === "en" },
          ],
        },
        { id: "buscarActualizaciones", texto: t("menu.buscarActualizaciones") },
        { predef: "Separator" },
        sis("Services", "servicios"),
        { predef: "Separator" },
        sis("Hide", "ocultar"),
        sis("HideOthers", "ocultarOtros"),
        sis("ShowAll", "mostrarTodo"),
        { predef: "Separator" },
        // Propio (no el predefinido): ⌘Q pregunta antes de perder cambios sin guardar.
        { id: "salir", texto: t("menu.salir"), atajo: "CmdOrCtrl+Q" },
      ],
    },
    {
      titulo: t("menu.archivo"),
      items: [
        { id: "abrir", texto: t("menu.abrir"), atajo: "CmdOrCtrl+O" },
        { id: "juntar", texto: t("menu.juntar"), atajo: "CmdOrCtrl+Shift+J" },
        { predef: "Separator" },
        { id: "guardarComo", texto: t("menu.guardarComo"), atajo: "CmdOrCtrl+Shift+S" },
        { predef: "Separator" },
        { id: "convertirWord", texto: t("menu.convertirWord") },
        { id: "convertirImagenes", texto: t("menu.convertirImagenes") },
        { id: "convertirTexto", texto: t("menu.convertirTexto") },
        { id: "convertirAPdf", texto: t("menu.convertirAPdf") },
        { predef: "Separator" },
        { id: "imprimir", texto: t("menu.imprimir"), atajo: "CmdOrCtrl+P" },
        { predef: "Separator" },
        { id: "cerrar", texto: t("menu.cerrar"), atajo: "CmdOrCtrl+W" },
      ],
    },
    {
      titulo: t("menu.edicion"),
      items: [
        // Propios: en un campo de texto deshacen el texto; en el organizador, los cambios de páginas.
        { id: "deshacer", texto: t("menu.deshacer"), atajo: "CmdOrCtrl+Z" },
        { id: "rehacer", texto: t("menu.rehacer"), atajo: "CmdOrCtrl+Shift+Z" },
        { predef: "Separator" },
        sis("Cut", "cortar"),
        sis("Copy", "copiar"),
        sis("Paste", "pegar"),
        sis("SelectAll", "seleccionarTodo"),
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
        // Pestañas de la cinta (la última usada se recuerda).
        { id: "cintaInicio", texto: t("menu.cintaInicio"), atajo: "CmdOrCtrl+Alt+1" },
        { id: "organizar", texto: t("menu.organizar"), atajo: "CmdOrCtrl+Alt+O" },
        { id: "cintaFirmar", texto: t("menu.cintaFirmar"), atajo: "CmdOrCtrl+Alt+S" },
        { id: "cintaEditar", texto: t("menu.cintaEditar"), atajo: "CmdOrCtrl+Alt+E" },
        { id: "cintaConvertir", texto: t("menu.cintaConvertir"), atajo: "CmdOrCtrl+Alt+C" },
        { predef: "Separator" },
        sis("Fullscreen", "pantallaCompleta"),
      ],
    },
    {
      titulo: t("menu.firmar"),
      items: [
        { id: "dibujarFirma", texto: t("menu.dibujarFirma") },
        { id: "importarFirma", texto: t("menu.importarFirma") },
        { id: "lugaresFirma", texto: t("menu.lugaresFirma") },
        { predef: "Separator" },
        { id: "guardarFirmado", texto: t("menu.guardarFirmado") },
        { predef: "Separator" },
        { id: "firmaDigital", texto: t("menu.firmaDigital") },
        { id: "verificarFirmas", texto: t("menu.verificarFirmas") },
      ],
    },
    {
      // Las mismas herramientas que la pestaña Editar de la cinta.
      titulo: t("menu.editarPdf"),
      items: [
        { id: "agregarTexto", texto: t("menu.agregarTexto"), atajo: "CmdOrCtrl+Alt+T" },
        { id: "editarTexto", texto: t("menu.editarTexto") },
        { id: "tapar", texto: t("menu.tapar") },
        { predef: "Separator" },
        { id: "resaltar", texto: t("menu.resaltar") },
        { id: "subrayar", texto: t("menu.subrayar") },
        { id: "tachar", texto: t("menu.tachar") },
        { predef: "Separator" },
        { id: "rectangulo", texto: t("menu.rectangulo") },
        { id: "linea", texto: t("menu.linea") },
        { id: "flecha", texto: t("menu.flecha") },
        { id: "lapiz", texto: t("menu.lapiz") },
        { id: "nota", texto: t("menu.nota") },
        { predef: "Separator" },
        { id: "guardarEditado", texto: t("menu.guardarEditado") },
      ],
    },
    { titulo: t("menu.ventana"), items: [sis("Minimize", "minimizar"), sis("CloseWindow", "cerrarVentana")] },
  ];
}
