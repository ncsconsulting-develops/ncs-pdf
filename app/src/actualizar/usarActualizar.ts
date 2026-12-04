// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { getVersion } from "@tauri-apps/api/app";
import { check, type DownloadEvent, type Update } from "@tauri-apps/plugin-updater";
import { useCallback, useEffect, useRef, useState } from "react";
import { t } from "../i18n";
import { pedirReinicio } from "../reinicio";
import { CLAVE_ACTUALIZAR, leerPrefActualizar, tocaBuscar, type PrefActualizar } from "./estado";

/** Lo que necesita una búsqueda (inyectado para probarla sin la app). */
export interface DepsBuscar<U> {
  /** Pregunta al servidor de actualizaciones (`check()` del plugin); `null` = no hay versión nueva. */
  check: () => Promise<U | null>;
  pref: () => PrefActualizar;
  guardarPref: (p: PrefActualizar) => void;
  ahora: () => number;
  versionActual: () => Promise<string>;
  /** Hay versión nueva: se ofrece instalarla. */
  ofrecer: (u: U) => void;
  /** Resultado de una búsqueda a mano (al día o error). */
  informar: (texto: string) => void;
  /** Se pidió buscar a mano mientras esta búsqueda (automática) estaba en curso: se informa como una manual. */
  aMano?: () => boolean;
}

const motivo = (e: unknown) => (e instanceof Error ? e.message : String(e));

/**
 * Busca una versión nueva. La automática solo si toca (encendida y cada 24 h como mucho) y calla los errores; la
 * manual siempre busca e informa el resultado. En los dos casos se anota la hora, aunque falle, para no reintentar en
 * bucle.
 */
export async function buscarActualizacion<U>(modo: "automatica" | "manual", d: DepsBuscar<U>): Promise<void> {
  const ahora = d.ahora();
  if (modo === "automatica" && !tocaBuscar(d.pref(), ahora)) return;
  let nueva: U | null;
  const informa = () => modo === "manual" || d.aMano?.() === true;
  try {
    nueva = await d.check();
  } catch (e) {
    d.guardarPref({ ...d.pref(), ultima: ahora });
    if (informa()) d.informar(t("actualizar.error", { motivo: motivo(e) }));
    return;
  }
  d.guardarPref({ ...d.pref(), ultima: ahora });
  if (nueva) d.ofrecer(nueva);
  else if (informa()) d.informar(t("actualizar.alDia", { version: await d.versionActual().catch(() => "?") }));
}

/**
 * Qué hacer cuando el usuario pide buscar a mano: si ya hay una búsqueda en curso no se repite, pero tampoco se calla
 * (se muestra «Buscando actualizaciones…» y se informa cuando termine).
 */
export function alBuscarAMano(e: { instalada: boolean; ofrecida: boolean; buscando: boolean }):
  | "alSalir"
  | "verOfrecida"
  | "esperar"
  | "buscar" {
  if (e.instalada) return "alSalir";
  if (e.ofrecida) return "verOfrecida";
  return e.buscando ? "esperar" : "buscar";
}

/**
 * Baja e instala la actualización (verifica la firma con la clave del proyecto; si no coincide, falla y no instala) y
 * pide reiniciar. Si el usuario no reinicia, la versión nueva queda instalada y se usa al volver a abrir NCS PDF.
 */
export async function instalarActualizacion(
  u: Pick<Update, "downloadAndInstall">,
  avance: (bajado: number, total?: number) => void,
): Promise<"reiniciando" | "alSalir"> {
  let bajado = 0;
  let total: number | undefined;
  await u.downloadAndInstall((e: DownloadEvent) => {
    if (e.event === "Started") total = e.data.contentLength;
    else if (e.event === "Progress") bajado += e.data.chunkLength;
    else if (total !== undefined) bajado = total;
    avance(bajado, total);
  });
  try {
    return (await pedirReinicio("actualizacion")) ? "reiniciando" : "alSalir";
  } catch {
    // Ya está instalada: si no se pudo reiniciar, se usa al volver a abrir.
    return "alSalir";
  }
}

/** Lo que muestra `DialogoActualizacion`. */
export type VistaActualizacion =
  | {
      tipo: "nueva";
      version: string;
      fecha?: string;
      notas?: string;
      fase: "ofrecida" | "bajando" | "error";
      bajado: number;
      total?: number;
      error?: string;
    }
  | { tipo: "mensaje"; texto: string }
  | { tipo: "buscando" };

const UNA_HORA = 3600_000;

/** Actualizaciones en la app: búsqueda automática (al abrir y cada hora se fija si pasaron 24 h), manual e instalar. */
export function usarActualizar() {
  const [pref, setPref] = useState<PrefActualizar>(() => leerPrefActualizar(localStorage.getItem(CLAVE_ACTUALIZAR)));
  const prefRef = useRef(pref);
  const guardarPref = useCallback((p: PrefActualizar) => {
    prefRef.current = p;
    localStorage.setItem(CLAVE_ACTUALIZAR, JSON.stringify(p));
    setPref(p);
  }, []);
  const [vista, setVista] = useState<VistaActualizacion | null>(null);
  const ofrecida = useRef<Update | null>(null);
  /** Hay una búsqueda en curso (automática o manual). */
  const buscando = useRef(false);
  /** Se pidió buscar a mano durante una búsqueda automática: su resultado se informa. */
  const pedidaAMano = useRef(false);
  /** Ya se instaló una versión nueva en esta sesión (se usa al volver a abrir). */
  const instalada = useRef(false);

  const buscar = useCallback(
    async (modo: "automatica" | "manual") => {
      if (modo === "manual") {
        const accion = alBuscarAMano({
          instalada: instalada.current,
          ofrecida: ofrecida.current !== null,
          buscando: buscando.current,
        });
        if (accion === "alSalir") {
          setVista({ tipo: "mensaje", texto: t("actualizar.alSalir") });
          return;
        }
        // Con una versión ofrecida, su diálogo ya está a la vista hasta que el usuario responda.
        if (accion === "verOfrecida") return;
        setVista({ tipo: "buscando" });
        if (accion === "esperar") {
          pedidaAMano.current = true;
          return;
        }
      } else if (buscando.current || instalada.current || ofrecida.current) {
        return;
      }
      buscando.current = true;
      pedidaAMano.current = modo === "manual";
      try {
        await buscarActualizacion(modo, {
          check: () => check({ timeout: 30_000 }),
          pref: () => prefRef.current,
          guardarPref,
          ahora: () => Date.now(),
          versionActual: getVersion,
          ofrecer: (u) => {
            ofrecida.current?.close().catch(() => {});
            ofrecida.current = u;
            setVista({ tipo: "nueva", version: u.version, fecha: u.date, notas: u.body, fase: "ofrecida", bajado: 0 });
          },
          informar: (texto) => setVista({ tipo: "mensaje", texto }),
          aMano: () => pedidaAMano.current,
        });
      } finally {
        buscando.current = false;
        pedidaAMano.current = false;
        // Si nadie la esperaba, una búsqueda automática termina sin mostrar nada: se quita un «buscando» que quedara.
        setVista((v) => (v?.tipo === "buscando" ? null : v));
      }
    },
    [guardarPref],
  );

  useEffect(() => {
    buscar("automatica");
    const id = setInterval(() => buscar("automatica"), UNA_HORA);
    return () => clearInterval(id);
  }, [buscar]);

  const masTarde = useCallback(() => {
    ofrecida.current?.close().catch(() => {});
    ofrecida.current = null;
    setVista(null);
  }, []);

  const instalar = useCallback(async () => {
    const u = ofrecida.current;
    if (!u) return;
    setVista((v) => (v?.tipo === "nueva" ? { ...v, fase: "bajando", bajado: 0, total: undefined, error: undefined } : v));
    try {
      const r = await instalarActualizacion(u, (bajado, total) =>
        setVista((v) => (v?.tipo === "nueva" ? { ...v, bajado, total } : v)),
      );
      instalada.current = true;
      ofrecida.current = null;
      setVista(r === "alSalir" ? { tipo: "mensaje", texto: t("actualizar.alSalir") } : null);
    } catch (e) {
      const error = t("actualizar.errorInstalar", { motivo: motivo(e) });
      setVista((v) => (v?.tipo === "nueva" ? { ...v, fase: "error", error } : v));
    }
  }, []);

  const setAutomatica = useCallback((automatica: boolean) => guardarPref({ ...prefRef.current, automatica }), [guardarPref]);

  return {
    vista,
    buscando: vista?.tipo === "buscando",
    automatica: pref.automatica,
    setAutomatica,
    buscarAMano: () => buscar("manual"),
    instalar,
    masTarde,
    cerrarMensaje: () => setVista((v) => (v?.tipo === "mensaje" || v?.tipo === "buscando" ? null : v)),
  };
}
