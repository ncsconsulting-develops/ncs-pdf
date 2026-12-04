// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useState } from "react";
import { t } from "../i18n";
import { parsearRangos } from "../organizador/rangos";
import { paginasUnicas, type FormatoImagen } from "./archivos";

export interface EleccionImagenes {
  formato: FormatoImagen;
  ppp: number;
  /** Base 0; vacío = todas. */
  paginas: number[];
}

interface Props {
  /** Páginas del documento. */
  total: number;
  onCancelar: () => void;
  onAceptar: (e: EleccionImagenes) => void;
}

const RESOLUCIONES = [72, 150, 300] as const;

/** Opciones para pasar páginas a imágenes: formato, resolución y qué páginas. Después se elige la carpeta. */
export function DialogoImagenes({ total, onCancelar, onAceptar }: Props) {
  const [formato, setFormato] = useState<FormatoImagen>("png");
  const [ppp, setPpp] = useState(150);
  const [todas, setTodas] = useState(true);
  const [rangos, setRangos] = useState("");

  const r = todas ? null : parsearRangos(rangos, total);
  const paginas = r && "grupos" in r ? paginasUnicas(r.grupos) : [];
  const error = r && "error" in r && rangos.trim() ? t(`separar.${r.error}`, { detalle: r.detalle ?? "", total }) : null;
  const valido = todas || paginas.length > 0;
  const n = todas ? total : paginas.length;

  return (
    <div className="fondo-dialogo">
      <form
        className="dialogo"
        role="dialog"
        aria-modal="true"
        aria-labelledby="titulo-imagenes"
        onKeyDown={(e) => e.key === "Escape" && onCancelar()}
        onSubmit={(e) => {
          e.preventDefault();
          if (valido) onAceptar({ formato, ppp, paginas: todas ? [] : paginas });
        }}
      >
        <h2 id="titulo-imagenes">{t("convertir.titulo.imagenes")}</h2>
        <fieldset className="opciones">
          <legend>{t("convertir.imagenes.formato")}</legend>
          {(["png", "jpg"] as const).map((f, i) => (
            <label key={f}>
              <input type="radio" name="formato" checked={formato === f} onChange={() => setFormato(f)} autoFocus={i === 0} />
              {t(`convertir.imagenes.${f}`)}
            </label>
          ))}
        </fieldset>
        <fieldset className="opciones">
          <legend>{t("convertir.imagenes.resolucion")}</legend>
          {RESOLUCIONES.map((v) => (
            <label key={v}>
              <input type="radio" name="ppp" checked={ppp === v} onChange={() => setPpp(v)} />
              {t(`convertir.imagenes.ppp${v}`)}
            </label>
          ))}
        </fieldset>
        <fieldset className="opciones">
          <legend>{t("convertir.imagenes.paginas")}</legend>
          <label>
            <input type="radio" name="paginas" checked={todas} onChange={() => setTodas(true)} />
            {t("convertir.imagenes.todas", { total })}
          </label>
          <label>
            <input type="radio" name="paginas" checked={!todas} onChange={() => setTodas(false)} />
            {t("convertir.imagenes.rango")}
          </label>
          <input
            className="campo-rangos"
            value={rangos}
            placeholder="1-3, 5, 8-"
            aria-label={t("convertir.imagenes.rango")}
            aria-describedby="ayuda-rangos-imagenes"
            aria-invalid={!!error}
            onFocus={() => setTodas(false)}
            onChange={(e) => setRangos(e.target.value)}
          />
          <small id="ayuda-rangos-imagenes" className="tenue">{t("convertir.imagenes.rangoAyuda")}</small>
        </fieldset>
        <p className={error ? "aviso-error" : "tenue"} role={error ? "alert" : undefined}>
          {error ?? (valido ? (n === 1 ? t("convertir.imagenes.resumenUna") : t("convertir.imagenes.resumen", { n })) : "")}
        </p>
        <div className="botones">
          <button type="button" onClick={onCancelar}>
            {t("convertir.imagenes.cancelar")}
          </button>
          <button type="submit" className="principal" disabled={!valido}>
            {t("convertir.imagenes.elegirCarpeta")}
          </button>
        </div>
      </form>
    </div>
  );
}
