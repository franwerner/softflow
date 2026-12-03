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
    /// Memory seen by this machine (on WSL2, the VM's).
    pub total_mb: u64,
    pub available_mb: u64,
    /// Set when this host is WSL2: memory of the Windows machine that runs the VM. The VM's
    /// own numbers miss what Windows apps use (ADR 0008).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows: Option<WindowsMemory>,
}

/// Physical memory of the Windows machine under a WSL2 host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsMemory {
    pub total_mb: u64,
    pub available_mb: u64,
}

impl MemoryMetrics {
    /// Memory a new stack can really use: on WSL2, the lower of the VM's free memory and
    /// Windows' free memory, since the VM only grows by taking memory from Windows.
    #[must_use]
    pub fn effective_available_mb(&self) -> u64 {
        self.windows.map_or(self.available_mb, |windows| {
            self.available_mb.min(windows.available_mb)
        })
    }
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
