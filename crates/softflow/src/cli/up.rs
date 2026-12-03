//! `sf up`: start the compose project of the current directory on a host, with
//! `softflow.*` labels (flow `up.md`). The host comes from `--on` or the placement rules
//! (`core::placement`); a remote stack gets its code synced with Mutagen (flow `sync.md`) and tunnels to
//! `localhost` from `sf daemon`.

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::Serialize;
use softflow_core::SCHEMA_VERSION;
use softflow_core::compose::ComposeProject;
use softflow_core::error::ErrorCode;
use softflow_core::placement::{Placement, PlacementRequest, by_score, fixed_choice};
use softflow_core::stack::stack_labels;
use softflow_core::sync::plan_sync;
use softflow_core::tunnel::{TunnelState, TunnelStatus};

use super::output::print_json;
use super::{hosts, sync};
use crate::adapters::compose::{ComposeInvocation, discover_files};
use crate::adapters::mutagen;
use crate::config::{Config, HostConfig};
use crate::daemon::client;
use crate::daemon::protocol::Request;
use crate::error::fail;
use crate::inventory;

#[derive(Debug, clap::Args)]
pub struct UpArgs {
    /// Host to start the stack on (a name from softflow.toml). Default: chosen by the
    /// placement rules (already running there, pin, local constraints, then free resources).
    #[arg(long)]
    on: Option<String>,
    /// Compose files, like `docker compose -f`.
    #[arg(short = 'f', long = "file")]
    files: Vec<PathBuf>,
    /// Project name, like `docker compose -p`.
    #[arg(short = 'p', long)]
    project: Option<String>,
    /// Start on a remote host even if the stack is tied to the local host.
    #[arg(long)]
    force: bool,
    /// Do not sync the project folder to a remote host (its files must already be there).
    #[arg(long)]
    no_sync: bool,
    /// Extra arguments for `docker compose up` (after `--`).
    #[arg(last = true)]
    compose_args: Vec<String>,
}

impl UpArgs {
    /// Arguments `sf move` uses to start the stack on a given host.
    pub(super) fn on_host(host: &str, files: Vec<PathBuf>, project: &str, force: bool) -> Self {
        Self {
            on: Some(host.to_owned()),
            files,
            project: Some(project.to_owned()),
            force,
            no_sync: false,
            compose_args: Vec::new(),
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct UpOutput {
    schema_version: u32,
    project: String,
    host: String,
    /// Why this host was chosen.
    placement: Placement,
    ports: Vec<u16>,
    /// Code sync to the host (only for a remote stack that bind-mounts project files).
    sync: Option<UpSync>,
    /// Tunnels to `localhost` for this stack (only when it runs on another host).
    tunnels: Vec<TunnelStatus>,
    warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct UpSync {
    session: String,
    root: String,
    state: String,
}

pub async fn run(json: bool, config_path: Option<&Path>, args: &UpArgs) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let dir = std::env::current_dir().context("cannot read the current directory")?;
    let output = start(&config, &dir, args, !json).await?;
    if json {
        return print_json(&output);
    }
    print_text(&output);
    Ok(())
}

/// Starts the compose project in `dir` (the whole `sf up`, without printing the result).
/// `explain` prints the placement decision on stderr.
pub(super) async fn start(
    config: &Config,
    dir: &Path,
    args: &UpArgs,
    explain: bool,
) -> anyhow::Result<UpOutput> {
    let local = config.local_host();
    if let Some(name) = &args.on {
        config.host(name)?;
    }

    let dir = dir.to_path_buf();
    let mut invocation = ComposeInvocation {
        files: discover_files(&dir, &args.files)?,
        dir: dir.clone(),
        project: args.project.clone(),
    };
    let project = invocation.config().await?;
    invocation.project = Some(project.name.clone());

    let (stacks, _) = inventory::collect(config).await?;
    let running_on = stacks
        .iter()
        .find(|stack| stack.project == project.name)
        .map(|stack| stack.host.clone());
    let placement = place(config, &project, args, running_on.clone()).await?;
    let target = config.host(&placement.host)?;
    if explain {
        eprintln!("{} -> {}: {}", project.name, target.name, placement.reason);
    }

    let mut warnings = Vec::new();
    let constraints = project.host_constraints();
    if !target.local && !constraints.is_empty() && !args.force {
        let reasons: Vec<String> = constraints.iter().map(ToString::to_string).collect();
        return Err(fail(
            ErrorCode::HostTied,
            format!(
                "{} is tied to the local host ({}); pass --force to start it on {} anyway",
                project.name,
                reasons.join("; "),
                target.name
            ),
        ));
    }

    // Do not start the same project on a second host.
    if let Some(running) = running_on.filter(|host| *host != target.name) {
        return Err(fail(
            ErrorCode::AlreadyRunning,
            format!(
                "{} is already running on {running}; stop it first with `sf down {}`",
                project.name, project.name
            ),
        ));
    }

    let sync_status = if target.local {
        None
    } else {
        let ignores = config
            .projects
            .get(&project.name)
            .map_or(&[][..], |settings| settings.sync_ignore.as_slice());
        sync_code(&project, target, &dir, ignores, args.no_sync, &mut warnings).await?
    };

    let labels = stack_labels(&project.name, &local.name, &dir.display().to_string());
    let override_file = std::env::temp_dir().join(format!("softflow-{}-labels.yaml", project.name));
    std::fs::write(&override_file, project.labels_override(&labels))
        .with_context(|| format!("cannot write {}", override_file.display()))?;
    let result = invocation
        .up(&target.docker_target(), &override_file, &args.compose_args)
        .await;
    let _ = std::fs::remove_file(&override_file);
    result?;

    let ports: Vec<u16> = project.published_ports().iter().map(|p| p.port).collect();

    // A remote stack answers on localhost through the daemon's tunnels (ADR 0007).
    let tunnels = if !target.local && !ports.is_empty() {
        open_tunnels(&project.name, &target.name, &mut warnings).await
    } else {
        Vec::new()
    };

    Ok(UpOutput {
        schema_version: SCHEMA_VERSION,
        project: project.name,
        host: target.name.clone(),
        placement,
        ports,
        sync: sync_status,
        tunnels,
        warnings,
    })
}

pub(super) fn print_text(output: &UpOutput) {
    let ports_text = if output.ports.is_empty() {
        "no published ports".to_owned()
    } else {
        output
            .ports
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!(
        "{} running on {} ({ports_text})",
        output.project, output.host
    );
    if let Some(synced) = &output.sync {
        println!(
            "  {} synced to {} ({})",
            synced.root, output.host, synced.state
        );
    }
    for tunnel in output
        .tunnels
        .iter()
        .filter(|t| t.state != TunnelState::Failed)
    {
        println!(
            "  localhost:{} -> {}:{}",
            tunnel.spec.port, tunnel.spec.host, tunnel.spec.port
        );
    }
    for warning in &output.warnings {
        eprintln!("warning: {warning}");
    }
}

/// Chooses the host (flow `up.md`, "Placement rules"). Hosts are probed only when no fixed
/// rule decides, so `sf up --on` and re-running a stack stay fast.
async fn place(
    config: &Config,
    project: &ComposeProject,
    args: &UpArgs,
    running_on: Option<String>,
) -> anyhow::Result<Placement> {
    let local = config.local_host().name.as_str();
    let mut request = PlacementRequest {
        explicit: args.on.clone(),
        running_on,
        pinned: config
            .projects
            .get(&project.name)
            .and_then(|settings| settings.pin.clone()),
        tied: project
            .host_constraints()
            .iter()
            .map(ToString::to_string)
            .collect(),
        sync_unavailable: false,
    };
    if let Some(placement) = fixed_choice(local, &request) {
        return Ok(placement);
    }
    let needs_sync = !args.no_sync && !project.bind_mounts().is_empty();
    if needs_sync && config.hosts.len() > 1 && !mutagen::available().await {
        request.sync_unavailable = true;
        if let Some(placement) = fixed_choice(local, &request) {
            return Ok(placement);
        }
    }
    let reports = hosts::collect_reports(config).await?;
    Ok(by_score(local, &reports, &config.placement))
}

/// Bind-mounted code must exist, current, at the same path on the remote host (ADR 0006):
/// syncs the project folder with Mutagen before the stack starts. `ignores` are the
/// project's `sync_ignore` patterns.
async fn sync_code(
    project: &ComposeProject,
    target: &HostConfig,
    dir: &Path,
    ignores: &[String],
    no_sync: bool,
    warnings: &mut Vec<String>,
) -> anyhow::Result<Option<UpSync>> {
    let binds = project.bind_mounts();
    let root = dir.display().to_string();
    let plan = plan_sync(
        &project.name,
        &target.name,
        target.ssh_target(),
        &root,
        &binds,
        ignores,
    );
    for bind in &plan.outside {
        warnings.push(format!(
            "{} bind-mounts {}, outside {root}: it is not synced, so {} needs it at the same path",
            bind.service, bind.source, target.name
        ));
    }
    if no_sync {
        if !binds.is_empty() {
            warnings.push(format!(
                "--no-sync: {} must already have the bind-mounted files at the same paths",
                target.name
            ));
        }
        return Ok(None);
    }
    let Some(spec) = plan.spec else {
        return Ok(None);
    };
    let state = sync::ensure(&spec).await?;
    Ok(Some(UpSync {
        session: spec.name,
        root: spec.root,
        state,
    }))
}

/// Asks `sf daemon` to reconcile now and returns this project's tunnels, pushing a warning
/// for every port that is not forwarded to localhost.
async fn open_tunnels(project: &str, host: &str, warnings: &mut Vec<String>) -> Vec<TunnelStatus> {
    let response = match client::request(Request::Reconcile).await {
        Ok(response) => response,
        Err(err) => {
            warnings.push(format!(
                "{err}; until then the ports are reachable only on {host}"
            ));
            return Vec::new();
        }
    };
    if let Some(error) = response.error {
        warnings.push(format!("sf daemon could not reconcile tunnels: {error}"));
    }
    let tunnels: Vec<TunnelStatus> = response
        .tunnels
        .into_iter()
        .filter(|tunnel| tunnel.spec.project == project)
        .collect();
    for tunnel in tunnels.iter().filter(|t| t.state == TunnelState::Failed) {
        warnings.push(format!(
            "tunnel for port {} failed: {} (localhost:{} is not forwarded)",
            tunnel.spec.port,
            tunnel.reason.as_deref().unwrap_or("unknown reason"),
            tunnel.spec.port
        ));
    }
    for conflict in response.conflicts.iter().filter(|c| c.project == project) {
        warnings.push(format!(
            "port {} is already forwarded for another stack; {project} is reachable only on {host}",
            conflict.port
        ));
    }
    tunnels
}
