//! Reglas de ubicación: puntaje de cada host según sus recursos libres.
//!
//! Ver flujos `probe-and-hosts.md` (puntaje) y `up.md` (reglas de ubicación).

use serde::{Deserialize, Serialize};

use crate::host::HostMetrics;

/// Peso de cada recurso en el puntaje (suman 1.0).
const WEIGHT_MEMORY: f64 = 0.6;
const WEIGHT_CPU: f64 = 0.3;
const WEIGHT_DISK: f64 = 0.1;

/// Parámetros de ubicación (sección `[placement]` de `softflow.toml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlacementPolicy {
    /// Por debajo de esta RAM disponible, el host recibe puntaje 0.
    pub min_free_mem_mb: u64,
    /// Si el host local tiene al menos este puntaje, se prefiere aunque otro tenga más.
    pub prefer_local_above: u8,
}

impl Default for PlacementPolicy {
    fn default() -> Self {
        Self {
            min_free_mem_mb: 2048,
            prefer_local_above: 40,
        }
    }
}

/// Puntaje de 0 a 100 de un host: 60 % RAM disponible, 30 % CPU libre, 10 % disco libre.
#[must_use]
pub fn score(metrics: &HostMetrics, policy: &PlacementPolicy) -> u8 {
    if metrics.memory.available_mb < policy.min_free_mem_mb {
        return 0;
    }
    let memory = ratio(metrics.memory.available_mb, metrics.memory.total_mb);
    let cpu = (100.0 - f64::from(metrics.cpu.usage_pct)).clamp(0.0, 100.0) / 100.0;
    let disk = ratio(metrics.disk.available_gb, metrics.disk.total_gb);

    let weighted = WEIGHT_MEMORY * memory + WEIGHT_CPU * cpu + WEIGHT_DISK * disk;
    to_percent(weighted)
}

/// `part / total` acotado a 0..=1; 0 si el total es 0.
#[allow(clippy::cast_precision_loss)] // MB y GB de una máquina entran de sobra en un f64
fn ratio(part: u64, total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    (part as f64 / total as f64).clamp(0.0, 1.0)
}

/// Convierte 0..=1 a 0..=100.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // acotado a 0..=100 antes
fn to_percent(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 100.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{CpuMetrics, DiskMetrics, MemoryMetrics};

    fn metrics(cpu_pct: f32, mem_available_mb: u64, disk_available_gb: u64) -> HostMetrics {
        HostMetrics {
            schema_version: crate::SCHEMA_VERSION,
            hostname: "test".into(),
            cpu: CpuMetrics {
                cores: 8,
                usage_pct: cpu_pct,
                load_1m: 1.0,
            },
            memory: MemoryMetrics {
                total_mb: 16_000,
                available_mb: mem_available_mb,
            },
            disk: DiskMetrics {
                path: "/home".into(),
                total_gb: 100,
                available_gb: disk_available_gb,
            },
            containers_running: Some(0),
            softflow_version: "0.0.0".into(),
        }
    }

    #[test]
    fn idle_host_scores_100() {
        assert_eq!(
            score(&metrics(0.0, 16_000, 100), &PlacementPolicy::default()),
            100
        );
    }

    #[test]
    fn below_min_free_memory_scores_0() {
        let policy = PlacementPolicy {
            min_free_mem_mb: 4096,
            ..PlacementPolicy::default()
        };
        assert_eq!(score(&metrics(0.0, 4000, 100), &policy), 0);
    }

    #[test]
    fn weights_memory_cpu_and_disk() {
        // RAM 50 % libre (30), CPU 50 % libre (15), disco 50 % libre (5) = 50
        assert_eq!(
            score(&metrics(50.0, 8000, 50), &PlacementPolicy::default()),
            50
        );
    }

    #[test]
    fn more_free_memory_beats_less() {
        let policy = PlacementPolicy::default();
        let busy = score(&metrics(40.0, 3000, 50), &policy);
        let free = score(&metrics(40.0, 12_000, 50), &policy);
        assert!(free > busy, "free={free} busy={busy}");
    }

    #[test]
    fn handles_inconsistent_metrics() {
        let mut m = metrics(150.0, 16_000, 100);
        m.memory.total_mb = 0;
        m.disk.total_gb = 0;
        assert_eq!(score(&m, &PlacementPolicy::default()), 0);
    }

    #[test]
    fn policy_parses_with_defaults() {
        let policy: PlacementPolicy =
            serde_json::from_str(r#"{"min_free_mem_mb": 1024}"#).expect("policy JSON");
        assert_eq!(policy.min_free_mem_mb, 1024);
        assert_eq!(policy.prefer_local_above, 40);
    }
}
