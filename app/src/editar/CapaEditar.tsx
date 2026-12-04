// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useRef, useState, type PointerEvent as EventoPuntero } from "react";
import * as api from "../api";
import type { BloqueTexto, DocId, Marca, PageSize, Punto, Quad, RectPt } from "../api";
import { t } from "../i18n";
import * as ed from "./estado";
import type { Editar, Elemento, Herramienta, HerramientaMarca, PrefEditar } from "./estado";
import { Escrito, FondoBloque } from "./Escrito";
import { DibujoMarca, IconoNota } from "./Marcas";
import { aCss } from "./texto";
import type { Caja } from "../firmar/colocar";

interface Props {
  id: DocId;
  pagina: number;
  tam: PageSize;
  zoom: number;
  herramienta: Herramienta | null;
  /** Elementos de esta página. */
  elementos: Elemento[];
  seleccion: string | null;
  editando: string | null;
  /** Párrafos de la página (undefined: todavía no se leyeron). */
  bloques: BloqueTexto[] | undefined;
  /** Se puede cambiar el contenido (escribir, editar, tapar). */
  contenido: boolean;
  pref: PrefEditar;
  onPedirBloques: (pagina: number) => void;
  /** Cambia lo editado del documento. */
  cambiar: (f: (e: Editar) => Editar) => void;
  /** Se usó una herramienta de un solo uso (texto, nota): la pestaña vuelve a seleccionar. */
  onUsada: (h: Herramienta) => void;
}

let arrastres = 0;
const DIBUJAN: Herramienta[] = ["tapar", "resaltar", "subrayar", "tachar", "rectangulo", "linea", "flecha", "lapiz"];
const SOBRE_TEXTO: Herramienta[] = ["resaltar", "subrayar", "tachar"];
/** Ancho de un cuadro de texto nuevo, en puntos. */
const ANCHO_TEXTO = 200;

const rectDe = (a: Punto, b: Punto): RectPt => ({ x0: Math.min(a[0], b[0]), y0: Math.min(a[1], b[1]), x1: Math.max(a[0], b[0]), y1: Math.max(a[1], b[1]) });

type Dibujo = { h: Herramienta; a: Punto; b: Punto; puntos: Punto[]; quads: Quad[] };
type Arrastre = { clave: string; tipo: "mover" | "ancho" | "caja"; x: number; y: number; caja: Caja; grupo: string; desde: Elemento };

/** Capa de edición sobre una página: lo escrito, las tapas y las marcas; dibujar con la herramienta elegida. */
export function CapaEditar(p: Props) {
  const z = p.zoom;
  const capa = useRef<HTMLDivElement>(null);
  const [dibujo, setDibujo] = useState<Dibujo | null>(null);
  const dibujoRef = useRef<Dibujo | null>(null);
  const arrastre = useRef<Arrastre | null>(null);
  /** Pedido de selección de texto en curso (no se piden dos a la vez). */
  const pidiendo = useRef(false);

  const { onPedirBloques, pagina, bloques, contenido } = p;
  useEffect(() => {
    if (contenido && bloques === undefined) onPedirBloques(pagina);
  }, [contenido, bloques, pagina, onPedirBloques]);

  const punto = (e: { clientX: number; clientY: number }): Punto => {
    const r = capa.current!.getBoundingClientRect();
    const x = Math.min(Math.max((e.clientX - r.left) / z, 0), p.tam.width);
    const y = Math.min(Math.max((e.clientY - r.top) / z, 0), p.tam.height);
    return [Math.round(x * 100) / 100, Math.round(y * 100) / 100];
  };
  const actualizarDibujo = (d: Dibujo | null) => {
    dibujoRef.current = d;
    setDibujo(d);
  };

  const pedirSeleccion = async (d: Dibujo): Promise<Quad[]> => {
    try {
      return await api.seleccionTexto(p.id, p.pagina, d.a, d.b);
    } catch {
      return [];
    }
  };

  // ── Herramientas sobre la página ──────────────────────────────────────────────────────────────────────

  const alApretar = (e: EventoPuntero<HTMLDivElement>) => {
    if (e.button !== 0) return;
    const h = p.herramienta;
    const pt = punto(e);
    if (!h || h === "editarTexto") {
      p.cambiar((f) => ed.seleccionar(f, null));
      return;
    }
    if (h === "agregarTexto") {
      const estilo = p.pref.estilo;
      const ancho = Math.min(ANCHO_TEXTO, p.tam.width);
      const x = Math.min(pt[0], p.tam.width - ancho);
      const y = Math.max(0, pt[1] - ed.interlineadoDe(estilo) / 2);
      const clave = ed.nuevaClave();
      p.cambiar((f) => ed.agregar(f, { clave, tipo: "texto", pagina: p.pagina, x, y, ancho, texto: "", estilo }, { editar: true }));
      p.onUsada(h);
      e.preventDefault();
      return;
    }
    if (h === "nota") {
      const m = ed.crearMarca("nota", p.pagina, { x: Math.min(pt[0], p.tam.width - ed.LADO_NOTA), y: Math.min(pt[1], p.tam.height - ed.LADO_NOTA) }, p.pref);
      if (m) p.cambiar((f) => ed.agregar(f, { clave: ed.nuevaClave(), tipo: "marca", marca: m }, { editar: true }));
      p.onUsada(h);
      e.preventDefault();
      return;
    }
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    p.cambiar((f) => ed.seleccionar(f, null));
    actualizarDibujo({ h, a: pt, b: pt, puntos: [pt], quads: [] });
  };

  const alMover = (e: EventoPuntero) => {
    const d = dibujoRef.current;
    if (!d) return;
    const b = punto(e);
    const ultimo = d.puntos[d.puntos.length - 1];
    const puntos = d.h === "lapiz" && Math.hypot(b[0] - ultimo[0], b[1] - ultimo[1]) >= 0.75 ? [...d.puntos, b] : d.puntos;
    const nuevo = { ...d, b, puntos };
    actualizarDibujo(nuevo);
    if (SOBRE_TEXTO.includes(d.h) && !pidiendo.current) {
      pidiendo.current = true;
      pedirSeleccion(nuevo).then((quads) => {
        pidiendo.current = false;
        const actual = dibujoRef.current;
        if (actual && actual.h === d.h) actualizarDibujo({ ...actual, quads });
      });
    }
  };

  const alSoltar = async () => {
    const d = dibujoRef.current;
    if (!d) return;
    actualizarDibujo(null);
    const clave = ed.nuevaClave();
    if (d.h === "tapar") {
      const rect = rectDe(d.a, d.b);
      if (rect.x1 - rect.x0 < ed.MINIMO_ARRASTRE || rect.y1 - rect.y0 < ed.MINIMO_ARRASTRE) return;
      const grupo = `crear-${clave}`;
      const { color, borrar } = p.pref.tapa;
      p.cambiar((f) => ed.agregar(f, { clave, tipo: "tapa", pagina: p.pagina, rect, color: color ?? [255, 255, 255], borrar }, { grupo }));
      // Sin color elegido: el fondo detectado alrededor (normalmente blanco). Es parte del mismo paso.
      if (color === null) {
        try {
          const fondo = await api.colorFondo(p.id, p.pagina, rect);
          p.cambiar((f) => ed.conTapa(f, clave, { color: fondo }, f.grupo === grupo ? grupo : null));
        } catch {
          // Queda blanco.
        }
      }
      return;
    }
    const h = d.h as HerramientaMarca;
    let marca: Marca | null;
    if (SOBRE_TEXTO.includes(h)) marca = ed.crearMarca(h, p.pagina, { quads: await pedirSeleccion(d) }, p.pref);
    else if (h === "rectangulo") marca = ed.crearMarca(h, p.pagina, { rect: rectDe(d.a, d.b) }, p.pref);
    else if (h === "lapiz") marca = ed.crearMarca(h, p.pagina, { puntos: d.puntos.length > 1 ? d.puntos : [d.a, d.b] }, p.pref);
    else marca = ed.crearMarca(h, p.pagina, { a: d.a, b: d.b }, p.pref);
    if (marca) {
      const m = marca;
      p.cambiar((f) => ed.agregar(f, { clave, tipo: "marca", marca: m }));
    }
  };

  // ── Seleccionar, mover y cambiar el tamaño ──────────────────────────────────────────────────────────

  const empezar = (e: EventoPuntero, el: Elemento, tipo: Arrastre["tipo"]) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    arrastre.current = { clave: el.clave, tipo, x: e.clientX, y: e.clientY, caja: ed.cajaDe(el), grupo: `arrastre-${++arrastres}`, desde: el };
    p.cambiar((f) => ed.seleccionar(f, el.clave));
  };
  const seguir = (e: EventoPuntero) => {
    const a = arrastre.current;
    if (!a) return;
    const dx = (e.clientX - a.x) / z;
    const dy = (e.clientY - a.y) / z;
    if (a.tipo === "mover") {
      p.cambiar((f) => ed.moverDesde(f, a.desde, dx, dy, p.tam, a.grupo));
    } else if (a.tipo === "ancho") {
      const ancho = Math.min(a.caja.ancho + dx, p.tam.width - a.caja.x);
      p.cambiar((f) => ed.cambiarCaja(f, a.clave, { ...a.caja, ancho }, a.grupo));
    } else {
      const ancho = Math.min(a.caja.ancho + dx, p.tam.width - a.caja.x);
      const alto = Math.min(a.caja.alto + dy, p.tam.height - a.caja.y);
      p.cambiar((f) => ed.cambiarCaja(f, a.clave, { ...a.caja, ancho, alto }, a.grupo));
    }
  };
  const soltar = () => (arrastre.current = null);
  const arrastrable = (el: Elemento, tipo: Arrastre["tipo"] = "mover") => ({
    onPointerDown: (e: EventoPuntero) => empezar(e, el, tipo),
    onPointerMove: seguir,
    onPointerUp: soltar,
    onPointerCancel: soltar,
  });

  const conPista = !p.herramienta || p.herramienta === "editarTexto";
  const editados = new Set(p.elementos.flatMap((e) => (e.tipo === "bloque" ? [e.bloque.indice] : [])));
  const orden = ed.ordenVista(p.elementos);
  const marcas = p.elementos.filter((e): e is Extract<Elemento, { tipo: "marca" }> => e.tipo === "marca");
  const sel = p.elementos.find((e) => e.clave === p.seleccion);
  const clase =
    "capa-editar" +
    (p.herramienta && p.herramienta !== "editarTexto" ? " capa-dibujando" : "") +
    (p.herramienta === "agregarTexto" ? " capa-texto" : "") +
    (p.herramienta === "editarTexto" ? " capa-editar-texto" : "");

  return (
    <div ref={capa} className={clase} onPointerDown={alApretar} onPointerMove={alMover} onPointerUp={alSoltar} onPointerCancel={() => actualizarDibujo(null)}>
      {/* Párrafos que se pueden editar (doble clic; con «Editar texto», un clic). */}
      {conPista && p.contenido &&
        (p.bloques ?? []).filter((b) => !editados.has(b.indice)).map((b) => (
          <div
            key={`b${b.indice}`}
            className="ed-bloque-pista"
            style={{ left: b.rect.x0 * z, top: b.rect.y0 * z, width: (b.rect.x1 - b.rect.x0) * z, height: (b.rect.y1 - b.rect.y0) * z }}
            title={t("editar.dobleClic")}
            onPointerDown={(e) => {
              if (e.button !== 0) return;
              e.stopPropagation();
              if (p.herramienta === "editarTexto") {
                e.preventDefault();
                p.cambiar((f) => ed.editarBloque(f, b, ed.nuevaClave()));
              } else p.cambiar((f) => ed.seleccionar(f, null));
            }}
            onDoubleClick={() => p.cambiar((f) => ed.editarBloque(f, b, ed.nuevaClave()))}
          />
        ))}

      {/* Como el motor: debajo, lo que esconde cada párrafo editado; después todas las tapas; encima, todo el texto. */}
      {orden.fondos.map((e) => (
        <FondoBloque key={`f${e.clave}`} e={e} zoom={z} />
      ))}
      {orden.tapas.map((e) => {
        const r = e.rect;
        return (
          <div
            key={e.clave}
            className={"ed-tapa" + (e.borrar ? "" : " ed-tapa-cubre") + (e.clave === p.seleccion ? " ed-seleccionado" : "")}
            style={{ left: r.x0 * z, top: r.y0 * z, width: (r.x1 - r.x0) * z, height: (r.y1 - r.y0) * z, background: aCss(e.color) }}
            title={e.borrar ? t("editar.taparBorra") : t("editar.taparCubre")}
            {...arrastrable(e)}
          >
            {e.clave === p.seleccion && <span className="ed-esquina" {...arrastrable(e, "caja")} />}
          </div>
        );
      })}
      {orden.escritos.map((e) => (
        <Escrito
          key={e.clave}
          e={e}
          zoom={z}
          seleccionado={e.clave === p.seleccion}
          editando={e.clave === p.editando}
          interactivo={e.tipo === "texto"}
          onTexto={(texto) => p.cambiar((f) => ed.conTexto(f, e.clave, texto))}
          onTerminar={() => p.cambiar((f) => ed.editarElemento(f, null))}
          onTocar={(ev) => {
            if (e.tipo === "texto") empezar(ev, e, "mover");
            else {
              ev.stopPropagation();
              p.cambiar((f) => ed.seleccionar(f, e.clave));
            }
          }}
          onDobleClic={() => p.cambiar((f) => ed.editarElemento(f, e.clave))}
          onAncho={(ev) => empezar(ev, e, "ancho")}
          onSeguir={seguir}
          onSoltar={soltar}
        />
      ))}

      <svg className="ed-marcas" width={p.tam.width * z} height={p.tam.height * z} viewBox={`0 0 ${p.tam.width} ${p.tam.height}`} aria-hidden="true">
        {marcas.map((e) => (
          <DibujoMarca key={e.clave} m={e.marca} arrastre={arrastrable(e)} />
        ))}
        {dibujo && <VistaDibujo d={dibujo} pref={p.pref} />}
      </svg>

      {marcas.map((e) => {
        const m = e.marca;
        if (m.tipo !== "nota") return null;
        const abierta = e.clave === p.seleccion;
        return (
          <div key={e.clave}>
            <div
              className={"ed-nota" + (abierta ? " ed-seleccionado" : "")}
              style={{ left: m.x * z, top: m.y * z, width: ed.LADO_NOTA * z, height: ed.LADO_NOTA * z }}
              role="img"
              aria-label={m.texto || t("editar.notaVacia")}
              title={m.texto || t("editar.notaVacia")}
              {...arrastrable(e)}
              onDoubleClick={() => p.cambiar((f) => ed.editarElemento(f, e.clave))}
            >
              <IconoNota color={m.color} />
            </div>
            {abierta && (
              <textarea
                className="ed-nota-texto"
                style={{ left: m.x * z, top: (m.y + ed.LADO_NOTA) * z + 4 }}
                value={m.texto}
                placeholder={t("editar.notaPlaceholder")}
                aria-label={t("editar.notaTexto")}
                autoFocus={e.clave === p.editando}
                onPointerDown={(ev) => ev.stopPropagation()}
                onFocus={() => e.clave !== p.editando && p.cambiar((f) => ed.editarElemento(f, e.clave))}
                onChange={(ev) => {
                  const texto = ev.currentTarget.value;
                  p.cambiar((f) => ed.conTexto(f, e.clave, texto));
                }}
                onKeyDown={(ev) => {
                  if (ev.key === "Escape") {
                    ev.preventDefault();
                    ev.stopPropagation();
                    p.cambiar((f) => ed.seleccionar(f, null));
                  }
                }}
              />
            )}
          </div>
        );
      })}

      {/* Marco de la marca o tapa seleccionada (los cuadros de texto tienen el suyo). */}
      {sel && sel.tipo === "marca" && sel.marca.tipo !== "nota" && (() => {
        const c = ed.cajaDe(sel);
        const esRect = sel.marca.tipo === "rectangulo";
        return (
          <div className="ed-marco" style={{ left: (c.x - 3) * z, top: (c.y - 3) * z, width: c.ancho * z + 6, height: c.alto * z + 6 }}>
            {esRect && <span className="ed-esquina" {...arrastrable(sel, "caja")} />}
          </div>
        );
      })()}
    </div>
  );
}

/** Lo que se está arrastrando con una herramienta, antes de soltar. */
function VistaDibujo({ d, pref }: { d: Dibujo; pref: PrefEditar }) {
  const r = rectDe(d.a, d.b);
  if (d.h === "tapar") {
    const color = pref.tapa.color ?? [255, 255, 255];
    return <rect x={r.x0} y={r.y0} width={r.x1 - r.x0} height={r.y1 - r.y0} fill={aCss(color)} stroke="#1f5fd6" strokeDasharray="4 3" strokeWidth={0.8} />;
  }
  if (SOBRE_TEXTO.includes(d.h)) {
    const m = ed.crearMarca(d.h as HerramientaMarca, 0, { quads: d.quads }, pref);
    return m ? <DibujoMarca m={m} vista /> : null;
  }
  const g = d.h === "rectangulo" ? { rect: r } : d.h === "lapiz" ? { puntos: d.puntos.length > 1 ? d.puntos : [d.a, d.b] } : { a: d.a, b: d.b };
  const m = DIBUJAN.includes(d.h) ? ed.crearMarca(d.h as HerramientaMarca, 0, g, pref) : null;
  return m ? <DibujoMarca m={m} vista /> : null;
}
