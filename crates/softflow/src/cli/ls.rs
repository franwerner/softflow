//! `sf ls`: which stack runs on which host, rebuilt from Docker labels (flow `ls.md`,
//! ADR 0004).

use std::path::Path;

use serde::Serialize;
use softflow_core::SCHEMA_VERSION;
use softflow_core::stack::{StackStatus, group_stacks};
use tokio::task::JoinSet;

use super::output::print_json;
use crate::config::Config;

#[derive(Debug, Serialize)]
struct LsOutput {
    schema_version: u32,
    stacks: Vec<StackStatus>,
    /// Hosts that could not be queried.
    errors: Vec<HostError>,
}

#[derive(Debug, Serialize)]
pub struct HostError {
    pub host: String,
    pub reason: String,
}

pub async fn run(json: bool, config_path: Option<&Path>) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let (stacks, errors) = collect(&config).await?;

    if json {
        return print_json(&LsOutput {
            schema_version: SCHEMA_VERSION,
            stacks,
            errors,
        });
    }

    if stacks.is_empty() {
        println!("No hay stacks manejados por softflow.");
    } else {
        println!(
            "{:<28} {:<12} {:>9}  {:<24} ORIGEN",
            "PROYECTO", "HOST", "SERVICIOS", "PUERTOS"
        );
        for stack in &stacks {
            let ports = stack
                .ports
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            println!(
                "{:<28} {:<12} {:>9}  {:<24} {}",
                stack.project,
                stack.host,
                format!("{}/{}", stack.running, stack.total),
                if ports.is_empty() { "-" } else { &ports },
                stack.origin.as_deref().unwrap_or("-"),
            );
        }
    }
    for error in &errors {
        eprintln!(
            "aviso: no se pudo consultar {}: {}",
            error.host, error.reason
        );
    }
    Ok(())
}

/// Stacks of every configured host, queried in parallel. Hosts that fail go to `errors`.
pub async fn collect(config: &Config) -> anyhow::Result<(Vec<StackStatus>, Vec<HostError>)> {
    let mut tasks = JoinSet::new();
    for host in config.hosts.clone() {
        tasks.spawn(async move {
            let result = host.docker_target().list_managed().await;
            (host.name, result)
        });
    }

    let mut stacks = Vec::new();
    let mut errors = Vec::new();
    while let Some(joined) = tasks.join_next().await {
        let (host, result) = joined?;
        match result {
            Ok(containers) => stacks.extend(group_stacks(&host, &containers)),
            Err(err) => errors.push(HostError {
                host,
                reason: err.to_string(),
            }),
        }
    }
    stacks.sort_by(|a, b| (&a.project, &a.host).cmp(&(&b.project, &b.host)));
    errors.sort_by(|a, b| a.host.cmp(&b.host));
    Ok((stacks, errors))
}
