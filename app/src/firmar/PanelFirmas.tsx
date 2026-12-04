// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useState } from "react";
import { urlFirma, type FirmaGuardada, type LugarFirma } from "../api";
import { t } from "../i18n";

interface Props {
  biblioteca: FirmaGuardada[];
  activa: string | null;
  lugares: LugarFirma[] | null;
  /** Mientras se buscan lugares en el resto del documento: cuántas páginas van. */
  buscando?: { hechas: number; total: number } | null;
  onElegir: (id: string) => void;
  onRenombrar: (id: string, nombre: string) => void;
  onBorrar: (f: FirmaGuardada) => void;
  onDibujar: () => void;
  onImportar: () => void;
  onIrALugar: (l: LugarFirma) => void;
}

/** Panel lateral del modo Firmar: biblioteca de firmas y timbres, y lugares detectados. */
export function PanelFirmas(p: Props) {
  const [editando, setEditando] = useState<string | null>(null);
  return (
    <aside className="lateral panel-firmas" aria-labelledby="panel-firmas-titulo">
      <div className="panel-firmas-cabecera">
        <h2 id="panel-firmas-titulo">{t("firmar.panel")}</h2>
        <div className="panel-firmas-acciones">
          <button onClick={p.onDibujar}>{t("cinta.herramientas.dibujar.nombre")}</button>
          <button onClick={p.onImportar}>{t("cinta.herramientas.importar.nombre")}</button>
        </div>
      </div>
      <div className="panel-firmas-cuerpo">
        {p.biblioteca.length === 0 ? (
          <p className="tenue panel-firmas-vacia">{t("firmar.vacia")}</p>
        ) : (
          <ul className="biblioteca" role="listbox" aria-label={t("firmar.panel")}>
            {p.biblioteca.map((f) => (
              <li key={f.id} role="option" aria-selected={f.id === p.activa}>
                <button className="biblioteca-firma" onClick={() => p.onElegir(f.id)} aria-label={t("firmar.elegir", { nombre: f.nombre })}>
                  <span className="biblioteca-imagen">
                    <img src={urlFirma(f.id)} alt="" />
                  </span>
                </button>
                {editando === f.id ? (
                  <form
                    className="biblioteca-renombrar"
                    onSubmit={(e) => {
                      e.preventDefault();
                      const nombre = new FormData(e.currentTarget).get("nombre");
                      if (typeof nombre === "string") p.onRenombrar(f.id, nombre);
                      setEditando(null);
                    }}
                  >
                    <input
                      name="nombre"
                      defaultValue={f.nombre}
                      autoFocus
                      aria-label={t("firmar.renombrarCampo", { nombre: f.nombre })}
                      onKeyDown={(e) => e.key === "Escape" && setEditando(null)}
                      onBlur={(e) => e.currentTarget.form?.requestSubmit()}
                    />
                  </form>
                ) : (
                  <div className="biblioteca-pie">
                    <span className="biblioteca-nombre" title={f.nombre}>
                      {f.nombre}
                    </span>
                    <button className="enlace" onClick={() => setEditando(f.id)}>
                      {t("firmar.renombrar")}
                    </button>
                    <button className="enlace" onClick={() => p.onBorrar(f)}>
                      {t("firmar.borrar")}
                    </button>
                  </div>
                )}
              </li>
            ))}
          </ul>
        )}
        {p.lugares && (
          <section className="panel-lugares" aria-labelledby="lugares-titulo">
            <h3 id="lugares-titulo">{t("firmar.lugaresTitulo")}</h3>
            {p.buscando && (
              <p className="tenue" aria-live="off">
                {t("firmar.lugaresBuscando", { n: p.buscando.hechas, total: p.buscando.total })}
              </p>
            )}
            {p.lugares.length === 0 && !p.buscando ? (
              <p className="tenue">{t("firmar.lugaresNinguno")}</p>
            ) : (
              <ul>
                {p.lugares.map((l, i) => (
                  <li key={i}>
                    <button className="enlace" onClick={() => p.onIrALugar(l)}>
                      {t("firmar.lugarN", { pagina: l.pagina + 1, etiqueta: l.etiqueta || t("firmar.lugarCampo") })}
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>
        )}
      </div>
    </aside>
  );
}
