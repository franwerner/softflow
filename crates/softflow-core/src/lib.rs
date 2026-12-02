//! Dominio de Softflow: modelo de hosts, puntaje de ubicación y puertos (traits).
//!
//! Este crate no hace I/O y solo depende de `serde` y `thiserror` (ADR 0010).

#![deny(clippy::print_stdout, clippy::print_stderr)]

pub mod compose;
pub mod host;
pub mod placement;
pub mod ports;
pub mod stack;

/// Versión del esquema de las salidas JSON de `sf` (ADR 0011).
pub const SCHEMA_VERSION: u32 = 1;
