// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { mensajeError } from "./api";

const t = (k: string) => `«${k}»`;

test("el error de escritura muestra el detalle del sistema", () => {
  expect(mensajeError({ tipo: "Escritura", detalle: "No space left on device (os error 28)" }, t)).toBe(
    "«errores.Escritura» (No space left on device (os error 28))",
  );
});

test("los demás errores, solo su texto", () => {
  expect(mensajeError({ tipo: "Locked" }, t)).toBe("«errores.Locked»");
  expect(mensajeError({ tipo: "Corrupt", detalle: "xref" }, t)).toBe("«errores.Corrupt»");
});
