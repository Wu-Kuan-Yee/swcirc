#!/usr/bin/env node
// Validate the translation files against the English reference locale.
//
// Checks:
//   - every locale in languages.ts exists and parses as JSON
//   - key sets match en.json exactly (no missing, no extra keys)
//   - placeholder tokens ({line}, {column}, {value}, {version}) match en.json
//   - values are non-empty strings
//
// Exit code 0 on success, 1 on any problem. Run with:
//   node scripts/check-i18n.mjs

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const localeDir = join(root, "web", "src", "i18n", "locales");
const reference = JSON.parse(
  readFileSync(join(root, "web", "src", "i18n", "en.json"), "utf8"),
);

// Languages declared in the UI catalogue (languages.ts), excluding the
// English reference locale.
const catalogueSource = readFileSync(
  join(root, "web", "src", "i18n", "languages.ts"),
  "utf8",
);
const declared = [...catalogueSource.matchAll(/code:\s*"([^"]+)"/g)]
  .map((match) => match[1])
  .filter((code) => code !== "en");

const referenceKeys = Object.keys(reference).sort();
const placeholderPattern = /\{[a-zA-Z][a-zA-Z0-9_]*\}/g;

function placeholders(value) {
  return [...value.matchAll(placeholderPattern)].map((m) => m[0]).sort();
}

const problems = [];
const files = readdirSync(localeDir)
  .filter((name) => name.endsWith(".json"))
  .sort();

if (files.length === 0) {
  problems.push("no locale files found in web/src/i18n/locales");
}
for (const code of declared) {
  if (!files.includes(`${code}.json`)) {
    problems.push(`${code}: locale file missing (declared in languages.ts)`);
  }
}

for (const file of files) {
  const code = file.slice(0, -".json".length);
  let locale;
  try {
    locale = JSON.parse(readFileSync(join(localeDir, file), "utf8"));
  } catch (error) {
    problems.push(`${code}: invalid JSON (${error.message})`);
    continue;
  }
  if (locale === null || typeof locale !== "object" || Array.isArray(locale)) {
    problems.push(`${code}: root value must be an object`);
    continue;
  }
  const keys = Object.keys(locale).sort();
  for (const key of referenceKeys) {
    if (!(key in locale)) {
      problems.push(`${code}: missing key "${key}"`);
      continue;
    }
    const value = locale[key];
    if (typeof value !== "string" || value.trim() === "") {
      problems.push(`${code}: "${key}" must be a non-empty string`);
      continue;
    }
    const expected = placeholders(reference[key]).join(" ");
    const actual = placeholders(value).join(" ");
    if (expected !== actual) {
      problems.push(
        `${code}: "${key}" placeholders differ (expected [${expected}], found [${actual}])`,
      );
    }
  }
  for (const key of keys) {
    if (!(key in reference)) problems.push(`${code}: unknown key "${key}"`);
  }
}

if (problems.length > 0) {
  for (const problem of problems) console.error(`error: ${problem}`);
  console.error(`\n${problems.length} i18n problem(s) found`);
  process.exit(1);
}

console.log(
  `i18n OK: ${files.length} translations match ${referenceKeys.length} English keys`,
);
