//! Adapters: implementations of the `softflow_core::ports` traits that talk to the outside
//! world by running CLIs (ADR 0003).

pub mod compose;
pub mod docker;
pub mod metrics;
pub mod mutagen;
pub mod ssh;
pub mod volumes;
