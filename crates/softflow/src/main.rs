//! `sf`: Softflow CLI.

mod adapters;
mod cli;
mod config;
mod error;

use std::process::ExitCode;

use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    // Logs go to stderr so they don't pollute the JSON output. Level set with SOFTFLOW_LOG (e.g. debug).
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("SOFTFLOW_LOG").unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .init();

    cli::run().await
}
