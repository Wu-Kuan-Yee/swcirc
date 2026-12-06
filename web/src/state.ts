// Application view state shared by the renderers.

import type { SynthesisResult } from "./types";

export type TabId = "schematic" | "connections" | "nets" | "netlist" | "spice";

export type MobileView = "design" | "result";

export const TABS: readonly { id: TabId; labelKey: string }[] = [
  { id: "schematic", labelKey: "result.tabs.schematic" },
  { id: "connections", labelKey: "result.tabs.connections" },
  { id: "nets", labelKey: "result.tabs.nets" },
  { id: "netlist", labelKey: "result.tabs.netlist" },
  { id: "spice", labelKey: "result.tabs.spice" },
];

/** Schematic zoom levels, in ascending order; 1 means fit to width. */
export const ZOOM_LEVELS = [0.5, 0.75, 1, 1.25, 1.5, 2] as const;

export const DEFAULT_ZOOM = 1;

export function nextZoom(zoom: number, direction: 1 | -1): number {
  const current = ZOOM_LEVELS.reduce((closest, level) =>
    Math.abs(level - zoom) < Math.abs(closest - zoom) ? level : closest,
  );
  const index = ZOOM_LEVELS.indexOf(current);
  const nextIndex = Math.min(
    ZOOM_LEVELS.length - 1,
    Math.max(0, index + direction),
  );
  return ZOOM_LEVELS[nextIndex] ?? DEFAULT_ZOOM;
}

export interface AppState {
  /** Current editor contents; the textarea is the source of truth while typing. */
  source: string;
  /** Last completed synthesis, or null before the first run. */
  result: SynthesisResult | null;
  activeTab: TabId;
  mobileView: MobileView;
  zoom: number;
  busy: boolean;
  /** True when the engine could not be loaded at all. */
  engineError: boolean;
  /** Version of the last result, falling back to the application version. */
  version: string;
}
