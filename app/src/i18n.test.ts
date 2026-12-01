// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import es from "./locales/es.json";
import en from "./locales/en.json";
import { aplanar, traducir } from "./i18n";

test("es y en tienen las mismas claves", () => {
  expect(Object.keys(aplanar(en)).sort()).toEqual(Object.keys(aplanar(es)).sort());
});
test("traducir reemplaza variables y cae a la clave si falta", () => {
  const dic = aplanar({ a: { b: "Página {n} de {total}" } });
  expect(traducir(dic, "a.b", { n: 2, total: 9 })).toBe("Página 2 de 9");
  expect(traducir(dic, "no.existe")).toBe("no.existe");
});
