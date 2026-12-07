// Entry point for the swcirc browser application.

import "./styles/base.css";
import "./styles/layout.css";
import "./styles/components.css";
import "./styles/tables.css";
import "./styles/schematic.css";
import "./styles/responsive.css";
import "./styles/editor.css";

import { startApp } from "./app";

try {
  startApp();
} catch (error) {
  console.error("swcirc: the user interface could not be started", error);
  const root = document.getElementById("app");
  if (root) {
    root.textContent =
      "swcirc could not be started. Please reload the page or use a browser with JavaScript and WebAssembly enabled.";
  }
}
