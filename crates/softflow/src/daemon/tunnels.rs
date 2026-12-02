//! Runs and supervises one `ssh -N -L` process per tunnel (ADR 0007).

use std::collections::BTreeMap;
use std::process::Stdio;
use std::time::{Duration, Instant};

use softflow_core::tunnel::{
    TunnelSpec, TunnelState, TunnelStatus, plan_changes, retry_delay_secs,
};
use tokio::io::AsyncReadExt;
use tokio::process::{Child, Command};

use crate::adapters::docker::last_line;

/// A tunnel counts as active once its `ssh` process survived this long
/// (`ExitOnForwardFailure` makes it exit quickly when the port cannot be forwarded).
const ACTIVE_AFTER: Duration = Duration::from_secs(2);

#[derive(Debug)]
struct Tunnel {
    spec: TunnelSpec,
    ssh_target: String,
    child: Option<Child>,
    started_at: Instant,
    state: TunnelState,
    reason: Option<String>,
    failures: u32,
    retry_at: Instant,
}

/// The tunnels this host keeps open, keyed by local port.
#[derive(Debug, Default)]
pub struct TunnelManager {
    tunnels: BTreeMap<u16, Tunnel>,
    conflicts: Vec<TunnelSpec>,
}

impl TunnelManager {
    /// Makes the running tunnels match `desired` (each with its SSH target).
    pub async fn apply(&mut self, desired: Vec<(TunnelSpec, String)>, conflicts: Vec<TunnelSpec>) {
        let desired_specs: Vec<TunnelSpec> = desired.iter().map(|(spec, _)| spec.clone()).collect();
        let running: Vec<TunnelSpec> = self.tunnels.values().map(|t| t.spec.clone()).collect();
        let changes = plan_changes(&desired_specs, &running);

        for spec in &changes.close {
            if let Some(mut tunnel) = self.tunnels.remove(&spec.port) {
                tracing::info!(port = spec.port, host = %spec.host, "closing tunnel");
                if let Some(child) = tunnel.child.as_mut() {
                    let _ = child.kill().await;
                }
            }
        }
        for (spec, ssh_target) in desired {
            if changes.open.contains(&spec) {
                tracing::info!(port = spec.port, host = %spec.host, "opening tunnel");
                self.tunnels.insert(
                    spec.port,
                    Tunnel {
                        spec,
                        ssh_target,
                        child: None,
                        started_at: Instant::now(),
                        state: TunnelState::Starting,
                        reason: None,
                        failures: 0,
                        retry_at: Instant::now(),
                    },
                );
            }
        }
        self.conflicts = conflicts;
        self.refresh().await;
    }

    /// Updates states from the `ssh` processes and (re)starts tunnels that are due.
    pub async fn refresh(&mut self) {
        let now = Instant::now();
        for tunnel in self.tunnels.values_mut() {
            if let Some(child) = tunnel.child.as_mut() {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        let mut stderr = Vec::new();
                        if let Some(mut pipe) = child.stderr.take() {
                            let _ = pipe.read_to_end(&mut stderr).await;
                        }
                        let reason = if stderr.is_empty() {
                            format!("ssh exited with {status}")
                        } else {
                            last_line(&stderr)
                        };
                        tunnel.mark_failed(reason, now);
                    }
                    Ok(None) => {
                        if now.duration_since(tunnel.started_at) >= ACTIVE_AFTER {
                            tunnel.state = TunnelState::Active;
                            tunnel.reason = None;
                            tunnel.failures = 0;
                        }
                    }
                    Err(err) => tunnel.mark_failed(err.to_string(), now),
                }
            }
            if tunnel.child.is_none() && now >= tunnel.retry_at {
                tunnel.spawn();
            }
        }
    }

    /// True while some tunnel was started less than [`ACTIVE_AFTER`] ago.
    pub fn settling(&self) -> bool {
        self.tunnels
            .values()
            .any(|tunnel| tunnel.child.is_some() && tunnel.state == TunnelState::Starting)
    }

    pub fn statuses(&self) -> (Vec<TunnelStatus>, Vec<TunnelSpec>) {
        let tunnels = self
            .tunnels
            .values()
            .map(|tunnel| TunnelStatus {
                spec: tunnel.spec.clone(),
                state: tunnel.state,
                reason: tunnel.reason.clone(),
            })
            .collect();
        (tunnels, self.conflicts.clone())
    }

    /// Specs of the tunnels currently managed.
    pub fn specs(&self) -> Vec<TunnelSpec> {
        self.tunnels.values().map(|t| t.spec.clone()).collect()
    }

    pub async fn shutdown(&mut self) {
        for tunnel in self.tunnels.values_mut() {
            if let Some(child) = tunnel.child.as_mut() {
                let _ = child.kill().await;
            }
        }
        self.tunnels.clear();
    }
}

impl Tunnel {
    fn spawn(&mut self) {
        // ssh only says "Could not request local forwarding"; give a clearer reason.
        if let Err(err) = std::net::TcpListener::bind(("127.0.0.1", self.spec.port)) {
            let reason = if err.kind() == std::io::ErrorKind::AddrInUse {
                format!(
                    "localhost:{} is already in use by another process on this host",
                    self.spec.port
                )
            } else {
                format!("cannot use localhost:{}: {err}", self.spec.port)
            };
            self.mark_failed(reason, Instant::now());
            return;
        }
        let forward = format!("127.0.0.1:{0}:127.0.0.1:{0}", self.spec.port);
        let result = Command::new("ssh")
            .args([
                "-N",
                "-o",
                "BatchMode=yes",
                "-o",
                "ExitOnForwardFailure=yes",
                "-o",
                "ServerAliveInterval=10",
                "-o",
                "ServerAliveCountMax=3",
                "-L",
                &forward,
            ])
            .arg(&self.ssh_target)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn();
        let now = Instant::now();
        match result {
            Ok(child) => {
                self.child = Some(child);
                self.started_at = now;
                self.state = TunnelState::Starting;
            }
            Err(err) => self.mark_failed(format!("cannot run ssh: {err}"), now),
        }
    }

    fn mark_failed(&mut self, reason: String, now: Instant) {
        tracing::warn!(port = self.spec.port, host = %self.spec.host, %reason, "tunnel failed");
        self.child = None;
        self.state = TunnelState::Failed;
        self.reason = Some(reason);
        self.failures += 1;
        self.retry_at = now + Duration::from_secs(retry_delay_secs(self.failures));
    }
}
