// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useMemo, useRef, useState } from "react";
import { urlPagina, type DocId, type PageSize } from "../api";
import { t } from "../i18n";
import { rangoVisible } from "./rangoVisible";
import { escalaReal } from "./zoom";

const ANCHO = 120;
const SEP = 34; // hueco + número de página

interface Props {
  id: DocId;
  paginas: PageSize[];
  actual: number;
  onIr: (pagina: number) => void;
}

export function Miniaturas({ id, paginas, actual, onIr }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState({ top: 0, alto: 600 });
  const escalas = useMemo(() => paginas.map((p) => ANCHO / p.width), [paginas]);
  const altos = useMemo(() => paginas.map((p, i) => p.height * escalas[i]), [paginas, escalas]);
  const tops = useMemo(() => {
    let y = 8;
    return altos.map((a) => {
      const t0 = y;
      y += a + SEP;
      return t0;
    });
  }, [altos]);
  const total = tops.length ? tops[tops.length - 1] + altos[altos.length - 1] + SEP : 0;
  const { desde, hasta } = rangoVisible(altos, SEP, scroll.top, scroll.alto, 2);

  // Mantener la miniatura actual a la vista.
  useEffect(() => {
    const el = ref.current;
    if (!el || tops[actual] === undefined) return;
    if (tops[actual] < el.scrollTop || tops[actual] + altos[actual] > el.scrollTop + el.clientHeight) {
      el.scrollTop = tops[actual] - 8;
    }
  }, [actual, tops, altos]);

  const dpr = window.devicePixelRatio || 1;
  const items = [];
  for (let i = desde; i <= hasta; i++) {
    items.push(
      <button
        key={i}
        className={"miniatura" + (i === actual ? " miniatura-actual" : "")}
        style={{ top: tops[i], height: altos[i] + SEP - 8 }}
        onClick={() => onIr(i)}
        aria-label={t("lateral.paginaN", { n: i + 1 })}
        aria-current={i === actual ? "page" : undefined}
      >
        <img src={urlPagina(id, i, escalaReal(escalas[i], dpr))} width={ANCHO} height={altos[i]} alt="" draggable={false} />
        <span>{i + 1}</span>
      </button>,
    );
  }
  return (
    <div className="miniaturas" ref={ref} onScroll={(e) => setScroll({ top: e.currentTarget.scrollTop, alto: e.currentTarget.clientHeight })}>
      <div style={{ height: total, position: "relative" }}>{items}</div>
    </div>
  );
}
