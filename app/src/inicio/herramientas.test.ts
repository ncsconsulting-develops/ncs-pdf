// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import es from "../locales/es.json";
import en from "../locales/en.json";
import { aplanar } from "../i18n";
import { GRUPOS } from "./herramientas";

const todas = GRUPOS.flatMap((g) => g.herramientas);

test("ids únicos", () => {
  expect(new Set(todas.map((h) => h.id)).size).toBe(todas.length);
});

test("cada herramienta y grupo tiene textos en es y en", () => {
  for (const dic of [aplanar(es), aplanar(en)]) {
    for (const g of GRUPOS) expect(dic[`inicio.grupos.${g.id}`], g.id).toBeTruthy();
    for (const h of todas) {
      expect(dic[`inicio.herramientas.${h.id}.titulo`], h.id).toBeTruthy();
      expect(dic[`inicio.herramientas.${h.id}.texto`], h.id).toBeTruthy();
    }
  }
});

test("las de etapas futuras van en grupos «próximamente»", () => {
  const disponibles = GRUPOS.filter((g) => !g.proximamente).flatMap((g) => g.herramientas.map((h) => h.id));
  expect(disponibles).toEqual(["abrir", "imprimir", "juntar", "organizar", "separar", "extraer", "rotar"]);
  expect(GRUPOS.filter((g) => g.proximamente).map((g) => g.id)).toEqual(["firmar", "convertir"]);
});
