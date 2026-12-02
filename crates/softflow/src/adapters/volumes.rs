//! Named Docker volumes of a compose project, and copying them between hosts for `sf move`
//! (flow `move.md`). The data streams `tar` from a helper container on one host into a
//! helper container on the other, through this process.

use std::collections::BTreeMap;
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use softflow_core::stack::parse_docker_labels;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::docker::{DockerError, DockerTarget, last_line};

/// Small image with `tar`, pulled on first use.
const HELPER_IMAGE: &str = "alpine:3";
/// Label Compose puts on the volumes it creates.
const LABEL_COMPOSE_PROJECT: &str = "com.docker.compose.project";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Volume {
    pub name: String,
    #[serde(skip)]
    pub labels: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct VolumeRow {
    name: String,
    #[serde(default)]
    labels: String,
}

async fn output(target: &DockerTarget, args: &[&str], label: &str) -> Result<Vec<u8>, DockerError> {
    let output = target
        .command()
        .args(args)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(DockerError::Spawn)?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(DockerError::Failed {
            command: label.to_owned(),
            stderr: last_line(&output.stderr),
        })
    }
}

/// Named volumes Compose created for `project` on `target`.
pub async fn list(target: &DockerTarget, project: &str) -> Result<Vec<Volume>, DockerError> {
    let filter = format!("label={LABEL_COMPOSE_PROJECT}={project}");
    let stdout = output(
        target,
        &["volume", "ls", "--filter", &filter, "--format", "json"],
        "volume ls",
    )
    .await?;
    let mut volumes = String::from_utf8_lossy(&stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let row: VolumeRow = serde_json::from_str(line).map_err(DockerError::Parse)?;
            Ok(Volume {
                name: row.name,
                labels: parse_docker_labels(&row.labels),
            })
        })
        .collect::<Result<Vec<_>, DockerError>>()?;
    volumes.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(volumes)
}

/// Whether a volume named `name` exists on `target`.
pub async fn exists(target: &DockerTarget, name: &str) -> Result<bool, DockerError> {
    let status = target
        .command()
        .args(["volume", "inspect", name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map_err(DockerError::Spawn)?;
    Ok(status.success())
}

pub async fn remove(target: &DockerTarget, name: &str) -> Result<(), DockerError> {
    output(target, &["volume", "rm", name], "volume rm")
        .await
        .map(drop)
}

/// Creates `volume` on `target` with the same labels, so Compose adopts it as its own.
pub async fn create_like(target: &DockerTarget, volume: &Volume) -> Result<(), DockerError> {
    let labels: Vec<String> = volume
        .labels
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    let mut args = vec!["volume", "create"];
    for label in &labels {
        args.extend(["--label", label.as_str()]);
    }
    args.push(&volume.name);
    output(target, &args, "volume create").await.map(drop)
}

/// Copies the contents of `volume` from `from` into the (empty) volume of the same name on
/// `to`, keeping numeric owners and permissions. Returns the bytes of the tar stream.
pub async fn copy(
    from: &DockerTarget,
    to: &DockerTarget,
    volume: &str,
) -> Result<u64, DockerError> {
    let source_mount = format!("{volume}:/data:ro");
    let target_mount = format!("{volume}:/data");
    let mut reader = from
        .command()
        .args(["run", "--rm", "-v", &source_mount, HELPER_IMAGE])
        .args(["tar", "-C", "/data", "-cf", "-", "."])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(DockerError::Spawn)?;
    let mut writer = to
        .command()
        .args(["run", "--rm", "-i", "-v", &target_mount, HELPER_IMAGE])
        .args(["tar", "-C", "/data", "-xpf", "-", "--numeric-owner"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(DockerError::Spawn)?;

    // Drain both stderr pipes while the data flows, so a chatty child never blocks.
    let drain = |pipe: Option<tokio::process::ChildStderr>| {
        tokio::spawn(async move {
            let mut text = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut text).await;
            }
            last_line(&text)
        })
    };
    let read_errors = drain(reader.stderr.take());
    let write_errors = drain(writer.stderr.take());

    let (Some(mut source), Some(mut sink)) = (reader.stdout.take(), writer.stdin.take()) else {
        return Err(DockerError::Spawn(std::io::Error::other(
            "tar pipes were not opened",
        )));
    };
    let copied = tokio::io::copy(&mut source, &mut sink).await;
    let _ = sink.shutdown().await;
    drop(sink);
    drop(source);

    let read_status = reader.wait().await.map_err(DockerError::Spawn)?;
    let write_status = writer.wait().await.map_err(DockerError::Spawn)?;
    let read_errors = read_errors.await.unwrap_or_default();
    let write_errors = write_errors.await.unwrap_or_default();
    if !write_status.success() {
        return Err(DockerError::Failed {
            command: format!("run tar (writing {volume})"),
            stderr: write_errors,
        });
    }
    if !read_status.success() {
        return Err(DockerError::Failed {
            command: format!("run tar (reading {volume})"),
            stderr: read_errors,
        });
    }
    copied.map_err(DockerError::Spawn)
}
