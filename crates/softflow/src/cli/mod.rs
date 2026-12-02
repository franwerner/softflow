//! CLI entry point: argument parsing and command dispatch.

mod down;
mod hosts;
mod ls;
mod output;
mod probe;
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
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            output::print_error(cli.json, &err);
            ExitCode::FAILURE
        }
    }
}
