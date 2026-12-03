//! Docker adapter: runs the `docker` CLI, locally or against a remote host through a
//! Docker context (ADR 0003).

use std::net::Ipv4Addr;
use std::time::Duration;

use serde::Deserialize;
use softflow_core::stack::{
    LABEL_MANAGED, ManagedContainer, parse_docker_labels, parse_docker_ports,
};
use tokio::process::Command;

const DOCKER_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum DockerError {
    #[error("cannot run docker: {0}")]
    Spawn(#[source] std::io::Error),
    #[error("docker did not answer within {}s", .0.as_secs())]
    Timeout(Duration),
    #[error("`docker {command}` failed: {stderr}")]
    Failed { command: String, stderr: String },
    #[error("unexpected docker output: {0}")]
    Parse(#[source] serde_json::Error),
}

/// The Docker engine a command runs against: the local one or a Docker context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerTarget {
    context: Option<String>,
}

impl DockerTarget {
    pub fn local() -> Self {
        Self { context: None }
    }

    pub fn context(name: impl Into<String>) -> Self {
        Self {
            context: Some(name.into()),
        }
    }

    /// `docker` command with `--context` when targeting a remote host.
    pub fn command(&self) -> Command {
        let mut command = Command::new("docker");
        if let Some(context) = &self.context {
            command.args(["--context", context]);
        }
        command.kill_on_drop(true);
        command
    }

    /// Containers (running or not) carrying the `softflow.managed` label.
    pub async fn list_managed(&self) -> Result<Vec<ManagedContainer>, DockerError> {
        let filter = format!("label={LABEL_MANAGED}=true");
        let output = self
            .command()
            .args(["ps", "--all", "--filter", &filter, "--format", "json"])
            .output();
        let output = tokio::time::timeout(DOCKER_TIMEOUT, output)
            .await
            .map_err(|_| DockerError::Timeout(DOCKER_TIMEOUT))?
            .map_err(DockerError::Spawn)?;
        if !output.status.success() {
            return Err(DockerError::Failed {
                command: "ps".to_owned(),
                stderr: last_line(&output.stderr),
            });
        }

        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let row: PsRow = serde_json::from_str(line).map_err(DockerError::Parse)?;
                Ok(ManagedContainer {
                    name: row.names,
                    running: row.state == "running",
                    labels: parse_docker_labels(&row.labels),
                    ports: parse_docker_ports(&row.ports),
                })
            })
            .collect()
    }
}

/// One line of `docker ps --format json`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PsRow {
    names: String,
    state: String,
    #[serde(default)]
    labels: String,
    #[serde(default)]
    ports: String,
}

/// Number of running containers on the local Docker, or `None` if it does not answer.
pub async fn count_running_containers() -> Option<u32> {
    let output = DockerTarget::local()
        .command()
        .args(["ps", "--quiet"])
        .output();
    let output = tokio::time::timeout(DOCKER_TIMEOUT, output)
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        tracing::debug!(status = %output.status, "docker ps failed");
        return None;
    }
    let lines = output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .count();
    u32::try_from(lines).ok()
}

/// Gateway of the local Docker's default bridge (`docker0`). `host-gateway` points there, so
/// local containers reach the host at this address through `host.docker.internal`.
/// `None` if Docker does not answer.
pub async fn bridge_gateway() -> Option<Ipv4Addr> {
    let output = DockerTarget::local()
        .command()
        .args([
            "network",
            "inspect",
            "bridge",
            "--format",
            "{{range .IPAM.Config}}{{.Gateway}} {{end}}",
        ])
        .output();
    let output = tokio::time::timeout(DOCKER_TIMEOUT, output)
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        tracing::debug!(status = %output.status, "docker network inspect bridge failed");
        return None;
    }
    parse_gateway(&String::from_utf8_lossy(&output.stdout))
}

/// First IPv4 address in the gateways printed by `docker network inspect`.
fn parse_gateway(text: &str) -> Option<Ipv4Addr> {
    text.split_whitespace().find_map(|word| word.parse().ok())
}

/// Last non-empty line of a command's stderr, for error messages.
pub fn last_line(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr)
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("no details")
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_docker_ps_json_row() {
        let row: PsRow = serde_json::from_str(
            r#"{"Names":"shop-db-1","State":"running","Labels":"softflow.managed=true,softflow.project=shop","Ports":"127.0.0.1:55332->5432/tcp","ID":"abc"}"#,
        )
        .unwrap();
        assert_eq!(row.names, "shop-db-1");
        assert_eq!(parse_docker_labels(&row.labels)["softflow.project"], "shop");
        assert!(parse_docker_ports(&row.ports).contains(&55332));
    }

    #[test]
    fn parses_the_ipv4_bridge_gateway() {
        assert_eq!(
            parse_gateway("fd00::1 172.17.0.1 \n"),
            Some(Ipv4Addr::new(172, 17, 0, 1))
        );
        assert_eq!(parse_gateway(" \n"), None);
    }

    #[test]
    fn last_line_skips_blank_lines() {
        assert_eq!(last_line(b"first\nreal error\n\n"), "real error");
        assert_eq!(last_line(b""), "no details");
    }
}
