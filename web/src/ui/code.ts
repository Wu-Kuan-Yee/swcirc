// Monospace code panels for the netlist and SPICE tabs, with copy and download.

import { t } from "../i18n";
import { copyWithFeedback } from "../utils/clipboard";
import { downloadText } from "../utils/download";
import { el } from "./dom";
import { announce } from "./status";

export interface CodePanelOptions {
  code: string;
  filename: string;
  /** i18n key describing the panel content. */
  labelKey: string;
}

export function buildCodePanel(options: CodePanelOptions): HTMLElement {
  const label = t(options.labelKey);

  const copyButton = el("button", {
    class: "button",
    attrs: { type: "button" },
  }, [
    el("span", { attrs: { "data-copy-label": "true" }, text: t("result.actions.copy") }),
  ]);
  copyButton.addEventListener("click", () => {
    void copyWithFeedback(
      copyButton,
      options.code,
      t("result.actions.copied"),
      announce,
    );
  });

  const downloadButton = el("button", {
    class: "button",
    attrs: { type: "button" },
  }, [el("span", { text: t("result.actions.download") })]);
  downloadButton.addEventListener("click", () => {
    downloadText(options.filename, options.code);
  });

  const code = el("code", { text: options.code });
  const pre = el("pre", {
    class: "code-block",
    attrs: { tabindex: "0", "aria-label": label },
  }, [code]);

  return el("div", { class: "code-panel" }, [
    el("div", { class: "code-toolbar" }, [
      el("span", { class: "code-filename mono", text: options.filename }),
      el("div", { class: "code-actions" }, [copyButton, downloadButton]),
    ]),
    pre,
  ]);
}
