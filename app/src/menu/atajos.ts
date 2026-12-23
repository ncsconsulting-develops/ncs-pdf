// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Atajos del menú en Windows. Ahí WebView2 recibe las teclas en otro proceso y los atajos del menú no llegan nunca:
// Ctrl+F abría el buscador de Edge, Ctrl+P imprimía la ventana y F5 recargaba la app (cerrando los documentos).
// La interfaz los atiende; el menú solo muestra la combinación.
import type { IdMenu, Submenu } from "./definicion";

export interface Tecla {
  key: string;
  code: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
  /** AltGr: en Windows equivale a Ctrl+Alt y, si la tecla escribe algo (€, |), llega sin `ctrlKey` ni `altKey`. */
  altGr: boolean;
  /** El foco está en un campo de texto. */
  enCampo: boolean;
}

function coincide(atajo: string, t: Tecla): boolean {
  if (t.metaKey || (t.altGr && t.enCampo)) return false;
  const partes = atajo.split("+");
  const tecla = partes[partes.length - 1];
  if (!(t.ctrlKey || t.altGr) || partes.includes("Alt") !== (t.altKey || t.altGr)) return false;
  if (tecla === "Plus") return t.key === "+"; // según el teclado, con Shift o sin ella
  if (partes.includes("Shift") !== t.shiftKey) return false;
  if (t.key.toLowerCase() === tecla.toLowerCase()) return true;
  // Con Alt, `key` puede ser el símbolo que escribe la tecla.
  return partes.includes("Alt") && (t.code === `Key${tecla}` || t.code === `Digit${tecla}`);
}

/** La opción del menú que corresponde a la tecla, o null. */
export function idDeTecla(menu: Submenu[], t: Tecla): IdMenu | null {
  for (const s of menu)
    for (const i of s.items) {
      if ("titulo" in i) {
        const id = idDeTecla([i], t);
        if (id) return id;
      } else if ("id" in i && i.atajo && coincide(i.atajo, t)) return i.id;
    }
  return null;
}

export const recargaLaVista = (t: Tecla): boolean => t.key === "F5" || (t.ctrlKey && !t.altKey && t.key.toLowerCase() === "r");

/** Texto de la opción con su combinación a la derecha (sin registrarla). */
export const textoConAtajo = (texto: string, atajo?: string): string =>
  atajo ? `${texto}\t${atajo.replace("CmdOrCtrl", "Ctrl").replace("Plus", "+")}` : texto;

const esCampo = (e: EventTarget | null): boolean =>
  e instanceof HTMLTextAreaElement || e instanceof HTMLInputElement || (e instanceof HTMLElement && e.isContentEditable);

/** Atiende los atajos y frena lo que recargaría la app. Devuelve cómo quitarlo. */
export function escucharAtajos(menu: Submenu[], elegir: (id: IdMenu) => void): () => void {
  const alTeclear = (e: KeyboardEvent) => {
    const t: Tecla = {
      key: e.key, code: e.code, ctrlKey: e.ctrlKey, shiftKey: e.shiftKey, altKey: e.altKey, metaKey: e.metaKey,
      altGr: e.getModifierState("AltGraph"), enCampo: esCampo(e.target),
    };
    if (recargaLaVista(t)) return e.preventDefault();
    const id = idDeTecla(menu, t);
    if (!id) return;
    e.preventDefault();
    // Al mantener la tecla apretada solo se repite el zoom.
    if (!e.repeat || id === "acercar" || id === "alejar") elegir(id);
  };
  // El menú contextual de Edge trae «Actualizar» e «Imprimir»; se deja donde sirve para copiar o pegar.
  const alMenu = (e: MouseEvent) => {
    if (!esCampo(e.target) && !window.getSelection()?.toString()) e.preventDefault();
  };
  window.addEventListener("keydown", alTeclear);
  window.addEventListener("contextmenu", alMenu);
  return () => {
    window.removeEventListener("keydown", alTeclear);
    window.removeEventListener("contextmenu", alMenu);
  };
}
