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

test("español con «usted»: sin voseo ni tuteo", () => {
  const permitidas = new Set(["más", "atrás", "demás", "además", "después", "inglés", "través", "francés", "país", "jamás", "quizás"]);
  const voseo = /^(ingresá|elegí|abrí|usá|probá|fijate|revisá|escribí|volvé|cerrá|tocá|seleccioná|arrastrá|deshacé|insertá|borrá|reordená|uní|leé|buscá|navegá|enderezá|mirá|hacé|poné|decí|andá|vení|dejá|agregá|colocá|importá|firmá|dibujá|guardá|elegila|dibujala|guardalas|reutilizala|arrastralo|guardala|probala)$/;
  for (const [clave, texto] of Object.entries(aplanar(es))) {
    for (const palabra of texto.toLowerCase().match(/[\p{L}]+/gu) ?? []) {
      expect(voseo.test(palabra), `${clave}: «${palabra}»`).toBe(false);
      const segunda = /(ás|és|ís)$/.test(palabra) && !permitidas.has(palabra);
      expect(segunda, `${clave}: «${palabra}» (¿vos?)`).toBe(false);
      expect(["tu", "tus", "vos", "te", "ti"].includes(palabra), `${clave}: «${palabra}» (¿tú?)`).toBe(false);
    }
  }
});
