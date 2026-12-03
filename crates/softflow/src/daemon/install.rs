//! `sf daemon install`: installs and starts `sf daemon` as a systemd user service.

use std::path::PathBuf;

use anyhow::Context;
use softflow_core::error::ErrorCode;
use tokio::process::Command;

use crate::error::fail;

const UNIT_NAME: &str = "softflow.service";

/// What `sf daemon install` did.
pub enum Installed {
    /// The user service was written (this path), enabled and started.
    Unit(PathBuf),
    /// Nothing: the daemon of this other user already serves the machine.
    Shared { owner: String },
}

/// Writes `~/.config/systemd/user/softflow.service`, then enables and starts it, unless
/// another user's daemon already serves the machine through the shared socket.
pub async fn install() -> anyhow::Result<Installed> {
    if let Some(owner) = super::client::other_users_daemon().await {
        return Ok(Installed::Shared { owner });
    }
    let exe = std::env::current_exe().context("cannot find the sf executable")?;
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .context("HOME is not set")?
        .join("systemd")
        .join("user");
    std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let unit = dir.join(UNIT_NAME);
    std::fs::write(&unit, unit_file(&exe.display().to_string()))
        .with_context(|| format!("cannot write {}", unit.display()))?;

    systemctl(&["daemon-reload"]).await?;
    systemctl(&["enable", "--now", UNIT_NAME]).await?;
    // Restart so a reinstall picks up a new binary.
    systemctl(&["restart", UNIT_NAME]).await?;
    Ok(Installed::Unit(unit))
}

fn unit_file(exe: &str) -> String {
    format!(
        "[Unit]
Description=Softflow daemon: SSH tunnels for stacks running on other hosts

[Service]
ExecStart={exe} daemon
# sf runs ssh non-interactively: keys with a passphrase come from the user's ssh-agent.
Environment=SSH_AUTH_SOCK=%t/ssh-agent.socket
Environment=SOFTFLOW_LOG=info
Restart=on-failure
RestartSec=3

[Install]
WantedBy=default.target
"
    )
}

async fn systemctl(args: &[&str]) -> anyhow::Result<()> {
    let output = Command::new("systemctl")
        .arg("--user")
        .args(args)
        .output()
        .await
        .context("cannot run systemctl")?;
    if output.status.success() {
        return Ok(());
    }
    Err(fail(
        ErrorCode::Internal,
        format!(
            "`systemctl --user {}` failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_runs_sf_daemon_with_the_agent_socket() {
        let unit = unit_file("/home/u/.cargo/bin/sf");
        assert!(unit.contains("ExecStart=/home/u/.cargo/bin/sf daemon\n"));
        assert!(unit.contains("SSH_AUTH_SOCK=%t/ssh-agent.socket"));
        assert!(unit.contains("WantedBy=default.target"));
    }
}
