//! `sf`: CLI de Softflow.

mod adapters;
mod cli;
mod config;

use std::process::ExitCode;

use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    // Logs a stderr para no ensuciar la salida JSON. Nivel con SOFTFLOW_LOG (ej: debug).
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("SOFTFLOW_LOG").unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .init();

    cli::run().await
}
