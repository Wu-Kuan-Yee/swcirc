// Nets tab: every net with its role, aliases and the transistors attached to
// it, split into gate connections and source/drain/bulk connections.

import { t } from "../i18n";
import type { Net, NetRole, OkResult, Transistor } from "../types";
import { el } from "./dom";
import { createSortableTable, type Column } from "./table";

const ROLE_KEYS: Record<NetRole, string> = {
  vdd: "role.vdd",
  gnd: "role.gnd",
  input: "role.input",
  output: "role.output",
  state: "role.state",
  clock: "role.clock",
  internal: "role.internal",
  clock_bar: "role.clockBar",
};

function roleLabel(role: NetRole): string {
  return t(ROLE_KEYS[role] ?? "role.internal");
}

interface TerminalUse {
  transistor: string;
  terminal: "S" | "D" | "B";
}

interface NetUsage {
  gates: string[];
  terminals: TerminalUse[];
}

function collectUsage(result: OkResult): Map<number, NetUsage> {
  const usage = new Map<number, NetUsage>();
  const entry = (id: number): NetUsage => {
    let current = usage.get(id);
    if (!current) {
      current = { gates: [], terminals: [] };
      usage.set(id, current);
    }
    return current;
  };
  for (const transistor of result.transistors) {
    entry(transistor.gate).gates.push(transistor.name);
    entry(transistor.source).terminals.push({
      transistor: transistor.name,
      terminal: "S",
    });
    entry(transistor.drain).terminals.push({
      transistor: transistor.name,
      terminal: "D",
    });
    entry(transistor.bulk).terminals.push({
      transistor: transistor.name,
      terminal: "B",
    });
  }
  return usage;
}

function terminalChips(terminals: readonly TerminalUse[]): HTMLElement {
  if (terminals.length === 0) {
    return el("span", { class: "muted", text: t("common.none") });
  }
  const wrapper = el("span", { class: "terminal-list" });
  for (const use of terminals) {
    wrapper.append(
      el("span", { class: "terminal-chip" }, [
        el("span", { class: "mono", text: use.transistor }),
        el("sup", { class: "terminal-letter", text: use.terminal }),
      ]),
    );
  }
  return wrapper;
}

function gateList(gates: readonly string[]): HTMLElement {
  if (gates.length === 0) {
    return el("span", { class: "muted", text: t("common.none") });
  }
  return el("span", { class: "terminal-list" }, gates.map((gate) =>
    el("span", { class: "terminal-chip" }, [
      el("span", { class: "mono", text: gate }),
    ]),
  ));
}

function netCell(net: Net): HTMLElement {
  const cell = el("span", { class: "net-cell" }, [
    el("span", { class: "net-name", text: net.name }),
  ]);
  if (net.aliases && net.aliases.length > 0) {
    const aliases = el("span", { class: "net-aliases" });
    for (const alias of net.aliases) {
      aliases.append(el("span", { class: "net-alias", text: alias }));
    }
    cell.append(aliases);
  }
  return cell;
}

export function buildNetsPanel(result: OkResult): HTMLElement {
  const usage = collectUsage(result);
  const empty = (): NetUsage => ({ gates: [], terminals: [] });

  const columns: Column<Net>[] = [
    {
      id: "id",
      label: t("table.id"),
      numeric: true,
      sortValue: (net) => net.id,
      render: (net) => el("span", { class: "mono", text: String(net.id) }),
    },
    {
      id: "net",
      label: t("table.net"),
      sortValue: (net) => net.name,
      render: (net) => netCell(net),
    },
    {
      id: "role",
      label: t("table.role"),
      sortValue: (net) => roleLabel(net.role),
      render: (net) =>
        el("span", {
          class: `badge badge-role role-${net.role}`,
          text: roleLabel(net.role),
        }),
    },
    {
      id: "gates",
      label: t("table.gate"),
      sortValue: (net) => (usage.get(net.id) ?? empty()).gates.join(", "),
      render: (net) => gateList((usage.get(net.id) ?? empty()).gates),
    },
    {
      id: "terminals",
      label: `${t("table.source")} / ${t("table.drain")} / ${t("table.bulk")}`,
      sortValue: (net) =>
        (usage.get(net.id) ?? empty()).terminals
          .map((use) => `${use.transistor}${use.terminal}`)
          .join(", "),
      render: (net) => terminalChips((usage.get(net.id) ?? empty()).terminals),
    },
  ];

  const table = createSortableTable<Net>({
    columns,
    rows: result.nets,
    initialSort: { column: "id", direction: "ascending" },
    label: t("result.tabs.nets"),
    emptyLabel: t("common.none"),
  });

  return el("div", { class: "table-panel" }, [
    el("div", { class: "table-toolbar" }, [
      el("span", {
        class: "table-counts",
        text: `${result.nets.length} ${t("result.tabs.nets")}`,
      }),
    ]),
    el("div", { class: "table-scroll" }, [table.element]),
  ]);
}

export type { Transistor };
