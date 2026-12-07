# swcirc design input language

`swcirc` reads a small declarative language that describes the *behaviour* of a
circuit. It deliberately contains no structural or gate-level constructs: the
synthesiser decides how to build the circuit.

```
# Comments run from '#' (or '//') to the end of the line.
port: X1, X2, CL, S, C;

S = xor(xor(X1, X2), CL);
C = xor(and(X1, X2), and(xor(X1, X2), CL));
```

## 1. Ports

```
port: NAME, NAME, ... ;
```

`port` declares every external pin of the circuit. All pins are listed in one
`port` statement; the roles are inferred from how the names are used:

| Usage in the source | Role |
| --- | --- |
| assigned with `=` | combinational output |
| target of `next<...>(...)` or `latch<...>(...)` | sequential state output (a register or latch) |
| only read, never assigned | input |
| named by the `clock:` statement | clock input |

A port may not be both an input and an output. Every name that is read or
assigned must be declared in the `port` statement. At least one output is
required.

## 2. The clock

Sequential designs have a single clock. Its name is `CLK` unless declared
otherwise:

```
clock: CLK;        # optional; CLK is the default
```

`CLK` is added to the input list automatically for sequential designs and may
not be used as a data port. The implicit clock is not needed (and must not be
declared) for purely combinational designs.

## 3. Combinational equations

```
Y = expression ;
```

If `Y` is a declared port it becomes a combinational output. If `Y` is not a
declared port it is a *local name* for the expression — a macro that is
expanded wherever it is used. Each port output must be assigned exactly once.

## 4. Sequential equations: registers and latches

Two statement forms describe state updates:

```
next<TRIGGER>(Y) = expression ;   # edge-triggered register (flip-flop)
latch<PHASE>(Y)   = expression ;   # level-sensitive transparent latch
```

`Y` must be a declared port and becomes a state output. The expression may read
the current state `Y` (and any other state or input) to describe the next
state; expressions are evaluated with the *current* state values.

| Form | Meaning | Hardware |
| --- | --- | --- |
| `next<rising>(Y)` | `Y⁺` is latched on the **rising** clock edge | master-slave edge-triggered flip-flop |
| `next<falling>(Y)` | `Y⁺` is latched on the **falling** clock edge | master-slave edge-triggered flip-flop |
| `latch<high>(Y)` | `Y` follows the expression while the clock is **high** and holds while it is low | high-level-sensitive transparent latch |
| `latch<low>(Y)` | `Y` follows the expression while the clock is **low** and holds while it is high | low-level-sensitive transparent latch |

The keyword makes the element class explicit: `next<...>` is edge-triggered and
accepts only `rising`/`falling`, while `latch<...>` is level-sensitive and
accepts only `high`/`low`. The old names (`up`, `down`, `up_flat`,
`down_flat`) have been removed, so a wrong trigger is a parse error instead of
a silent semantic surprise.

All state outputs of a design share the same clock. The current value of every
state output is observable on its port and may be read by any equation
(feedback is allowed). A port is either combinational (`Y = ...;`) or sequential
(`next<...>(Y) = ...;` / `latch<...>(Y) = ...;`), never both. Purely sequential
designs usually still have combinational outputs (for example the sum output of
an adder), and they are allowed alongside state outputs.

## 5. Expressions

Expressions are side-effect free Boolean functions of the input and state
names. The result of every operator is 1 bit.

| Form | Meaning |
| --- | --- |
| `0`, `1` | constants |
| `NAME` | input, state or local name |
| `not(a)` | NOT |
| `and(a, b, ...)` | AND of all arguments |
| `or(a, b, ...)` | OR of all arguments |
| `nand(a, b, ...)` | NOT(AND(...)) |
| `nor(a, b, ...)` | NOT(OR(...)) |
| `xor(a, b, ...)` | parity of all arguments |
| `xnor(a, b, ...)` | NOT(parity) |
| `mux(sel, a, b)` | `sel ? a : b` |
| `buf(a)` | identity (same as `a`) |
| `onehot(a, b, ...)` | exactly one argument is 1 |
| `onehot0(a, b, ...)` | at most one argument is 1 |
| `( expression )` | grouping |

Infix operators are supported as well. They can be mixed freely with the
function-call forms shown above:

| Operator | Meaning |
| --- | --- |
| `!a`, `~a` | NOT |
| `a & b`, `a && b`, `a * b` | AND |
| `a ^ b` | XOR |
| `a \| b`, `a \|\| b`, `a + b` | OR |

The default precedence, from highest to lowest, is

```
~  !            (unary NOT)
&  &&  *        (AND)
^               (XOR)
|  ||  +        (OR)
```

so `X1 & X2 | ~X3` means `(X1 & X2) | (not X3)`, and `A + B * C` means
`A | (B & C)`. Parentheses override the default precedence:
`(A | B) & C` is `and(or(A, B), C)`.

The operator and function forms are completely equivalent — choose whichever
reads better. For example, these two next-state equations are identical:

```
next<rising>(Q) = (~E & Q) | (E & D);
next<rising>(Q) = or(and(not(E), Q), and(E, D));
```

`and`, `or`, `xor`, `nand`, `nor` are associative and accept two or more
arguments; `not`, `xnor` and `buf` accept one argument except `xnor`, which
also accepts two or more (parity inverted). Arguments may themselves be
arbitrary expressions.

## 6. Environment assumptions and circuit assertions

Constraints let a design state which input/state combinations the environment
can present, and which properties the generated circuit must satisfy.

```
assume: expression ;       # environment guarantee
assert: expression ;       # property the circuit must satisfy
forbidden: expression ;    # sugar: same as assume: ~(expression);
```

### Assumptions

`assume:` declares a condition on the **inputs and current state outputs**. The
legal (`input`, `state`) assignments are exactly those that satisfy every
`assume` statement; multiple statements are combined with AND. This set is the
*care set* of the design:

- synthesis only has to match the specified functions on legal rows; on the
  remaining rows the outputs are **don't-cares**, so the minimiser is free to
  choose values that make the circuit smaller (`optimal: true` therefore means
  "minimal among networks satisfying the specification on all legal rows");
- verification only drives legal input vectors and only compares legal rows;
- assumptions may use inputs, current state outputs, constants, all operators
  and `onehot`/`onehot0`, but not combinational outputs, locals or the clock;
- contradictions are diagnosed: if no legal assignment exists the run fails,
  and an assumption that excludes nothing produces a warning.

`forbidden:` is convenient for the common "this combination must never occur"
case: `forbidden: S & R;` is exactly `assume: ~(S & R);`.

### Assertions

`assert:` declares a property over **any ports**: inputs, combinational
outputs and state outputs. Multiple statements are combined with AND. Every
assertion is evaluated by the switch-level verifier after the circuit has
settled, for every legal input/state combination (or phase, for sequential
designs). If an assertion fails, the run fails and the diagnostic includes a
counterexample (phase, input bits, state values).

Assertions do not replace equations: every output still needs its equation.
They are a safety net for properties that are awkward or expensive to express
in the next-state functions, such as "the two latch outputs are always
complementary" or "at most one state bit is high".

Assertions and assumptions are independent. Assumptions are environment
contracts rather than proven invariants: the verifier drives only legal input
vectors, and fails with an "assume constraint violated" diagnostic if a legal
input sequence reaches a state that makes an assumption false.

### Example: a conflict-free gated SR latch

The forbidden `S = R = 1` input row and the illegal `Q = QN` state combinations
are excluded from the care set. The synthesiser may fill those rows with any
values, so it never needs logic to resolve the conflict, while the assertion
guarantees the two observable outputs stay complementary on every legal row:

```
port: CLK, S, R, Q, QN;

assume: ~(S & R);        # S and R are never asserted together
assume: Q ^ QN;          # the stored state is always complementary
assert: Q ^ QN;

latch<high>(Q)  = S | (~R & Q);
latch<high>(QN) = R | (~S & QN);
```

Without the assumptions the same equations describe the ordinary SR latch,
which has to resolve `S = R = 1` (and the verifier rejects `Q ^ QN` there).

## 7. Limits

The engine evaluates functions over all `n` input+state bits, so `n` is
bounded by the configuration:

- up to 20 input/state bits can be parsed and evaluated (truth tables of up to
  1 Mbit per function);
- exact transistor minimisation is supported for designs that depend on at most
  **4 input/state variables** — every example in this document is within that
  limit;
- designs with 5-20 variables are supported by a structural fallback (shared
  BDD mapped to static CMOS multiplexers); don't-care rows are filled with an
  arbitrary completion, legal rows are verified, and the result is marked
  *not proven minimal*;
- within the exact limit, the search is bounded by the selected effort; if the
  minimality proof does not finish, the best verified network is returned and
  marked *not proven minimal*;
- designs beyond the structural mapper's limits, or malformed designs, produce
  a diagnostic instead of a netlist.

These limits are technical, not conceptual: the netlist format, the verifier
and the report layer support arbitrarily large circuits; a structural mapper
can be added without changing those layers.

## 8. Examples

Inverter:

```
port: X, Y;
Y = not(X);
```

Two-input NAND:

```
port: X1, X2, Y;
Y = not(and(X1, X2));
```

Half adder:

```
port: X1, X2, S, C;
S = xor(X1, X2);
C = and(X1, X2);
```

Full adder:

```
port: X1, X2, CL, S, C;
S = xor(xor(X1, X2), CL);
C = xor(and(X1, X2), and(xor(X1, X2), CL));
```

Operator notation (same semantics, with parentheses controlling precedence):

```
port: X1, X2, X3, Y1, Y2;
Y1 = X1 & X2 | ~X3;
Y2 = (X1 | X2) & (X3 ^ X1);
```

Rising-edge toggle flip-flop:

```
port: T, CLK, Q;
next<rising>(Q) = xor(T, Q);
```

Active-low transparent D latch:

```
port: CLK, D, Q;
latch<low>(Q) = D;
```

The latch is transparent while the clock is low and holds while it is high.

Conflict-free gated SR latch with assumptions and an assertion:

```
port: CLK, S, R, Q, QN;

assume: ~(S & R);
assume: Q ^ QN;
assert: Q ^ QN;

latch<high>(Q)  = S | (~R & Q);
latch<high>(QN) = R | (~S & QN);
```

One-hot request lines with a don't-care input space:

```
port: R0, R1, R2, V, ID0, ID1;

assume: onehot0(R0, R1, R2);
assert: ~V | R0 | R1 | R2;

V   = R0 | R1 | R2;
ID0 = R1 | R2;
ID1 = R2;
```

All sequential elements of a design share one clock; use the `clock:` statement
if the clock port should not be called `CLK`:

```
port: CK, T, Q;
clock: CK;
next<rising>(Q) = xor(T, Q);
```
