//! swcirc synthesis engine.
//!
//! Turns Boolean design equations into a static complementary CMOS
//! transistor netlist. The crate only requires `alloc`, so it can be built for
//! `no_std` targets as well; the default `std` feature is used by the native
//! command line tool and the WebAssembly build.
//!
//! The main entry points are [`design::compile`], which parses and evaluates a
//! design description, and the synthesis and report modules, which turn the
//! evaluated functions into a netlist.
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod ast;
pub mod collections;
pub mod design;
pub mod error;
pub mod json;
pub mod lexer;
pub mod netlist;
pub mod parser;
pub mod report;
pub mod run;
pub mod spnet;
pub mod structural;
pub mod synth;
pub mod truth;
pub mod verify;

/// Engine version, taken from the package metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
