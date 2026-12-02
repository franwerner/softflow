//! Ports (hexagonal architecture): what the domain needs from the outside world.
//!
//! Implementations live in `crates/softflow/src/adapters/`.

use std::error::Error;
use std::future::Future;

use crate::host::HostMetrics;

/// Gets the metrics of a host, local or remote (ADR 0009).
pub trait HostProbe {
    type Error: Error + Send + Sync + 'static;

    fn probe(&self) -> impl Future<Output = Result<HostMetrics, Self::Error>> + Send;
}
