// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { EstadoFirma } from "../api";
import { t } from "../i18n";
import { resumenEstado, type Resumen } from "./digital";

const fechaHora = (iso: string | null) => (iso ? iso.replace("T", " ").replace(/Z$/, " UTC") : "—");

function Firma({ e, onIrAPagina }: { e: EstadoFirma; onIrAPagina: (n: number) => void }) {
  const r = resumenEstado(e);
  const nombre = e.sello_documento ? t("digital.selloDocumento") : (e.firmante?.nombre ?? e.nombre_declarado ?? t("digital.desconocido"));
  return (
    <li className={`firma-digital ${r}`}>
      <div className="firma-digital-cabecera">
        <span className={`insignia ${r}`}>{t(`digital.${r}`)}</span>
        <strong>{nombre}</strong>
      </div>
      <ul className="firma-digital-detalle">
        {e.firmante && <li>{t("digital.emisor")}: {e.firmante.emisor}</li>}
        {!e.sello_documento && <li>{t("digital.horaDeclarada")}: {fechaHora(e.hora_declarada)}</li>}
        {e.hora_sello && <li>{t("digital.horaSello")}: {fechaHora(e.hora_sello)}</li>}
        {e.sello_valido === false && <li className="mal">{t("digital.selloInvalido")}</li>}
        <li className={e.integridad === "intacta" ? "" : "mal"}>{t(`digital.${e.integridad}`)}</li>
        {e.cubre_todo && <li>{t("digital.cubreTodo")}</li>}
        {e.firmas_despues > 0 && <li>{t("digital.firmasDespues", { n: e.firmas_despues })}</li>}
        {e.validacion_despues > 0 && <li>{t("digital.validacionDespues")}</li>}
        {e.otros_cambios_despues > 0 && <li className="regular">{t("digital.otrosCambios", { n: e.otros_cambios_despues })}</li>}
        <li className={e.confianza.estado === "confiable" ? "" : "regular"}>
          {e.confianza.estado === "no_confiable" ? t("digital.noConfiable", { detalle: e.confianza.detalle }) : t(e.confianza.estado === "confiable" ? "digital.confiable" : "digital.noComprobada")}
        </li>
        <li>{e.nivel ? t("digital.nivel", { nivel: e.nivel }) : t("digital.noPades", { tipo: e.sub_filter || "?" })}</li>
        {e.pagina != null && e.visible && (
          <li>
            <button className="enlace" onClick={() => onIrAPagina(e.pagina!)}>{t("digital.pagina", { n: e.pagina + 1 })}</button>
          </li>
        )}
      </ul>
    </li>
  );
}

/** Panel con las firmas digitales del documento y su estado. */
export function PanelFirmasDigitales({ estados, onCerrar, onIrAPagina }: { estados: EstadoFirma[] | null; onCerrar: () => void; onIrAPagina: (n: number) => void }) {
  return (
    <aside className="panel-digital" aria-labelledby="panel-digital-titulo">
      <div className="panel-firmas-cabecera panel-digital-cabecera">
        <h2 id="panel-digital-titulo">{t("digital.panelTitulo")}</h2>
        <button onClick={onCerrar} aria-label={t("digital.cerrarPanel")}>×</button>
      </div>
      <div className="panel-firmas-cuerpo">
        {estados === null && <p className="tenue" role="status">{t("digital.verificando")}</p>}
        {estados?.length === 0 && <p className="tenue">{t("digital.panelVacio")}</p>}
        {!!estados?.length && (
          <ul className="firmas-digitales">
            {estados.map((e) => <Firma key={e.campo} e={e} onIrAPagina={onIrAPagina} />)}
          </ul>
        )}
        <p className="tenue nota">{t("digital.adobe")}</p>
      </div>
    </aside>
  );
}

/** Resumen de todas las firmas: la peor de ellas. */
export function resumenGeneral(estados: EstadoFirma[]): Resumen {
  const rs = estados.map(resumenEstado);
  return rs.includes("invalida") ? "invalida" : rs.includes("advertencia") ? "advertencia" : "valida";
}

/** Banda que avisa que el documento abierto está firmado digitalmente. */
export function AvisoFirmado({ estados, onVer }: { estados: EstadoFirma[] | null; onVer: () => void }) {
  const r = estados?.length ? resumenGeneral(estados) : null;
  const texto = { valida: "digital.bandaValidas", advertencia: "digital.bandaAdvertencia", invalida: "digital.bandaInvalida" };
  return (
    <div className={`aviso-firmar aviso-firmado ${r ?? ""}`} role="status">
      <span>
        {t("digital.banda", { n: estados?.length ?? 1 })} {r ? t(texto[r]) : t("digital.verificando")}
      </span>
      <button onClick={onVer}>{t("digital.verFirmas")}</button>
    </div>
  );
}
