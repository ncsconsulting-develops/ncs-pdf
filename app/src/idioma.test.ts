// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { CLAVE_IDIOMA, leerPreferencia, resolverIdioma } from "./idioma";

test("resolverIdioma: «sistema» sigue al sistema; es y en se respetan", () => {
  expect(resolverIdioma("sistema", "en-US")).toBe("en");
  expect(resolverIdioma("sistema", "en")).toBe("en");
  expect(resolverIdioma("sistema", "es-CL")).toBe("es");
  expect(resolverIdioma("sistema", "fr-FR")).toBe("es");
  expect(resolverIdioma("sistema", "")).toBe("es");
  expect(resolverIdioma("es", "en-US")).toBe("es");
  expect(resolverIdioma("en", "es-CL")).toBe("en");
});

test("leerPreferencia: solo sistema, es o en; lo demás es «sistema»", () => {
  expect(leerPreferencia("es")).toBe("es");
  expect(leerPreferencia("en")).toBe("en");
  expect(leerPreferencia("sistema")).toBe("sistema");
  expect(leerPreferencia("xx")).toBe("sistema");
  expect(leerPreferencia(null)).toBe("sistema");
  expect(leerPreferencia("")).toBe("sistema");
});

test("clave de la preferencia", () => {
  expect(CLAVE_IDIOMA).toBe("ncs-pdf.idioma");
});
