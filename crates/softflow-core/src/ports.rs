//! Puertos (arquitectura hexagonal): lo que el dominio necesita del mundo exterior.
//!
//! Las implementaciones viven en `crates/softflow/src/adapters/`.

use std::error::Error;
use std::future::Future;

use crate::host::HostMetrics;

/// Obtiene las métricas de un host, local o remoto (ADR 0009).
pub trait HostProbe {
    type Error: Error + Send + Sync + 'static;

    fn probe(&self) -> impl Future<Output = Result<HostMetrics, Self::Error>> + Send;
}
