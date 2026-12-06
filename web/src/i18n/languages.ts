// Language catalogue for the swcirc web application.
// `native` is the name of the language written in that language; it is never
// translated. The English (en) entry is the reference locale used for fallback.
// `code` values follow BCP 47 and match the file names in ./locales.

export interface LanguageInfo {
  code: string;
  native: string;
}

export const LANGUAGES: LanguageInfo[] = [
  { code: "be", native: "Беларуская" },
  { code: "ca", native: "Català" },
  { code: "cs", native: "Čeština" },
  { code: "da", native: "Dansk" },
  { code: "de", native: "Deutsch" },
  { code: "el", native: "Ελληνικά" },
  { code: "en", native: "English" },
  { code: "eo", native: "Esperanto" },
  { code: "es", native: "Español" },
  { code: "fi", native: "Suomi" },
  { code: "fr", native: "Français" },
  { code: "hu", native: "Magyar" },
  { code: "id", native: "Bahasa Indonesia" },
  { code: "it", native: "Italiano" },
  { code: "ja", native: "日本語" },
  { code: "ka", native: "ქართული" },
  { code: "ko", native: "한국어" },
  { code: "nl", native: "Nederlands" },
  { code: "no", native: "Norsk" },
  { code: "pl", native: "Polski" },
  { code: "pt", native: "Português" },
  { code: "pt-BR", native: "Português (Brasil)" },
  { code: "ro", native: "Română" },
  { code: "ru", native: "Русский" },
  { code: "sr", native: "Српски" },
  { code: "sv", native: "Svenska" },
  { code: "th", native: "ไทย" },
  { code: "tr", native: "Türkçe" },
  { code: "uk", native: "Українська" },
  { code: "vi", native: "Tiếng Việt" },
  { code: "zh-CN", native: "简体中文" },
  { code: "zh-TW", native: "繁體中文" },
];

export const DEFAULT_LANGUAGE = "en";

/** Match the browser language preferences against the catalogue. */
export function detectLanguage(): string {
  const nav = typeof navigator === "undefined" ? undefined : navigator;
  const preferred: string[] = [];
  if (nav) {
    for (const tag of nav.languages ?? []) preferred.push(tag);
    if (nav.language) preferred.push(nav.language);
  }
  for (const tag of preferred) {
    const normalized = tag.replace("_", "-");
    const exact = LANGUAGES.find(
      (l) => l.code.toLowerCase() === normalized.toLowerCase(),
    );
    if (exact) return exact.code;
    const base = (normalized.split("-")[0] ?? "").toLowerCase();
    const baseMatch = LANGUAGES.find(
      (l) => l.code.toLowerCase() === base,
    );
    if (baseMatch) return baseMatch.code;
  }
  return DEFAULT_LANGUAGE;
}
