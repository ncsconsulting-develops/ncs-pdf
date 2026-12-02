// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef, useState } from "react";
import { urlPagina, type DocId, type DocInfo } from "../api";
import { t } from "../i18n";
import { escalaReal } from "../visor/zoom";
import { CAJA, CELDA_ALTO, CELDA_ANCHO, columnas, encajar, insercionEn } from "./geometria";
import { borrar, mover, moverArrastrando, rotar, seleccionar, seleccionarTodo, type Organizar } from "./receta";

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
  const [insercion, setInsercion] = useState<{ indice: number; fila: number; borde: number } | null>(null);
  /** Arrastre en curso. La captura del puntero va en el contenedor: las celdas se desmontan al desplazarse. */
  const arrastre = useRef<{
    x: number;
    y: number;
    ultimoX: number;
    ultimoY: number;
    activo: boolean;
    indice: number;
    id: number;
    /** Dónde cae (se guarda acá y no solo en el estado: el soltar puede llegar antes del próximo render). */
    destino: { indice: number; fila: number; borde: number } | null;
  } | null>(null);
  const autoDesplazar = useRef<number | null>(null);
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


  const pararAutoDesplazar = () => {
    if (autoDesplazar.current !== null) window.clearInterval(autoDesplazar.current);
    autoDesplazar.current = null;
  };
  useEffect(() => pararAutoDesplazar, []);

  const alBajar = (e: React.PointerEvent, i: number) => {
    if (e.button !== 0) return;
    ref.current?.focus();
    setFoco(i);
    // Arrastrar una página no seleccionada (sin ⌘ ni ⇧) la selecciona sola primero.
    if (!o.seleccion.includes(i) && !e.metaKey && !e.ctrlKey && !e.shiftKey) onCambiar(seleccionar(o, i, "solo"));
    arrastre.current = { x: e.clientX, y: e.clientY, ultimoX: e.clientX, ultimoY: e.clientY, activo: false, indice: i, id: e.pointerId, destino: null };
    ref.current?.setPointerCapture(e.pointerId);
  };

  /** Recalcula dónde cae el arrastre para el último punto del puntero (también al desplazarse solo). */
  const recalcular = () => {
    const a = arrastre.current;
    const el = ref.current;
    if (!a || !el) return;
    const r = el.getBoundingClientRect();
    a.destino = insercionEn(a.ultimoX - r.left + el.scrollLeft, a.ultimoY - r.top + el.scrollTop, cols, n);
    setInsercion(a.destino);
  };

  const alMover = (e: React.PointerEvent) => {
    const a = arrastre.current;
    if (!a || e.pointerId !== a.id) return;
    a.ultimoX = e.clientX;
    a.ultimoY = e.clientY;
    if (!a.activo && Math.hypot(e.clientX - a.x, e.clientY - a.y) < UMBRAL_ARRASTRE) return;
    a.activo = true;
    recalcular();
    // Cerca del borde, desplazar aunque el puntero no se mueva.
    if (autoDesplazar.current === null) {
      autoDesplazar.current = window.setInterval(() => {
        const el = ref.current;
        const ar = arrastre.current;
        if (!el || !ar) return pararAutoDesplazar();
        const r = el.getBoundingClientRect();
        const antes = el.scrollTop;
        if (ar.ultimoY < r.top + 40) el.scrollTop -= 16;
        else if (ar.ultimoY > r.bottom - 40) el.scrollTop += 16;
        if (el.scrollTop !== antes) recalcular();
      }, 30);
    }
  };

  const terminar = () => {
    arrastre.current = null;
    pararAutoDesplazar();
    setInsercion(null);
  };

  const alSoltar = (e: React.PointerEvent) => {
    const a = arrastre.current;
    if (!a || e.pointerId !== a.id) return;
    const destino = a.destino;
    terminar();
    if (a.activo) {
      if (destino !== null) {
        const r = moverArrastrando(o, a.indice, destino.indice);
        onCambiar(r);
        if (r.seleccion.length) setFoco(r.seleccion[0]);
      }
      return;
    }
    if (e.shiftKey) onCambiar(seleccionar(o, a.indice, "rango"));
    else if (e.metaKey || e.ctrlKey) onCambiar(seleccionar(o, a.indice, "alternar"));
    else onCambiar(seleccionar(o, a.indice, "solo"));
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
    const moverYSeguir = (destino: number) => {
      const r = mover(o, destino);
      onCambiar(r);
      if (r.seleccion.length) setFoco(r.seleccion[0]);
    };
    if (e.altKey && e.key === "ArrowLeft") hay && min > 0 && moverYSeguir(min - 1);
    else if (e.altKey && e.key === "ArrowRight") hay && max < n - 1 && moverYSeguir(max + 2);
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
        style={{ left: 8 + insercion.borde * CELDA_ANCHO - 2, top: 8 + insercion.fila * CELDA_ALTO, height: CELDA_ALTO }}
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
      onPointerMove={alMover}
      onPointerUp={alSoltar}
      onPointerCancel={terminar}
      onLostPointerCapture={(e) => arrastre.current?.id === e.pointerId && terminar()}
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
