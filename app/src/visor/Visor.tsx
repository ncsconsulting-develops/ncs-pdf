// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { DocId, PageSize } from "../api";
import { Pagina } from "./Pagina";
import { rangoVisible } from "./rangoVisible";

export const SEPARACION = 12;
const RELLENO = 16;

interface Props {
  id: DocId;
  paginas: PageSize[];
  zoom: number;
  /** Pedido de salto: cambia `seq` para saltar a `pagina` (base 0). */
  salto: { pagina: number; seq: number } | null;
  onPaginaVisible: (pagina: number) => void;
  /** Ancho útil del visor, para «ajustar al ancho». */
  onAncho: (ancho: number) => void;
  /** Capa extra sobre cada página (resaltados de búsqueda). */
  capa?: (pagina: number) => ReactNode;
}

export function Visor({ id, paginas, zoom, salto, onPaginaVisible, onAncho, capa }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState({ top: 0, alto: 800 });
  const altos = useMemo(() => paginas.map((p) => p.height * zoom), [paginas, zoom]);
  const tops = useMemo(() => {
    const t: number[] = [];
    let y = RELLENO;
    for (const a of altos) {
      t.push(y);
      y += a + SEPARACION;
    }
    return t;
  }, [altos]);
  const total = tops.length ? tops[tops.length - 1] + altos[altos.length - 1] + RELLENO : 0;
  const ancho = Math.max(0, ...paginas.map((p) => p.width * zoom)) + RELLENO * 2;
  const { desde, hasta } = rangoVisible(altos, SEPARACION, Math.max(0, scroll.top - RELLENO), scroll.alto, 1);

  // Al cambiar el zoom, mantener la misma página arriba.
  const paginaArriba = useRef(0);
  useLayoutEffect(() => {
    const el = ref.current;
    if (el && tops[paginaArriba.current] !== undefined) el.scrollTop = tops[paginaArriba.current] - RELLENO;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [zoom]);

  useEffect(() => {
    const el = ref.current;
    if (!salto || !el || tops[salto.pagina] === undefined) return;
    el.scrollTop = tops[salto.pagina] - RELLENO;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [salto?.seq]);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const medir = () => {
      setScroll({ top: el.scrollTop, alto: el.clientHeight });
      onAncho(el.clientWidth);
    };
    medir();
    const ro = new ResizeObserver(medir);
    ro.observe(el);
    return () => ro.disconnect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const alDesplazar = () => {
    const el = ref.current!;
    setScroll({ top: el.scrollTop, alto: el.clientHeight });
    // Página actual = la que cruza el tercio superior de la vista.
    const linea = el.scrollTop + el.clientHeight / 3;
    let actual = 0;
    for (let i = 0; i < tops.length && tops[i] <= linea; i++) actual = i;
    let arriba = 0;
    for (let i = 0; i < tops.length && tops[i] <= el.scrollTop + RELLENO; i++) arriba = i;
    paginaArriba.current = arriba;
    onPaginaVisible(actual);
  };

  const montadas = [];
  for (let i = desde; i <= hasta; i++) {
    montadas.push(
      <Pagina
        key={i}
        id={id}
        indice={i}
        ancho={paginas[i].width * zoom}
        alto={altos[i]}
        zoom={zoom}
        estilo={{ top: tops[i] }}
      >
        {capa?.(i)}
      </Pagina>,
    );
  }

  return (
    <div className="visor" ref={ref} onScroll={alDesplazar} tabIndex={0}>
      <div className="visor-lienzo" style={{ height: total, minWidth: ancho }}>
        {montadas}
      </div>
    </div>
  );
}
