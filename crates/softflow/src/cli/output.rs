//! CLI output: stable JSON for agents or text for people (ADR 0011).

use serde::Serialize;
use softflow_core::SCHEMA_VERSION;

use crate::error::code_of;

/// Prints a value as JSON on stdout.
pub fn print_json<T: Serialize>(value: &T) -> anyhow::Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

/// Prints an error with its stable code: as JSON on stdout (so the agent can parse it) or
/// as text on stderr.
pub fn print_error(json: bool, err: &anyhow::Error) {
    let code = code_of(err);
    if json {
        let body = serde_json::json!({
            "schema_version": SCHEMA_VERSION,
            "error": { "code": code, "message": format!("{err:#}") },
        });
        println!("{body}");
    } else {
        eprintln!("error ({code}): {err:#}");
    }
}

/// Megabytes to gigabytes with one decimal, for display.
#[allow(clippy::cast_precision_loss)] // RAM/disk values of a machine
pub fn gb(mb: u64) -> f64 {
    (mb as f64 / 1024.0 * 10.0).round() / 10.0
}
