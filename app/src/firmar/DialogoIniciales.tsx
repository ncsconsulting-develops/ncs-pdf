// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useState } from "react";
import { urlFirma, type FirmaGuardada } from "../api";
import { t } from "../i18n";
import { ANCHO_INICIALES, ESQUINAS, paginasIniciales, type Esquina } from "./iniciales";

/** Puntos PDF por milímetro. */
const PT_POR_MM = 72 / 25.4;

interface Props {
  biblioteca: FirmaGuardada[];
  /** La firma elegida en el panel (se ofrece primero). */
  elegida: string | null;
  total: number;
  onCancelar: () => void;
  onColocar: (r: { firma: FirmaGuardada; paginas: number[]; esquina: Esquina; ancho: number }) => void;
}

/** «Iniciales en cada hoja»: qué firma, en qué páginas, en qué esquina y de qué tamaño. */
export function DialogoIniciales({ biblioteca, elegida, total, onCancelar, onColocar }: Props) {
  const [firma, setFirma] = useState(elegida ?? biblioteca[0]?.id ?? "");
  const [modo, setModo] = useState<"todas" | "rango">("todas");
  const [rango, setRango] = useState("");
  const [esquina, setEsquina] = useState<Esquina>("abajoDerecha");
  const [mm, setMm] = useState(String(Math.round(ANCHO_INICIALES / PT_POR_MM)));
  const r = paginasIniciales(modo, rango, total);
  const ancho = Number(mm);
  const anchoOk = ancho >= 5 && ancho <= 200;
  const f = biblioteca.find((x) => x.id === firma);
  const error =
    "error" in r && !(modo === "rango" && !rango.trim())
      ? t(`separar.${r.error}`, { detalle: r.detalle ?? "", total })
      : !anchoOk
        ? t("firmar.iniciales.anchoInvalido")
        : null;
  const listo = !!f && "paginas" in r && r.paginas.length > 0 && anchoOk;

  return (
    <div className="fondo-dialogo">
      <form
        className="dialogo"
        role="dialog"
        aria-modal="true"
        aria-labelledby="titulo-iniciales"
        onKeyDown={(e) => e.key === "Escape" && onCancelar()}
        onSubmit={(e) => {
          e.preventDefault();
          if (listo && f && "paginas" in r) onColocar({ firma: f, paginas: r.paginas, esquina, ancho: ancho * PT_POR_MM });
        }}
      >
        <h2 id="titulo-iniciales">{t("firmar.iniciales.titulo")}</h2>
        <p className="tenue">{t("firmar.iniciales.ayuda")}</p>
        <fieldset className="opciones">
          <legend>{t("firmar.iniciales.firma")}</legend>
          <div className="iniciales-firmas" role="radiogroup" aria-label={t("firmar.iniciales.firma")}>
            {biblioteca.map((b) => (
              <label key={b.id} className="iniciales-firma" title={b.nombre}>
                <input type="radio" name="firma" checked={firma === b.id} onChange={() => setFirma(b.id)} aria-label={b.nombre} />
                <img src={urlFirma(b.id)} alt="" />
              </label>
            ))}
          </div>
        </fieldset>
        <fieldset className="opciones">
          <legend>{t("firmar.iniciales.paginas")}</legend>
          <label>
            <input type="radio" name="paginas" checked={modo === "todas"} onChange={() => setModo("todas")} autoFocus />
            {t("firmar.iniciales.todas", { total })}
          </label>
          <label>
            <input type="radio" name="paginas" checked={modo === "rango"} onChange={() => setModo("rango")} />
            {t("firmar.iniciales.rango")}
          </label>
          <input
            className="campo-rangos"
            value={rango}
            placeholder="1-3, 5, 8-"
            aria-label={t("firmar.iniciales.rango")}
            aria-invalid={modo === "rango" && "error" in r && !!rango.trim()}
            onFocus={() => setModo("rango")}
            onChange={(e) => setRango(e.target.value)}
          />
        </fieldset>
        <div className="opciones iniciales-fila">
          <label>
            {t("firmar.iniciales.esquina")}
            <select value={esquina} onChange={(e) => setEsquina(e.currentTarget.value as Esquina)}>
              {ESQUINAS.map((x) => (
                <option key={x} value={x}>
                  {t(`firmar.iniciales.esquinas.${x}`)}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t("firmar.ancho")}
            <input className="campo-numero" type="number" min={5} max={200} value={mm} onChange={(e) => setMm(e.currentTarget.value)} />
            {t("firmar.mm")}
          </label>
        </div>
        <p className={error ? "aviso-error" : "tenue"} role={error ? "alert" : undefined}>
          {error ?? ("paginas" in r ? t("firmar.iniciales.resumen", { n: r.paginas.length }) : "")}
        </p>
        <div className="botones">
          <button type="button" onClick={onCancelar}>
            {t("firmar.cancelar")}
          </button>
          <button type="submit" className="principal" disabled={!listo}>
            {t("firmar.iniciales.colocar")}
          </button>
        </div>
      </form>
    </div>
  );
}
