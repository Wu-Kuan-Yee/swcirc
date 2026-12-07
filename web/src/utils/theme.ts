// Theme handling. The user's explicit choice is persisted; without one the
// application follows the operating system preference.

import { loadTheme, saveTheme, type ThemeName } from "./storage";

const DARK: ThemeName = "dark";
const LIGHT: ThemeName = "light";

/** Selectable application theme: automatic follows the system preference. */
export type ThemeChoice = "auto" | "light" | "dark";

const THEME_COLORS: Record<ThemeName, string> = {
  light: "#f7f9fc",
  dark: "#0b1220",
};

const darkQuery =
  typeof window.matchMedia === "function"
    ? window.matchMedia("(prefers-color-scheme: dark)")
    : null;

let explicit: ThemeName | null = loadTheme();

function systemTheme(): ThemeName {
  return darkQuery?.matches ? DARK : LIGHT;
}

export function getExplicitTheme(): ThemeName | null {
  return explicit;
}

export function getEffectiveTheme(): ThemeName {
  return explicit ?? systemTheme();
}

export function prefersReducedMotion(): boolean {
  return (
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

function updateThemeColor(theme: ThemeName): void {
  const meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
  if (meta) meta.content = THEME_COLORS[theme];
}

export function applyTheme(): ThemeName {
  const effective = getEffectiveTheme();
  const root = document.documentElement;
  if (explicit) {
    root.dataset.theme = explicit;
  } else {
    delete root.dataset.theme;
  }
  root.style.colorScheme = effective;
  updateThemeColor(effective);
  return effective;
}

/** Set (or clear with null) the explicit theme and apply it immediately. */
export function setExplicitTheme(theme: ThemeName | null): ThemeName {
  explicit = theme;
  saveTheme(theme);
  return applyTheme();
}

/** Switch to the opposite of the currently effective theme and persist it. */
export function toggleTheme(): ThemeName {
  const next: ThemeName = getEffectiveTheme() === DARK ? LIGHT : DARK;
  explicit = next;
  saveTheme(next);
  return applyTheme();
}

export function onSystemThemeChange(listener: () => void): void {
  if (!darkQuery) return;
  const handler = (): void => {
    if (!explicit) {
      applyTheme();
      listener();
    }
  };
  if (typeof darkQuery.addEventListener === "function") {
    darkQuery.addEventListener("change", handler);
  } else if (typeof darkQuery.addListener === "function") {
    // Safari before 14 only implements the deprecated listener API.
    darkQuery.addListener(handler);
  }
}
