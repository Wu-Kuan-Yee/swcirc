// Sortable data table used by the Connections and Nets tabs.

import { clear, el } from "./dom";

export type SortDirection = "ascending" | "descending";

export interface SortState {
  column: string;
  direction: SortDirection;
}

export interface Column<T> {
  id: string;
  /** Already-localised column label. */
  label: string;
  sortValue(row: T): string | number;
  render(row: T): Node;
  numeric?: boolean;
}

export interface SortableTable<T> {
  element: HTMLTableElement;
  /** Rows in the currently displayed (sorted) order. */
  getRows(): T[];
  setRows(rows: readonly T[]): void;
}

export interface SortableTableOptions<T> {
  columns: readonly Column<T>[];
  rows: readonly T[];
  initialSort: SortState;
  /** Accessible table name. */
  label: string;
  emptyLabel: string;
}

function compareValues(a: string | number, b: string | number): number {
  if (typeof a === "number" && typeof b === "number") return a - b;
  return String(a).localeCompare(String(b), undefined, {
    numeric: true,
    sensitivity: "base",
  });
}

export function createSortableTable<T>(
  options: SortableTableOptions<T>,
): SortableTable<T> {
  let rows = [...options.rows];
  let sort: SortState = { ...options.initialSort };

  const body = el("tbody");
  const headers = new Map<string, HTMLTableCellElement>();

  const sortRows = (): T[] => {
    const column =
      options.columns.find((candidate) => candidate.id === sort.column) ??
      options.columns[0];
    if (!column) return [...rows];
    return [...rows].sort((a, b) => {
      const result = compareValues(column.sortValue(a), column.sortValue(b));
      return sort.direction === "ascending" ? result : -result;
    });
  };

  const updateHeaders = (): void => {
    for (const [id, header] of headers) {
      if (id === sort.column) {
        header.setAttribute("aria-sort", sort.direction);
      } else {
        header.removeAttribute("aria-sort");
      }
      const indicator = header.querySelector<HTMLElement>(".sort-indicator");
      if (indicator) {
        const active = id === sort.column;
        indicator.textContent = active
          ? sort.direction === "ascending"
            ? "▲"
            : "▼"
          : "↕";
        indicator.classList.toggle("is-active", active);
      }
    }
  };

  const renderBody = (): void => {
    clear(body);
    const sorted = sortRows();
    if (sorted.length === 0) {
      body.append(
        el("tr", { class: "table-empty-row" }, [
          el("td", {
            attrs: { colspan: options.columns.length },
            class: "table-empty",
            text: options.emptyLabel,
          }),
        ]),
      );
      updateHeaders();
      return;
    }
    for (const row of sorted) {
      const tr = el("tr");
      for (const column of options.columns) {
        const cell = el("td", {
          class: column.numeric === true ? "numeric" : undefined,
        });
        cell.append(column.render(row));
        tr.append(cell);
      }
      body.append(tr);
    }
    updateHeaders();
  };

  const headRow = el("tr");
  for (const column of options.columns) {
    const header = el("th", {
      attrs: { scope: "col" },
      class: column.numeric === true ? "numeric" : undefined,
    });
    const button = el("button", {
      class: "sort-button",
      attrs: { type: "button" },
    }, [
      el("span", { text: column.label }),
      el("span", {
        class: "sort-indicator",
        attrs: { "aria-hidden": "true" },
        text: "↕",
      }),
    ]);
    button.addEventListener("click", () => {
      if (sort.column === column.id) {
        sort = {
          column: column.id,
          direction:
            sort.direction === "ascending" ? "descending" : "ascending",
        };
      } else {
        sort = { column: column.id, direction: "ascending" };
      }
      renderBody();
    });
    header.append(button);
    headers.set(column.id, header);
    headRow.append(header);
  }

  const table = el("table", {
    class: "data-table",
    attrs: { "aria-label": options.label },
  }, [
    el("caption", { class: "visually-hidden", text: options.label }),
    el("thead", {}, [headRow]),
    body,
  ]);

  renderBody();

  return {
    element: table,
    getRows: sortRows,
    setRows(nextRows: readonly T[]): void {
      rows = [...nextRows];
      renderBody();
    },
  };
}
