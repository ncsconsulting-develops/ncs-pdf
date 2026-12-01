// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import * as api from "./api";
import { DialogoContrasena } from "./dialogos/DialogoContrasena";
import { t } from "./i18n";
import { BarraPestanas } from "./pestanas/BarraPestanas";
import { inicial, reducir, type Pestana } from "./pestanas/estado";
import { Miniaturas } from "./visor/Miniaturas";
import { Visor } from "./visor/Visor";
import { acercar, ajustarAncho, alejar } from "./visor/zoom";

let contador = 0;
const nuevaClave = () => `p${++contador}`;

export function App() {
  const [estado, despachar] = useReducer(reducir, inicial);
  const [lateral, setLateral] = useState(true);
  const [aviso, setAviso] = useState<string | null>(null);
  /** Contraseñas de las pestañas cifradas, solo en memoria (para imprimir). */
  const contrasenas = useRef(new Map<string, string>());
  const [salto, setSalto] = useState<{ pagina: number; seq: number } | null>(null);
  const anchoVisor = useRef(800);
  const estadoRef = useRef(estado);
  estadoRef.current = estado;

  const activa: Pestana | undefined = estado.pestanas.find((p) => p.clave === estado.activa);

  const cargarInfo = useCallback(async (clave: string, id: api.DocId) => {
    try {
      despachar({ tipo: "lista", clave, id, info: await api.infoDocumento(id) });
    } catch (e) {
      despachar({ tipo: "error", clave, error: api.comoError(e) });
    }
  }, []);

  const abrirRuta = useCallback(
    async (ruta: string) => {
      const ya = estadoRef.current.pestanas.find((p) => p.ruta === ruta && p.estado !== "error");
      if (ya) return despachar({ tipo: "activar", clave: ya.clave });
      const clave = nuevaClave();
      despachar({ tipo: "abrir", clave, ruta });
      try {
        const r = await api.abrirDocumento(ruta);
        if (r.locked) despachar({ tipo: "bloqueada", clave, id: r.id });
        else await cargarInfo(clave, r.id);
      } catch (e) {
        despachar({ tipo: "error", clave, error: api.comoError(e) });
      }
    },
    [cargarInfo],
  );

  const abrirDialogo = useCallback(async () => {
    const elegidos = await open({ multiple: true, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    for (const ruta of [elegidos ?? []].flat()) await abrirRuta(ruta);
  }, [abrirRuta]);

  const imprimirPestana = useCallback(async (p: Pestana) => {
    if (p.id == null || p.estado !== "lista") return;
    try {
      await api.imprimir(p.id, contrasenas.current.get(p.clave) ?? null);
    } catch (e) {
      setAviso(t("imprimir.error", { motivo: String(e) }));
    }
  }, []);

  const cerrar = useCallback((clave: string) => {
    contrasenas.current.delete(clave);
    const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
    if (p?.id != null) api.cerrarDocumento(p.id).catch(() => {});
    despachar({ tipo: "cerrar", clave });
  }, []);

  // Archivos desde el Finder (doble clic, «Abrir con…») y arrastrados a la ventana.
  useEffect(() => {
    const quitar: Array<() => void> = [];
    let vivo = true;
    listen<string[]>("abrir-archivos", () => {
      api.archivosPendientes().then((rutas) => rutas.forEach(abrirRuta));
    }).then((f) => (vivo ? quitar.push(f) : f()));
    getCurrentWebview()
      .onDragDropEvent((e) => {
        if (e.payload.type === "drop") e.payload.paths.filter((r) => /\.pdf$/i.test(r)).forEach(abrirRuta);
      })
      .then((f) => (vivo ? quitar.push(f) : f()));
    api.archivosPendientes().then((rutas) => rutas.forEach(abrirRuta));
    return () => {
      vivo = false;
      quitar.forEach((f) => f());
    };
  }, [abrirRuta]);

  const irA = useCallback((clave: string, pagina: number) => {
    despachar({ tipo: "irAPagina", clave, pagina });
    setSalto((s) => ({ pagina, seq: (s?.seq ?? 0) + 1 }));
  }, []);

  // Atajos de teclado.
  useEffect(() => {
    const alTeclear = (e: KeyboardEvent) => {
      if (!e.metaKey && !e.ctrlKey) return;
      const p = estadoRef.current.pestanas.find((x) => x.clave === estadoRef.current.activa);
      const k = e.key.toLowerCase();
      if (k === "o") {
        e.preventDefault();
        abrirDialogo();
      } else if (p && (k === "+" || k === "=")) {
        e.preventDefault();
        despachar({ tipo: "zoom", clave: p.clave, zoom: acercar(p.zoom) });
      } else if (p && k === "-") {
        e.preventDefault();
        despachar({ tipo: "zoom", clave: p.clave, zoom: alejar(p.zoom) });
      } else if (p?.info && k === "0") {
        e.preventDefault();
        despachar({ tipo: "zoom", clave: p.clave, zoom: ajustarAncho(anchoVisor.current, p.info.pages[p.pagina].width) });
      } else if (p && k === "w") {
        e.preventDefault();
        cerrar(p.clave);
      } else if (p && k === "p") {
        e.preventDefault();
        imprimirPestana(p);
      }
    };
    window.addEventListener("keydown", alTeclear);
    return () => window.removeEventListener("keydown", alTeclear);
  }, [abrirDialogo, cerrar, imprimirPestana]);

  return (
    <div className="app">
      <header className="barra">
        <button className="principal" onClick={abrirDialogo} title={t("barra.abrirAyuda")}>
          {t("barra.abrir")}
        </button>
        {activa?.info && (
          <>
            <button onClick={() => setLateral(!lateral)} aria-pressed={lateral} title={t("barra.miniaturas")} aria-label={t("barra.miniaturas")}>
              ▤
            </button>
            <div className="grupo-pagina">
              <label>
                <span className="solo-lector">{t("barra.pagina")}</span>
                <input
                  key={`${activa.clave}-${activa.pagina}`}
                  className="campo-pagina"
                  defaultValue={activa.pagina + 1}
                  inputMode="numeric"
                  onKeyDown={(e) => {
                    if (e.key === "Enter") irA(activa.clave, Number(e.currentTarget.value) - 1 || 0);
                  }}
                />
              </label>
              <span>{t("barra.de", { total: activa.info.page_count })}</span>
            </div>
            <div className="grupo-zoom">
              <button onClick={() => despachar({ tipo: "zoom", clave: activa.clave, zoom: alejar(activa.zoom) })} title={t("barra.alejar")} aria-label={t("barra.alejar")}>
                −
              </button>
              <span className="zoom-valor">{Math.round(activa.zoom * 100)} %</span>
              <button onClick={() => despachar({ tipo: "zoom", clave: activa.clave, zoom: acercar(activa.zoom) })} title={t("barra.acercar")} aria-label={t("barra.acercar")}>
                +
              </button>
              <button
                onClick={() => despachar({ tipo: "zoom", clave: activa.clave, zoom: ajustarAncho(anchoVisor.current, activa.info!.pages[activa.pagina].width) })}
                title={t("barra.ajustar")}
                aria-label={t("barra.ajustar")}
              >
                ↔
              </button>
            </div>
            <button onClick={() => imprimirPestana(activa)} title={t("barra.imprimir")}>
              {t("barra.imprimirCorto")}
            </button>
          </>
        )}
      </header>

      <BarraPestanas pestanas={estado.pestanas} activa={estado.activa} onActivar={(c) => despachar({ tipo: "activar", clave: c })} onCerrar={cerrar} />

      {aviso && (
        <div className="aviso" role="alert">
          <span>{aviso}</span>
          <button onClick={() => setAviso(null)} aria-label={t("contrasena.cancelar")}>
            ×
          </button>
        </div>
      )}

      <main className="cuerpo">
        {!activa && (
          <div className="vacio">
            <h1>{t("vacio.titulo")}</h1>
            <p>{t("vacio.texto")}</p>
            <button className="principal" onClick={abrirDialogo}>
              {t("barra.abrir")}
            </button>
            <p className="tenue">{t("vacio.privacidad")}</p>
          </div>
        )}
        {activa?.estado === "cargando" && (
          <div className="vacio" role="status">
            <span className="girando" aria-hidden="true" />
            <p>{t("cargando", { nombre: activa.titulo })}</p>
          </div>
        )}
        {activa?.estado === "error" && (
          <div className="vacio" role="alert">
            <h1>{t("errores.titulo", { nombre: activa.titulo })}</h1>
            <p>{t(`errores.${activa.error?.tipo ?? "Internal"}`)}</p>
            <button onClick={() => cerrar(activa.clave)}>{t("errores.cerrar")}</button>
          </div>
        )}
        {activa?.estado === "bloqueada" && activa.id != null && (
          <DialogoContrasena
            key={activa.clave}
            nombre={activa.titulo}
            onProbar={async (c) => {
              try {
                const ok = await api.desbloquear(activa.id!, c);
                if (ok) {
                  contrasenas.current.set(activa.clave, c);
                  await cargarInfo(activa.clave, activa.id!);
                }
                return ok;
              } catch (e) {
                despachar({ tipo: "error", clave: activa.clave, error: api.comoError(e) });
                return true;
              }
            }}
            onCancelar={() => cerrar(activa.clave)}
          />
        )}
        {activa?.estado === "lista" && activa.info && activa.id != null && (
          <>
            {lateral && <Miniaturas id={activa.id} paginas={activa.info.pages} actual={activa.pagina} onIr={(n) => irA(activa.clave, n)} />}
            <Visor
              key={activa.clave}
              id={activa.id}
              paginas={activa.info.pages}
              zoom={activa.zoom}
              salto={salto}
              onAncho={(a) => (anchoVisor.current = a)}
              onPaginaVisible={(n) => n !== activa.pagina && despachar({ tipo: "irAPagina", clave: activa.clave, pagina: n })}
            />
          </>
        )}
      </main>
    </div>
  );
}
