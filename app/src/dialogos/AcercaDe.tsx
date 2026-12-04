// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useRef, useState } from "react";
import avisos from "../../../THIRD-PARTY-NOTICES.md?raw";
import { t } from "../i18n";

export const URL_CODIGO = "https://github.com/ncsconsulting-develops/ncs-pdf";

interface Props {
  onCerrar: () => void;
  /** Buscar actualizaciones al abrir (preferencia). */
  automatica: boolean;
  onAutomatica: (si: boolean) => void;
  onBuscar: () => void;
  /** Hay una búsqueda de actualizaciones en curso. */
  buscando?: boolean;
}

export function AcercaDe({ onCerrar, automatica, onAutomatica, onBuscar, buscando = false }: Props) {
  const [version, setVersion] = useState("");
  const [verTerceros, setVerTerceros] = useState(false);
  const cerrarRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    getVersion().then(setVersion).catch(() => {});
    cerrarRef.current?.focus();
  }, []);

  return (
    <div className="fondo-dialogo" onClick={onCerrar}>
      <div
        className={"dialogo acerca" + (verTerceros ? " acerca-ancho" : "")}
        role="dialog"
        aria-modal="true"
        aria-labelledby="titulo-acerca"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => e.key === "Escape" && onCerrar()}
      >
        <h2 id="titulo-acerca">{t("app.nombre")}</h2>
        <p className="tenue">{t("acerca.version", { version })}</p>
        <p>{t("acerca.copyright")}</p>
        <p>{t("acerca.licencia")}</p>
        <p>
          <button className="enlace" onClick={() => openUrl(URL_CODIGO)}>
            {t("acerca.codigo")}
          </button>
          {" · "}
          <button className="enlace" aria-expanded={verTerceros} onClick={() => setVerTerceros(!verTerceros)}>
            {t("acerca.terceros")}
          </button>
        </p>
        <p>
          <button onClick={onBuscar} disabled={buscando} aria-busy={buscando}>
            {buscando ? t("actualizar.buscando") : t("acerca.buscar")}
          </button>
        </p>
        <label className="casilla">
          <input type="checkbox" checked={automatica} onChange={(e) => onAutomatica(e.target.checked)} />
          {t("acerca.automatica")}
        </label>
        {verTerceros && (
          <pre className="avisos" tabIndex={0}>
            {avisos}
          </pre>
        )}
        <div className="botones">
          <button ref={cerrarRef} className="principal" onClick={onCerrar}>
            {t("acerca.cerrar")}
          </button>
        </div>
      </div>
    </div>
  );
}
