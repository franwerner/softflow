//! `sf`: CLI de Softflow.

use clap::Parser;

/// Reparte stacks de docker compose entre tus máquinas de desarrollo.
#[derive(Debug, Parser)]
#[command(name = "sf", version)]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
    let _ = softflow_core::SCHEMA_VERSION;
}
