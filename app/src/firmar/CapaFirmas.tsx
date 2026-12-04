// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useRef, type PointerEvent as EventoPuntero } from "react";
import { urlFirma, type FirmaGuardada, type LugarFirma, type PageSize } from "../api";
import { t } from "../i18n";
import { escalar, mover, type Caja } from "./colocar";
import type { Colocada } from "./estado";
import { posicionFecha, type LadoFecha } from "./fecha";

interface Props {
  pagina: number;
  tam: PageSize;
  zoom: number;
  lugares: LugarFirma[];
  colocadas: Colocada[];
  seleccion: string | null;
  biblioteca: FirmaGuardada[];
  /** Texto de la fecha (ya formateado) y su tamaño en puntos. */
  fecha: string;
  tamanoFecha: number;
  ladoFecha: LadoFecha;
  /** El próximo clic en la página coloca la firma elegida. */
  colocando: boolean;
  onLugar: (l: LugarFirma) => void;
  onPunto: (pagina: number, x: number, y: number) => void;
  onSeleccionar: (clave: string | null) => void;
  onCaja: (clave: string, caja: Caja) => void;
  onQuitar: (clave: string) => void;
}

/** ¿La firma ya ocupa ese lugar? (se cruzan): el lugar deja de marcarse. */
const ocupa = (c: Caja, r: { x0: number; y0: number; x1: number; y1: number }) =>
  c.x < r.x1 && r.x0 < c.x + c.ancho && c.y < r.y1 && r.y0 < c.y + c.alto;

/** Capa de firma sobre una página: lugares detectados y firmas colocadas (mover, escalar, quitar). */
export function CapaFirmas(p: Props) {
  const z = p.zoom;
  const arrastre = useRef<{ clave: string; tipo: "mover" | "escalar"; x: number; y: number; caja: Caja } | null>(null);

  const empezar = (e: EventoPuntero, c: Colocada, tipo: "mover" | "escalar") => {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    arrastre.current = { clave: c.clave, tipo, x: e.clientX, y: e.clientY, caja: c.caja };
    p.onSeleccionar(c.clave);
  };
  const seguir = (e: EventoPuntero) => {
    const a = arrastre.current;
    if (!a) return;
    const dx = (e.clientX - a.x) / z;
    const dy = (e.clientY - a.y) / z;
    p.onCaja(a.clave, a.tipo === "mover" ? mover(a.caja, dx, dy, p.tam) : escalar(a.caja, a.caja.ancho + dx, p.tam));
  };
  const soltar = () => (arrastre.current = null);

  return (
    <div
      className={"capa-firmar" + (p.colocando ? " capa-colocando" : "")}
      onPointerDown={(e) => {
        if (e.button !== 0 || e.target !== e.currentTarget) return;
        if (p.colocando) {
          const r = e.currentTarget.getBoundingClientRect();
          p.onPunto(p.pagina, (e.clientX - r.left) / z, (e.clientY - r.top) / z);
        } else p.onSeleccionar(null);
      }}
    >
      {p.lugares.filter((l) => !p.colocadas.some((c) => ocupa(c.caja, l.rect))).map((l, i) => (
        <button
          key={`l${i}`}
          className="lugar-firma"
          style={{ left: l.rect.x0 * z, top: l.rect.y0 * z, width: (l.rect.x1 - l.rect.x0) * z, height: (l.rect.y1 - l.rect.y0) * z }}
          onClick={(e) => {
            e.stopPropagation();
            p.onLugar(l);
          }}
          title={l.etiqueta || t("firmar.firmarAqui")}
        >
          <span>{t("firmar.firmarAqui")}</span>
        </button>
      ))}
      {p.colocadas.map((c) => {
        const f = p.biblioteca.find((x) => x.id === c.firma);
        const sel = c.clave === p.seleccion;
        const pos = posicionFecha(c.caja, p.tamanoFecha, p.ladoFecha, p.fecha, p.tam);
        return (
          <div key={c.clave}>
            <div
              className={"firma-colocada" + (sel ? " firma-seleccionada" : "")}
              style={{ left: c.caja.x * z, top: c.caja.y * z, width: c.caja.ancho * z, height: c.caja.alto * z }}
              role="img"
              tabIndex={0}
              aria-label={t("firmar.colocada", { nombre: f?.nombre ?? "", pagina: c.pagina + 1 })}
              onFocus={() => p.onSeleccionar(c.clave)}
              onPointerDown={(e) => empezar(e, c, "mover")}
              onPointerMove={seguir}
              onPointerUp={soltar}
              onPointerCancel={soltar}
            >
              <img src={urlFirma(c.firma)} alt="" draggable={false} />
              {sel && (
                <>
                  <button
                    className="firma-quitar"
                    aria-label={t("firmar.quitarFirma")}
                    title={t("firmar.quitarFirma")}
                    onPointerDown={(e) => e.stopPropagation()}
                    onClick={() => p.onQuitar(c.clave)}
                  >
                    ×
                  </button>
                  <span
                    className="firma-escalar"
                    title={t("firmar.escalar")}
                    onPointerDown={(e) => empezar(e, c, "escalar")}
                    onPointerMove={seguir}
                    onPointerUp={soltar}
                    onPointerCancel={soltar}
                  />
                </>
              )}
            </div>
            {c.fecha && (
              <span
                className="firma-fecha"
                style={{ left: pos.x * z, top: (pos.y - p.tamanoFecha) * z, fontSize: p.tamanoFecha * z, lineHeight: 1 }}
              >
                {p.fecha}
              </span>
            )}
          </div>
        );
      })}
    </div>
  );
}
