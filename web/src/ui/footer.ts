// Application footer: version information.

import { t } from "../i18n";
import { el } from "./dom";

export interface FooterView {
  element: HTMLElement;
  setVersion(version: string): void;
}

export function createFooter(version: string): FooterView {
  const versionElement = el("span", { class: "footer-version" });
  const element = el("footer", { class: "app-footer" }, [
    el("div", { class: "app-footer-inner" }, [versionElement]),
  ]);

  const setVersion = (nextVersion: string): void => {
    versionElement.textContent = t("footer.version", { version: nextVersion });
  };
  setVersion(version);

  return { element, setVersion };
}
