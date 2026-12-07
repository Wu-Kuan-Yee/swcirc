# swcirc

**swcirc** turns Boolean design equations into a transistor-level CMOS circuit:
the smallest network of PMOS and NMOS transistors (plus its power/ground
connections) that implements the requested logic. You describe the behaviour,
it hands back the wiring.

```
port: X1, X2, S, C;
S = xor(X1, X2);
C = and(X1, X2);
```

```
half adder: 14 transistors (7 PMOS + 7 NMOS) -- proven minimum
```

Every result is a flat netlist in which each transistor's gate, source, drain
and bulk terminal is a named net. There is no logic left in the answer: copy the
connection table, wire the parts up, done.

![The swcirc web application: a half adder synthesised into a 14-transistor static CMOS circuit](docs/images/screenshot.png)

## Highlights

- **Exact transistor minimisation** for static complementary CMOS, including
  series-parallel complex gates and shared logic between outputs. The engine
  returns a proof flag; when it proves minimality, no smaller static CMOS
  network exists in the model. Exact synthesis covers designs with up to four
  input/state variables (all examples here); larger designs, up to 20
  variables, are mapped with a verified structural BDD fallback and clearly
  reported as non-minimal (`mode: heuristic`, `optimal: false`).
- **Smaller than the textbook answers**: a 2-input XOR is 10 transistors
  (rather than the usual 12), a half adder is 14 (rather than 16), an inverter
  is 2 and a NAND gate is 4.
- **Sequential elements**: `next<rising>` / `next<falling>` synthesise
  master-slave edge-triggered flip-flops, and `latch<high>` / `latch<low>`
  synthesise level-sensitive transparent latches, around minimal next-state
  logic that shares one clock inverter.
- **Assumptions and assertions**: `assume:` marks input/state combinations the
  environment never presents (they become don't-cares for minimisation),
  `assert:` checks properties of the generated circuit such as complementary
  latch outputs. This makes conflict-free SR latches and one-hot input spaces
  directly expressible; violations are reported with a counterexample.
- **Self-verifying**: every generated netlist is simulated device by device
  against the specified truth table and edge behaviour before it is reported.
  A netlist that does not pass is never handed out.
- **One dependency-free Rust core** used three ways: native CLI, WebAssembly
  browser application, and packaged desktop/mobile apps.
- **Cross-platform**: Windows, macOS, Linux (glibc/musl), *BSD, Solaris,
  illumos, Android, iOS, HarmonyOS NEXT, WebAssembly — and any architecture
  Rust supports (`x86_64`, `aarch64`, `loongarch64`, `riscv64`, `powerpc64`,
  `s390x`, `sparc64`, ARM Cortex-M, ...).
- **IDE-style editor**: line numbers, syntax highlighting with automatic,
  Solarized, Monokai and high-contrast schemes, soft wrapping, comment
  continuation on Enter, automatic indentation, parenthesis completion, and
  configurable tab/font sizes. Preferences apply immediately, persist locally,
  and have sensible defaults (line numbers and highlighting on, wrapping off).
- **Vim mode and file workflows**: optional modal editing (normal, insert,
  visual) with counts and common motions/operators, toggled from the toolbar or
  Settings. Import a design from a local file or drag one onto the editor, and
  export the current source through the native save dialog (desktop) or the
  browser's save picker/download flow, using the original or a sensible default
  file name.
  Settings also includes an About swcirc page with version and license details.
- **Built-in tutorial**: a multi-page, fully offline guide that starts from a
  single inverter and covers expressions, shared outputs, registers vs latches,
  constraints and reading the generated netlist, translated into all 32
  languages.
- **Responsive, localised UI** for mouse, trackpad, touch, pen and keyboard,
  translated into 32 languages, fully offline.

## Repository layout

| Path | Contents |
| --- | --- |
| `crates/swcirc-core` | synthesis engine, netlist model, verification, reports (no external crates; `no_std` capable) |
| `crates/swcirc-cli` | native command line tool |
| `crates/swcirc-wasm` | `wasm32-unknown-unknown` build with a tiny C ABI |
| `web` | responsive browser UI (TypeScript, no runtime dependencies) |
| `app` | Tauri desktop/mobile shells and HarmonyOS NEXT application |
| `examples` | example design sources |
| `docs` | language reference, synthesis model, netlist format, platform guide |
| `scripts` | build and packaging helpers |

## Quick start

### Native CLI

```sh
cargo build --release -p swcirc-cli
./target/release/swcirc examples/full_adder.swcirc
./target/release/swcirc --format json examples/half_adder.swcirc
./target/release/swcirc --format spice examples/not.swcirc
```

Input can also come from `--expr` or standard input. `--effort exhaustive`
spends more time searching for a proof of minimality.

### Browser

```sh
./scripts/build-web.sh
python3 -m http.server -d web/dist 8000   # open http://localhost:8000
```

### Desktop and mobile packages

See [docs/platforms.md](docs/platforms.md). `scripts/build-desktop.sh` produces
the desktop bundle, `scripts/build-android.sh` an APK, `scripts/build-ios.sh` an
iOS application build and `scripts/build-harmony.sh` a HarmonyOS NEXT HAP.

## Design input

```
# Comments start with '#'.
port: X1, X2, CL, S, C;                  # every external pin
S = xor(xor(X1, X2), CL);                # combinational outputs
C = xor(and(X1, X2), and(xor(X1, X2), CL));

next<rising>(Y) = not(Y);                # rising-edge state update
latch<high>(Q)  = D;                     # transparent-high latch
```

Constraints are written as statements:

```
assume: ~(S & R);                        # environment guarantee
assert: Q ^ QN;                          # property the circuit must satisfy
```

Full language reference: [docs/input-language.md](docs/input-language.md).
Expressions can use the function form (`and`, `or`, `not`, `nand`, `nor`,
`xor`, `xnor`, `mux`, `buf`, constants `0`/`1`) or infix operators with the
usual precedence and parentheses: `~`/`!` (NOT), `&`/`&&`/`*` (AND), `^`
(XOR), `|`/`||`/`+` (OR). The two notations can be mixed. For example
`next<rising>(Q) = (~E & Q) | (E & D);` is the same as
`next<rising>(Q) = or(and(not(E), Q), and(E, D));`.

The theme button in the header offers Automatic (follow the operating system),
Light and Dark; the same choice is available in Settings. The gear button opens
IDE-style editor preferences: line numbers, syntax highlighting with
Automatic/Solarized/Monokai/High-contrast schemes, word wrap, comment
continuation, auto indent, parenthesis completion, and tab/font size. Every
option applies immediately and is remembered on the device; see
[docs/editor-settings.md](docs/editor-settings.md).

![Editor settings dialog showing Vim mode and editor behaviour options](docs/images/settings.png)

## How it works

1. Parse the equations and constraints, and evaluate every output and
   next-state function over all input/state combinations (bit-parallel truth
   tables). `assume` constraints define the care set; rows outside it become
   don't-cares.
2. Search for the cheapest network of static complementary CMOS gates — a
   best-first search for a good upper bound, then an exact uniform-cost search
   with a tight cost ceiling to prove minimality where the budget allows. The
   exact engine is limited to four input/state variables; designs with 5-20
   variables are mapped with a structural BDD/multiplexer fallback that is
   verified but not minimal. Verification only checks legal input/state rows
   and fails with a counterexample if an `assert` property is violated or a
   legal trace reaches a state that violates an `assume` constraint.
3. Wrap sequential outputs in transmission-gate master-slave flip-flops or
   level-sensitive latches, sharing the clock inverter.
4. Emit the netlist (JSON, human-readable text, SPICE) and verify it with a
   switch-level simulator before handing it over.

Model, guarantees and limits: [docs/synthesis.md](docs/synthesis.md).
Netlist schema: [docs/netlist-format.md](docs/netlist-format.md).
Architecture: [docs/architecture.md](docs/architecture.md).

## Building and testing

Requirements for all targets are listed in [docs/platforms.md](docs/platforms.md).
The core engine has no dependencies outside the Rust toolchain.

```sh
cargo test --workspace          # engine, CLI and integration tests
./scripts/build-wasm.sh         # WebAssembly engine
./scripts/build-web.sh          # complete static web application
node scripts/check-i18n.mjs     # translation consistency
```

## Project status

| Item | Status |
| --- | --- |
| Rust CLI (native, any supported target) | working; cross-compiles for `aarch64`/`riscv64` Linux, FreeBSD, Apple silicon, WASI and more |
| WASM engine + browser UI (32 languages) | working; verified in a real browser (schematic, tables, exports, errors, all example designs) |
| Tauri desktop app | macOS `.app` bundle builds and embeds the real frontend; Windows/Linux bundles are built by CI |
| Android project | builds an installable debug APK; release signing needs your keystore |
| iOS project | included; building an `.ipa` requires an Apple signing profile, which is intentionally not shipped |
| HarmonyOS NEXT project | unsigned `.hap` with the inline engine builds and is verified; signing needs a local profile |
| CI workflows | included (Rust, WebAssembly, web, cross targets, desktop bundles, Android, iOS) |

Verified build artifacts from the reference environment:

- `app/src-tauri/target/release/bundle/macos/swcirc.app` — desktop application
  with the real engine embedded;
- `dist/swcirc-0.1.0-app-universal-debug.apk` — installable debug Android
  package (release variants need your own signing keystore);
- `dist/swcirc-0.1.0-entry-default-unsigned.hap` — HarmonyOS NEXT package
  (installable after signing with your own profile);
- `web/dist` — complete static browser application, and
  `web/dist-standalone` — the same application with the engine inlined as
  base64 for WebViews that cannot fetch a separate module.

## License

MIT. See [LICENSE](LICENSE).
