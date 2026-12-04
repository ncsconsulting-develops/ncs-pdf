// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef, useState } from "react";
import { t } from "../i18n";
import { cajaDibujo } from "./recorte";

/** Tamaño del lienzo en píxeles CSS (se dibuja a la densidad de la pantalla). */
const ANCHO = 560;
const ALTO = 200;
const TINTAS = { negro: "#111111", azul: "#1a3d9c" } as const;

interface Props {
  onGuardar: (nombre: string, png: Uint8Array) => Promise<void>;
  onCancelar: () => void;
}

/** Diálogo para dibujar una firma con el mouse o el trackpad. */
export function DialogoDibujar({ onGuardar, onCancelar }: Props) {
  const lienzo = useRef<HTMLCanvasElement>(null);
  const [tinta, setTinta] = useState<keyof typeof TINTAS>("negro");
  const [nombre, setNombre] = useState(t("firmar.nombreFirma"));
  const [vacio, setVacio] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [guardando, setGuardando] = useState(false);
  const puntos = useRef<Array<{ x: number; y: number }>>([]);
  const dpr = window.devicePixelRatio || 1;

  useEffect(() => {
    const c = lienzo.current!;
    c.width = ANCHO * dpr;
    c.height = ALTO * dpr;
  }, [dpr]);

  const ctx = () => {
    const c = lienzo.current!.getContext("2d")!;
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.lineCap = "round";
    c.lineJoin = "round";
    c.strokeStyle = TINTAS[tinta];
    c.fillStyle = TINTAS[tinta];
    c.lineWidth = 2.6;
    return c;
  };
  const punto = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };

  return (
    <div className="fondo-dialogo">
      <form
        className="dialogo dialogo-firma"
        role="dialog"
        aria-modal="true"
        aria-labelledby="titulo-dibujar"
        onKeyDown={(e) => e.key === "Escape" && onCancelar()}
        onSubmit={async (e) => {
          e.preventDefault();
          const c = lienzo.current!;
          const datos = c.getContext("2d")!.getImageData(0, 0, c.width, c.height).data;
          const caja = cajaDibujo(datos, c.width, c.height, Math.round(4 * dpr));
          if (!caja) return setError(t("firmar.dibujoVacio"));
          const recorte = document.createElement("canvas");
          recorte.width = caja.ancho;
          recorte.height = caja.alto;
          recorte.getContext("2d")!.drawImage(c, caja.x, caja.y, caja.ancho, caja.alto, 0, 0, caja.ancho, caja.alto);
          const blob = await new Promise<Blob | null>((r) => recorte.toBlob(r, "image/png"));
          if (!blob) return setError(t("firmar.dibujoVacio"));
          setGuardando(true);
          try {
            await onGuardar(nombre, new Uint8Array(await blob.arrayBuffer()));
          } catch (err) {
            setError(String(err));
            setGuardando(false);
          }
        }}
      >
        <h2 id="titulo-dibujar">{t("firmar.dibujarTitulo")}</h2>
        <p className="tenue">{t("firmar.dibujarAyuda")}</p>
        <canvas
          ref={lienzo}
          className="lienzo-firma"
          style={{ width: ANCHO, height: ALTO }}
          aria-label={t("firmar.lienzo")}
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            const p = punto(e);
            puntos.current = [p];
            const c = ctx();
            c.beginPath();
            c.arc(p.x, p.y, 1.3, 0, Math.PI * 2);
            c.fill();
            setVacio(false);
            setError(null);
          }}
          onPointerMove={(e) => {
            if (!puntos.current.length || !(e.buttons & 1)) return;
            const p = punto(e);
            const pts = puntos.current;
            const ant = pts[pts.length - 1];
            // Curva por los puntos medios: trazo suave aunque el puntero salte.
            const c = ctx();
            const antAnt = pts[pts.length - 2] ?? ant;
            c.beginPath();
            c.moveTo((antAnt.x + ant.x) / 2, (antAnt.y + ant.y) / 2);
            c.quadraticCurveTo(ant.x, ant.y, (ant.x + p.x) / 2, (ant.y + p.y) / 2);
            c.stroke();
            pts.push(p);
          }}
          onPointerUp={() => (puntos.current = [])}
          onPointerCancel={() => (puntos.current = [])}
        />
        <div className="dialogo-firma-fila">
          <fieldset className="tintas">
            <legend className="solo-lector">{t("firmar.color")}</legend>
            {(Object.keys(TINTAS) as Array<keyof typeof TINTAS>).map((k) => (
              <label key={k}>
                <input type="radio" name="tinta" checked={tinta === k} onChange={() => setTinta(k)} />
                <span className="muestra-tinta" style={{ background: TINTAS[k] }} aria-hidden="true" />
                {t(`firmar.${k}`)}
              </label>
            ))}
          </fieldset>
          <button
            type="button"
            disabled={vacio}
            onClick={() => {
              const c = lienzo.current!;
              c.getContext("2d")!.clearRect(0, 0, c.width, c.height);
              setVacio(true);
            }}
          >
            {t("firmar.limpiar")}
          </button>
        </div>
        <label>
          {t("firmar.nombre")}
          <input value={nombre} onChange={(e) => setNombre(e.currentTarget.value)} maxLength={80} />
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
          <button type="submit" className="principal" disabled={vacio || guardando}>
            {t("firmar.guardar")}
          </button>
        </div>
      </form>
    </div>
  );
}
