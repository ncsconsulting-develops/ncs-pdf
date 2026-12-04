// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { Alineacion, BloqueTexto, DocInfo, Ediciones, EstiloTexto, Familia, Marca, Punto, Quad, RectPt, Rgb } from "../api";
import type { Caja, Tam } from "../firmar/colocar";

// Lo escrito y editado en un documento (una pestaña), todavía sin guardar. Coordenadas de vista: la página como se
// ve (ya rotada), origen arriba a la izquierda, en puntos (como la firma visual).

/** Herramientas de la pestaña Editar que trabajan sobre la página. */
export type Herramienta =
  | "agregarTexto" | "editarTexto" | "tapar" | "resaltar" | "subrayar" | "tachar" | "rectangulo" | "linea" | "flecha" | "lapiz" | "nota";
/** Las que cambian el contenido de la página (no se pueden en un PDF firmado o sin permiso de modificar). */
export const HERRAMIENTAS_CONTENIDO: Herramienta[] = ["agregarTexto", "editarTexto", "tapar"];
/** Las que agregan marcas (anotaciones). */
export type HerramientaMarca = Exclude<Herramienta, "agregarTexto" | "editarTexto" | "tapar">;
export const HERRAMIENTAS_MARCA: HerramientaMarca[] = ["resaltar", "subrayar", "tachar", "rectangulo", "linea", "flecha", "lapiz", "nota"];

export type Elemento =
  /** Cuadro de texto nuevo: esquina de arriba a la izquierda y ancho (el alto sale del texto). */
  | { clave: string; tipo: "texto"; pagina: number; x: number; y: number; ancho: number; texto: string; estilo: EstiloTexto }
  /** Párrafo existente con su texto nuevo (no se mueve: se reescribe en su lugar). */
  | { clave: string; tipo: "bloque"; pagina: number; bloque: BloqueTexto; texto: string; estilo: EstiloTexto }
  | { clave: string; tipo: "tapa"; pagina: number; rect: RectPt; color: Rgb; borrar: boolean }
  | { clave: string; tipo: "marca"; marca: Marca };

export interface Editar {
  elementos: Elemento[];
  seleccion: string | null;
  /** Elemento cuyo texto se está escribiendo (un cuadro, un párrafo o una nota). */
  editando: string | null;
  pasado: Elemento[][];
  futuro: Elemento[][];
  /** Grupo del último cambio: los cambios seguidos del mismo grupo (escribir, un arrastre) son un solo paso. */
  grupo: string | null;
}

const MAX_HISTORIAL = 100;
/** Ancho mínimo de un cuadro de texto, en puntos. */
export const ANCHO_MIN_TEXTO = 20;
/** Lo mínimo que tiene que medir lo que se arrastra (pt) para que cuente. */
export const MINIMO_ARRASTRE = 3;
/** Lado del ícono de una nota (como el motor). */
export const LADO_NOTA = 20;
/** Interlineado si el estilo no lo trae, en veces el tamaño (como el motor). */
export const INTERLINEADO = 1.2;
/** Holgura (pt) del ancho de un párrafo al volver a cortarlo: la de `HOLGURA_CORTE` del motor (`aplicar.rs`; una
 * prueba comprueba que sean iguales). */
export const HOLGURA_CORTE = 1;

export const vacio = (): Editar => ({ elementos: [], seleccion: null, editando: null, pasado: [], futuro: [], grupo: null });

let contador = 0;
export const nuevaClave = () => `e${++contador}`;

export const paginaDe = (e: Elemento) => (e.tipo === "marca" ? e.marca.pagina : e.pagina);
export const interlineadoDe = (e: EstiloTexto) => (e.interlineado && e.interlineado > 0 ? e.interlineado : e.tamano * INTERLINEADO);
const grupoEscribir = (clave: string) => `escribir-${clave}`;
const igual = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const valida = (els: Elemento[], c: string | null) => (els.some((e) => e.clave === c) ? c : null);

function cambiar(f: Editar, elementos: Elemento[], grupo: string | null = null, seleccion = f.seleccion, editando = f.editando): Editar {
  const seguido = grupo !== null && grupo === f.grupo;
  return {
    elementos,
    seleccion: valida(elementos, seleccion),
    editando: valida(elementos, editando),
    pasado: seguido ? f.pasado : [...f.pasado, f.elementos].slice(-MAX_HISTORIAL),
    futuro: seguido ? f.futuro : [],
    grupo,
  };
}

/** Cambia un elemento; si en realidad no cambia nada, no suma un paso. */
function conElemento(f: Editar, clave: string, g: (e: Elemento) => Elemento, grupo: string | null = null): Editar {
  const actual = f.elementos.find((e) => e.clave === clave);
  if (!actual) return f;
  const nuevo = g(actual);
  if (nuevo === actual || igual(nuevo, actual)) return f;
  return cambiar(f, f.elementos.map((e) => (e.clave === clave ? nuevo : e)), grupo);
}

/** Agrega un elemento y lo selecciona. Con `editar`, queda escribiéndose (y escribir en él es el mismo paso). */
export function agregar(f: Editar, e: Elemento, op: { editar?: boolean; grupo?: string } = {}): Editar {
  const base = op.editar ? terminarEdicion(f) : f;
  const grupo = op.grupo ?? (op.editar ? grupoEscribir(e.clave) : null);
  return cambiar(base, [...base.elementos, e], grupo, e.clave, op.editar ? e.clave : null);
}

/** Estilo con que se reescribe un párrafo: el suyo, con su letra original. */
export const estiloDeBloque = (b: BloqueTexto): EstiloTexto => ({
  familia: "original", negrita: b.negrita, cursiva: b.cursiva, tamano: b.tamano, color: b.color, alineacion: b.alineacion, interlineado: b.interlineado,
});

/** Empieza a editar un párrafo (o vuelve a abrir el que ya se editó). */
export function editarBloque(f: Editar, b: BloqueTexto, clave: string): Editar {
  const ya = f.elementos.find((e) => e.tipo === "bloque" && e.pagina === b.pagina && e.bloque.indice === b.indice);
  if (ya) return editarElemento(seleccionar(f, ya.clave), ya.clave);
  return agregar(f, { clave, tipo: "bloque", pagina: b.pagina, bloque: b, texto: b.texto, estilo: estiloDeBloque(b) }, { editar: true });
}

/** ¿Lo escrito no aporta nada? (cuadro vacío o párrafo sin cambios) */
function sinAporte(e: Elemento): boolean {
  if (e.tipo === "texto") return e.texto.trim() === "";
  if (e.tipo === "bloque") return e.texto === e.bloque.texto && igual(e.estilo, estiloDeBloque(e.bloque));
  return false;
}

/**
 * Termina la edición en curso. Un cuadro que quedó vacío o un párrafo sin cambios desaparecen: si no pasó nada más
 * desde que se crearon, sin dejar un paso en el historial.
 */
export function terminarEdicion(f: Editar): Editar {
  const e = f.elementos.find((x) => x.clave === f.editando);
  if (!e) return f.editando === null ? f : { ...f, editando: null };
  if (!sinAporte(e)) return { ...f, editando: null, grupo: null };
  if (f.grupo === grupoEscribir(e.clave) && f.pasado.length) {
    const previo = f.pasado[f.pasado.length - 1];
    const seleccion = f.seleccion === e.clave ? null : f.seleccion;
    // Creado en este mismo paso: se vuelve a antes de crearlo, sin dejar rastro en el historial.
    if (!previo.some((x) => x.clave === e.clave)) {
      return { ...f, elementos: previo, pasado: f.pasado.slice(0, -1), seleccion: valida(previo, seleccion), editando: null, grupo: null };
    }
    // Ya existía (se reabrió y se vació o volvió al original): se quita; el paso de escribir ya guarda lo de antes.
    const elementos = f.elementos.filter((x) => x.clave !== e.clave);
    return { ...f, elementos, seleccion: valida(elementos, seleccion), editando: null, grupo: null };
  }
  return { ...quitar(f, e.clave), editando: null };
}

/** Seleccionar no cambia el documento (no entra al historial); termina la edición de otro elemento. */
export function seleccionar(f: Editar, clave: string | null): Editar {
  const g = f.editando !== null && f.editando !== clave ? terminarEdicion(f) : f;
  if (g.seleccion === clave) return g;
  return { ...g, seleccion: valida(g.elementos, clave), grupo: null };
}

/** Empieza a escribir en un elemento con texto (cuadro, párrafo o nota); `null` termina. */
export function editarElemento(f: Editar, clave: string | null): Editar {
  if (clave === null) return terminarEdicion(f);
  const e = f.elementos.find((x) => x.clave === clave);
  const escribible = e && (e.tipo === "texto" || e.tipo === "bloque" || (e.tipo === "marca" && e.marca.tipo === "nota"));
  if (!escribible) return f;
  const g = seleccionar(f, clave);
  return g.editando === clave ? g : { ...g, editando: clave, grupo: null };
}

export function conTexto(f: Editar, clave: string, texto: string): Editar {
  return conElemento(
    f,
    clave,
    (e) =>
      e.tipo === "texto" || e.tipo === "bloque" ? { ...e, texto }
      : e.tipo === "marca" && e.marca.tipo === "nota" ? { ...e, marca: { ...e.marca, texto } }
      : e,
    grupoEscribir(clave),
  );
}

/**
 * Cambia el estilo. Con la letra Original, negrita y cursiva son las del párrafo (el motor no las cambia); un cuadro
 * nuevo no tiene letra original. Al cambiar el tamaño, el interlineado sigue la proporción.
 */
export function conEstilo(f: Editar, clave: string, cambio: Partial<EstiloTexto>, grupo: string | null = null): Editar {
  return conElemento(
    f,
    clave,
    (e) => {
      if (e.tipo !== "texto" && e.tipo !== "bloque") return e;
      const estilo: EstiloTexto = { ...e.estilo, ...cambio };
      if (cambio.tamano && e.estilo.interlineado && !("interlineado" in cambio)) {
        estilo.interlineado = Math.round(((e.estilo.interlineado * cambio.tamano) / e.estilo.tamano) * 100) / 100;
      }
      if (estilo.familia === "original") {
        if (e.tipo === "texto") estilo.familia = "helvetica";
        else Object.assign(estilo, { negrita: e.bloque.negrita, cursiva: e.bloque.cursiva });
      }
      return { ...e, estilo };
    },
    grupo,
  );
}

export const conTapa = (f: Editar, clave: string, cambio: Partial<{ color: Rgb; borrar: boolean }>, grupo: string | null = null): Editar =>
  conElemento(f, clave, (e) => (e.tipo === "tapa" ? { ...e, ...cambio } : e), grupo);

export type CambioMarca = Partial<{ color: Rgb; grosor: number; opacidad: number; flecha: boolean }>;
export const conMarca = (f: Editar, clave: string, cambio: CambioMarca, grupo: string | null = null): Editar =>
  conElemento(
    f,
    clave,
    (e) => {
      if (e.tipo !== "marca") return e;
      const m = { ...e.marca } as Record<string, unknown>;
      // Solo lo que la marca tiene (una nota no tiene grosor; solo una línea tiene flecha).
      for (const [k, v] of Object.entries(cambio)) if (k in m && v !== undefined) m[k] = v;
      return { ...e, marca: m as Marca };
    },
    grupo,
  );

export function quitar(f: Editar, clave: string): Editar {
  if (!f.elementos.some((e) => e.clave === clave)) return f;
  return cambiar(f, f.elementos.filter((e) => e.clave !== clave));
}

export function deshacer(f: Editar): Editar {
  const g = terminarEdicion(f);
  const previo = g.pasado[g.pasado.length - 1];
  if (!previo) return g;
  return {
    elementos: previo,
    seleccion: valida(previo, g.seleccion),
    editando: null,
    pasado: g.pasado.slice(0, -1),
    futuro: [...g.futuro, g.elementos],
    grupo: null,
  };
}

export function rehacer(f: Editar): Editar {
  const g = terminarEdicion(f);
  const siguiente = g.futuro[g.futuro.length - 1];
  if (!siguiente) return g;
  return {
    elementos: siguiente,
    seleccion: valida(siguiente, g.seleccion),
    editando: null,
    pasado: [...g.pasado, g.elementos],
    futuro: g.futuro.slice(0, -1),
    grupo: null,
  };
}

// ── Geometría ────────────────────────────────────────────────────────────────────────────────────────────

const deRect = (r: RectPt): Caja => ({ x: Math.min(r.x0, r.x1), y: Math.min(r.y0, r.y1), ancho: Math.abs(r.x1 - r.x0), alto: Math.abs(r.y1 - r.y0) });
const aRect = (c: Caja): RectPt => ({ x0: c.x, y0: c.y, x1: c.x + c.ancho, y1: c.y + c.alto });
const dePuntos = (ps: number[][]): Caja => {
  const xs = ps.map((p) => p[0]);
  const ys = ps.map((p) => p[1]);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return { x, y, ancho: Math.max(...xs) - x, alto: Math.max(...ys) - y };
};
const puntosQuad = (q: Quad): Punto[] => [[q[0], q[1]], [q[2], q[3]], [q[4], q[5]], [q[6], q[7]]];

/** Alto aproximado de un texto: una línea por renglón escrito (la vista previa corta además por el ancho). */
const altoTexto = (texto: string, e: EstiloTexto) => Math.round(texto.split("\n").length * interlineadoDe(e) * 100) / 100;

/** Lo que ocupa un elemento en la página (para seleccionarlo y moverlo). */
export function cajaDe(e: Elemento): Caja {
  switch (e.tipo) {
    case "texto":
      return { x: e.x, y: e.y, ancho: e.ancho, alto: altoTexto(e.texto, e.estilo) };
    case "bloque":
      return deRect(e.bloque.rect);
    case "tapa":
      return deRect(e.rect);
  }
  const m = e.marca;
  switch (m.tipo) {
    case "rectangulo":
      return deRect(m.rect);
    case "linea":
      return dePuntos([m.a, m.b]);
    case "trazo":
      return dePuntos(m.trazos.flat());
    case "nota":
      return { x: m.x, y: m.y, ancho: LADO_NOTA, alto: LADO_NOTA };
    default:
      return dePuntos(m.quads.flatMap(puntosQuad));
  }
}

const correrRect = (r: RectPt, dx: number, dy: number): RectPt => ({ x0: r.x0 + dx, y0: r.y0 + dy, x1: r.x1 + dx, y1: r.y1 + dy });
const correrPunto = (p: Punto, dx: number, dy: number): Punto => [p[0] + dx, p[1] + dy];

function trasladar(e: Elemento, dx: number, dy: number): Elemento {
  switch (e.tipo) {
    case "texto":
      return { ...e, x: e.x + dx, y: e.y + dy };
    case "bloque":
      return e;
    case "tapa":
      return { ...e, rect: correrRect(e.rect, dx, dy) };
  }
  const m = e.marca;
  switch (m.tipo) {
    case "rectangulo":
      return { ...e, marca: { ...m, rect: correrRect(m.rect, dx, dy) } };
    case "linea":
      return { ...e, marca: { ...m, a: correrPunto(m.a, dx, dy), b: correrPunto(m.b, dx, dy) } };
    case "trazo":
      return { ...e, marca: { ...m, trazos: m.trazos.map((t) => t.map((p) => correrPunto(p, dx, dy))) } };
    case "nota":
      return { ...e, marca: { ...m, x: m.x + dx, y: m.y + dy } };
    default:
      return { ...e, marca: { ...m, quads: m.quads.map((q) => q.map((v, i) => v + (i % 2 ? dy : dx)) as Quad) } };
  }
}

const entre = (v: number, min: number, max: number) => Math.min(Math.max(v, min), Math.max(min, max));

/** Mueve un elemento sin que salga de la página. Los párrafos editados no se mueven. */
export function mover(f: Editar, clave: string, dx: number, dy: number, tam: Tam, grupo: string | null = null): Editar {
  const e = f.elementos.find((x) => x.clave === clave);
  if (!e || e.tipo === "bloque") return f;
  const c = cajaDe(e);
  const ddx = entre(c.x + dx, 0, tam.width - c.ancho) - c.x;
  const ddy = entre(c.y + dy, 0, tam.height - c.alto) - c.y;
  return conElemento(f, clave, (x) => trasladar(x, ddx, ddy), grupo);
}

/**
 * Mueve un elemento a `dx, dy` de donde estaba al empezar a arrastrarlo (`desde`), sin que salga de la página.
 * Contar desde el comienzo (y no desde el último paso) no acumula errores si se pierde un evento.
 */
export function moverDesde(f: Editar, desde: Elemento, dx: number, dy: number, tam: Tam, grupo: string | null = null): Editar {
  if (desde.tipo === "bloque") return f;
  const c = cajaDe(desde);
  const ddx = entre(c.x + dx, 0, tam.width - c.ancho) - c.x;
  const ddy = entre(c.y + dy, 0, tam.height - c.alto) - c.y;
  return conElemento(f, desde.clave, () => trasladar(desde, ddx, ddy), grupo);
}

/** Cambia la caja: el ancho (y la posición) de un cuadro de texto, o el rectángulo de una tapa o de un rectángulo. */
export function cambiarCaja(f: Editar, clave: string, caja: Caja, grupo: string | null = null): Editar {
  return conElemento(
    f,
    clave,
    (e) => {
      if (e.tipo === "texto") return { ...e, x: caja.x, y: caja.y, ancho: Math.max(ANCHO_MIN_TEXTO, caja.ancho) };
      const c = { ...caja, ancho: Math.max(MINIMO_ARRASTRE, caja.ancho), alto: Math.max(MINIMO_ARRASTRE, caja.alto) };
      if (e.tipo === "tapa") return { ...e, rect: aRect(c) };
      if (e.tipo === "marca" && e.marca.tipo === "rectangulo") return { ...e, marca: { ...e.marca, rect: aRect(c) } };
      return e;
    },
    grupo,
  );
}

// ── Marcas nuevas ───────────────────────────────────────────────────────────────────────────────────────

export interface PrefMarca { color: Rgb; grosor: number; opacidad: number }
/** Preferencias de lo próximo que se escribe, tapa o marca (se recuerdan en esta computadora). */
export interface PrefEditar {
  estilo: EstiloTexto;
  /** `color: null`: el fondo detectado alrededor. */
  tapa: { color: Rgb | null; borrar: boolean };
  marcas: Record<HerramientaMarca, PrefMarca>;
}

const rojo: Rgb = [220, 38, 38];
export const PREF_DEFECTO: PrefEditar = {
  estilo: { familia: "helvetica", negrita: false, cursiva: false, tamano: 12, color: [0, 0, 0], alineacion: "izquierda" },
  tapa: { color: null, borrar: true },
  marcas: {
    resaltar: { color: [255, 221, 0], grosor: 1, opacidad: 1 },
    subrayar: { color: [37, 99, 235], grosor: 1, opacidad: 1 },
    tachar: { color: rojo, grosor: 1, opacidad: 1 },
    rectangulo: { color: rojo, grosor: 2, opacidad: 1 },
    linea: { color: rojo, grosor: 2, opacidad: 1 },
    flecha: { color: rojo, grosor: 2, opacidad: 1 },
    lapiz: { color: rojo, grosor: 2, opacidad: 1 },
    nota: { color: [255, 196, 0], grosor: 1, opacidad: 1 },
  },
};
export const CLAVE_PREF_EDITAR = "ncs-pdf.editar-preferencias";

const FAMILIAS: Familia[] = ["helvetica", "times", "courier", "notosans", "notoserif"];
const ALINEACIONES: Alineacion[] = ["izquierda", "centro", "derecha", "justificada"];
const esRgb = (v: unknown): v is Rgb => Array.isArray(v) && v.length === 3 && v.every((x) => Number.isInteger(x) && x >= 0 && x <= 255);
const numero = (v: unknown, min: number, max: number, defecto: number) => (typeof v === "number" && v >= min && v <= max ? v : defecto);

export function leerPref(texto: string | null): PrefEditar {
  let v: Record<string, unknown> | null;
  try {
    v = JSON.parse(texto ?? "null");
  } catch {
    return PREF_DEFECTO;
  }
  if (!v || typeof v !== "object") return PREF_DEFECTO;
  const d = PREF_DEFECTO;
  const e = (v.estilo ?? {}) as Record<string, unknown>;
  const t = (v.tapa ?? {}) as Record<string, unknown>;
  const ms = (v.marcas ?? {}) as Record<string, Record<string, unknown> | undefined>;
  const estiloValido = FAMILIAS.includes(e.familia as Familia) && typeof e.tamano === "number" && e.tamano >= 4 && e.tamano <= 200;
  return {
    estilo: estiloValido
      ? {
          familia: e.familia as Familia,
          negrita: e.negrita === true,
          cursiva: e.cursiva === true,
          tamano: e.tamano as number,
          color: esRgb(e.color) ? e.color : d.estilo.color,
          alineacion: ALINEACIONES.includes(e.alineacion as Alineacion) ? (e.alineacion as Alineacion) : d.estilo.alineacion,
        }
      : d.estilo,
    // «Solo cubrir» no se recuerda: cada tapa nueva borra de verdad hasta que se elija otra cosa.
    tapa: { color: esRgb(t.color) ? t.color : null, borrar: true },
    marcas: Object.fromEntries(
      HERRAMIENTAS_MARCA.map((h) => {
        const m = ms[h] ?? {};
        return [h, { color: esRgb(m.color) ? m.color : d.marcas[h].color, grosor: numero(m.grosor, 0.5, 20, d.marcas[h].grosor), opacidad: numero(m.opacidad, 0.1, 1, d.marcas[h].opacidad) }];
      }),
    ) as Record<HerramientaMarca, PrefMarca>,
  };
}

/** Lo que se recuerda en esta computadora: todo menos «solo cubrir» (cada vez se empieza borrando de verdad). */
export const paraRecordar = (p: PrefEditar): PrefEditar => ({ ...p, tapa: { ...p.tapa, borrar: true } });

/** Geometría de lo que se arrastró o se cliqueó con una herramienta de marca. */
export type Trazado = { quads: Quad[] } | { rect: RectPt } | { a: Punto; b: Punto } | { puntos: Punto[] } | { x: number; y: number };

/** Herramienta con que se dibuja (y cuyas preferencias usa) una marca. */
export function herramientaDe(m: Marca): HerramientaMarca {
  switch (m.tipo) {
    case "resaltado": return "resaltar";
    case "subrayado": return "subrayar";
    case "tachado": return "tachar";
    case "linea": return m.flecha ? "flecha" : "linea";
    case "trazo": return "lapiz";
    default: return m.tipo;
  }
}

/** La marca que deja una herramienta (o null si lo arrastrado es demasiado chico o no tocó texto). */
export function crearMarca(h: HerramientaMarca, pagina: number, g: Trazado, pref: PrefEditar): Marca | null {
  const { color, grosor, opacidad } = pref.marcas[h];
  if (h === "resaltar" || h === "subrayar" || h === "tachar") {
    if (!("quads" in g) || !g.quads.length) return null;
    const tipo = h === "resaltar" ? "resaltado" : h === "subrayar" ? "subrayado" : "tachado";
    return { tipo, pagina, quads: g.quads, color, opacidad };
  }
  if (h === "rectangulo") {
    if (!("rect" in g)) return null;
    const c = deRect(g.rect);
    if (c.ancho < MINIMO_ARRASTRE || c.alto < MINIMO_ARRASTRE) return null;
    return { tipo: "rectangulo", pagina, rect: aRect(c), color, grosor, opacidad };
  }
  if (h === "linea" || h === "flecha") {
    if (!("a" in g) || Math.hypot(g.b[0] - g.a[0], g.b[1] - g.a[1]) < MINIMO_ARRASTRE) return null;
    return { tipo: "linea", pagina, a: g.a, b: g.b, flecha: h === "flecha", color, grosor, opacidad };
  }
  if (h === "lapiz") {
    if (!("puntos" in g) || g.puntos.length < 2) return null;
    return { tipo: "trazo", pagina, trazos: [g.puntos], color, grosor, opacidad };
  }
  if (!("x" in g)) return null;
  return { tipo: "nota", pagina, x: g.x, y: g.y, texto: "", color };
}

// ── Guardar ────────────────────────────────────────────────────────────────────────────────────────────

/** ¿Una nota sin texto? (no se guarda) */
const notaVacia = (e: Elemento) => e.tipo === "marca" && e.marca.tipo === "nota" && e.marca.texto.trim() === "";

/** Lo que se manda al motor. Los cuadros y las notas vacías no se escriben. */
export function paraGuardar(f: Editar): Ediciones {
  const ed: Ediciones = { textos: [], bloques: [], tapas: [], marcas: [] };
  for (const e of f.elementos) {
    if (notaVacia(e)) continue;
    if (e.tipo === "texto") {
      if (!e.texto.trim()) continue;
      ed.textos.push({ pagina: e.pagina, rect: { x0: e.x, y0: e.y, x1: e.x + e.ancho, y1: e.y + altoTexto(e.texto, e.estilo) }, texto: e.texto, estilo: e.estilo });
    } else if (e.tipo === "bloque") {
      if (sinAporte(e)) continue;
      ed.bloques.push({ pagina: e.pagina, indice: e.bloque.indice, rect: e.bloque.rect, texto: e.texto, estilo: e.estilo });
    } else if (e.tipo === "tapa") {
      ed.tapas.push({ pagina: e.pagina, rect: e.rect, color: e.color, borrar: e.borrar });
    } else ed.marcas.push(e.marca);
  }
  return ed;
}

/** ¿Hay algo para guardar? (un cuadro vacío o un párrafo sin cambios, mientras se escriben, y las notas vacías no cuentan) */
export const hayCambios = (f: Editar) => f.elementos.some((e) => !sinAporte(e) && !notaVacia(e));

/** Cuántas tapas solo cubren: lo de debajo sigue en el archivo (se avisa antes de guardar). */
export const tapasSoloCubren = (f: Editar) => f.elementos.filter((e) => e.tipo === "tapa" && !e.borrar).length;

type Escribible = Extract<Elemento, { tipo: "texto" | "bloque" }>;
/**
 * En qué orden se dibuja la vista previa, como lo dibuja el motor: el fondo que esconde cada párrafo editado (el
 * motor quita el texto viejo), después todas las tapas y encima todo el texto, sin importar el orden en que se crearon.
 */
export function ordenVista(els: Elemento[]): { fondos: Extract<Elemento, { tipo: "bloque" }>[]; tapas: Extract<Elemento, { tipo: "tapa" }>[]; escritos: Escribible[] } {
  return {
    fondos: els.filter((e): e is Extract<Elemento, { tipo: "bloque" }> => e.tipo === "bloque"),
    tapas: els.filter((e): e is Extract<Elemento, { tipo: "tapa" }> => e.tipo === "tapa"),
    escritos: els.filter((e): e is Escribible => e.tipo === "texto" || e.tipo === "bloque"),
  };
}

/** ¿Hay algo que cambie el contenido de las páginas (y no solo marcas)? */
export const tocaContenido = (f: Editar) => f.elementos.some((e) => e.tipo !== "marca");

/**
 * Qué se puede hacer con el documento. `contenido`: por qué no se puede cambiar el contenido (firmas digitales o
 * certificación: se invalidarían; o el autor no lo permite). `marcas`: por qué no se pueden agregar marcas.
 * `incremental`: las marcas se guardan en una actualización del archivo (para no invalidar las firmas).
 */
export function permisos(info: DocInfo): { contenido: null | "firmado" | "restringido"; marcas: null | "certificado" | "restringido"; incremental: boolean } {
  const firmado = info.firmas_digitales || info.docmdp != null;
  return {
    contenido: firmado ? "firmado" : !info.permite_editar ? "restringido" : null,
    marcas: info.docmdp === 1 || info.docmdp === 2 ? "certificado" : !info.permite_anotar ? "restringido" : null,
    incremental: firmado,
  };
}

/**
 * Por qué no se puede usar la herramienta `h` con este documento (la clave del texto que lo explica, la misma del
 * aviso de la pestaña Editar), o `null` si se puede.
 */
export function motivoBloqueo(info: DocInfo, h: Herramienta): string | null {
  const p = permisos(info);
  if (HERRAMIENTAS_CONTENIDO.includes(h)) {
    if (p.contenido === "firmado") return p.marcas === "certificado" ? "editar.avisoFirmadoSinMarcas" : "editar.avisoFirmadoBreve";
    return p.contenido === "restringido" ? "editar.avisoRestringido" : null;
  }
  if (p.marcas === "certificado") return p.contenido === "firmado" ? "editar.avisoFirmadoSinMarcas" : "editar.avisoCertificado";
  return p.marcas === "restringido" ? "editar.avisoSinAnotar" : null;
}
