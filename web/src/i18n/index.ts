// Localisation runtime for the swcirc web application.
//
// Every translation is bundled eagerly so the application works fully offline.
// A missing locale file, a missing key, or an empty value falls back to English
// and finally to the key itself.

import en from "./en.json";
import {
  DEFAULT_LANGUAGE,
  LANGUAGES,
  detectLanguage,
} from "./languages";

export const AUTO_LANGUAGE = "auto";

const STORAGE_KEY = "swcirc.language";
const english: Record<string, string> = en;

/** All loaded locale resources, keyed by BCP 47 code. */
const resources: Record<string, Record<string, string>> = { en: english };

// The eager glob returns an empty object when no locale files exist yet, which
// keeps the application usable while translations are being added.
const localeModules = import.meta.glob<{ default: Record<string, string> }>(
  "./locales/*.json",
  { eager: true },
);

for (const [path, module] of Object.entries(localeModules)) {
  const file = path.slice(path.lastIndexOf("/") + 1);
  const code = file.slice(0, -".json".length);
  if (code && module.default) {
    resources[code] = module.default;
  }
}

function isKnownLanguage(code: string): boolean {
  return LANGUAGES.some((language) => language.code === code);
}

function readStoredChoice(): string {
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (stored === AUTO_LANGUAGE) return AUTO_LANGUAGE;
    if (stored && isKnownLanguage(stored)) return stored;
  } catch {
    // Storage can be unavailable (private browsing, disabled cookies).
  }
  return AUTO_LANGUAGE;
}

function resolve(choice: string): string {
  if (choice === AUTO_LANGUAGE) return detectLanguage();
  if (isKnownLanguage(choice)) return choice;
  return detectLanguage();
}

let choice = readStoredChoice();
let current = resolve(choice);

function writeStoredChoice(next: string): void {
  try {
    if (next === AUTO_LANGUAGE) {
      window.localStorage.removeItem(STORAGE_KEY);
    } else {
      window.localStorage.setItem(STORAGE_KEY, next);
    }
  } catch {
    // Persisting the choice is best effort only.
  }
}

function applyDocumentLanguage(): void {
  document.documentElement.lang = current;
}

applyDocumentLanguage();

/** The current language choice: "auto" or a BCP 47 code. */
export function getLanguageChoice(): string {
  return choice;
}

/** The concrete language code currently in effect. */
export function getCurrentLanguage(): string {
  return current;
}

/**
 * Select the interface language.
 *
 * `"auto"` follows the browser language preferences; any other value must be a
 * code from the language catalogue. An explicit choice is remembered.
 */
export function setLanguageChoice(next: string): string {
  choice = next === AUTO_LANGUAGE || isKnownLanguage(next) ? next : AUTO_LANGUAGE;
  current = resolve(choice);
  writeStoredChoice(choice);
  applyDocumentLanguage();
  return current;
}

/** Translate a flat dot-separated key, interpolating `{placeholder}` tokens. */
export function t(key: string, variables?: Record<string, string | number>): string {
  const table = resources[current];
  const template = table?.[key] ?? english[key] ?? key;
  if (!variables) return template;
  return template.replace(/\{([a-zA-Z][a-zA-Z0-9_]*)\}/g, (match, name: string) => {
    const value = variables[name];
    return value === undefined ? match : String(value);
  });
}

export { LANGUAGES, DEFAULT_LANGUAGE, detectLanguage };
