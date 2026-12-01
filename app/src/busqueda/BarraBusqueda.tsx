// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef } from "react";
import { t } from "../i18n";

interface Props {
  texto: string;
  total: number;
  /** Índice del resultado actual, -1 si no hay. */
  actual: number;
  buscando: boolean;
  buscado: boolean;
  onTexto: (texto: string) => void;
  onBuscar: (haciaAtras: boolean) => void;
  onCerrar: () => void;
}

export function BarraBusqueda({ texto, total, actual, buscando, buscado, onTexto, onBuscar, onCerrar }: Props) {
  const campo = useRef<HTMLInputElement>(null);
  useEffect(() => {
    campo.current?.focus();
    campo.current?.select();
  }, []);
  let estado = "";
  if (buscando) estado = t("busqueda.buscando");
  else if (buscado && total === 0) estado = t("busqueda.ninguno");
  else if (total > 0) estado = t("busqueda.contador", { actual: actual + 1, total });

  return (
    <div className="busqueda" role="search">
      <input
        ref={campo}
        type="search"
        value={texto}
        aria-label={t("busqueda.campo")}
        placeholder={t("busqueda.campo")}
        onChange={(e) => onTexto(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            onBuscar(e.shiftKey);
          } else if (e.key === "Escape") {
            e.preventDefault();
            onCerrar();
          }
        }}
      />
      <span className="busqueda-estado" aria-live="polite">
        {estado}
      </span>
      <button onClick={() => onBuscar(true)} disabled={total === 0} aria-label={t("busqueda.anterior")} title={t("busqueda.anterior")}>
        ↑
      </button>
      <button onClick={() => onBuscar(false)} disabled={!texto.trim()} aria-label={t("busqueda.siguiente")} title={t("busqueda.siguiente")}>
        ↓
      </button>
      <button onClick={onCerrar} aria-label={t("busqueda.cerrar")} title={t("busqueda.cerrar")}>
        ×
      </button>
    </div>
  );
}
