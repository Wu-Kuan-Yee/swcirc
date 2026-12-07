// Success view: summary chips plus the tabbed result panels.

import { t } from "../i18n";
import { TABS, type AppState, type TabId } from "../state";
import type { OkResult } from "../types";
import { formatElapsed } from "../utils/format";
import { buildCodePanel } from "./code";
import { buildConnectionsPanel } from "./connections";
import { el, svgEl } from "./dom";
import { buildNetsPanel } from "./nets";
import { buildSchematicPanel } from "./schematic";
import { translateDom } from "./translate";

export interface SuccessViewOptions {
  getState(): AppState;
  setActiveTab(tab: TabId): void;
  setZoom(zoom: number): void;
}

type ChipTone = "neutral" | "success" | "accent";

function chipIcon(tone: ChipTone): SVGSVGElement {
  const path =
    tone === "success"
      ? "M4.5 12.5l4 4 10-9"
      : "M12 3.5l2.3 4.8 5.2.7-3.8 3.6.9 5.2-4.6-2.5-4.6 2.5.9-5.2L4.5 9l5.2-.7z";
  return svgEl(
    "svg",
    {
      class: "chip-icon",
      attrs: {
        viewBox: "0 0 24 24",
        width: 16,
        height: 16,
        "aria-hidden": "true",
        focusable: "false",
      },
    },
    [svgEl("path", { attrs: { d: path } })],
  );
}

function chip(
  label: string,
  value?: string,
  options: { tone?: ChipTone; icon?: boolean } = {},
): HTMLLIElement {
  const tone = options.tone ?? "neutral";
  const children: Node[] = [];
  if (options.icon === true) children.push(chipIcon(tone));
  children.push(el("span", { class: "chip-label", text: label }));
  if (value !== undefined) {
    children.push(el("span", { class: "chip-value", text: value }));
  }
  return el("li", { class: `chip chip-${tone}` }, children);
}

function createSummary(result: OkResult): HTMLElement {
  const { design, stats } = result;
  const kind =
    design.kind === "sequential"
      ? t("result.kind.sequential")
      : t("result.kind.combinational");

  const inputNames = [...design.inputs];
  if (design.clock) inputNames.push(design.clock);
  const ioLine = el("p", { class: "io-line" }, [
    el("span", { class: "visually-hidden", text: t("schematic.gateInputs") }),
    el("span", { class: "io-names", text: inputNames.join(", ") }),
    el("span", {
      class: "io-arrow",
      attrs: { "aria-hidden": "true" },
      text: "→",
    }),
    el("span", { class: "visually-hidden", text: t("schematic.output") }),
    el("span", { class: "io-names", text: design.outputs.join(", ") }),
  ]);

  const chips = el("ul", { class: "chips", attrs: { "aria-label": t("result.title") } });
  chips.append(chip(t("result.stats.pmos"), String(stats.pmos)));
  chips.append(chip(t("result.stats.nmos"), String(stats.nmos)));
  chips.append(chip(t("result.stats.total"), String(stats.transistors)));
  chips.append(chip(t("result.stats.gates"), String(stats.gates)));

  const search = stats.search;
  if (search) {
    chips.append(
      chip(
        t("result.stats.mode"),
        search.mode === "exact"
          ? t("result.stats.modeExact")
          : t("result.stats.modeHeuristic"),
      ),
    );
  }
  if (search && Number.isFinite(search.elapsedMs)) {
    chips.append(
      chip(
        t("result.stats.time"),
        t("result.elapsed", { value: formatElapsed(search.elapsedMs) }),
      ),
    );
  }

  if (stats.verification && stats.verification.status === "passed") {
    chips.append(
      chip(t("result.stats.verified"), undefined, { tone: "success", icon: true }),
    );
  }

  if (search && search.optimal) {
    chips.append(
      chip(t("result.stats.optimal"), undefined, { tone: "success", icon: true }),
    );
  }

  const constraintLines: HTMLElement[] = [];
  for (const expression of design.assume ?? []) {
    constraintLines.push(
      el("p", { class: "constraint-line" }, [
        el("span", { class: "constraint-key", text: "assume:" }),
        el("code", { text: expression }),
      ]),
    );
  }
  for (const expression of design.assert ?? []) {
    constraintLines.push(
      el("p", { class: "constraint-line" }, [
        el("span", { class: "constraint-key", text: "assert:" }),
        el("code", { text: expression }),
      ]),
    );
  }

  return el("div", { class: "result-summary" }, [
    el("div", { class: "summary-top" }, [
      el("span", {
        class: `badge badge-kind kind-${design.kind}`,
        text: kind,
      }),
      ioLine,
    ]),
    chips,
    ...constraintLines,
  ]);
}

export function createSuccessView(
  result: OkResult,
  options: SuccessViewOptions,
): HTMLElement {
  const tabButtons = new Map<TabId, HTMLButtonElement>();
  const cache = new Map<TabId, HTMLElement>();

  const initial = options.getState().activeTab;
  let currentTabId: TabId = TABS.some((tab) => tab.id === initial)
    ? initial
    : "schematic";

  const tablist = el("div", {
    class: "tabs",
    attrs: { role: "tablist", "aria-label": t("result.title") },
  });

  const panelHost = el("div", {
    class: "tab-panel",
    attrs: { role: "tabpanel", tabindex: "0", id: "result-panel" },
  });

  const panelFor = (tab: TabId): HTMLElement => {
    switch (tab) {
      case "schematic":
        return buildSchematicPanel(result, {
          getState: options.getState,
          onZoomChange: options.setZoom,
        });
      case "connections":
        return buildConnectionsPanel(result);
      case "nets":
        return buildNetsPanel(result);
      case "netlist":
        return buildCodePanel({
          code: result.text,
          filename: "circuit.netlist.txt",
          labelKey: "result.tabs.netlist",
        });
      case "spice":
        return buildCodePanel({
          code: result.spice,
          filename: "circuit.spice",
          labelKey: "result.tabs.spice",
        });
    }
  };

  const activate = (tab: TabId, moveFocus: boolean): void => {
    currentTabId = tab;
    options.setActiveTab(tab);
    for (const [id, button] of tabButtons) {
      const selected = id === tab;
      button.setAttribute("aria-selected", selected ? "true" : "false");
      button.tabIndex = selected ? 0 : -1;
      if (selected) panelHost.setAttribute("aria-labelledby", button.id);
    }
    let panel = cache.get(tab);
    if (!panel) {
      panel = panelFor(tab);
      cache.set(tab, panel);
    }
    panelHost.replaceChildren(panel);
    translateDom(panelHost);
    if (moveFocus) tabButtons.get(tab)?.focus();
  };

  for (const tab of TABS) {
    const button = el("button", {
      class: "tab",
      attrs: {
        type: "button",
        role: "tab",
        id: `result-tab-${tab.id}`,
        "aria-controls": "result-panel",
        "aria-selected": "false",
        tabindex: "-1",
      },
      text: t(tab.labelKey),
    });
    button.addEventListener("click", () => activate(tab.id, false));
    tabButtons.set(tab.id, button);
    tablist.append(button);
  }

  tablist.addEventListener("keydown", (event) => {
    const current = TABS.findIndex((tab) => tab.id === currentTabId);
    if (current < 0) return;
    let next = current;
    switch (event.key) {
      case "ArrowRight":
      case "ArrowDown":
        next = (current + 1) % TABS.length;
        break;
      case "ArrowLeft":
      case "ArrowUp":
        next = (current - 1 + TABS.length) % TABS.length;
        break;
      case "Home":
        next = 0;
        break;
      case "End":
        next = TABS.length - 1;
        break;
      default:
        return;
    }
    event.preventDefault();
    const target = TABS[next];
    if (target) activate(target.id, true);
  });

  const element = el("div", { class: "success-view" }, [
    createSummary(result),
    tablist,
    panelHost,
  ]);

  activate(currentTabId, false);
  return element;
}
