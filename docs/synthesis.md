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

### 3.2 Designs beyond the exact search

The number of Boolean functions of `n` variables is `2^(2^n)`, and a search
state is a set of such functions, so the exact engine is limited in practice by
the number of variables in the design. The current engine performs the exact
search for designs that depend on at most **four input/state variables**
(`MAX_EXACT_VARS` in `crates/swcirc-core/src/synth.rs`); all designs in
`examples/` are well within this limit (the largest, the full adder and the
counter, use three variables).

Designs that need more variables are rejected with a `limit` error naming the
limit. There is deliberately no silent heuristic fallback in this release: the
netlist format, the verifier and the reporting layers already support larger
circuits, but a structural mapper for them would be a separate synthesis
algorithm. Returning a clearly reported "unsupported" error is preferable to
returning a non-minimal circuit.

Even within four variables the search is exponential, which is why it is
bounded by the effort preset. If the lower-bound proof does not finish, the
best network found so far is returned (verified, `optimal: false`); if even the
best-first phase cannot find any network within its budget, the run stops with
a limit error that suggests a larger effort.

### 3.3 What "minimum" means

`optimal: true` means: *no static complementary CMOS network in the model
described in section 1, built from series-parallel complex gates with at most
`--max-leaves` stacked devices, uses fewer transistors for the requested
functions*.

This is a strong and useful guarantee, but it is a guarantee *within the
model*. In particular it does not consider transistor-level tricks outside
static complementary CMOS (pass-transistor logic, ratioed logic, dynamic logic)
and it does not optimise for area, delay or power. The model matches the
"draw a complex gate as a pull-up and pull-down network" style that the netlist
format describes.

## 4. Sequential synthesis

For a sequential design the next-state functions are added to the list of
combinational targets:

- for `next<up>`/`next<down>`, the target is the next-state function itself;
- for `next<up_flat>`/`next<down_flat>`, the latch topology stores the inverse
  of its data input, so the complemented function is synthesised and the state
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

Combinational designs are checked for every input assignment when there are at
most 12 inputs, otherwise for a deterministic sample. Sequential designs are
driven through many clock cycles from several initial states, with random input
vectors, and every state output and combinational output is compared with the
specified function after each edge and each transparent phase. A netlist that
fails verification is never reported; the run fails with an internal error
instead.

The number of checks performed is reported in `stats.verification.checks`.

## 6. Complexity and limits

- Up to 20 input/state variables can be parsed and evaluated (truth tables of
  up to 1 Mbit per function).
- Exact minimisation is supported for designs that depend on at most 4
  input/state variables. Designs that need more are rejected with a `limit`
  error; there is no structural fallback in this release.
- Within the limit the search is exponential in the worst case and is bounded
  by the effort-dependent state budget.
- The reported transistor counts therefore have the following meaning:

| Case | `search.mode` | `search.optimal` | Meaning |
| --- | --- | --- | --- |
| search proved minimality | `exact` | `true` | smallest in the model |
| search found a solution, proof incomplete | `exact` | `false` | valid, verified, best known |
| design needs more than 4 variables | — | — | no netlist; `limit` error names the limit |
| state budget exhausted before any network was found | — | — | no netlist; `limit` error suggests a larger effort |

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
