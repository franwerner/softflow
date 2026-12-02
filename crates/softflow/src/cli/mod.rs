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

/// Reparte stacks de docker compose entre tus máquinas de desarrollo.
#[derive(Debug, Parser)]
#[command(name = "sf", version)]
struct Cli {
    /// Salida en JSON estable (para agentes y scripts, ADR 0011).
    #[arg(long, global = true)]
    json: bool,

    /// Ruta a softflow.toml (por defecto ~/.config/softflow/softflow.toml).
    #[arg(long, global = true, env = "SOFTFLOW_CONFIG")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Métricas de esta máquina: CPU, RAM, disco y contenedores.
    Probe,
    /// Estado y puntaje de todas las máquinas configuradas.
    Hosts,
    /// Stacks manejados por softflow y en qué máquina corren.
    Ls,
    /// Levanta el compose del directorio actual en una máquina.
    Up(up::UpArgs),
    /// Baja un stack de softflow esté donde esté.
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
