//! Placement rules: score of each host based on its free resources.
//!
//! See flows `probe-and-hosts.md` (score) and `up.md` (placement rules).

use serde::{Deserialize, Serialize};

use crate::host::{HostMetrics, HostReport};

/// Weight of each resource in the score (they add up to 1.0).
const WEIGHT_MEMORY: f64 = 0.6;
const WEIGHT_CPU: f64 = 0.3;
const WEIGHT_DISK: f64 = 0.1;

/// Placement parameters (`[placement]` section of `softflow.toml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlacementPolicy {
    /// Below this available RAM, the host gets a score of 0.
    pub min_free_mem_mb: u64,
    /// If the local host has at least this score, it is preferred even if another one scores higher.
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

/// Score from 0 to 100 of a host: 60 % available RAM, 30 % free CPU, 10 % free disk.
#[must_use]
pub fn score(metrics: &HostMetrics, policy: &PlacementPolicy) -> u8 {
    let available_mb = metrics.memory.effective_available_mb();
    if available_mb < policy.min_free_mem_mb {
        return 0;
    }
    let memory = ratio(available_mb, metrics.memory.total_mb);
    let cpu = (100.0 - f64::from(metrics.cpu.usage_pct)).clamp(0.0, 100.0) / 100.0;
    let disk = ratio(metrics.disk.available_gb, metrics.disk.total_gb);

    let weighted = WEIGHT_MEMORY * memory + WEIGHT_CPU * cpu + WEIGHT_DISK * disk;
    to_percent(weighted)
}

/// Where `sf up` starts a stack and why (flow `up.md`, "Placement rules").
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Placement {
    pub host: String,
    pub reason: PlacementReason,
}

/// Why a host was chosen. Serialized with a `kind` tag for agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlacementReason {
    /// `--on <host>`.
    Explicit,
    /// The stack already runs there; `sf up` updates it in place.
    AlreadyRunning,
    /// `[projects.<name>] pin` in the config.
    Pinned,
    /// The stack can only run on the local host.
    HostTied { constraints: Vec<String> },
    /// It bind-mounts code and Mutagen is not installed, so it cannot be synced elsewhere.
    SyncUnavailable,
    /// The local host has room: staying avoids syncing code and tunneling ports.
    LocalPreferred { local_score: u8, threshold: u8 },
    /// Highest score among the hosts that answered.
    BestScore { score: u8, local_score: u8 },
}

impl std::fmt::Display for PlacementReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Explicit => f.write_str("chosen with --on"),
            Self::AlreadyRunning => f.write_str("already running there"),
            Self::Pinned => f.write_str("pinned in softflow.toml"),
            Self::HostTied { constraints } => {
                write!(f, "tied to the local host ({})", constraints.join("; "))
            }
            Self::SyncUnavailable => {
                f.write_str("it bind-mounts code and mutagen is not installed to sync it elsewhere")
            }
            Self::LocalPreferred {
                local_score,
                threshold,
            } => write!(
                f,
                "the local host has room (score {local_score} >= prefer_local_above {threshold})"
            ),
            Self::BestScore { score, local_score } => {
                write!(f, "highest score ({score}; local host {local_score})")
            }
        }
    }
}

/// What is known about a stack before looking at host metrics.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlacementRequest {
    /// `--on <host>`.
    pub explicit: Option<String>,
    /// Host where the project already runs.
    pub running_on: Option<String>,
    /// `pin` of the project in the config.
    pub pinned: Option<String>,
    /// Reasons the stack is tied to the local host (empty if none).
    pub tied: Vec<String>,
    /// The stack needs code sync to run elsewhere and Mutagen is missing.
    pub sync_unavailable: bool,
}

/// Rules 1–4 of the flow, decided without metrics. `None` means "choose by score".
#[must_use]
pub fn fixed_choice(local: &str, request: &PlacementRequest) -> Option<Placement> {
    let at = |host: &str, reason| {
        Some(Placement {
            host: host.to_owned(),
            reason,
        })
    };
    if let Some(host) = &request.explicit {
        return at(host, PlacementReason::Explicit);
    }
    if let Some(host) = &request.running_on {
        return at(host, PlacementReason::AlreadyRunning);
    }
    if let Some(host) = &request.pinned {
        return at(host, PlacementReason::Pinned);
    }
    if !request.tied.is_empty() {
        return at(
            local,
            PlacementReason::HostTied {
                constraints: request.tied.clone(),
            },
        );
    }
    if request.sync_unavailable {
        return at(local, PlacementReason::SyncUnavailable);
    }
    None
}

/// Rule 5: the local host if it has room, otherwise the best-scoring host that answered.
/// Ties keep the local host, then config order.
#[must_use]
pub fn by_score(local: &str, reports: &[HostReport], policy: &PlacementPolicy) -> Placement {
    let score_of = |report: &HostReport| match report {
        HostReport::Available { score, .. } => Some(*score),
        HostReport::Unavailable { .. } => None,
    };
    let local_score = reports
        .iter()
        .find(|report| report.name() == local)
        .and_then(score_of)
        .unwrap_or(0);
    if local_score >= policy.prefer_local_above {
        return Placement {
            host: local.to_owned(),
            reason: PlacementReason::LocalPreferred {
                local_score,
                threshold: policy.prefer_local_above,
            },
        };
    }
    let mut best = (local, local_score);
    for report in reports {
        if let Some(score) = score_of(report)
            && score > best.1
        {
            best = (report.name(), score);
        }
    }
    Placement {
        host: best.0.to_owned(),
        reason: PlacementReason::BestScore {
            score: best.1,
            local_score,
        },
    }
}

/// `part / total` clamped to 0..=1; 0 if the total is 0.
#[allow(clippy::cast_precision_loss)] // MB and GB of a machine fit comfortably in an f64
fn ratio(part: u64, total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    (part as f64 / total as f64).clamp(0.0, 1.0)
}

/// Converts 0..=1 to 0..=100.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to 0..=100 beforehand
fn to_percent(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 100.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{CpuMetrics, DiskMetrics, MemoryMetrics, WindowsMemory};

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
                windows: None,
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
        // 50 % RAM free (30), 50 % CPU free (15), 50 % disk free (5) = 50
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
    fn wsl_host_is_limited_by_windows_free_memory() {
        let policy = PlacementPolicy::default();
        let mut m = metrics(0.0, 16_000, 100);
        m.memory.windows = Some(WindowsMemory {
            total_mb: 32_000,
            available_mb: 4000,
        });
        // 25 % RAM (15) + 100 % CPU (30) + 100 % disk (10) = 55
        assert_eq!(score(&m, &policy), 55);
        m.memory.windows = Some(WindowsMemory {
            total_mb: 32_000,
            available_mb: 1000,
        });
        assert_eq!(score(&m, &policy), 0);
    }

    #[test]
    fn handles_inconsistent_metrics() {
        let mut m = metrics(150.0, 16_000, 100);
        m.memory.total_mb = 0;
        m.disk.total_gb = 0;
        assert_eq!(score(&m, &PlacementPolicy::default()), 0);
    }

    fn available(name: &str, score: u8) -> HostReport {
        HostReport::Available {
            name: name.into(),
            score,
            metrics: metrics(0.0, 16_000, 100),
        }
    }

    fn down(name: &str) -> HostReport {
        HostReport::Unavailable {
            name: name.into(),
            reason: "timeout".into(),
        }
    }

    #[test]
    fn fixed_rules_apply_in_order() {
        let all = PlacementRequest {
            explicit: Some("gamma".into()),
            running_on: Some("beta".into()),
            pinned: Some("delta".into()),
            tied: vec!["db uses network_mode: host".into()],
            sync_unavailable: true,
        };
        let host = |request: &PlacementRequest| fixed_choice("alpha", request).map(|p| p.host);
        assert_eq!(host(&all).as_deref(), Some("gamma"));
        let request = PlacementRequest {
            explicit: None,
            ..all
        };
        assert_eq!(host(&request).as_deref(), Some("beta"));
        let request = PlacementRequest {
            running_on: None,
            ..request
        };
        assert_eq!(host(&request).as_deref(), Some("delta"));
        let request = PlacementRequest {
            pinned: None,
            ..request
        };
        let tied = fixed_choice("alpha", &request).unwrap();
        assert_eq!(tied.host, "alpha");
        assert!(matches!(tied.reason, PlacementReason::HostTied { .. }));
        let request = PlacementRequest {
            tied: vec![],
            ..request
        };
        assert_eq!(
            fixed_choice("alpha", &request).unwrap().reason,
            PlacementReason::SyncUnavailable
        );
        assert_eq!(fixed_choice("alpha", &PlacementRequest::default()), None);
    }

    #[test]
    fn stays_local_when_it_has_room() {
        let placement = by_score(
            "alpha",
            &[available("alpha", 40), available("beta", 95)],
            &PlacementPolicy::default(),
        );
        assert_eq!(placement.host, "alpha");
        assert_eq!(
            placement.reason,
            PlacementReason::LocalPreferred {
                local_score: 40,
                threshold: 40
            }
        );
    }

    #[test]
    fn goes_to_the_best_host_when_local_is_busy() {
        let placement = by_score(
            "alpha",
            &[
                available("alpha", 20),
                down("gamma"),
                available("beta", 90),
                available("delta", 90),
            ],
            &PlacementPolicy::default(),
        );
        assert_eq!(placement.host, "beta");
        assert_eq!(
            placement.reason,
            PlacementReason::BestScore {
                score: 90,
                local_score: 20
            }
        );
    }

    #[test]
    fn stays_local_when_no_other_host_is_better() {
        let placement = by_score(
            "alpha",
            &[available("alpha", 10), available("beta", 10), down("gamma")],
            &PlacementPolicy::default(),
        );
        assert_eq!(placement.host, "alpha");
    }

    #[test]
    fn reason_serializes_with_a_kind_tag() {
        let json = serde_json::to_string(&PlacementReason::BestScore {
            score: 90,
            local_score: 20,
        })
        .unwrap();
        assert_eq!(json, r#"{"kind":"best_score","score":90,"local_score":20}"#);
    }

    #[test]
    fn policy_parses_with_defaults() {
        let policy: PlacementPolicy =
            serde_json::from_str(r#"{"min_free_mem_mb": 1024}"#).expect("policy JSON");
        assert_eq!(policy.min_free_mem_mb, 1024);
        assert_eq!(policy.prefer_local_above, 40);
    }
}
