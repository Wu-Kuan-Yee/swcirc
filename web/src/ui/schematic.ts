// Transistor-level schematic rendering.
//
// Every primitive is drawn as vector graphics generated from the netlist data:
// complementary CMOS gates from their series-parallel pull-up / pull-down
// networks, transmission gates from their two pass transistors, and sequential
// storage elements as a block diagram plus small sub-schematics for their
// child primitives. No drawing library is used.

import { t } from "../i18n";
import { nextZoom, type AppState, ZOOM_LEVELS } from "../state";
import type {
  CmosPrimitive,
  FlipFlopPrimitive,
  LatchPrimitive,
  Net,
  OkResult,
  Primitive,
  SpNode,
  Transistor,
  TransmissionGatePrimitive,
} from "../types";
import { el, svgEl } from "./dom";

interface CellMetrics {
  width: number;
  height: number;
}

const FULL_CELL: CellMetrics = { width: 108, height: 60 };
const COMPACT_CELL: CellMetrics = { width: 92, height: 52 };
const PARALLEL_GAP = 22;
const BUS_GAP = 11;
const LABEL_FONT_WIDTH = 5.7;

interface SchematicContext {
  netById: ReadonlyMap<number, Net>;
  transistorById: ReadonlyMap<number, Transistor>;
  primitiveById: ReadonlyMap<string, Primitive>;
  vdd: number;
  gnd: number;
  netName(id: number): string;
}

interface Box {
  width: number;
  height: number;
}

interface NetBoundary {
  top: ReadonlySet<number>;
  bottom: ReadonlySet<number>;
}

function line(
  parent: Node,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  className: string,
): void {
  parent.appendChild(
    svgEl("line", { class: className, attrs: { x1, y1, x2, y2 } }),
  );
}

function rect(
  parent: Node,
  x: number,
  y: number,
  width: number,
  height: number,
  radius: number,
  className: string,
): void {
  parent.appendChild(
    svgEl("rect", {
      class: className,
      attrs: { x, y, width, height, rx: radius },
    }),
  );
}

function circle(
  parent: Node,
  cx: number,
  cy: number,
  radius: number,
  className: string,
): void {
  parent.appendChild(
    svgEl("circle", { class: className, attrs: { cx, cy, r: radius } }),
  );
}

function text(
  parent: Node,
  x: number,
  y: number,
  content: string,
  className: string,
  anchor: "start" | "middle" | "end" = "start",
): SVGTextElement {
  const element = svgEl("text", {
    class: className,
    attrs: { x, y, "text-anchor": anchor },
    text: content,
  });
  parent.appendChild(element);
  return element;
}

function formatNetList(ids: readonly number[], context: SchematicContext): string {
  return ids.map((id) => context.netName(id)).join(", ");
}

function measureNode(node: SpNode, cell: CellMetrics): Box {
  if ("t" in node) return { width: cell.width, height: cell.height };
  if ("series" in node) {
    let width = 0;
    let height = 0;
    for (const child of node.series) {
      const box = measureNode(child, cell);
      width = Math.max(width, box.width);
      height += box.height;
    }
    return { width, height };
  }
  let width = 0;
  let height = 0;
  const count = node.parallel.length;
  node.parallel.forEach((child, index) => {
    const box = measureNode(child, cell);
    width += box.width;
    if (index < count - 1) width += PARALLEL_GAP;
    height = Math.max(height, box.height);
  });
  return { width, height: height + 2 * BUS_GAP };
}

function countTransistors(node: SpNode): number {
  if ("t" in node) return 1;
  const children = "series" in node ? node.series : node.parallel;
  return children.reduce((total, child) => total + countTransistors(child), 0);
}

function boundary(node: SpNode, context: SchematicContext): NetBoundary {
  if ("t" in node) {
    const transistor = context.transistorById.get(node.t);
    if (!transistor) {
      return { top: new Set<number>(), bottom: new Set<number>() };
    }
    return {
      top: new Set([transistor.source]),
      bottom: new Set([transistor.drain]),
    };
  }
  if ("series" in node) {
    const children = node.series;
    const first = children[0];
    const last = children[children.length - 1];
    if (!first || !last) return { top: new Set(), bottom: new Set() };
    return {
      top: boundary(first, context).top,
      bottom: boundary(last, context).bottom,
    };
  }
  const [first, ...rest] = node.parallel;
  if (!first) return { top: new Set(), bottom: new Set() };
  const initial = boundary(first, context);
  let top = initial.top;
  let bottom = initial.bottom;
  for (const child of rest) {
    const childBoundary = boundary(child, context);
    top = intersect(top, childBoundary.top);
    bottom = intersect(bottom, childBoundary.bottom);
  }
  return { top, bottom };
}

function intersect(a: ReadonlySet<number>, b: ReadonlySet<number>): Set<number> {
  const result = new Set<number>();
  for (const value of a) if (b.has(value)) result.add(value);
  return result;
}

function singleNetName(nets: ReadonlySet<number>, context: SchematicContext): string | null {
  if (nets.size !== 1) return null;
  const [id] = [...nets];
  return id === undefined ? null : context.netName(id);
}

function drawTransistor(
  parent: Node,
  x: number,
  y: number,
  transistor: Transistor,
  cell: CellMetrics,
  context: SchematicContext,
): void {
  const channelX = x + cell.width - 30;
  const top = y + 6;
  const bottom = y + cell.height - 6;
  const middle = y + cell.height / 2;
  const gateBarX = channelX - 9;
  const deviceClass = transistor.type === "pmos" ? "sch-channel-pmos" : "sch-channel-nmos";

  line(parent, channelX, y, channelX, top, "sch-wire");
  line(parent, channelX, bottom, channelX, y + cell.height, "sch-wire");

  // The channel is slightly heavier than the leads so the device reads as a
  // transistor symbol at small sizes.
  parent.appendChild(
    svgEl("line", {
      class:
        transistor.weak === true
          ? `sch-channel ${deviceClass} sch-channel-weak`
          : `sch-channel ${deviceClass}`,
      attrs: {
        x1: channelX,
        y1: top,
        x2: channelX,
        y2: bottom,
      },
    }),
  );

  parent.appendChild(
    svgEl("line", {
      class: "sch-gate-bar",
      attrs: {
        x1: gateBarX,
        y1: top + 3,
        x2: gateBarX,
        y2: bottom - 3,
      },
    }),
  );

  if (transistor.type === "pmos") {
    circle(parent, gateBarX - 4.5, middle, 4.5, "sch-bubble sch-bubble-pmos");
    line(parent, x + 16, middle, gateBarX - 9.5, middle, "sch-wire");
  } else {
    line(parent, x + 16, middle, gateBarX, middle, "sch-wire");
  }

  text(parent, x + 16, middle - 7, context.netName(transistor.gate), "sch-text sch-text-gate");
  const name = text(
    parent,
    x + 16,
    middle + 15,
    transistor.name,
    transistor.weak === true ? "sch-text sch-text-name is-weak" : "sch-text sch-text-name",
  );
  if (transistor.weak === true) {
    name.setAttribute("aria-label", `${transistor.name} (${t("table.weak")})`);
    const badge = svgEl("g", {
      class: "sch-weak-flag",
      attrs: { "aria-hidden": "true" },
    });
    circle(badge, channelX + 10, top + 3, 5.5, "sch-weak-dot");
    text(badge, channelX + 10, top + 6, "W", "sch-weak-letter", "middle");
    parent.appendChild(badge);
  }
}

function drawNetwork(
  parent: Node,
  node: SpNode,
  x: number,
  y: number,
  cell: CellMetrics,
  context: SchematicContext,
): void {
  if ("t" in node) {
    const transistor = context.transistorById.get(node.t);
    if (transistor) drawTransistor(parent, x, y, transistor, cell, context);
    return;
  }

  if ("series" in node) {
    const box = measureNode(node, cell);
    let offset = 0;
    let previous: SpNode | null = null;
    for (const child of node.series) {
      const childBox = measureNode(child, cell);
      const childX = x + (box.width - childBox.width) / 2;
      drawNetwork(parent, child, childX, y + offset, cell, context);
      if (previous) {
        const join = intersect(
          boundary(previous, context).bottom,
          boundary(child, context).top,
        );
        const name = singleNetName(join, context);
        if (name !== null) {
          text(
            parent,
            x + box.width / 2 + 8,
            y + offset + 4,
            name,
            "sch-text sch-text-node",
          );
        }
      }
      previous = child;
      offset += childBox.height;
    }
    return;
  }

  const box = measureNode(node, cell);
  const busTop = y + BUS_GAP;
  const busBottom = y + box.height - BUS_GAP;
  const centerX = x + box.width / 2;
  const centers: number[] = [];
  let cursor = x;
  let tallest = 0;

  node.parallel.forEach((child, index) => {
    const childBox = measureNode(child, cell);
    drawNetwork(parent, child, cursor, busTop, cell, context);
    centers.push(cursor + childBox.width / 2);
    tallest = Math.max(tallest, childBox.height);
    cursor += childBox.width;
    if (index < node.parallel.length - 1) cursor += PARALLEL_GAP;
  });

  const firstCenter = centers[0] ?? centerX;
  const lastCenter = centers[centers.length - 1] ?? centerX;
  const busStart = Math.min(firstCenter, centerX);
  const busEnd = Math.max(lastCenter, centerX);
  line(parent, busStart, busTop, busEnd, busTop, "sch-wire");
  line(parent, busStart, busBottom, busEnd, busBottom, "sch-wire");
  line(parent, centerX, y, centerX, busTop, "sch-wire");
  line(parent, centerX, busBottom, centerX, y + box.height, "sch-wire");

  // Branches that are shorter than the tallest branch need a drop wire to the
  // bottom bus.
  let branchCursor = x;
  for (const child of node.parallel) {
    const childBox = measureNode(child, cell);
    const childCenter = branchCursor + childBox.width / 2;
    const childBottom = busTop + childBox.height;
    if (childBottom < busBottom && childBottom < busTop + tallest) {
      line(parent, childCenter, childBottom, childCenter, busBottom, "sch-wire");
    }
    branchCursor += childBox.width + PARALLEL_GAP;
  }
}

function labelWidthFor(ids: readonly number[], context: SchematicContext): number {
  let longest = 0;
  for (const id of ids) {
    longest = Math.max(longest, context.netName(id).length);
  }
  return Math.min(140, longest * LABEL_FONT_WIDTH);
}

function cmosAriaLabel(primitive: CmosPrimitive, context: SchematicContext): string {
  const inputs = formatNetList(primitive.inputs, context);
  const output = context.netName(primitive.output);
  return `${primitive.id}: ${t("schematic.gateInputs")} ${inputs}; ${t("schematic.output")} ${output}`;
}

function renderCmosSvg(
  primitive: CmosPrimitive,
  context: SchematicContext,
): SVGSVGElement {
  const inverter =
    countTransistors(primitive.pun) === 1 && countTransistors(primitive.pdn) === 1;
  const cell = inverter ? COMPACT_CELL : FULL_CELL;
  const punBox = measureNode(primitive.pun, cell);
  const pdnBox = measureNode(primitive.pdn, cell);
  const contentWidth = Math.max(punBox.width, pdnBox.width);
  const netIds = [primitive.output, ...primitive.inputs];
  const padding = labelWidthFor(netIds, context) + 26;
  const width = contentWidth + padding * 2;

  const railY = 18;
  const punTop = railY + 12;
  const punBottom = punTop + punBox.height;
  const outputY = punBottom + 18;
  const pdnTop = outputY + 12;
  const pdnBottom = pdnTop + pdnBox.height;
  const gndRailY = pdnBottom + 20;
  const height = gndRailY + 22;
  const centerX = width / 2;

  const svg = svgEl("svg", {
    class: "sch-svg",
    attrs: {
      viewBox: `0 0 ${width} ${height}`,
      preserveAspectRatio: "xMidYMid meet",
      role: "img",
      "aria-label": cmosAriaLabel(primitive, context),
    },
  });
  svg.appendChild(svgEl("title", { text: cmosAriaLabel(primitive, context) }));
  const group = svgEl("g");
  svg.appendChild(group);

  // Supply rails.
  line(group, 12, railY, width - 12, railY, "sch-rail sch-rail-vdd");
  line(group, 12, gndRailY, width - 12, gndRailY, "sch-rail sch-rail-gnd");
  text(group, 14, railY - 7, context.netName(context.vdd), "sch-text sch-text-rail");

  // Pull-up network between VDD and the output node.
  line(group, centerX, railY, centerX, punTop, "sch-wire");
  drawNetwork(group, primitive.pun, (width - punBox.width) / 2, punTop, cell, context);
  line(group, centerX, punBottom, centerX, outputY, "sch-wire");

  // Output node.
  circle(group, centerX, outputY, 3, "sch-node-dot");
  text(
    group,
    centerX + 11,
    outputY + 4,
    context.netName(primitive.output),
    "sch-text sch-text-node",
  );

  // Pull-down network between the output node and GND.
  line(group, centerX, outputY, centerX, pdnTop, "sch-wire");
  drawNetwork(group, primitive.pdn, (width - pdnBox.width) / 2, pdnTop, cell, context);
  line(group, centerX, pdnBottom, centerX, gndRailY, "sch-wire");
  text(
    group,
    14,
    gndRailY + 16,
    context.netName(context.gnd),
    "sch-text sch-text-rail",
  );

  return svg;
}

function drawPassTransistor(
  parent: Node,
  y: number,
  leftX: number,
  rightX: number,
  type: "pmos" | "nmos",
  name: string,
): void {
  const channelStart = leftX + 18;
  const channelEnd = rightX - 18;
  const deviceClass = type === "pmos" ? "sch-channel-pmos" : "sch-channel-nmos";
  const barY = type === "pmos" ? y - 12 : y + 12;

  // Source and drain leads.
  line(parent, leftX, y, channelStart, y, "sch-wire");
  line(parent, channelEnd, y, rightX, y, "sch-wire");
  line(parent, channelStart, y, channelEnd, y, `sch-channel ${deviceClass}`);
  line(parent, channelStart + 16, barY, channelEnd - 16, barY, "sch-gate-bar");

  // Device name inside the parallel connection loop.
  text(
    parent,
    leftX + 26,
    type === "pmos" ? y + 16 : y - 6,
    name,
    "sch-text sch-text-name",
  );

  // Junction dots where the pass transistor meets the shared nodes.
  circle(parent, leftX, y, 2.6, "sch-node-dot");
  circle(parent, rightX, y, 2.6, "sch-node-dot");
}

function complementLabel(
  enableNet: number,
  context: SchematicContext,
): { name: string; inverted: boolean } {
  for (const net of context.netById.values()) {
    if (net.role === "clock_bar") {
      return { name: net.name, inverted: false };
    }
  }
  const net = context.netById.get(enableNet);
  return { name: net?.name ?? `#${enableNet}`, inverted: true };
}

function controlLabel(
  parent: Node,
  x: number,
  y: number,
  name: string,
  inverted: boolean,
): void {
  text(parent, x, y, name, "sch-text sch-text-gate", "middle");
  if (!inverted) return;
  const textWidth = Math.max(12, name.length * 5.8);
  line(
    parent,
    x - textWidth / 2,
    y - 10,
    x + textWidth / 2,
    y - 10,
    "sch-overline",
  );
}

function renderTransmissionGateSvg(
  primitive: TransmissionGatePrimitive,
  context: SchematicContext,
): SVGSVGElement {
  const width = 340;
  const height = 224;
  const leftX = 84;
  const rightX = width - 84;
  const signalY = 112;
  const pmosY = 70;
  const nmosY = 152;
  const ariaLabel = `${primitive.id}: ${t("schematic.transmissionGate")}`;

  const svg = svgEl("svg", {
    class: "sch-svg",
    attrs: {
      viewBox: `0 0 ${width} ${height}`,
      preserveAspectRatio: "xMidYMid meet",
      role: "img",
      "aria-label": ariaLabel,
    },
  });
  svg.appendChild(svgEl("title", { text: ariaLabel }));
  const group = svgEl("g");
  svg.appendChild(group);

  // Left and right pass nodes.
  line(group, 16, signalY, leftX, signalY, "sch-wire");
  line(group, rightX, signalY, width - 16, signalY, "sch-wire");
  line(group, leftX, pmosY, leftX, nmosY, "sch-wire");
  line(group, rightX, pmosY, rightX, nmosY, "sch-wire");
  circle(group, leftX, signalY, 3, "sch-node-dot");
  circle(group, rightX, signalY, 3, "sch-node-dot");
  text(group, 14, signalY - 9, context.netName(primitive.a), "sch-text sch-text-node");
  text(
    group,
    width - 14,
    signalY - 9,
    context.netName(primitive.b),
    "sch-text sch-text-node",
    "end",
  );

  const pmosName = context.transistorById.get(primitive.pmos)?.name ?? "?";
  const nmosName = context.transistorById.get(primitive.nmos)?.name ?? "?";
  drawPassTransistor(group, pmosY, leftX, rightX, "pmos", pmosName);
  drawPassTransistor(group, nmosY, leftX, rightX, "nmos", nmosName);

  // Control terminals. The PMOS gate is active low, so it receives the inverted
  // enable whenever the netlist exposes the clock inverter output.
  const enableName = context.netName(primitive.enable);
  const complement = complementLabel(primitive.enable, context);
  const nmosGate = primitive.sense === "high" ? enableName : complement.name;
  const pmosGate = primitive.sense === "high" ? complement.name : enableName;
  const pmosInverted = primitive.sense === "high" ? complement.inverted : false;
  const nmosInverted = primitive.sense === "high" ? false : complement.inverted;

  // PMOS gate lead (with the MOSFET bubble).
  line(group, width / 2, 30, width / 2, 42, "sch-wire");
  circle(group, width / 2, 47, 5, "sch-bubble sch-bubble-pmos");
  line(group, width / 2, 52, width / 2, 58, "sch-wire");
  controlLabel(group, width / 2, 22, pmosGate, pmosInverted);

  // NMOS gate lead.
  line(group, width / 2, 164, width / 2, 182, "sch-wire");
  controlLabel(group, width / 2, height - 6, nmosGate, nmosInverted);

  return svg;
}

function activeLow(primitive: LatchPrimitive | FlipFlopPrimitive): boolean {
  if (primitive.kind === "latch") return primitive.phase === "low";
  return primitive.edge === "falling";
}

function storageTypeLabel(primitive: LatchPrimitive | FlipFlopPrimitive): string {
  return primitive.kind === "latch"
    ? t("schematic.latch")
    : t("schematic.dff");
}

function storagePhaseLabel(primitive: LatchPrimitive | FlipFlopPrimitive): string {
  if (primitive.kind === "latch") {
    return primitive.phase === "high" ? t("schematic.high") : t("schematic.low");
  }
  return primitive.edge === "rising" ? t("schematic.rising") : t("schematic.falling");
}

function renderStorageSvg(
  primitive: LatchPrimitive | FlipFlopPrimitive,
  context: SchematicContext,
): SVGSVGElement {
  const width = 320;
  const height = 196;
  const blockX = 98;
  const blockY = 44;
  const blockWidth = 124;
  const blockHeight = 92;
  const dNet = primitive.d;
  const qNet = primitive.q;
  const clockNet = primitive.kind === "latch" ? primitive.enable : primitive.clock;
  const ariaLabel = `${primitive.id}: ${storageTypeLabel(primitive)}`;

  const svg = svgEl("svg", {
    class: "sch-svg",
    attrs: {
      viewBox: `0 0 ${width} ${height}`,
      preserveAspectRatio: "xMidYMid meet",
      role: "img",
      "aria-label": ariaLabel,
    },
  });
  svg.appendChild(svgEl("title", { text: ariaLabel }));
  const group = svgEl("g");
  svg.appendChild(group);

  rect(group, blockX, blockY, blockWidth, blockHeight, 12, "sch-block");
  text(
    group,
    width / 2,
    blockY + 26,
    storageTypeLabel(primitive),
    "sch-text sch-text-block-title",
    "middle",
  );
  text(
    group,
    width / 2,
    blockY + 48,
    context.netName(qNet),
    "sch-text sch-text-block-state",
    "middle",
  );
  text(
    group,
    width / 2,
    blockY + 68,
    storagePhaseLabel(primitive),
    "sch-text sch-text-block-phase",
    "middle",
  );

  // Data input.
  line(group, 42, blockY + 26, blockX, blockY + 26, "sch-wire");
  text(group, blockX - 8, blockY + 30, "D", "sch-text sch-text-pin", "end");
  text(
    group,
    34,
    blockY + 30,
    context.netName(dNet),
    "sch-text sch-text-node",
    "end",
  );

  // State output.
  const qY = blockY + 66;
  line(group, blockX + blockWidth, qY, width - 46, qY, "sch-wire");
  text(group, blockX + blockWidth + 8, qY + 4, "Q", "sch-text sch-text-pin");
  text(
    group,
    width - 38,
    qY + 4,
    context.netName(qNet),
    "sch-text sch-text-node",
  );

  // Clock / enable pin.
  const clockX = width / 2;
  const clockStart = blockY + blockHeight;
  line(group, clockX, clockStart, clockX, clockStart + 34, "sch-wire");
  text(
    group,
    clockX,
    clockStart + 50,
    context.netName(clockNet),
    "sch-text sch-text-gate",
    "middle",
  );
  text(
    group,
    clockX + 8,
    clockStart + 18,
    "CLK",
    "sch-text sch-text-pin",
  );
  if (activeLow(primitive)) {
    circle(group, clockX, clockStart + 5, 4.5, "sch-bubble");
  }

  return svg;
}

function cardMeta(label: string): HTMLElement {
  return el("p", { class: "sch-card-meta", text: label });
}

function badge(label: string, tone: "neutral" | "weak" | "accent"): HTMLElement {
  return el("span", {
    class: `badge badge-${tone}`,
    text: label,
  });
}

interface CardOptions {
  id: string;
  title: string;
  meta: string;
  badges: HTMLElement[];
  figure: Node;
}

function createCard(options: CardOptions): HTMLElement {
  return el("article", { class: "sch-card", attrs: { "data-primitive": options.id } }, [
    el("header", { class: "sch-card-head" }, [
      el("div", { class: "sch-card-heading" }, [
        el("h3", { class: "sch-card-title" }, [
          el("span", { class: "sch-prim-id", text: options.id }),
          el("span", { class: "sch-prim-label", text: options.title }),
        ]),
        cardMeta(options.meta),
      ]),
      el("div", { class: "sch-badges" }, options.badges),
    ]),
    el("div", { class: "sch-figure" }, [options.figure]),
  ]);
}

function childLabel(primitive: Primitive): string {
  if (primitive.kind === "cmos") return t("schematic.inverter");
  if (primitive.kind === "tg") return t("schematic.transmissionGate");
  if (primitive.kind === "latch") return t("schematic.latch");
  return t("schematic.dff");
}

function renderChildSubschematics(
  children: readonly string[],
  primitive: LatchPrimitive | FlipFlopPrimitive,
  context: SchematicContext,
): HTMLElement | null {
  const items: HTMLElement[] = [];
  for (const id of children) {
    const child = context.primitiveById.get(id);
    if (!child || child.kind === "latch" || child.kind === "dff") continue;
    const caption = el("h4", { class: "sch-child-title" }, [
      el("span", { class: "sch-prim-id", text: child.id }),
      el("span", { class: "sch-child-kind", text: childLabel(child) }),
    ]);
    const figure = el("div", { class: "sch-child-figure" });
    if (child.kind === "tg") {
      figure.append(renderTransmissionGateSvg(child, context));
    } else {
      figure.append(renderCmosSvg(child, context));
    }
    items.push(el("div", { class: "sch-child" }, [caption, figure]));
  }
  if (items.length === 0) return null;
  return el("div", {
    class: "sch-children",
    attrs: {
      role: "group",
      "aria-label": `${primitive.id} ${storageTypeLabel(primitive)}`,
    },
  }, items);
}

function createUnknownPrimitiveCard(primitive: Primitive): HTMLElement {
  // The JSON result format is extensible; newer engines may return primitive
  // kinds this UI does not draw yet. Show the identifier instead of failing.
  const unknown = primitive as unknown as { id?: string; kind?: string };
  return createCard({
    id: unknown.id ?? "?",
    title: unknown.kind ?? t("common.none"),
    meta: t("common.none"),
    badges: [],
    figure: el("p", { class: "schematic-empty", text: t("common.none") }),
  });
}

function createPrimitiveCard(
  primitive: Primitive,
  context: SchematicContext,
): HTMLElement {
  if (primitive.kind === "cmos") {
    const inverter =
      countTransistors(primitive.pun) === 1 && countTransistors(primitive.pdn) === 1;
    const badges: HTMLElement[] = [];
    if (inverter) badges.push(badge(t("schematic.inverter"), "accent"));
    if (primitive.strength === "weak") badges.push(badge(t("table.weak"), "weak"));
    const hasWeakTransistor = [primitive.pun, primitive.pdn].some((network) => {
      const ids: number[] = [];
      const collect = (node: SpNode): void => {
        if ("t" in node) ids.push(node.t);
        else if ("series" in node) node.series.forEach(collect);
        else node.parallel.forEach(collect);
      };
      collect(network);
      return ids.some((id) => context.transistorById.get(id)?.weak === true);
    });
    if (hasWeakTransistor && primitive.strength !== "weak") {
      badges.push(badge(t("table.weak"), "weak"));
    }
    const meta = `${t("schematic.gateInputs")}: ${formatNetList(
      primitive.inputs,
      context,
    )} · ${t("schematic.output")}: ${context.netName(primitive.output)}`;
    return createCard({
      id: primitive.id,
      title: context.netName(primitive.output),
      meta,
      badges,
      figure: renderCmosSvg(primitive, context),
    });
  }

  if (primitive.kind === "tg") {
    const badges: HTMLElement[] = [
      badge(t("schematic.transmissionGate"), "accent"),
    ];
    if (primitive.strength === "weak") badges.push(badge(t("table.weak"), "weak"));
    const sense =
      primitive.sense === "high" ? t("schematic.high") : t("schematic.low");
    const meta = `${t("schematic.clock")}: ${context.netName(
      primitive.enable,
    )} · ${sense}`;
    return createCard({
      id: primitive.id,
      title: `${context.netName(primitive.a)} ↔ ${context.netName(primitive.b)}`,
      meta,
      badges,
      figure: renderTransmissionGateSvg(primitive, context),
    });
  }

  if (primitive.kind !== "latch" && primitive.kind !== "dff") {
    return createUnknownPrimitiveCard(primitive);
  }

  const badges: HTMLElement[] = [badge(storageTypeLabel(primitive), "accent")];
  if (primitive.strength === "weak") badges.push(badge(t("table.weak"), "weak"));
  const meta = storagePhaseLabel(primitive);
  const figure = el("div", { class: "sch-storage-figure" }, [
    renderStorageSvg(primitive, context),
  ]);
  const children = renderChildSubschematics(primitive.children, primitive, context);
  if (children) figure.append(children);
  return createCard({
    id: primitive.id,
    title: context.netName(primitive.q),
    meta,
    badges,
    figure,
  });
}

function legendSymbol(kind: "vdd" | "gnd" | "pmos" | "nmos" | "weak"): SVGSVGElement {
  const svg = svgEl("svg", {
    class: `sch-legend-symbol is-${kind}`,
    attrs: {
      viewBox: "0 0 30 20",
      width: 30,
      height: 20,
      "aria-hidden": "true",
      focusable: "false",
    },
  });
  if (kind === "vdd" || kind === "gnd") {
    line(svg, 4, 10, 26, 10, kind === "vdd" ? "sch-rail sch-rail-vdd" : "sch-rail sch-rail-gnd");
    return svg;
  }
  if (kind === "weak") {
    line(svg, 7, 3, 7, 17, "sch-channel sch-channel-weak");
    line(svg, 3, 10, 7, 10, "sch-wire");
    circle(svg, 22, 10, 5.5, "sch-weak-dot");
    text(svg, 22, 13, "W", "sch-weak-letter", "middle");
    return svg;
  }
  line(svg, 20, 2, 20, 18, "sch-channel");
  line(svg, 17, 5, 17, 15, "sch-gate-bar");
  line(svg, 6, 10, kind === "pmos" ? 10 : 17, 10, "sch-wire");
  if (kind === "pmos") circle(svg, 12.5, 10, 2.5, "sch-bubble");
  return svg;
}

export interface SchematicPanelOptions {
  getState(): AppState;
  onZoomChange(zoom: number): void;
}

function createLegend(): HTMLElement {
  const items: [string, "vdd" | "gnd" | "pmos" | "nmos" | "weak"][] = [
    [t("schematic.vdd"), "vdd"],
    [t("schematic.gnd"), "gnd"],
    [t("result.stats.pmos"), "pmos"],
    [t("result.stats.nmos"), "nmos"],
    [t("table.weak"), "weak"],
  ];
  return el("div", { class: "schematic-legend-wrap" }, [
    el("span", {
      class: "schematic-legend-title",
      attrs: { "data-i18n": "schematic.legend" },
      text: t("schematic.legend"),
    }),
    el("ul", { class: "schematic-legend" }, items.map(([label, kind]) =>
      el("li", { class: "schematic-legend-item" }, [
        legendSymbol(kind),
        el("span", { text: label }),
      ]),
    )),
  ]);
}

export function buildSchematicPanel(
  result: OkResult,
  options: SchematicPanelOptions,
): HTMLElement {
  const netById = new Map(result.nets.map((net) => [net.id, net] as const));
  const transistorById = new Map(
    result.transistors.map((transistor) => [transistor.id, transistor] as const),
  );
  const primitiveById = new Map(
    result.primitives.map((primitive) => [primitive.id, primitive] as const),
  );
  const context: SchematicContext = {
    netById,
    transistorById,
    primitiveById,
    vdd: result.power?.vdd ?? 0,
    gnd: result.power?.gnd ?? 1,
    netName(id: number): string {
      return netById.get(id)?.name ?? `#${id}`;
    },
  };

  const grid = el("div", { class: "schematic-grid" });
  for (const primitive of result.primitives) {
    grid.append(createPrimitiveCard(primitive, context));
  }
  if (result.primitives.length === 0) {
    grid.append(
      el("p", { class: "schematic-empty", text: t("common.none") }),
    );
  }

  const scroll = el("div", { class: "schematic-scroll" }, [grid]);
  let zoom = options.getState().zoom;
  const minZoom = ZOOM_LEVELS[0] ?? 0.5;
  const maxZoom = ZOOM_LEVELS[ZOOM_LEVELS.length - 1] ?? 2;

  const zoomOut = el("button", {
    class: "icon-button",
    attrs: {
      type: "button",
      "data-i18n-aria-label": "schematic.zoomOut",
      "data-i18n-title": "schematic.zoomOut",
    },
  }, [svgEl("svg", {
    class: "icon",
    attrs: { viewBox: "0 0 24 24", width: 20, height: 20, "aria-hidden": "true", focusable: "false" },
  }, [svgEl("path", { attrs: { d: "M5 12h14" } })])]);

  const zoomFit = el("button", {
    class: "button ghost zoom-fit",
    attrs: {
      type: "button",
      "data-i18n": "schematic.fit",
    },
    text: t("schematic.fit"),
  });

  const zoomIn = el("button", {
    class: "icon-button",
    attrs: {
      type: "button",
      "data-i18n-aria-label": "schematic.zoomIn",
      "data-i18n-title": "schematic.zoomIn",
    },
  }, [svgEl("svg", {
    class: "icon",
    attrs: { viewBox: "0 0 24 24", width: 20, height: 20, "aria-hidden": "true", focusable: "false" },
  }, [
    svgEl("path", { attrs: { d: "M5 12h14" } }),
    svgEl("path", { attrs: { d: "M12 5v14" } }),
  ])]);

  const applyZoom = (next: number): void => {
    zoom = next;
    scroll.style.setProperty("--sch-zoom", String(zoom));
    zoomOut.disabled = zoom <= minZoom;
    zoomIn.disabled = zoom >= maxZoom;
  };

  zoomOut.addEventListener("click", () => {
    const next = Math.max(minZoom, nextZoom(zoom, -1));
    applyZoom(next);
    options.onZoomChange(next);
  });
  zoomIn.addEventListener("click", () => {
    const next = Math.min(maxZoom, nextZoom(zoom, 1));
    applyZoom(next);
    options.onZoomChange(next);
  });
  zoomFit.addEventListener("click", () => {
    applyZoom(1);
    options.onZoomChange(1);
  });
  applyZoom(zoom);

  const toolbar = el("div", { class: "schematic-toolbar" }, [
    createLegend(),
    el("div", { class: "zoom-controls" }, [zoomOut, zoomFit, zoomIn]),
  ]);

  return el("div", { class: "schematic-panel" }, [toolbar, scroll]);
}
