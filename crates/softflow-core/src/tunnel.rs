//! SSH tunnels that make stacks running on other hosts reachable on `localhost`
//! (ADR 0007, flow `tunnels.md`). Pure planning logic; the daemon runs the processes.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use serde::{Deserialize, Serialize};

use crate::stack::StackStatus;

/// One forwarded port: `localhost:<port>` → `<host>:<port>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TunnelSpec {
    pub port: u16,
    pub host: String,
    pub project: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TunnelState {
    /// The `ssh` process was just started.
    Starting,
    /// The `ssh` process has been running for a few seconds: the port is forwarded.
    Active,
    /// The `ssh` process exited; it is retried with backoff.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TunnelStatus {
    #[serde(flatten)]
    pub spec: TunnelSpec,
    pub state: TunnelState,
    /// Why the tunnel failed (last line of `ssh`'s stderr).
    pub reason: Option<String>,
}

/// Tunnels the local host needs: one per published port of every stack that runs on
/// another host and was started from this one (`softflow.origin`).
///
/// Returns `(tunnels, conflicts)`: when two stacks publish the same port, the first one
/// (stacks are sorted by project) gets the tunnel and the others are conflicts.
#[must_use]
pub fn desired_tunnels(
    local_host: &str,
    stacks: &[StackStatus],
) -> (Vec<TunnelSpec>, Vec<TunnelSpec>) {
    let mut by_port: BTreeMap<u16, TunnelSpec> = BTreeMap::new();
    let mut conflicts = Vec::new();
    let remote_from_here = stacks
        .iter()
        .filter(|stack| stack.host != local_host && stack.origin.as_deref() == Some(local_host));
    for stack in remote_from_here {
        for &port in &stack.ports {
            let spec = TunnelSpec {
                port,
                host: stack.host.clone(),
                project: stack.project.clone(),
            };
            match by_port.entry(port) {
                Entry::Vacant(slot) => {
                    slot.insert(spec);
                }
                Entry::Occupied(_) => conflicts.push(spec),
            }
        }
    }
    (by_port.into_values().collect(), conflicts)
}

/// Tunnels to open and to close so the running set matches the desired one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TunnelChanges {
    pub open: Vec<TunnelSpec>,
    pub close: Vec<TunnelSpec>,
}

#[must_use]
pub fn plan_changes(desired: &[TunnelSpec], running: &[TunnelSpec]) -> TunnelChanges {
    TunnelChanges {
        open: desired
            .iter()
            .filter(|spec| !running.contains(spec))
            .cloned()
            .collect(),
        close: running
            .iter()
            .filter(|spec| !desired.contains(spec))
            .cloned()
            .collect(),
    }
}

/// Seconds to wait before retrying a tunnel that failed `failures` times in a row:
/// 1, 2, 4, 8, 16, then 30.
#[must_use]
pub fn retry_delay_secs(failures: u32) -> u64 {
    if failures == 0 {
        return 0;
    }
    (1_u64 << (failures - 1).min(5)).min(30)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn stack(project: &str, host: &str, origin: &str, ports: &[u16]) -> StackStatus {
        StackStatus {
            project: project.into(),
            host: host.into(),
            origin: Some(origin.into()),
            path: None,
            running: 1,
            total: 1,
            ports: ports.iter().copied().collect::<BTreeSet<_>>(),
        }
    }

    fn spec(port: u16, host: &str, project: &str) -> TunnelSpec {
        TunnelSpec {
            port,
            host: host.into(),
            project: project.into(),
        }
    }

    #[test]
    fn only_remote_stacks_started_from_here_need_tunnels() {
        let stacks = [
            stack("a", "beta", "alpha", &[5432, 8000]),
            stack("b", "alpha", "alpha", &[3000]),
            stack("c", "beta", "gamma", &[9000]),
        ];
        let (tunnels, conflicts) = desired_tunnels("alpha", &stacks);
        assert_eq!(
            tunnels,
            vec![spec(5432, "beta", "a"), spec(8000, "beta", "a")]
        );
        assert_eq!(conflicts, Vec::<TunnelSpec>::new());
    }

    #[test]
    fn same_port_on_two_stacks_is_a_conflict() {
        let stacks = [
            stack("a", "beta", "alpha", &[5432]),
            stack("b", "gamma", "alpha", &[5432]),
        ];
        let (tunnels, conflicts) = desired_tunnels("alpha", &stacks);
        assert_eq!(tunnels, vec![spec(5432, "beta", "a")]);
        assert_eq!(conflicts, vec![spec(5432, "gamma", "b")]);
    }

    #[test]
    fn plans_opens_and_closes() {
        let changes = plan_changes(
            &[spec(1, "beta", "a"), spec(2, "beta", "a")],
            &[spec(2, "beta", "a"), spec(3, "beta", "old")],
        );
        assert_eq!(changes.open, vec![spec(1, "beta", "a")]);
        assert_eq!(changes.close, vec![spec(3, "beta", "old")]);
    }

    #[test]
    fn retry_delay_grows_and_caps() {
        let delays: Vec<u64> = (0..8).map(retry_delay_secs).collect();
        assert_eq!(delays, vec![0, 1, 2, 4, 8, 16, 30, 30]);
    }
}
