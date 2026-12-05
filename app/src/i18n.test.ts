// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import es from "./locales/es.json";
import en from "./locales/en.json";
import { aplanar, atajosDePc, traducir } from "./i18n";

test("es y en tienen las mismas claves", () => {
  expect(Object.keys(aplanar(en)).sort()).toEqual(Object.keys(aplanar(es)).sort());
});
test("traducir reemplaza variables y cae a la clave si falta", () => {
  const dic = aplanar({ a: { b: "Página {n} de {total}" } });
  expect(traducir(dic, "a.b", { n: 2, total: 9 })).toBe("Página 2 de 9");
  expect(traducir(dic, "no.existe")).toBe("no.existe");
});

test("traducir en PC: variante @pc si existe y atajos de PC", () => {
  const dic = aplanar({ a: { b: "Desde el Finder (⌘O)", "b@pc": "Desde la carpeta (⌘O)", c: "Rehacer (⇧⌘Z)" } });
  expect(traducir(dic, "a.b")).toBe("Desde el Finder (⌘O)");
  expect(traducir(dic, "a.b", undefined, true)).toBe("Desde la carpeta (Ctrl+O)");
  expect(traducir(dic, "a.c", undefined, true)).toBe("Rehacer (Ctrl+Shift+Z)");
  expect(traducir(dic, "no.existe", undefined, true)).toBe("no.existe");
});

test("atajosDePc", () => {
  expect(atajosDePc("Imprimir (⌘P)")).toBe("Imprimir (Ctrl+P)");
  expect(atajosDePc("⌥⌘O y ⇧⌘J")).toBe("Ctrl+Alt+O y Ctrl+Shift+J");
  expect(atajosDePc("⌘-clic")).toBe("Ctrl+clic");
  expect(atajosDePc("Acercar (⌘+) y alejar (⌘−)")).toBe("Acercar (Ctrl++) y alejar (Ctrl+−)");
  expect(atajosDePc("Seleccione las páginas (⌘ o ⇧ y clic)")).toBe("Seleccione las páginas (Ctrl o Shift y clic)");
  expect(atajosDePc("(⌘-click or ⇧-click)")).toBe("(Ctrl+click or Shift+click)");
  expect(atajosDePc("sin atajos")).toBe("sin atajos");
});

test("cada variante @pc tiene su texto base", () => {
  for (const dic of [aplanar(es), aplanar(en)])
    for (const clave of Object.keys(dic).filter((c) => c.endsWith("@pc"))) expect(dic[clave.slice(0, -3)], clave).toBeDefined();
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
