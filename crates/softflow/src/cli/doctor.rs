//! `sf doctor`: checks what Softflow depends on, on this host and on every configured one
//! (tools, SSH, Docker contexts, `sf` versions, the daemon), and says how to fix each problem.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use softflow_core::SCHEMA_VERSION;
use softflow_core::ports::HostProbe;
use tokio::process::Command;
use tokio::task::JoinSet;

use super::output::print_json;
use crate::adapters::ssh::SshProbe;
use crate::config::{Config, HostConfig};
use crate::daemon::client;
use crate::daemon::protocol::Request;

const CHECK_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Ok,
    /// Works, but some feature will not (e.g. no Mutagen: no code sync).
    Warn,
    /// Softflow cannot use this host until it is fixed.
    Fail,
}

#[derive(Debug, Serialize)]
struct Check {
    host: String,
    name: &'static str,
    status: Status,
    detail: String,
}

#[derive(Debug, Serialize)]
struct DoctorOutput {
    schema_version: u32,
    /// `false` when any check failed.
    healthy: bool,
    checks: Vec<Check>,
}

pub async fn run(json: bool, config_path: Option<&Path>) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let local = config.local_host().clone();
    let remote: Vec<HostConfig> = config.hosts.iter().filter(|h| !h.local).cloned().collect();

    let mut checks = local_checks(&local.name, !remote.is_empty()).await;
    let mut tasks = JoinSet::new();
    for (index, host) in remote.into_iter().enumerate() {
        tasks.spawn(async move { (index, remote_checks(host).await) });
    }
    let mut per_host = Vec::new();
    while let Some(joined) = tasks.join_next().await {
        per_host.push(joined?);
    }
    per_host.sort_by_key(|(index, _)| *index);
    checks.extend(per_host.into_iter().flat_map(|(_, checks)| checks));

    let output = DoctorOutput {
        schema_version: SCHEMA_VERSION,
        healthy: checks.iter().all(|check| check.status != Status::Fail),
        checks,
    };
    if json {
        return print_json(&output);
    }
    for check in &output.checks {
        let status = match check.status {
            Status::Ok => "ok",
            Status::Warn => "warn",
            Status::Fail => "FAIL",
        };
        println!(
            "{status:<5} {:<12} {:<14} {}",
            check.host, check.name, check.detail
        );
    }
    if !output.healthy {
        println!("\nsome checks failed: the hosts marked FAIL cannot be used until fixed");
    }
    Ok(())
}

async fn local_checks(host: &str, has_remotes: bool) -> Vec<Check> {
    let check = |name, status, detail: String| Check {
        host: host.to_owned(),
        name,
        status,
        detail,
    };
    let mut checks = Vec::new();

    checks.push(
        match capture("docker", &["version", "--format", "{{.Server.Version}}"]).await {
            Ok(version) => check("docker", Status::Ok, format!("engine {version}")),
            Err(err) => check("docker", Status::Fail, format!("{err}; start Docker")),
        },
    );
    checks.push(
        match capture("docker", &["compose", "version", "--short"]).await {
            Ok(version) => check("compose", Status::Ok, format!("docker compose {version}")),
            Err(err) => check(
                "compose",
                Status::Fail,
                format!("{err}; install the compose plugin"),
            ),
        },
    );
    checks.push(match capture("mutagen", &["version"]).await {
        Ok(version) => check("mutagen", Status::Ok, format!("mutagen {version}")),
        Err(_) => check(
            "mutagen",
            Status::Warn,
            "not installed: stacks that bind-mount code stay on this host".to_owned(),
        ),
    });
    if has_remotes {
        checks.push(match run_status("ssh-add", &["-l"]).await {
            Some(0) => check("ssh-agent", Status::Ok, "has keys loaded".to_owned()),
            Some(1) => check(
                "ssh-agent",
                Status::Warn,
                "running without keys: a key with a passphrase needs `ssh-add`".to_owned(),
            ),
            _ => check(
                "ssh-agent",
                Status::Warn,
                "not reachable (SSH_AUTH_SOCK): fine only if your key has no passphrase".to_owned(),
            ),
        });
        checks.push(match client::request(Request::Status).await {
            Ok(response) => check(
                "daemon",
                Status::Ok,
                match client::other_users_daemon().await {
                    Some(owner) => format!(
                        "shared daemon of {owner}, {} tunnel(s)",
                        response.tunnels.len()
                    ),
                    None => format!("running, {} tunnel(s)", response.tunnels.len()),
                },
            ),
            Err(err) => check(
                "daemon",
                Status::Warn,
                format!("{err}: remote stacks will not answer on localhost"),
            ),
        });
    }
    checks
}

async fn remote_checks(host: HostConfig) -> Vec<Check> {
    let check = |name, status, detail: String| Check {
        host: host.name.clone(),
        name,
        status,
        detail,
    };
    let mut checks = Vec::new();

    let ssh = capture(
        "ssh",
        &[
            "-o",
            "BatchMode=yes",
            "-o",
            "ConnectTimeout=5",
            host.ssh_target(),
            "true",
        ],
    )
    .await;
    if let Err(err) = ssh {
        checks.push(check(
            "ssh",
            Status::Fail,
            format!("{err}; check `ssh {}` and the SSH alias", host.ssh_target()),
        ));
        return checks;
    }
    checks.push(check(
        "ssh",
        Status::Ok,
        format!("ssh {} works", host.ssh_target()),
    ));

    checks.push(
        match SshProbe::new(host.ssh_target(), &host.sf_path)
            .probe()
            .await
        {
            Ok(metrics) if metrics.softflow_version == env!("CARGO_PKG_VERSION") => {
                check("sf", Status::Ok, format!("sf {}", metrics.softflow_version))
            }
            Ok(metrics) => check(
                "sf",
                Status::Warn,
                format!(
                    "sf {} there, {} here: install the same version",
                    metrics.softflow_version,
                    env!("CARGO_PKG_VERSION")
                ),
            ),
            Err(err) => check(
                "sf",
                Status::Fail,
                format!("{err}; install sf at {} (sf_path)", host.sf_path),
            ),
        },
    );

    let target = host.docker_target();
    let mut docker = target.command();
    docker.args(["version", "--format", "{{.Server.Version}}"]);
    checks.push(match capture_command(docker).await {
        Ok(version) => check(
            "docker",
            Status::Ok,
            format!("engine {version} via its context"),
        ),
        Err(err) => check(
            "docker",
            Status::Fail,
            format!(
                "{err}; create it: docker context create {} --docker host=ssh://{}",
                host.name,
                host.ssh_target()
            ),
        ),
    });
    checks
}

/// Runs a program and returns its trimmed stdout, or why it failed.
async fn capture(program: &str, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new(program);
    command.args(args);
    capture_command(command).await
}

async fn capture_command(mut command: Command) -> Result<String, String> {
    let output = command.stdin(Stdio::null()).kill_on_drop(true).output();
    match tokio::time::timeout(CHECK_TIMEOUT, output).await {
        Err(_) => Err(format!("no answer within {}s", CHECK_TIMEOUT.as_secs())),
        Ok(Err(err)) => Err(format!("cannot run it ({err})")),
        Ok(Ok(output)) if output.status.success() => {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
        }
        Ok(Ok(output)) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(stderr
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("failed")
                .trim()
                .to_owned())
        }
    }
}

/// Exit code of a program, or `None` if it could not run.
async fn run_status(program: &str, args: &[&str]) -> Option<i32> {
    let status = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .status();
    tokio::time::timeout(CHECK_TIMEOUT, status)
        .await
        .ok()?
        .ok()?
        .code()
}
