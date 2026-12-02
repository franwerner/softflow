//! Host model: its metrics and the result of querying it.
//!
//! [`HostMetrics`] is the JSON contract of `sf probe --json` (flow `probe-and-hosts.md`).

use serde::{Deserialize, Serialize};

/// Metrics of a machine at a given moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostMetrics {
    pub schema_version: u32,
    pub hostname: String,
    pub cpu: CpuMetrics,
    pub memory: MemoryMetrics,
    pub disk: DiskMetrics,
    /// `None` if Docker could not be queried.
    pub containers_running: Option<u32>,
    pub softflow_version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CpuMetrics {
    pub cores: u32,
    /// Overall CPU usage, from 0 to 100.
    pub usage_pct: f32,
    pub load_1m: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryMetrics {
    pub total_mb: u64,
    pub available_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiskMetrics {
    /// Measured mount point (the one that contains the projects folder).
    pub path: String,
    pub total_gb: u64,
    pub available_gb: u64,
}

/// Result of querying a configured host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum HostReport {
    Available {
        name: String,
        /// Score from 0 to 100; higher = more free (see [`crate::placement::score`]).
        score: u8,
        metrics: HostMetrics,
    },
    Unavailable {
        name: String,
        reason: String,
    },
}

impl HostReport {
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Available { name, .. } | Self::Unavailable { name, .. } => name,
        }
    }
}
