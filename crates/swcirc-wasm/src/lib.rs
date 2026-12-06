//! WebAssembly C ABI for the swcirc engine. See `docs/wasm-abi.md`.

/// Returns the engine version as a pointer/length pair through the result
/// buffer. A full implementation is added together with the engine.
#[no_mangle]
pub extern "C" fn swcirc_version_ptr() -> u32 {
    0
}

#[no_mangle]
pub extern "C" fn swcirc_version_len() -> u32 {
    0
}
