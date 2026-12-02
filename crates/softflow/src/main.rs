//! `sf`: Softflow CLI.

mod adapters;
mod cli;
mod config;
mod daemon;
mod error;
mod inventory;

use std::io::IsTerminal;
use std::process::ExitCode;

use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    // Logs go to stderr so they don't pollute the JSON output. Level set with SOFTFLOW_LOG
    // (e.g. debug). No colors when stderr is not a terminal (journald, agents).
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("SOFTFLOW_LOG").unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .init();

    cli::run().await
}
