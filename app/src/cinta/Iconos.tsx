// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import type { ReactNode } from "react";
import type { IdHerramientaCinta } from "./definicion";

// Íconos de la cinta: trazo de 1,6 en una grilla de 24, como los de la pantalla de inicio.

const Hoja = ({ x = 6, y = 3, w = 12, h = 18 }: { x?: number; y?: number; w?: number; h?: number }) => (
  <>
    <path d={`M${x} ${y}h${w - 4}l4 4v${h - 4}H${x}z`} />
    <path d={`M${x + w - 4} ${y}v4h4`} />
  </>
);

const Lupa = ({ signo }: { signo?: "+" | "-" }) => (
  <>
    <circle cx="10.5" cy="10.5" r="6" />
    <path d="m15 15 5.5 5.5" />
    {signo && <path d="M8 10.5h5" />}
    {signo === "+" && <path d="M10.5 8v5" />}
  </>
);

const DIBUJOS: Record<IdHerramientaCinta, ReactNode> = {
  abrir: (
    <>
      <path d="M3 7V5a1 1 0 0 1 1-1h5l2 2h8a1 1 0 0 1 1 1v2" />
      <path d="M3 19 5.5 9.5A1 1 0 0 1 6.5 9H21l-3 10z" />
    </>
  ),
  guardarComo: (
    <>
      <path d="M5 3h11l3 3v15H5z" />
      <path d="M8 3v5h7V3M8 21v-7h8v7" />
    </>
  ),
  imprimir: (
    <>
      <path d="M7 9V3h10v6" />
      <rect x="3" y="9" width="18" height="8" rx="2" />
      <path d="M7 14h10v7H7z" />
    </>
  ),
  buscar: <Lupa />,
  alejar: <Lupa signo="-" />,
  acercar: <Lupa signo="+" />,
  ajustar: (
    <>
      <path d="M3 12h18M3 12l3-3M3 12l3 3M21 12l-3-3M21 12l-3 3" />
      <path d="M3 4v16M21 4v16" />
    </>
  ),
  miniaturas: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="M9 4v16M5 8h2M5 11h2M5 14h2" />
    </>
  ),
  rotarIzq: (
    <>
      <path d="M9 4.5A6 6 0 0 0 4 10" />
      <path d="m3.5 6.5.5 3.5 3.3-1.2" />
      <Hoja x={10} y={5} w={10} h={16} />
    </>
  ),
  rotarDer: (
    <>
      <Hoja x={4} y={5} w={10} h={16} />
      <path d="M15 4.5a6 6 0 0 1 5 5.5" />
      <path d="m20.5 6.5-.5 3.5-3.3-1.2" />
    </>
  ),
  borrar: (
    <>
      <path d="M4 7h16M10 3h4M6 7l1 14h10l1-14" />
      <path d="M10 11v6M14 11v6" />
    </>
  ),
  insertar: (
    <>
      <Hoja x={3} />
      <path d="M18 9v8M14 13h8" />
    </>
  ),
  extraer: (
    <>
      <Hoja x={3} />
      <path d="M12 13h9m-3-3 3 3-3 3" />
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
  juntar: (
    <>
      <Hoja x={2} y={2} w={9} h={12} />
      <Hoja x={13} y={2} w={9} h={12} />
      <path d="M6.5 16.5 12 21l5.5-4.5" />
    </>
  ),
  deshacer: (
    <>
      <path d="M9 14 4 9l5-5" />
      <path d="M4 9h10a6 6 0 0 1 0 12h-3" />
    </>
  ),
  rehacer: (
    <>
      <path d="m15 14 5-5-5-5" />
      <path d="M20 9H10a6 6 0 0 0 0 12h3" />
    </>
  ),
  guardar: (
    <>
      <path d="M5 3h11l3 3v15H5z" />
      <path d="M8 3v5h7V3M8 21v-7h8v7" />
    </>
  ),
  colocar: (
    <>
      <path d="M3 15c2-5 4-8 5-6s-2 7 0 7 3-6 5-6 1 4 3 4" />
      <path d="M3 20h12" />
      <path d="M19 13v8M15 17h8" />
    </>
  ),
  dibujar: (
    <>
      <path d="m15 4 5 5L9 20H4v-5z" />
      <path d="m13 6 5 5" />
    </>
  ),
  importar: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <circle cx="9" cy="10" r="2" />
      <path d="m21 16-5-5-9 9" />
    </>
  ),
  lugares: (
    <>
      <rect x="3" y="11" width="18" height="8" rx="1.5" strokeDasharray="3 2" />
      <path d="M6 16h7" />
      <path d="M12 3v5m-2.5-2.5L12 8l2.5-2.5" />
    </>
  ),
  quitarTodas: (
    <>
      <path d="M3 15c2-5 4-8 5-6s-2 7 0 7 3-6 5-6 1 4 3 4" />
      <path d="m16 4 5 5m0-5-5 5" />
    </>
  ),
  verificarFirmas: (
    <>
      <path d="M12 3 4.5 6v5.5c0 4.5 3.2 8.2 7.5 9.5 4.3-1.3 7.5-5 7.5-9.5V6z" />
      <path d="m8.5 12 2.5 2.5 4.5-5" />
    </>
  ),
  firmaDigital: (
    <>
      <rect x="3" y="5" width="13" height="10" rx="1.5" />
      <path d="M6 9h7M6 12h4" />
      <circle cx="17.5" cy="15.5" r="3" />
      <path d="m16 18.2-.8 3.3 2.3-1.2 2.3 1.2-.8-3.3" />
    </>
  ),
  // Deshacer y rehacer en Firmar: los mismos dibujos que en Organizar (cada pestaña tiene sus herramientas).
  deshacerFirmas: (
    <>
      <path d="M9 14 4 9l5-5" />
      <path d="M4 9h10a6 6 0 0 1 0 12h-3" />
    </>
  ),
  rehacerFirmas: (
    <>
      <path d="m15 14 5-5-5-5" />
      <path d="M20 9H10a6 6 0 0 0 0 12h3" />
    </>
  ),
  iniciales: (
    <>
      <Hoja x={3} y={2} w={11} h={15} />
      <Hoja x={9} y={6} w={11} h={15} />
      <path d="M12 18.5c.8-1.6 1.6-2.6 2-2s-.6 2.3.2 2.3 1.2-2 2-2 .4 1.3 1.3 1.3" />
    </>
  ),
  guardarFirmado: (
    <>
      <path d="M5 3h11l3 3v15H5z" />
      <path d="M8 16c1.5-3 3-5 3.5-3.5S10 17 12 16.5s2-3 4-2.5" />
    </>
  ),
};

export function IconoCinta({ id }: { id: IdHerramientaCinta }) {
  return (
    <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {DIBUJOS[id]}
    </svg>
  );
}
