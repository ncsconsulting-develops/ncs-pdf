// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import type { DocInfo } from "../api";
import { avisosAntesDeCopiar } from "./avisos";

const info = (firmado: boolean): DocInfo => ({ page_count: 1, pages: [], title: null, path: "/x.pdf", firmado, anotaciones: true, cifrado: false, firmas_digitales: false, permite_editar: true, permite_anotar: true, permite_imprimir: true, docmdp: null });
const f = (firmado: boolean, cifrado: boolean) => ({ info: info(firmado), titulo: "x", cifrado });

test("las anotaciones se conservan: no hay aviso por ellas", () => {
  expect(avisosAntesDeCopiar([f(false, false)])).toEqual([]);
});

test("un solo origen con contraseña la conserva: sin aviso", () => {
  expect(avisosAntesDeCopiar([f(false, true)])).toEqual([]);
});

test("juntar con un origen con contraseña: el resultado sale sin contraseña", () => {
  expect(avisosAntesDeCopiar([f(false, true), f(false, false)])).toEqual(["contrasena"]);
});

test("firmas: siempre se avisa que dejan de valer", () => {
  expect(avisosAntesDeCopiar([f(true, false)])).toEqual(["firmas"]);
  expect(avisosAntesDeCopiar([f(true, true), f(false, false)])).toEqual(["firmas", "contrasena"]);
});

test("juntar con un origen restringido (aunque no figure como cifrado): el resultado sale sin restricciones", () => {
  const restringido = { info: { ...info(false), permite_editar: false }, titulo: "r", cifrado: false };
  const sinAnotar = { info: { ...info(false), permite_anotar: false }, titulo: "a", cifrado: false };
  expect(avisosAntesDeCopiar([restringido, f(false, false)])).toEqual(["contrasena"]);
  expect(avisosAntesDeCopiar([f(false, false), sinAnotar])).toEqual(["contrasena"]);
  expect(avisosAntesDeCopiar([restringido])).toEqual([]);
});
