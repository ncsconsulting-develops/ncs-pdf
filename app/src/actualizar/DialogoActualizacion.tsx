// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef } from "react";
import { idioma, t } from "../i18n";
import type { VistaActualizacion } from "./usarActualizar";

interface Props {
  vista: VistaActualizacion;
  onInstalar: () => void;
  onMasTarde: () => void;
  onCerrarMensaje: () => void;
}

function fechaLegible(iso?: string): string | null {
  if (!iso) return null;
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? null : new Intl.DateTimeFormat(idioma, { dateStyle: "long" }).format(d);
}

/** Versión nueva (con avance al bajarla), una búsqueda a mano en curso o su resultado. */
export function DialogoActualizacion({ vista, onInstalar, onMasTarde, onCerrarMensaje }: Props) {
  const botonRef = useRef<HTMLButtonElement>(null);
  const bajando = vista.tipo === "nueva" && vista.fase === "bajando";
  useEffect(() => botonRef.current?.focus(), [vista.tipo]);

  if (vista.tipo === "buscando") {
    return (
      <div className="fondo-dialogo">
        <div
          className="dialogo"
          role="dialog"
          aria-modal="true"
          aria-labelledby="titulo-actualizar"
          onKeyDown={(e) => e.key === "Escape" && onCerrarMensaje()}
        >
          <h2 id="titulo-actualizar">{t("actualizar.tituloBuscar")}</h2>
          <p role="status">{t("actualizar.buscando")}</p>
          <div className="botones">
            <button ref={botonRef} onClick={onCerrarMensaje}>
              {t("actualizar.cerrar")}
            </button>
          </div>
        </div>
      </div>
    );
  }

  if (vista.tipo === "mensaje") {
    return (
      <div className="fondo-dialogo">
        <div
          className="dialogo"
          role="alertdialog"
          aria-modal="true"
          aria-labelledby="titulo-actualizar"
          aria-describedby="texto-actualizar"
          onKeyDown={(e) => e.key === "Escape" && onCerrarMensaje()}
        >
          <h2 id="titulo-actualizar">{t("actualizar.tituloBuscar")}</h2>
          <p id="texto-actualizar">{vista.texto}</p>
          <div className="botones">
            <button ref={botonRef} className="principal" onClick={onCerrarMensaje}>
              {t("actualizar.aceptar")}
            </button>
          </div>
        </div>
      </div>
    );
  }

  const fecha = fechaLegible(vista.fecha);
  const porcentaje = vista.total ? Math.min(100, Math.round((vista.bajado / vista.total) * 100)) : null;
  return (
    <div className="fondo-dialogo">
      <div
        className="dialogo dialogo-actualizar"
        role="dialog"
        aria-modal="true"
        aria-labelledby="titulo-actualizar"
        onKeyDown={(e) => e.key === "Escape" && !bajando && onMasTarde()}
      >
        <h2 id="titulo-actualizar">{t("actualizar.titulo")}</h2>
        <p>
          {fecha ? t("actualizar.versionFecha", { version: vista.version, fecha }) : t("actualizar.version", { version: vista.version })}
        </p>
        {vista.notas?.trim() && <pre className="notas-version">{vista.notas.trim()}</pre>}
        {bajando && (
          <div className="avance-actualizar" role="status">
            <progress max={100} value={porcentaje ?? undefined} aria-label={t("actualizar.bajando")} />
            <span>{porcentaje === null ? t("actualizar.bajando") : t("actualizar.bajandoPorcentaje", { n: porcentaje })}</span>
          </div>
        )}
        {vista.fase === "error" && (
          <p className="aviso-error" role="alert">
            {vista.error}
          </p>
        )}
        <div className="botones">
          <button onClick={onMasTarde} disabled={bajando}>
            {t("actualizar.masTarde")}
          </button>
          <button ref={botonRef} className="principal" onClick={onInstalar} disabled={bajando}>
            {t("actualizar.instalar")}
          </button>
        </div>
      </div>
    </div>
  );
}
