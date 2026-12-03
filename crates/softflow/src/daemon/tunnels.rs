//! Runs and supervises one `ssh -N -L` process per tunnel (ADR 0007).

use std::collections::BTreeMap;
use std::net::Ipv4Addr;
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
    /// Docker bridge gateway: tunnels also listen there, so local containers reach them
    /// through `host.docker.internal`.
    gateway: Option<Ipv4Addr>,
}

impl TunnelManager {
    /// Sets the Docker bridge gateway that tunnels started from now on also listen on.
    pub fn set_gateway(&mut self, gateway: Option<Ipv4Addr>) {
        self.gateway = gateway;
    }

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
        let gateway = self.gateway;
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
                tunnel.spawn(gateway);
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
    /// Starts `ssh`, listening on localhost and, when it is free, on the Docker gateway too.
    fn spawn(&mut self, gateway: Option<Ipv4Addr>) {
        let port = self.spec.port;
        // ssh only says "Could not request local forwarding"; give a clearer reason.
        if let Err(err) = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)) {
            let reason = if err.kind() == std::io::ErrorKind::AddrInUse {
                format!("localhost:{port} is already in use by another process on this host")
            } else {
                format!("cannot use localhost:{port}: {err}")
            };
            self.mark_failed(reason, Instant::now());
            return;
        }
        let mut forwards = vec![forward(Ipv4Addr::LOCALHOST, port)];
        // Best effort: localhost keeps working even if containers cannot use this port.
        if let Some(gateway) = gateway {
            match std::net::TcpListener::bind((gateway, port)) {
                Ok(_) => forwards.push(forward(gateway, port)),
                Err(err) => tracing::warn!(
                    port,
                    %gateway,
                    "local containers will not reach this tunnel: {err}"
                ),
            }
        }
        let mut command = Command::new("ssh");
        command.args([
            "-N",
            "-o",
            "BatchMode=yes",
            "-o",
            "ExitOnForwardFailure=yes",
            "-o",
            "ServerAliveInterval=10",
            "-o",
            "ServerAliveCountMax=3",
        ]);
        for spec in &forwards {
            command.args(["-L", spec]);
        }
        let result = command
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

/// `ssh -L` spec: listen on `bind:port` here, reach `127.0.0.1:port` on the remote host.
fn forward(bind: Ipv4Addr, port: u16) -> String {
    format!("{bind}:{port}:127.0.0.1:{port}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_always_targets_the_remote_loopback() {
        assert_eq!(
            forward(Ipv4Addr::new(172, 17, 0, 1), 5432),
            "172.17.0.1:5432:127.0.0.1:5432"
        );
        assert_eq!(
            forward(Ipv4Addr::LOCALHOST, 3000),
            "127.0.0.1:3000:127.0.0.1:3000"
        );
    }
}
