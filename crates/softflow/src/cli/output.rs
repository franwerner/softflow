//! Salida del CLI: JSON estable para agentes o texto para personas (ADR 0011).

use serde::Serialize;
use softflow_core::SCHEMA_VERSION;

/// Imprime un valor como JSON en stdout.
pub fn print_json<T: Serialize>(value: &T) -> anyhow::Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

/// Imprime un error: en JSON a stdout (para que el agente lo parsee) o en texto a stderr.
pub fn print_error(json: bool, err: &anyhow::Error) {
    if json {
        let body = serde_json::json!({
            "schema_version": SCHEMA_VERSION,
            "error": { "code": "error", "message": format!("{err:#}") },
        });
        println!("{body}");
    } else {
        eprintln!("error: {err:#}");
    }
}

/// Megabytes a gigabytes con un decimal, para mostrar.
#[allow(clippy::cast_precision_loss)] // valores de RAM/disco de una máquina
pub fn gb(mb: u64) -> f64 {
    (mb as f64 / 1024.0 * 10.0).round() / 10.0
}
