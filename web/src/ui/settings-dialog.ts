// Settings dialog: IDE-style categorised preferences that apply immediately and
// are persisted by the application.

import { t } from "../i18n";
import {
  DEFAULT_SETTINGS,
  SETTINGS_OPTIONS,
  type ColorScheme,
  type EditorSettings,
  type FontSize,
  type TabSize,
} from "../settings";
import { el, svgEl } from "./dom";
import type { ThemeChoice } from "../utils/theme";
import { translateDom } from "./translate";

export interface SettingsDialogOptions {
  getSettings(): EditorSettings;
  onChange(settings: EditorSettings): void;
  getThemeChoice(): ThemeChoice;
  onThemeChoice(choice: ThemeChoice): void;
  getVersion(): string;
}

export interface SettingsDialog {
  element: HTMLDialogElement;
  open(): void;
  refresh(): void;
}

interface Section {
  id: string;
  titleKey: string;
}

const SECTIONS: readonly Section[] = [
  { id: "editor", titleKey: "settings.section.editor" },
  { id: "highlighting", titleKey: "settings.section.highlighting" },
  { id: "behavior", titleKey: "settings.section.behavior" },
  { id: "appearance", titleKey: "settings.section.appearance" },
  { id: "about", titleKey: "about.title" },
];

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

function settingRow(labelKey: string, control: HTMLElement): HTMLElement {
  return el("label", { class: "setting-row" }, [
    el("span", { class: "setting-label", attrs: { "data-i18n": labelKey }, text: t(labelKey) }),
    control,
  ]);
}

function switchControl(): HTMLInputElement {
  return el("input", {
    class: "setting-switch",
    attrs: { type: "checkbox" },
  });
}

function selectControl(options: ReadonlyArray<{ value: string; label: string; key?: string }>): HTMLSelectElement {
  const select = el("select", { class: "control setting-select" });
  for (const option of options) {
    const node = el("option", { attrs: { value: option.value }, text: option.label });
    if (option.key) node.dataset.i18n = option.key;
    select.append(node);
  }
  return select;
}

export function createSettingsDialog(options: SettingsDialogOptions): SettingsDialog {
  const closeButton = el(
    "button",
    {
      class: "icon-button dialog-close",
      attrs: {
        type: "button",
        "data-i18n-aria-label": "actions.close",
        "data-i18n-title": "actions.close",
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

  const resetButton = el("button", {
    class: "button ghost",
    attrs: { type: "button", "data-i18n": "settings.reset" },
    text: t("settings.reset"),
  });

  // ------------------------------------------------------------- controls
  const lineNumbers = switchControl();
  const wordWrap = switchControl();
  const syntaxHighlighting = switchControl();
  const commentContinuation = switchControl();
  const autoIndent = switchControl();
  const autoClose = switchControl();
  const vimMode = switchControl();

  const tabSize = selectControl(
    SETTINGS_OPTIONS.tabSizes.map((size) => ({ value: String(size), label: `${size}` })),
  );
  const fontSize = selectControl(
    SETTINGS_OPTIONS.fontSizes.map((size) => ({ value: String(size), label: `${size} px` })),
  );
  const scheme = selectControl([
    { value: "auto", label: t("lang.auto"), key: "lang.auto" },
    { value: "solarized", label: "Solarized", key: "settings.scheme.solarized" },
    { value: "monokai", label: "Monokai", key: "settings.scheme.monokai" },
    { value: "contrast", label: t("settings.scheme.contrast"), key: "settings.scheme.contrast" },
  ]);
  const theme = selectControl([
    { value: "auto", label: t("lang.auto"), key: "lang.auto" },
    { value: "light", label: t("header.themeLight"), key: "header.themeLight" },
    { value: "dark", label: t("header.themeDark"), key: "header.themeDark" },
  ]);

  // -------------------------------------------------------------- sections
  const sectionEditor = el("section", { class: "settings-section", attrs: { "data-section": "editor" } }, [
    settingRow("settings.lineNumbers", lineNumbers),
    settingRow("settings.wordWrap", wordWrap),
    settingRow("settings.tabSize", tabSize),
    settingRow("settings.fontSize", fontSize),
  ]);
  const sectionHighlighting = el(
    "section",
    { class: "settings-section", attrs: { "data-section": "highlighting" } },
    [
      settingRow("settings.syntaxHighlighting", syntaxHighlighting),
      settingRow("settings.scheme", scheme),
    ],
  );
  const sectionBehavior = el(
    "section",
    { class: "settings-section", attrs: { "data-section": "behavior" } },
    [
      settingRow("settings.vimMode", vimMode),
      settingRow("settings.commentContinuation", commentContinuation),
      settingRow("settings.autoIndent", autoIndent),
      settingRow("settings.autoClose", autoClose),
    ],
  );
  const sectionAppearance = el(
    "section",
    { class: "settings-section", attrs: { "data-section": "appearance" } },
    [settingRow("header.theme", theme)],
  );
  const aboutVersion = el("p", { class: "about-version" });
  const sectionAbout = el(
    "section",
    { class: "settings-section", attrs: { "data-section": "about" } },
    [
      el("h3", { attrs: { "data-i18n": "about.title" }, text: t("about.title") }),
      el("p", {
        attrs: { "data-i18n": "about.description" },
        text: t("about.description"),
      }),
      el("p", { attrs: { "data-i18n": "about.license" }, text: t("about.license") }),
      aboutVersion,
    ],
  );
  const sections = [
    sectionEditor,
    sectionHighlighting,
    sectionBehavior,
    sectionAppearance,
    sectionAbout,
  ];

  const content = el("div", { class: "settings-content" }, sections);
  const note = el("p", {
    class: "settings-note",
    attrs: { "data-i18n": "settings.note" },
    text: t("settings.note"),
  });

  const nav = el("nav", {
    class: "settings-nav",
    attrs: {
      "aria-label": t("settings.title"),
      "data-i18n-aria-label": "settings.title",
    },
  });
  const navButtons = new Map<string, HTMLButtonElement>();
  for (const section of SECTIONS) {
    const button = el("button", {
      class: "help-nav-item",
      attrs: {
        type: "button",
        "data-section": section.id,
        "data-i18n": section.titleKey,
        "aria-current": "false",
      },
      text: t(section.titleKey),
    });
    button.addEventListener("click", () => showSection(section.id));
    navButtons.set(section.id, button);
    nav.append(button);
  }

  let currentSection = SECTIONS[0]?.id ?? "editor";

  const showSection = (id: string): void => {
    if (!SECTIONS.some((section) => section.id === id)) return;
    currentSection = id;
    for (const section of sections) {
      section.hidden = section.dataset.section !== id;
    }
    // The "saved on this device" footer belongs to the preference sections,
    // not to the About page.
    note.hidden = id === "about";
    for (const [buttonId, button] of navButtons) {
      button.setAttribute("aria-current", buttonId === id ? "page" : "false");
    }
  };

  // ------------------------------------------------------------- values
  const readControls = (): EditorSettings => ({
    lineNumbers: lineNumbers.checked,
    wordWrap: wordWrap.checked,
    syntaxHighlighting: syntaxHighlighting.checked,
    colorScheme: scheme.value as ColorScheme,
    commentContinuation: commentContinuation.checked,
    autoIndent: autoIndent.checked,
    autoCloseBrackets: autoClose.checked,
    vimMode: vimMode.checked,
    tabSize: Number(tabSize.value) as TabSize,
    fontSize: Number(fontSize.value) as FontSize,
  });

  const syncControls = (): void => {
    const settings = options.getSettings();
    lineNumbers.checked = settings.lineNumbers;
    wordWrap.checked = settings.wordWrap;
    syntaxHighlighting.checked = settings.syntaxHighlighting;
    commentContinuation.checked = settings.commentContinuation;
    autoIndent.checked = settings.autoIndent;
    autoClose.checked = settings.autoCloseBrackets;
    vimMode.checked = settings.vimMode;
    tabSize.value = String(settings.tabSize);
    fontSize.value = String(settings.fontSize);
    scheme.value = settings.colorScheme;
    theme.value = options.getThemeChoice();
  };

  const commitSettings = (): void => {
    options.onChange(readControls());
  };

  for (const control of [
    lineNumbers,
    wordWrap,
    syntaxHighlighting,
    commentContinuation,
    autoIndent,
    autoClose,
    vimMode,
  ]) {
    control.addEventListener("change", commitSettings);
  }
  for (const control of [tabSize, fontSize, scheme]) {
    control.addEventListener("change", commitSettings);
  }
  theme.addEventListener("change", () => {
    options.onThemeChoice(theme.value as ThemeChoice);
  });

  resetButton.addEventListener("click", () => {
    lineNumbers.checked = DEFAULT_SETTINGS.lineNumbers;
    wordWrap.checked = DEFAULT_SETTINGS.wordWrap;
    syntaxHighlighting.checked = DEFAULT_SETTINGS.syntaxHighlighting;
    commentContinuation.checked = DEFAULT_SETTINGS.commentContinuation;
    autoIndent.checked = DEFAULT_SETTINGS.autoIndent;
    autoClose.checked = DEFAULT_SETTINGS.autoCloseBrackets;
    vimMode.checked = DEFAULT_SETTINGS.vimMode;
    tabSize.value = String(DEFAULT_SETTINGS.tabSize);
    fontSize.value = String(DEFAULT_SETTINGS.fontSize);
    scheme.value = DEFAULT_SETTINGS.colorScheme;
    theme.value = "auto";
    options.onChange({ ...DEFAULT_SETTINGS });
    options.onThemeChoice("auto");
  });

  // --------------------------------------------------------------- dialog
  const dialog = el(
    "dialog",
    {
      class: "settings-dialog",
      attrs: { id: "settings-dialog", "aria-labelledby": "settings-title" },
    },
    [
      el("div", { class: "dialog-card settings-card" }, [
        el("header", { class: "dialog-head" }, [
          el("h2", {
            attrs: { id: "settings-title", "data-i18n": "settings.title" },
            text: t("settings.title"),
          }),
          closeButton,
        ]),
        el("div", { class: "settings-layout" }, [nav, el("div", { class: "settings-main" }, [content, note])]),
        el("footer", { class: "dialog-foot settings-foot" }, [
          resetButton,
          footerClose,
        ]),
      ]),
    ],
  );

  let previousFocus: HTMLElement | null = null;

  const refresh = (): void => {
    translateDom(dialog);
    syncControls();
    aboutVersion.textContent = t("about.version", { version: options.getVersion() });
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

  showSection(currentSection);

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
