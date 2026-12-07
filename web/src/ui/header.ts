// Application header: brand, language selector, theme toggle and help button.

import { LANGUAGES, getLanguageChoice, t } from "../i18n";
import { getExplicitTheme, type ThemeChoice } from "../utils/theme";
import { el, svgEl } from "./dom";

export interface HeaderActions {
  onLanguageChoice(choice: string): void;
  onThemeChoice(choice: ThemeChoice): void;
  onOpenSettings(): void;
  onOpenHelp(): void;
}

export interface HeaderView {
  element: HTMLElement;
  /** Reflect the current language and theme in the controls. */
  sync(): void;
}

function brandLogo(): SVGSVGElement {
  return svgEl(
    "svg",
    {
      class: "brand-logo",
      attrs: {
        viewBox: "0 0 32 32",
        width: 32,
        height: 32,
        "aria-hidden": "true",
        focusable: "false",
      },
    },
    [
      svgEl("rect", {
        class: "brand-logo-bg",
        attrs: { width: 32, height: 32, rx: 8 },
      }),
      svgEl("path", {
        class: "brand-logo-rail",
        attrs: { d: "M5 7h22M5 25h22" },
      }),
      svgEl("path", {
        class: "brand-logo-ink",
        attrs: { d: "M6 16h4M10 11v10l9-5zM22.4 16H27" },
      }),
      svgEl("circle", {
        class: "brand-logo-ink",
        attrs: { cx: 20.7, cy: 16, r: 1.6 },
      }),
    ],
  );
}

function themeIcons(): SVGSVGElement[] {
  const monitor = svgEl(
    "svg",
    {
      class: "icon theme-icon theme-icon-auto",
      attrs: {
        viewBox: "0 0 24 24",
        width: 20,
        height: 20,
        "aria-hidden": "true",
        focusable: "false",
      },
    },
    [
      svgEl("rect", { attrs: { x: 3, y: 4, width: 18, height: 12, rx: 2 } }),
      svgEl("path", { attrs: { d: "M9 20h6M12 16v4" } }),
    ],
  );
  const sun = svgEl(
    "svg",
    {
      class: "icon theme-icon theme-icon-sun",
      attrs: {
        viewBox: "0 0 24 24",
        width: 20,
        height: 20,
        "aria-hidden": "true",
        focusable: "false",
      },
    },
    [
      svgEl("circle", { attrs: { cx: 12, cy: 12, r: 4 } }),
      svgEl("path", {
        attrs: {
          d: "M12 2v2m0 16v2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M2 12h2m16 0h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4",
        },
      }),
    ],
  );
  const moon = svgEl(
    "svg",
    {
      class: "icon theme-icon theme-icon-moon",
      attrs: {
        viewBox: "0 0 24 24",
        width: 20,
        height: 20,
        "aria-hidden": "true",
        focusable: "false",
      },
    },
    [
      svgEl("path", {
        attrs: { d: "M20 14.4A8.2 8.2 0 0 1 9.6 4a8.4 8.4 0 1 0 10.4 10.4z" },
      }),
    ],
  );
  return [monitor, sun, moon];
}

export function createHeader(actions: HeaderActions): HeaderView {
  const languageSelect = el("select", {
    class: "control language-select",
    attrs: {
      id: "language-select",
      "data-i18n-aria-label": "header.language",
      title: t("header.language"),
    },
  });

  const automatic = el("option", { attrs: { value: "auto" } });
  automatic.dataset.i18n = "lang.auto";
  automatic.textContent = t("lang.auto");
  languageSelect.append(automatic);

  for (const language of LANGUAGES) {
    const option = el("option", { attrs: { value: language.code } });
    // Native language names are never translated.
    option.textContent = language.native;
    languageSelect.append(option);
  }
  languageSelect.addEventListener("change", () => {
    actions.onLanguageChoice(languageSelect.value);
  });

  const [monitor, sun, moon] = themeIcons();
  const themeButton = el(
    "button",
    {
      class: "icon-button theme-button",
      attrs: {
        type: "button",
        "aria-haspopup": "menu",
        "aria-expanded": "false",
        "data-i18n-aria-label": "header.theme",
        "data-i18n-title": "header.theme",
        "data-theme-choice": "auto",
      },
    },
    [...(monitor ? [monitor] : []), ...(sun ? [sun] : []), ...(moon ? [moon] : [])],
  );

  const themeMenu = el("div", {
    class: "theme-menu",
    attrs: {
      role: "menu",
      "aria-label": t("header.theme"),
      "data-i18n-aria-label": "header.theme",
      hidden: "",
    },
  });
  const themeChoices: ReadonlyArray<readonly [ThemeChoice, string]> = [
    ["auto", "lang.auto"],
    ["light", "header.themeLight"],
    ["dark", "header.themeDark"],
  ];
  const themeMenuItems = new Map<ThemeChoice, HTMLButtonElement>();
  for (const [choice, labelKey] of themeChoices) {
    const item = el("button", {
      class: "theme-menu-item",
      attrs: { type: "button", role: "menuitemradio", "aria-checked": "false" },
      text: t(labelKey),
    });
    item.dataset.i18n = labelKey;
    item.addEventListener("click", () => {
      actions.onThemeChoice(choice);
      closeThemeMenu(true);
    });
    themeMenuItems.set(choice, item);
    themeMenu.append(item);
  }

  let themeMenuOpen = false;
  const closeThemeMenu = (focusButton: boolean): void => {
    if (!themeMenuOpen) return;
    themeMenuOpen = false;
    themeMenu.hidden = true;
    themeButton.setAttribute("aria-expanded", "false");
    document.removeEventListener("click", handleDocumentClick, true);
    document.removeEventListener("keydown", handleMenuKeydown);
    if (focusButton) themeButton.focus();
  };
  const handleDocumentClick = (event: MouseEvent): void => {
    if (!themeControl.contains(event.target as Node)) closeThemeMenu(false);
  };
  const handleMenuKeydown = (event: KeyboardEvent): void => {
    if (event.key === "Escape") {
      event.preventDefault();
      closeThemeMenu(true);
    }
  };
  const themeControl = el("div", { class: "theme-control" }, [themeButton, themeMenu]);
  themeButton.addEventListener("click", () => {
    if (themeMenuOpen) {
      closeThemeMenu(false);
      return;
    }
    themeMenuOpen = true;
    themeMenu.hidden = false;
    themeButton.setAttribute("aria-expanded", "true");
    const selected = themeMenu.querySelector<HTMLButtonElement>(
      '[aria-checked="true"]',
    );
    selected?.focus();
    document.addEventListener("click", handleDocumentClick, true);
    document.addEventListener("keydown", handleMenuKeydown);
  });

  const settingsButton = el(
    "button",
    {
      class: "icon-button settings-button",
      attrs: { type: "button", "data-i18n-aria-label": "header.settings" },
    },
    [
      svgEl(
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
        [
          svgEl("circle", { attrs: { cx: 12, cy: 12, r: 3 } }),
          svgEl("path", {
            attrs: {
              d: "M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1-2.8 2.8-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.6v.2h-4v-.2a1.7 1.7 0 0 0-1-1.6 1.7 1.7 0 0 0-1.9.3l-.1.1L4.2 17l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.6-1H2.8v-4h.2a1.7 1.7 0 0 0 1.6-1 1.7 1.7 0 0 0-.3-1.9L4.2 7 7 4.2l.1.1a1.7 1.7 0 0 0 1.9.3 1.7 1.7 0 0 0 1-1.6v-.2h4V3a1.7 1.7 0 0 0 1 1.6 1.7 1.7 0 0 0 1.9-.3l.1-.1L19.8 7l-.1.1a1.7 1.7 0 0 0-.3 1.9 1.7 1.7 0 0 0 1.6 1h.2v4H21a1.7 1.7 0 0 0-1.6 1z",
            },
          }),
        ],
      ),
    ],
  );
  settingsButton.addEventListener("click", actions.onOpenSettings);

  const helpButton = el(
    "button",
    {
      class: "icon-button help-button",
      attrs: { type: "button", "data-i18n-aria-label": "header.help" },
    },
    [
      svgEl(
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
        [
          svgEl("circle", { attrs: { cx: 12, cy: 12, r: 9 } }),
          svgEl("path", {
            attrs: { d: "M9.3 9.2a2.8 2.8 0 1 1 4 2.6c-.9.4-1.3 1-1.3 1.9" },
          }),
          svgEl("path", { attrs: { d: "M12 17.2v.1" } }),
        ],
      ),
    ],
  );
  helpButton.addEventListener("click", actions.onOpenHelp);

  const element = el("header", { class: "app-header" }, [
    el("div", { class: "app-header-inner" }, [
      el("div", { class: "brand" }, [
        brandLogo(),
        el("div", { class: "brand-text" }, [
          el("h1", {
            class: "brand-name",
            attrs: { "data-i18n": "app.title" },
            text: t("app.title"),
          }),
          el("p", {
            class: "brand-tagline",
            attrs: { "data-i18n": "app.tagline" },
            text: t("app.tagline"),
          }),
        ]),
      ]),
      el("div", { class: "header-controls" }, [
        el("label", { class: "language-control" }, [
          el("span", {
            class: "visually-hidden",
            attrs: { "data-i18n": "header.language" },
            text: t("header.language"),
          }),
          languageSelect,
        ]),
        themeControl,
        settingsButton,
        helpButton,
      ]),
    ]),
  ]);

  const sync = (): void => {
    const choice = getLanguageChoice();
    languageSelect.value =
      Array.from(languageSelect.options).some((option) => option.value === choice)
        ? choice
        : "auto";
    const themeChoice: ThemeChoice = getExplicitTheme() ?? "auto";
    themeButton.dataset.themeChoice = themeChoice;
    themeButton.title = `${t("header.theme")}: ${
      themeChoice === "auto"
        ? t("lang.auto")
        : themeChoice === "light"
          ? t("header.themeLight")
          : t("header.themeDark")
    }`;
    for (const [value, item] of themeMenuItems) {
      item.setAttribute("aria-checked", value === themeChoice ? "true" : "false");
    }
  };
  sync();

  return { element, sync };
}
