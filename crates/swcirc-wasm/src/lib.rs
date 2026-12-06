//! WebAssembly build of the swcirc synthesis engine.
//!
//! The module exports a tiny C ABI (see `docs/wasm-abi.md`) and has no imports,
//! so it can be instantiated by any WebAssembly host without glue libraries.

#![allow(unsafe_code)]

use std::vec::Vec;

use swcirc_core::run::{self, Options};
use swcirc_core::synth::Effort;

static mut RESULT_PTR: *mut u8 = core::ptr::null_mut();
static mut RESULT_LEN: usize = 0;
static mut RESULT_CAP: usize = 0;

fn store(bytes: Vec<u8>) {
    let mut bytes = bytes;
    let pointer = bytes.as_mut_ptr();
    let length = bytes.len();
    let capacity = bytes.capacity();
    core::mem::forget(bytes);
    // SAFETY: the module is single-threaded; WebAssembly has no threads here
    // and every export is called from the host's only execution context. The
    // previous result buffer is reclaimed with the same allocator.
    unsafe {
        if !RESULT_PTR.is_null() {
            drop(Vec::from_raw_parts(RESULT_PTR, RESULT_LEN, RESULT_CAP));
        }
        RESULT_PTR = pointer;
        RESULT_LEN = length;
        RESULT_CAP = capacity;
    }
}

/// Allocate `len` bytes and return a pointer to them.
///
/// The host writes UTF-8 data into this buffer and passes the pointer to
/// [`swcirc_run`].
#[no_mangle]
pub extern "C" fn swcirc_alloc(len: u32) -> u32 {
    let buffer = vec![0u8; len as usize];
    let boxed = buffer.into_boxed_slice();
    Box::into_raw(boxed) as *mut u8 as u32
}

/// Release a buffer previously returned by [`swcirc_alloc`].
///
/// # Safety
/// `ptr` and `len` must describe a live allocation from `swcirc_alloc`.
#[no_mangle]
pub unsafe extern "C" fn swcirc_dealloc(ptr: u32, len: u32) {
    if ptr == 0 {
        return;
    }
    let slice = std::ptr::slice_from_raw_parts_mut(ptr as *mut u8, len as usize);
    drop(Box::from_raw(slice));
}

/// Synthesise the UTF-8 design source in `[ptr, ptr+len)`.
///
/// Returns `0` on success and `1` when the design contains an error. The JSON
/// result (success or error report) is available through
/// [`swcirc_result_ptr`]/[`swcirc_result_len`].
#[no_mangle]
pub extern "C" fn swcirc_run(ptr: u32, len: u32, options: u32) -> u32 {
    if ptr == 0 {
        store(
            run::error_json(&swcirc_core::error::Error::internal(
                "null design source pointer",
            ))
            .into_bytes(),
        );
        return 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    let source = match std::str::from_utf8(bytes) {
        Ok(source) => source,
        Err(_) => {
            store(
                run::error_json(&swcirc_core::error::Error::internal(
                    "design source is not valid UTF-8",
                ))
                .into_bytes(),
            );
            return 1;
        }
    };
    let options = decode_options(options);
    match run::synthesize_design(source, &options) {
        Ok(circuit) => {
            // Elapsed time is measured by the host; the engine has no clock.
            let report = swcirc_core::report::build(&circuit, 0.0);
            store(report.json.into_bytes());
            0
        }
        Err(error) => {
            store(run::error_json(&error).into_bytes());
            1
        }
    }
}

fn decode_options(options: u32) -> Options {
    let effort = match options & 0b11 {
        0 => Effort::Fast,
        2 => Effort::Exhaustive,
        _ => Effort::Balanced,
    };
    Options {
        effort,
        verify: options & (1 << 3) == 0,
        ..Options::default()
    }
}

/// Pointer to the UTF-8 JSON result of the last [`swcirc_run`].
#[no_mangle]
pub extern "C" fn swcirc_result_ptr() -> u32 {
    unsafe { RESULT_PTR as u32 }
}

/// Byte length of the UTF-8 JSON result of the last [`swcirc_run`].
#[no_mangle]
pub extern "C" fn swcirc_result_len() -> u32 {
    unsafe { RESULT_LEN as u32 }
}

/// Pointer to the engine version string.
#[no_mangle]
pub extern "C" fn swcirc_version_ptr() -> u32 {
    swcirc_core::VERSION.as_ptr() as u32
}

/// Length of the engine version string.
#[no_mangle]
pub extern "C" fn swcirc_version_len() -> u32 {
    swcirc_core::VERSION.len() as u32
}
