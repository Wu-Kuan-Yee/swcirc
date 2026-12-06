//! swcirc synthesis engine.
//!
//! The crate is `no_std` compatible (it only requires `alloc`); enable the
//! default `std` feature for the native command line tool and the
//! WebAssembly build.
#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]

extern crate alloc;

/// Engine version, taken from the package metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
