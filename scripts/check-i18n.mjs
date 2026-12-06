#!/usr/bin/env node
// Checks that every locale has exactly the keys of en.json, with the same placeholders,
// and that every error code in spec/report-v1.md has a message.
// Run from the repository root: node scripts/check-i18n.mjs

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (p) => JSON.parse(readFileSync(resolve(root, p), "utf8"));
const placeholders = (s) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");

const index = read("i18n/locales.json");
const base = read(`i18n/locales/${index.default}.json`);
const baseKeys = Object.keys(base);
let problems = 0;
const report = (msg) => {
  problems++;
  console.error(`  ${msg}`);
};

for (const { code, dir } of index.locales) {
  console.log(`${code} (${dir})`);
  let messages;
  try {
    messages = read(`i18n/locales/${code}.json`);
  } catch (e) {
    report(`cannot read: ${e.message}`);
    continue;
  }
  for (const k of baseKeys) {
    if (!(k in messages)) report(`missing key ${k}`);
    else if (typeof messages[k] !== "string" || messages[k].trim() === "") report(`empty value for ${k}`);
    else if (placeholders(messages[k]) !== placeholders(base[k])) {
      report(`placeholders differ for ${k}: expected {${placeholders(base[k])}}, got {${placeholders(messages[k])}}`);
    }
  }
  for (const k of Object.keys(messages)) if (!(k in base)) report(`extra key ${k}`);
}

// Every error code listed in the report spec needs a message.
const spec = readFileSync(resolve(root, "spec/report-v1.md"), "utf8");
const section = spec.slice(spec.indexOf("## 3."), spec.indexOf("## 4."));
const codes = [...section.matchAll(/^\| `([a-z_.]+)` \|/gm)].map((m) => m[1]);
console.log(`error codes in spec: ${codes.length}`);
for (const c of codes) if (!(`error.${c}` in base)) report(`spec error code ${c} has no message error.${c}`);
for (const k of baseKeys) {
  if (k.startsWith("error.") && k !== "error.unknown" && !codes.includes(k.slice(6))) {
    report(`message ${k} has no error code in spec/report-v1.md`);
  }
}

if (problems > 0) {
  console.error(`\n${problems} problem(s)`);
  process.exit(1);
}
console.log(`\nOK: ${index.locales.length} locales, ${baseKeys.length} keys each`);
