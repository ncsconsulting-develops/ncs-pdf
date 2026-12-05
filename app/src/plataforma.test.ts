// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { expect, test } from "vitest";
import { funcionesDe, plataformaDe } from "./plataforma";

const UA = {
  mac: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)",
  windows: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
  linux: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15",
};

test("plataformaDe: manda el comando; sin él, el agente de usuario; ante la duda, macOS", () => {
  expect(plataformaDe("linux", UA.mac)).toBe("linux");
  expect(plataformaDe("windows", "")).toBe("windows");
  expect(plataformaDe(null, UA.windows)).toBe("windows");
  expect(plataformaDe(undefined, UA.linux)).toBe("linux");
  expect(plataformaDe(null, UA.mac)).toBe("macos");
  expect(plataformaDe("freebsd", "")).toBe("macos");
});

test("funcionesDe: Llavero, HEIC e impresión nativa solo en macOS; PKCS#11 con la extensión de cada sistema", () => {
  expect(funcionesDe("macos")).toEqual({ imprimirNativo: true, llavero: true, heic: true, extensionesPkcs11: ["dylib", "so"] });
  expect(funcionesDe("windows")).toEqual({ imprimirNativo: false, llavero: false, heic: false, extensionesPkcs11: ["dll"] });
  expect(funcionesDe("linux")).toEqual({ imprimirNativo: false, llavero: false, heic: false, extensionesPkcs11: null });
});
