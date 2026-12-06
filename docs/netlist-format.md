# swcirc netlist format

Every synthesis run returns one self-contained *netlist*. It contains no
Boolean expressions: only nets, transistors, supplies and (for sequential
designs) the storage elements built from those transistors. From this document
alone you can wire the circuit on a breadboard of discrete MOSFETs, draw it in
a schematic editor, or import it into a simulator.

All identifiers below are net indices that refer to the `nets` array. The
`text` field carries the same information in a human-readable form and the
`spice` field as a SPICE subcircuit.

## Top-level JSON

```jsonc
{
  "ok": true,
  "tool": "swcirc",
  "version": "0.1.0",
  "design": { ... },        // see below
  "stats": { ... },         // transistor counts, search mode, verification
  "power": { "vdd": 0, "gnd": 1 },
  "nets": [ ... ],
  "transistors": [ ... ],
  "primitives": [ ... ],    // hierarchical, schematic-friendly grouping
  "text": "...",            // human-readable netlist
  "spice": "...",           // SPICE subcircuit
  "warnings": [ ... ]       // optional, may be absent
}
```

On failure the tool returns

```jsonc
{
  "ok": false,
  "tool": "swcirc",
  "version": "0.1.0",
  "error": {
    "kind": "parse" | "synthesis" | "limit" | "internal",
    "message": "unrecognised operator 'annd'",
    "line": 3,
    "column": 12,
    "snippet": "Y = annd(X1, X2);"
  }
}
```

## `design`

```jsonc
{
  "kind": "combinational" | "sequential",
  "inputs": ["X1", "X2"],            // data inputs, declaration order
  "outputs": ["S", "C"],             // all outputs, declaration order
  "clock": "CLK" | null,             // sequential designs only
  "states": [                        // sequential designs only, empty otherwise
    { "name": "Y", "trigger": "rising" | "falling" | "high" | "low" }
  ]
}
```

`trigger: "rising"`/`"falling"` are edge-triggered registers;
`"high"`/`"low"` are level-sensitive latches.

## `stats`

```jsonc
{
  "pmos": 8,
  "nmos": 8,
  "transistors": 16,
  "gates": 4,                  // complementary CMOS gates, inverters included
  "inverters": 2,
  "search": {
    "mode": "exact" | "heuristic",
    "optimal": true,           // true only when minimality was proven
    "expanded": 128,           // search states expanded
    "elapsedMs": 0.4,
    "budget": "balanced"       // fast | balanced | exhaustive
  },
  "verification": {
    "status": "passed" | "failed" | "skipped",
    "checks": 4                // number of simulated cases
  }
}
```

## `nets`

```jsonc
{ "id": 0, "name": "VDD", "role": "vdd", "aliases": ["Y"] }
```

`role` is one of `vdd`, `gnd`, `input`, `output`, `state`, `clock`,
`internal`, `clock_bar`. `aliases` is optional and lists extra port names that
resolve to the same net (for example when an output is directly an input or a
supply).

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
  "weak": false       // true for minimum-size feedback devices (latch loops)
}
```

Source and drain are interchangeable for MOSFETs in a netlist; the tool always
reports them in the orientation used by the gate description. `bulk` is `VDD`
for PMOS and `GND` for NMOS. `weak` is omitted for ordinary strong devices.

## `primitives`

Primitives group transistors the way they are drawn and wired. A netlist is a
flat transistor list; the primitives are a convenience for schematic display
and manual assembly.

### CMOS gate (pull-up / pull-down network)

```jsonc
{
  "id": "G2",
  "kind": "cmos",
  "label": "S",
  "strength": "strong",            // "weak" for latch feedback inverters
  "output": 4,
  "inputs": [2, 3, 6, 7],
  "pun": { "series": [             // pull-up network, PMOS transistors
      { "parallel": [ { "t": 8 }, { "t": 9 } ] },
      { "parallel": [ { "t": 10 }, { "t": 11 } ] }
  ] },
  "pdn": { "parallel": [           // pull-down network, NMOS transistors
      { "series": [ { "t": 4 }, { "t": 5 } ] },
      { "series": [ { "t": 6 }, { "t": 7 } ] }
  ] }
}
```

An SP node is one of:

```jsonc
{ "t": 8 }                    // a single transistor (its id)
{ "series": [ ... ] }         // transistors in series, order matters for wiring
{ "parallel": [ ... ] }       // branches in parallel
```

The PUN conducts from `VDD` to `output` when the gate output is logic 1; the
PDN conducts from `output` to `GND` when it is logic 0. Both networks are
series-parallel and dual; a transistor's terminals in the tree are already
listed in `transistors`, so the tree only says which devices belong where.

An inverter is a CMOS gate whose PUN and PDN contain one transistor each.

### Transmission gate

```jsonc
{
  "id": "T0",
  "kind": "tg",
  "label": "T0",
  "a": 6,                 // one side
  "b": 7,                 // other side
  "enable": 8,            // control net
  "sense": "high",        // conducts while enable is high ("low" => low)
  "nmos": 21,
  "pmos": 22
}
```

### Latch

```jsonc
{
  "id": "L0",
  "kind": "latch",
  "label": "Q",
  "phase": "high",        // latch is transparent while the clock is high
  "d": 9,                 // data input (next-state expression)
  "q": 12,                // stored state output
  "enable": 8,            // clock net
  "children": ["T0", "I2", "I3"]
}
```

### Flip-flop

```jsonc
{
  "id": "FF0",
  "kind": "dff",
  "label": "Q",
  "edge": "rising",
  "d": 9,                 // data input (next-state expression)
  "q": 12,                // stored state output
  "clock": 8,
  "children": ["T0", "T1", "I2", "I3", "I4", "I5"]
}
```

`children` refers to other primitive ids (transmission gates and inverters)
that make up the storage element. They also appear in the flat `primitives`
array.

## Human-readable (`text`) format

```
swcirc 0.1.0 -- transistor netlist
design: combinational
inputs:  X1 X2
outputs: S C
transistors: 16 (8 PMOS, 8 NMOS), 4 gates
verified: yes (4 cases)

POWER
  VDD = net 0
  GND = net 1

GATES
  [I0] inverter, output nX1, input X1
    PMOS M0: gate=X1 source=VDD drain=nX1 bulk=VDD
    NMOS M1: gate=X1 source=nX1 drain=GND bulk=GND
  [G2] gate, output S, inputs X1 X2 nX1 nX2
    PUN: series(parallel(M8 gate=X1, M9 gate=X2), parallel(M10 gate=nX1, M11 gate=nX2))
    PDN: parallel(series(M4 gate=X1, M5 gate=X2), series(M6 gate=nX1, M7 gate=nX2))

TRANSISTORS
  M0 pmos G=X1 S=VDD D=nX1 B=VDD
  ...

NETS
  VDD  power
  ...
```

## SPICE

```
* swcirc 0.1.0 -- transistor netlist
* design: combinational, verified
.SUBCKT swcirc X1 X2 S C
M0 nX1 X1 VDD VDD PMOS
...
.ENDS swcirc
```

The PMOS/NMOS model names can be replaced with the models of your process.
Supply nets `VDD` and `GND` are global nodes of the enclosing circuit.

## Semantics of a sequential netlist

The state outputs are driven by the flip-flops/latches. At the active clock
edge (or while a latch is transparent) the state output takes the value of its
`d` input, which is the netlist implementation of the next-state expression.
Storage elements contain weak feedback inverters (marked `weak: true`); size
them minimum, and size the transmission gates and driver inverters normally.
The clock inverter at the clock input is shared by all storage elements.
