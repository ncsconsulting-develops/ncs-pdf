// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Imprimir fuera de macOS (WebView2 y WebKitGTK no tienen PDFKit): las páginas se piden como imágenes al protocolo
// `ncspdf:` (como el visor), van a un contenedor que solo se ve al imprimir (`@media print` en estilos.css), una por
// hoja, y se abre el diálogo del sistema con `window.print()`. Los errores son los mismos códigos que en macOS
// (`mensajeImpresion` en api.ts).
import type { DocId, DocInfo, PageSize } from "../api";

/** Resoluciones que se prueban, de mayor a menor (puntos por pulgada). */
export const PPP = [200, 150, 120, 100, 72];
/**
 * Píxeles de todas las páginas juntas que se aceptan antes de bajar la resolución: decodificadas ocupan 4 bytes cada
 * uno (≈ 1 GB). Una hoja A4 a 150 ppp son ≈ 2,2 millones: unas 115 hojas; a 72 ppp, unas 500.
 */
export const PRESUPUESTO_PIXELES = 250_000_000;
/** Imágenes que se piden a la vez (el motor dibuja de a una; así no se acumulan PNG en vuelo). */
export const EN_PARALELO = 4;

const pixeles = (p: PageSize, ppp: number) => Math.ceil((p.width * ppp) / 72) * Math.ceil((p.height * ppp) / 72);

/** La mayor resolución de `PPP` cuyas páginas entran en el presupuesto; si ninguna entra, la menor. */
export function pppImpresion(paginas: PageSize[], presupuesto = PRESUPUESTO_PIXELES): number {
  for (const ppp of PPP) if (paginas.reduce((s, p) => s + pixeles(p, ppp), 0) <= presupuesto) return ppp;
  return PPP[PPP.length - 1];
}

/** Orientación de la hoja: la de todas las páginas si coinciden; si se mezclan, la que elija el usuario. */
export function orientacion(paginas: PageSize[]): "portrait" | "landscape" | "auto" {
  if (!paginas.length) return "auto";
  const apaisadas = paginas.filter((p) => p.width > p.height).length;
  return apaisadas === 0 ? "portrait" : apaisadas === paginas.length ? "landscape" : "auto";
}

/** Código de error antes de empezar (null: se puede imprimir). */
export function errorAntesDeImprimir(info: DocInfo): "Restringido" | null {
  return info.permite_imprimir ? null : "Restringido";
}

/** Una impresión a la vez: `tomar` devuelve false si ya hay una en curso. */
export class Turno {
  private ocupado = false;
  tomar(): boolean {
    if (this.ocupado) return false;
    this.ocupado = true;
    return true;
  }
  soltar() {
    this.ocupado = false;
  }
}

/**
 * Espera a que termine la impresión. `imprimir` es `window.print()`: en algunos motores vuelve al cerrar el diálogo y en
 * otros enseguida. Termina con `afterprint`; si `imprimir` volvió y `afterprint` no llegó en `gracia` ms, con la
 * primera señal de que el usuario volvió a la ventana (`focus` o `pointerdown`), para no dejar el turno tomado.
 */
export function esperarFinImpresion(ventana: EventTarget, imprimir: () => void, gracia = 1000): Promise<void> {
  return new Promise((resolver) => {
    let hecho = false;
    let reloj: ReturnType<typeof setTimeout> | undefined;
    const eventos = ["afterprint", "focus", "pointerdown"];
    const terminar = () => {
      if (hecho) return;
      hecho = true;
      if (reloj) clearTimeout(reloj);
      for (const e of eventos) ventana.removeEventListener(e, alEvento);
      resolver();
    };
    let vigilarRegreso = false;
    function alEvento(ev: Event) {
      if (ev.type === "afterprint" || vigilarRegreso) terminar();
    }
    for (const e of eventos) ventana.addEventListener(e, alEvento);
    try {
      imprimir();
    } catch {
      terminar();
      return;
    }
    if (!hecho) reloj = setTimeout(() => (vigilarRegreso = true), gracia);
  });
}

/** Corre `tareas` con a lo sumo `n` a la vez; corta en el primer error. */
export async function enParalelo(tareas: Array<() => Promise<void>>, n = EN_PARALELO): Promise<void> {
  let siguiente = 0;
  let fallo = false;
  const trabajador = async () => {
    while (!fallo && siguiente < tareas.length) {
      const i = siguiente++;
      try {
        await tareas[i]();
      } catch (e) {
        fallo = true;
        throw e;
      }
    }
  };
  await Promise.all(Array.from({ length: Math.min(n, tareas.length) }, trabajador));
}

const turno = new Turno();

/**
 * Imprime el documento `id` desde la interfaz. Falla con un código: `Restringido`, `Ocupado` o `Ilegible` (una página
 * no se pudo dibujar). `alPreparar` se llama antes de pedir las páginas y `alAbrir` justo antes del diálogo.
 */
export async function imprimirEnInterfaz(
  id: DocId,
  info: DocInfo,
  urlPagina: (id: DocId, pagina: number, escala: number) => string,
  avisos: { alPreparar?: () => void; alAbrir?: () => void } = {},
): Promise<void> {
  const error = errorAntesDeImprimir(info);
  if (error) throw error;
  if (!turno.tomar()) throw "Ocupado";
  const contenedor = document.createElement("div");
  contenedor.id = "impresion";
  contenedor.setAttribute("aria-hidden", "true");
  try {
    avisos.alPreparar?.();
    const escala = pppImpresion(info.pages) / 72;
    const hoja = orientacion(info.pages);
    const estilo = document.createElement("style");
    estilo.textContent = hoja === "auto" ? "" : `@page { size: ${hoja}; }`;
    contenedor.appendChild(estilo);
    const imagenes = info.pages.map(() => {
      const img = document.createElement("img");
      img.alt = "";
      contenedor.appendChild(img);
      return img;
    });
    document.body.appendChild(contenedor);
    await enParalelo(
      imagenes.map((img, i) => async () => {
        img.src = urlPagina(id, i, escala);
        try {
          await img.decode();
        } catch {
          throw "Ilegible";
        }
      }),
    );
    avisos.alAbrir?.();
    // Un cuadro para que el motor tenga todo pintado antes del diálogo.
    await new Promise((r) => requestAnimationFrame(() => r(null)));
    await esperarFinImpresion(window, () => window.print());
  } finally {
    for (const img of contenedor.querySelectorAll("img")) img.removeAttribute("src");
    contenedor.remove();
    turno.soltar();
  }
}
