// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { Fragment, type ReactNode } from "react";
import { t } from "../i18n";
import { pestanasVisibles, type IdHerramientaCinta, type IdPestanaCinta } from "./definicion";
import { IconoCinta } from "./Iconos";

/** Estado de una herramienta: deshabilitada o activa (botón de alternar presionado). */
export type EstadoHerramientas = Partial<Record<IdHerramientaCinta, { deshabilitada?: boolean; activa?: boolean }>>;

interface Props {
  pestana: IdPestanaCinta;
  onPestana: (p: IdPestanaCinta) => void;
  /** Pestañas que no se pueden usar con este documento (una composición nueva solo se organiza). */
  deshabilitadas?: IdPestanaCinta[];
  estado: EstadoHerramientas;
  onHerramienta: (h: IdHerramientaCinta) => void;
  /** Controles propios de la pestaña (número de página, zoom), después de las herramientas. */
  extra?: ReactNode;
}

/** Cinta de herramientas por tarea, al estilo de Acrobat o Foxit: pestañas arriba, herramientas con ícono y nombre. */
export function Cinta({ pestana, onPestana, deshabilitadas = [], estado, onHerramienta, extra }: Props) {
  const visibles = pestanasVisibles();
  const actual = visibles.find((p) => p.id === pestana) ?? visibles[0];
  return (
    <div className="cinta" aria-label={t("cinta.etiqueta")}>
      <div className="cinta-pestanas" role="tablist" aria-label={t("cinta.etiqueta")}>
        {visibles.map((p) => (
          <button
            key={p.id}
            role="tab"
            id={`cinta-${p.id}`}
            aria-selected={p.id === actual.id}
            aria-controls="cinta-herramientas"
            className="cinta-pestana"
            disabled={deshabilitadas.includes(p.id)}
            onClick={() => onPestana(p.id)}
          >
            {t(`cinta.pestanas.${p.id}`)}
          </button>
        ))}
      </div>
      <div className="cinta-herramientas" id="cinta-herramientas" role="toolbar" aria-labelledby={`cinta-${actual.id}`}>
        {actual.herramientas.map((h, i) => {
          const e = estado[h.id] ?? {};
          const nuevoGrupo = i > 0 && actual.herramientas[i - 1].grupo !== h.grupo;
          return (
            <Fragment key={h.id}>
              {nuevoGrupo && <span className="cinta-separador" aria-hidden="true" />}
              <button
                className={"cinta-herramienta" + (h.principal ? " cinta-principal" : "")}
                onClick={() => onHerramienta(h.id)}
                disabled={e.deshabilitada}
                aria-pressed={e.activa === undefined ? undefined : e.activa}
                title={t(`cinta.herramientas.${h.id}.ayuda`)}
              >
                <IconoCinta id={h.id} />
                <span>{t(`cinta.herramientas.${h.id}.nombre`)}</span>
              </button>
            </Fragment>
          );
        })}
        {extra && <div className="cinta-extra">{extra}</div>}
      </div>
    </div>
  );
}
