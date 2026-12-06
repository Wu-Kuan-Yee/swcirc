# swcirc WebAssembly ABI

`crates/swcirc-wasm` builds a `wasm32-unknown-unknown` module with a flat C ABI
and **no imports** — it can be loaded by a browser, Node.js, an embedded
JavaScript engine, or a native host without any glue library. All strings are
UTF-8; all pointers are offsets into the module's exported `memory`.

## Build

```sh
./scripts/build-wasm.sh
# writes web/public/swcirc.wasm
```

## Exports

| Export | Signature | Description |
| --- | --- | --- |
| `memory` | `WebAssembly.Memory` | linear memory |
| `swcirc_alloc` | `(len: u32) -> u32` | allocate `len` bytes, returns pointer (0 on failure) |
| `swcirc_dealloc` | `(ptr: u32, len: u32)` | release an allocation |
| `swcirc_run` | `(srcPtr: u32, srcLen: u32, options: u32) -> u32` | synthesise, returns status (0 = ok, 1 = invalid design, 2 = internal error) |
| `swcirc_result_ptr` | `() -> u32` | pointer to the UTF-8 JSON result of the last run |
| `swcirc_result_len` | `() -> u32` | byte length of the JSON result |
| `swcirc_version_ptr` | `() -> u32` | pointer to a UTF-8 version string |
| `swcirc_version_len` | `() -> u32` | length of the version string |

`swcirc_run` never traps for invalid input; it returns a JSON object with
`"ok": false` and an `error` object (see [netlist-format.md](netlist-format.md)).
The engine does not read a clock in WebAssembly builds, so `stats.search.elapsedMs`
is reported as `0` there; the host can time the call itself.
The result buffer is owned by the module and remains valid until the next call
to `swcirc_run`, `swcirc_alloc` or `swcirc_dealloc`; copy it if you need to keep
it.

## Options bits

| Bits | Meaning |
| --- | --- |
| 0-1 | search effort: `0` fast, `1` balanced (default), `2` exhaustive |
| 2 | reserved, must be zero |
| 3 | set to skip the built-in switch-level verification |
| 4-31 | reserved, must be zero |

Bits that are reserved must be passed as zero; the module ignores their value
for forward compatibility.

## JavaScript loader

```js
const { instance } = await WebAssembly.instantiateStreaming(fetch("swcirc.wasm"));
const { exports: wasm } = instance;

function synthesize(source, effort = 1) {
  const bytes = new TextEncoder().encode(source);
  const ptr = wasm.swcirc_alloc(bytes.length);
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
  const status = wasm.swcirc_run(ptr, bytes.length, effort & 0x3);
  wasm.swcirc_dealloc(ptr, bytes.length);
  const outPtr = wasm.swcirc_result_ptr();
  const outLen = wasm.swcirc_result_len();
  const json = new TextDecoder().decode(
    new Uint8Array(wasm.memory.buffer, outPtr, outLen),
  );
  return { status, result: JSON.parse(json) };
}
```

Note (important for engines with moveable memories): always re-create typed
arrays from `wasm.memory.buffer` after calling into the module; never cache a
`Uint8Array` view across calls.

A hosting page can check availability with `WebAssembly.validate` or by
catching instantiation errors and showing a graceful fallback message.

## Versioning

The ABI above is version 1. `swcirc_version_*` reports the engine version
(`CARGO_PKG_VERSION`), which follows semantic versioning. Any incompatible
change to exported names, the options word or the JSON result layout bumps the
major version. The JSON result format is documented separately and is
extensible: consumers must ignore unknown fields.
