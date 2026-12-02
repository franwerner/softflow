//! `sf down`: stop a softflow stack wherever it runs (flow `down.md`).

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use serde::Serialize;
use softflow_core::SCHEMA_VERSION;

use super::ls;
use super::output::print_json;
use crate::adapters::compose::{self, ComposeInvocation, discover_files};
use crate::config::Config;

#[derive(Debug, clap::Args)]
pub struct DownArgs {
    /// Proyecto a bajar. Por defecto, el del directorio actual.
    project: Option<String>,
    /// Archivos de compose para deducir el proyecto, como `docker compose -f`.
    #[arg(short = 'f', long = "file")]
    files: Vec<PathBuf>,
    /// Argumentos extra para `docker compose down` (después de `--`). Ojo: `-v` borra volúmenes.
    #[arg(last = true)]
    compose_args: Vec<String>,
}

#[derive(Debug, Serialize)]
struct DownOutput {
    schema_version: u32,
    project: String,
    hosts: Vec<String>,
}

pub async fn run(json: bool, config_path: Option<&Path>, args: &DownArgs) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let project = match &args.project {
        Some(project) => project.clone(),
        None => project_of_current_dir(&args.files).await?,
    };

    let (stacks, errors) = ls::collect(&config).await?;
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
            bail!("no hay un stack de softflow llamado {project}");
        }
        bail!(
            "no encontré {project}; tampoco pude consultar: {}",
            unreachable.join(", ")
        );
    }

    for host_name in &hosts {
        let host = config.host(host_name)?;
        compose::down(&host.docker_target(), &project, &args.compose_args)
            .await
            .with_context(|| format!("no se pudo bajar {project} en {host_name}"))?;
    }

    if json {
        return print_json(&DownOutput {
            schema_version: SCHEMA_VERSION,
            project,
            hosts,
        });
    }
    println!("{project} detenido en {}", hosts.join(", "));
    Ok(())
}

/// Compose project name of the current directory.
async fn project_of_current_dir(files: &[PathBuf]) -> anyhow::Result<String> {
    let dir = std::env::current_dir().context("no se pudo leer el directorio actual")?;
    let invocation = ComposeInvocation {
        files: discover_files(&dir, files)?,
        dir,
        project: None,
    };
    Ok(invocation.config().await?.name)
}
