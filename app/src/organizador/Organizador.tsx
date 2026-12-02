// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef, useState } from "react";
import { urlPagina, type DocId, type DocInfo } from "../api";
import { t } from "../i18n";
import { escalaReal } from "../visor/zoom";
import { CAJA, CELDA_ALTO, CELDA_ANCHO, columnas, encajar, indiceInsercion } from "./geometria";
import { borrar, mover, rotar, seleccionar, seleccionarTodo, type Organizar } from "./receta";

export interface Fuente {
  info: DocInfo;
  titulo: string;
  cifrado: boolean;
}

interface Props {
  organizar: Organizar;
  fuentes: Record<DocId, Fuente>;
  /** Documento de la pestaña: sus páginas no muestran el nombre del archivo. */
  principal: DocId | null;
  onCambiar: (o: Organizar) => void;
}

const UMBRAL_ARRASTRE = 5;

export function Organizador({ organizar: o, fuentes, principal, onCambiar }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [vista, setVista] = useState({ top: 0, alto: 600, ancho: 800 });
  const [foco, setFoco] = useState(0);
  const [insercion, setInsercion] = useState<number | null>(null);
  const arrastre = useRef<{ x: number; y: number; activo: boolean; indice: number } | null>(null);
  const n = o.paginas.length;
  const cols = columnas(vista.ancho);
  const filas = Math.ceil(n / cols);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const medir = () => setVista({ top: el.scrollTop, alto: el.clientHeight, ancho: el.clientWidth });
    medir();
    const ro = new ResizeObserver(medir);
    ro.observe(el);
    el.focus();
    return () => ro.disconnect();
  }, []);

  useEffect(() => {
    if (foco > n - 1) setFoco(Math.max(0, n - 1));
  }, [n, foco]);

  // Mantener a la vista la celda con foco.
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const y = 8 + Math.floor(foco / cols) * CELDA_ALTO;
    if (y < el.scrollTop) el.scrollTop = y - 8;
    else if (y + CELDA_ALTO > el.scrollTop + el.clientHeight) el.scrollTop = y + CELDA_ALTO - el.clientHeight + 8;
  }, [foco, cols]);

  const primeraFila = Math.max(0, Math.floor(vista.top / CELDA_ALTO) - 1);
  const ultimaFila = Math.min(filas - 1, Math.ceil((vista.top + vista.alto) / CELDA_ALTO) + 1);
  const dpr = window.devicePixelRatio || 1;

  const punto = (e: React.PointerEvent) => {
    const r = ref.current!.getBoundingClientRect();
    return { x: e.clientX - r.left + ref.current!.scrollLeft, y: e.clientY - r.top + ref.current!.scrollTop };
  };

  const alBajar = (e: React.PointerEvent, i: number) => {
    if (e.button !== 0) return;
    ref.current?.focus();
    setFoco(i);
    // Arrastrar una página no seleccionada la selecciona sola primero.
    if (!o.seleccion.includes(i) && !e.metaKey && !e.ctrlKey && !e.shiftKey) onCambiar(seleccionar(o, i, "solo"));
    arrastre.current = { x: e.clientX, y: e.clientY, activo: false, indice: i };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  };

  const alMover = (e: React.PointerEvent) => {
    const a = arrastre.current;
    if (!a) return;
    if (!a.activo && Math.hypot(e.clientX - a.x, e.clientY - a.y) < UMBRAL_ARRASTRE) return;
    a.activo = true;
    const el = ref.current!;
    const r = el.getBoundingClientRect();
    if (e.clientY < r.top + 40) el.scrollTop -= 20;
    else if (e.clientY > r.bottom - 40) el.scrollTop += 20;
    const p = punto(e);
    setInsercion(indiceInsercion(p.x, p.y, cols, n));
  };

  const alSoltar = (e: React.PointerEvent, i: number) => {
    const a = arrastre.current;
    arrastre.current = null;
    if (!a) return;
    if (a.activo) {
      const destino = insercion;
      setInsercion(null);
      if (destino !== null) onCambiar(mover(o, destino));
      return;
    }
    if (e.shiftKey) onCambiar(seleccionar(o, i, "rango"));
    else if (e.metaKey || e.ctrlKey) onCambiar(seleccionar(o, i, "alternar"));
    else onCambiar(seleccionar(o, i, "solo"));
  };

  const alTeclear = (e: React.KeyboardEvent) => {
    if (n === 0) return;
    const ir = (j: number) => {
      const k = Math.max(0, Math.min(n - 1, j));
      setFoco(k);
      if (e.shiftKey) onCambiar(seleccionar(o, k, "rango"));
    };
    const min = Math.min(...o.seleccion);
    const max = Math.max(...o.seleccion);
    const hay = o.seleccion.length > 0;
    let hecho = true;
    if (e.altKey && e.key === "ArrowLeft") hay && min > 0 && onCambiar(mover(o, min - 1));
    else if (e.altKey && e.key === "ArrowRight") hay && max < n - 1 && onCambiar(mover(o, max + 2));
    else if (e.key === "ArrowLeft") ir(foco - 1);
    else if (e.key === "ArrowRight") ir(foco + 1);
    else if (e.key === "ArrowUp") ir(foco - cols);
    else if (e.key === "ArrowDown") ir(foco + cols);
    else if (e.key === "Home") ir(0);
    else if (e.key === "End") ir(n - 1);
    else if (e.key === " ") onCambiar(seleccionar(o, foco, e.metaKey || e.ctrlKey ? "alternar" : "solo"));
    else if (e.key === "Backspace" || e.key === "Delete") onCambiar(borrar(o));
    else if (e.key.toLowerCase() === "r" && !e.metaKey && !e.ctrlKey) onCambiar(rotar(o, e.shiftKey ? -90 : 90));
    else if (e.key.toLowerCase() === "a" && (e.metaKey || e.ctrlKey)) onCambiar(seleccionarTodo(o));
    else hecho = false;
    if (hecho) e.preventDefault();
  };

  const celdas = [];
  for (let fila = primeraFila; fila <= ultimaFila; fila++) {
    for (let col = 0; col < cols; col++) {
      const i = fila * cols + col;
      if (i >= n) break;
      const ref_ = o.paginas[i];
      const fuente = fuentes[ref_.doc];
      const tam = fuente?.info.pages[ref_.page];
      const caja = tam ? encajar(tam.width, tam.height, ref_.rotacion) : null;
      const seleccionada = o.seleccion.includes(i);
      celdas.push(
        <div
          key={`${i}-${ref_.doc}-${ref_.page}`}
          id={`org-${i}`}
          role="option"
          aria-selected={seleccionada}
          aria-label={t("organizar.celda", { n: i + 1, pagina: ref_.page + 1, archivo: fuente?.titulo ?? "" })}
          className={"org-celda" + (seleccionada ? " org-seleccionada" : "") + (i === foco ? " org-foco" : "")}
          style={{ left: 8 + col * CELDA_ANCHO, top: 8 + fila * CELDA_ALTO, width: CELDA_ANCHO, height: CELDA_ALTO }}
          onPointerDown={(e) => alBajar(e, i)}
          onPointerMove={alMover}
          onPointerUp={(e) => alSoltar(e, i)}
          onPointerCancel={() => {
            arrastre.current = null;
            setInsercion(null);
          }}
        >
          <div className="org-caja" style={{ width: CAJA, height: CAJA }}>
            {caja && (
              <img
                src={urlPagina(ref_.doc, ref_.page, escalaReal(caja.escala, dpr))}
                width={caja.ancho}
                height={caja.alto}
                alt=""
                draggable={false}
                style={{ transform: `translate(-50%, -50%) rotate(${ref_.rotacion}deg)` }}
              />
            )}
          </div>
          <span className="org-numero">{i + 1}</span>
          {ref_.doc !== principal && fuente && <span className="org-origen" title={fuente.titulo}>{fuente.titulo}</span>}
        </div>,
      );
    }
  }

  const lineaInsercion =
    insercion === null ? null : (
      <div
        className="org-insercion"
        style={{
          left: 8 + (insercion % cols === 0 && insercion > 0 && insercion === n ? cols : insercion % cols) * CELDA_ANCHO - 2,
          top: 8 + Math.floor((insercion === n && n % cols === 0 && n > 0 ? n - 1 : insercion) / cols) * CELDA_ALTO,
          height: CELDA_ALTO,
        }}
      />
    );

  return (
    <div
      ref={ref}
      className="organizador"
      tabIndex={0}
      role="listbox"
      aria-multiselectable="true"
      aria-label={t("organizar.cuadricula")}
      aria-activedescendant={n ? `org-${foco}` : undefined}
      onKeyDown={alTeclear}
      onScroll={(e) => setVista((v) => ({ ...v, top: e.currentTarget.scrollTop }))}
    >
      {n === 0 ? (
        <p className="vacio">{t("organizar.sinPaginas")}</p>
      ) : (
        <div style={{ position: "relative", height: 16 + filas * CELDA_ALTO }}>
          {celdas}
          {lineaInsercion}
        </div>
      )}
    </div>
  );
}
