// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { idioma } from "./i18n";
import { cargarPlataforma } from "./plataforma";
import "./estilos.css";

document.documentElement.lang = idioma;
// La plataforma decide textos y funciones: se conoce antes de mostrar nada (una llamada local, sin espera visible).
cargarPlataforma().finally(() =>
  createRoot(document.getElementById("raiz")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  ),
);
