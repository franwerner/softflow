//! `sf down`: stop a softflow stack wherever it runs (flow `down.md`).

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::Serialize;
use softflow_core::SCHEMA_VERSION;
use softflow_core::error::ErrorCode;

use super::output::print_json;
use super::sync;
use crate::adapters::compose::{self, ComposeInvocation, discover_files};
use crate::config::Config;
use crate::daemon::client;
use crate::daemon::protocol::Request;
use crate::error::fail;
use crate::inventory;

#[derive(Debug, clap::Args)]
pub struct DownArgs {
    /// Project to stop. Default: the compose project of the current directory.
    project: Option<String>,
    /// Compose files used to find the project name, like `docker compose -f`.
    #[arg(short = 'f', long = "file")]
    files: Vec<PathBuf>,
    /// Extra arguments for `docker compose down` (after `--`). Careful: `-v` deletes volumes.
    #[arg(last = true)]
    compose_args: Vec<String>,
}

#[derive(Debug, Serialize)]
struct DownOutput {
    schema_version: u32,
    project: String,
    hosts: Vec<String>,
    /// Code sync sessions paused (they resume on the next `sf up` to the same host).
    paused_syncs: Vec<String>,
}

pub async fn run(json: bool, config_path: Option<&Path>, args: &DownArgs) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let project = match &args.project {
        Some(project) => project.clone(),
        None => project_of_current_dir(&args.files).await?,
    };

    let (stacks, errors) = inventory::collect(&config).await?;
    let hosts: Vec<String> = stacks
        .iter()
        .filter(|stack| stack.project == project)
        .map(|stack| stack.host.clone())
        .collect();
    if hosts.is_empty() {
        let unreachable: Vec<String> = errors
            .iter()
            .map(|error| format!("{} ({})", error.host, error.reason))
            .collect();
        if unreachable.is_empty() {
            return Err(fail(
                ErrorCode::StackNotFound,
                format!("there is no softflow stack named {project}; `sf ls` lists them"),
            ));
        }
        return Err(fail(
            ErrorCode::HostsUnreachable,
            format!(
                "{project} not found; these hosts could not be queried: {}",
                unreachable.join(", ")
            ),
        ));
    }

    for host_name in &hosts {
        let host = config.host(host_name)?;
        compose::down(&host.docker_target(), &project, &args.compose_args)
            .await
            .with_context(|| format!("cannot stop {project} on {host_name}"))?;
    }

    // Close the stack's tunnels now instead of waiting for the next reconcile.
    // No daemon means no tunnels to close.
    let local = config.local_host().name.clone();
    let mut paused_syncs = Vec::new();
    if hosts.iter().any(|host| *host != local) {
        let _ = client::request(Request::Reconcile).await;
        // Stop syncing code nobody runs; the session resumes on the next `sf up` (flow `sync.md`).
        paused_syncs = sync::pause_project(&project)
            .await
            .with_context(|| format!("{project} stopped, but its code sync could not be paused"))?;
    }

    if json {
        return print_json(&DownOutput {
            schema_version: SCHEMA_VERSION,
            project,
            hosts,
            paused_syncs,
        });
    }
    println!("{project} stopped on {}", hosts.join(", "));
    if !paused_syncs.is_empty() {
        println!("  code sync paused ({})", paused_syncs.join(", "));
    }
    Ok(())
}

/// Compose project name of the current directory.
async fn project_of_current_dir(files: &[PathBuf]) -> anyhow::Result<String> {
    let dir = std::env::current_dir().context("cannot read the current directory")?;
    let invocation = ComposeInvocation {
        files: discover_files(&dir, files)?,
        dir,
        project: None,
    };
    Ok(invocation.config().await?.name)
}
