// Design editor pane: highlighted code editor, line-number gutter, examples
// menu, line/column indicator and the synthesize action.

import { EXAMPLES } from "../examples";
import { t } from "../i18n";
import type { EditorSettings } from "../settings";
import { el, svgEl } from "./dom";
import { tokenizeLine } from "./highlight";
import { VimEngine, type VimHost, type VimMode } from "./vim";

export interface EditorActions {
  /** Called whenever the draft changes (typing, Tab, example load, clear). */
  onSourceChange(source: string): void;
  onSynthesize(): void;
  onLoadExample(id: string): void;
  onClear(): void;
  /** The main-interface Vim checkbox changed. */
  onVimModeChange(enabled: boolean): void;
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
  markExampleSource(source: string, fileName?: string): void;
  /** Apply editor preferences immediately. */
  applySettings(settings: EditorSettings): void;
}

function fileIcon(kind: "import" | "export"): SVGSVGElement {
  return svgEl(
    "svg",
    {
      class: "icon",
      attrs: {
        viewBox: "0 0 24 24",
        width: 18,
        height: 18,
        "aria-hidden": "true",
        focusable: "false",
      },
    },
    kind === "import"
      ? [
          svgEl("path", { attrs: { d: "M12 3v12" } }),
          svgEl("path", { attrs: { d: "M7 10l5 5 5-5" } }),
          svgEl("path", { attrs: { d: "M4 20h16" } }),
        ]
      : [
          svgEl("path", { attrs: { d: "M12 15V3" } }),
          svgEl("path", { attrs: { d: "M7 8l5-5 5 5" } }),
          svgEl("path", { attrs: { d: "M4 20h16" } }),
        ],
  );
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
  const vimStatus = el("span", {
    class: "vim-status",
    attrs: { hidden: "", "aria-live": "polite" },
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

  // File actions: import a design from disk, export the current source, and a
  // compact Vim mode checkbox mirroring the corresponding setting.
  const fileInput = el("input", {
    class: "editor-file-input",
    attrs: { type: "file", hidden: "" },
  });
  const importButton = el(
    "button",
    {
      class: "icon-button editor-tool-button",
      attrs: {
        type: "button",
        "data-i18n-aria-label": "editor.import",
        "data-i18n-title": "editor.import",
      },
    },
    [fileIcon("import")],
  );
  const exportButton = el(
    "button",
    {
      class: "icon-button editor-tool-button",
      attrs: {
        type: "button",
        "data-i18n-aria-label": "editor.export",
        "data-i18n-title": "editor.export",
      },
    },
    [fileIcon("export")],
  );
  const fileActions = el("div", { class: "file-actions" }, [
    importButton,
    exportButton,
    fileInput,
  ]);
  let currentFileName: string | null = null;

  const vimCheckbox = el("input", {
    class: "vim-toggle-input",
    attrs: {
      type: "checkbox",
      "aria-label": t("settings.vimMode"),
      title: t("settings.vimMode"),
    },
  });
  vimCheckbox.checked = settings.vimMode;
  const vimToggle = el("label", {
    class: "vim-toggle",
    attrs: { title: t("settings.vimMode") },
  }, [vimCheckbox, el("span", { text: "Vim" })]);
  vimCheckbox.addEventListener("change", () => {
    actions.onVimModeChange(vimCheckbox.checked);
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

  const editorBody = el("div", { class: "editor-body" }, [shell]);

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
        fileActions,
        vimToggle,
        restoreButton,
        clearButton,
      ]),
    ]),
    editorBody,
    el("div", { class: "editor-footer" }, [
      el("div", { class: "editor-status" }, [lineColumn, vimStatus, shortcut]),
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
    refreshRestore();
    refreshExport();
    scheduleRender();
    actions.onSourceChange(value);
  };

  const refreshExport = (): void => {
    exportButton.disabled = textarea.value.length === 0;
  };

  const MAX_IMPORT_BYTES = 2 * 1024 * 1024;

  async function importFile(file: File): Promise<void> {
    if (file.size > MAX_IMPORT_BYTES) {
      window.alert(t("editor.importError"));
      return;
    }
    try {
      const text = (await file.text()).replace(/^\uFEFF/, "");
      loadedExampleSource = null;
      currentFileName = file.name.length > 0 ? file.name : null;
      textarea.value = text;
      textarea.setSelectionRange(0, 0);
      updateIndicator();
      refreshRestore();
      refreshExport();
      scheduleRender();
      actions.onSourceChange(text);
      textarea.focus();
    } catch {
      window.alert(t("editor.importError"));
    }
  }

  const normalizeExportName = (candidate: string): string => {
    let name = candidate.trim() || "design.swcirc";
    name = name.replace(/[\\/:*?"<>|]+/g, "_");
    if (name.length === 0) name = "design.swcirc";
    if (!/\.[A-Za-z0-9]+$/.test(name)) name += ".swcirc";
    return name;
  };

  const exportFileName = (): string => normalizeExportName(currentFileName ?? "design.swcirc");

  const toast = el("div", {
    class: "editor-toast",
    attrs: { role: "status", "aria-live": "polite", hidden: "" },
  });
  document.body.append(toast);
  let toastTimer = 0;
  const showToast = (message: string): void => {
    toast.textContent = message;
    toast.hidden = false;
    toast.classList.add("is-visible");
    window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => {
      toast.classList.remove("is-visible");
      toast.hidden = true;
    }, 4500);
  };

  const downloadText = (name: string, text: string): void => {
    const blob = new Blob([text], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = name;
    anchor.rel = "noopener";
    document.body.append(anchor);
    anchor.click();
    anchor.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  const basename = (path: string): string =>
    path.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || path;

  interface TauriInvokeWindow extends Window {
    __TAURI_INTERNALS__?: {
      invoke<T>(command: string, args?: Record<string, unknown>): Promise<T>;
    };
  }

  interface WritableFile {
    write(data: string): Promise<void>;
    close(): Promise<void>;
  }

  interface SaveFileHandle {
    createWritable(): Promise<WritableFile>;
  }

  interface SavePickerWindow extends Window {
    showSaveFilePicker?: (options: {
      suggestedName?: string;
      types?: Array<{ description?: string; accept: Record<string, string[]> }>;
    }) => Promise<SaveFileHandle>;
  }

  const exportSource = async (): Promise<void> => {
    const name = exportFileName();
    const contents = textarea.value;

    // Native desktop shell: the operating system presents a real save dialog
    // with a directory chooser and editable file name.
    const tauri = (window as TauriInvokeWindow).__TAURI_INTERNALS__;
    if (tauri && typeof tauri.invoke === "function") {
      try {
        const saved = await tauri.invoke<string | null>("save_text_file", {
          defaultName: name,
          contents,
        });
        if (saved !== null) {
          showToast(t("editor.exportSaved", { name: basename(saved) }));
        }
        return;
      } catch {
        // The command is desktop-only (or the write failed). Fall through to
        // the browser mechanisms so mobile and web builds still react.
      }
    }

    // Chromium browsers expose a native save dialog through this API.
    const picker = (window as SavePickerWindow).showSaveFilePicker;
    if (typeof picker === "function") {
      try {
        const handle = await picker.call(window, {
          suggestedName: name,
          types: [
            {
              description: "swcirc design",
              accept: { "text/plain": [".swcirc", ".txt"] },
            },
          ],
        });
        const writable = await handle.createWritable();
        await writable.write(contents);
        await writable.close();
        showToast(t("editor.exportSaved", { name }));
        return;
      } catch (error) {
        if (error instanceof DOMException && error.name === "AbortError") return;
        // Fall through to the download fallback.
      }
    }

    // Last resort: ask for a name and download through the browser. Browsers
    // without a save picker cannot choose a directory from a web page, but the
    // file name and the completed download are made explicit.
    let requested: string | null = name;
    try {
      requested = window.prompt(t("editor.exportName"), name);
    } catch {
      requested = name;
    }
    if (requested === null) return;
    const finalName = normalizeExportName(requested);
    downloadText(finalName, contents);
    showToast(t("editor.exportDownloaded", { name: finalName }));
  };

  importButton.addEventListener("click", () => fileInput.click());
  fileInput.addEventListener("change", () => {
    const file = fileInput.files?.[0];
    fileInput.value = "";
    if (file) void importFile(file);
  });
  exportButton.addEventListener("click", () => {
    void exportSource();
  });

  const handleDragOver = (event: DragEvent): void => {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    editorBody.classList.add("is-dragover");
  };
  const handleDragLeave = (): void => {
    editorBody.classList.remove("is-dragover");
  };
  const handleDrop = (event: DragEvent): void => {
    event.preventDefault();
    editorBody.classList.remove("is-dragover");
    const file = event.dataTransfer?.files?.[0];
    if (file) void importFile(file);
  };
  editorBody.addEventListener("dragover", handleDragOver);
  editorBody.addEventListener("dragleave", handleDragLeave);
  editorBody.addEventListener("drop", handleDrop);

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
    refreshExport();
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

  // ------------------------------------------------------------------- Vim

  let vim: VimEngine | null = null;
  let vimActive = false;

  const showVimStatus = (mode: VimMode | null): void => {
    if (mode === null) {
      vimStatus.hidden = true;
      delete shell.dataset.vimMode;
      return;
    }
    const labels: Record<VimMode, string> = {
      normal: "NORMAL",
      insert: "INSERT",
      visual: "VISUAL",
      "visual-line": "V-LINE",
    };
    vimStatus.hidden = false;
    vimStatus.textContent = `-- ${labels[mode]} --`;
    shell.dataset.vimMode = mode;
  };

  const vimHost: VimHost = {
    text: () => textarea.value,
    caret: () => textarea.selectionStart ?? 0,
    selection: () => ({
      start: textarea.selectionStart ?? 0,
      end: textarea.selectionEnd ?? textarea.selectionStart ?? 0,
    }),
    select: (start: number, end = start) => {
      textarea.focus();
      textarea.setSelectionRange(start, end);
      updateIndicator();
    },
    commit: (value: string, start: number, end = start) => {
      textarea.value = value;
      textarea.setSelectionRange(start, end);
      updateIndicator();
      refreshRestore();
      refreshExport();
      scheduleRender();
      actions.onSourceChange(value);
    },
    setMode: (mode: VimMode) => {
      showVimStatus(mode);
    },
  };

  const ensureVim = (): VimEngine => {
    vim ??= new VimEngine(vimHost);
    return vim;
  };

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
    if (vimActive && ensureVim().handleKeydown(event)) return;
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
    vimCheckbox.checked = settings.vimMode;
    if (settings.vimMode !== vimActive) {
      vimActive = settings.vimMode;
      if (vimActive) {
        ensureVim().enable();
      } else {
        vim?.disable();
        showVimStatus(null);
      }
    }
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
  refreshExport();
  window.requestAnimationFrame(renderNow);

  return {
    element,
    getSource: () => textarea.value,
    setSource(source: string): void {
      textarea.value = source;
      textarea.setSelectionRange(0, 0);
      updateIndicator();
      refreshRestore();
      refreshExport();
      scheduleRender();
    },
    focus(): void {
      textarea.focus();
    },
    updateIndicator,
    setBusy,
    setEnabled,
    markExampleSource(source: string, fileName?: string): void {
      loadedExampleSource = source;
      if (fileName) currentFileName = fileName;
      refreshRestore();
    },
    applySettings,
  };
}
