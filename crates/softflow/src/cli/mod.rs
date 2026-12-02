//! Punto de entrada del CLI: parseo de argumentos y despacho de comandos.

mod output;
mod probe;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Reparte stacks de docker compose entre tus máquinas de desarrollo.
#[derive(Debug, Parser)]
#[command(name = "sf", version)]
struct Cli {
    /// Salida en JSON estable (para agentes y scripts, ADR 0011).
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Métricas de esta máquina: CPU, RAM, disco y contenedores.
    Probe,
}

/// Ejecuta el comando pedido y devuelve el código de salida.
pub async fn run() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Probe => probe::run(cli.json).await,
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            output::print_error(cli.json, &err);
            ExitCode::FAILURE
        }
    }
}
