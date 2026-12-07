// Types for the JSON result produced by the swcirc synthesis engine.
// See docs/netlist-format.md; consumers must ignore unknown fields.

export type NetRole =
  | "vdd"
  | "gnd"
  | "input"
  | "output"
  | "state"
  | "clock"
  | "internal"
  | "clock_bar";

export type TransistorType = "pmos" | "nmos";

export interface DesignState {
  name: string;
  trigger: "rising" | "falling" | "high" | "low";
}

export interface Design {
  kind: "combinational" | "sequential";
  inputs: string[];
  outputs: string[];
  clock: string | null;
  states: DesignState[];
  /** Environment assumptions (`assume:` constraints), textually rendered. */
  assume?: string[];
  /** Circuit assertions (`assert:` constraints), textually rendered. */
  assert?: string[];
}

export interface SearchStats {
  mode: "exact" | "heuristic";
  optimal: boolean;
  expanded: number;
  elapsedMs: number;
  budget: string;
}

export interface VerificationStats {
  status: "passed" | "failed" | "skipped";
  checks: number;
}

export interface Stats {
  pmos: number;
  nmos: number;
  transistors: number;
  gates: number;
  inverters: number;
  search: SearchStats;
  verification: VerificationStats;
}

export interface Net {
  id: number;
  name: string;
  role: NetRole;
  aliases?: string[];
}

export interface Transistor {
  id: number;
  name: string;
  type: TransistorType;
  gate: number;
  source: number;
  drain: number;
  bulk: number;
  weak?: boolean;
}

/** A series-parallel node in a pull-up or pull-down network. */
export type SpNode =
  | { t: number }
  | { series: SpNode[] }
  | { parallel: SpNode[] };

interface PrimitiveBase {
  id: string;
  label: string;
  strength?: "strong" | "weak";
}

export interface CmosPrimitive extends PrimitiveBase {
  kind: "cmos";
  output: number;
  inputs: number[];
  pun: SpNode;
  pdn: SpNode;
}

export interface TransmissionGatePrimitive extends PrimitiveBase {
  kind: "tg";
  a: number;
  b: number;
  enable: number;
  sense: "high" | "low";
  nmos: number;
  pmos: number;
}

export interface LatchPrimitive extends PrimitiveBase {
  kind: "latch";
  phase: "high" | "low";
  d: number;
  q: number;
  enable: number;
  children: string[];
}

export interface FlipFlopPrimitive extends PrimitiveBase {
  kind: "dff";
  edge: "rising" | "falling";
  d: number;
  q: number;
  clock: number;
  children: string[];
}

export type Primitive =
  | CmosPrimitive
  | TransmissionGatePrimitive
  | LatchPrimitive
  | FlipFlopPrimitive;

export interface SynthesisError {
  kind: "parse" | "synthesis" | "limit" | "internal";
  message: string;
  line?: number;
  column?: number;
  snippet?: string;
}

export interface OkResult {
  ok: true;
  tool: string;
  version: string;
  design: Design;
  stats: Stats;
  power: { vdd: number; gnd: number };
  nets: Net[];
  transistors: Transistor[];
  primitives: Primitive[];
  text: string;
  spice: string;
  warnings?: unknown[];
}

export interface ErrorResult {
  ok: false;
  tool?: string;
  version?: string;
  error: SynthesisError;
}

export type SynthesisResult = OkResult | ErrorResult;

/** The outcome of one engine call: process status plus decoded JSON. */
export interface SynthesisOutcome {
  status: number;
  result: SynthesisResult;
}

/** Net ids keyed by their index map. */
export type NetsById = ReadonlyMap<number, Net>;
