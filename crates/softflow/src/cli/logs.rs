//! `sf logs`: recent logs of a softflow stack, wherever it runs.

use std::path::Path;

use serde::Serialize;
use softflow_core::SCHEMA_VERSION;
use softflow_core::error::ErrorCode;

use super::output::print_json;
use crate::adapters::compose;
use crate::config::Config;
use crate::error::fail;
use crate::inventory;

#[derive(Debug, clap::Args)]
pub struct LogsArgs {
    /// Project (as listed by `sf ls`).
    project: String,
    /// Only this service.
    #[arg(long)]
    service: Option<String>,
    /// Number of lines per service.
    #[arg(long, default_value_t = 100)]
    tail: u32,
}

#[derive(Debug, Serialize)]
struct LogsOutput {
    schema_version: u32,
    project: String,
    host: String,
    /// Lines prefixed with the container name, oldest first per service.
    logs: String,
}

pub async fn run(json: bool, config_path: Option<&Path>, args: &LogsArgs) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let (stacks, errors) = inventory::collect(&config).await?;
    let Some(stack) = stacks.iter().find(|stack| stack.project == args.project) else {
        let code = if errors.is_empty() {
            ErrorCode::StackNotFound
        } else {
            ErrorCode::HostsUnreachable
        };
        return Err(fail(
            code,
            format!(
                "there is no softflow stack named {} on the reachable hosts",
                args.project
            ),
        ));
    };
    let host = config.host(&stack.host)?;
    let logs = compose::logs(
        &host.docker_target(),
        &args.project,
        args.service.as_deref(),
        args.tail,
    )
    .await?;
    if json {
        return print_json(&LogsOutput {
            schema_version: SCHEMA_VERSION,
            project: args.project.clone(),
            host: host.name.clone(),
            logs,
        });
    }
    print!("{logs}");
    Ok(())
}
