// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { afterEach, expect, test, vi } from "vitest";
import { pedirReinicio, registrarReinicio } from "./reinicio";

let quitar: (() => void) | null = null;
afterEach(() => quitar?.());

function preparar(hayCambios: boolean, acepta: boolean) {
  const d = {
    hayCambios: () => hayCambios,
    confirmar: vi.fn(async () => acepta),
    reiniciar: vi.fn(async () => {}),
  };
  quitar = registrarReinicio(d);
  return d;
}

test("sin cambios: reinicia sin preguntar", async () => {
  const d = preparar(false, false);
  await pedirReinicio("idioma");
  expect(d.confirmar).not.toHaveBeenCalled();
  expect(d.reiniciar).toHaveBeenCalledOnce();
});

test("con cambios: pregunta; si acepta, reinicia", async () => {
  const d = preparar(true, true);
  await pedirReinicio("actualizacion");
  expect(d.confirmar).toHaveBeenCalledOnce();
  expect(d.reiniciar).toHaveBeenCalledOnce();
});

test("con cambios: si no acepta, no reinicia", async () => {
  const d = preparar(true, false);
  await pedirReinicio("idioma");
  expect(d.confirmar).toHaveBeenCalledOnce();
  expect(d.reiniciar).not.toHaveBeenCalled();
});

test("sin la app montada no hace nada", async () => {
  await expect(pedirReinicio("idioma")).resolves.toBeUndefined();
});
