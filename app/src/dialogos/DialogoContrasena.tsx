// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef, useState } from "react";
import { t } from "../i18n";

interface Props {
  nombre: string;
  /** Devuelve true si la contraseña abrió el documento. */
  onProbar: (contrasena: string) => Promise<boolean>;
  onCancelar: () => void;
}

export function DialogoContrasena({ nombre, onProbar, onCancelar }: Props) {
  const [valor, setValor] = useState("");
  const [mal, setMal] = useState(false);
  const [probando, setProbando] = useState(false);
  const campo = useRef<HTMLInputElement>(null);
  useEffect(() => campo.current?.focus(), []);

  const enviar = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!valor || probando) return;
    setProbando(true);
    const ok = await onProbar(valor);
    setProbando(false);
    if (!ok) {
      setMal(true);
      setValor("");
      campo.current?.focus();
    }
  };

  return (
    <div className="fondo-dialogo">
      <form
        className="dialogo"
        role="dialog"
        aria-modal="true"
        aria-labelledby="titulo-contrasena"
        onSubmit={enviar}
        onKeyDown={(e) => e.key === "Escape" && onCancelar()}
      >
        <h2 id="titulo-contrasena">{t("contrasena.titulo")}</h2>
        <p>{t("contrasena.texto", { nombre })}</p>
        <label>
          {t("contrasena.campo")}
          <input
            ref={campo}
            type="password"
            value={valor}
            autoComplete="off"
            aria-invalid={mal}
            aria-describedby={mal ? "contrasena-error" : undefined}
            onChange={(e) => setValor(e.target.value)}
          />
        </label>
        {mal && (
          <p id="contrasena-error" className="aviso-error" role="alert">
            {t("contrasena.incorrecta")}
          </p>
        )}
        <div className="botones">
          <button type="button" onClick={onCancelar}>
            {t("contrasena.cancelar")}
          </button>
          <button type="submit" className="principal" disabled={!valor || probando}>
            {t("contrasena.abrir")}
          </button>
        </div>
      </form>
    </div>
  );
}
