// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useLayoutEffect, useRef, type CSSProperties } from "react";
import type { EstiloTexto } from "../api";
import { t } from "../i18n";
import { HOLGURA_CORTE, interlineadoDe, type Elemento } from "./estado";
import { aCss, familiaCss, primeraBase, topCss, type Metricas } from "./texto";

// Vista previa de un cuadro de texto o de un párrafo editado, y el área donde se escribe. Usa letras del sistema:
// es aproximada (el motor corta las líneas con las métricas reales al guardar).

const medidas = new Map<string, Metricas>();

/** Ascenso y descenso de la letra CSS (se miden una vez con un lienzo). */
function metricas(fuente: string): Metricas {
  const ya = medidas.get(fuente);
  if (ya) return ya;
  let m: Metricas = { asc: 0.8, desc: 0.2 };
  try {
    const ctx = document.createElement("canvas").getContext("2d");
    if (ctx) {
      ctx.font = `100px ${fuente}`;
      const r = ctx.measureText("Hg");
      if (r.fontBoundingBoxAscent > 0) m = { asc: r.fontBoundingBoxAscent / 100, desc: r.fontBoundingBoxDescent / 100 };
    }
  } catch {
    // Sin lienzo (pruebas): los valores típicos.
  }
  medidas.set(fuente, m);
  return m;
}

type Escribible = Extract<Elemento, { tipo: "texto" | "bloque" }>;

/** Posición y letra (en píxeles de pantalla) del texto de un elemento. */
function ubicacion(e: Escribible, zoom: number): { caja: CSSProperties; letra: CSSProperties } {
  const es: EstiloTexto = e.estilo;
  const L = interlineadoDe(es);
  const familia = e.tipo === "bloque" ? familiaCss(es.familia, { fuente: e.bloque.fuente, familia: e.bloque.familia, disponibles: e.bloque.disponibles }) : familiaCss(es.familia);
  const m = metricas(familia);
  const base = e.tipo === "bloque" ? (e.bloque.lineas[0]?.base ?? e.bloque.rect.y1) : primeraBase(e.y, es.tamano);
  const x = e.tipo === "bloque" ? e.bloque.rect.x0 : e.x;
  const ancho = e.tipo === "bloque" ? e.bloque.rect.x1 - e.bloque.rect.x0 + HOLGURA_CORTE : e.ancho;
  return {
    caja: { left: x * zoom, top: topCss(base, es.tamano, L, m) * zoom, width: ancho * zoom },
    letra: {
      fontFamily: familia,
      fontSize: es.tamano * zoom,
      lineHeight: `${L * zoom}px`,
      fontWeight: es.negrita ? 700 : 400,
      fontStyle: es.cursiva ? "italic" : "normal",
      color: aCss(es.color),
      textAlign: es.alineacion === "centro" ? "center" : es.alineacion === "derecha" ? "right" : es.alineacion === "justificada" ? "justify" : "left",
    },
  };
}

interface Props {
  e: Escribible;
  zoom: number;
  seleccionado: boolean;
  editando: boolean;
  /** Puede moverse y cambiar de ancho (un cuadro nuevo; un párrafo no). */
  interactivo: boolean;
  onTexto: (texto: string) => void;
  onTerminar: () => void;
  onTocar: (ev: React.PointerEvent) => void;
  onDobleClic: () => void;
  onAncho: (ev: React.PointerEvent) => void;
  onSeguir: (ev: React.PointerEvent) => void;
  onSoltar: () => void;
}

/**
 * Lo que esconde el párrafo original en la vista previa (el motor lo quita al guardar). Va debajo de las tapas y del
 * texto (ver `ordenVista`): no tapa una tapa.
 */
export function FondoBloque({ e, zoom: z }: { e: Extract<Elemento, { tipo: "bloque" }>; zoom: number }) {
  const r = e.bloque.rect;
  return (
    <div
      className="ed-fondo-bloque"
      style={{ left: (r.x0 - 1) * z, top: (r.y0 - 1) * z, width: (r.x1 - r.x0 + 2) * z, height: (r.y1 - r.y0 + 2) * z, background: aCss(e.bloque.fondo) }}
    />
  );
}

/** Un cuadro de texto nuevo o un párrafo editado (su fondo va aparte: `FondoBloque`). */
export function Escrito(p: Props) {
  const { e, zoom: z } = p;
  const { caja, letra } = ubicacion(e, z);
  const area = useRef<HTMLTextAreaElement>(null);
  // El área crece con el texto.
  useLayoutEffect(() => {
    const a = area.current;
    if (!a) return;
    a.style.height = "0px";
    a.style.height = `${a.scrollHeight}px`;
  });
  useLayoutEffect(() => {
    const a = area.current;
    if (!p.editando || !a) return;
    a.focus();
    a.setSelectionRange(a.value.length, a.value.length);
  }, [p.editando]);
  return (
    <div
      className={"ed-escrito" + (p.seleccionado ? " ed-seleccionado" : "") + (p.interactivo ? " ed-movible" : "")}
      style={caja}
      onPointerDown={p.editando ? (ev) => ev.stopPropagation() : p.onTocar}
      onPointerMove={p.onSeguir}
      onPointerUp={p.onSoltar}
      onPointerCancel={p.onSoltar}
      onDoubleClick={p.onDobleClic}
    >
      {p.editando ? (
        <textarea
          ref={area}
          className="ed-area"
          // Transparente: el texto queda sobre lo que haya (una tapa, lo que sigue al párrafo), como al guardar.
          style={{ ...letra, background: "transparent" }}
          value={e.texto}
          aria-label={t(e.tipo === "bloque" ? "editar.areaBloque" : "editar.areaTexto")}
          spellCheck={false}
          onChange={(ev) => p.onTexto(ev.currentTarget.value)}
          onKeyDown={(ev) => {
            if (ev.key === "Escape") {
              ev.preventDefault();
              ev.stopPropagation();
              p.onTerminar();
            }
          }}
        />
      ) : (
        <div className="ed-texto" style={letra}>
          {e.texto || " "}
        </div>
      )}
      {p.seleccionado && p.interactivo && (
        <span
          className="ed-ancho"
          title={t("editar.cambiarAncho")}
          onPointerDown={p.onAncho}
          onPointerMove={p.onSeguir}
          onPointerUp={p.onSoltar}
          onPointerCancel={p.onSoltar}
        />
      )}
    </div>
  );
}
