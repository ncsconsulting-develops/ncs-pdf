// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { Menu, MenuItem, PredefinedMenuItem, Submenu } from "@tauri-apps/api/menu";
import { t } from "../i18n";
import { definicionMenu, type IdMenu } from "./definicion";

/** Arma el menú de la app y lo instala. `acciones[id]` se llama al elegir cada opción. */
export async function instalarMenu(acciones: Record<IdMenu, () => void>): Promise<void> {
  const submenus = await Promise.all(
    definicionMenu(t).map(async (s) =>
      Submenu.new({
        text: s.titulo,
        items: await Promise.all(
          s.items.map((i) =>
            "id" in i
              ? MenuItem.new({ id: i.id, text: i.texto, accelerator: i.atajo, action: () => acciones[i.id]() })
              : PredefinedMenuItem.new({ item: i.predef }),
          ),
        ),
      }),
    ),
  );
  const menu = await Menu.new({ items: submenus });
  await menu.setAsAppMenu();
}
