// Help dialog: design-language cheat sheet, output model, shortcuts and about
// information. Built on the native <dialog> element so focus trapping, page
// inerting and Escape handling are provided by the browser.

import { t } from "../i18n";
import { el, svgEl } from "./dom";
import { translateDom } from "./translate";

export interface HelpDialog {
  element: HTMLDialogElement;
  open(): void;
  /** Refresh translated content and the version shown in the about section. */
  refresh(): void;
}

const SAMPLE = `# Behaviour, not structure.
port: X1, X2, CL, S, C;

# Operators (~ ! & * ^ + |) or the equivalent function calls:
S = (X1 ^ X2) ^ CL;
C = (X1 & X2) | (CL & (X1 ^ X2));

# Registers and latches
next<rising>(Q) = ~Q;
latch<low>(Q) = D;

# Environment assumptions and circuit assertions
assume: ~(S & R);
assert: Q ^ QN;`;

function closeIcon(): SVGSVGElement {
  return svgEl(
    "svg",
    {
      class: "icon",
      attrs: {
        viewBox: "0 0 24 24",
        width: 20,
        height: 20,
        "aria-hidden": "true",
        focusable: "false",
      },
    },
    [svgEl("path", { attrs: { d: "M6 6l12 12M18 6L6 18" } })],
  );
}

export function createHelpDialog(getVersion: () => string): HelpDialog {
  const versionText = el("p", {
    class: "about-version",
    text: t("about.version", { version: getVersion() }),
  });
  const closeButton = el(
    "button",
    {
      class: "icon-button dialog-close",
      attrs: {
        type: "button",
        "data-i18n-aria-label": "help.close",
        "data-i18n-title": "help.close",
      },
    },
    [closeIcon()],
  );
  closeButton.addEventListener("click", () => dialog.close());

  const footerClose = el("button", {
    class: "button primary",
    attrs: { type: "button", "data-i18n": "actions.close" },
    text: t("actions.close"),
  });
  footerClose.addEventListener("click", () => dialog.close());

  const sampleCode = el("code", { text: SAMPLE });

  const body = el("div", { class: "dialog-body" }, [
    el("section", { class: "help-section" }, [
      el("h3", { attrs: { "data-i18n": "help.inputLanguage" }, text: t("help.inputLanguage") }),
      el("p", { attrs: { "data-i18n": "help.inputHelp" }, text: t("help.inputHelp") }),
      el("pre", { class: "help-code" }, [sampleCode]),
      el("p", { attrs: { "data-i18n": "help.examples" }, text: t("help.examples") }),
    ]),
    el("section", { class: "help-section" }, [
      el("h3", { attrs: { "data-i18n": "help.model" }, text: t("help.model") }),
      el("p", { attrs: { "data-i18n": "help.modelHelp" }, text: t("help.modelHelp") }),
    ]),
    el("section", { class: "help-section" }, [
      el("h3", { attrs: { "data-i18n": "help.shortcuts" }, text: t("help.shortcuts") }),
      el("ul", { class: "help-list" }, [
        el("li", { attrs: { "data-i18n": "help.synthShortcut" }, text: t("help.synthShortcut") }),
      ]),
    ]),
    el("section", { class: "help-section help-about" }, [
      el("h3", { attrs: { "data-i18n": "about.title" }, text: t("about.title") }),
      el("p", { attrs: { "data-i18n": "about.description" }, text: t("about.description") }),
      el("p", { attrs: { "data-i18n": "about.license" }, text: t("about.license") }),
      versionText,
    ]),
  ]);

  const dialog = el(
    "dialog",
    {
      class: "help-dialog",
      attrs: { id: "help-dialog", "aria-labelledby": "help-title" },
    },
    [
      el("div", { class: "dialog-card" }, [
        el("header", { class: "dialog-head" }, [
          el("h2", {
            attrs: { id: "help-title", "data-i18n": "help.title" },
            text: t("help.title"),
          }),
          closeButton,
        ]),
        body,
        el("footer", { class: "dialog-foot" }, [footerClose]),
      ]),
    ],
  );

  let previousFocus: HTMLElement | null = null;

  const refresh = (): void => {
    translateDom(dialog);
    versionText.textContent = t("about.version", { version: getVersion() });
  };

  dialog.addEventListener("keydown", (event) => {
    if (event.key !== "Tab") return;
    const focusable = Array.from(
      dialog.querySelectorAll<HTMLElement>(
        'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
      ),
    ).filter((element) => !element.hasAttribute("disabled"));
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (!first || !last) return;
    const active = document.activeElement;
    if (event.shiftKey && (active === first || !dialog.contains(active))) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && (active === last || !dialog.contains(active))) {
      event.preventDefault();
      first.focus();
    }
  });

  dialog.addEventListener("close", () => {
    document.body.classList.remove("dialog-open");
    const target = previousFocus;
    previousFocus = null;
    if (target && target.isConnected) target.focus();
  });

  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
  });

  return {
    element: dialog,
    refresh,
    open(): void {
      if (dialog.open) return;
      previousFocus = document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
      refresh();
      document.body.classList.add("dialog-open");
      if (typeof dialog.showModal === "function") {
        dialog.showModal();
      } else {
        dialog.setAttribute("open", "");
      }
      closeButton.focus();
    },
  };
}
