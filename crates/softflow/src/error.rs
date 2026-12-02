//! Typed CLI errors: every failure carries a stable [`ErrorCode`] for `--json` output.

use softflow_core::error::ErrorCode;

use crate::adapters::compose::ComposeError;
use crate::adapters::docker::DockerError;
use crate::adapters::mutagen::SyncError;

/// An error with an explicit code, raised by commands and config loading.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct CliError {
    pub code: ErrorCode,
    pub message: String,
}

/// Builds an `anyhow::Error` carrying `code`.
pub fn fail(code: ErrorCode, message: impl Into<String>) -> anyhow::Error {
    CliError {
        code,
        message: message.into(),
    }
    .into()
}

/// Code of an error: an explicit [`CliError`] wins, then known adapter errors in the
/// chain, otherwise [`ErrorCode::Internal`].
pub fn code_of(err: &anyhow::Error) -> ErrorCode {
    if let Some(cli) = err.downcast_ref::<CliError>() {
        return cli.code;
    }
    for cause in err.chain() {
        if let Some(compose) = cause.downcast_ref::<ComposeError>() {
            return match compose {
                ComposeError::NoComposeFile(_) => ErrorCode::NoComposeFile,
                ComposeError::Docker(docker) => docker_code(docker),
            };
        }
        if let Some(docker) = cause.downcast_ref::<DockerError>() {
            return docker_code(docker);
        }
        if let Some(sync) = cause.downcast_ref::<SyncError>() {
            return match sync {
                SyncError::Unavailable(_) => ErrorCode::SyncUnavailable,
                SyncError::Timeout { .. } | SyncError::Failed { .. } | SyncError::Parse(_) => {
                    ErrorCode::SyncFailed
                }
            };
        }
    }
    ErrorCode::Internal
}

fn docker_code(err: &DockerError) -> ErrorCode {
    match err {
        DockerError::Spawn(_) | DockerError::Timeout(_) => ErrorCode::DockerUnavailable,
        DockerError::Failed { command, .. } if command == "compose config" => {
            ErrorCode::ComposeInvalid
        }
        DockerError::Failed { .. } | DockerError::Parse(_) => ErrorCode::DockerFailed,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use anyhow::Context;

    use super::*;

    #[test]
    fn explicit_code_survives_context() {
        let err = Err::<(), _>(fail(ErrorCode::AlreadyRunning, "busy"))
            .context("while starting")
            .unwrap_err();
        assert_eq!(code_of(&err), ErrorCode::AlreadyRunning);
    }

    #[test]
    fn maps_adapter_errors() {
        let no_file: anyhow::Error = ComposeError::NoComposeFile(PathBuf::from("/x")).into();
        assert_eq!(code_of(&no_file), ErrorCode::NoComposeFile);

        let invalid: anyhow::Error = ComposeError::Docker(DockerError::Failed {
            command: "compose config".into(),
            stderr: "bad yaml".into(),
        })
        .into();
        assert_eq!(code_of(&invalid), ErrorCode::ComposeInvalid);

        let timeout = Err::<(), _>(DockerError::Timeout(Duration::from_secs(5)))
            .context("cannot stop x on beta")
            .unwrap_err();
        assert_eq!(code_of(&timeout), ErrorCode::DockerUnavailable);

        let no_mutagen = Err::<(), _>(SyncError::Unavailable(std::io::ErrorKind::NotFound.into()))
            .context("cannot sync web")
            .unwrap_err();
        assert_eq!(code_of(&no_mutagen), ErrorCode::SyncUnavailable);

        let flush: anyhow::Error = SyncError::Failed {
            command: "sync flush".into(),
            stderr: "connection lost".into(),
        }
        .into();
        assert_eq!(code_of(&flush), ErrorCode::SyncFailed);
    }

    #[test]
    fn unknown_errors_are_internal() {
        assert_eq!(code_of(&anyhow::anyhow!("boom")), ErrorCode::Internal);
    }
}
