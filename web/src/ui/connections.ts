// Connections tab: every transistor terminal as a sortable, filterable table,
// with copy/download of the current view.

import { t } from "../i18n";
import type { OkResult, Transistor } from "../types";
import { copyWithFeedback } from "../utils/clipboard";
import { downloadText } from "../utils/download";
import { el } from "./dom";
import { announce } from "./status";
import { createSortableTable, type Column } from "./table";

type TypeFilter = "all" | "pmos" | "nmos";

function netName(result: OkResult, id: number): string {
  const net = result.nets.find((candidate) => candidate.id === id);
  return net?.name ?? `#${id}`;
}

function typeBadges(transistor: Transistor): HTMLSpanElement {
  const wrapper = el("span", { class: "badge-row" }, [
    el("span", {
      class: `badge badge-${transistor.type === "pmos" ? "pmos" : "nmos"}`,
      text: transistor.type === "pmos" ? t("result.stats.pmos") : t("result.stats.nmos"),
    }),
  ]);
  if (transistor.weak === true) {
    wrapper.append(el("span", { class: "badge badge-weak", text: t("table.weak") }));
  }
  return wrapper;
}

function netCell(name: string): HTMLSpanElement {
  return el("span", { class: "net-name", text: name });
}

function csvEscape(value: string): string {
  return /[",\n\r]/.test(value) ? `"${value.replace(/"/g, '""')}"` : value;
}

export function buildConnectionsPanel(result: OkResult): HTMLElement {
  const total = result.transistors.length;
  const columns: Column<Transistor>[] = [
    {
      id: "id",
      label: t("table.id"),
      numeric: true,
      sortValue: (row) => row.id,
      render: (row) => el("span", { class: "mono", text: String(row.id) }),
    },
    {
      id: "name",
      label: t("table.name"),
      sortValue: (row) => row.name,
      render: (row) => el("span", { class: "mono", text: row.name }),
    },
    {
      id: "type",
      label: t("table.type"),
      sortValue: (row) => row.type,
      render: (row) => typeBadges(row),
    },
    {
      id: "gate",
      label: t("table.gate"),
      sortValue: (row) => netName(result, row.gate),
      render: (row) => netCell(netName(result, row.gate)),
    },
    {
      id: "source",
      label: t("table.source"),
      sortValue: (row) => netName(result, row.source),
      render: (row) => netCell(netName(result, row.source)),
    },
    {
      id: "drain",
      label: t("table.drain"),
      sortValue: (row) => netName(result, row.drain),
      render: (row) => netCell(netName(result, row.drain)),
    },
    {
      id: "bulk",
      label: t("table.bulk"),
      sortValue: (row) => netName(result, row.bulk),
      render: (row) => netCell(netName(result, row.bulk)),
    },
  ];

  let filter: TypeFilter = "all";
  const table = createSortableTable<Transistor>({
    columns,
    rows: result.transistors,
    initialSort: { column: "id", direction: "ascending" },
    label: t("result.tabs.connections"),
    emptyLabel: t("common.none"),
  });

  const counts = el("span", { class: "table-counts" });
  const updateCounts = (): void => {
    const visible = table.getRows().length;
    counts.textContent =
      visible === total
        ? `${total} ${t("result.stats.total")}`
        : `${visible} / ${total} ${t("result.stats.total")}`;
  };

  const filterButtons: HTMLButtonElement[] = [];
  const filterLabels: [TypeFilter, string][] = [
    ["all", t("table.all")],
    ["pmos", t("result.stats.pmos")],
    ["nmos", t("result.stats.nmos")],
  ];
  const filterGroup = el("div", {
    class: "segmented",
    attrs: { role: "group", "aria-label": t("table.type") },
  });
  for (const [value, label] of filterLabels) {
    const button = el("button", {
      class: "segment",
      attrs: { type: "button", "aria-pressed": "false" },
      text: label,
    });
    button.addEventListener("click", () => {
      filter = value;
      for (const candidate of filterButtons) {
        candidate.setAttribute(
          "aria-pressed",
          candidate === button ? "true" : "false",
        );
      }
      table.setRows(rowsForFilter(result.transistors, filter));
      updateCounts();
    });
    filterButtons.push(button);
    filterGroup.append(button);
  }
  const firstButton = filterButtons[0];
  if (firstButton) firstButton.setAttribute("aria-pressed", "true");
  updateCounts();

  const serialise = (rows: readonly Transistor[]): string => {
    const header = columns.map((column) => column.label);
    const lines = [header.join("\t")];
    for (const row of rows) {
      lines.push(
        [
          String(row.id),
          row.name,
          formatType(row),
          netName(result, row.gate),
          netName(result, row.source),
          netName(result, row.drain),
          netName(result, row.bulk),
        ]
          .map((value) => value.replace(/[\t\n\r]+/g, " "))
          .join("\t"),
      );
    }
    return lines.join("\n");
  };

  const copyButton = el("button", {
    class: "button",
    attrs: { type: "button" },
  }, [
    el("span", { attrs: { "data-copy-label": "true" }, text: t("result.actions.copy") }),
    el("span", { class: "format-hint", attrs: { "aria-hidden": "true" }, text: "TSV" }),
  ]);
  copyButton.addEventListener("click", () => {
    void copyWithFeedback(
      copyButton,
      serialise(table.getRows()),
      t("result.actions.copied"),
      announce,
    );
  });

  const downloadButton = el("button", {
    class: "button",
    attrs: { type: "button" },
  }, [
    el("span", { text: t("result.actions.download") }),
    el("span", { class: "format-hint", attrs: { "aria-hidden": "true" }, text: "CSV" }),
  ]);
  downloadButton.addEventListener("click", () => {
    const header = columns.map((column) => csvEscape(column.label));
    const lines = [header.join(",")];
    for (const row of table.getRows()) {
      lines.push(
        [
          String(row.id),
          row.name,
          formatType(row),
          netName(result, row.gate),
          netName(result, row.source),
          netName(result, row.drain),
          netName(result, row.bulk),
        ]
          .map((value) => csvEscape(value))
          .join(","),
      );
    }
    downloadText("circuit.connections.csv", `${lines.join("\r\n")}\r\n`, "text/csv;charset=utf-8");
  });

  return el("div", { class: "table-panel" }, [
    el("div", { class: "table-toolbar" }, [
      filterGroup,
      counts,
      el("div", { class: "table-actions" }, [copyButton, downloadButton]),
    ]),
    el("div", { class: "table-scroll" }, [table.element]),
  ]);
}

function rowsForFilter(
  transistors: readonly Transistor[],
  filter: TypeFilter,
): Transistor[] {
  if (filter === "all") return [...transistors];
  return transistors.filter((transistor) => transistor.type === filter);
}

function formatType(transistor: Transistor): string {
  const base = transistor.type === "pmos" ? "pmos" : "nmos";
  return transistor.weak === true ? `${base} (${t("table.weak")})` : base;
}
