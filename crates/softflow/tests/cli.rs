//! Integration tests: run the real `sf` binary and check the JSON contract (ADR 0011) and
//! the stable error codes (`docs/error-codes.md`).
//!
//! Tests marked `#[ignore]` need a running Docker engine: `just test-docker`.

// A failing helper should fail the test loudly. The tests are synchronous, so they run
// `sf` with std's `Command` (the tokio rule of ADR 0003 is for the binary itself).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

/// A scratch folder with a `softflow.toml`, removed when dropped.
struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    fn new(name: &str, config: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sf-it-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("softflow.toml"), config).unwrap();
        Self { dir }
    }

    fn local_only(name: &str) -> Self {
        Self::new(name, "[[hosts]]\nname = \"alpha\"\nlocal = true\n")
    }

    fn write(&self, file: &str, contents: &str) {
        std::fs::write(self.dir.join(file), contents).unwrap();
    }

    /// Runs `sf --json --config <sandbox>/softflow.toml <args>` inside the sandbox.
    fn sf(&self, args: &[&str]) -> Output {
        sf_in(&self.dir, &self.dir.join("softflow.toml"), args)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn sf_in(dir: &Path, config: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sf"))
        .current_dir(dir)
        .arg("--json")
        .arg("--config")
        .arg(config)
        .args(args)
        .env_remove("COMPOSE_FILE")
        .output()
        .unwrap()
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|err| {
        panic!(
            "stdout is not JSON ({err}): {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

/// Asserts a failed command with the given stable error code.
fn assert_error(output: &Output, code: &str) {
    assert_eq!(output.status.code(), Some(1), "exit code");
    let body = json(output);
    assert_eq!(body["schema_version"], 1);
    assert_eq!(body["error"]["code"], code, "body: {body}");
    assert!(body["error"]["message"].is_string());
}

#[test]
fn probe_reports_metrics() {
    let sandbox = Sandbox::local_only("probe");
    let output = sandbox.sf(&["probe"]);
    assert!(output.status.success());
    let body = json(&output);
    assert_eq!(body["schema_version"], 1);
    assert!(body["cpu"]["cores"].as_u64().unwrap() > 0);
    assert!(body["memory"]["total_mb"].as_u64().unwrap() > 0);
}

#[test]
fn hosts_lists_the_local_host_with_a_score() {
    let sandbox = Sandbox::local_only("hosts");
    let body = json(&sandbox.sf(&["hosts"]));
    let hosts = body["hosts"].as_array().unwrap();
    assert_eq!(hosts.len(), 1);
    assert_eq!(hosts[0]["name"], "alpha");
    assert_eq!(hosts[0]["status"], "available");
    assert!(hosts[0]["score"].as_u64().unwrap() <= 100);
}

#[test]
fn up_without_a_compose_file_fails_with_no_compose_file() {
    let sandbox = Sandbox::local_only("nocompose");
    assert_error(&sandbox.sf(&["up"]), "no_compose_file");
}

#[test]
fn up_on_an_unknown_host_fails_with_unknown_host() {
    let sandbox = Sandbox::local_only("unknownhost");
    let output = sandbox.sf(&["up", "--on", "nowhere"]);
    assert_error(&output, "unknown_host");
    assert!(
        json(&output)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("alpha")
    );
}

#[test]
fn config_without_a_local_host_fails_with_config_invalid() {
    let sandbox = Sandbox::new("nolocal", "[[hosts]]\nname = \"alpha\"\n");
    assert_error(&sandbox.sf(&["hosts"]), "config_invalid");
}

#[test]
fn pin_to_an_unknown_host_fails_with_config_invalid() {
    let sandbox = Sandbox::new(
        "badpin",
        "[[hosts]]\nname = \"alpha\"\nlocal = true\n[projects.web]\npin = \"beta\"\n",
    );
    assert_error(&sandbox.sf(&["ls"]), "config_invalid");
}

#[test]
fn missing_explicit_config_fails_with_config_unreadable() {
    let sandbox = Sandbox::local_only("noconfig");
    let output = sf_in(&sandbox.dir, &sandbox.dir.join("missing.toml"), &["hosts"]);
    assert_error(&output, "config_unreadable");
}

#[test]
fn usage_errors_exit_with_2() {
    let sandbox = Sandbox::local_only("usage");
    let output = sandbox.sf(&["move", "web"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
#[ignore = "needs a running Docker engine (just test-docker)"]
fn local_stack_lifecycle() {
    let sandbox = Sandbox::local_only("lifecycle");
    let project = format!("sf-it-{}", std::process::id());
    sandbox.write(
        "compose.yaml",
        "services:\n  idle:\n    image: alpine:3\n    command: [\"sleep\", \"300\"]\n",
    );

    let up = sandbox.sf(&["up", "-p", &project]);
    assert!(
        up.status.success(),
        "{}",
        String::from_utf8_lossy(&up.stderr)
    );
    let up = json(&up);
    assert_eq!(up["host"], "alpha");
    assert_eq!(up["placement"]["reason"]["kind"], "local_preferred");

    let ls = json(&sandbox.sf(&["ls"]));
    let stack = ls["stacks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|stack| stack["project"] == project.as_str())
        .expect("stack listed by sf ls");
    assert_eq!(stack["host"], "alpha");
    assert_eq!(stack["running"], 1);

    let again = json(&sandbox.sf(&["up", "-p", &project]));
    assert_eq!(again["placement"]["reason"]["kind"], "already_running");

    let down = json(&sandbox.sf(&["down", &project]));
    assert_eq!(down["hosts"], serde_json::json!(["alpha"]));
    assert_error(&sandbox.sf(&["down", &project]), "stack_not_found");
}
