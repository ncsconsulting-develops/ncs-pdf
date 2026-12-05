// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { extensionesAPdf, nombreDestino, nombresImagenes, paginasUnicas, planAPdf, porcentaje, tipoArchivo } from "./archivos";

test("tipoArchivo: por la extensión, sin importar mayúsculas", () => {
  expect(tipoArchivo("/a/FOTO.HEIC")).toBe("imagen");
  expect(tipoArchivo("/a/foto.jpeg")).toBe("imagen");
  expect(tipoArchivo("/a/escaneo.tif")).toBe("imagen");
  expect(tipoArchivo("/a/planilla.XLSX")).toBe("oficina");
  expect(tipoArchivo("/a/carta.odt")).toBe("oficina");
  expect(tipoArchivo("/a/Contrato.PDF")).toBe("pdf");
  expect(tipoArchivo("/a/notas.txt")).toBe("otro");
  expect(tipoArchivo("/a/sin-extension")).toBe("otro");
  expect(tipoArchivo("C:\\docs\\informe.docx")).toBe("oficina");
});

test("planAPdf: imágenes en el mismo orden", () => {
  expect(planAPdf(["/a/3.png", "/a/1.jpg", "/a/2.HEIC"])).toEqual({ tipo: "imagenes", rutas: ["/a/3.png", "/a/1.jpg", "/a/2.HEIC"] });
});

test("planAPdf sin HEIC (Windows, Linux): la foto HEIC se avisa antes de convertir", () => {
  expect(planAPdf(["/a/3.png", "/a/2.HEIC"], false)).toEqual({ error: "heic", nombre: "2.HEIC" });
  expect(planAPdf(["C:\\fotos\\viaje.heif"], false)).toEqual({ error: "heic", nombre: "viaje.heif" });
  expect(planAPdf(["/a/3.png", "/a/1.jpg"], false)).toEqual({ tipo: "imagenes", rutas: ["/a/3.png", "/a/1.jpg"] });
  expect(planAPdf(["/a/carta.docx"], false)).toEqual({ tipo: "oficina", ruta: "/a/carta.docx" });
});

test("extensionesAPdf: sin HEIC donde no se puede", () => {
  expect(extensionesAPdf(true)).toContain("heic");
  expect(extensionesAPdf(false)).not.toContain("heic");
  expect(extensionesAPdf(false)).not.toContain("heif");
  expect(extensionesAPdf(false)).toEqual(expect.arrayContaining(["png", "jpg", "tiff", "docx", "odp"]));
});

test("planAPdf: un documento de oficina", () => {
  expect(planAPdf(["/a/carta.docx"])).toEqual({ tipo: "oficina", ruta: "/a/carta.docx" });
});

test("planAPdf: mezclas, varios de oficina y formatos que no se convierten", () => {
  expect(planAPdf(["/a/foto.png", "/a/carta.docx"])).toEqual({ error: "mezcla" });
  expect(planAPdf(["/a/uno.docx", "/a/dos.docx"])).toEqual({ error: "variasOficina" });
  expect(planAPdf(["/a/notas.txt"])).toEqual({ error: "noAdmitido", nombre: "notas.txt" });
  expect(planAPdf(["/a/foto.png", "/a/notas.txt"])).toEqual({ error: "noAdmitido", nombre: "notas.txt" });
  expect(planAPdf(["/a/ya.pdf"])).toEqual({ error: "noAdmitido", nombre: "ya.pdf" });
  expect(planAPdf([])).toEqual({ error: "noAdmitido" });
});

test("nombreDestino: cambia solo la última extensión", () => {
  expect(nombreDestino("/a/Contrato.final.docx", "pdf")).toBe("Contrato.final.pdf");
  expect(nombreDestino("/a/Informe.pdf", "docx")).toBe("Informe.docx");
  expect(nombreDestino("/a/Informe.PDF", "txt")).toBe("Informe.txt");
  expect(nombreDestino("/a/LEEME", "pdf")).toBe("LEEME.pdf");
  expect(nombreDestino("C:\\docs\\v1.2 notas.pdf", "txt")).toBe("v1.2 notas.txt");
});

test("porcentaje: entero de 0 a 100; sin total, 0", () => {
  expect(porcentaje({ hecho: 0, total: 0 })).toBe(0);
  expect(porcentaje({ hecho: 1, total: 3 })).toBe(33);
  expect(porcentaje({ hecho: 2, total: 3 })).toBe(66);
  expect(porcentaje({ hecho: 3, total: 3 })).toBe(100);
  expect(porcentaje({ hecho: 5, total: 3 })).toBe(100);
});

test("nombresImagenes: como el motor (<base>-<n>, con ceros según el total)", () => {
  expect(nombresImagenes("Informe", [], 3, "png")).toEqual(["Informe-1.png", "Informe-2.png", "Informe-3.png"]);
  expect(nombresImagenes("Informe", [0, 9], 12, "jpg")).toEqual(["Informe-01.jpg", "Informe-10.jpg"]);
  expect(nombresImagenes("x", [99], 100, "png")).toEqual(["x-100.png"]);
});

test("paginasUnicas: las de los rangos, sin repetir y en orden", () => {
  expect(paginasUnicas([[2, 3], [0], [3, 4]])).toEqual([0, 2, 3, 4]);
});
