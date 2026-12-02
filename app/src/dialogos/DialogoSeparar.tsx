// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useState } from "react";
import { t } from "../i18n";
import { cadaN, cadaPagina, parsearRangos } from "../organizador/rangos";

interface Props {
  /** Páginas de la receta actual. */
  total: number;
  onCancelar: () => void;
  /** Grupos de posiciones (base 0) de la receta: uno por archivo. */
  onSeparar: (grupos: number[][]) => void;
}

type Modo = "cada" | "cadaN" | "rangos";

/** Calcula los grupos o el mensaje de error para el modo elegido. */
export function gruposPara(modo: Modo, n: string, rangos: string, total: number): { grupos: number[][] } | { error: string } {
  if (modo === "cada") return { grupos: cadaPagina(total) };
  if (modo === "cadaN") {
    const k = Number(n);
    const grupos = cadaN(total, k);
    return grupos.length ? { grupos } : { error: t("separar.nInvalido") };
  }
  const r = parsearRangos(rangos, total);
  if ("error" in r) return { error: t(`separar.${r.error}`, { detalle: r.detalle ?? "", total }) };
  return r;
}

export function DialogoSeparar({ total, onCancelar, onSeparar }: Props) {
  const [modo, setModo] = useState<Modo>("cada");
  const [n, setN] = useState("10");
  const [rangos, setRangos] = useState("");
  const r = gruposPara(modo, n, rangos, total);
  const error = "error" in r && !(modo === "rangos" && !rangos.trim()) ? r.error : null;

  return (
    <div className="fondo-dialogo">
      <form
        className="dialogo"
        role="dialog"
        aria-modal="true"
        aria-labelledby="titulo-separar"
        onKeyDown={(e) => e.key === "Escape" && onCancelar()}
        onSubmit={(e) => {
          e.preventDefault();
          if ("grupos" in r) onSeparar(r.grupos);
        }}
      >
        <h2 id="titulo-separar">{t("separar.titulo")}</h2>
        <fieldset className="opciones">
          <label>
            <input type="radio" name="modo" checked={modo === "cada"} onChange={() => setModo("cada")} autoFocus />
            {t("separar.cada")}
          </label>
          <label>
            <input type="radio" name="modo" checked={modo === "cadaN"} onChange={() => setModo("cadaN")} />
            {t("separar.cadaN")}
            <input
              className="campo-numero"
              inputMode="numeric"
              value={n}
              aria-label={t("separar.cadaNSufijo")}
              onFocus={() => setModo("cadaN")}
              onChange={(e) => setN(e.target.value)}
            />
            {t("separar.cadaNSufijo")}
          </label>
          <label>
            <input type="radio" name="modo" checked={modo === "rangos"} onChange={() => setModo("rangos")} />
            {t("separar.rangos")}
          </label>
          <input
            className="campo-rangos"
            value={rangos}
            placeholder="1-3, 5, 8-"
            aria-label={t("separar.rangos")}
            aria-describedby="ayuda-rangos"
            aria-invalid={modo === "rangos" && !!error}
            onFocus={() => setModo("rangos")}
            onChange={(e) => setRangos(e.target.value)}
          />
          <small id="ayuda-rangos" className="tenue">{t("separar.rangosAyuda")}</small>
        </fieldset>
        <p className={error ? "aviso-error" : "tenue"} role={error ? "alert" : undefined}>
          {error ?? ("grupos" in r ? t("separar.resumen", { n: r.grupos.length }) : "")}
        </p>
        <div className="botones">
          <button type="button" onClick={onCancelar}>
            {t("separar.cancelar")}
          </button>
          <button type="submit" className="principal" disabled={!("grupos" in r)}>
            {t("separar.elegirCarpeta")}
          </button>
        </div>
      </form>
    </div>
  );
}
