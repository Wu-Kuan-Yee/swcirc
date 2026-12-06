# swcirc

**swcirc** turns Boolean design equations into a transistor-level CMOS circuit:
the smallest network of PMOS and NMOS transistors (plus its power/ground
connections) that implements the requested logic. You write the behaviour, it
draws the wiring.

```
port: X1, X2, S, C;
S = xor(X1, X2);
C = and(X1, X2);
```

```
17 transistors (8 PMOS + 9 NMOS)   <-- half adder, exact minimum in the model
```

Accept a combinational or sequential design description, get back a flat
netlist in which every transistor's gate, source, drain and bulk terminal is
named. There is no logic left in the answer: copy the connection table, wire
the parts and done.

## Highlights

- **Exact transistor minimisation** for static complementary CMOS, including
  series-parallel complex gates and shared sub-expressions across outputs.
- **Sequential elements**: `next<up>(Y)`, `next<down>(Y)`,
  `next<up_flat>(Y)`, `next<down_flat>(Y)` synthesise master-slave
  edge-triggered flip-flops and level-sensitive latches around minimal
  next-state logic.
- **Self-verifying**: every generated netlist is simulated at switch level
  against the specified truth table / edge behaviour before it is reported.
- **One dependency-free Rust core** used three ways: native CLI, WebAssembly
  browser application, and mobile/desktop packaged apps.
- **Truly cross-platform**: Windows, macOS, Linux (glibc/musl), *BSD, Solaris,
  illumos, Android, iOS, HarmonyOS NEXT, WebAssembly — and any architecture
  Rust supports (`x86_64`, `aarch64`, `loongarch64`, `riscv64`, `powerpc64`,
  `s390x`, `sparc64`, ARM Cortex-M, ...).
- **Responsive UI** that works with mouse, trackpad, touch, pen and keyboard,
  localised into 32 languages.

## Repository layout

| Path | Contents |
| --- | --- |
| `crates/swcirc-core` | synthesis engine, netlist model, verification, reports (no external crates, `no_std` capable) |
| `crates/swcirc-cli` | native command line tool |
| `crates/swcirc-wasm` | `wasm32-unknown-unknown` build with a tiny C ABI |
| `web` | responsive browser UI (TypeScript, no runtime dependencies) |
| `app` | Tauri desktop/mobile shells and HarmonyOS NEXT application |
| `examples` | example design sources |
| `docs` | language reference, netlist format, synthesis model, platform guide |
| `scripts` | build and packaging helpers |

## Quick start

### Native CLI

```sh
cargo build --release -p swcirc-cli
./target/release/swcirc examples/full_adder.swcirc
./target/release/swcirc --format json examples/half_adder.swcirc
```

### Browser

```sh
./scripts/build-web.sh
python3 -m http.server -d web/dist 8000   # then open http://localhost:8000
```

### Desktop and mobile packages

See [docs/platforms.md](docs/platforms.md). `scripts/build-desktop.sh` produces
the desktop bundle, `scripts/build-android.sh` an APK, `scripts/build-ios.sh`
an iOS application project build and `scripts/build-harmony.sh` a HarmonyOS
NEXT HAP.

## Design input

```
# One-line comments start with '#'.
port: X1, X2, CL, S, C;                  # every external pin
S = xor(xor(X1, X2), CL);                # combinational outputs
C = xor(and(X1, X2), and(xor(X1, X2), CL));

next<up>(Y) = not(Y);                    # edge-triggered state update
```

Full language reference: [docs/input-language.md](docs/input-language.md).

## How it works

1. Parse the equations and evaluate every output and next-state function over
   all input/state combinations (bit-parallel truth tables).
2. Search for the cheapest network of complementary CMOS gates. The search is
   exact within the static complementary CMOS model (series-parallel pull-up
   and pull-down networks, transistor count as cost) for small fan-in, and
   falls back to a BDD-based structural mapping for larger designs, reporting
   whether the answer is proven minimal.
3. Wrap sequential outputs in transmission-gate master-slave flip-flops or
   level-sensitive latches, sharing the clock inverter.
4. Emit the netlist (JSON, human-readable text, SPICE) and verify it with a
   switch-level simulator before handing it over.

Details: [docs/synthesis.md](docs/synthesis.md) and
[docs/netlist-format.md](docs/netlist-format.md).

## Building

Requirements for all targets are listed in [docs/platforms.md](docs/platforms.md).
The core engine has no dependencies outside the Rust toolchain.

```sh
cargo test --workspace          # engine tests
./scripts/build-wasm.sh         # web assembly engine
./scripts/build-web.sh          # complete static web application
```

## License

MIT. See [LICENSE](LICENSE).
