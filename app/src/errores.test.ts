// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { esCancelado, mensajeConversion, mensajeError, mensajeImpresion } from "./api";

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

test("conversiones: cada tipo tiene su texto; el motor se traduce como siempre", () => {
  expect(mensajeConversion({ tipo: "SinLibreOffice" }, t)).toBe("«convertir.error.SinLibreOffice»");
  expect(mensajeConversion({ tipo: "Descarga", detalle: "timeout" }, t)).toBe("«convertir.error.Descarga» (timeout)");
  expect(mensajeConversion({ tipo: "Motor", detalle: { tipo: "Corrupt", detalle: "xref" } }, t)).toBe("«errores.Corrupt»");
  // Sin permiso de copiar: se explica en términos de convertir, no de «cambiar».
  expect(mensajeConversion({ tipo: "Motor", detalle: { tipo: "Restringido" } }, t)).toBe("«convertir.error.Restringido»");
  expect(mensajeConversion("raro", t)).toBe("«errores.Internal»");
});

test("conversiones: el detalle largo de LibreOffice se corta", () => {
  const m = mensajeConversion({ tipo: "LibreOffice", detalle: "x".repeat(500) }, t);
  expect(m.length).toBeLessThan(260);
  expect(m.endsWith("…)")).toBe(true);
});

test("conversiones: cancelar no es un error", () => {
  expect(esCancelado({ tipo: "Cancelado" })).toBe(true);
  expect(esCancelado({ tipo: "Motor", detalle: { tipo: "Cancelado" } })).toBe(true);
  expect(esCancelado({ tipo: "Ocupado" })).toBe(false);
  expect(esCancelado(null)).toBe(false);
});

test("imprimir: los códigos del proceso se traducen; lo desconocido va solo como detalle técnico", () => {
  for (const c of ["Ilegible", "Contrasena", "Restringido", "Ocupado", "NoDisponible", "Documento"])
    expect(mensajeImpresion(c, t)).toBe(`«imprimir.errores.${c}»`);
  expect(mensajeImpresion("main thread gone", t)).toBe("«imprimir.errores.Interno» (main thread gone)");
  expect(mensajeImpresion(undefined, t)).toBe("«imprimir.errores.Interno»");
});
