// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
// Pruebas de latest-json.mjs. Uso: node --test scripts/latest-json.test.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const script = join(dirname(fileURLToPath(import.meta.url)), "latest-json.mjs");
// Una firma de prueba cualquiera (no es de ninguna clave real): el script la copia tal cual.
const FIRMA = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBkZSBwcnVlYmEK";

function preparar(nombre) {
  const dir = mkdtempSync(join(tmpdir(), "latest-json-"));
  const tgz = join(dir, nombre);
  writeFileSync(tgz, "no importa el contenido");
  writeFileSync(`${tgz}.sig`, `${FIRMA}\n`);
  return { dir, tgz, sig: `${tgz}.sig` };
}

test("arma latest.json con la versión, la url fija y la firma del .sig", () => {
  const { dir, tgz, sig } = preparar("NCS-PDF_0.1.0_aarch64.app.tar.gz");
  const antes = Date.now();
  execFileSync("node", [script, "0.1.0", tgz, sig, "Primera versión."]);
  const j = JSON.parse(readFileSync(join(dir, "latest.json"), "utf8"));
  assert.deepEqual(Object.keys(j).sort(), ["notes", "platforms", "pub_date", "version"]);
  assert.equal(j.version, "0.1.0");
  assert.equal(j.notes, "Primera versión.");
  assert.deepEqual(j.platforms, {
    "darwin-aarch64": {
      signature: FIRMA,
      url: "https://github.com/ncsconsulting-develops/ncs-pdf/releases/download/v0.1.0/NCS-PDF_0.1.0_aarch64.app.tar.gz",
    },
  });
  assert.match(j.pub_date, /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z$/);
  const fecha = Date.parse(j.pub_date);
  assert.ok(fecha >= antes - 1000 && fecha <= Date.now() + 1000);
});

test("sin notas: notes vacío; con el artefacto x86_64 agrega darwin-x86_64", () => {
  const a = preparar("NCS-PDF_0.2.0_aarch64.app.tar.gz");
  const b = preparar("NCS-PDF_0.2.0_x86_64.app.tar.gz");
  execFileSync("node", [script, "0.2.0", a.tgz, a.sig, b.tgz, b.sig]);
  const j = JSON.parse(readFileSync(join(a.dir, "latest.json"), "utf8"));
  assert.equal(j.notes, "");
  assert.deepEqual(Object.keys(j.platforms).sort(), ["darwin-aarch64", "darwin-x86_64"]);
  assert.equal(
    j.platforms["darwin-x86_64"].url,
    "https://github.com/ncsconsulting-develops/ncs-pdf/releases/download/v0.2.0/NCS-PDF_0.2.0_x86_64.app.tar.gz",
  );
});

test("datos que faltan o versión inválida: falla sin escribir nada", () => {
  const { dir, tgz, sig } = preparar("NCS-PDF_0.1.0_aarch64.app.tar.gz");
  assert.throws(() => execFileSync("node", [script, "0.1.0", tgz], { stdio: "pipe" }));
  assert.throws(() => execFileSync("node", [script, "v0.1", tgz, sig], { stdio: "pipe" }));
  assert.throws(() => execFileSync("node", [script, "0.1.0", tgz, join(dirname(tgz), "no-existe.sig")], { stdio: "pipe" }));
  assert.equal(existsSync(join(dir, "latest.json")), false);
});

test("también arma latest-sitio.json: igual, pero con la url de ncsconsulting.cl", () => {
  const { dir, tgz, sig } = preparar("NCS-PDF_0.1.0_aarch64.app.tar.gz");
  execFileSync("node", [script, "0.1.0", tgz, sig, "Notas."]);
  const gh = JSON.parse(readFileSync(join(dir, "latest.json"), "utf8"));
  const sitio = JSON.parse(readFileSync(join(dir, "latest-sitio.json"), "utf8"));
  assert.equal(sitio.version, gh.version);
  assert.equal(sitio.notes, gh.notes);
  assert.equal(sitio.pub_date, gh.pub_date);
  assert.deepEqual(sitio.platforms, {
    "darwin-aarch64": {
      signature: FIRMA,
      url: "https://www.ncsconsulting.cl/descargas/pdf/NCS-PDF_0.1.0_aarch64.app.tar.gz",
    },
  });
});

test("Windows (.exe de NSIS) y Linux (.AppImage) junto a macOS, con la url del nombre publicado", () => {
  const mac = preparar("NCS-PDF_0.2.0_aarch64.app.tar.gz");
  const win = preparar("NCS-PDF_0.2.0_x64-setup.exe");
  const lin = preparar("NCS-PDF_0.2.0_amd64.AppImage");
  execFileSync("node", [script, "0.2.0", mac.tgz, mac.sig, win.tgz, win.sig, lin.tgz, lin.sig, "Windows y Linux."]);
  const gh = JSON.parse(readFileSync(join(mac.dir, "latest.json"), "utf8"));
  const sitio = JSON.parse(readFileSync(join(mac.dir, "latest-sitio.json"), "utf8"));
  assert.deepEqual(Object.keys(gh.platforms).sort(), ["darwin-aarch64", "linux-x86_64", "windows-x86_64"]);
  const base = "https://github.com/ncsconsulting-develops/ncs-pdf/releases/download/v0.2.0";
  assert.deepEqual(gh.platforms["windows-x86_64"], { signature: FIRMA, url: `${base}/NCS-PDF_0.2.0_x64-setup.exe` });
  assert.deepEqual(gh.platforms["linux-x86_64"], { signature: FIRMA, url: `${base}/NCS-PDF_0.2.0_amd64.AppImage` });
  assert.equal(sitio.platforms["windows-x86_64"].url, "https://www.ncsconsulting.cl/descargas/pdf/NCS-PDF_0.2.0_x64-setup.exe");
});

test("un artefacto con el nombre de compilación (otra versión o espacios) no se acepta", () => {
  const otra = preparar("NCS-PDF_0.1.0_x64-setup.exe");
  assert.throws(() => execFileSync("node", [script, "0.2.0", otra.tgz, otra.sig], { stdio: "pipe" }));
  const crudo = preparar("NCS PDF_0.2.0_x64-setup.exe");
  assert.throws(() => execFileSync("node", [script, "0.2.0", crudo.tgz, crudo.sig], { stdio: "pipe" }));
  assert.equal(existsSync(join(otra.dir, "latest.json")), false);
});
