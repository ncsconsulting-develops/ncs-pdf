// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useState } from "react";
import type { OutlineItem } from "../api";

interface Props {
  items: OutlineItem[];
  onIr: (pagina: number) => void;
}

function Nodo({ item, onIr }: { item: OutlineItem; onIr: (p: number) => void }) {
  const [abierto, setAbierto] = useState(false);
  const hijos = item.children.length > 0;
  return (
    <li role="treeitem" aria-expanded={hijos ? abierto : undefined}>
      <div className="indice-fila">
        {hijos ? (
          <button className="indice-plegar" onClick={() => setAbierto(!abierto)} aria-hidden="true" tabIndex={-1}>
            {abierto ? "▾" : "▸"}
          </button>
        ) : (
          <span className="indice-plegar" />
        )}
        <button
          className="indice-titulo"
          disabled={item.page == null}
          onClick={() => item.page != null && onIr(item.page)}
          onKeyDown={(e) => {
            if (hijos && e.key === "ArrowRight") setAbierto(true);
            if (hijos && e.key === "ArrowLeft") setAbierto(false);
          }}
        >
          {item.title}
        </button>
      </div>
      {hijos && abierto && (
        <ul role="group">
          {item.children.map((h, i) => (
            <Nodo key={i} item={h} onIr={onIr} />
          ))}
        </ul>
      )}
    </li>
  );
}

export function PanelIndice({ items, onIr }: Props) {
  return (
    <ul className="indice" role="tree">
      {items.map((it, i) => (
        <Nodo key={i} item={it} onIr={onIr} />
      ))}
    </ul>
  );
}
