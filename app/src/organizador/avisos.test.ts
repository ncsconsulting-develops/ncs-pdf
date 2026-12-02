// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import type { DocInfo } from "../api";
import { avisosAntesDeCopiar } from "./avisos";

const info = (firmado: boolean, anotaciones: boolean): DocInfo => ({ page_count: 1, pages: [], title: null, path: "/x.pdf", firmado, anotaciones });

test("sin nada que avisar", () => {
  expect(avisosAntesDeCopiar([{ info: info(false, false), titulo: "a", cifrado: false }])).toEqual([]);
});

test("firmas, contraseña y anotaciones, sin repetir y en orden", () => {
  const fuentes = [
    { info: info(true, true), titulo: "a", cifrado: false },
    { info: info(false, true), titulo: "b", cifrado: true },
  ];
  expect(avisosAntesDeCopiar(fuentes)).toEqual(["firmas", "contrasena", "anotaciones"]);
});

test("firmado implica anotaciones (el campo de firma es una): no se repite el aviso", () => {
  expect(avisosAntesDeCopiar([{ info: info(true, true), titulo: "a", cifrado: false }])).toEqual(["firmas"]);
});
