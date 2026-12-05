// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { t } from "../i18n";

/** Donde se baja LibreOffice cuando NCS PDF no puede bajarlo (Windows y Linux). */
export const URL_LIBREOFFICE = "https://www.libreoffice.org/download/";

interface Props {
  /** Si NCS PDF puede bajarlo en este sistema; si no, solo se explica cómo instalarlo a mano. */
  puedeDescargar: boolean;
  /** true: bajarlo ahora. */
  onResponder: (bajar: boolean) => void;
}

/**
 * Ofrece bajar LibreOffice (hace falta para convertir documentos de oficina). Nada se baja sin este «sí». Donde no se
 * puede bajar (Windows, Linux), ofrece abrir la página de descarga de libreoffice.org en el navegador.
 */
export function DialogoLibreOffice({ puedeDescargar, onResponder }: Props) {
  const primeroRef = useRef<HTMLButtonElement>(null);
  useEffect(() => primeroRef.current?.focus(), []);
  return (
    <div className="fondo-dialogo">
      <div
        className="dialogo"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="titulo-libreoffice"
        aria-describedby="texto-libreoffice"
        onKeyDown={(e) => e.key === "Escape" && onResponder(false)}
      >
        <h2 id="titulo-libreoffice">{t("convertir.libreoffice.titulo")}</h2>
        <p id="texto-libreoffice">{t(puedeDescargar ? "convertir.libreoffice.texto" : "convertir.libreoffice.manual")}</p>
        <div className="botones">
          {puedeDescargar ? (
            <>
              <button ref={primeroRef} onClick={() => onResponder(false)}>
                {t("convertir.libreoffice.ahoraNo")}
              </button>
              <button className="principal" onClick={() => onResponder(true)}>
                {t("convertir.libreoffice.bajar")}
              </button>
            </>
          ) : (
            <>
              <button ref={primeroRef} onClick={() => onResponder(false)}>
                {t("convertir.libreoffice.ahoraNo")}
              </button>
              <button
                className="principal"
                onClick={() => {
                  openUrl(URL_LIBREOFFICE).catch(() => {});
                  onResponder(false);
                }}
              >
                {t("convertir.libreoffice.irAlSitio")}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
