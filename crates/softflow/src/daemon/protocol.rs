//! Wire protocol between `sf` and `sf daemon`: one JSON request line, one JSON response
//! line, over a Unix socket (ADR 0007).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use softflow_core::tunnel::{TunnelSpec, TunnelStatus};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    /// Current tunnels, without querying the hosts.
    Status,
    /// Recompute the desired tunnels from the hosts now, apply them, and report.
    Reconcile,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Response {
    pub tunnels: Vec<TunnelStatus>,
    /// Ports that two stacks publish: only the first one gets a tunnel.
    pub conflicts: Vec<TunnelSpec>,
    /// Set when the request could not be served (e.g. the config failed to load).
    pub error: Option<String>,
}

/// Directory where the daemon also listens when it exists, so every user of the machine in
/// its group reaches one shared daemon (flow `tunnels.md`, "Several users on one machine").
pub const SHARED_DIR: &str = "/run/softflow";

/// The machine-wide socket inside [`SHARED_DIR`].
pub fn shared_socket_path() -> PathBuf {
    PathBuf::from(SHARED_DIR).join("softflow.sock")
}

/// `$XDG_RUNTIME_DIR/softflow.sock`, or `/tmp/softflow-<user>.sock` without it.
pub fn socket_path() -> PathBuf {
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") {
        return PathBuf::from(runtime).join("softflow.sock");
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_owned());
    std::env::temp_dir().join(format!("softflow-{user}.sock"))
}
