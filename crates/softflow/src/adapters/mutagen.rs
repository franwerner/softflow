//! Mutagen adapter: keeps the code of a stack synced to the host it runs on by running the
//! `mutagen` CLI (ADR 0003, ADR 0006, flow `sync.md`).

use std::io::ErrorKind;
use std::process::Stdio;
use std::time::Duration;

use softflow_core::sync::{
    LABEL_SYNC, LABEL_SYNC_HOST, LABEL_SYNC_IGNORES, LABEL_SYNC_PROJECT, SyncSession, SyncSpec,
};
use tokio::process::Command;

use super::docker::last_line;

/// Quick commands (list, pause, resume, terminate).
const COMMAND_TIMEOUT: Duration = Duration::from_secs(60);
/// Creating a session and its first full sync can take a while on a large project.
const SYNC_TIMEOUT: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("cannot run mutagen; install it on this host (https://mutagen.io)")]
    Unavailable(#[source] std::io::Error),
    #[error("`mutagen {command}` did not finish within {}s", .timeout.as_secs())]
    Timeout { command: String, timeout: Duration },
    #[error("`mutagen {command}` failed: {stderr}")]
    Failed { command: String, stderr: String },
    #[error("unexpected mutagen output: {0}")]
    Parse(#[source] serde_json::Error),
}

/// Runs `mutagen <args>` and returns its stdout.
async fn run(args: &[&str], timeout: Duration) -> Result<Vec<u8>, SyncError> {
    let command_text = args
        .iter()
        .take_while(|arg| !arg.starts_with('-'))
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let output = Command::new("mutagen")
        .args(args)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(timeout, output)
        .await
        .map_err(|_| SyncError::Timeout {
            command: command_text.clone(),
            timeout,
        })?
        .map_err(|err| {
            if err.kind() == ErrorKind::NotFound {
                SyncError::Unavailable(err)
            } else {
                SyncError::Failed {
                    command: command_text.clone(),
                    stderr: err.to_string(),
                }
            }
        })?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        // Mutagen redraws progress with `\r`; keep only the final message.
        let stderr = last_line(&output.stderr);
        let stderr = stderr
            .rsplit('\r')
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned();
        Err(SyncError::Failed {
            command: command_text,
            stderr,
        })
    }
}

/// Whether the `mutagen` CLI can run on this host.
pub async fn available() -> bool {
    run(&["version"], COMMAND_TIMEOUT).await.is_ok()
}

/// Softflow sessions, optionally only those of one project.
pub async fn list(project: Option<&str>) -> Result<Vec<SyncSession>, SyncError> {
    let selector = match project {
        Some(project) => format!("{LABEL_SYNC_PROJECT}={project}"),
        None => format!("{LABEL_SYNC}=true"),
    };
    let stdout = run(
        &[
            "sync",
            "list",
            "--label-selector",
            &selector,
            "--template",
            "{{ json . }}",
        ],
        COMMAND_TIMEOUT,
    )
    .await?;
    if stdout.iter().all(u8::is_ascii_whitespace) {
        return Ok(Vec::new());
    }
    serde_json::from_slice(&stdout).map_err(SyncError::Parse)
}

/// Creates the session of `spec`. The origin (alpha) wins conflicts; files land on the
/// other host readable by any container user (Mutagen defaults to 0600/0700).
pub async fn create(spec: &SyncSpec) -> Result<(), SyncError> {
    let labels = [
        format!("{LABEL_SYNC}=true"),
        format!("{LABEL_SYNC_PROJECT}={}", spec.project),
        format!("{LABEL_SYNC_HOST}={}", spec.host),
        format!("{LABEL_SYNC_IGNORES}={}", spec.ignores_fingerprint()),
    ];
    let beta = format!("{}:{}", spec.remote, spec.root);
    let mut args: Vec<&str> = vec!["sync", "create", "--name", &spec.name];
    for label in &labels {
        args.extend(["--label", label]);
    }
    args.extend([
        "--mode",
        "two-way-resolved",
        "--ignore-vcs",
        "--default-file-mode",
        "0644",
        "--default-directory-mode",
        "0755",
    ]);
    for ignore in &spec.ignores {
        args.extend(["--ignore", ignore.as_str()]);
    }
    args.extend([spec.root.as_str(), beta.as_str()]);
    run(&args, SYNC_TIMEOUT).await.map(drop)
}

/// Waits until the session has completed a full sync cycle.
pub async fn flush(name: &str) -> Result<(), SyncError> {
    run(&["sync", "flush", name], SYNC_TIMEOUT).await.map(drop)
}

pub async fn resume(name: &str) -> Result<(), SyncError> {
    run(&["sync", "resume", name], COMMAND_TIMEOUT)
        .await
        .map(drop)
}

pub async fn pause(name: &str) -> Result<(), SyncError> {
    run(&["sync", "pause", name], COMMAND_TIMEOUT)
        .await
        .map(drop)
}

pub async fn terminate(name: &str) -> Result<(), SyncError> {
    run(&["sync", "terminate", name], COMMAND_TIMEOUT)
        .await
        .map(drop)
}
