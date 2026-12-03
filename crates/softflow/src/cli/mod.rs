//! CLI entry point: argument parsing and command dispatch.

mod doctor;
mod down;
mod hosts;
mod logs;
mod ls;
mod mcp;
mod move_stack;
mod output;
mod probe;
mod sync;
mod up;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Places docker compose stacks on whichever of your development hosts has room.
#[derive(Debug, Parser)]
#[command(name = "sf", version)]
struct Cli {
    /// Stable JSON output, for agents and scripts (errors included).
    #[arg(long, global = true)]
    json: bool,

    /// Path to softflow.toml (default: ~/.config/softflow/softflow.toml).
    #[arg(long, global = true, env = "SOFTFLOW_CONFIG")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Metrics of this host: CPU, RAM, disk and running containers.
    Probe,
    /// Status and placement score (0-100, higher = more free) of every configured host.
    Hosts,
    /// Stacks managed by softflow and the host each one runs on.
    Ls,
    /// Start the compose project of the current directory on a host.
    Up(up::UpArgs),
    /// Stop a softflow stack wherever it runs.
    Down(down::DownArgs),
    /// Check tools, SSH, Docker contexts, sf versions and the daemon on every host.
    Doctor,
    /// Recent logs of a stack, wherever it runs.
    Logs(logs::LogsArgs),
    /// MCP server over stdio for agents (register it with `claude mcp add softflow -- sf mcp`).
    Mcp,
    /// Move a stack and its named volumes to another host.
    Move(move_stack::MoveArgs),
    /// Code sync sessions (Mutagen) that keep remote stacks on the current code.
    Sync(sync::SyncArgs),
    /// Run the daemon that forwards ports of remote stacks to localhost (foreground).
    Daemon(DaemonArgs),
}

#[derive(Debug, clap::Args)]
struct DaemonArgs {
    #[command(subcommand)]
    action: Option<DaemonAction>,
}

#[derive(Debug, Subcommand)]
enum DaemonAction {
    /// Install `sf daemon` as a systemd user service and start it (re-run after updating sf).
    Install,
}

#[derive(Debug, serde::Serialize)]
struct InstallOutput {
    schema_version: u32,
    /// The systemd unit written, or `None` when another user's daemon serves the machine.
    unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shared_daemon_of: Option<String>,
}

async fn install_daemon(json: bool) -> anyhow::Result<()> {
    use crate::daemon::install::{Installed, install};
    let installed = install().await?;
    if json {
        let (unit, shared_daemon_of) = match installed {
            Installed::Unit(unit) => (Some(unit.display().to_string()), None),
            Installed::Shared { owner } => (None, Some(owner)),
        };
        return output::print_json(&InstallOutput {
            schema_version: softflow_core::SCHEMA_VERSION,
            unit,
            shared_daemon_of,
        });
    }
    match installed {
        Installed::Unit(unit) => println!(
            "sf daemon installed and started ({}). Logs: journalctl --user -u softflow -f",
            unit.display()
        ),
        Installed::Shared { owner } => println!(
            "Nothing to install: the sf daemon of {owner} already serves this machine ({})",
            crate::daemon::protocol::shared_socket_path().display()
        ),
    }
    Ok(())
}

/// Runs the requested command and returns the process exit code.
pub async fn run() -> ExitCode {
    let cli = Cli::parse();
    let config = cli.config.as_deref();
    let result = match &cli.command {
        Command::Probe => probe::run(cli.json).await,
        Command::Hosts => hosts::run(cli.json, config).await,
        Command::Ls => ls::run(cli.json, config).await,
        Command::Up(args) => up::run(cli.json, config, args).await,
        Command::Down(args) => down::run(cli.json, config, args).await,
        Command::Doctor => doctor::run(cli.json, config).await,
        Command::Logs(args) => logs::run(cli.json, config, args).await,
        Command::Mcp => mcp::run(config).await,
        Command::Move(args) => move_stack::run(cli.json, config, args).await,
        Command::Sync(args) => sync::run(cli.json, config, args).await,
        Command::Daemon(DaemonArgs { action: None }) => crate::daemon::run(config).await,
        Command::Daemon(DaemonArgs {
            action: Some(DaemonAction::Install),
        }) => install_daemon(cli.json).await,
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            output::print_error(cli.json, &err);
            ExitCode::FAILURE
        }
    }
}
