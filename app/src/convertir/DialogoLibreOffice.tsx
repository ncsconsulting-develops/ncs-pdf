// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef } from "react";
import { t } from "../i18n";

interface Props {
  /** Si NCS PDF puede bajarlo en este sistema; si no, solo se explica cómo instalarlo a mano. */
  puedeDescargar: boolean;
  /** true: bajarlo ahora. */
  onResponder: (bajar: boolean) => void;
}

/** Ofrece bajar LibreOffice (hace falta para convertir documentos de oficina). Nada se baja sin este «sí». */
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
            <button ref={primeroRef} className="principal" onClick={() => onResponder(false)}>
              {t("convertir.libreoffice.entendido")}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
