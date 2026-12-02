//! Docker Compose adapter: resolves the compose files of a project and runs
//! `docker compose` locally or against a remote host (ADR 0003).

use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use softflow_core::compose::ComposeProject;
use tokio::process::Command;

use super::docker::{DockerError, DockerTarget, last_line};

/// Files `docker compose` looks for, in order, when no `-f` is given.
const DEFAULT_FILES: [&str; 4] = [
    "compose.yaml",
    "compose.yml",
    "docker-compose.yaml",
    "docker-compose.yml",
];
const OVERRIDE_FILES: [&str; 4] = [
    "compose.override.yaml",
    "compose.override.yml",
    "docker-compose.override.yaml",
    "docker-compose.override.yml",
];

#[derive(Debug, thiserror::Error)]
pub enum ComposeError {
    #[error("no compose file in {}", .0.display())]
    NoComposeFile(PathBuf),
    #[error(transparent)]
    Docker(#[from] DockerError),
}

/// Compose files of the project in `dir`, mimicking `docker compose` discovery:
/// explicit `-f` files, then `COMPOSE_FILE`, then the default file plus its override.
pub fn discover_files(dir: &Path, explicit: &[PathBuf]) -> Result<Vec<PathBuf>, ComposeError> {
    if !explicit.is_empty() {
        return Ok(explicit.iter().map(|file| dir.join(file)).collect());
    }
    if let Some(env) = std::env::var_os("COMPOSE_FILE") {
        return Ok(std::env::split_paths(&env)
            .map(|file| dir.join(file))
            .collect());
    }
    let base = DEFAULT_FILES
        .iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
        .ok_or_else(|| ComposeError::NoComposeFile(dir.to_path_buf()))?;
    let mut files = vec![base];
    if let Some(override_file) = OVERRIDE_FILES
        .iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
    {
        files.push(override_file);
    }
    Ok(files)
}

/// How to invoke `docker compose` for one project.
#[derive(Debug, Clone)]
pub struct ComposeInvocation {
    pub dir: PathBuf,
    pub files: Vec<PathBuf>,
    pub project: Option<String>,
}

impl ComposeInvocation {
    fn command(&self, target: &DockerTarget) -> Command {
        let mut command = target.command();
        command
            .arg("compose")
            .arg("--project-directory")
            .arg(&self.dir);
        for file in &self.files {
            command.arg("--file").arg(file);
        }
        if let Some(project) = &self.project {
            command.args(["--project-name", project]);
        }
        command
    }

    /// Fully resolved project (`docker compose config --format json`), read locally.
    pub async fn config(&self) -> Result<ComposeProject, ComposeError> {
        let output = self
            .command(&DockerTarget::local())
            .args(["config", "--format", "json"])
            .output()
            .await
            .map_err(DockerError::Spawn)?;
        if !output.status.success() {
            return Err(DockerError::Failed {
                command: "compose config".to_owned(),
                stderr: last_line(&output.stderr),
            }
            .into());
        }
        Ok(serde_json::from_slice(&output.stdout).map_err(DockerError::Parse)?)
    }

    /// `docker compose up --detach` on `target`, adding `override_file` (the labels).
    pub async fn up(
        &self,
        target: &DockerTarget,
        override_file: &Path,
        extra_args: &[String],
    ) -> Result<(), ComposeError> {
        let mut command = self.command(target);
        command
            .arg("--file")
            .arg(override_file)
            .args(["up", "--detach"])
            .args(extra_args);
        run_streamed(command, "compose up").await
    }
}

/// `docker compose down` of a project by name on `target` (no compose files needed).
pub async fn down(
    target: &DockerTarget,
    project: &str,
    extra_args: &[String],
) -> Result<(), ComposeError> {
    let mut command = target.command();
    command
        .args(["compose", "--project-name", project, "down"])
        .args(extra_args);
    run_streamed(command, "compose down").await
}

/// Last `tail` log lines of a project (optionally one service), with service prefixes.
pub async fn logs(
    target: &DockerTarget,
    project: &str,
    service: Option<&str>,
    tail: u32,
) -> Result<String, ComposeError> {
    let tail = tail.to_string();
    let mut command = target.command();
    command
        .args([
            "compose",
            "--project-name",
            project,
            "logs",
            "--no-color",
            "--tail",
        ])
        .arg(&tail)
        .args(service)
        .stdin(Stdio::null());
    let output = command.output().await.map_err(DockerError::Spawn)?;
    if !output.status.success() {
        return Err(DockerError::Failed {
            command: "compose logs".to_owned(),
            stderr: last_line(&output.stderr),
        }
        .into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// `docker compose stop` of a project by name: containers stay, so `start` brings it back.
pub async fn stop(target: &DockerTarget, project: &str) -> Result<(), ComposeError> {
    let mut command = target.command();
    command.args(["compose", "--project-name", project, "stop"]);
    run_streamed(command, "compose stop").await
}

/// `docker compose start` of a project stopped with [`stop`].
pub async fn start(target: &DockerTarget, project: &str) -> Result<(), ComposeError> {
    let mut command = target.command();
    command.args(["compose", "--project-name", project, "start"]);
    run_streamed(command, "compose start").await
}

/// Runs a command sending all its output to our stderr, so stdout stays clean for `--json`.
async fn run_streamed(mut command: Command, label: &str) -> Result<(), ComposeError> {
    let stderr = std::io::stderr()
        .as_fd()
        .try_clone_to_owned()
        .map_err(DockerError::Spawn)?;
    let stderr_copy = stderr.try_clone().map_err(DockerError::Spawn)?;
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::from(stderr))
        .stderr(Stdio::from(stderr_copy))
        .status()
        .await
        .map_err(DockerError::Spawn)?;
    if status.success() {
        Ok(())
    } else {
        Err(DockerError::Failed {
            command: label.to_owned(),
            stderr: format!("exited with {status} (see docker's output above)"),
        }
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project(files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "softflow-test-{}-{}",
            std::process::id(),
            files.join("-").replace('.', "_")
        ));
        std::fs::create_dir_all(&dir).unwrap();
        for file in files {
            std::fs::write(dir.join(file), "services: {}\n").unwrap();
        }
        dir
    }

    #[test]
    fn discovers_default_file_and_override() {
        let dir = temp_project(&["docker-compose.yml", "docker-compose.override.yml"]);
        let files = discover_files(&dir, &[]).unwrap();
        assert_eq!(
            files,
            vec![
                dir.join("docker-compose.yml"),
                dir.join("docker-compose.override.yml")
            ]
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn prefers_compose_yaml_over_docker_compose_yml() {
        let dir = temp_project(&["compose.yaml", "docker-compose.yml"]);
        assert_eq!(
            discover_files(&dir, &[]).unwrap(),
            vec![dir.join("compose.yaml")]
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn explicit_files_win_and_missing_file_errors() {
        let dir = temp_project(&["other.yml"]);
        let explicit = [PathBuf::from("other.yml")];
        assert_eq!(
            discover_files(&dir, &explicit).unwrap(),
            vec![dir.join("other.yml")]
        );
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(matches!(
            discover_files(&dir, &[]),
            Err(ComposeError::NoComposeFile(_))
        ));
    }
}
