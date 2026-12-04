// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useState } from "react";
import type { Alineacion, EstiloTexto, Familia, Rgb } from "../api";
import { t } from "../i18n";
import type { CambioMarca } from "./estado";
import { aHex, deHex } from "./texto";

/** Lo que muestra la barra: las propiedades del elemento seleccionado o las de lo próximo que se hace. */
export type Objetivo =
  | { tipo: "nada"; pista: string }
  | { tipo: "texto"; estilo: EstiloTexto; conOriginal: boolean; aviso: string | null; onEstilo: (c: Partial<EstiloTexto>, grupo?: string) => void }
  | { tipo: "tapa"; color: Rgb | null; borrar: boolean; onTapa: (c: Partial<{ color: Rgb | null; borrar: boolean }>, grupo?: string) => void }
  | {
      tipo: "marca";
      color: Rgb;
      grosor?: number;
      opacidad?: number;
      flecha?: boolean;
      onMarca: (c: CambioMarca, grupo?: string) => void;
    };

interface Props {
  objetivo: Objetivo;
  /** Hay un elemento seleccionado (si no, se editan los valores para el próximo). */
  seleccionado: boolean;
  onQuitar?: () => void;
}

const FAMILIAS: Familia[] = ["original", "helvetica", "times", "courier", "notosans", "notoserif"];
const ALINEACIONES: Alineacion[] = ["izquierda", "centro", "derecha", "justificada"];
const ICONO_ALINEACION: Record<Alineacion, string> = { izquierda: "M3 5h18M3 9h12M3 13h18M3 17h12", centro: "M3 5h18M6 9h12M3 13h18M6 17h12", derecha: "M3 5h18M9 9h12M3 13h18M9 17h12", justificada: "M3 5h18M3 9h18M3 13h18M3 17h18" };

let cambiosColor = 0;

/** Campo de color: los cambios seguidos al arrastrar en el selector se deshacen juntos. */
function CampoColor({ color, etiqueta, onColor }: { color: Rgb; etiqueta: string; onColor: (c: Rgb, grupo: string) => void }) {
  const [grupo, setGrupo] = useState(() => `color-${++cambiosColor}`);
  return (
    <label>
      {etiqueta}
      <input
        type="color"
        className="campo-color"
        value={aHex(color)}
        onFocus={() => setGrupo(`color-${++cambiosColor}`)}
        onChange={(e) => {
          const c = deHex(e.currentTarget.value);
          if (c) onColor(c, grupo);
        }}
      />
    </label>
  );
}

/** Opacidad en %: un arrastre del control es un solo paso. */
function CampoOpacidad({ opacidad, onOpacidad }: { opacidad: number; onOpacidad: (o: number, grupo: string) => void }) {
  const [grupo, setGrupo] = useState(() => `opacidad-${++cambiosColor}`);
  const nuevo = () => setGrupo(`opacidad-${++cambiosColor}`);
  return (
    <label>
      {t("editar.opacidad")}
      <input
        type="range"
        min={10}
        max={100}
        step={5}
        value={Math.round(opacidad * 100)}
        onPointerDown={nuevo}
        onFocus={nuevo}
        onChange={(e) => onOpacidad(Number(e.currentTarget.value) / 100, grupo)}
      />
      <span className="propiedades-valor">{Math.round(opacidad * 100)} %</span>
    </label>
  );
}

/** Campo numérico que se aplica al confirmar (↩ o al salir), no a cada tecla. */
function CampoNumero({ valor, min, max, paso, etiqueta, unidad, onValor }: { valor: number; min: number; max: number; paso: number; etiqueta: string; unidad: string; onValor: (v: number) => void }) {
  const [texto, setTexto] = useState(String(valor));
  useEffect(() => setTexto(String(valor)), [valor]);
  const aplicar = () => {
    const v = Number(texto.replace(",", "."));
    if (texto.trim() !== "" && Number.isFinite(v) && v >= min && v <= max && v !== valor) onValor(v);
    else setTexto(String(valor));
  };
  return (
    <label>
      {etiqueta}
      <input
        type="number"
        min={min}
        max={max}
        step={paso}
        value={texto}
        className="campo-numero"
        onChange={(e) => setTexto(e.currentTarget.value)}
        onKeyDown={(e) => e.key === "Enter" && aplicar()}
        onBlur={aplicar}
      />
      {unidad}
    </label>
  );
}

function PropsTexto({ o }: { o: Extract<Objetivo, { tipo: "texto" }> }) {
  const original = o.estilo.familia === "original";
  return (
    <>
      <label>
        {t("editar.letra")}
        <select value={o.estilo.familia} onChange={(e) => o.onEstilo({ familia: e.currentTarget.value as Familia })}>
          {FAMILIAS.filter((f) => f !== "original" || o.conOriginal).map((f) => (
            <option key={f} value={f}>
              {t(`editar.familias.${f}`)}
            </option>
          ))}
        </select>
      </label>
      <CampoNumero valor={o.estilo.tamano} min={4} max={200} paso={0.5} etiqueta={t("editar.tamano")} unidad={t("editar.pt")} onValor={(tamano) => o.onEstilo({ tamano })} />
      <CampoColor color={o.estilo.color} etiqueta={t("editar.color")} onColor={(color, g) => o.onEstilo({ color }, g)} />
      <span className="propiedades-botones" role="group" aria-label={t("editar.estiloLetra")}>
        <button
          type="button"
          className="boton-estilo"
          aria-pressed={o.estilo.negrita}
          disabled={original}
          title={original ? t("editar.estiloOriginal") : t("editar.negrita")}
          aria-label={t("editar.negrita")}
          onClick={() => o.onEstilo({ negrita: !o.estilo.negrita })}
        >
          <strong>{t("editar.negritaCorta")}</strong>
        </button>
        <button
          type="button"
          className="boton-estilo"
          aria-pressed={o.estilo.cursiva}
          disabled={original}
          title={original ? t("editar.estiloOriginal") : t("editar.cursiva")}
          aria-label={t("editar.cursiva")}
          onClick={() => o.onEstilo({ cursiva: !o.estilo.cursiva })}
        >
          <em>{t("editar.cursivaCorta")}</em>
        </button>
      </span>
      <span className="propiedades-botones" role="group" aria-label={t("editar.alineacion")}>
        {ALINEACIONES.map((a) => (
          <button
            key={a}
            type="button"
            className="boton-estilo"
            aria-pressed={o.estilo.alineacion === a}
            title={t(`editar.alineaciones.${a}`)}
            aria-label={t(`editar.alineaciones.${a}`)}
            onClick={() => o.onEstilo({ alineacion: a })}
          >
            <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" aria-hidden="true">
              <path d={ICONO_ALINEACION[a]} />
            </svg>
          </button>
        ))}
      </span>
      {o.aviso && (
        <span className="propiedades-aviso" role="note">
          {o.aviso}
        </span>
      )}
    </>
  );
}

function PropsTapa({ o, seleccionado }: { o: Extract<Objetivo, { tipo: "tapa" }>; seleccionado: boolean }) {
  return (
    <>
      {!seleccionado && (
        <label className="propiedades-casilla">
          <input type="checkbox" checked={o.color === null} onChange={(e) => o.onTapa({ color: e.currentTarget.checked ? null : [255, 255, 255] })} />
          {t("editar.colorFondo")}
        </label>
      )}
      {o.color !== null && <CampoColor color={o.color} etiqueta={t("editar.color")} onColor={(color, g) => o.onTapa({ color }, g)} />}
      <label className="propiedades-casilla" title={t("editar.soloCubrirAyuda")}>
        <input type="checkbox" checked={!o.borrar} onChange={(e) => o.onTapa({ borrar: !e.currentTarget.checked })} />
        {t("editar.soloCubrir")}
      </label>
      <span className="propiedades-aviso" role="note">
        {o.borrar ? t("editar.taparBorra") : t("editar.taparCubre")}
      </span>
    </>
  );
}

function PropsMarca({ o }: { o: Extract<Objetivo, { tipo: "marca" }> }) {
  return (
    <>
      <CampoColor color={o.color} etiqueta={t("editar.color")} onColor={(color, g) => o.onMarca({ color }, g)} />
      {o.grosor !== undefined && (
        <CampoNumero valor={o.grosor} min={0.5} max={20} paso={0.5} etiqueta={t("editar.grosor")} unidad={t("editar.pt")} onValor={(grosor) => o.onMarca({ grosor })} />
      )}
      {o.opacidad !== undefined && <CampoOpacidad opacidad={o.opacidad} onOpacidad={(opacidad, g) => o.onMarca({ opacidad }, g)} />}
      {o.flecha !== undefined && (
        <label className="propiedades-casilla">
          <input type="checkbox" checked={o.flecha} onChange={(e) => o.onMarca({ flecha: e.currentTarget.checked })} />
          {t("editar.conFlecha")}
        </label>
      )}
    </>
  );
}

/** Barra de propiedades contextual de la pestaña Editar. */
export function BarraEditar({ objetivo: o, seleccionado, onQuitar }: Props) {
  return (
    <div className="propiedades" role="toolbar" aria-label={t("editar.propiedades")}>
      {o.tipo === "nada" ? (
        <span className="tenue">{o.pista}</span>
      ) : (
        <>
          <strong className="propiedades-titulo">{t(`editar.titulos.${o.tipo}${seleccionado ? "" : "Proximo"}`)}</strong>
          {o.tipo === "texto" && <PropsTexto o={o} />}
          {o.tipo === "tapa" && <PropsTapa o={o} seleccionado={seleccionado} />}
          {o.tipo === "marca" && <PropsMarca o={o} />}
        </>
      )}
      {onQuitar && (
        <button className="propiedades-quitar" onClick={onQuitar}>
          {t("editar.quitar")}
        </button>
      )}
    </div>
  );
}
