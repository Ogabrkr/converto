// Confere as traduções da interface:
//  1. todo t("…") do código tem linha em src/lib/locales.ts, com os 5 idiomas preenchidos;
//  2. os {nomes} de cada tradução batem com os do português;
//  3. avisa textos em português que ficaram fora de t() (heurística) e linhas sem uso.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const root = new URL("..", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const src = join(root, "src");
const files = [];
(function walk(d) {
  for (const f of readdirSync(d)) {
    const p = join(d, f);
    if (statSync(p).isDirectory()) walk(p);
    else if (/\.(svelte|ts)$/.test(f) && !/locales\.ts$/.test(f)) files.push(p);
  }
})(src);

// linhas do locales.ts
const loc = readFileSync(join(src, "lib", "locales.ts"), "utf8");
const rows = new Map();
const STR = String.raw`("(?:[^"\\]|\\.)*")`;
const rowRe = new RegExp(String.raw`^\s*\[\s*` + [STR, STR, STR, STR, STR].join(String.raw`\s*,\s*`) + String.raw`\s*\]\s*,?\s*$`);
let bad = 0;
for (const [i, line] of loc.split("\n").entries()) {
  if (!line.trim().startsWith("[")) continue;
  const m = rowRe.exec(line);
  if (!m) { console.error(`locales.ts:${i + 1}: linha fora do formato [pt, en, es, fr, de]`); bad++; continue; }
  const r = m.slice(1).map((s) => JSON.parse(s));
  if (rows.has(r[0])) { console.error(`locales.ts:${i + 1}: repetida: ${r[0]}`); bad++; }
  if (r.some((x) => !x)) { console.error(`locales.ts:${i + 1}: tradução vazia: ${r[0]}`); bad++; }
  const ph = (s) => [...s.matchAll(/\{(\w+)\}/g)].map((x) => x[1]).sort().join(",");
  for (const x of r.slice(1)) if (ph(x) !== ph(r[0])) { console.error(`locales.ts:${i + 1}: {nomes} diferentes: ${r[0]} → ${x}`); bad++; }
  rows.set(r[0], r);
}

const used = new Set();
const callRe = /(?<![\w$.])t\(\s*"((?:[^"\\]|\\.)*)"/g;
const leftovers = [];
for (const f of files) {
  const text = readFileSync(f, "utf8");
  for (const m of text.matchAll(callRe)) {
    const key = JSON.parse(`"${m[1]}"`);
    used.add(key);
    if (!rows.has(key)) {
      const line = text.slice(0, m.index).split("\n").length;
      console.error(`${relative(root, f)}:${line}: sem tradução: ${key}`);
      bad++;
    }
  }
  // heurística: texto com cara de interface fora de t()
  const blank = (s) => s.replace(/[^\n]/g, " ");
  const lines = text.split("\n");
  const ignored = (at) => /i18n-ignore/.test(lines[text.slice(0, at).split("\n").length - 1] ?? "");
  const report = (at, s) => {
    if (ignored(at)) return;
    leftovers.push(`${relative(root, f)}:${text.slice(0, at).split("\n").length}: ${s.trim().replace(/\s+/g, " ").slice(0, 90)}`);
  };
  let code = text.replace(/\/\*[\s\S]*?\*\//g, blank).replace(/<!--[\s\S]*?-->/g, blank).replace(/(^|[^:"'`\\])\/\/.*$/gm, (s, p) => p + blank(s.slice(p.length)));
  const scripts = [];
  if (f.endsWith(".ts")) scripts.push([0, code]);
  else {
    code = code.replace(/<style[\s\S]*?<\/style>/g, blank);
    code = code.replace(/(<script[^>]*>)([\s\S]*?)(<\/script>)/g, (m, a, body, c, at) => {
      scripts.push([at + a.length, body]);
      return blank(m);
    });
    // marcação: texto fora de <tags> e de {expressões}
    let depth = 0, inTag = false, q = null, buf = "", start = 0;
    const flush = () => {
      if (/[A-Za-zÀ-ú]{2}/.test(buf)) report(start, buf);
      buf = "";
    };
    for (let i = 0; i < code.length; i++) {
      const c = code[i];
      if (depth > 0) {
        if (q) { if (c === q && code[i - 1] !== "\\") q = null; }
        else if (c === '"' || c === "'" || c === "`") q = c;
        else if (c === "{") depth++;
        else if (c === "}") depth--;
        if (depth === 0) q = null;
        continue;
      }
      if (inTag) {
        if (q) { if (c === q) q = null; }
        else if (c === '"' || c === "'") q = c;
        else if (c === "{") depth = 1;
        else if (c === ">") inTag = false;
        continue;
      }
      if (c === "<") { flush(); inTag = true; continue; }
      if (c === "{") { flush(); depth = 1; continue; }
      if (!buf) start = i;
      buf += c;
    }
    flush();
    for (const m of code.matchAll(/\b(title|aria-label|placeholder|alt|label)="([^"{]*[A-Za-zÀ-ú]{2}[^"{]*)"/g)) report(m.index, m[2]);
  }
  // strings no código e nas expressões: com acento, ou várias palavras
  const exprs = [...scripts];
  if (!f.endsWith(".ts")) for (const m of code.matchAll(/\{[^{}]*\}/g)) exprs.push([m.index, m[0]]);
  for (const [at, body] of exprs) {
    const clean = body.replace(callRe, (s) => " ".repeat(s.length));
    for (const m of clean.matchAll(/(["'`])((?:(?!\1)[^\\\n]|\\.)*)\1/g)) {
      const s = m[2];
      if (!/[A-Za-zÀ-ú]{2}/.test(s)) continue;
      const accented = /[À-ÿ]/.test(s);
      const sentence = /^[A-ZÀ-Ú]?[a-zà-ÿ]+(?: [a-zà-ÿA-ZÀ-Ú(][^\s]*){1,}/.test(s) && !/[=;{}<>]|\$\{|^\w+ \w+$/.test(s);
      const capWord = /^[A-ZÀ-Ú][a-zà-ÿ]{2,}[…]?$/.test(s);
      if (accented || sentence || capWord) report(at + m.index, s);
    }
  }
}
for (const k of rows.keys()) if (!used.has(k)) console.warn(`aviso: linha sem uso em locales.ts: ${k}`);
if (leftovers.length) {
  console.warn(`\n${leftovers.length} trecho(s) que parecem texto fora de t() (marque com // i18n-ignore se for de propósito):`);
  for (const l of leftovers) console.warn("  " + l);
}
console.log(`\ni18n: ${used.size} textos, ${rows.size} linhas, ${bad} erro(s)`);
process.exit(bad ? 1 : 0);
