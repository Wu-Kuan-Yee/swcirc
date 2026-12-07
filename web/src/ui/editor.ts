// Design editor pane: source textarea, examples menu, line/column indicator and
// the synthesize action.

import { EXAMPLES } from "../examples";
import { t } from "../i18n";
import { el } from "./dom";

export interface EditorActions {
  /** Called whenever the draft changes (typing, Tab, example load, clear). */
  onSourceChange(source: string): void;
  onSynthesize(): void;
  onLoadExample(id: string): void;
  onClear(): void;
}

export interface EditorView {
  element: HTMLElement;
  getSource(): string;
  setSource(source: string): void;
  focus(): void;
  updateIndicator(): void;
  setBusy(busy: boolean): void;
  setEnabled(enabled: boolean): void;
  /** Remember the last loaded example so it can be restored after edits. */
  markExampleSource(source: string): void;
}

const INDENT = "  ";

export function createEditor(actions: EditorActions): EditorView {
  const textarea = el("textarea", {
    class: "code-input",
    attrs: {
      id: "design-source",
      rows: 16,
      spellcheck: "false",
      autocapitalize: "off",
      autocorrect: "off",
      autocomplete: "off",
      wrap: "off",
      "data-i18n-placeholder": "editor.placeholder",
    },
  });
  textarea.setAttribute("aria-describedby", "editor-shortcut");

  const lineColumn = el("span", {
    class: "line-column",
    attrs: { "aria-live": "off" },
  });

  const examplesSelect = el("select", {
    class: "control examples-select",
    attrs: {
      id: "examples-select",
      "data-i18n-aria-label": "editor.examples",
      title: t("editor.examples"),
    },
  });
  const placeholderOption = el("option", { attrs: { value: "" } });
  placeholderOption.dataset.i18n = "editor.examples";
  placeholderOption.textContent = t("editor.examples");
  examplesSelect.append(placeholderOption);
  for (const example of EXAMPLES) {
    const option = el("option", { attrs: { value: example.id } });
    if (example.labelKey) {
      option.dataset.i18n = example.labelKey;
    }
    option.textContent = example.labelKey ? t(example.labelKey) : (example.label ?? example.id);
    examplesSelect.append(option);
  }
  examplesSelect.addEventListener("change", () => {
    const id = examplesSelect.value;
    examplesSelect.value = "";
    if (id) actions.onLoadExample(id);
  });

  const clearButton = el("button", {
    class: "button ghost clear-button",
    attrs: { type: "button", "data-i18n": "editor.clear" },
    text: t("editor.clear"),
  });
  clearButton.addEventListener("click", () => {
    actions.onClear();
    textarea.focus();
  });

  // Restoring a loaded example is possible even after its text has been
  // overwritten; the button only appears while the editor differs from the last
  // example that was loaded.
  let loadedExampleSource: string | null = null;
  const restoreButton = el("button", {
    class: "button ghost restore-button",
    attrs: {
      type: "button",
      "data-i18n": "editor.restoreExample",
      hidden: "",
    },
    text: t("editor.restoreExample"),
  });
  restoreButton.hidden = true;
  const refreshRestore = (): void => {
    restoreButton.hidden =
      loadedExampleSource === null || textarea.value === loadedExampleSource;
  };
  restoreButton.addEventListener("click", () => {
    if (loadedExampleSource === null) return;
    applyProgrammaticValue(loadedExampleSource, 0);
    updateIndicator();
    actions.onSourceChange(textarea.value);
    refreshRestore();
    textarea.focus();
  });

  const spinner = el("span", {
    class: "spinner",
    attrs: { "aria-hidden": "true" },
  });
  const synthesizeLabel = el("span", {
    attrs: { "data-i18n": "editor.synthesize", "data-copy-label": "true" },
    text: t("editor.synthesize"),
  });
  const synthesizeButton = el(
    "button",
    {
      class: "button primary synthesize-button",
      attrs: { type: "button" },
    },
    [spinner, synthesizeLabel],
  );
  synthesizeButton.addEventListener("click", actions.onSynthesize);

  const shortcut = el("kbd", {
    class: "shortcut",
    attrs: { "data-i18n": "editor.shortcut", id: "editor-shortcut" },
    text: t("editor.shortcut"),
  });

  const element = el("section", {
    class: "pane editor-pane",
    attrs: { id: "design-pane", "aria-labelledby": "design-heading" },
  }, [
    el("div", { class: "pane-head" }, [
      el("h2", {
        class: "pane-title",
        attrs: { id: "design-heading", "data-i18n": "pane.input" },
        text: t("pane.input"),
      }),
    ]),
    el("div", { class: "editor-toolbar" }, [
      el("label", {
        class: "field-label",
        attrs: { for: "design-source", "data-i18n": "editor.title" },
        text: t("editor.title"),
      }),
      el("div", { class: "toolbar-actions" }, [
        examplesSelect,
        restoreButton,
        clearButton,
      ]),
    ]),
    el("div", { class: "editor-body" }, [textarea]),
    el("div", { class: "editor-footer" }, [
      el("div", { class: "editor-status" }, [lineColumn, shortcut]),
      synthesizeButton,
    ]),
  ]);

  const updateIndicator = (): void => {
    const value = textarea.value;
    const position = textarea.selectionStart ?? 0;
    const before = value.slice(0, position);
    const line = before.split("\n").length;
    const lastNewline = before.lastIndexOf("\n");
    const column = position - lastNewline;
    lineColumn.textContent = t("editor.lineColumn", { line, column });
  };

  const applyProgrammaticValue = (value: string, caret: number | null): void => {
    textarea.value = value;
    if (caret !== null) {
      textarea.setSelectionRange(caret, caret);
    }
  };

  textarea.addEventListener("input", () => {
    updateIndicator();
    refreshRestore();
    actions.onSourceChange(textarea.value);
  });
  textarea.addEventListener("keyup", updateIndicator);
  textarea.addEventListener("click", updateIndicator);
  textarea.addEventListener("select", updateIndicator);
  textarea.addEventListener("focus", updateIndicator);
  document.addEventListener("selectionchange", () => {
    if (document.activeElement === textarea) updateIndicator();
  });

  textarea.addEventListener("keydown", (event) => {
    if (event.key !== "Tab") return;
    event.preventDefault();
    const value = textarea.value;
    const start = textarea.selectionStart ?? 0;
    const end = textarea.selectionEnd ?? start;

    if (event.shiftKey) {
      const lineStart = value.lastIndexOf("\n", start - 1) + 1;
      let removed = 0;
      while (
        removed < INDENT.length &&
        start - removed > lineStart &&
        value.charAt(start - removed - 1) === " "
      ) {
        removed += 1;
      }
      if (removed === 0) return;
      const next = value.slice(0, start - removed) + value.slice(end);
      applyProgrammaticValue(next, start - removed);
    } else {
      const next = value.slice(0, start) + INDENT + value.slice(end);
      applyProgrammaticValue(next, start + INDENT.length);
    }
    updateIndicator();
    refreshRestore();
    actions.onSourceChange(textarea.value);
  });

  let enabled = true;
  let busy = false;
  const refreshEnabled = (): void => {
    synthesizeButton.disabled = !enabled || busy;
  };

  const setBusy = (nextBusy: boolean): void => {
    busy = nextBusy;
    refreshEnabled();
    synthesizeButton.classList.toggle("is-busy", busy);
    synthesizeButton.setAttribute("aria-busy", busy ? "true" : "false");
    synthesizeLabel.textContent = busy ? t("editor.synthesizing") : t("editor.synthesize");
    textarea.setAttribute("aria-busy", busy ? "true" : "false");
  };

  const setEnabled = (nextEnabled: boolean): void => {
    enabled = nextEnabled;
    refreshEnabled();
  };

  return {
    element,
    getSource: () => textarea.value,
    setSource(source: string): void {
      applyProgrammaticValue(source, 0);
      updateIndicator();
      refreshRestore();
    },
    focus(): void {
      textarea.focus();
    },
    updateIndicator,
    setBusy,
    setEnabled,
    markExampleSource(source: string): void {
      loadedExampleSource = source;
      refreshRestore();
    },
  };
}
