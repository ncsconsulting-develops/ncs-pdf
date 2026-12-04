// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { PointerEvent as EventoPuntero } from "react";
import type { Marca, Punto, Quad, Rgb } from "../api";
import { aCss } from "./texto";

// Dibujo de las marcas sobre la página (SVG en puntos de vista). Lo que guarda el motor son anotaciones estándar
// con su apariencia; esto es la vista previa.

/** Triángulo de la punta de una flecha en `b`. */
export function puntaFlecha(a: Punto, b: Punto, grosor: number): string {
  const largo = Math.max(6, grosor * 4);
  const ang = Math.atan2(b[1] - a[1], b[0] - a[0]);
  const lado = (d: number): Punto => [b[0] - largo * Math.cos(ang + d), b[1] - largo * Math.sin(ang + d)];
  return [b, lado(0.45), lado(-0.45)].map((p) => p.join(",")).join(" ");
}

const poligono = (q: Quad) => `${q[0]},${q[1]} ${q[2]},${q[3]} ${q[6]},${q[7]} ${q[4]},${q[5]}`;
const altoQuad = (q: Quad) => Math.hypot(q[4] - q[0], q[5] - q[1]);

/** Manejadores para seleccionar y arrastrar (apretar, mover, soltar: la captura del puntero queda en la marca). */
export interface Arrastrable {
  onPointerDown: (e: EventoPuntero) => void;
  onPointerMove: (e: EventoPuntero) => void;
  onPointerUp: () => void;
  onPointerCancel: () => void;
}

/** Una marca. `arrastre`: empieza a seleccionarla o moverla (sin herramienta elegida). */
export function DibujoMarca({ m, arrastre, vista }: { m: Marca; arrastre?: Arrastrable; vista?: boolean }) {
  const color = aCss(m.color);
  const toque = arrastre ? { ...arrastre, className: "ed-marca" } : { className: "ed-marca-inerte" };
  const opacidad = m.tipo === "nota" ? 1 : m.opacidad;
  switch (m.tipo) {
    case "resaltado":
      return (
        <g {...toque} opacity={opacidad} style={{ mixBlendMode: "multiply" }}>
          {m.quads.map((q, i) => (
            <polygon key={i} points={poligono(q)} fill={color} />
          ))}
        </g>
      );
    case "subrayado":
    case "tachado":
      return (
        <g {...toque} opacity={opacidad}>
          {m.quads.map((q, i) => {
            const g = Math.max(0.5, altoQuad(q) / 14);
            const [x0, y0, x1, y1] =
              m.tipo === "subrayado"
                ? [q[4], q[5] - g, q[6], q[7] - g]
                : [(q[0] + q[4]) / 2, (q[1] + q[5]) / 2, (q[2] + q[6]) / 2, (q[3] + q[7]) / 2];
            return (
              <g key={i}>
                <polygon points={poligono(q)} fill="transparent" />
                <line x1={x0} y1={y0} x2={x1} y2={y1} stroke={color} strokeWidth={g} />
              </g>
            );
          })}
        </g>
      );
    case "rectangulo": {
      const r = m.rect;
      return (
        <g {...toque} opacity={opacidad}>
          <rect x={r.x0} y={r.y0} width={r.x1 - r.x0} height={r.y1 - r.y0} fill="none" stroke={color} strokeWidth={m.grosor} />
          {!vista && <rect x={r.x0} y={r.y0} width={r.x1 - r.x0} height={r.y1 - r.y0} fill="none" stroke="transparent" strokeWidth={Math.max(8, m.grosor)} />}
        </g>
      );
    }
    case "linea":
      return (
        <g {...toque} opacity={opacidad}>
          <line x1={m.a[0]} y1={m.a[1]} x2={m.b[0]} y2={m.b[1]} stroke={color} strokeWidth={m.grosor} strokeLinecap="round" />
          {m.flecha && <polygon points={puntaFlecha(m.a, m.b, m.grosor)} fill={color} />}
          {!vista && <line x1={m.a[0]} y1={m.a[1]} x2={m.b[0]} y2={m.b[1]} stroke="transparent" strokeWidth={Math.max(8, m.grosor)} />}
        </g>
      );
    case "trazo":
      return (
        <g {...toque} opacity={opacidad}>
          {m.trazos.map((t, i) => (
            <g key={i}>
              <polyline points={t.map((p) => p.join(",")).join(" ")} fill="none" stroke={color} strokeWidth={m.grosor} strokeLinecap="round" strokeLinejoin="round" />
              {!vista && <polyline points={t.map((p) => p.join(",")).join(" ")} fill="none" stroke="transparent" strokeWidth={Math.max(8, m.grosor)} />}
            </g>
          ))}
        </g>
      );
    case "nota":
      return null;
  }
}

/** Ícono de una nota (globo), del color de la nota. */
export function IconoNota({ color }: { color: Rgb }) {
  return (
    <svg viewBox="0 0 20 20" width="100%" height="100%" aria-hidden="true">
      <path d="M2 3h16v11H8l-4 4v-4H2z" fill={aCss(color)} stroke="rgba(0,0,0,0.55)" strokeWidth="1" strokeLinejoin="round" />
      <path d="M5 7h10M5 10h7" stroke="rgba(0,0,0,0.55)" strokeWidth="1" />
    </svg>
  );
}
