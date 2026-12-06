// Result pane: idle state, error state and the success view.

import { t } from "../i18n";
import type { AppState, TabId } from "../state";
import type { SynthesisError } from "../types";
import { el, svgEl } from "./dom";
import { createSuccessView } from "./result-success";
import { registerStatusRegion } from "./status";
import { translateDom } from "./translate";

export interface ResultViewOptions {
  getState(): AppState;
  setActiveTab(tab: TabId): void;
  setZoom(zoom: number): void;
}

export interface ResultView {
  element: HTMLElement;
  render(): void;
  setBusy(busy: boolean): void;
  focusResult(): void;
}

function stateIcon(): SVGSVGElement {
  return svgEl(
    "svg",
    {
      class: "state-icon",
      attrs: {
        viewBox: "0 0 48 48",
        width: 48,
        height: 48,
        "aria-hidden": "true",
        focusable: "false",
      },
    },
    [
      svgEl("rect", { attrs: { x: 4, y: 8, width: 40, height: 2, rx: 1 }, class: "state-icon-rail" }),
      svgEl("rect", { attrs: { x: 4, y: 38, width: 40, height: 2, rx: 1 }, class: "state-icon-rail" }),
      svgEl("path", {
        attrs: { d: "M10 24h8m0 0 12 0M18 15v18" },
        class: "state-icon-line",
      }),
      svgEl("circle", { attrs: { cx: 34, cy: 24, r: 4 }, class: "state-icon-bubble" }),
    ],
  );
}

function renderEmptyState(): HTMLElement {
  return el("div", { class: "state state-empty" }, [
    stateIcon(),
    el("p", { class: "state-message", attrs: { "data-i18n": "result.empty" }, text: t("result.empty") }),
  ]);
}

function errorKindLabel(kind: SynthesisError["kind"]): string {
  switch (kind) {
    case "parse":
      return t("error.parse");
    case "synthesis":
    case "limit":
      return t("error.synthesis");
    default:
      return t("error.unknown");
  }
}

function errorMessage(error: SynthesisError): string {
  const message = (error.message ?? "").trim();
  return message.length > 0 ? message : t("error.unknown");
}

function renderErrorPanel(error: SynthesisError): HTMLElement {
  const children: Node[] = [
    el("div", { class: "error-head" }, [
      el("span", {
        class: "badge badge-danger",
        text: errorKindLabel(error.kind),
      }),
      el("h3", { class: "error-title", text: t("error.title") }),
    ]),
    el("p", { class: "error-message", text: errorMessage(error) }),
  ];

  if (typeof error.line === "number") {
    children.push(
      el("p", {
        class: "error-position",
        text: t("error.position", {
          line: error.line,
          column: typeof error.column === "number" ? error.column : 1,
        }),
      }),
    );
  }

  if (typeof error.snippet === "string" && error.snippet.length > 0) {
    const snippet = el("code", { text: error.snippet });
    children.push(el("pre", { class: "error-snippet" }, [snippet]));
  }

  return el(
    "div",
    {
      class: "state state-error error-panel",
      attrs: {
        role: "alert",
        "aria-label": t("a11y.errorRegion"),
      },
    },
    children,
  );
}

function renderEngineError(): HTMLElement {
  return el(
    "div",
    {
      class: "state state-error error-panel",
      attrs: { role: "alert", "aria-label": t("a11y.errorRegion") },
    },
    [
      el("div", { class: "error-head" }, [
        el("span", { class: "badge badge-danger", text: t("error.unknown") }),
      ]),
      el("h3", { class: "error-title", text: t("error.title") }),
      el("p", { class: "error-message", text: t("error.wasm") }),
    ],
  );
}

export function createResultView(options: ResultViewOptions): ResultView {
  const heading = el("h2", {
    class: "pane-title",
    attrs: { id: "result-heading", tabindex: "-1", "data-i18n": "pane.result" },
    text: t("pane.result"),
  });

  const loading = el(
    "span",
    { class: "result-loading", attrs: { hidden: true } },
    [
      el("span", { class: "spinner", attrs: { "aria-hidden": "true" } }),
      el("span", { attrs: { "data-i18n": "editor.synthesizing" }, text: t("editor.synthesizing") }),
    ],
  );

  const content = el("div", { class: "result-content" });

  const statusRegion = el("div", {
    class: "visually-hidden",
    attrs: {
      id: "status-region",
      role: "status",
      "aria-live": "polite",
      "aria-atomic": "true",
    },
  });
  registerStatusRegion(statusRegion);

  const scroll = el(
    "div",
    {
      class: "result-scroll",
      attrs: { role: "region", "aria-label": t("a11y.resultRegion") },
    },
    [content],
  );

  const section = el(
    "section",
    {
      class: "pane result-pane",
      attrs: { id: "result-pane", "aria-labelledby": "result-heading" },
    },
    [
      el("div", { class: "pane-head" }, [heading, loading]),
      scroll,
      statusRegion,
    ],
  );

  const render = (): void => {
    const state = options.getState();
    content.replaceChildren();
    content.setAttribute("aria-busy", state.busy ? "true" : "false");
    if (state.engineError) {
      content.append(renderEngineError());
    } else if (!state.result) {
      content.append(renderEmptyState());
    } else if (!state.result.ok) {
      content.append(renderErrorPanel(state.result.error));
    } else {
      content.append(createSuccessView(state.result, options));
    }
    translateDom(section);
  };

  const setBusy = (busy: boolean): void => {
    section.classList.toggle("is-busy", busy);
    loading.hidden = !busy;
    content.setAttribute("aria-busy", busy ? "true" : "false");
    if (busy) {
      loading.removeAttribute("hidden");
    } else {
      loading.setAttribute("hidden", "");
    }
  };

  return {
    element: section,
    render,
    setBusy,
    focusResult(): void {
      heading.focus({ preventScroll: true });
    },
  };
}
