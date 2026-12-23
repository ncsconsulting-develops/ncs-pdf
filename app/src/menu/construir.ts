// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu } from "@tauri-apps/api/menu";
import type { PreferenciaIdioma } from "../idioma";
import { t } from "../i18n";
import { plataforma } from "../plataforma";
import { textoConAtajo } from "./atajos";
import { definicionMenu, type IdMenu, type Item, type Predefinido, type Submenu as DefSubmenu } from "./definicion";

/** Arma el menú de la app y lo instala. `acciones[id]` se llama al elegir cada opción; `idioma` marca el elegido. */
export async function instalarMenu(acciones: Record<IdMenu, () => void>, idioma: PreferenciaIdioma): Promise<void> {
  const elemento = (i: Item | Predefinido | DefSubmenu): Promise<MenuItem | CheckMenuItem | PredefinedMenuItem | Submenu> => {
    if ("titulo" in i) return submenu(i);
    if ("predef" in i) return PredefinedMenuItem.new({ item: i.predef, text: i.texto });
    // En Windows los atajos los atiende la interfaz (ver atajos.ts); el menú solo los muestra.
    const combinacion = plataforma() === "windows" ? { text: textoConAtajo(i.texto, i.atajo) } : { text: i.texto, accelerator: i.atajo };
    const base = { id: i.id, ...combinacion, action: () => acciones[i.id]() };
    return i.marcado === undefined ? MenuItem.new(base) : CheckMenuItem.new({ ...base, checked: i.marcado });
  };
  const submenu = async (s: DefSubmenu): Promise<Submenu> =>
    Submenu.new({ text: s.titulo, items: await Promise.all(s.items.map(elemento)) });
  const menu = await Menu.new({ items: await Promise.all(definicionMenu(t, idioma, plataforma() === "macos").map(submenu)) });
  await menu.setAsAppMenu();
}
