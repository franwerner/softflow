//! Softflow domain: host model, placement score and ports (traits).
//!
//! This crate does no I/O and only depends on `serde` and `thiserror` (ADR 0010).

#![deny(clippy::print_stdout, clippy::print_stderr)]

pub mod compose;
pub mod error;
pub mod host;
pub mod placement;
pub mod ports;
pub mod stack;
pub mod sync;
pub mod tunnel;

/// Schema version of the JSON outputs of `sf` (ADR 0011).
pub const SCHEMA_VERSION: u32 = 1;
