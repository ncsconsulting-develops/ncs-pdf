// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useState } from "react";
import { urlVistaImagen } from "../api";
import { t } from "../i18n";

interface Props {
  ruta: string;
  onGuardar: (nombre: string, quitarFondo: boolean) => Promise<void>;
  onCancelar: () => void;
}

/** Importar una firma escaneada o un timbre: vista previa, quitar el fondo blanco y nombre. */
export function DialogoImportar({ ruta, onGuardar, onCancelar }: Props) {
  const archivo = ruta.split(/[\\/]/).pop() ?? ruta;
  // Un JPG casi siempre es una foto o un escaneo con fondo blanco; un PNG suele traer transparencia.
  const [quitarFondo, setQuitarFondo] = useState(/\.jpe?g$/i.test(archivo));
  const [nombre, setNombre] = useState(archivo.replace(/\.(png|jpe?g)$/i, ""));
  const [fallo, setFallo] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [guardando, setGuardando] = useState(false);
  return (
    <div className="fondo-dialogo">
      <form
        className="dialogo dialogo-firma"
        role="dialog"
        aria-modal="true"
        aria-labelledby="titulo-importar"
        onKeyDown={(e) => e.key === "Escape" && onCancelar()}
        onSubmit={async (e) => {
          e.preventDefault();
          setGuardando(true);
          try {
            await onGuardar(nombre, quitarFondo);
          } catch (err) {
            setError(String(err));
            setGuardando(false);
          }
        }}
      >
        <h2 id="titulo-importar">{t("firmar.importarTitulo")}</h2>
        <div className="vista-imagen">
          {fallo ? (
            <p className="aviso-error" role="alert">
              {t("firmar.errorImagen")}
            </p>
          ) : (
            <img src={urlVistaImagen(ruta, quitarFondo)} alt={t("firmar.vistaPrevia")} onError={() => setFallo(true)} onLoad={() => setFallo(false)} />
          )}
        </div>
        <label className="casilla">
          <input type="checkbox" checked={quitarFondo} onChange={(e) => setQuitarFondo(e.currentTarget.checked)} />
          {t("firmar.quitarFondo")}
        </label>
        <label>
          {t("firmar.nombre")}
          <input value={nombre} onChange={(e) => setNombre(e.currentTarget.value)} maxLength={80} autoFocus />
        </label>
        {error && (
          <p className="aviso-error" role="alert">
            {error}
          </p>
        )}
        <div className="botones">
          <button type="button" onClick={onCancelar}>
            {t("firmar.cancelar")}
          </button>
          <button type="submit" className="principal" disabled={fallo || guardando}>
            {t("firmar.guardar")}
          </button>
        </div>
      </form>
    </div>
  );
}
