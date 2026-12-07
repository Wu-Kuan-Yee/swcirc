# swcirc netlist format

Every successful synthesis run returns one self-contained *netlist*. It
contains no Boolean expressions: only nets, transistors, supplies and, for
sequential designs, the storage elements built from those transistors. From
this document alone the circuit can be wired on a breadboard, drawn in a
schematic editor, or imported into a simulator.

All identifiers in `transistors`, `primitives` and `outputs` are net indices
that refer to the `nets` array. The `text` field carries the same information in
a human-readable form and the `spice` field as a SPICE subcircuit.

## Top-level JSON

```jsonc
{
  "ok": true,
  "tool": "swcirc",
  "version": "0.1.0",
  "design": { ... },            // interface and function roles
  "stats": { ... },             // transistor counts, search and verification
  "power": { "vdd": 0, "gnd": 1 },
  "nets": [ ... ],
  "transistors": [ ... ],
  "primitives": [ ... ],        // schematic-friendly grouping
  "text": "...",                // human-readable netlist
  "spice": "...",               // SPICE subcircuit
  "warnings": [ ... ]           // optional; each item is {kind, message}
}
```

On failure the tool returns the error report described at the end of this
document.

## `design`

```jsonc
{
  "kind": "combinational" | "sequential",
  "inputs": ["X1", "X2"],       // data inputs, declaration order
  "outputs": ["S", "C"],        // all outlets, declaration order
  "clock": "CLK" | null,        // sequential designs only
  "states": [                   // sequential designs only; empty otherwise
    { "name": "Y", "trigger": "rising" | "falling" | "high" | "low" }
  ],
  "assume": ["not(and(S, R))"], // environment assumptions, source order
  "assert": ["xor(Q, QN)"]      // properties checked by the verifier
}
```

`trigger: "rising"`/`"falling"` denote edge-triggered registers;
`"high"`/`"low"` denote level-sensitive latches. The `assume` entries define
the care set: rows outside it are don't-cares, so the reported behaviour of the
netlist is guaranteed only on legal rows. `assert` entries are Boolean
properties that passed switch-level verification on every legal row.

## `stats`

```jsonc
{
  "pmos": 7,
  "nmos": 7,
  "transistors": 14,
  "gates": 4,                   // complementary CMOS gates (inverters included)
  "inverters": 1,
  "search": {
    "mode": "exact" | "heuristic",
    "optimal": true,            // true only when minimality was proven
    "expanded": 128,            // search states expanded
    "candidates": 2048,         // gate candidates evaluated
    "elapsedMs": 4.7,
    "budget": "fast" | "balanced" | "exhaustive"
  },
  "verification": {
    "status": "passed" | "failed" | "skipped",
    "checks": 8                 // legal-row output and assertion checks performed
  }
}
```

`stats.transistors` equals `pmos + nmos`. Storage elements are included in the
counts; `gates` counts complementary CMOS gates only (transmission gates and
the storage-element primitives are counted through their own transistors).
`search.mode` is `exact` when the exact search produced the network and
`heuristic` when the structural BDD/multiplexer fallback did; in the latter
case `search.optimal` is always `false`.

## `nets`

```jsonc
{ "id": 0, "name": "VDD", "role": "vdd", "aliases": ["Y"] }
```

`role` is one of `vdd`, `gnd`, `input`, `output`, `state`, `clock`,
`clock_bar`, `internal`. `aliases` is optional and lists additional port names
that resolve to the same net (for example when an output is directly an input
or a supply rail).

## `transistors`

```jsonc
{
  "id": 0,
  "name": "M0",
  "type": "pmos",     // pmos | nmos
  "gate": 2,          // net id of the gate terminal
  "source": 0,        // net id of the source terminal
  "drain": 6,         // net id of the drain terminal
  "bulk": 0,          // net id of the bulk (body) terminal
  "weak": false       // present and true for minimum-size feedback devices
}
```

Source and drain are interchangeable for a MOSFET in a netlist; they are
reported in the orientation used by the gate description. `bulk` is the `VDD`
net for PMOS and the `GND` net for NMOS. `weak` is omitted for ordinary
strong devices.

## `primitives`

Primitives group transistors the way they are drawn and wired. The flat
transistor list is authoritative; the primitives are a convenience for manual
assembly and for schematic display.

### CMOS gate

```jsonc
{
  "id": "G0",
  "kind": "cmos",
  "output": 4,
  "inputs": [2, 3, 6, 7],
  "pun": { "series": [
      { "parallel": [ { "t": 8 }, { "t": 9 } ] },
      { "parallel": [ { "t": 10 }, { "t": 11 } ] }
  ] },
  "pdn": { "parallel": [
      { "series": [ { "t": 4 }, { "t": 5 } ] },
      { "series": [ { "t": 6 }, { "t": 7 } ] }
  ] },
  "strength": "strong" | "weak"
}
```

An SP node is one of:

```jsonc
{ "t": 8 }                    // a transistor id
{ "series": [ ... ] }         // devices in series
{ "parallel": [ ... ] }       // branches in parallel
```

The pull-up network conducts from `VDD` to `output` when the output is logic 1;
the pull-down network conducts from `output` to `GND` when it is logic 0. Both
networks are series-parallel and dual, and the transistor terminals themselves
are listed in `transistors`; the trees only say which devices belong where.
`strength: "weak"` marks the minimum-size feedback inverters of the latch
loops.

An inverter is a CMOS gate whose pull-up and pull-down networks contain one
device each.

### Transmission gate

```jsonc
{
  "id": "T0",
  "kind": "tg",
  "a": 6,
  "b": 7,
  "enable": 8,
  "sense": "high" | "low",
  "nmos": 21,
  "pmos": 22
}
```

The switch conducts while the `enable` net is equal to the polarity given by
`sense`.

### Latch

```jsonc
{
  "id": "L0",
  "kind": "latch",
  "phase": "high" | "low",
  "d": 9,
  "q": 12,
  "enable": 8,
  "children": ["T0", "G1", "G2"]
}
```

`phase: "high"` means the latch is transparent while the clock is high;
`"low"` while it is low. `children` lists the transmission gate and inverters
that make up the element; the child primitives also appear in the flat
`primitives` array.

### Flip-flop

```jsonc
{
  "id": "FF0",
  "kind": "dff",
  "edge": "rising" | "falling",
  "d": 9,
  "q": 12,
  "clock": 8,
  "children": ["T1", "T2", "G3", "G4", "G5", "G6"]
}
```

A master-slave transmission-gate flip-flop: `d` is the data input, `q` the
registered output, `children` the two transmission gates and four inverters.

## `outputs`

The `outputs` array is not present in the JSON (output port names are in
`design.outputs`); the netlist's `outputs` bindings are used only internally.
The net that carries an output can be found from the `nets` entries: output
nets have role `output` or `state`, and aliases list ports that share an
existing net.

## Human-readable (`text`) format

```text
swcirc 0.1.0 -- transistor netlist
design: combinational
inputs:  X1 X2
outputs: S C
transistors: 14 (7 PMOS, 7 NMOS), 4 gates
verified: yes (8 checks)

POWER
  VDD = net 0
  GND = net 1

PRIMITIVES
  [G0] gate, output n0, inputs X1 X2
    PUN: series(M2(gate=X1), M3(gate=X2))
    PDN: parallel(M0(gate=X1), M1(gate=X2))
    M2 PMOS: drain=n2 gate=X1 source=VDD bulk=VDD
    ...

TRANSISTORS
  M0 nmos
    gate=X1 source=n0 drain=GND bulk=GND
  ...

NETS
  VDD      net 0   vdd
  ...
```

The `PRIMITIVES` section contains, for every primitive, the output and input
nets, the pull-up and pull-down network expressions, and the full terminal list
of every device in the primitive. The `TRANSISTORS` section is the flat list to
work from when wiring, and `NETS` summarises every net and its role.

## SPICE

```text
* swcirc 0.1.0 -- transistor netlist
* design: combinational, verified
.SUBCKT swcirc X1 X2 S C
M0 n0 X1 GND GND NMOS
M1 ...
.ENDS swcirc
```

Ports are the data inputs, the clock (if any) and the outputs. Outputs that are
tied directly to a supply rail or that alias an earlier port cannot be
represented as separate SPICE nodes; they are documented with comment lines.
The PMOS/NMOS model names in the `M` lines can be replaced with the models of
the target process. `VDD` and `GND` are global nodes of the enclosing circuit.

## Semantics of a sequential netlist

State outputs are driven by the flip-flops/latches. At the active clock edge
(or while a latch is transparent) the state output takes the value of its `d`
input, which implements the next-state expression. Storage elements contain
weak feedback inverters (marked `weak: true`); size them minimum, and size the
transmission gates and driver inverters normally (roughly 2–4 times the
minimum). The clock inverter at the clock input is shared by all storage
elements. The simulated behaviour of every reported netlist is checked against
its specification before it is returned, including the weak-device ratios.

## Error report

```jsonc
{
  "ok": false,
  "tool": "swcirc",
  "version": "0.1.0",
  "error": {
    "kind": "parse" | "synthesis" | "limit" | "internal",
    "message": "unknown function 'annd'; expected not, and, or, nand, nor, xor, xnor, mux or buf",
    "line": 2,
    "column": 5,
    "snippet": "Y = annd(X, X);"
  }
}
```

`line`, `column` and `snippet` are present for lexical and syntactic problems;
semantic errors may omit them.
