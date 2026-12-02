//! Code sync of remote stacks (ADR 0006, flow `sync.md`): what `sf up` and `sf down` do
//! with Mutagen, plus `sf sync ls` and `sf sync prune`.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Context;
use serde::Serialize;
use softflow_core::SCHEMA_VERSION;
use softflow_core::sync::{SyncAction, SyncSession, SyncSpec, plan_actions, prunable};

use super::output::print_json;
use crate::adapters::mutagen::{self, SyncError};
use crate::config::Config;
use crate::inventory;

#[derive(Debug, clap::Args)]
pub struct SyncArgs {
    #[command(subcommand)]
    action: SyncCommand,
}

#[derive(Debug, clap::Subcommand)]
enum SyncCommand {
    /// Code sync sessions created by softflow and their state.
    Ls,
    /// Remove paused sessions whose stack no longer exists (`sf down` only pauses them).
    Prune,
}

/// A sync session as shown by `sf sync ls`.
#[derive(Debug, Serialize)]
struct SessionView {
    name: String,
    project: String,
    host: String,
    root: String,
    /// `watching`, `paused`, `error`, or another Mutagen status while it works.
    state: String,
    last_error: Option<String>,
}

impl From<&SyncSession> for SessionView {
    fn from(session: &SyncSession) -> Self {
        Self {
            name: session.name.clone(),
            project: session.project().to_owned(),
            host: session.host().to_owned(),
            root: session.alpha.path.clone(),
            state: session.state().to_owned(),
            last_error: session.last_error.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
struct LsOutput {
    schema_version: u32,
    sessions: Vec<SessionView>,
}

#[derive(Debug, Serialize)]
struct PruneOutput {
    schema_version: u32,
    removed: Vec<String>,
}

pub async fn run(json: bool, config_path: Option<&Path>, args: &SyncArgs) -> anyhow::Result<()> {
    match args.action {
        SyncCommand::Ls => ls(json).await,
        SyncCommand::Prune => prune(json, config_path).await,
    }
}

async fn ls(json: bool) -> anyhow::Result<()> {
    let sessions: Vec<SessionView> = mutagen::list(None)
        .await?
        .iter()
        .map(SessionView::from)
        .collect();
    if json {
        return print_json(&LsOutput {
            schema_version: SCHEMA_VERSION,
            sessions,
        });
    }
    if sessions.is_empty() {
        println!("no sync sessions");
        return Ok(());
    }
    println!("{:<12} {:<12} {:<10} ROOT", "PROJECT", "HOST", "STATE");
    for session in &sessions {
        println!(
            "{:<12} {:<12} {:<10} {}",
            session.project, session.host, session.state, session.root
        );
        if let Some(error) = &session.last_error {
            println!("  last error: {error}");
        }
    }
    Ok(())
}

async fn prune(json: bool, config_path: Option<&Path>) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let sessions = mutagen::list(None).await?;
    let (stacks, errors) = inventory::collect(&config).await?;
    // A host that did not answer may still run the stack: keep its sessions.
    let unreachable: BTreeSet<&str> = errors.iter().map(|e| e.host.as_str()).collect();
    let running: BTreeSet<(String, String)> = stacks
        .into_iter()
        .map(|stack| (stack.project, stack.host))
        .collect();

    let mut removed = Vec::new();
    for session in prunable(&sessions, &running) {
        if unreachable.contains(session.host()) {
            continue;
        }
        mutagen::terminate(&session.name).await?;
        removed.push(session.name.clone());
    }

    if json {
        return print_json(&PruneOutput {
            schema_version: SCHEMA_VERSION,
            removed,
        });
    }
    if removed.is_empty() {
        println!("nothing to prune");
    } else {
        println!("removed {}", removed.join(", "));
    }
    Ok(())
}

/// Makes sure the session of `spec` exists, runs, and has finished a full sync, so the
/// stack starts with the current code. Returns the session state.
pub async fn ensure(spec: &SyncSpec) -> anyhow::Result<String> {
    let existing = mutagen::list(Some(&spec.project)).await?;
    for action in plan_actions(spec, &existing) {
        match action {
            SyncAction::Terminate(name) => mutagen::terminate(&name).await,
            SyncAction::Resume(name) => mutagen::resume(&name).await,
            SyncAction::Create => {
                eprintln!("syncing {} to {} (first sync)...", spec.root, spec.host);
                mutagen::create(spec).await
            }
        }
        .with_context(|| format!("cannot sync {} to {}", spec.root, spec.host))?;
    }
    mutagen::flush(&spec.name)
        .await
        .with_context(|| format!("cannot sync {} to {}", spec.root, spec.host))?;
    let state = mutagen::list(Some(&spec.project))
        .await?
        .iter()
        .find(|session| session.name == spec.name)
        .map_or_else(
            || "unknown".to_owned(),
            |session| session.state().to_owned(),
        );
    Ok(state)
}

/// Pauses the running sync sessions of `project` (used by `sf down`) and returns their
/// names. Without Mutagen there is nothing to pause.
pub async fn pause_project(project: &str) -> anyhow::Result<Vec<String>> {
    let sessions = match mutagen::list(Some(project)).await {
        Ok(sessions) => sessions,
        Err(SyncError::Unavailable(_)) => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };
    let mut paused = Vec::new();
    for session in sessions.iter().filter(|session| !session.paused) {
        mutagen::pause(&session.name).await?;
        paused.push(session.name.clone());
    }
    Ok(paused)
}
