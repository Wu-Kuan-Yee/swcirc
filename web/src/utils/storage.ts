// localStorage access helpers. Storage is optional: browsers may make it
// unavailable, and in that case the application simply runs without memory.

export const STORAGE_KEYS = {
  source: "swcirc.source",
  language: "swcirc.language",
  theme: "swcirc.theme",
} as const;

export function readStorage(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

export function writeStorage(key: string, value: string | null): void {
  try {
    if (value === null) {
      window.localStorage.removeItem(key);
    } else {
      window.localStorage.setItem(key, value);
    }
  } catch {
    // Best effort only.
  }
}

export function loadSource(): string | null {
  return readStorage(STORAGE_KEYS.source);
}

export function saveSource(source: string): void {
  writeStorage(STORAGE_KEYS.source, source);
}

export type ThemeName = "light" | "dark";

export function loadTheme(): ThemeName | null {
  const stored = readStorage(STORAGE_KEYS.theme);
  return stored === "light" || stored === "dark" ? stored : null;
}

export function saveTheme(theme: ThemeName | null): void {
  writeStorage(STORAGE_KEYS.theme, theme);
}

export function loadLanguageChoice(): string | null {
  return readStorage(STORAGE_KEYS.language);
}

export function saveLanguageChoice(choice: string): void {
  writeStorage(STORAGE_KEYS.language, choice === "auto" ? null : choice);
}
