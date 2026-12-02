// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { t } from "../i18n";

interface Props {
  haySeleccion: boolean;
  hayPaginas: boolean;
  puedeDeshacer: boolean;
  puedeRehacer: boolean;
  seleccionadas: number;
  total: number;
  onRotar: (grados: 90 | -90) => void;
  onBorrar: () => void;
  onExtraer: () => void;
  onInsertar?: () => void;
  onSeparar?: () => void;
  onDeshacer: () => void;
  onRehacer: () => void;
  onGuardar: () => void;
}

export function BarraOrganizar(p: Props) {
  const boton = (texto: string, ayuda: string, onClick: () => void, activo = true) => (
    <button onClick={onClick} disabled={!activo} title={ayuda} aria-label={ayuda}>
      {texto}
    </button>
  );
  return (
    <div className="barra-organizar" role="toolbar" aria-label={t("organizar.barra")}>
      {boton("↺", t("organizar.rotarIzq"), () => p.onRotar(-90), p.haySeleccion)}
      {boton("↻", t("organizar.rotarDer"), () => p.onRotar(90), p.haySeleccion)}
      {boton(t("organizar.borrarCorto"), t("organizar.borrar"), p.onBorrar, p.haySeleccion)}
      <span className="separador" aria-hidden="true" />
      {p.onInsertar && boton(t("organizar.insertarCorto"), t("organizar.insertar"), p.onInsertar)}
      {boton(t("organizar.extraerCorto"), t("organizar.extraer"), p.onExtraer, p.haySeleccion)}
      {p.onSeparar && boton(t("organizar.separarCorto"), t("organizar.separar"), p.onSeparar, p.hayPaginas)}
      <span className="separador" aria-hidden="true" />
      {boton("↶", t("organizar.deshacer"), p.onDeshacer, p.puedeDeshacer)}
      {boton("↷", t("organizar.rehacer"), p.onRehacer, p.puedeRehacer)}
      <span className="org-estado tenue" aria-live="polite">
        {p.seleccionadas > 0 ? t("organizar.seleccionadas", { n: p.seleccionadas, total: p.total }) : t("organizar.total", { total: p.total })}
      </span>
      <button className="principal" onClick={p.onGuardar} disabled={!p.hayPaginas}>
        {t("organizar.guardar")}
      </button>
    </div>
  );
}
