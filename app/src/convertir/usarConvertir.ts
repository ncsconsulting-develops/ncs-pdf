// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { dirname, desktopDir } from "@tauri-apps/api/path";
import { open } from "@tauri-apps/plugin-dialog";
import { createElement, useCallback, useRef, useState, type ReactNode } from "react";
import * as api from "../api";
import type { Confirmacion } from "../dialogos/DialogoConfirmar";
import { t } from "../i18n";
import { funciones } from "../plataforma";
import { extensionesAPdf, nombreArchivo, nombreDestino, nombresImagenes, planAPdf, sinExtension, type Avance } from "./archivos";
import { DialogoImagenes, type EleccionImagenes } from "./DialogoImagenes";
import { DialogoLibreOffice } from "./DialogoLibreOffice";
import { DialogoProgreso, type Progreso } from "./DialogoProgreso";

// Flujos de «Convertir» (etapa 6): a Word, a texto, a imágenes y a PDF. App.tsx solo los engancha a la cinta,
// la pantalla de inicio, el menú y los archivos soltados. Una conversión a la vez; mientras corre se puede leer.

/**
 * El PDF abierto que se convierte. `conCambios`: la pestaña tiene cambios sin guardar (organizar, firmar, editar);
 * se convierte el archivo guardado, así que antes se pregunta.
 */
export interface DocConvertir { id: api.DocId; ruta: string; total: number; conCambios?: boolean }

export interface Enganches {
  confirmar: (c: Confirmacion) => Promise<boolean>;
  /** Diálogo de guardar del sistema (confirma si reemplaza); devuelve la ruta con `ext`, o null. */
  pedirDestino: (carpeta: string, nombre: string, ext: string, filtro: string) => Promise<string | null>;
  /** Aviso arriba del documento; con `revelar`, ofrece «Mostrar en el Finder». */
  avisar: (texto: string, revelar?: string | null) => void;
  /** Antes de escribir un PDF encima de uno abierto con cambios sin guardar: pregunta. */
  confirmarSobrescribir: (destino: string) => Promise<boolean>;
  /** Abre (o recarga) el PDF que salió de la conversión. */
  abrirPdf: (ruta: string) => Promise<void>;
}

/** Cada cuánto se redibuja la barra (la descarga avisa cada 64 KB). */
const INTERVALO_AVANCE = 100;

const carpetaDe = async (ruta: string) => {
  try {
    return await dirname(ruta);
  } catch {
    return desktopDir();
  }
};

export function usarConvertir(enganches: Enganches) {
  const e = useRef(enganches);
  e.current = enganches;
  const [progreso, setProgreso] = useState<Progreso | null>(null);
  const [pideImagenes, setPideImagenes] = useState<{ total: number; resolver: (x: EleccionImagenes | null) => void } | null>(null);
  const [pideLibreOffice, setPideLibreOffice] = useState<{ puedeDescargar: boolean; resolver: (bajar: boolean) => void } | null>(null);
  const ocupadoRef = useRef(false);
  const [ocupado, setOcupado] = useState(false);

  /** Corre un flujo entero (diálogos incluidos) si no hay otro; los errores se avisan y cancelar no es un error. */
  const flujo = useCallback(async (f: () => Promise<void>) => {
    if (ocupadoRef.current) return e.current.avisar(t("convertir.error.Ocupado"));
    ocupadoRef.current = true;
    setOcupado(true);
    try {
      await f();
    } catch (err) {
      if (!api.esCancelado(err)) e.current.avisar(t("convertir.fallo", { motivo: api.mensajeConversion(err, t) }));
    } finally {
      ocupadoRef.current = false;
      setOcupado(false);
    }
  }, []);

  /** Muestra el avance de `tarea` (redibujado cada INTERVALO_AVANCE ms como mucho) hasta que termina. */
  const conAvance = useCallback(async <R>(p: Pick<Progreso, "titulo" | "unidad" | "texto">, tarea: (alAvanzar: (a: Avance) => void) => Promise<R>): Promise<R> => {
    let ultimo: Avance | null = null;
    let reloj: number | null = null;
    setProgreso({ ...p, avance: null, cancelando: false });
    const alAvanzar = (a: Avance) => {
      ultimo = a;
      reloj ??= window.setTimeout(() => {
        reloj = null;
        setProgreso((x) => x && { ...x, avance: ultimo });
      }, INTERVALO_AVANCE);
    };
    try {
      return await tarea(alAvanzar);
    } finally {
      if (reloj != null) window.clearTimeout(reloj);
      setProgreso(null);
    }
  }, []);

  const cancelar = useCallback(() => {
    setProgreso((x) => x && { ...x, cancelando: true });
    api.cancelarConversion().catch(() => {});
  }, []);

  /** Si la pestaña tiene cambios sin guardar, avisa que no se incluyen. Devuelve si el usuario sigue. */
  const seguirSinCambios = useCallback(
    async (doc: DocConvertir) =>
      !doc.conCambios ||
      e.current.confirmar({
        titulo: t("convertir.cambiosTitulo"),
        texto: t("convertir.cambiosTexto"),
        confirmar: t("convertir.cambiosSeguir"),
        cancelar: t("organizar.cancelar"),
      }),
    [],
  );

  const aArchivo = useCallback(
    (doc: DocConvertir, tipo: "word" | "texto") =>
      flujo(async () => {
        if (!(await seguirSinCambios(doc))) return;
        const ext = tipo === "word" ? "docx" : "txt";
        const filtro = tipo === "word" ? "Word" : t("convertir.filtroTexto");
        const destino = await e.current.pedirDestino(await carpetaDe(doc.ruta), nombreDestino(doc.ruta, ext), ext, filtro);
        if (!destino) return;
        const titulo = t(`convertir.titulo.${tipo}`);
        if (tipo === "word") {
          await conAvance({ titulo, unidad: "paginas" }, (av) => api.convertirAWord(doc.id, destino, av));
          e.current.avisar(t("convertir.guardado", { nombre: nombreArchivo(destino) }), destino);
          return;
        }
        const caracteres = await conAvance({ titulo, unidad: "paginas" }, (av) => api.convertirATexto(doc.id, destino, av));
        e.current.avisar(caracteres === 0 ? t("convertir.sinTexto") : t("convertir.guardado", { nombre: nombreArchivo(destino) }), destino);
      }),
    [flujo, conAvance, seguirSinCambios],
  );
  const aWord = useCallback((doc: DocConvertir) => aArchivo(doc, "word"), [aArchivo]);
  const aTexto = useCallback((doc: DocConvertir) => aArchivo(doc, "texto"), [aArchivo]);

  const aImagenes = useCallback(
    (doc: DocConvertir) =>
      flujo(async () => {
        if (!(await seguirSinCambios(doc))) return;
        const eleccion = await new Promise<EleccionImagenes | null>((resolver) => setPideImagenes({ total: doc.total, resolver }));
        if (!eleccion) return;
        const carpeta = await open({ directory: true, defaultPath: await carpetaDe(doc.ruta) });
        if (typeof carpeta !== "string") return;
        const base = sinExtension(doc.ruta);
        // `convertir_a_imagenes` reemplaza sin preguntar: se pregunta aquí.
        const ya = await api.archivosExistentes(carpeta, nombresImagenes(base, eleccion.paginas, doc.total, eleccion.formato));
        if (ya.length) {
          const si = await e.current.confirmar(
            ya.length === 1
              ? { titulo: t("organizar.reemplazarTitulo", { nombre: ya[0] }), texto: t("organizar.reemplazarTexto"), confirmar: t("convertir.imagenes.reemplazar"), cancelar: t("convertir.imagenes.cancelar"), peligro: true }
              : { titulo: t("convertir.imagenes.existen", { n: ya.length }), texto: t("convertir.imagenes.existenTexto", { nombre: ya[0] }), confirmar: t("convertir.imagenes.reemplazar"), cancelar: t("convertir.imagenes.cancelar"), peligro: true },
          );
          if (!si) return;
        }
        const rutas = await conAvance({ titulo: t("convertir.titulo.imagenes"), unidad: "paginas" }, (av) =>
          api.convertirAImagenes(doc.id, { ...eleccion, carpeta, base }, av),
        );
        e.current.avisar(t("convertir.imagenesGuardadas", { n: rutas.length, carpeta }), rutas[0] ?? null);
      }),
    [flujo, conAvance, seguirSinCambios],
  );

  /** Si falta LibreOffice, ofrece bajarlo (y lo baja). Devuelve si ya se puede convertir. */
  const asegurarLibreOffice = useCallback(async (): Promise<boolean> => {
    const estado = await api.estadoLibreOffice();
    if (estado.disponible) return true;
    const bajar = await new Promise<boolean>((resolver) => setPideLibreOffice({ puedeDescargar: estado.puedeDescargar, resolver }));
    if (!bajar) return false;
    await conAvance({ titulo: t("convertir.titulo.descarga"), unidad: "bytes" }, (av) => api.descargarLibreOffice(av));
    return true;
  }, [conAvance]);

  /** Imágenes o un documento de oficina a PDF. Sin `dadas`, se eligen con el diálogo de abrir. */
  const aPdf = useCallback(
    (dadas?: string[]) =>
      flujo(async () => {
        let rutas = dadas;
        if (!rutas) {
          const elegidos = await open({ multiple: true, filters: [{ name: t("convertir.filtro"), extensions: extensionesAPdf(funciones().heic) }] });
          rutas = [elegidos ?? []].flat();
        }
        if (!rutas.length) return;
        const plan = planAPdf(rutas, funciones().heic);
        if ("error" in plan) return e.current.avisar(t(`convertir.plan.${plan.error}`, { nombre: plan.nombre ?? "" }));
        if (plan.tipo === "oficina" && !(await asegurarLibreOffice())) return;
        const primera = plan.tipo === "oficina" ? plan.ruta : plan.rutas[0];
        const destino = await e.current.pedirDestino(await carpetaDe(primera), nombreDestino(primera, "pdf"), "pdf", "PDF");
        if (!destino || !(await e.current.confirmarSobrescribir(destino))) return;
        const titulo = t("convertir.titulo.pdf");
        await conAvance(
          plan.tipo === "oficina"
            ? { titulo, unidad: "indeterminada", texto: t("convertir.progreso.convirtiendo", { nombre: nombreArchivo(primera) }) }
            : { titulo, unidad: "archivos" },
          (av) => api.convertirAPdf(plan.tipo === "oficina" ? [plan.ruta] : plan.rutas, destino, av),
        );
        e.current.avisar(t("convertir.guardado", { nombre: nombreArchivo(destino) }), destino);
        await e.current.abrirPdf(destino);
      }),
    [flujo, conAvance, asegurarLibreOffice],
  );

  const dialogos: ReactNode[] = [];
  if (pideImagenes)
    dialogos.push(
      createElement(DialogoImagenes, {
        key: "imagenes",
        total: pideImagenes.total,
        onCancelar: () => {
          pideImagenes.resolver(null);
          setPideImagenes(null);
        },
        onAceptar: (x) => {
          pideImagenes.resolver(x);
          setPideImagenes(null);
        },
      }),
    );
  if (pideLibreOffice)
    dialogos.push(
      createElement(DialogoLibreOffice, {
        key: "libreoffice",
        puedeDescargar: pideLibreOffice.puedeDescargar,
        onResponder: (bajar) => {
          pideLibreOffice.resolver(bajar);
          setPideLibreOffice(null);
        },
      }),
    );
  if (progreso) dialogos.push(createElement(DialogoProgreso, { key: "progreso", ...progreso, onCancelar: cancelar }));

  return { ocupado, aWord, aTexto, aImagenes, aPdf, dialogos };
}
