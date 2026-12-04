#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
//
// Arma el latest.json del actualizador (el que la app busca en la última release de GitHub). No sube nada.
// Uso: node scripts/latest-json.mjs <version> <archivo.tar.gz> <archivo.sig> [<x86_64.tar.gz> <x86_64.sig>] [notas]
// La plataforma sale del nombre del archivo (…_aarch64.app.tar.gz o …_x86_64.app.tar.gz; si no dice, aarch64).
// El latest.json queda en la carpeta del primer .tar.gz.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

const REPO = "https://github.com/ncsconsulting-develops/ncs-pdf";

function fallar(msg) {
  console.error(`latest-json: ${msg}`);
  console.error("Uso: node scripts/latest-json.mjs <version> <archivo.tar.gz> <archivo.sig> [<x86_64.tar.gz> <x86_64.sig>] [notas]");
  process.exit(1);
}

const [version, ...resto] = process.argv.slice(2);
if (!version || !/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) fallar(`versión inválida: ${version ?? "(falta)"}`);

const pares = [];
let notas = "";
for (let i = 0; i < resto.length; i++) {
  const a = resto[i];
  if (a.endsWith(".tar.gz")) {
    const sig = resto[i + 1];
    if (!sig?.endsWith(".sig")) fallar(`falta el .sig de ${basename(a)}`);
    pares.push([a, sig]);
    i++;
  } else if (i === resto.length - 1 && !a.endsWith(".sig")) notas = a;
  else fallar(`argumento inesperado: ${a}`);
}
if (!pares.length) fallar("falta el .tar.gz y su .sig");

const platforms = {};
for (const [tgz, sig] of pares) {
  for (const f of [tgz, sig]) if (!existsSync(f)) fallar(`no existe ${f}`);
  const arch = /_x86_64\.|_x64\./.test(basename(tgz)) ? "x86_64" : "aarch64";
  const plataforma = `darwin-${arch}`;
  if (platforms[plataforma]) fallar(`${plataforma} repetida`);
  const signature = readFileSync(sig, "utf8").trim();
  if (!signature) fallar(`${sig} está vacío`);
  platforms[plataforma] = { signature, url: `${REPO}/releases/download/v${version}/NCS-PDF_${version}_${arch}.app.tar.gz` };
}

const json = { version, notes: notas, pub_date: new Date().toISOString(), platforms };
const salida = join(dirname(pares[0][0]), "latest.json");
writeFileSync(salida, JSON.stringify(json, null, 2) + "\n");
console.log(`latest-json: ${salida}`);
