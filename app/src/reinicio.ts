// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { Confirmacion } from "./dialogos/DialogoConfirmar";
import { t } from "./i18n";
import { conCambios, type Pestana } from "./pestanas/estado";

/** ¿Alguna pestaña tiene cambios sin guardar? (La misma regla que «Salir».) */
export const hayCambiosSinGuardar = (pestanas: readonly Pestana[]): boolean => pestanas.some(conCambios);

/** Lo que `pedirReinicio` necesita de la app (la registra `App` al montarse). */
export interface DependenciasReinicio {
  /** ¿Hay pestañas con cambios sin guardar? */
  hayCambios: () => boolean;
  /** El diálogo de confirmación de la app (`DialogoConfirmar`). */
  confirmar: (c: Confirmacion) => Promise<boolean>;
  /** Reinicia de verdad (en la app: avisa al proceso que no hay cambios y llama a `relaunch()`). */
  reiniciar: () => Promise<void>;
}

let deps: DependenciasReinicio | null = null;

/** Registra la app; devuelve la función para quitarla. */
export function registrarReinicio(d: DependenciasReinicio): () => void {
  deps = d;
  return () => {
    if (deps === d) deps = null;
  };
}

/**
 * Reinicia NCS PDF (para cambiar el idioma o terminar una actualización). Con pestañas con cambios sin guardar,
 * antes pregunta, como al salir; si el usuario no acepta, no hace nada. Devuelve si se pidió el reinicio.
 */
export async function pedirReinicio(motivo: "idioma" | "actualizacion"): Promise<boolean> {
  const d = deps;
  if (!d) return false;
  if (d.hayCambios()) {
    const si = await d.confirmar({
      titulo: t(`reinicio.titulo.${motivo}`),
      texto: t("reinicio.conCambios"),
      confirmar: t("reinicio.reiniciar"),
      cancelar: t("reinicio.cancelar"),
      peligro: true,
    });
    if (!si) return false;
  }
  await d.reiniciar();
  return true;
}
