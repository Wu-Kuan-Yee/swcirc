# The swcirc synthesiser

This document describes the circuit model, the algorithms and exactly what the
"minimum transistor count" claim means.

## 1. Circuit model

The synthesiser emits **static complementary CMOS**: every gate drives its
output from either `VDD` or `GND` and contains

- a **pull-up network** of PMOS transistors between `VDD` and the output,
- a **pull-down network** of NMOS transistors between the output and `GND`.

Both networks are **series-parallel** (arbitrary series and parallel
compositions of devices; not bridges), and they are **dual**: the pull-up tree
is obtained from the pull-down tree by swapping series and parallel. This is
the standard complex-gate model used by static CMOS standard-cell libraries.

A gate with `k` devices in its pull-down network has `k` PMOS devices in its
pull-up network, so it costs `2k` transistors. A gate computes the inverting
function

```
output = NOT(pdn(s1, ..., sk))
```

where `s1 ... sk` are the *signals* (primary inputs, constants or outputs of
other gates) that drive the transistor gates. Primary inputs are free.
Fan-out is free.

Sequential elements are built from the same primitives:

| Element | Implementation | Transistors |
| --- | --- | --- |
| level-sensitive latch | transmission gate + inverting loop | 6 |
| rising/falling-edge flip-flop | two transmission-gate latches (master/slave) | 12 |
| shared clock inverter | complementary inverter | 2 |

The clock inverter is generated once per design; all registers share it.
Weak feedback inverters inside the latches are reported with `weak: true`; they
are minimum-size devices chosen so the transmission gate wins the ratio fight.

## 2. From equations to Boolean functions

The design source is parsed into Boolean expressions; every output and every
next-state function is then evaluated over **all** input/state combinations into
a bit-parallel truth table (`u64` words). This gives several thousand million
evaluations per second and makes all later stages independent of the syntax of
the input.

Input and state variables that no target function depends on are projected out
of the synthesis problem.

## 3. Combinational synthesis

The engine sees a list of target functions `t1 ... tm` (port outputs and
next-state functions) and must find a network of gates that produces all of
them, minimising total transistor count.

### 3.1 Exact search

The exact search works on a state space in which a **state is the set of
functions already available as gate outputs**. The primary inputs and the
constants 0 and 1 are available from the start. The cost of a state is the
total number of transistors spent so far.

From a state, a **transition** adds one gate: every series-parallel
pull-down network over the currently available signals, with at most
`max_leaves` devices, gives one candidate gate. Its output function is
`NOT(pdn)`, and the dual pull-up network is implicit. The target functions are
covered as soon as they are in the available set.

The search is a uniform-cost (Dijkstra) search over these states, so the first
state that covers all targets is a **provably minimal network**. Two
additional algorithms make this practical:

1. **Best-first phase search.** A weighted A* search with priority
   `cost + weight * missing_targets` finds a good network quickly. Its cost
   becomes an upper bound.
2. **Lower-bound proof.** A uniform-cost search is then run with the cost
   ceiling set to `upper_bound - 2`. If every state below that ceiling is
   explored without covering the targets, no smaller network exists and the
   best-first network is reported with `optimal: true`. If the search instead
   finds a network, that network is minimal by the uniform-cost property.

If the state budget of the selected effort level runs out before either of
these completes, the valid best-first network is still returned, with
`optimal: false` and a warning. The user can retry with a larger effort level.

### 3.2 Structural fallback for larger designs

The number of Boolean functions of `n` variables is `2^(2^n)`, and a search
state is a set of such functions, so the exact engine is limited in practice by
the number of variables in the design. It performs the exact search for designs
that depend on at most **four input/state variables** (`MAX_EXACT_VARS` in
`crates/swcirc-core/src/synth.rs`); all designs in `examples/` are well within
this limit (the largest use three variables).

Designs that depend on more than four variables (up to the 20-variable parsing
limit) are handled by a **structural fallback**:

1. Every target function (port output or next-state function) is compiled into
   one **shared ROBDD**. For moderately sized designs both the natural and the
   reversed variable order are tried and the smaller diagram is kept.
2. Every BDD node implements the 2:1 multiplexer `f = s ? hi : lo` as a
   complementary CMOS gate. Writing `¬f = (s + ¬lo)·(¬s + ¬hi)` gives a
   four-device pull-down network (8 transistors); a two-transistor inverter
   provides the opposite polarity. Nodes with a constant child collapse to a
   two-device AND/OR-style gate (4 transistors plus the inverter), and a node
   that is just a variable uses the input signal or its shared complement
   directly.
3. Primary-input complements are generated once and shared between nodes.

The result is a transistor-level netlist like any other and is verified by the
same switch-level simulator, but it is a structural mapping rather than a
minimised circuit. It is reported with `mode: "heuristic"` and
`optimal: false`, and the warning explains why the fallback was used. Typical
costs are a few times the hand-optimised circuits: the 5-input AND becomes 34
transistors, the 20-input AND 154, the 4-bit ripple adder 758. The mapper has
hard limits (12 000 BDD nodes, 120 000 transistors, and a work budget) so that
a pathological design gets a clear `limit` error instead of exhausting memory.

The fallback is also used when the exact search within four variables cannot
find any network within its state budget; that case is reported the same way
(verified, `mode: "heuristic"`, `optimal: false`).

### 3.3 What "minimum" means

`optimal: true` means: *no static complementary CMOS network in the model
described in section 1, built from series-parallel complex gates with at most
`--max-leaves` stacked devices, uses fewer transistors while matching the
requested functions on every legal input/state row*. Without `assume:`
constraints all rows are legal, which is the classic exact-minimisation
meaning.

This is a strong and useful guarantee, but it is a guarantee *within the
model*. In particular it does not consider transistor-level tricks outside
static complementary CMOS (pass-transistor logic, ratioed logic, dynamic logic)
and it does not optimise for area, delay or power. The model matches the
"draw a complex gate as a pull-up and pull-down network" style that the netlist
format describes.

## 4. Sequential synthesis

For a sequential design the next-state functions are added to the list of
combinational targets:

- for `next<rising>` / `next<falling>`, the target is the next-state function
  itself;
- for `latch<high>` / `latch<low>`, the latch topology stores the inverse of
  its data input, so the complemented function is synthesised and the state
  output still follows the function written by the user.

After the combinational network is placed, every state output is wrapped in the
corresponding storage element and connected to its data net. The transistor
count of the storage elements is fixed by the templates above and added to the
combinational count.

## 5. Verification

Before any netlist is returned, it is **simulated device by device**:

- every transistor is a switch controlled by its gate net;
- the supply rails and primary inputs are strong sources;
- weak devices (the latch feedback inverters) only drive nets that are not
  strongly driven, which models the intended sizing ratio;
- the simulator iterates to a fixed point and reports conflicts (for example a
  short between `VDD` and `GND`, or a node without a defined value).

`assume:` constraints define the care set of the design: only legal
(input, current state) assignments are driven and compared, every other row is
a don't-care that synthesis may fill in arbitrarily. `assert:` properties are
evaluated against the settled netlist values on every legal row and phase; a
failing assertion reports a counterexample, and a legal input sequence that
reaches a state violating an assumption also fails the run.

Combinational designs are checked for every legal input assignment when there
are at most 12 inputs, otherwise for a deterministic sample. Sequential designs
are driven through many clock cycles from legal initial states, with random
legal input vectors, and every state output and legal combinational output is
compared with the specified function after each edge and each transparent
phase. A netlist that fails verification is never reported; the run fails with
an internal error instead.

The number of checks performed is reported in `stats.verification.checks`.

## 6. Complexity and limits

- Up to 20 input/state variables can be parsed and evaluated (truth tables of
  up to 1 Mbit per function).
- Exact minimisation is supported for designs that depend on at most 4
  input/state variables and is bounded by the effort-dependent state budget.
- Designs with 5-20 input/state variables are supported by the structural
  fallback (verified, never minimal), subject to its BDD/work/transistor
  limits.
- The reported transistor counts therefore have the following meaning:

| Case | `search.mode` | `search.optimal` | Meaning |
| --- | --- | --- | --- |
| search proved minimality | `exact` | `true` | smallest in the model |
| search found a solution, proof incomplete | `exact` | `false` | valid, verified, best known |
| structural fallback (5+ variables or exact budget exhausted) | `heuristic` | `false` | valid, verified, not minimised |
| more than 20 variables, or structural mapper limits exceeded | — | — | no netlist; `limit` error names the limit |

## 7. Known exact results produced by the tool

For the examples shipped in `examples/`, with the default model
(`max_leaves = 4`), the engine reports:

| Design | Transistors | Proven minimal |
| --- | --- | --- |
| inverter | 2 | yes |
| 2-input NAND | 4 | yes |
| 2-input XOR | 10 | yes |
| half adder (XOR + AND) | 14 | yes |
| full adder (XOR3 + majority) | 28 | not proven in the default budget |
| rising-edge T flip-flop | 24 | not proven in the default budget |
| falling-edge T flip-flop | 24 | not proven in the default budget |
| high/low-level D latch | 10 | yes |
| 2-bit counter | 50 | not proven in the default budget |

The full adder is the classic 28-transistor complementary CMOS adder; the
10-transistor XOR is a real improvement over the textbook 12-transistor XOR and
is found by the exact search (it reuses a 3-device complex gate). Proving that
28 is optimal requires a much larger exhaustive search, which is why the tool
marks it as not proven at the default effort.

The structural fallback produces verified but non-minimal netlists for larger
designs, for example:

| Design | Transistors | Mode |
| --- | --- | --- |
| 5-input AND | 34 | heuristic |
| 4-bit ripple adder (8 inputs, 5 outputs) | 758 | heuristic |
| 4-bit binary counter (5 variables) | 160 | heuristic |
| 20-input AND | 154 | heuristic |
