// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
//
// Genera THIRD-PARTY-NOTICES.md con las dependencias de Rust (cargo metadata) y de npm (app/package-lock.json).
// Uso: node scripts/avisos-terceros.mjs            → escribe el archivo
//      node scripts/avisos-terceros.mjs --verificar → además falla si una dependencia npm tiene una licencia
//                                                     fuera de la lista permitida de deny.toml
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const raiz = join(dirname(fileURLToPath(import.meta.url)), "..");
const verificar = process.argv.includes("--verificar");

function permitidas() {
  const deny = readFileSync(join(raiz, "deny.toml"), "utf8");
  const bloque = deny.match(/allow\s*=\s*\[([\s\S]*?)\]/);
  return new Set([...bloque[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]));
}

// Una expresión SPDX es aceptable si alguna alternativa (OR) tiene todas sus partes (AND) permitidas.
export function licenciaAceptable(expr, lista) {
  if (!expr) return false;
  const limpia = expr.replace(/[()]/g, " ").replace(/\//g, " OR ");
  return limpia.split(/\s+OR\s+/).some((alt) =>
    alt.split(/\s+AND\s+/).every((parte) => lista.has(parte.trim())),
  );
}

function rust() {
  const meta = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], { cwd: raiz, maxBuffer: 1 << 28 }),
  );
  const propios = new Set(meta.workspace_members);
  const usados = new Set(meta.resolve.nodes.map((n) => n.id));
  return meta.packages
    .filter((p) => usados.has(p.id) && !propios.has(p.id))
    .map((p) => ({ nombre: p.name, version: p.version, licencia: p.license ?? "(ver repositorio)", url: p.repository ?? "" }));
}

function npm() {
  const lock = join(raiz, "app", "package-lock.json");
  if (!existsSync(lock)) return [];
  const datos = JSON.parse(readFileSync(lock, "utf8"));
  return Object.entries(datos.packages ?? {})
    .filter(([ruta]) => ruta.startsWith("node_modules/"))
    .map(([ruta, p]) => ({
      nombre: ruta.replace(/^.*node_modules\//, ""),
      version: p.version,
      licencia: p.license ?? "(sin dato)",
      url: "",
      dev: Boolean(p.dev),
    }));
}

function tabla(filas) {
  const unicas = new Map(filas.map((f) => [`${f.nombre}@${f.version}`, f]));
  return [...unicas.values()]
    .sort((a, b) => a.nombre.localeCompare(b.nombre))
    .map((f) => `| ${f.nombre} | ${f.version} | ${f.licencia} | ${f.url} |`)
    .join("\n");
}

// Letras incluidas en el motor (crates/ncs-pdf-core/fuentes): la OFL pide acompañarlas con su licencia completa.
function letras() {
  const carpeta = join(raiz, "crates", "ncs-pdf-core", "fuentes");
  const ofl = readFileSync(join(carpeta, "OFL.txt"), "utf8").trim();
  return `## Letras incluidas

Noto Sans y Noto Serif (normal, negrita, cursiva y negrita cursiva), © 2022 The Noto Project Authors
(https://github.com/notofonts/latin-greek-cyrillic), recortadas a los caracteres de WinAnsi. Se incrustan en los PDF
donde se escribe con ellas. Licencia: SIL Open Font License 1.1, cuyo texto completo es:

\`\`\`text
${ofl}
\`\`\`
`;
}

// jpeg-encoder (codificador de JPG) lleva partes derivadas del software del Independent JPEG Group (IJG): su licencia
// pide conservar el aviso y decir que el programa se basa en parte en el trabajo del IJG. El texto está en
// scripts/LICENSE-IJG.txt (tomado de LICENSE-IJG de jpeg-encoder 0.7.1).
// Se copia tal cual a propósito (aunque nombre a Chromium): la licencia pide conservar el aviso sin cambios.
function ijg() {
  const texto = readFileSync(join(raiz, "scripts", "LICENSE-IJG.txt"), "utf8").trim();
  return `## Código del IJG

Este software se basa en parte en el trabajo del Independent JPEG Group. Lo usa el codificador de JPG
(`+"`jpeg-encoder`"+`, licencia declarada «(MIT OR Apache-2.0) AND IJG»), cuyas partes derivadas del IJG (la
transformada del coseno discreta, portada de mozjpeg) se rigen por esta licencia:

\`\`\`text
${texto}
\`\`\`
`;
}

const r = rust();
const n = npm();
const enApp = n.filter((f) => !f.dev);
writeFileSync(
  join(raiz, "THIRD-PARTY-NOTICES.md"),
  `# Avisos de terceros

NCS PDF (© 2026 NCS Developer, AGPL-3.0-or-later) incluye los siguientes componentes de terceros.
El texto de cada licencia está en el repositorio de cada componente.

## Rust

| Componente | Versión | Licencia | Repositorio |
|---|---|---|---|
${tabla(r)}

## Interfaz (npm, incluidos en la app)

| Componente | Versión | Licencia | Repositorio |
|---|---|---|---|
${tabla(enApp)}

${letras()}
${ijg()}`,
);
console.log(`THIRD-PARTY-NOTICES.md: ${r.length} de Rust, ${enApp.length} de npm`);

if (verificar) {
  const lista = permitidas();
  const malas = n.filter((f) => !licenciaAceptable(f.licencia, lista));
  if (malas.length) {
    for (const f of malas) console.error(`Licencia no permitida: ${f.nombre}@${f.version} (${f.licencia})`);
    process.exit(1);
  }
  console.log(`licencias npm ok (${n.length})`);
}
