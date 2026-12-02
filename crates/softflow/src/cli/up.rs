//! `sf up`: start the compose project of the current directory on a host, with
//! `softflow.*` labels (flow `up.md`). Phase 2: the host is chosen with `--on`
//! (default: local); sync and tunnels come in phases 3 and 4.

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::Serialize;
use softflow_core::SCHEMA_VERSION;
use softflow_core::error::ErrorCode;
use softflow_core::stack::stack_labels;

use super::ls;
use super::output::print_json;
use crate::adapters::compose::{ComposeInvocation, discover_files};
use crate::config::Config;
use crate::error::fail;

#[derive(Debug, clap::Args)]
pub struct UpArgs {
    /// Host to start the stack on (a name from softflow.toml). Default: the local host.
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
    /// Extra arguments for `docker compose up` (after `--`).
    #[arg(last = true)]
    compose_args: Vec<String>,
}

#[derive(Debug, Serialize)]
struct UpOutput {
    schema_version: u32,
    project: String,
    host: String,
    ports: Vec<u16>,
    warnings: Vec<String>,
}

pub async fn run(json: bool, config_path: Option<&Path>, args: &UpArgs) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let local = config.local_host();
    let target = match &args.on {
        Some(name) => config.host(name)?,
        None => local,
    };

    let dir = std::env::current_dir().context("cannot read the current directory")?;
    let mut invocation = ComposeInvocation {
        files: discover_files(&dir, &args.files)?,
        dir: dir.clone(),
        project: args.project.clone(),
    };
    let project = invocation.config().await?;
    invocation.project = Some(project.name.clone());

    let mut warnings = Vec::new();
    if !target.local {
        let constraints = project.host_constraints();
        if !constraints.is_empty() && !args.force {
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
        if !project.bind_mounts().is_empty() {
            warnings.push(format!(
                "{} bind-mounts local folders: code sync is not implemented yet, so {} needs \
                 the same files at {}",
                project.name,
                target.name,
                dir.display()
            ));
        }
        warnings.push(format!(
            "ports are published on {}, not on localhost (tunnels are not implemented yet)",
            target.name
        ));
    }

    // Do not start the same project on a second host.
    let (stacks, _) = ls::collect(&config).await?;
    if let Some(running) = stacks
        .iter()
        .find(|stack| stack.project == project.name && stack.host != target.name)
    {
        return Err(fail(
            ErrorCode::AlreadyRunning,
            format!(
                "{} is already running on {}; stop it first with `sf down {}`",
                project.name, running.host, project.name
            ),
        ));
    }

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
    if json {
        return print_json(&UpOutput {
            schema_version: SCHEMA_VERSION,
            project: project.name,
            host: target.name.clone(),
            ports,
            warnings,
        });
    }
    let ports_text = if ports.is_empty() {
        "no published ports".to_owned()
    } else {
        ports
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!("{} running on {} ({ports_text})", project.name, target.name);
    for warning in &warnings {
        eprintln!("warning: {warning}");
    }
    Ok(())
}
