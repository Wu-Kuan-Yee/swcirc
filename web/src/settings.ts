// Persistent editor preferences. Every option has a sensible default; the
// settings dialog and the editor both read from this module.

import { readStorage, writeStorage } from "./utils/storage";

export type ColorScheme = "auto" | "solarized" | "monokai" | "contrast";
export type FontSize = 12 | 13 | 14 | 16 | 18;
export type TabSize = 2 | 4 | 8;

export interface EditorSettings {
  /** Show the line-number gutter. */
  lineNumbers: boolean;
  /** Soft-wrap long lines instead of horizontal scrolling. */
  wordWrap: boolean;
  /** Enable syntax highlighting (the text stays editable normally). */
  syntaxHighlighting: boolean;
  /** Colour scheme used by the highlighter. */
  colorScheme: ColorScheme;
  /** Continue `#` / `//` comment prefixes when pressing Enter. */
  commentContinuation: boolean;
  /** Keep the current indentation when pressing Enter. */
  autoIndent: boolean;
  /** Insert a matching `)` when typing `(`. */
  autoCloseBrackets: boolean;
  /** Enable Vim-style modal key bindings. */
  vimMode: boolean;
  tabSize: TabSize;
  fontSize: FontSize;
}

export const DEFAULT_SETTINGS: EditorSettings = {
  lineNumbers: true,
  wordWrap: false,
  syntaxHighlighting: true,
  colorScheme: "auto",
  commentContinuation: true,
  autoIndent: true,
  autoCloseBrackets: true,
  vimMode: false,
  tabSize: 2,
  fontSize: 14,
};

const STORAGE_KEY = "swcirc.settings";
const COLOR_SCHEMES: readonly ColorScheme[] = ["auto", "solarized", "monokai", "contrast"];
const FONT_SIZES: readonly FontSize[] = [12, 13, 14, 16, 18];
const TAB_SIZES: readonly TabSize[] = [2, 4, 8];

function isBoolean(value: unknown): value is boolean {
  return typeof value === "boolean";
}

/** Load and validate the persisted settings, falling back to the defaults. */
export function loadSettings(): EditorSettings {
  const raw = readStorage(STORAGE_KEY);
  if (!raw) return { ...DEFAULT_SETTINGS };
  try {
    const parsed = JSON.parse(raw) as Partial<EditorSettings>;
    const result: EditorSettings = { ...DEFAULT_SETTINGS };
    if (isBoolean(parsed.lineNumbers)) result.lineNumbers = parsed.lineNumbers;
    if (isBoolean(parsed.wordWrap)) result.wordWrap = parsed.wordWrap;
    if (isBoolean(parsed.syntaxHighlighting)) {
      result.syntaxHighlighting = parsed.syntaxHighlighting;
    }
    if (parsed.colorScheme && COLOR_SCHEMES.includes(parsed.colorScheme)) {
      result.colorScheme = parsed.colorScheme;
    }
    if (isBoolean(parsed.commentContinuation)) {
      result.commentContinuation = parsed.commentContinuation;
    }
    if (isBoolean(parsed.autoIndent)) result.autoIndent = parsed.autoIndent;
    if (isBoolean(parsed.autoCloseBrackets)) {
      result.autoCloseBrackets = parsed.autoCloseBrackets;
    }
    if (isBoolean(parsed.vimMode)) result.vimMode = parsed.vimMode;
    if (parsed.tabSize !== undefined && TAB_SIZES.includes(parsed.tabSize)) {
      result.tabSize = parsed.tabSize;
    }
    if (parsed.fontSize !== undefined && FONT_SIZES.includes(parsed.fontSize)) {
      result.fontSize = parsed.fontSize;
    }
    return result;
  } catch {
    return { ...DEFAULT_SETTINGS };
  }
}

/** Persist the current settings. */
export function saveSettings(settings: EditorSettings): void {
  writeStorage(STORAGE_KEY, JSON.stringify(settings));
}

/** True when two settings objects are equal. */
export function settingsEqual(left: EditorSettings, right: EditorSettings): boolean {
  return (
    left.lineNumbers === right.lineNumbers &&
    left.wordWrap === right.wordWrap &&
    left.syntaxHighlighting === right.syntaxHighlighting &&
    left.colorScheme === right.colorScheme &&
    left.commentContinuation === right.commentContinuation &&
    left.autoIndent === right.autoIndent &&
    left.autoCloseBrackets === right.autoCloseBrackets &&
    left.vimMode === right.vimMode &&
    left.tabSize === right.tabSize &&
    left.fontSize === right.fontSize
  );
}

export const SETTINGS_OPTIONS = {
  colorSchemes: COLOR_SCHEMES,
  fontSizes: FONT_SIZES,
  tabSizes: TAB_SIZES,
} as const;
