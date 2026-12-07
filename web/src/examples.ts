// The example designs shipped with the application.
//
// The sources are byte-for-byte the files in the repository's `examples/`
// directory; users can copy them to the clipboard or load them into the editor
// from the Examples menu.

export interface ExampleDesign {
  id: string;
  /** i18n key of the user-facing label, when one exists. */
  labelKey?: string;
  /** Untranslated fallback label used while a key is missing. */
  label?: string;
  source: string;
}

const inverter = `# Inverter (NOT gate).
# A static CMOS inverter is the smallest possible circuit: 2 transistors.
port: X, Y;
Y = not(X);
`;

const nand = `# Two-input NAND gate: 4 transistors (two PMOS in parallel, two NMOS in series).
port: X1, X2, Y;
Y = not(and(X1, X2));
`;

const xor = `# Two-input XOR gate.
port: X1, X2, Y;
Y = xor(X1, X2);
`;

const halfAdder = `# One-bit half adder.
# The synthesiser shares the input inverters between the sum and carry outputs.
port: X1, X2, S, C;
S = xor(X1, X2);
C = and(X1, X2);
`;

const fullAdder = `# One-bit full adder.
port: X1, X2, CL, S, C;
S = xor(xor(X1, X2), CL);
C = xor(and(X1, X2), and(xor(X1, X2), CL));
`;

const dffRising = `# Rising-edge triggered toggle flip-flop.
# Q+ is the value of Q taken at the rising clock edge.
port: CLK, T, Q;
next<rising>(Q) = xor(T, Q);
`;

const dffFalling = `# Falling-edge triggered toggle flip-flop.
port: CLK, T, Q;
next<falling>(Q) = xor(T, Q);
`;

const latchHigh = `# High-level-sensitive transparent D latch.
# Q follows D while the clock is high and holds its value while it is low.
port: CLK, D, Q;
latch<high>(Q) = D;
`;

const latchLow = `# Low-level-sensitive transparent D latch.
# Q follows D while the clock is low and holds its value while it is high.
port: CLK, D, Q;
latch<low>(Q) = D;
`;

const srLatch = `# Conflict-free gated SR latch.
# S and R are never asserted together and the state is always complementary;
# the assumptions make the excluded rows don't-cares for the synthesiser.
port: CLK, S, R, Q, QN;

assume: ~(S & R);
assume: Q ^ QN;
assert: Q ^ QN;

latch<high>(Q)  = S | (~R & Q);
latch<high>(QN) = R | (~S & QN);
`;

const counter2 = `# Two-bit synchronous binary counter with enable.
# Both state bits share one clock inverter; the next-state logic is synthesised
# as a single multi-output combinational block.
port: CLK, EN, Q0, Q1;
next<rising>(Q0) = xor(and(EN, not(Q1)), Q0);
next<rising>(Q1) = xor(and(EN, Q0), Q1);
`;

export const EXAMPLES: ExampleDesign[] = [
  { id: "not", labelKey: "examples.not", source: inverter },
  { id: "nand", labelKey: "examples.nand", source: nand },
  { id: "xor", labelKey: "examples.xor", source: xor },
  { id: "half-adder", labelKey: "examples.halfAdder", source: halfAdder },
  { id: "full-adder", labelKey: "examples.fullAdder", source: fullAdder },
  { id: "dff-rising", labelKey: "examples.dffRising", source: dffRising },
  { id: "dff-falling", labelKey: "examples.dffFalling", source: dffFalling },
  { id: "latch-high", labelKey: "examples.latchHigh", source: latchHigh },
  { id: "latch-low", labelKey: "examples.latchLow", source: latchLow },
  { id: "sr-latch", labelKey: "examples.srLatch", source: srLatch },
  { id: "counter2", labelKey: "examples.counter", source: counter2 },
];

export const DEFAULT_EXAMPLE_ID = "half-adder";

// Old trigger spellings that were removed when the explicit next/latch syntax
// was introduced. Drafts saved by an older build are migrated on startup so
// that upgrading does not turn a working design into a parse error.
const LEGACY_TRIGGERS: ReadonlyArray<readonly [RegExp, string]> = [
  [/next<up_flat>/g, "latch<high>"],
  [/next<down_flat>/g, "latch<low>"],
  [/next<up>/g, "next<rising>"],
  [/next<down>/g, "next<falling>"],
];

/** Rewrite the removed trigger names in a saved draft. */
export function migrateLegacySource(source: string): { source: string; changed: boolean } {
  let migrated = source;
  for (const [pattern, replacement] of LEGACY_TRIGGERS) {
    migrated = migrated.replace(pattern, replacement);
  }
  return { source: migrated, changed: migrated !== source };
}

/** The half-adder source is preloaded when the editor has no stored content. */
export function defaultExampleSource(): string {
  const example =
    EXAMPLES.find((candidate) => candidate.id === DEFAULT_EXAMPLE_ID) ?? EXAMPLES[0];
  return example?.source ?? "port: X, Y;\nY = not(X);\n";
}
