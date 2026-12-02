//! `sf move`: move a stack and its named volumes to another host, explicitly (ADR 0005,
//! flow `move.md`). The original volumes stay on the source host until `--cleanup`.

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::Serialize;
use softflow_core::SCHEMA_VERSION;
use softflow_core::error::ErrorCode;
use softflow_core::stack::StackStatus;

use super::output::print_json;
use super::sync;
use super::up::{self, UpArgs, UpOutput};
use crate::adapters::compose;
use crate::adapters::docker::DockerTarget;
use crate::adapters::volumes::{self, Volume};
use crate::config::{Config, HostConfig};
use crate::daemon::client;
use crate::daemon::protocol::Request;
use crate::error::{CliError, fail};
use crate::inventory;

#[derive(Debug, clap::Args)]
pub struct MoveArgs {
    /// Project to move (as listed by `sf ls`).
    project: String,
    /// Host to move it to.
    #[arg(long, required_unless_present = "cleanup", conflicts_with = "cleanup")]
    to: Option<String>,
    /// Compose files of the project, like `docker compose -f` (relative to its folder).
    #[arg(short = 'f', long = "file")]
    files: Vec<PathBuf>,
    /// Replace volumes with the same names that already exist on the target host.
    #[arg(long)]
    overwrite_volumes: bool,
    /// Move it even if the stack is tied to the local host.
    #[arg(long)]
    force: bool,
    /// Instead of moving: delete the project's volumes on every host where it is not running
    /// (the copies `sf move` leaves behind).
    #[arg(long)]
    cleanup: bool,
}

#[derive(Debug, Serialize)]
struct CopiedVolume {
    name: String,
    bytes: u64,
}

#[derive(Debug, Serialize)]
struct MoveOutput {
    schema_version: u32,
    project: String,
    from: String,
    to: String,
    /// Volumes copied to the target; the originals are kept on `from`.
    volumes: Vec<CopiedVolume>,
    /// The `sf up` on the target host.
    up: UpOutput,
}

#[derive(Debug, Serialize)]
struct RemovedVolume {
    host: String,
    name: String,
}

#[derive(Debug, Serialize)]
struct CleanupOutput {
    schema_version: u32,
    project: String,
    running_on: String,
    removed: Vec<RemovedVolume>,
}

pub async fn run(json: bool, config_path: Option<&Path>, args: &MoveArgs) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let stack = find_stack(&config, &args.project).await?;
    if args.cleanup {
        return cleanup(json, &config, &stack).await;
    }
    let to_name = args.to.as_deref().unwrap_or_default();
    let from = config.host(&stack.host)?;
    let to = config.host(to_name)?;
    if from.name == to.name {
        return Err(fail(
            ErrorCode::AlreadyRunning,
            format!("{} already runs on {}", stack.project, to.name),
        ));
    }
    let local = &config.local_host().name;
    if stack.origin.as_deref() != Some(local.as_str()) {
        return Err(fail(
            ErrorCode::NotOrigin,
            format!(
                "{} was started from {}; run `sf move` there (its compose files live on that host)",
                stack.project,
                stack.origin.as_deref().unwrap_or("an unknown host")
            ),
        ));
    }
    let dir = PathBuf::from(stack.path.clone().ok_or_else(|| {
        fail(
            ErrorCode::Internal,
            format!("{} has no softflow.path label", stack.project),
        )
    })?);

    let source = from.docker_target();
    let target = to.docker_target();
    let project_volumes = volumes::list(&source, &stack.project).await?;
    check_target_volumes(&target, to, &project_volumes, args.overwrite_volumes).await?;

    eprintln!("stopping {} on {}...", stack.project, from.name);
    compose::stop(&source, &stack.project).await?;
    let copied = match copy_volumes(&source, &target, &project_volumes, to).await {
        Ok(copied) => copied,
        Err(err) => {
            let _ = compose::start(&source, &stack.project).await;
            return Err(move_failed(err, &stack.project, from));
        }
    };

    compose::down(&source, &stack.project, &[]).await?;
    let _ = client::request(Request::Reconcile).await;
    if !from.local {
        sync::pause_project(&stack.project).await?;
    }

    eprintln!("starting {} on {}...", stack.project, to.name);
    let up_args = UpArgs::on_host(&to.name, args.files.clone(), &stack.project, args.force);
    let up = match up::start(&config, &dir, &up_args, false).await {
        Ok(up) => up,
        Err(err) => {
            let back = UpArgs::on_host(&from.name, args.files.clone(), &stack.project, true);
            let _ = up::start(&config, &dir, &back, false).await;
            return Err(move_failed(err, &stack.project, from));
        }
    };

    let output = MoveOutput {
        schema_version: SCHEMA_VERSION,
        project: stack.project.clone(),
        from: from.name.clone(),
        to: to.name.clone(),
        volumes: copied,
        up,
    };
    if json {
        return print_json(&output);
    }
    up::print_text(&output.up);
    if output.volumes.is_empty() {
        println!("moved from {} (no named volumes)", output.from);
    } else {
        let names: Vec<&str> = output.volumes.iter().map(|v| v.name.as_str()).collect();
        println!(
            "moved from {} with {}; the originals stay there until `sf move {} --cleanup`",
            output.from,
            names.join(", "),
            output.project
        );
    }
    Ok(())
}

/// The one host the project runs on.
async fn find_stack(config: &Config, project: &str) -> anyhow::Result<StackStatus> {
    let (stacks, errors) = inventory::collect(config).await?;
    let mut matching: Vec<StackStatus> = stacks
        .into_iter()
        .filter(|stack| stack.project == project)
        .collect();
    match matching.len() {
        1 => Ok(matching.remove(0)),
        0 if errors.is_empty() => Err(fail(
            ErrorCode::StackNotFound,
            format!("there is no softflow stack named {project}; `sf ls` lists them"),
        )),
        0 => Err(fail(
            ErrorCode::HostsUnreachable,
            format!(
                "{project} not found; these hosts could not be queried: {}",
                errors
                    .iter()
                    .map(|e| e.host.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        )),
        _ => Err(fail(
            ErrorCode::Internal,
            format!("{project} has containers on several hosts; stop the extra ones with docker"),
        )),
    }
}

/// Refuses to touch volumes that already exist on the target unless told to replace them.
async fn check_target_volumes(
    target: &DockerTarget,
    to: &HostConfig,
    project_volumes: &[Volume],
    overwrite: bool,
) -> anyhow::Result<()> {
    let mut existing = Vec::new();
    for volume in project_volumes {
        if volumes::exists(target, &volume.name).await? {
            existing.push(volume.name.as_str());
        }
    }
    if existing.is_empty() {
        return Ok(());
    }
    if !overwrite {
        return Err(fail(
            ErrorCode::VolumeExists,
            format!(
                "{} already has {}; pass --overwrite-volumes to replace them with the current data",
                to.name,
                existing.join(", ")
            ),
        ));
    }
    for name in existing {
        volumes::remove(target, name)
            .await
            .with_context(|| format!("cannot replace {name} on {}", to.name))?;
    }
    Ok(())
}

async fn copy_volumes(
    source: &DockerTarget,
    target: &DockerTarget,
    project_volumes: &[Volume],
    to: &HostConfig,
) -> anyhow::Result<Vec<CopiedVolume>> {
    let mut copied = Vec::new();
    for volume in project_volumes {
        eprintln!("copying volume {} to {}...", volume.name, to.name);
        volumes::create_like(target, volume).await?;
        let bytes = volumes::copy(source, target, &volume.name).await?;
        copied.push(CopiedVolume {
            name: volume.name.clone(),
            bytes,
        });
    }
    Ok(copied)
}

/// Wraps the cause with the `move_failed` code, keeping it in the message chain.
fn move_failed(err: anyhow::Error, project: &str, from: &HostConfig) -> anyhow::Error {
    err.context(CliError {
        code: ErrorCode::MoveFailed,
        message: format!(
            "moving {project} failed and it was started again on {}",
            from.name
        ),
    })
}

/// Deletes the project's volumes on every reachable host where it is not running.
async fn cleanup(json: bool, config: &Config, stack: &StackStatus) -> anyhow::Result<()> {
    let mut removed = Vec::new();
    for host in config.hosts.iter().filter(|host| host.name != stack.host) {
        let target = host.docker_target();
        let Ok(project_volumes) = volumes::list(&target, &stack.project).await else {
            eprintln!(
                "warning: {} could not be queried; its volumes were kept",
                host.name
            );
            continue;
        };
        for volume in project_volumes {
            volumes::remove(&target, &volume.name)
                .await
                .with_context(|| format!("cannot remove {} on {}", volume.name, host.name))?;
            removed.push(RemovedVolume {
                host: host.name.clone(),
                name: volume.name,
            });
        }
    }
    if json {
        return print_json(&CleanupOutput {
            schema_version: SCHEMA_VERSION,
            project: stack.project.clone(),
            running_on: stack.host.clone(),
            removed,
        });
    }
    if removed.is_empty() {
        println!("no leftover volumes of {}", stack.project);
    }
    for volume in &removed {
        println!("removed {} on {}", volume.name, volume.host);
    }
    Ok(())
}
