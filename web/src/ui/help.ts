// Help dialog: quick reference, a complete offline tutorial, shortcuts and
// about information. Built on the native <dialog> element so focus trapping,
// page inerting and Escape handling are provided by the browser.

import { t } from "../i18n";
import { el, svgEl } from "./dom";
import { translateDom } from "./translate";

export interface HelpDialog {
  element: HTMLDialogElement;
  open(): void;
  /** Refresh translated content and the version shown in the about section. */
  refresh(): void;
}

const REFERENCE_PAGE = "reference";

interface TutorialPage {
  id: string;
  titleKey: string;
  paragraphKeys: readonly string[];
  code?: string;
}

const TUTORIAL_PAGES: readonly TutorialPage[] = [
  {
    id: "basics",
    titleKey: "help.page.basics",
    paragraphKeys: ["help.tutorial.basics.p1", "help.tutorial.basics.p2"],
    code: `port: X, Y;
Y = not(X);`,
  },
  {
    id: "expressions",
    titleKey: "help.page.expressions",
    paragraphKeys: ["help.tutorial.expressions.p1", "help.tutorial.expressions.p2"],
    code: `Y1 = X1 & X2 | ~X3;
Y2 = and(or(X1, X2), xor(X3, X4));`,
  },
  {
    id: "outputs",
    titleKey: "help.page.outputs",
    paragraphKeys: ["help.tutorial.outputs.p1", "help.tutorial.outputs.p2"],
    code: `port: X1, X2, S, C;
S = X1 ^ X2;
C = X1 & X2;`,
  },
  {
    id: "sequential",
    titleKey: "help.page.sequential",
    paragraphKeys: ["help.tutorial.sequential.p1", "help.tutorial.sequential.p2"],
    code: `port: CLK, T, Q;
next<rising>(Q) = ~Q;

port: CLK, D, Q;
latch<high>(Q) = D;`,
  },
  {
    id: "constraints",
    titleKey: "help.page.constraints",
    paragraphKeys: ["help.tutorial.constraints.p1", "help.tutorial.constraints.p2"],
    code: `port: CLK, S, R, Q, QN;
assume: ~(S & R);
assume: Q ^ QN;
assert: Q ^ QN;
latch<high>(Q)  = S | (~R & Q);
latch<high>(QN) = R | (~S & QN);`,
  },
  {
    id: "results",
    titleKey: "help.page.results",
    paragraphKeys: ["help.tutorial.results.p1", "help.tutorial.results.p2"],
    code: `[G0] inverter, output n0, inputs X
[G1] gate, output Y, inputs n0, X2`,
  },
];

const SAMPLE = `port: X1, X2, CL, S, C;
S = (X1 ^ X2) ^ CL;
C = (X1 & X2) | (CL & (X1 ^ X2));

next<rising>(Q) = ~Q;
latch<low>(Q) = D;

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

function chevron(backwards: boolean): SVGSVGElement {
  return svgEl(
    "svg",
    {
      class: "icon",
      attrs: {
        viewBox: "0 0 24 24",
        width: 16,
        height: 16,
        "aria-hidden": "true",
        focusable: "false",
      },
    },
    [
      svgEl("path", {
        attrs: { d: backwards ? "M15 6l-6 6 6 6" : "M9 6l6 6-6 6" },
      }),
    ],
  );
}

export function createHelpDialog(getVersion: () => string): HelpDialog {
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

  const nav = el("nav", {
    class: "help-nav",
    attrs: {
      "aria-label": t("help.tutorial.label"),
      "data-i18n-aria-label": "help.tutorial.label",
    },
  });
  const navTitle = el("p", {
    class: "help-nav-title",
    attrs: { "data-i18n": "help.tutorial.label" },
    text: t("help.tutorial.label"),
  });
  nav.append(navTitle);

  const navButtons = new Map<string, HTMLButtonElement>();
  const pageIds: string[] = [REFERENCE_PAGE, ...TUTORIAL_PAGES.map((page) => page.id)];
  for (const pageId of pageIds) {
    const page = TUTORIAL_PAGES.find((candidate) => candidate.id === pageId);
    const titleKey = page?.titleKey ?? "help.page.reference";
    const button = el("button", {
      class: "help-nav-item",
      attrs: {
        type: "button",
        "data-page": pageId,
        "data-i18n": titleKey,
        "aria-current": "false",
      },
      text: t(titleKey),
    });
    button.addEventListener("click", () => showPage(pageId));
    navButtons.set(pageId, button);
    nav.append(button);
  }

  const content = el("div", {
    class: "help-content",
    attrs: { id: "help-content", tabindex: "-1" },
  });

  const previousButton = el(
    "button",
    { class: "button ghost help-step", attrs: { type: "button" } },
    [chevron(true), el("span", { attrs: { "data-i18n": "help.tutorial.previous", text: t("help.tutorial.previous") } })],
  );
  const nextButton = el(
    "button",
    { class: "button ghost help-step", attrs: { type: "button" } },
    [
      el("span", { attrs: { "data-i18n": "help.tutorial.next", text: t("help.tutorial.next") } }),
      chevron(false),
    ],
  );

  let currentPage = REFERENCE_PAGE;

  const referencePage = (): HTMLElement[] => {
    const sampleCode = el("code", { text: SAMPLE });
    return [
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
        el("p", {
          class: "about-version",
          text: t("about.version", { version: getVersion() }),
        }),
      ]),
    ];
  };

  const tutorialPage = (page: TutorialPage): HTMLElement[] => {
    const sections: HTMLElement[] = [
      el("section", { class: "help-section help-page" }, [
        el("h3", { attrs: { "data-i18n": page.titleKey }, text: t(page.titleKey) }),
        ...page.paragraphKeys.map((key) =>
          el("p", { attrs: { "data-i18n": key }, text: t(key) }),
        ),
      ]),
    ];
    if (page.code !== undefined) {
      sections.push(
        el("pre", { class: "help-code" }, [el("code", { text: page.code })]),
      );
    }
    return sections;
  };

  const pageIndex = (id: string): number => pageIds.indexOf(id);

  const updateStepButtons = (): void => {
    const index = pageIndex(currentPage);
    previousButton.disabled = index <= 0;
    nextButton.disabled = index < 0 || index >= pageIds.length - 1;
  };

  const renderCurrentPage = (): void => {
    const page = TUTORIAL_PAGES.find((candidate) => candidate.id === currentPage);
    content.replaceChildren(...(page ? tutorialPage(page) : referencePage()));
    content.scrollTop = 0;
    for (const [id, button] of navButtons) {
      button.setAttribute("aria-current", id === currentPage ? "page" : "false");
    }
    updateStepButtons();
  };

  const showPage = (id: string): void => {
    if (!pageIds.includes(id)) return;
    currentPage = id;
    renderCurrentPage();
  };

  previousButton.addEventListener("click", () => {
    const index = pageIndex(currentPage);
    if (index > 0) {
      const target = pageIds[index - 1];
      if (target !== undefined) showPage(target);
    }
  });
  nextButton.addEventListener("click", () => {
    const index = pageIndex(currentPage);
    if (index >= 0 && index < pageIds.length - 1) {
      const target = pageIds[index + 1];
      if (target !== undefined) showPage(target);
    }
  });

  const layout = el("div", { class: "help-layout" }, [nav, content]);

  const dialog = el(
    "dialog",
    {
      class: "help-dialog",
      attrs: { id: "help-dialog", "aria-labelledby": "help-title" },
    },
    [
      el("div", { class: "dialog-card help-card" }, [
        el("header", { class: "dialog-head" }, [
          el("h2", {
            attrs: { id: "help-title", "data-i18n": "help.title" },
            text: t("help.title"),
          }),
          closeButton,
        ]),
        layout,
        el("footer", { class: "dialog-foot help-foot" }, [
          previousButton,
          nextButton,
          footerClose,
        ]),
      ]),
    ],
  );

  let previousFocus: HTMLElement | null = null;

  const refresh = (): void => {
    translateDom(dialog);
    renderCurrentPage();
  };

  dialog.addEventListener("keydown", (event) => {
    if (event.key !== "Tab") return;
    const focusable = Array.from(
      dialog.querySelectorAll<HTMLElement>(
        'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
      ),
    ).filter((element) => !element.hasAttribute("disabled") && element.offsetParent !== null);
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

  renderCurrentPage();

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
