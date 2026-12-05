#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
//
// Arma el latest.json del actualizador (el que la app busca en la última release de GitHub) y latest-sitio.json
// (el mismo, con las urls de ncsconsulting.cl/descargas/pdf/, que se publica allí como latest.json). No sube nada.
// Uso: node scripts/latest-json.mjs <version> <archivo.tar.gz> <archivo.sig> [<x86_64.tar.gz> <x86_64.sig>] [notas]
// La plataforma sale del nombre del archivo (…_aarch64.app.tar.gz o …_x86_64.app.tar.gz; si no dice, aarch64).
// El latest.json queda en la carpeta del primer .tar.gz.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

const REPO = "https://github.com/ncsconsulting-develops/ncs-pdf";
const SITIO = "https://www.ncsconsulting.cl/descargas/pdf";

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
const platformsSitio = {};
for (const [tgz, sig] of pares) {
  for (const f of [tgz, sig]) if (!existsSync(f)) fallar(`no existe ${f}`);
  const arch = /_x86_64\.|_x64\./.test(basename(tgz)) ? "x86_64" : "aarch64";
  const plataforma = `darwin-${arch}`;
  if (platforms[plataforma]) fallar(`${plataforma} repetida`);
  const signature = readFileSync(sig, "utf8").trim();
  if (!signature) fallar(`${sig} está vacío`);
  const archivo = `NCS-PDF_${version}_${arch}.app.tar.gz`;
  platforms[plataforma] = { signature, url: `${REPO}/releases/download/v${version}/${archivo}` };
  platformsSitio[plataforma] = { signature, url: `${SITIO}/${archivo}` };
}

const pub_date = new Date().toISOString();
const carpeta = dirname(pares[0][0]);
for (const [nombre, p] of [["latest.json", platforms], ["latest-sitio.json", platformsSitio]]) {
  const salida = join(carpeta, nombre);
  writeFileSync(salida, JSON.stringify({ version, notes: notas, pub_date, platforms: p }, null, 2) + "\n");
  console.log(`latest-json: ${salida}`);
}
