// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { afterEach, expect, test, vi } from "vitest";
import es from "../locales/es.json";
import en from "../locales/en.json";
import { aplanar, t } from "../i18n";
import { inicial, reducir } from "../pestanas/estado";
import { hayCambiosSinGuardar, registrarReinicio } from "../reinicio";
import type { PrefActualizar } from "./estado";
import { alBuscarAMano, buscarActualizacion, instalarActualizacion, type DepsBuscar } from "./usarActualizar";

const H = 3600_000;
const AHORA = Date.UTC(2026, 11, 4, 12);

function deps(check: () => Promise<{ version: string } | null>, pref: PrefActualizar = { automatica: true, ultima: 0 }) {
  const d = {
    check: vi.fn(check),
    pref: () => pref,
    guardarPref: vi.fn((_: PrefActualizar) => {}),
    ahora: () => AHORA,
    versionActual: async () => "0.1.0",
    ofrecer: vi.fn((_: { version: string }) => {}),
    informar: vi.fn((_: string) => {}),
  } satisfies DepsBuscar<{ version: string }>;
  return d;
}

test("automatica_silenciosa: un error no se muestra y se anota la búsqueda igual", async () => {
  const d = deps(async () => Promise.reject(new Error("sin red")));
  await buscarActualizacion("automatica", d);
  expect(d.check).toHaveBeenCalledOnce();
  expect(d.informar).not.toHaveBeenCalled();
  expect(d.ofrecer).not.toHaveBeenCalled();
  expect(d.guardarPref).toHaveBeenCalledWith({ automatica: true, ultima: AHORA });
});

test("automática: sin novedades no muestra nada", async () => {
  const d = deps(async () => null);
  await buscarActualizacion("automatica", d);
  expect(d.informar).not.toHaveBeenCalled();
  expect(d.guardarPref).toHaveBeenCalledWith({ automatica: true, ultima: AHORA });
});

test("automática: con versión nueva la ofrece", async () => {
  const d = deps(async () => ({ version: "0.2.0" }));
  await buscarActualizacion("automatica", d);
  expect(d.ofrecer).toHaveBeenCalledWith({ version: "0.2.0" });
});

test("automática: no busca si no pasaron 24 h o si está apagada", async () => {
  for (const pref of [{ automatica: true, ultima: AHORA - 2 * H }, { automatica: false, ultima: 0 }]) {
    const d = deps(async () => ({ version: "0.2.0" }), pref);
    await buscarActualizacion("automatica", d);
    expect(d.check).not.toHaveBeenCalled();
    expect(d.guardarPref).not.toHaveBeenCalled();
  }
});

test("manual_informa_error: muestra el error traducido con el motivo", async () => {
  const d = deps(async () => Promise.reject("network unreachable"), { automatica: false, ultima: AHORA - H });
  await buscarActualizacion("manual", d);
  expect(d.check).toHaveBeenCalledOnce();
  expect(d.informar).toHaveBeenCalledWith(t("actualizar.error", { motivo: "network unreachable" }));
  expect(d.informar.mock.calls[0][0]).toContain("network unreachable");
  expect(d.informar.mock.calls[0][0]).not.toMatch(/^actualizar\./);
});

test("manual: sin novedades informa que está al día con la versión", async () => {
  const d = deps(async () => null, { automatica: false, ultima: 0 });
  await buscarActualizacion("manual", d);
  expect(d.informar).toHaveBeenCalledWith(t("actualizar.alDia", { version: "0.1.0" }));
});

test("manual: con versión nueva la ofrece (aunque la automática esté apagada)", async () => {
  const d = deps(async () => ({ version: "0.2.0" }), { automatica: false, ultima: 0 });
  await buscarActualizacion("manual", d);
  expect(d.ofrecer).toHaveBeenCalledWith({ version: "0.2.0" });
  expect(d.guardarPref).toHaveBeenCalledWith({ automatica: false, ultima: AHORA });
});

test("buscar a mano mientras ya se busca: espera esa búsqueda (no la repite ni calla)", () => {
  const nada = { instalada: false, ofrecida: false, buscando: false };
  expect(alBuscarAMano(nada)).toBe("buscar");
  expect(alBuscarAMano({ ...nada, buscando: true })).toBe("esperar");
  expect(alBuscarAMano({ ...nada, ofrecida: true })).toBe("verOfrecida");
  expect(alBuscarAMano({ instalada: true, ofrecida: false, buscando: true })).toBe("alSalir");
});

test("una búsqueda automática en curso informa si mientras tanto se pidió a mano", async () => {
  const conError = deps(async () => Promise.reject(new Error("sin red")));
  await buscarActualizacion("automatica", { ...conError, aMano: () => true });
  expect(conError.informar).toHaveBeenCalledWith(t("actualizar.error", { motivo: "sin red" }));

  const alDia = deps(async () => null);
  await buscarActualizacion("automatica", { ...alDia, aMano: () => true });
  expect(alDia.informar).toHaveBeenCalledWith(t("actualizar.alDia", { version: "0.1.0" }));

  const sinPedir = deps(async () => null);
  await buscarActualizacion("automatica", { ...sinPedir, aMano: () => false });
  expect(sinPedir.informar).not.toHaveBeenCalled();
});

test("texto de «buscando» en es y en", () => {
  expect(aplanar(es)["actualizar.buscando"]).toBe("Buscando actualizaciones…");
  expect(aplanar(en)["actualizar.buscando"]).toBe("Checking for updates…");
});

test("textos del actualizador en es y en", () => {
  const pes = aplanar(es);
  const pen = aplanar(en);
  expect(pes["actualizar.error"]).toBe("No se pudo buscar actualizaciones: {motivo}");
  expect(pes["actualizar.alDia"]).toBe("NCS PDF está al día (versión {version})");
  expect(pes["actualizar.instalar"]).toBe("Instalar y reiniciar");
  expect(pes["actualizar.masTarde"]).toBe("Más tarde");
  expect(pes["menu.buscarActualizaciones"]).toBe("Buscar actualizaciones…");
  expect(pes["acerca.buscar"]).toBe("Buscar actualizaciones");
  expect(pes["acerca.automatica"]).toBe("Buscar actualizaciones al abrir");
  for (const k of Object.keys(pes).filter((k) => k.startsWith("actualizar.") || k === "acerca.buscar" || k === "acerca.automatica"))
    expect(pen[k], k).toBeTruthy();
});

// ——— Reiniciar después de instalar: no se pierde trabajo ———

let quitar: (() => void) | null = null;
afterEach(() => quitar?.());

test("reiniciar_pide_confirmacion: hayCambiosSinGuardar decide (como «Salir»)", () => {
  expect(hayCambiosSinGuardar(inicial.pestanas)).toBe(false);
  const abierta = reducir(inicial, { tipo: "abrir", clave: "a", ruta: "/x.pdf" });
  expect(hayCambiosSinGuardar(abierta.pestanas)).toBe(false);
  const conFirma = abierta.pestanas.map((p) => ({ ...p, firmar: { colocadas: [{}] } }));
  expect(hayCambiosSinGuardar(conFirma as never)).toBe(true);
});

test("reiniciar_pide_confirmacion: instalar con cambios y rechazar no reinicia; se aplica al salir", async () => {
  const relaunch = vi.fn(async () => {});
  const confirmar = vi.fn(async () => false);
  quitar = registrarReinicio({ hayCambios: () => true, confirmar, reiniciar: relaunch });
  const eventos: Array<[number, number | undefined]> = [];
  const u = {
    downloadAndInstall: vi.fn(async (cb?: (e: { event: string; data?: { contentLength?: number; chunkLength?: number } }) => void) => {
      cb?.({ event: "Started", data: { contentLength: 100 } });
      cb?.({ event: "Progress", data: { chunkLength: 40 } });
      cb?.({ event: "Progress", data: { chunkLength: 60 } });
      cb?.({ event: "Finished" });
    }),
  };
  const r = await instalarActualizacion(u as never, (bajado, total) => eventos.push([bajado, total]));
  expect(u.downloadAndInstall).toHaveBeenCalledOnce();
  expect(eventos.at(-1)).toEqual([100, 100]);
  expect(confirmar).toHaveBeenCalledOnce();
  expect(relaunch).not.toHaveBeenCalled();
  expect(r).toBe("alSalir");
});

test("instalar sin cambios reinicia sin preguntar", async () => {
  const relaunch = vi.fn(async () => {});
  const confirmar = vi.fn(async () => true);
  quitar = registrarReinicio({ hayCambios: () => false, confirmar, reiniciar: relaunch });
  const r = await instalarActualizacion({ downloadAndInstall: async () => {} } as never, () => {});
  expect(confirmar).not.toHaveBeenCalled();
  expect(relaunch).toHaveBeenCalledOnce();
  expect(r).toBe("reiniciando");
});

test("si la descarga falla no se reinicia y el error sube", async () => {
  const relaunch = vi.fn(async () => {});
  quitar = registrarReinicio({ hayCambios: () => false, confirmar: async () => true, reiniciar: relaunch });
  await expect(instalarActualizacion({ downloadAndInstall: async () => Promise.reject("firma inválida") } as never, () => {})).rejects.toBe("firma inválida");
  expect(relaunch).not.toHaveBeenCalled();
});
