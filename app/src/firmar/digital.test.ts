// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import type { EstadoFirma, LugarFirma } from "../api";
import { campoDeColocada, fechaFirma, lineasApariencia, origenesFirma, rectApariencia, redDeAjustes, resumenEstado, resumenGeneral } from "./digital";

const A4 = { width: 595, height: 842 };

test("la apariencia agrega una banda de texto debajo de la firma", () => {
  expect(rectApariencia({ x: 100, y: 600, ancho: 150, alto: 50 }, A4, 2)).toEqual({ x0: 100, y0: 600, x1: 250, y1: 670 });
  expect(rectApariencia({ x: 100, y: 600, ancho: 150, alto: 50 }, A4, 0)).toEqual({ x0: 100, y0: 600, x1: 250, y1: 650 });
});

test("si la banda no cabe abajo, la apariencia sube sin salir de la página", () => {
  const r = rectApariencia({ x: 100, y: 800, ancho: 150, alto: 40 }, A4, 2);
  expect(r.y1).toBe(842);
  expect(r.y1 - r.y0).toBe(60);
});

test("líneas de la apariencia: firmante y fecha con zona horaria", () => {
  const d = new Date(2026, 11, 4, 9, 5);
  const [a, b] = lineasApariencia("Firmado digitalmente por", "José Pérez", d);
  expect(a).toBe("Firmado digitalmente por José Pérez");
  expect(b).toMatch(/^2026-12-04 09:05 [+-]\d\d:\d\d$/);
  expect(fechaFirma(d)).toBe(b);
});

test("una firma colocada sobre un campo de firma vacío usa ese campo", () => {
  const lugares: LugarFirma[] = [
    { pagina: 0, rect: { x0: 300, y0: 692, x1: 500, y1: 742 }, tipo: "campo", etiqueta: "Firma cliente", campo: "form1[0].Firma cliente" },
    { pagina: 0, rect: { x0: 50, y0: 100, x1: 200, y1: 150 }, tipo: "linea", etiqueta: "Firma" },
  ];
  expect(campoDeColocada({ pagina: 0, caja: { x: 320, y: 700, ancho: 120, alto: 30 } }, lugares)).toBe("form1[0].Firma cliente");
  expect(campoDeColocada({ pagina: 1, caja: { x: 320, y: 700, ancho: 120, alto: 30 } }, lugares)).toBeNull();
  expect(campoDeColocada({ pagina: 0, caja: { x: 60, y: 110, ancho: 100, alto: 30 } }, lugares)).toBeNull();
});

const base: EstadoFirma = {
  campo: "Firma 1", firmante: null, nombre_declarado: null, hora_declarada: null, hora_sello: null, sello_valido: null, sello_confiable: null,
  integridad: "intacta", cubre_todo: true, firmas_despues: 0, validacion_despues: 0, otros_cambios_despues: 0,
  confianza: { estado: "confiable" }, nivel: "B-B", sub_filter: "ETSI.CAdES.detached", pagina: null, visible: false, sello_documento: false,
};

test("resumen del estado de una firma", () => {
  expect(resumenEstado(base)).toBe("valida");
  expect(resumenEstado({ ...base, firmas_despues: 1, validacion_despues: 1, cubre_todo: false })).toBe("valida");
  expect(resumenEstado({ ...base, confianza: { estado: "no_confiable", detalle: "raíz desconocida" } })).toBe("advertencia");
  expect(resumenEstado({ ...base, otros_cambios_despues: 1, cubre_todo: false })).toBe("advertencia");
  expect(resumenEstado({ ...base, sello_valido: false })).toBe("advertencia");
  expect(resumenEstado({ ...base, integridad: "alterada" })).toBe("invalida");
  expect(resumenEstado({ ...base, integridad: "ilegible" })).toBe("ilegible");
  expect(resumenEstado({ ...base, sello_valido: true, sello_confiable: false })).toBe("advertencia");
});

test("qué red usa la firma según los ajustes", () => {
  expect(redDeAjustes({ tsa: "", ltv: false, pkcs11: "" })).toBe("ninguna");
  expect(redDeAjustes({ tsa: "   ", ltv: false, pkcs11: "" })).toBe("ninguna");
  expect(redDeAjustes({ tsa: "http://tsa", ltv: false, pkcs11: "" })).toBe("tsa");
  expect(redDeAjustes({ tsa: "http://tsa", ltv: true, pkcs11: "" })).toBe("tsaLtv");
  expect(redDeAjustes({ tsa: "", ltv: true, pkcs11: "" })).toBe("ltv");
});

test("resumen general: la peor de las firmas", () => {
  expect(resumenGeneral([base, { ...base, integridad: "ilegible" }])).toBe("ilegible");
  expect(resumenGeneral([{ ...base, integridad: "alterada" }, { ...base, integridad: "ilegible" }])).toBe("invalida");
  expect(resumenGeneral([base, { ...base, otros_cambios_despues: 1 }])).toBe("advertencia");
  expect(resumenGeneral([base])).toBe("valida");
});

test("orígenes de la clave: sin Llavero fuera de macOS", () => {
  expect(origenesFirma(true)).toEqual(["p12", "llavero", "token"]);
  expect(origenesFirma(false)).toEqual(["p12", "token"]);
});
