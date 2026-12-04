// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import es from "../locales/es.json";
import en from "../locales/en.json";
import { aplanar } from "../i18n";
import { leerCinta, modoDePestana, PESTANAS_CINTA, pestanaDeModo, pestanasVisibles } from "./definicion";

test("en esta etapa se ven Inicio, Organizar, Firmar y Editar (no Convertir)", () => {
  expect(pestanasVisibles().map((p) => p.id)).toEqual(["inicio", "organizar", "firmar", "editar"]);
});

test("ninguna pestaña visible está vacía y los ids de herramientas son únicos", () => {
  for (const p of pestanasVisibles()) expect(p.herramientas.length, p.id).toBeGreaterThan(0);
  const ids = PESTANAS_CINTA.flatMap((p) => p.herramientas.map((h) => h.id));
  expect(new Set(ids).size).toBe(ids.length);
});

test("una pestaña sin herramientas no se muestra", () => {
  expect(pestanasVisibles([...PESTANAS_CINTA, { id: "convertir", herramientas: [] }]).map((p) => p.id)).not.toContain("convertir");
});

test("cada pestaña y herramienta tiene nombre y ayuda en es y en", () => {
  for (const dic of [aplanar(es), aplanar(en)]) {
    for (const p of PESTANAS_CINTA) {
      expect(dic[`cinta.pestanas.${p.id}`], p.id).toBeTruthy();
      for (const h of p.herramientas) {
        expect(dic[`cinta.herramientas.${h.id}.nombre`], h.id).toBeTruthy();
        expect(dic[`cinta.herramientas.${h.id}.ayuda`], h.id).toBeTruthy();
      }
    }
  }
});

test("última pestaña recordada: lo desconocido vuelve a Inicio", () => {
  expect(leerCinta(null)).toBe("inicio");
  expect(leerCinta("firmar")).toBe("firmar");
  expect(leerCinta("organizar")).toBe("organizar");
  expect(leerCinta("editar")).toBe("editar");
  expect(leerCinta("convertir")).toBe("inicio");
  expect(leerCinta("{basura")).toBe("inicio");
});

test("pestaña de la cinta y modo del documento son lo mismo", () => {
  expect(pestanaDeModo("leer")).toBe("inicio");
  expect(pestanaDeModo("organizar")).toBe("organizar");
  expect(pestanaDeModo("firmar")).toBe("firmar");
  expect(pestanaDeModo("editar")).toBe("editar");
  expect(modoDePestana("editar")).toBe("editar");
  for (const p of pestanasVisibles()) expect(pestanaDeModo(modoDePestana(p.id))).toBe(p.id);
});

test("la pestaña Firmar suma la firma con certificado y la verificación (etapa 4)", () => {
  const firmar = PESTANAS_CINTA.find((p) => p.id === "firmar")!.herramientas;
  expect(firmar.map((h) => h.id)).toEqual(["colocar", "dibujar", "importar", "iniciales", "lugares", "deshacerFirmas", "rehacerFirmas", "quitarTodas", "verificarFirmas", "guardarFirmado", "firmaDigital"]);
  expect(firmar.filter((h) => h.principal).map((h) => h.id)).toEqual(["guardarFirmado", "firmaDigital"]);
});

test("la pestaña Editar: escribir y tapar, marcar, dibujar, deshacer y guardar (etapa 5)", () => {
  const editar = PESTANAS_CINTA.find((p) => p.id === "editar")!.herramientas;
  expect(editar.map((h) => h.id)).toEqual([
    "agregarTexto", "editarTexto", "tapar", "resaltar", "subrayar", "tachar", "rectangulo", "linea", "flecha", "lapiz", "nota",
    "deshacerEdicion", "rehacerEdicion", "guardarEditado",
  ]);
  expect(new Set(editar.map((h) => h.grupo)).size).toBe(5);
  expect(editar.filter((h) => h.principal).map((h) => h.id)).toEqual(["guardarEditado"]);
});
