//! Modelo de un host: sus métricas y el resultado de consultarlo.
//!
//! [`HostMetrics`] es el contrato JSON de `sf probe --json` (flujo `probe-and-hosts.md`).

use serde::{Deserialize, Serialize};

/// Métricas de una máquina en un momento dado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostMetrics {
    pub schema_version: u32,
    pub hostname: String,
    pub cpu: CpuMetrics,
    pub memory: MemoryMetrics,
    pub disk: DiskMetrics,
    /// `None` si no se pudo consultar Docker.
    pub containers_running: Option<u32>,
    pub softflow_version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CpuMetrics {
    pub cores: u32,
    /// Uso global de CPU, de 0 a 100.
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
    /// Punto de montaje medido (el que contiene la carpeta de proyectos).
    pub path: String,
    pub total_gb: u64,
    pub available_gb: u64,
}

/// Resultado de consultar un host configurado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum HostReport {
    Available {
        name: String,
        /// Puntaje de 0 a 100; más alto = más libre (ver [`crate::placement::score`]).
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
