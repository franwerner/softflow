//! Adaptadores: implementaciones de los puertos de `softflow_core::ports` que hablan con el
//! mundo exterior llamando a CLIs (ADR 0003).

pub mod docker;
pub mod metrics;
pub mod ssh;
