//! `sf mcp`: MCP server over stdio for agents (ADR 0011).
//!
//! Each tool runs `sf --json <command>` as a child process and returns its JSON as the
//! structured result, so the MCP tools have exactly the CLI's contract (same fields, same
//! error codes) and nothing a command prints (Docker progress) can corrupt the MCP stream
//! on stdout.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use anyhow::Context;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ErrorData, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::process::Command;

/// Lines of `sf`'s stderr (Docker output) attached to a failed tool call.
const STDERR_TAIL: usize = 20;

const INSTRUCTIONS: &str = "Softflow places docker compose stacks on whichever development host \
has room and forwards their ports to localhost. Use sf_up instead of `docker compose up` \
(pass the absolute project folder as `path`), sf_down instead of `docker compose down` (the \
project name or the same `path`), sf_ls \
to see what runs where, sf_hosts for free resources. Results are the JSON of `sf --json`; on \
failure, branch on error.code. Relay `warnings` and `placement.reason` to the user.";

pub async fn run(config_path: Option<&Path>) -> anyhow::Result<()> {
    let server = SoftflowMcp::new(config_path.map(Path::to_path_buf))?;
    let service = server
        .serve(rmcp::transport::stdio())
        .await
        .context("cannot start the MCP server on stdio")?;
    service.waiting().await.context("MCP server stopped")?;
    Ok(())
}

#[derive(Clone)]
struct SoftflowMcp {
    sf: PathBuf,
    config: Option<PathBuf>,
    #[allow(dead_code)] // read by the code `tool_handler` generates
    tool_router: ToolRouter<Self>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct UpParams {
    /// Absolute path of the project folder (where the compose file is).
    path: String,
    /// Host to start it on. Omit to let Softflow choose (recommended).
    on: Option<String>,
    /// Project name, like `docker compose -p`.
    project: Option<String>,
    /// Compose files relative to `path`, like `docker compose -f`.
    #[serde(default)]
    files: Vec<String>,
    /// Start on another host even if the stack is tied to the local one. Only if the user asks.
    #[serde(default)]
    force: bool,
    /// Do not sync the project folder to a remote host.
    #[serde(default)]
    no_sync: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct DownParams {
    /// Project name, as listed by `sf_ls`. Give this or `path`.
    project: Option<String>,
    /// Absolute project folder, as passed to `sf_up`. Used when `project` is omitted.
    path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct LogsParams {
    /// Project name, as listed by `sf_ls`.
    project: String,
    /// Only this service.
    service: Option<String>,
    /// Lines per service (default 100).
    tail: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct MoveParams {
    /// Project name, as listed by `sf_ls`.
    project: String,
    /// Host to move it to.
    to: String,
    /// Replace same-named volumes on the target. Deletes data there: only if the user agrees.
    #[serde(default)]
    overwrite_volumes: bool,
}

#[tool_router]
impl SoftflowMcp {
    fn new(config: Option<PathBuf>) -> anyhow::Result<Self> {
        Ok(Self {
            sf: std::env::current_exe().context("cannot find the sf executable")?,
            config,
            tool_router: Self::tool_router(),
        })
    }

    /// Free CPU, RAM and disk of every host, with a 0-100 placement score (higher = more free).
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn sf_hosts(&self) -> Result<CallToolResult, ErrorData> {
        self.sf(&["hosts"], None).await
    }

    /// Stacks managed by Softflow: host, running services, ports and tunnel state.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn sf_ls(&self) -> Result<CallToolResult, ErrorData> {
        self.sf(&["ls"], None).await
    }

    /// Start the compose project in `path` on the best host (or `on`); remote stacks get their
    /// code synced and their ports forwarded to localhost.
    #[tool(annotations(destructive_hint = false, open_world_hint = false))]
    async fn sf_up(
        &self,
        Parameters(params): Parameters<UpParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = project_folder(&params.path)?;
        let mut args = vec!["up".to_owned()];
        if let Some(on) = params.on {
            args.extend(["--on".to_owned(), on]);
        }
        if let Some(project) = params.project {
            args.extend(["--project".to_owned(), project]);
        }
        for file in params.files {
            args.extend(["--file".to_owned(), file]);
        }
        if params.force {
            args.push("--force".to_owned());
        }
        if params.no_sync {
            args.push("--no-sync".to_owned());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.sf(&args, Some(&path)).await
    }

    /// Stop a stack wherever it runs (its volumes and data are kept). Give the project name
    /// or the project folder.
    #[tool(annotations(destructive_hint = false, open_world_hint = false))]
    async fn sf_down(
        &self,
        Parameters(params): Parameters<DownParams>,
    ) -> Result<CallToolResult, ErrorData> {
        match (params.project, params.path) {
            (Some(project), _) => self.sf(&["down", &project], None).await,
            // `sf down` without a name stops the project of its working directory.
            (None, Some(path)) => self.sf(&["down"], Some(&project_folder(&path)?)).await,
            (None, None) => Err(ErrorData::invalid_params(
                "give `project` (as listed by sf_ls) or `path` (the project folder)",
                None,
            )),
        }
    }

    /// Recent logs of a stack, wherever it runs.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn sf_logs(
        &self,
        Parameters(params): Parameters<LogsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let tail = params.tail.unwrap_or(100).to_string();
        let mut args = vec!["logs", params.project.as_str(), "--tail", tail.as_str()];
        if let Some(service) = params.service.as_deref() {
            args.extend(["--service", service]);
        }
        self.sf(&args, None).await
    }

    /// Move a running stack and its named volumes to another host. The originals stay on the
    /// source host.
    #[tool(annotations(destructive_hint = true, open_world_hint = false))]
    async fn sf_move(
        &self,
        Parameters(params): Parameters<MoveParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut args = vec!["move", params.project.as_str(), "--to", params.to.as_str()];
        if params.overwrite_volumes {
            args.push("--overwrite-volumes");
        }
        self.sf(&args, None).await
    }

    /// Check docker, compose, mutagen, the ssh-agent, the daemon, and SSH/sf/Docker on every
    /// host, with how to fix each problem.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn sf_doctor(&self) -> Result<CallToolResult, ErrorData> {
        self.sf(&["doctor"], None).await
    }
}

impl SoftflowMcp {
    /// Runs `sf --json [--config ..] <args>` and turns its JSON into the tool result.
    async fn sf(&self, args: &[&str], cwd: Option<&Path>) -> Result<CallToolResult, ErrorData> {
        let mut command = Command::new(&self.sf);
        command.arg("--json");
        if let Some(config) = &self.config {
            command.arg("--config").arg(config);
        }
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(dir) = cwd {
            command.current_dir(dir);
        }
        let output = command
            .output()
            .await
            .map_err(|err| ErrorData::internal_error(format!("cannot run sf: {err}"), None))?;

        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = stderr.lines().rev().take(STDERR_TAIL).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        match serde_json::from_slice::<Value>(&output.stdout) {
            Ok(value) if output.status.success() => Ok(CallToolResult::structured(value)),
            Ok(mut value) => {
                if let Some(object) = value.as_object_mut() {
                    object.insert("stderr".to_owned(), json!(tail.join("\n")));
                }
                Ok(CallToolResult::structured_error(value))
            }
            // Usage errors (exit 2) are not JSON: return the parser's message as text.
            Err(_) => Ok(CallToolResult::error(vec![ContentBlock::text(format!(
                "sf {} failed ({}): {}",
                args.join(" "),
                output.status,
                tail.join("\n")
            ))])),
        }
    }
}

/// A tool's `path` argument: it must name an existing absolute folder.
fn project_folder(path: &str) -> Result<PathBuf, ErrorData> {
    let folder = PathBuf::from(path);
    if folder.is_absolute() && folder.is_dir() {
        return Ok(folder);
    }
    Err(ErrorData::invalid_params(
        format!("`path` must be an existing absolute folder: {path}"),
        None,
    ))
}

#[tool_handler]
#[allow(clippy::unused_async_trait_impl)] // the methods `tool_handler` generates
impl ServerHandler for SoftflowMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("softflow", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}
