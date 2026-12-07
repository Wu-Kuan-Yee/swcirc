// Design editor pane: highlighted code editor, line-number gutter, examples
// menu, line/column indicator and the synthesize action.

import { EXAMPLES } from "../examples";
import { t } from "../i18n";
import type { EditorSettings } from "../settings";
import { el } from "./dom";
import { tokenizeLine } from "./highlight";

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
  /** Apply editor preferences immediately. */
  applySettings(settings: EditorSettings): void;
}

export function createEditor(
  actions: EditorActions,
  initialSettings: EditorSettings,
): EditorView {
  let settings: EditorSettings = { ...initialSettings };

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

  const gutter = el("div", {
    class: "editor-gutter",
    attrs: { "aria-hidden": "true" },
  });
  const highlight = el("pre", {
    class: "editor-highlight",
    attrs: { "aria-hidden": "true" },
  });
  const codeArea = el("div", { class: "editor-code" }, [highlight, textarea]);
  const shell = el("div", { class: "editor-shell" }, [gutter, codeArea]);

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
    el("div", { class: "editor-body" }, [shell]),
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
    updateIndicator();
    scheduleRender();
    actions.onSourceChange(value);
  };

  // --------------------------------------------------------------- rendering

  const syncScroll = (): void => {
    highlight.scrollTop = textarea.scrollTop;
    highlight.scrollLeft = textarea.scrollLeft;
    gutter.scrollTop = textarea.scrollTop;
  };

  const renderNow = (): void => {
    const lines = textarea.value.split("\n");
    const highlightFragment = document.createDocumentFragment();
    const lineNodes: HTMLElement[] = [];
    for (const line of lines) {
      const lineNode = el("div", { class: "editor-line" });
      if (settings.syntaxHighlighting) {
        for (const token of tokenizeLine(line)) {
          lineNode.append(
            el("span", { class: `tok-${token.kind}`, text: token.text }),
          );
        }
      } else {
        lineNode.textContent = line;
      }
      highlightFragment.append(lineNode);
      lineNodes.push(lineNode);
    }
    highlight.replaceChildren(highlightFragment);

    const gutterFragment = document.createDocumentFragment();
    const gutterNodes: HTMLElement[] = [];
    lines.forEach((_line, index) => {
      const number = el("div", {
        class: "editor-line-number",
        text: String(index + 1),
      });
      gutterFragment.append(number);
      gutterNodes.push(number);
    });
    gutter.replaceChildren(gutterFragment);

    // Measure the rendered line boxes so wrapped lines keep their line number
    // on the first visual row (instead of drifting out of sync).
    for (let index = 0; index < lineNodes.length; index += 1) {
      const node = lineNodes[index];
      const number = gutterNodes[index];
      if (node && number) {
        number.style.height = `${node.offsetHeight}px`;
      }
    }

    // The highlight layer must have exactly the textarea's content width so
    // soft wrapping happens at the same positions; the textarea's scrollbar is
    // therefore subtracted from the backdrop.
    highlight.style.width = `${textarea.clientWidth}px`;
    highlight.style.height = `${textarea.clientHeight}px`;
    syncScroll();
  };

  let renderFrame = 0;
  function scheduleRender(): void {
    if (renderFrame !== 0) return;
    renderFrame = window.requestAnimationFrame(() => {
      renderFrame = 0;
      renderNow();
    });
  }

  textarea.addEventListener("scroll", syncScroll);
  textarea.addEventListener("input", () => {
    updateIndicator();
    refreshRestore();
    scheduleRender();
    actions.onSourceChange(textarea.value);
  });
  textarea.addEventListener("keyup", updateIndicator);
  textarea.addEventListener("click", updateIndicator);
  textarea.addEventListener("select", updateIndicator);
  textarea.addEventListener("focus", updateIndicator);
  document.addEventListener("selectionchange", () => {
    if (document.activeElement === textarea) updateIndicator();
  });

  if (typeof ResizeObserver === "function") {
    const observer = new ResizeObserver(() => scheduleRender());
    observer.observe(textarea);
  } else {
    window.addEventListener("resize", scheduleRender);
  }

  // ------------------------------------------------------- keyboard behaviour

  /** Current line indentation and the prefix to insert after a newline. */
  const newlineContinuation = (lineText: string): string => {
    const indentMatch = /^[ \t]*/.exec(lineText);
    const indent = indentMatch?.[0] ?? "";
    const body = lineText.slice(indent.length);
    if (settings.commentContinuation) {
      if (body.startsWith("#")) return `${indent}# `;
      if (body.startsWith("//")) return `${indent}// `;
    }
    return settings.autoIndent ? indent : "";
  };

  textarea.addEventListener("keydown", (event) => {
    if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return;
    const value = textarea.value;
    const start = textarea.selectionStart ?? 0;
    const end = textarea.selectionEnd ?? start;

    if (event.key === "Enter" && !event.shiftKey) {
      const lineStart = value.lastIndexOf("\n", start - 1) + 1;
      const lineText = value.slice(lineStart, start);
      const prefix = newlineContinuation(lineText);
      if (prefix.length === 0) return;
      event.preventDefault();
      const next = `${value.slice(0, start)}\n${prefix}${value.slice(end)}`;
      const caret = start + 1 + prefix.length;
      textarea.value = next;
      textarea.setSelectionRange(caret, caret);
      updateIndicator();
      refreshRestore();
      scheduleRender();
      actions.onSourceChange(next);
      return;
    }

    if (settings.autoCloseBrackets && event.key === "(") {
      event.preventDefault();
      if (start !== end) {
        const next = `${value.slice(0, start)}(${value.slice(start, end)})${value.slice(end)}`;
        textarea.value = next;
        textarea.setSelectionRange(start + 1, end + 1);
      } else {
        const next = `${value.slice(0, start)}()${value.slice(start)}`;
        textarea.value = next;
        textarea.setSelectionRange(start + 1, start + 1);
      }
      updateIndicator();
      refreshRestore();
      scheduleRender();
      actions.onSourceChange(textarea.value);
      return;
    }
    if (settings.autoCloseBrackets && event.key === ")" && start === end) {
      if (value.charAt(start) === ")") {
        event.preventDefault();
        textarea.setSelectionRange(start + 1, start + 1);
        updateIndicator();
      }
      return;
    }

    if (event.key !== "Tab") return;
    event.preventDefault();
    const indent = " ".repeat(settings.tabSize);
    const lineStart = value.lastIndexOf("\n", start - 1) + 1;
    const lineEndRaw = value.indexOf("\n", end);
    const lineEnd = lineEndRaw < 0 ? value.length : lineEndRaw;
    const multiLine = start !== end || value.slice(start, end).includes("\n");

    if (multiLine) {
      const lines = value.slice(lineStart, lineEnd).split("\n");
      const changed = lines
        .map((line) => {
          if (event.shiftKey) {
            let remove = 0;
            while (remove < indent.length && line[remove] === " ") remove += 1;
            return line.slice(remove);
          }
          return indent + line;
        })
        .join("\n");
      const next = value.slice(0, lineStart) + changed + value.slice(lineEnd);
      textarea.value = next;
      const newStart = lineStart;
      const newEnd = lineStart + changed.length;
      textarea.setSelectionRange(newStart, newEnd);
      updateIndicator();
      refreshRestore();
      scheduleRender();
      actions.onSourceChange(next);
      return;
    }

    if (event.shiftKey) {
      let remove = 0;
      while (
        remove < indent.length &&
        value.charAt(lineStart + remove) === " "
      ) {
        remove += 1;
      }
      if (remove === 0) return;
      const next = value.slice(0, lineStart) + value.slice(lineStart + remove);
      textarea.value = next;
      const caret = Math.max(lineStart, start - remove);
      textarea.setSelectionRange(caret, caret);
      updateIndicator();
      refreshRestore();
      scheduleRender();
      actions.onSourceChange(next);
      return;
    }

    const next = value.slice(0, start) + indent + value.slice(end);
    textarea.value = next;
    textarea.setSelectionRange(start + indent.length, start + indent.length);
    updateIndicator();
    refreshRestore();
    scheduleRender();
    actions.onSourceChange(next);
  });

  // ------------------------------------------------------------- interactions

  const applySettings = (next: EditorSettings): void => {
    settings = { ...next };
    shell.dataset.lineNumbers = String(settings.lineNumbers);
    shell.dataset.wordWrap = String(settings.wordWrap);
    shell.dataset.highlighting = String(settings.syntaxHighlighting);
    shell.dataset.scheme = settings.colorScheme;
    shell.style.setProperty("--editor-font-size", `${settings.fontSize}px`);
    shell.style.setProperty("--editor-tab-size", String(settings.tabSize));
    textarea.wrap = settings.wordWrap ? "soft" : "off";
    scheduleRender();
  };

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

  applySettings(settings);
  window.requestAnimationFrame(renderNow);

  return {
    element,
    getSource: () => textarea.value,
    setSource(source: string): void {
      textarea.value = source;
      textarea.setSelectionRange(0, 0);
      updateIndicator();
      refreshRestore();
      scheduleRender();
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
    applySettings,
  };
}
