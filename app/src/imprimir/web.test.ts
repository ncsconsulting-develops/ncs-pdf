// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test, vi } from "vitest";
import type { DocInfo } from "../api";
import { enParalelo, errorAntesDeImprimir, esperarFinImpresion, orientacion, pppImpresion, PRESUPUESTO_PIXELES, Turno } from "./web";

const A4 = { width: 595, height: 842, rotacion: 0 };
const A4_APAISADA = { width: 842, height: 595, rotacion: 0 };
const hojas = (n: number, p = A4) => Array.from({ length: n }, () => p);

test("pppImpresion: 200 ppp en documentos chicos y menos a medida que crecen", () => {
  expect(pppImpresion(hojas(1))).toBe(200);
  expect(pppImpresion(hojas(60))).toBe(200);
  expect(pppImpresion(hojas(100))).toBe(150);
  expect(pppImpresion(hojas(250))).toBe(100);
  expect(pppImpresion(hojas(450))).toBe(72);
  // Si ni la menor entra, la menor igual.
  expect(pppImpresion(hojas(5000))).toBe(72);
  expect(pppImpresion([])).toBe(200);
  // Lo elegido siempre entra en el presupuesto (salvo el último recurso).
  const p = pppImpresion(hojas(100));
  expect(100 * Math.ceil((595 * p) / 72) * Math.ceil((842 * p) / 72)).toBeLessThanOrEqual(PRESUPUESTO_PIXELES);
});

test("orientacion de la hoja", () => {
  expect(orientacion(hojas(3))).toBe("portrait");
  expect(orientacion(hojas(2, A4_APAISADA))).toBe("landscape");
  expect(orientacion([A4, A4_APAISADA])).toBe("auto");
  expect(orientacion([])).toBe("auto");
});

test("errorAntesDeImprimir: Restringido si el autor no deja imprimir", () => {
  const info = { permite_imprimir: true } as DocInfo;
  expect(errorAntesDeImprimir(info)).toBeNull();
  expect(errorAntesDeImprimir({ ...info, permite_imprimir: false })).toBe("Restringido");
});

test("Turno: una impresión a la vez", () => {
  const t = new Turno();
  expect(t.tomar()).toBe(true);
  expect(t.tomar()).toBe(false);
  t.soltar();
  expect(t.tomar()).toBe(true);
});

test("esperarFinImpresion: print bloqueante que dispara afterprint", async () => {
  const v = new EventTarget();
  await esperarFinImpresion(v, () => v.dispatchEvent(new Event("afterprint")));
});

test("esperarFinImpresion: print que vuelve enseguida espera afterprint, no un foco temprano", async () => {
  vi.useFakeTimers();
  const v = new EventTarget();
  let listo = false;
  const p = esperarFinImpresion(v, () => {}, 1000).then(() => (listo = true));
  v.dispatchEvent(new Event("focus")); // dentro de la gracia: el diálogo puede estar abriéndose
  await vi.advanceTimersByTimeAsync(10);
  expect(listo).toBe(false);
  v.dispatchEvent(new Event("afterprint"));
  await p;
  expect(listo).toBe(true);
  vi.useRealTimers();
});

test("esperarFinImpresion: sin afterprint, termina cuando el usuario vuelve a la ventana", async () => {
  vi.useFakeTimers();
  const v = new EventTarget();
  let listo = false;
  const p = esperarFinImpresion(v, () => {}, 1000).then(() => (listo = true));
  await vi.advanceTimersByTimeAsync(1500);
  expect(listo).toBe(false);
  v.dispatchEvent(new Event("pointerdown"));
  await p;
  expect(listo).toBe(true);
  vi.useRealTimers();
});

test("esperarFinImpresion: si print falla, termina", async () => {
  await esperarFinImpresion(new EventTarget(), () => {
    throw new Error("sin impresora");
  });
});

test("enParalelo: respeta el límite, corre todas y corta en el primer error", async () => {
  let activas = 0;
  let maximo = 0;
  const hechas: number[] = [];
  const tarea = (i: number) => async () => {
    activas++;
    maximo = Math.max(maximo, activas);
    await new Promise((r) => setTimeout(r, 1));
    hechas.push(i);
    activas--;
  };
  await enParalelo(Array.from({ length: 10 }, (_, i) => tarea(i)), 3);
  expect(maximo).toBe(3);
  expect(hechas.sort((a, b) => a - b)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
  await expect(enParalelo([async () => { throw "Ilegible"; }, tarea(1)], 2)).rejects.toBe("Ilegible");
  // Después de un error no se empiezan más.
  let empezadas = 0;
  const contar = async () => { empezadas++; };
  await expect(enParalelo([async () => { throw "Ilegible"; }, contar, contar, contar], 1)).rejects.toBe("Ilegible");
  expect(empezadas).toBe(0);
  await enParalelo([]);
});
