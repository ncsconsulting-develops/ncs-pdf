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
  try {
    nueva = await d.check();
  } catch (e) {
    d.guardarPref({ ...d.pref(), ultima: ahora });
    if (modo === "manual") d.informar(t("actualizar.error", { motivo: motivo(e) }));
    return;
  }
  d.guardarPref({ ...d.pref(), ultima: ahora });
  if (nueva) d.ofrecer(nueva);
  else if (modo === "manual") d.informar(t("actualizar.alDia", { version: await d.versionActual().catch(() => "?") }));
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
  | { tipo: "mensaje"; texto: string };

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
  const ocupado = useRef(false);
  /** Ya se instaló una versión nueva en esta sesión (se usa al volver a abrir). */
  const instalada = useRef(false);

  const buscar = useCallback(
    async (modo: "automatica" | "manual") => {
      if (ocupado.current) return;
      if (instalada.current) {
        if (modo === "manual") setVista({ tipo: "mensaje", texto: t("actualizar.alSalir") });
        return;
      }
      ocupado.current = true;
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
        });
      } finally {
        // Con una versión ofrecida no se vuelve a buscar hasta que el usuario responda.
        ocupado.current = ofrecida.current !== null;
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
    ocupado.current = false;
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
      ocupado.current = false;
      setVista(r === "alSalir" ? { tipo: "mensaje", texto: t("actualizar.alSalir") } : null);
    } catch (e) {
      const error = t("actualizar.errorInstalar", { motivo: motivo(e) });
      setVista((v) => (v?.tipo === "nueva" ? { ...v, fase: "error", error } : v));
    }
  }, []);

  const setAutomatica = useCallback((automatica: boolean) => guardarPref({ ...prefRef.current, automatica }), [guardarPref]);

  return {
    vista,
    automatica: pref.automatica,
    setAutomatica,
    buscarAMano: () => buscar("manual"),
    instalar,
    masTarde,
    cerrarMensaje: () => setVista((v) => (v?.tipo === "mensaje" ? null : v)),
  };
}
