//! Stable error codes of the `sf` JSON contract (ADR 0011, `docs/error-codes.md`).
//!
//! Agents branch on these codes instead of parsing messages, so renaming or removing a
//! code is a breaking change of the JSON schema.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// `softflow.toml` could not be read.
    ConfigUnreadable,
    /// `softflow.toml` has a syntax error or breaks a rule (e.g. two local hosts).
    ConfigInvalid,
    /// `--on <host>` names a host that is not in the config.
    UnknownHost,
    /// The directory has no compose file.
    NoComposeFile,
    /// `docker compose config` rejected the compose files.
    ComposeInvalid,
    /// The stack can only run on the local host (`network_mode: host`, Docker socket, devices,
    /// GPU).
    HostTied,
    /// The project is already running on another host.
    AlreadyRunning,
    /// No softflow stack with that name exists on any reachable host.
    StackNotFound,
    /// The stack was not found and some hosts could not be queried.
    HostsUnreachable,
    /// The Docker CLI could not be run or did not answer in time.
    DockerUnavailable,
    /// A Docker or Compose command failed.
    DockerFailed,
    /// Code sync is needed but the `mutagen` CLI could not be run.
    SyncUnavailable,
    /// A Mutagen command failed or the first sync did not finish.
    SyncFailed,
    /// `sf move` must run on the host the stack was started from (its `softflow.origin`).
    NotOrigin,
    /// `sf move` would overwrite volumes that already exist on the target host.
    VolumeExists,
    /// `sf move` failed copying data or starting the stack on the target; the stack was
    /// started again on its original host.
    MoveFailed,
    /// Anything else.
    Internal,
}

impl ErrorCode {
    /// The code as it appears in JSON.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ConfigUnreadable => "config_unreadable",
            Self::ConfigInvalid => "config_invalid",
            Self::UnknownHost => "unknown_host",
            Self::NoComposeFile => "no_compose_file",
            Self::ComposeInvalid => "compose_invalid",
            Self::HostTied => "host_tied",
            Self::AlreadyRunning => "already_running",
            Self::StackNotFound => "stack_not_found",
            Self::HostsUnreachable => "hosts_unreachable",
            Self::DockerUnavailable => "docker_unavailable",
            Self::DockerFailed => "docker_failed",
            Self::SyncUnavailable => "sync_unavailable",
            Self::SyncFailed => "sync_failed",
            Self::NotOrigin => "not_origin",
            Self::VolumeExists => "volume_exists",
            Self::MoveFailed => "move_failed",
            Self::Internal => "internal",
        }
    }
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_snake_case_matching_as_str() {
        for code in [
            ErrorCode::ConfigUnreadable,
            ErrorCode::ConfigInvalid,
            ErrorCode::UnknownHost,
            ErrorCode::NoComposeFile,
            ErrorCode::ComposeInvalid,
            ErrorCode::HostTied,
            ErrorCode::AlreadyRunning,
            ErrorCode::StackNotFound,
            ErrorCode::HostsUnreachable,
            ErrorCode::DockerUnavailable,
            ErrorCode::DockerFailed,
            ErrorCode::SyncUnavailable,
            ErrorCode::SyncFailed,
            ErrorCode::NotOrigin,
            ErrorCode::VolumeExists,
            ErrorCode::MoveFailed,
            ErrorCode::Internal,
        ] {
            let json = serde_json::to_string(&code).unwrap();
            assert_eq!(json, format!("\"{}\"", code.as_str()));
        }
    }
}
