// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { IdHerramienta } from "./herramientas";

// Íconos propios: cada uno es una hoja (o varias) que muestra la operación. Trazo de 1,6 en una grilla de 24.

const Hoja = ({ x = 6, y = 3, w = 12, h = 18 }: { x?: number; y?: number; w?: number; h?: number }) => (
  <>
    <path d={`M${x} ${y}h${w - 4}l4 4v${h - 4}H${x}z`} />
    <path d={`M${x + w - 4} ${y}v4h4`} />
  </>
);

const DIBUJOS: Record<IdHerramienta, React.ReactNode> = {
  abrir: (
    <>
      <Hoja />
      <path d="M9 11h6M9 14h6M9 17h4" />
    </>
  ),
  imprimir: (
    <>
      <path d="M7 9V3h10v6" />
      <rect x="3" y="9" width="18" height="8" rx="2" />
      <path d="M7 14h10v7H7z" />
    </>
  ),
  juntar: (
    <>
      <Hoja x={2} y={2} w={9} h={12} />
      <Hoja x={13} y={2} w={9} h={12} />
      <path d="M6.5 16.5 12 21l5.5-4.5" />
    </>
  ),
  organizar: (
    <>
      <rect x="3" y="3" width="7" height="8" rx="1" />
      <rect x="14" y="3" width="7" height="8" rx="1" />
      <rect x="3" y="13" width="7" height="8" rx="1" />
      <rect x="14" y="13" width="7" height="8" rx="1" strokeDasharray="2 2" />
    </>
  ),
  separar: (
    <>
      <path d="M6 3h8l4 4v4M6 3v8" />
      <path d="M14 3v4h4" />
      <path d="M3 12.5h2m3 0h2m3 0h2m3 0h3" />
      <path d="M6 15v6h12v-6" />
    </>
  ),
  extraer: (
    <>
      <Hoja x={3} />
      <path d="M12 13h9m-3-3 3 3-3 3" />
    </>
  ),
  rotar: (
    <>
      <Hoja x={4} y={5} w={10} h={16} />
      <path d="M15 4.5a6 6 0 0 1 5 5.5" />
      <path d="m20.5 6.5-.5 3.5-3.3-1.2" />
    </>
  ),
  firmaDibujada: (
    <>
      <path d="M3 16c2-5 4-8 5-6s-2 7 0 7 3-6 5-6 1 5 3 5 3-2 5-3" />
      <path d="M3 21h18" />
    </>
  ),
  timbre: (
    <>
      <path d="M9 3h6v5l-1 3h-4l-1-3z" />
      <path d="M4 14h16v3H4z" />
      <path d="M6 21h12" />
    </>
  ),
  firmaDigital: (
    <>
      <path d="M12 3 4 6v6c0 4.5 3.4 7.8 8 9 4.6-1.2 8-4.5 8-9V6z" />
      <path d="m8.5 12 2.5 2.5 4.5-5" />
    </>
  ),
  editarTexto: (
    <>
      <Hoja />
      <path d="M9 10h6M9 13h3" />
      <path d="m11 19 .7-2.6 4.6-4.6 1.9 1.9-4.6 4.6z" />
    </>
  ),
  agregarTexto: (
    <>
      <Hoja />
      <path d="M9 10V9h6v1M12 9v8M11 17h2" />
    </>
  ),
  anotar: (
    <>
      <Hoja />
      <path d="M9 11h6" strokeWidth="3" opacity="0.5" />
      <path d="M9 15h6" />
    </>
  ),
  aWord: (
    <>
      <Hoja x={2} y={4} w={9} h={14} />
      <path d="M13 11h5m-2-2 2 2-2 2" />
      <path d="M19 6h3v14h-3" />
    </>
  ),
  aImagenes: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <circle cx="9" cy="9.5" r="1.8" />
      <path d="m21 16-5-5-9 9" />
    </>
  ),
  aTexto: (
    <>
      <path d="M4 5h9M8.5 5v9" />
      <path d="M15 9h5M15 13h5M4 18h16" />
    </>
  ),
  aPdf: (
    <>
      <path d="M2 6h3v14H2" />
      <path d="M6 11h5m-2-2 2 2-2 2" />
      <Hoja x={13} y={4} w={9} h={14} />
    </>
  ),
};

export function Icono({ id }: { id: IdHerramienta }) {
  return (
    <svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {DIBUJOS[id]}
    </svg>
  );
}
