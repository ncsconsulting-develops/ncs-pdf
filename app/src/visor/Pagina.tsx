// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useState, type CSSProperties, type ReactNode } from "react";
import { urlPagina, type DocId } from "../api";
import { t } from "../i18n";
import { escalaReal } from "./zoom";

interface Props {
  id: DocId;
  indice: number;
  ancho: number;
  alto: number;
  zoom: number;
  estilo: CSSProperties;
  children?: ReactNode;
}

/** Una página: hueco del tamaño final, imagen del motor encima cuando llega. */
export function Pagina({ id, indice, ancho, alto, zoom, estilo, children }: Props) {
  const src = urlPagina(id, indice, escalaReal(zoom, window.devicePixelRatio || 1));
  const [cargada, setCargada] = useState<string | null>(null);
  return (
    <div
      className={"pagina" + (cargada === src ? "" : " pagina-cargando")}
      style={{ ...estilo, width: ancho, height: alto }}
      aria-label={t("lateral.paginaN", { n: indice + 1 })}
    >
      <img src={src} width={ancho} height={alto} alt="" draggable={false} onLoad={() => setCargada(src)} />
      {children}
    </div>
  );
}
