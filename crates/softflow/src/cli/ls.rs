//! `sf ls`: which stack runs on which host, rebuilt from Docker labels (flow `ls.md`,
//! ADR 0004), plus the state of its tunnels to `localhost` (ADR 0007).

use std::path::Path;

use serde::Serialize;
use softflow_core::SCHEMA_VERSION;
use softflow_core::stack::StackStatus;
use softflow_core::tunnel::{TunnelState, TunnelStatus};

use super::output::print_json;
use crate::config::Config;
use crate::daemon::client;
use crate::daemon::protocol::Request;
use crate::inventory::{self, HostError};

/// State of a stack's tunnels, as shown by `sf ls`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum TunnelSummary {
    /// Every published port is forwarded to localhost.
    Active,
    /// Some tunnel was just started.
    Starting,
    /// Some tunnel failed (see `sf up` warnings or the daemon log).
    Failed,
    /// The daemon has no tunnel for some port yet (it reconciles every 10 s).
    Missing,
    /// `sf daemon` is not running.
    NoDaemon,
}

impl TunnelSummary {
    fn label(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Starting => "starting",
            Self::Failed => "failed",
            Self::Missing => "missing",
            Self::NoDaemon => "no daemon",
        }
    }
}

#[derive(Debug, Serialize)]
struct LsStack {
    #[serde(flatten)]
    stack: StackStatus,
    /// `null` for stacks on the local host or started from another host.
    tunnel: Option<TunnelSummary>,
}

#[derive(Debug, Serialize)]
struct LsOutput {
    schema_version: u32,
    stacks: Vec<LsStack>,
    /// Hosts that could not be queried.
    errors: Vec<HostError>,
}

pub async fn run(json: bool, config_path: Option<&Path>) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let local = config.local_host().name.clone();
    let (stacks, errors) = inventory::collect(&config).await?;

    let needs_tunnels =
        |stack: &StackStatus| stack.host != local && stack.origin.as_deref() == Some(&local);
    let daemon = if stacks
        .iter()
        .any(|stack| needs_tunnels(stack) && !stack.ports.is_empty())
    {
        client::request(Request::Status).await.ok()
    } else {
        None
    };
    let stacks: Vec<LsStack> = stacks
        .into_iter()
        .map(|stack| {
            let tunnel = (needs_tunnels(&stack) && !stack.ports.is_empty())
                .then(|| summarize(&stack, daemon.as_ref().map(|d| d.tunnels.as_slice())));
            LsStack { stack, tunnel }
        })
        .collect();

    if json {
        return print_json(&LsOutput {
            schema_version: SCHEMA_VERSION,
            stacks,
            errors,
        });
    }

    if stacks.is_empty() {
        println!("No stacks managed by softflow.");
    } else {
        println!(
            "{:<28} {:<12} {:>9}  {:<24} {:<8} TUNNEL",
            "PROJECT", "HOST", "SERVICES", "PORTS", "ORIGIN"
        );
        for LsStack { stack, tunnel } in &stacks {
            let ports = stack
                .ports
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            println!(
                "{:<28} {:<12} {:>9}  {:<24} {:<8} {}",
                stack.project,
                stack.host,
                format!("{}/{}", stack.running, stack.total),
                if ports.is_empty() { "-" } else { &ports },
                stack.origin.as_deref().unwrap_or("-"),
                tunnel.map_or("-", TunnelSummary::label),
            );
        }
    }
    for error in &errors {
        eprintln!("warning: cannot query {}: {}", error.host, error.reason);
    }
    Ok(())
}

/// Worst state among the tunnels of a stack's ports.
fn summarize(stack: &StackStatus, tunnels: Option<&[TunnelStatus]>) -> TunnelSummary {
    let Some(tunnels) = tunnels else {
        return TunnelSummary::NoDaemon;
    };
    let mut summary = TunnelSummary::Active;
    for port in &stack.ports {
        let state = tunnels
            .iter()
            .find(|t| t.spec.port == *port && t.spec.project == stack.project)
            .map(|t| t.state);
        summary = match (summary, state) {
            (TunnelSummary::Failed, _) | (_, Some(TunnelState::Failed)) => TunnelSummary::Failed,
            (TunnelSummary::Missing, _) | (_, None) => TunnelSummary::Missing,
            (TunnelSummary::Starting, _) | (_, Some(TunnelState::Starting)) => {
                TunnelSummary::Starting
            }
            _ => TunnelSummary::Active,
        };
    }
    summary
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use softflow_core::tunnel::TunnelSpec;

    use super::*;

    fn stack(ports: &[u16]) -> StackStatus {
        StackStatus {
            project: "p".into(),
            host: "beta".into(),
            origin: Some("alpha".into()),
            path: None,
            running: 1,
            total: 1,
            ports: ports.iter().copied().collect::<BTreeSet<_>>(),
        }
    }

    fn tunnel(port: u16, state: TunnelState) -> TunnelStatus {
        TunnelStatus {
            spec: TunnelSpec {
                port,
                host: "beta".into(),
                project: "p".into(),
            },
            state,
            reason: None,
        }
    }

    #[test]
    fn summary_is_the_worst_port_state() {
        let s = stack(&[1, 2]);
        assert_eq!(summarize(&s, None), TunnelSummary::NoDaemon);
        let all_active = [
            tunnel(1, TunnelState::Active),
            tunnel(2, TunnelState::Active),
        ];
        assert_eq!(summarize(&s, Some(&all_active)), TunnelSummary::Active);
        let one_missing = [tunnel(1, TunnelState::Active)];
        assert_eq!(summarize(&s, Some(&one_missing)), TunnelSummary::Missing);
        let one_failed = [
            tunnel(1, TunnelState::Failed),
            tunnel(2, TunnelState::Starting),
        ];
        assert_eq!(summarize(&s, Some(&one_failed)), TunnelSummary::Failed);
    }
}
