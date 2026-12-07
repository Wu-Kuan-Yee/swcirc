// Application shell and controller.
//
// The UI is built once from DOM nodes; data-driven regions (the result view)
// are re-rendered when a synthesis completes or the language changes. All
// state lives in this module so views can be rebuilt without losing the
// editor's draft (which the textarea owns while the user types).

import { DEFAULT_EXAMPLE_ID, EXAMPLES, defaultExampleSource, migrateLegacySource } from "./examples";
import { setLanguageChoice, t } from "./i18n";
import type { AppState, MobileView, TabId } from "./state";
import { translateDocument, translateDom } from "./ui/translate";
import type { EditorView } from "./ui/editor";
import { createEditor } from "./ui/editor";
import type { FooterView } from "./ui/footer";
import { createFooter } from "./ui/footer";
import type { HeaderView } from "./ui/header";
import { createHeader } from "./ui/header";
import type { HelpDialog } from "./ui/help";
import { createHelpDialog } from "./ui/help";
import { createSettingsDialog } from "./ui/settings-dialog";
import type { ResultView } from "./ui/result";
import { createResultView } from "./ui/result";
import { announce } from "./ui/status";
import { clear, el } from "./ui/dom";
import { loadSource, saveSource } from "./utils/storage";
import {
  applyTheme,
  getExplicitTheme,
  onSystemThemeChange,
  setExplicitTheme,
  type ThemeChoice,
} from "./utils/theme";
import { loadSettings, saveSettings, type EditorSettings } from "./settings";
import type { SynthesisEngine } from "./wasm";
import { DEFAULT_OPTIONS, loadEngine } from "./wasm";
import type { SynthesisResult } from "./types";

const APP_VERSION = __APP_VERSION__;

const SAVE_DELAY_MS = 300;

interface ShellRefs {
  root: HTMLElement;
  header: HeaderView;
  editor: EditorView;
  resultView: ResultView;
  footer: FooterView;
  help: HelpDialog;
  settings: ReturnType<typeof createSettingsDialog>;
  main: HTMLElement;
  mobileButtons: { design: HTMLButtonElement; result: HTMLButtonElement };
}

interface EngineState {
  promise: Promise<SynthesisEngine | null>;
  engine: SynthesisEngine | null;
}

function isPhone(): boolean {
  return window.matchMedia("(max-width: 639px)").matches;
}

function createApplicationState(): AppState {
  return {
    source: "",
    result: null,
    activeTab: "schematic",
    mobileView: "design",
    zoom: 1,
    busy: false,
    engineError: false,
    version: APP_VERSION,
  };
}

export function startApp(): void {
  const state = createApplicationState();
  const editorSettings: EditorSettings = loadSettings();
  const engineState: EngineState = {
    promise: Promise.resolve(null),
    engine: null,
  };

  let refs: ShellRefs;
  let saveTimer = 0;

  // ------------------------------------------------------------------ engine

  async function createEngine(): Promise<SynthesisEngine | null> {
    if (import.meta.env.DEV) {
      const mock = new URLSearchParams(window.location.search).get("mock");
      if (mock !== null) {
        try {
          const { createMockEngine } = await import("./mock");
          return await createMockEngine(mock === "error" ? "error" : "result");
        } catch (error) {
          console.warn("swcirc: development mock engine could not be loaded", error);
          return null;
        }
      }
    }

    try {
      return await loadEngine();
    } catch (error) {
      console.warn("swcirc: synthesis engine unavailable", error);
      if (import.meta.env.DEV) {
        try {
          const { createMockEngine } = await import("./mock");
          console.info("swcirc: using the development fixture engine");
          return await createMockEngine("result");
        } catch (mockError) {
          console.warn("swcirc: development fixture fallback unavailable", mockError);
          return null;
        }
      }
      return null;
    }
  }

  function startEngine(): void {
    engineState.promise = createEngine();
    void engineState.promise.then((engine) => {
      engineState.engine = engine;
      if (!engine) {
        state.engineError = true;
        refs.editor.setEnabled(false);
        refs.resultView.render();
        return;
      }
      if (import.meta.env.DEV && engine.kind === "mock") {
        console.info("swcirc: development fixture engine active");
      }
    });
  }

  // ------------------------------------------------------------------- shell

  function createMobileSwitch(): HTMLElement {
    const design = el("button", {
      class: "segment",
      attrs: {
        type: "button",
        "data-i18n": "mobile.input",
        "aria-pressed": "true",
      },
      text: t("mobile.input"),
    });
    const result = el("button", {
      class: "segment",
      attrs: {
        type: "button",
        "data-i18n": "mobile.result",
        "aria-pressed": "false",
      },
      text: t("mobile.result"),
    });
    design.addEventListener("click", () => setMobileView("design"));
    result.addEventListener("click", () => setMobileView("result"));
    mobileButtons = { design, result };
    return el("div", { class: "mobile-switch" }, [design, result]);
  }

  let mobileButtons: { design: HTMLButtonElement; result: HTMLButtonElement };

  function createShell(root: HTMLElement): ShellRefs {
    clear(root);
    const skipLink = el("a", {
      class: "skip-link",
      attrs: { href: "#main-content", "data-i18n": "a11y.skip" },
      text: t("a11y.skip"),
    });

    const header = createHeader({
      onLanguageChoice: handleLanguageChoice,
      onThemeChoice: handleThemeChoice,
      onOpenSettings: () => refs.settings.open(),
      onOpenHelp: () => refs.help.open(),
    });

    const editor = createEditor(
      {
        onSourceChange: handleSourceChange,
        onSynthesize: () => {
          void synthesize();
        },
        onLoadExample: loadExample,
        onClear: clearEditor,
        onVimModeChange: handleVimModeChange,
      },
      editorSettings,
    );

    const resultView = createResultView({
      getState: () => state,
      setActiveTab: (tab: TabId) => {
        state.activeTab = tab;
      },
      setZoom: (zoom: number) => {
        state.zoom = zoom;
      },
    });

    const switchBar = el("div", { class: "mobile-switch-bar" }, [
      createMobileSwitch(),
    ]);

    const main = el(
      "main",
      {
        class: "app-main",
        attrs: {
          id: "main-content",
          tabindex: "-1",
          "data-i18n-aria-label": "a11y.mainRegion",
          "data-view": state.mobileView,
        },
      },
      [switchBar, editor.element, resultView.element],
    );

    const footer = createFooter(state.version);
    const help = createHelpDialog(() => state.version);
    const settings = createSettingsDialog({
      getSettings: () => editorSettings,
      onChange: applyEditorSettings,
      getThemeChoice: (): ThemeChoice => {
        const explicit = getExplicitTheme();
        return explicit ?? "auto";
      },
      onThemeChoice: handleThemeChoice,
      getVersion: () => state.version,
    });

    root.append(
      skipLink,
      header.element,
      main,
      footer.element,
      help.element,
      settings.element,
    );

    return {
      root,
      header,
      editor,
      resultView,
      footer,
      help,
      settings,
      main,
      mobileButtons,
    };
  }

  // -------------------------------------------------------------- controller

  function handleLanguageChoice(choice: string): void {
    setLanguageChoice(choice);
    translateDom(document);
    translateDocument();
    refs.header.sync();
    refs.help.refresh();
    refs.settings.refresh();
    refs.footer.setVersion(state.version);
    refs.editor.updateIndicator();
    refs.editor.setBusy(state.busy);
    refs.resultView.render();
    syncMobileButtons();
  }

  function handleThemeChoice(choice: ThemeChoice): void {
    setExplicitTheme(choice === "auto" ? null : choice);
    refs.header.sync();
    refs.settings.refresh();
  }

  function applyEditorSettings(next: EditorSettings): void {
    Object.assign(editorSettings, next);
    saveSettings(editorSettings);
    refs.editor.applySettings(editorSettings);
  }

  function handleVimModeChange(enabled: boolean): void {
    applyEditorSettings({ ...editorSettings, vimMode: enabled });
    refs.settings.refresh();
  }

  function handleSourceChange(source: string): void {
    state.source = source;
    scheduleSave();
  }

  function scheduleSave(): void {
    window.clearTimeout(saveTimer);
    saveTimer = window.setTimeout(() => {
      saveSource(state.source);
    }, SAVE_DELAY_MS);
  }

  function flushSave(): void {
    window.clearTimeout(saveTimer);
    saveSource(state.source);
  }

  function loadExample(id: string): void {
    const example = EXAMPLES.find((candidate) => candidate.id === id);
    if (!example) return;
    state.source = example.source;
    refs.editor.setSource(example.source);
    refs.editor.markExampleSource(example.source, `${example.id}.swcirc`);
    saveSource(state.source);
    refs.editor.focus();
  }

  function clearEditor(): void {
    state.source = "";
    refs.editor.setSource("");
    saveSource("");
  }

  function setMobileView(view: MobileView): void {
    state.mobileView = view;
    if (!refs) return;
    refs.main.dataset.view = view;
    syncMobileButtons();
  }

  function syncMobileButtons(): void {
    const view = state.mobileView;
    refs.mobileButtons.design.setAttribute(
      "aria-pressed",
      view === "design" ? "true" : "false",
    );
    refs.mobileButtons.result.setAttribute(
      "aria-pressed",
      view === "result" ? "true" : "false",
    );
  }

  function setBusy(busy: boolean): void {
    state.busy = busy;
    refs.editor.setBusy(busy);
    refs.resultView.setBusy(busy);
    refs.main.setAttribute("aria-busy", busy ? "true" : "false");
  }

  function resultAnnouncement(result: SynthesisResult): string {
    if (!result.ok) return t("error.title");
    const kind = result.design.kind === "sequential"
      ? t("result.kind.sequential")
      : t("result.kind.combinational");
    const parts = [kind, `${result.stats.transistors} ${t("result.stats.total")}`];
    if (result.stats.verification && result.stats.verification.status === "passed") {
      parts.push(t("result.stats.verified"));
    }
    return parts.join(" · ");
  }

  function internalErrorResult(message: string): SynthesisResult {
    return {
      ok: false,
      tool: "swcirc",
      version: state.version,
      error: { kind: "internal", message },
    };
  }

  async function synthesize(): Promise<void> {
    if (state.busy) return;
    const source = refs.editor.getSource();
    state.source = source;
    flushSave();

    setBusy(true);
    announce(t("a11y.loading"));

    // Let the busy state paint before the (synchronous) engine call blocks the
    // main thread.
    await new Promise<void>((resolve) => {
      window.requestAnimationFrame(() => resolve());
    });
    await new Promise<void>((resolve) => {
      window.setTimeout(resolve, 0);
    });

    let result: SynthesisResult;
    try {
      const engine = await engineState.promise;
      if (!engine) {
        setBusy(false);
        state.engineError = true;
        refs.editor.setEnabled(false);
        refs.resultView.render();
        announce(t("error.wasm"));
        return;
      }
      engineState.engine = engine;
      result = engine.run(source, DEFAULT_OPTIONS).result;
    } catch (error) {
      console.warn("swcirc: synthesis failed", error);
      result = internalErrorResult(t("error.unknown"));
    }

    state.result = result;
    if (typeof result.version === "string" && result.version.length > 0) {
      state.version = result.version;
      refs.footer.setVersion(state.version);
    }

    setBusy(false);
    refs.resultView.render();

    if (isPhone()) {
      setMobileView("result");
      refs.resultView.focusResult();
    }
    announce(resultAnnouncement(result));
  }

  function handleGlobalKeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented) return;
    if (!(event.ctrlKey || event.metaKey) || event.key !== "Enter") return;
    if (refs.help.element.open) return;
    event.preventDefault();
    void synthesize();
  }

  function wireGlobalEvents(): void {
    document.addEventListener("keydown", handleGlobalKeydown);
    window.addEventListener("beforeunload", flushSave);
    window.addEventListener("pagehide", flushSave);
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "hidden") flushSave();
    });
    onSystemThemeChange(() => refs.header.sync());
  }

  // -------------------------------------------------------------------- boot

  function boot(): void {
    applyTheme();
    const root = document.getElementById("app");
    if (!root) throw new Error("application root element is missing");
    refs = createShell(root);
    translateDom(document);
    translateDocument();
    refs.header.sync();
    refs.footer.setVersion(state.version);
    refs.resultView.render();

    const stored = loadSource();
    const migrated = stored === null ? null : migrateLegacySource(stored);
    state.source = migrated === null ? defaultExampleSource() : migrated.source;
    refs.editor.setSource(state.source);
    refs.editor.markExampleSource(defaultExampleSource(), `${DEFAULT_EXAMPLE_ID}.swcirc`);
    if (migrated !== null && migrated.changed) {
      // Keep the upgrade transparent: a draft saved with the old trigger names
      // is rewritten once instead of failing to parse.
      saveSource(state.source);
    }
    setMobileView(state.mobileView);
    syncMobileButtons();

    wireGlobalEvents();
    startEngine();
  }

  boot();
}
