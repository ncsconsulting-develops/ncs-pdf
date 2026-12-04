// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef } from "react";
import { t } from "../i18n";
import { porcentaje, type Avance } from "./archivos";

export interface Progreso {
  titulo: string;
  /** Páginas; archivos (imágenes a PDF); bytes al bajar LibreOffice; o una tarea sin avance medible (LibreOffice convirtiendo). */
  unidad: "paginas" | "archivos" | "bytes" | "indeterminada";
  /** null hasta el primer aviso del proceso. */
  avance: Avance | null;
  /** Texto de la barra sin avance medible. */
  texto?: string;
  cancelando: boolean;
}

interface Props extends Progreso {
  onCancelar: () => void;
}

const mb = (bytes: number) => Math.round(bytes / 1_000_000);

/**
 * Avance de una conversión, con «Cancelar». No es modal: queda en una esquina y se puede seguir leyendo.
 * Al bajar LibreOffice, cuando termina la descarga se instala: eso no muestra avance ni se puede cancelar.
 */
export function DialogoProgreso({ titulo, unidad, avance, texto, cancelando, onCancelar }: Props) {
  const cancelarRef = useRef<HTMLButtonElement>(null);
  useEffect(() => cancelarRef.current?.focus(), []);
  const instalando = unidad === "bytes" && !!avance && avance.total > 0 && avance.hecho >= avance.total;
  const medible = unidad !== "indeterminada" && !instalando && !!avance && avance.total > 0;
  let estado = t("convertir.progreso.preparando");
  if (instalando) estado = t("convertir.progreso.instalando");
  else if (unidad === "indeterminada") estado = texto ?? estado;
  else if (medible && unidad === "bytes") estado = t("convertir.progreso.mb", { hecho: mb(avance.hecho), total: mb(avance.total) });
  else if (medible) estado = t(`convertir.progreso.${unidad}`, { hecho: Math.min(avance.hecho + 1, avance.total), total: avance.total });
  const por = medible ? porcentaje(avance) : null;

  return (
    <div
      className="dialogo progreso-conversion"
      role="dialog"
      aria-modal="false"
      aria-labelledby="titulo-progreso"
      aria-describedby="estado-progreso"
      onKeyDown={(e) => {
        if (e.key === "Escape" && !instalando && !cancelando) {
          e.stopPropagation();
          onCancelar();
        }
      }}
    >
      <h2 id="titulo-progreso">{titulo}</h2>
      {/* Sin `value`, la barra es indeterminada. */}
      <progress max={100} value={por ?? undefined} aria-labelledby="titulo-progreso" aria-valuetext={estado} />
      <p id="estado-progreso" className="tenue" aria-live="polite">
        {estado}
        {por != null && <span className="progreso-porcentaje">{por} %</span>}
      </p>
      <p className="tenue progreso-nota">{instalando ? t("convertir.progreso.instalandoNota") : t("convertir.progreso.seguirLeyendo")}</p>
      <div className="botones">
        <button ref={cancelarRef} onClick={onCancelar} disabled={instalando || cancelando}>
          {cancelando ? t("convertir.progreso.cancelando") : t("convertir.progreso.cancelar")}
        </button>
      </div>
    </div>
  );
}
