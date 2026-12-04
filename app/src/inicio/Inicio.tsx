// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { t } from "../i18n";
import { GRUPOS, grupoProximamente, type IdHerramienta } from "./herramientas";
import { Icono } from "./Iconos";

interface Props {
  recientes: string[];
  onHerramienta: (id: IdHerramienta) => void;
  /** Herramientas que no se pueden usar ahora (p. ej., las de convertir mientras corre una conversión). */
  desactivadas?: IdHerramienta[];
  onAbrirReciente: (ruta: string) => void;
  onQuitarReciente: (ruta: string) => void;
  onVaciarRecientes: () => void;
}

const partes = (ruta: string) => {
  const i = Math.max(ruta.lastIndexOf("/"), ruta.lastIndexOf("\\"));
  const carpeta = ruta.slice(0, i);
  const casa = carpeta.match(/^\/Users\/[^/]+/)?.[0];
  return { nombre: ruta.slice(i + 1), carpeta: casa ? "~" + carpeta.slice(casa.length) : carpeta };
};

/** Pantalla de inicio: las herramientas agrupadas por tarea y los archivos recientes. */
export function Inicio({ recientes, onHerramienta, desactivadas = [], onAbrirReciente, onQuitarReciente, onVaciarRecientes }: Props) {
  return (
    <div className="inicio">
      <section className="inicio-herramientas" aria-labelledby="inicio-titulo">
        <h1 id="inicio-titulo">{t("inicio.titulo")}</h1>
        {GRUPOS.map((g) => (
          <div key={g.id} className={"inicio-grupo" + (grupoProximamente(g) ? " inicio-proximamente" : "")} role="group" aria-labelledby={`grupo-${g.id}`}>
            <h2 id={`grupo-${g.id}`}>
              {t(`inicio.grupos.${g.id}`)}
              {grupoProximamente(g) && <span className="inicio-insignia">{t("inicio.proximamente")}</span>}
            </h2>
            <div className="inicio-fichas">
              {g.herramientas.map((h) => (
                <button
                  key={h.id}
                  className={"inicio-ficha" + (h.proximamente ? " inicio-ficha-proximamente" : "")}
                  disabled={h.proximamente || desactivadas.includes(h.id)}
                  onClick={() => onHerramienta(h.id)}
                  aria-describedby={`texto-${h.id}`}
                >
                  <span className="inicio-icono">
                    <Icono id={h.id} />
                  </span>
                  <span className="inicio-ficha-textos">
                    <span className="inicio-ficha-titulo">
                      {t(`inicio.herramientas.${h.id}.titulo`)}
                      {h.proximamente && !grupoProximamente(g) && <span className="inicio-insignia">{t("inicio.proximamente")}</span>}
                    </span>
                    <span id={`texto-${h.id}`} className="inicio-ficha-texto">
                      {t(`inicio.herramientas.${h.id}.texto`)}
                    </span>
                  </span>
                </button>
              ))}
            </div>
          </div>
        ))}
      </section>

      <aside className="inicio-recientes" aria-labelledby="recientes-titulo">
        <div className="inicio-recientes-cabecera">
          <h2 id="recientes-titulo">{t("inicio.recientes")}</h2>
          {recientes.length > 0 && (
            <button className="enlace" onClick={onVaciarRecientes}>
              {t("inicio.limpiar")}
            </button>
          )}
        </div>
        {recientes.length === 0 ? (
          <p className="tenue inicio-sin-recientes">{t("inicio.sinRecientes")}</p>
        ) : (
          <ul>
            {recientes.map((ruta) => {
              const { nombre, carpeta } = partes(ruta);
              return (
                <li key={ruta}>
                  <button className="inicio-reciente" onClick={() => onAbrirReciente(ruta)} title={ruta}>
                    <span className="inicio-reciente-nombre">{nombre}</span>
                    <span className="inicio-reciente-carpeta">{carpeta}</span>
                  </button>
                  <button className="inicio-quitar" onClick={() => onQuitarReciente(ruta)} aria-label={t("inicio.quitar", { nombre })}>
                    ×
                  </button>
                </li>
              );
            })}
          </ul>
        )}
        <p className="inicio-nota tenue">
          {t("inicio.soltar")}
          <br />
          {t("inicio.privacidad")}
        </p>
      </aside>
    </div>
  );
}
