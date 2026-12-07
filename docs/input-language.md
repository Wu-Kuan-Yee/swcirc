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
| target of `next<...>(...)` | sequential state output (a register) |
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

## 4. Sequential equations

```
next<EDGE>(Y) = expression ;
```

`Y` must be a declared port and becomes a state output. The expression may read
the current state `Y` (and any other state or input) to describe the next state
`Y⁺`. The expressions are evaluated with the *current* state values.

| Edge | Meaning | Hardware |
| --- | --- | --- |
| `next<up>(Y)` | `Y⁺` is latched on the **rising** clock edge | master-slave edge-triggered flip-flop |
| `next<down>(Y)` | `Y⁺` is latched on the **falling** clock edge | master-slave edge-triggered flip-flop |
| `next<up_flat>(Y)` | `Y` follows the expression while the clock is **high** and holds while it is low | high-level-sensitive latch |
| `next<down_flat>(Y)` | `Y` follows the expression while the clock is **low** and holds while it is high | low-level-sensitive latch |

`next<up>`/`next<down>` describe edge-triggered registers; `_flat` variants
describe transparent latches. All state outputs of a design share the same
clock. The current value of every state output is observable on its port and
may be read by any equation (feedback is allowed).

A port is either combinational (`Y = ...;`) or sequential (`next<...>(Y) = ...;`),
never both. Purely sequential designs usually still have combinational outputs
(for example the sum output of an adder), and they are allowed alongside state
outputs.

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
next<up>(Q) = (~E & Q) | (E & D);
next<up>(Q) = or(and(not(E), Q), and(E, D));
```

`and`, `or`, `xor`, `nand`, `nor` are associative and accept two or more
arguments; `not`, `xnor` and `buf` accept one argument except `xnor`, which
also accepts two or more (parity inverted). Arguments may themselves be
arbitrary expressions.

## 6. Limits

The engine evaluates functions over all `n` input+state bits, so `n` is
bounded by the configuration:

- up to 20 input/state bits can be parsed and evaluated (truth tables of up to
  1 Mbit per function);
- exact transistor minimisation is supported for designs that depend on at most
  **4 input/state variables** — every example in this document is within that
  limit;
- designs with 5-20 variables are supported by a structural fallback (shared
  BDD mapped to static CMOS multiplexers); the result is verified but marked
  *not proven minimal*;
- within the exact limit, the search is bounded by the selected effort; if the
  minimality proof does not finish, the best verified network is returned and
  marked *not proven minimal*;
- designs beyond the structural mapper's limits, or malformed designs, produce
  a diagnostic instead of a netlist.

These limits are technical, not conceptual: the netlist format, the verifier
and the report layer support arbitrarily large circuits; a structural mapper
can be added without changing those layers.

## 7. Examples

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
next<up>(Q) = xor(T, Q);
```

Active-low transparent D latch:

```
port: CLK, D, Q;
next<down_flat>(Q) = D;
```

The latch is transparent while the clock is low and holds while it is high. All
sequential elements of a design share one clock; use the `clock:` statement if
the clock port should not be called `CLK`:

```
port: CK, T, Q;
clock: CK;
next<up>(Q) = xor(T, Q);
```
