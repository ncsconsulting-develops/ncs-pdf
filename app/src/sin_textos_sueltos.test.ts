// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import ts from "typescript";
import { expect, test } from "vitest";

/** Nombres propios que no se traducen. */
const PERMITIDOS = ["NCS PDF", "LibreOffice", "PDF", "Word", "PNG", "JPG"];
const ATRIBUTOS = new Set(["title", "aria-label", "placeholder", "alt"]);
/** Todos los .tsx de `app/src` (texto fuente). */
const FUENTES = import.meta.glob<string>("./**/*.tsx", { query: "?raw", import: "default", eager: true });

/** ¿Queda alguna letra después de quitar los nombres propios? */
function tieneLetras(texto: string): boolean {
  let resto = texto;
  for (const p of PERMITIDOS) resto = resto.split(p).join(" ");
  return /\p{L}/u.test(resto);
}

/** Texto literal de una expresión (también en las ramas de `a ? "x" : "y"`, `a && "x"`, `a ?? "x"`). */
function literal(e: ts.Expression | undefined): string | null {
  if (!e) return null;
  if (ts.isParenthesizedExpression(e)) return literal(e.expression);
  if (ts.isStringLiteral(e) || ts.isNoSubstitutionTemplateLiteral(e)) return e.text;
  if (ts.isTemplateExpression(e)) return [e.head.text, ...e.templateSpans.map((s) => s.literal.text)].join(" ");
  if (ts.isConditionalExpression(e)) return [literal(e.whenTrue), literal(e.whenFalse)].filter((x) => x != null).join(" ") || null;
  if (ts.isBinaryExpression(e) && [ts.SyntaxKind.AmpersandAmpersandToken, ts.SyntaxKind.BarBarToken, ts.SyntaxKind.QuestionQuestionToken].includes(e.operatorToken.kind))
    return literal(e.right);
  return null;
}

/** Textos visibles escritos a mano en un .tsx: entre etiquetas y en title/aria-label/placeholder/alt. */
export function textosSueltos(fuente: string, nombre = "x.tsx"): string[] {
  const sf = ts.createSourceFile(nombre, fuente, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  const sueltos: string[] = [];
  const visitar = (n: ts.Node) => {
    if (ts.isJsxText(n) && tieneLetras(n.text)) sueltos.push(n.text.trim());
    if (ts.isJsxExpression(n) && n.parent && (ts.isJsxElement(n.parent) || ts.isJsxFragment(n.parent))) {
      const s = literal(n.expression);
      if (s != null && tieneLetras(s)) sueltos.push(s);
    }
    if (ts.isJsxAttribute(n) && ATRIBUTOS.has(n.name.getText(sf)) && n.initializer) {
      const ini = n.initializer;
      const s = ts.isStringLiteral(ini) ? ini.text : ts.isJsxExpression(ini) ? literal(ini.expression) : null;
      if (s != null && tieneLetras(s)) sueltos.push(`${n.name.getText(sf)}=${s}`);
    }
    ts.forEachChild(n, visitar);
  };
  visitar(sf);
  return sueltos;
}

test("el detector encuentra textos sueltos y deja pasar los nombres propios", () => {
  const f = `const A = () => (<div title="Hola" aria-label={"Cerrar"}>Guardar {"Abrir"} <b>{t("x")}</b> PDF · NCS PDF {\`Word\`}{a ? "Sí" : t("no")}<input placeholder="Buscar" /></div>);`;
  expect(textosSueltos(f)).toEqual(["title=Hola", "aria-label=Cerrar", "Guardar", "Abrir", "Sí", "placeholder=Buscar"]);
  expect(textosSueltos(`const B = () => <p title="PDF">{" · "} LibreOffice — PNG, JPG</p>;`)).toEqual([]);
});

test("sin_textos_sueltos: ningún .tsx tiene texto visible escrito a mano", () => {
  expect(Object.keys(FUENTES).length).toBeGreaterThan(20);
  const encontrados = Object.entries(FUENTES).flatMap(([ruta, fuente]) => textosSueltos(fuente, ruta).map((s) => `${ruta}: «${s}»`));
  expect(encontrados).toEqual([]);
});
