// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef } from "react";

export interface Confirmacion {
  titulo: string;
  texto: string;
  confirmar: string;
  cancelar: string;
  /** El botón de confirmar es destructivo (descartar cambios). */
  peligro?: boolean;
}

interface Props extends Confirmacion {
  onResponder: (si: boolean) => void;
}

/** Diálogo propio de confirmación (no se usan confirm() del navegador: bloquean la ventana de Tauri). */
export function DialogoConfirmar({ titulo, texto, confirmar, cancelar, peligro, onResponder }: Props) {
  const cancelarRef = useRef<HTMLButtonElement>(null);
  useEffect(() => cancelarRef.current?.focus(), []);
  return (
    <div className="fondo-dialogo">
      <div
        className="dialogo"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="titulo-confirmar"
        aria-describedby="texto-confirmar"
        onKeyDown={(e) => e.key === "Escape" && onResponder(false)}
      >
        <h2 id="titulo-confirmar">{titulo}</h2>
        <p id="texto-confirmar">{texto}</p>
        <div className="botones">
          <button ref={cancelarRef} onClick={() => onResponder(false)}>
            {cancelar}
          </button>
          <button className={peligro ? "peligro" : "principal"} onClick={() => onResponder(true)}>
            {confirmar}
          </button>
        </div>
      </div>
    </div>
  );
}
