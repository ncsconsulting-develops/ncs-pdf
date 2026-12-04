// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useState } from "react";
import { idioma, t } from "../i18n";
import { FORMATOS_FECHA, formatearFecha, LADOS_FECHA, type FormatoFecha, type LadoFecha } from "./fecha";

/** Puntos PDF por milímetro. */
const PT_POR_MM = 72 / 25.4;

interface Props {
  /** Hay una firma seleccionada (si no, se editan los valores para la próxima). */
  seleccionada: boolean;
  /** Ancho en puntos. */
  ancho: number;
  fecha: boolean;
  formato: FormatoFecha;
  lado: LadoFecha;
  onLado: (l: LadoFecha) => void;
  onAncho: (puntos: number) => void;
  onFecha: (si: boolean) => void;
  onFormato: (f: FormatoFecha) => void;
  onQuitar?: () => void;
  /** Giro de la firma seleccionada, en grados (horario). */
  rotacion?: number;
  onGirar?: (grados: number) => void;
}

/** Campo de giro en grados: se aplica al confirmar (↩ o al salir), como el ancho. */
function CampoGiro({ grados, onGirar }: { grados: number; onGirar: (g: number) => void }) {
  const [texto, setTexto] = useState(String(grados));
  useEffect(() => setTexto(String(grados)), [grados]);
  const aplicar = () => {
    const v = Number(texto.replace(",", "."));
    if (texto.trim() !== "" && Number.isFinite(v) && v !== grados) onGirar(v);
    else setTexto(String(grados));
  };
  return (
    <span className="propiedades-giro" role="group" aria-label={t("firmar.giro")}>
      {t("firmar.giro")}
      <button type="button" onClick={() => onGirar(grados - 90)} title={t("firmar.girarIzq")} aria-label={t("firmar.girarIzq")}>
        ↺
      </button>
      <input
        type="number"
        step={1}
        value={texto}
        className="campo-numero"
        aria-label={t("firmar.giroGrados")}
        onChange={(e) => setTexto(e.currentTarget.value)}
        onKeyDown={(e) => e.key === "Enter" && aplicar()}
        onBlur={aplicar}
      />
      °
      <button type="button" onClick={() => onGirar(grados + 90)} title={t("firmar.girarDer")} aria-label={t("firmar.girarDer")}>
        ↻
      </button>
    </span>
  );
}

/** Barra de propiedades contextual de la firma: tamaño, fecha y formato de la fecha. */
export function BarraPropiedades(p: Props) {
  const mm = Math.round(p.ancho / PT_POR_MM);
  const [texto, setTexto] = useState(String(mm));
  // Si el tamaño cambia desde la página (arrastrando la esquina), el campo lo sigue.
  useEffect(() => setTexto(String(mm)), [mm]);
  const hoy = new Date();
  const aplicar = () => {
    const v = Number(texto);
    if (v >= 10 && v <= 200 && v !== mm) p.onAncho(v * PT_POR_MM);
    else setTexto(String(mm));
  };
  return (
    <div className="propiedades" role="toolbar" aria-label={t("firmar.propiedades")}>
      <strong className="propiedades-titulo">{p.seleccionada ? t("firmar.seleccionada") : t("firmar.proxima")}</strong>
      <label>
        {t("firmar.ancho")}
        <input
          type="number"
          min={10}
          max={200}
          step={1}
          value={texto}
          className="campo-numero"
          onChange={(e) => setTexto(e.currentTarget.value)}
          // Se aplica al confirmar (↩ o al salir del campo), no a cada tecla: así no salta mientras se escribe.
          onKeyDown={(e) => e.key === "Enter" && aplicar()}
          onBlur={aplicar}
        />
        {t("firmar.mm")}
      </label>
      {p.onGirar && <CampoGiro grados={p.rotacion ?? 0} onGirar={p.onGirar} />}
      <label className="propiedades-casilla">
        <input type="checkbox" checked={p.fecha} onChange={(e) => p.onFecha(e.currentTarget.checked)} />
        {t("firmar.fecha")}
      </label>
      <label>
        {t("firmar.formato")}
        <select value={p.formato} onChange={(e) => p.onFormato(e.currentTarget.value as FormatoFecha)} disabled={!p.fecha}>
          {FORMATOS_FECHA.map((f) => (
            <option key={f} value={f}>
              {formatearFecha(hoy, f, idioma)}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t("firmar.lado")}
        <select value={p.lado} onChange={(e) => p.onLado(e.currentTarget.value as LadoFecha)} disabled={!p.fecha}>
          {LADOS_FECHA.map((l) => (
            <option key={l} value={l}>
              {t(`firmar.lados.${l}`)}
            </option>
          ))}
        </select>
      </label>
      {p.onQuitar && (
        <button className="propiedades-quitar" onClick={p.onQuitar}>
          {t("firmar.quitar")}
        </button>
      )}
    </div>
  );
}
