// Re-translate static markup marked with data-i18n attributes.
//
// Dynamic regions (result summaries, tables, the help dialog) are rebuilt by
// their own renderers when the language changes; this pass handles all fixed
// labels, titles and placeholders.

import { t } from "../i18n";

const ATTRIBUTES: readonly [string, string][] = [
  ["data-i18n", "text"],
  ["data-i18n-aria-label", "aria-label"],
  ["data-i18n-title", "title"],
  ["data-i18n-placeholder", "placeholder"],
];

export function translateDom(root: ParentNode = document): void {
  for (const [dataAttribute, target] of ATTRIBUTES) {
    for (const element of root.querySelectorAll<HTMLElement>(`[${dataAttribute}]`)) {
      const key = element.getAttribute(dataAttribute);
      if (!key) continue;
      const value = t(key);
      if (target === "text") {
        element.textContent = value;
      } else {
        element.setAttribute(target, value);
      }
    }
  }
}

/** Update document-level localised metadata. */
export function translateDocument(): void {
  const title = t("app.title");
  const tagline = t("app.tagline");
  document.title = `${title} — ${tagline}`;
  const description = document.querySelector<HTMLMetaElement>('meta[name="description"]');
  if (description) description.content = t("about.description");
}
