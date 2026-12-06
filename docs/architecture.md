# Architecture

`swcirc` is one synthesis engine with four faces: a native command line tool, a
WebAssembly module, a browser application, and packaged desktop/mobile apps.
The engine is written once in dependency-free Rust and compiled everywhere.

```
                    +----------------------+
  design source --> |  swcirc-core (Rust)  | --> netlist JSON / text / SPICE
                    +----------------------+
                       |         |        |
              +--------+   +-----+--+  +--+---------+
              | CLI    |   | WASM   |  | library    |
              | native |   | module |  | for hosts  |
              +--------+   +--------+  +------------+
                               |
                     +---------+----------+
                     | browser UI (web/)  |
                     +---------+----------+
                               |
                 +-------------+--------------+
                 | Tauri desktop / Android /  |
                 | iOS shell, HarmonyOS WebView|
                 +----------------------------+
```

## Crates

| Crate | Responsibility |
| --- | --- |
| `crates/swcirc-core` | everything: lexer, parser, name resolution, truth tables, exact and structural synthesis, netlist assembly, verification, report rendering |
| `crates/swcirc-cli` | argument parsing, file/stdin handling, exit codes, text/JSON/SPICE output |
| `crates/swcirc-wasm` | a small C ABI over the core; no imports, so any WebAssembly host can use it |

`swcirc-core` only needs `alloc` and can be built `no_std` (disable the default
`std` feature). The CLI and the WebAssembly module enable `std` for file I/O and
host integration.

## Data flow inside the engine

```
source text
   | lexer.rs           tokens
   | parser.rs          AST (ast.rs)
   | design.rs          resolved design + truth tables (truth.rs)
   v
target functions  --->  synth.rs        gate network (spnet.rs, collections.rs)
                             |  (5+ variables or exact budget exhausted)
                             +-->  structural.rs   shared BDD -> multiplexer network
                            |
                            v
                    netlist.rs          transistors + primitives (netlist.rs)
                            |
                            v
                    verify.rs           switch-level simulation
                            |
                            v
                    report.rs + json.rs  JSON, text netlist, SPICE
                            |
                    run.rs               ties it together
```

The important invariants are:

- **one representation of logic**: every output and next-state function is a
  truth table before synthesis starts;
- **one representation of structure**: every result is a flat transistor list
  with net ids; the primitive tree is only a view;
- **the verifier is independent of the synthesiser**: it simulates transistors,
  not gate functions, so a mistake in the gate builder shows up as a failed
  verification.

## Web application

`web/` is a static TypeScript application built with Vite. It has no runtime
dependencies: the engine is a WebAssembly module loaded next to the page, and
the UI is plain DOM code. All 32 translations are bundled as JSON and selected
at runtime. The layout is responsive from 320 px phones up to large desktop
windows and every control works with mouse, trackpad, touch, pen and keyboard.

The WASM module can also be inlined as base64
(`globalThis.__SWCIRC_WASM_BASE64__`), which is how the HarmonyOS and other
sandboxed WebView builds avoid `fetch` restrictions.

## Packaging

| Target | Entry point |
| --- | --- |
| desktop (Windows/macOS/Linux) | Tauri 2 shell in `app/src-tauri` |
| Android | Tauri 2 mobile project in `app/src-tauri/gen/android` |
| iOS/iPadOS | Tauri 2 mobile project in `app/src-tauri/gen/apple` |
| HarmonyOS NEXT | DevEco/ArkWeb project in `app/harmony` loading the standalone web build |
| Web | `web/dist` after `scripts/build-web.sh` |
| CLI | `cargo build --release -p swcirc-cli` |
| embedded / any host | `swcirc-core` as a library, or the WebAssembly module |

## Portability rules

- no external crates in the core or CLI;
- no platform-specific APIs outside `std` basics (files, time, process exit);
- deterministic behaviour: no randomness except the fixed-seed sampling used by
  the verifier, no time-based search limits inside the engine (time is measured
  by the caller);
- all paths in build scripts are derived from the script location, never from
  the current machine layout.
