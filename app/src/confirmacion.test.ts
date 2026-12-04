// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test, vi } from "vitest";
import { reemplazarConfirmacion } from "./confirmacion";

test("sin confirmación pendiente: devuelve la nueva", () => {
  const resolver = vi.fn();
  expect(reemplazarConfirmacion(null, { titulo: "a" }, resolver)).toEqual({ titulo: "a", resolver });
  expect(resolver).not.toHaveBeenCalled();
});

test("con una pendiente: la anterior se resuelve con «no» (nadie queda esperando) y queda la nueva", () => {
  const anterior = vi.fn();
  const nueva = vi.fn();
  const vieja = { titulo: "vieja", resolver: anterior };
  const r = reemplazarConfirmacion(vieja, { titulo: "nueva" }, nueva);
  expect(anterior).toHaveBeenCalledExactlyOnceWith(false);
  expect(nueva).not.toHaveBeenCalled();
  expect(r).toEqual({ titulo: "nueva", resolver: nueva });
});
