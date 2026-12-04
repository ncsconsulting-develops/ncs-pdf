// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { DocInfo, EstampaUi, TextoFecha } from "../api";
import { aRect, cajaGirada, normalizarGrados, type Caja } from "./colocar";
import { formatearFecha, posicionFecha, type FormatoFecha, type LadoFecha } from "./fecha";
import type { Tam } from "./colocar";

/** Una firma colocada en una página, todavía sin guardar. */
export interface Colocada {
  clave: string;
  /** Id de la firma en la biblioteca. */
  firma: string;
  pagina: number;
  /** Caja sin girar; lo que se ve es esta caja girada `rotacion` grados alrededor de su centro. */
  caja: Caja;
  /** ¿Lleva la fecha? */
  fecha: boolean;
  /** Giro en grados, horario, en [0, 360). */
  rotacion: number;
}

/** Formato y posición de las fechas del documento (comunes a todas sus firmas). */
export interface FechaDoc {
  formato: FormatoFecha;
  lado: LadoFecha;
}

/** Lo que guarda el historial de deshacer: las firmas y la fecha del documento. */
export interface Paso {
  colocadas: Colocada[];
  fecha?: FechaDoc;
}

/** Firmas colocadas en un documento (una pestaña), la seleccionada y el historial (como en Organizar). */
export interface Firmar {
  colocadas: Colocada[];
  seleccion: string | null;
  /** Fecha elegida para este documento; sin elegir, vale la preferencia general. */
  fecha?: FechaDoc;
  pasado: Paso[];
  futuro: Paso[];
  /** Grupo del último cambio: los cambios seguidos del mismo grupo (un arrastre) son un solo paso. */
  grupo: string | null;
}

const MAX_HISTORIAL = 100;

export const vacio = (): Firmar => ({ colocadas: [], seleccion: null, pasado: [], futuro: [], grupo: null });

/** La selección sigue si la firma sigue. */
const seleccionValida = (colocadas: Colocada[], sel: string | null) => (colocadas.some((c) => c.clave === sel) ? sel : null);

/** Aplica un cambio guardando el estado anterior en el historial (salvo que siga el mismo `grupo`). */
function cambiar(f: Firmar, colocadas: Colocada[], fecha: FechaDoc | undefined, grupo: string | null = null, seleccion = f.seleccion): Firmar {
  const seguido = grupo !== null && grupo === f.grupo;
  return {
    colocadas,
    fecha,
    seleccion: seleccionValida(colocadas, seleccion),
    pasado: seguido ? f.pasado : [...f.pasado, { colocadas: f.colocadas, fecha: f.fecha }].slice(-MAX_HISTORIAL),
    futuro: seguido ? f.futuro : [],
    grupo,
  };
}

const igual = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Cambia una firma; si en realidad no cambia nada, no suma un paso al historial. */
const conColocada = (f: Firmar, clave: string, g: (c: Colocada) => Colocada, grupo: string | null = null): Firmar => {
  const actual = f.colocadas.find((c) => c.clave === clave);
  if (!actual) return f;
  const nueva = g(actual);
  if (igual(nueva, actual)) return f;
  return cambiar(f, f.colocadas.map((c) => (c.clave === clave ? nueva : c)), f.fecha, grupo);
};

export const agregar = (f: Firmar, c: Colocada): Firmar => cambiar(f, [...f.colocadas, c], f.fecha, null, c.clave);

/** Varias firmas de una vez (iniciales en cada hoja): un solo paso para deshacer. */
export const agregarVarias = (f: Firmar, cs: Colocada[]): Firmar =>
  cs.length === 0 ? f : cambiar(f, [...f.colocadas, ...cs], f.fecha, null, cs[0].clave);

/** Cambia la caja. Con `grupo` (un arrastre, las flechas seguidas), los cambios seguidos se deshacen juntos. */
export const actualizar = (f: Firmar, clave: string, caja: Caja, grupo: string | null = null): Firmar =>
  conColocada(f, clave, (c) => ({ ...c, caja }), grupo);

/** Gira la firma a `grados` (y, si viene, con la caja corrida para que se vea entera). */
export const girar = (f: Firmar, clave: string, grados: number, caja?: Caja, grupo: string | null = null): Firmar =>
  conColocada(f, clave, (c) => ({ ...c, rotacion: normalizarGrados(grados), caja: caja ?? c.caja }), grupo);

export function quitar(f: Firmar, clave: string): Firmar {
  if (!f.colocadas.some((c) => c.clave === clave)) return f;
  return cambiar(f, f.colocadas.filter((c) => c.clave !== clave), f.fecha);
}

export const quitarTodas = (f: Firmar): Firmar => (f.colocadas.length === 0 ? f : cambiar(f, [], f.fecha));

/** Seleccionar no es un cambio del documento: no entra al historial. */
export const seleccionar = (f: Firmar, clave: string | null): Firmar => (f.seleccion === clave ? f : { ...f, seleccion: clave, grupo: null });

export const conFecha = (f: Firmar, clave: string, fecha: boolean): Firmar => conColocada(f, clave, (c) => ({ ...c, fecha }));

/**
 * Elige el formato y la posición de la fecha del documento. `vigente` es la que regía sin elegir (la preferencia):
 * deshacer vuelve a ella, aunque la preferencia ya haya cambiado.
 */
export function conFormatoFecha(f: Firmar, fecha: FechaDoc, vigente: FechaDoc | undefined): Firmar {
  const antes = f.fecha ?? vigente;
  if (igual(antes, fecha)) return f;
  return cambiar({ ...f, fecha: antes }, f.colocadas, fecha);
}

export function deshacer(f: Firmar): Firmar {
  const previo = f.pasado[f.pasado.length - 1];
  if (!previo) return f;
  return {
    ...previo,
    seleccion: seleccionValida(previo.colocadas, f.seleccion),
    pasado: f.pasado.slice(0, -1),
    futuro: [...f.futuro, { colocadas: f.colocadas, fecha: f.fecha }],
    grupo: null,
  };
}

export function rehacer(f: Firmar): Firmar {
  const siguiente = f.futuro[f.futuro.length - 1];
  if (!siguiente) return f;
  return {
    ...siguiente,
    seleccion: seleccionValida(siguiente.colocadas, f.seleccion),
    pasado: [...f.pasado, { colocadas: f.colocadas, fecha: f.fecha }],
    futuro: f.futuro.slice(0, -1),
    grupo: null,
  };
}

/** Quita las colocaciones de una firma que se borró de la biblioteca, también del historial (su imagen ya no está). */
export function quitarFirma(f: Firmar, id: string): Firmar {
  const limpiar = (p: Paso): Paso => ({ ...p, colocadas: p.colocadas.filter((c) => c.firma !== id) });
  const colocadas = f.colocadas.filter((c) => c.firma !== id);
  return {
    ...f,
    colocadas,
    seleccion: seleccionValida(colocadas, f.seleccion),
    pasado: f.pasado.map(limpiar),
    futuro: f.futuro.map(limpiar),
    grupo: null,
  };
}

/** Lo que se manda al motor para guardar: las firmas y una fecha por cada firma que la lleva. */
export function paraGuardar(
  f: Firmar,
  fecha: { formato: FormatoFecha; lado: LadoFecha; idioma: "es" | "en"; hoy: Date; tamano: number },
  paginas: Tam[],
): { estampas: EstampaUi[]; textos: TextoFecha[] } {
  const { tamano } = fecha;
  const texto = formatearFecha(fecha.hoy, fecha.formato, fecha.idioma);
  return {
    estampas: f.colocadas.map((c) => ({ pagina: c.pagina, firma: c.firma, rect: aRect(c.caja), rotacion: c.rotacion })),
    textos: f.colocadas
      .filter((c) => c.fecha)
      .map((c) => ({
        pagina: c.pagina,
        ...posicionFecha(cajaGirada(c.caja, c.rotacion), tamano, fecha.lado, texto, paginas[c.pagina]),
        tamano,
        texto,
      })),
  };
}

/**
 * Qué avisar antes de guardar una copia firmada (avisos, no bloqueos): `digital`, las firmas digitales se conservan
 * con una actualización incremental; `restringido`, el autor no permite modificaciones (la firma se agrega igual, pero
 * otros programas pueden marcarla como no autorizada).
 */
export function avisosAlFirmar(info: DocInfo): Array<"digital" | "restringido"> {
  const avisos: Array<"digital" | "restringido"> = [];
  if (info.firmas_digitales) avisos.push("digital");
  if (!info.permite_editar) avisos.push("restringido");
  return avisos;
}
