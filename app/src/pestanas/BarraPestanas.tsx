// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { t } from "../i18n";
import type { Pestana } from "./estado";

interface Props {
  pestanas: Pestana[];
  activa: string | null;
  onActivar: (clave: string) => void;
  onCerrar: (clave: string) => void;
  onInicio: () => void;
}

export function BarraPestanas({ pestanas, activa, onActivar, onCerrar, onInicio }: Props) {
  if (pestanas.length === 0) return null;
  return (
    <div className="pestanas" role="tablist">
      <div role="presentation" className={"pestana pestana-inicio" + (activa === null ? " pestana-activa" : "")}>
        <button role="tab" aria-selected={activa === null} className="pestana-nombre" onClick={onInicio}>
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M4 11 12 4l8 7v9h-5v-6H9v6H4z" />
          </svg>
          {t("inicio.pestana")}
        </button>
      </div>
      {pestanas.map((p) => (
        <div key={p.clave} role="presentation" className={"pestana" + (p.clave === activa ? " pestana-activa" : "")} title={p.ruta}>
          <button
            role="tab"
            aria-selected={p.clave === activa}
            className="pestana-nombre"
            onClick={() => onActivar(p.clave)}
            onAuxClick={(e) => e.button === 1 && onCerrar(p.clave)}
          >
            {p.estado === "error" && <span className="punto-error" aria-hidden="true" />}
            {p.titulo}
          </button>
          <button className="pestana-cerrar" aria-label={t("barra.cerrarPestana", { nombre: p.titulo })} onClick={() => onCerrar(p.clave)}>
            ×
          </button>
        </div>
      ))}
    </div>
  );
}
