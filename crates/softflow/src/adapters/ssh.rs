//! Métricas de un host remoto: `ssh <host> sf probe --json` (ADR 0009, implementa [`HostProbe`]).

use std::time::Duration;

use softflow_core::host::HostMetrics;
use softflow_core::ports::HostProbe;
use tokio::process::Command;

/// Tiempo máximo para que un host remoto responda (flujo `probe-and-hosts.md`).
const PROBE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, thiserror::Error)]
pub enum SshProbeError {
    #[error("no respondió en {}s", .0.as_secs())]
    Timeout(Duration),
    #[error("no se pudo ejecutar ssh: {0}")]
    Spawn(#[source] std::io::Error),
    #[error("{0}")]
    Remote(String),
    #[error("respuesta inválida de `sf probe`: {0}")]
    InvalidResponse(#[source] serde_json::Error),
}

/// Consulta un host remoto ejecutando `sf probe --json` por SSH.
#[derive(Debug, Clone)]
pub struct SshProbe {
    target: String,
    sf_path: String,
}

impl SshProbe {
    pub fn new(target: impl Into<String>, sf_path: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            sf_path: sf_path.into(),
        }
    }
}

impl HostProbe for SshProbe {
    type Error = SshProbeError;

    async fn probe(&self) -> Result<HostMetrics, SshProbeError> {
        tracing::debug!(target = %self.target, "consultando host remoto");
        let connect_timeout = format!("ConnectTimeout={}", PROBE_TIMEOUT.as_secs());
        let output = Command::new("ssh")
            .args(["-o", "BatchMode=yes", "-o", &connect_timeout])
            .arg(&self.target)
            .args([self.sf_path.as_str(), "probe", "--json"])
            .kill_on_drop(true)
            .output();

        let output = tokio::time::timeout(PROBE_TIMEOUT, output)
            .await
            .map_err(|_| SshProbeError::Timeout(PROBE_TIMEOUT))?
            .map_err(SshProbeError::Spawn)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let reason = stderr
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("ssh terminó con error")
                .trim()
                .to_owned();
            return Err(SshProbeError::Remote(reason));
        }

        serde_json::from_slice(&output.stdout).map_err(SshProbeError::InvalidResponse)
    }
}
