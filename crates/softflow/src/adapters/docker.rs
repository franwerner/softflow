//! Adaptador de Docker: ejecuta el CLI `docker` (ADR 0003).

use std::time::Duration;

use tokio::process::Command;

const DOCKER_TIMEOUT: Duration = Duration::from_secs(3);

/// Cantidad de contenedores corriendo en el Docker local, o `None` si no responde.
pub async fn count_running_containers() -> Option<u32> {
    let output = Command::new("docker")
        .args(["ps", "--quiet"])
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(DOCKER_TIMEOUT, output)
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        tracing::debug!(status = %output.status, "docker ps falló");
        return None;
    }
    let lines = output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .count();
    u32::try_from(lines).ok()
}
