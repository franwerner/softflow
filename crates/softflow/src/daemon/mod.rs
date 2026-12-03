//! `sf daemon`: keeps SSH tunnels so stacks running on other hosts answer on `localhost`
//! (ADR 0007, flow `tunnels.md`).
//!
//! It reconciles instead of tracking events: the desired tunnels are recomputed from the
//! Docker labels of every host (ADR 0004) every [`RECONCILE_EVERY`] while tunnels exist
//! (every [`IDLE_RECONCILE_EVERY`] otherwise) and whenever `sf up` or `sf down` asks for it,
//! so a restarted daemon rebuilds everything by itself.

pub mod client;
pub mod install;
pub mod protocol;
mod tunnels;

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use softflow_core::error::ErrorCode;
use softflow_core::tunnel::desired_tunnels;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Mutex;

use self::protocol::{Request, Response, SHARED_DIR, shared_socket_path, socket_path};
use self::tunnels::TunnelManager;
use crate::adapters::docker;
use crate::config::Config;
use crate::error::fail;
use crate::inventory;

/// How often the desired tunnels are recomputed from the hosts while tunnels exist.
const RECONCILE_EVERY: Duration = Duration::from_secs(10);
/// How often they are recomputed while there are no tunnels: `sf up` / `sf down` trigger a
/// reconcile on demand, so idle polling only catches stacks started some other way.
const IDLE_RECONCILE_EVERY: Duration = Duration::from_secs(60);
/// How often tunnel processes are checked and failed ones retried.
const REFRESH_EVERY: Duration = Duration::from_secs(1);

type Shared = Arc<Mutex<TunnelManager>>;

/// Runs the daemon in the foreground until Ctrl+C / SIGTERM.
pub async fn run(config_path: Option<&Path>) -> anyhow::Result<()> {
    let socket = socket_path();
    if UnixStream::connect(&socket).await.is_ok() {
        return Err(fail(
            ErrorCode::Internal,
            format!("sf daemon is already running ({})", socket.display()),
        ));
    }
    // One daemon per machine: tunnels bind ports every user shares, so a second daemon
    // would only fight the first one for them.
    if let Some(owner) = client::other_users_daemon().await {
        tracing::info!(
            "the sf daemon of {owner} already serves this machine ({}); not starting another",
            shared_socket_path().display()
        );
        return Ok(());
    }
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)
        .with_context(|| format!("cannot listen on {}", socket.display()))?;
    let shared = bind_shared();
    tracing::info!(socket = %socket.display(), shared = shared.is_some(), "sf daemon started");

    let config_path: Option<PathBuf> = config_path.map(Path::to_path_buf);
    let manager: Shared = Arc::new(Mutex::new(TunnelManager::default()));

    // Background loop: periodic reconcile plus frequent refresh of the ssh processes.
    let loop_manager = manager.clone();
    let loop_config = config_path.clone();
    let background = tokio::spawn(async move {
        let mut reconcile = tokio::time::interval(RECONCILE_EVERY);
        let mut refresh = tokio::time::interval(REFRESH_EVERY);
        let mut last_reconcile: Option<Instant> = None;
        loop {
            tokio::select! {
                _ = reconcile.tick() => {
                    let idle = loop_manager.lock().await.specs().is_empty();
                    let due = last_reconcile
                        .is_none_or(|last| !idle || last.elapsed() >= IDLE_RECONCILE_EVERY);
                    if due {
                        if let Err(err) = reconcile_now(loop_config.as_deref(), &loop_manager).await {
                            tracing::warn!("reconcile failed: {err:#}");
                        }
                        last_reconcile = Some(Instant::now());
                    }
                }
                _ = refresh.tick() => loop_manager.lock().await.refresh().await,
            }
        }
    });

    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        tokio::select! {
            accepted = accept_any(&listener, shared.as_ref()) => {
                let stream = accepted?;
                let manager = manager.clone();
                let config_path = config_path.clone();
                tokio::spawn(async move {
                    if let Err(err) = serve(stream, config_path.as_deref(), &manager).await {
                        tracing::warn!("client error: {err:#}");
                    }
                });
            }
            _ = tokio::signal::ctrl_c() => break,
            _ = terminate.recv() => break,
        }
    }

    tracing::info!("sf daemon stopping");
    background.abort();
    manager.lock().await.shutdown().await;
    let _ = std::fs::remove_file(&socket);
    if shared.is_some() {
        let _ = std::fs::remove_file(shared_socket_path());
    }
    Ok(())
}

/// Also listens on the machine's shared socket when [`SHARED_DIR`] exists, readable and
/// writable by its group. Without the directory, or without permission, only the user's
/// own socket is used.
fn bind_shared() -> Option<UnixListener> {
    if !Path::new(SHARED_DIR).is_dir() {
        return None;
    }
    let path = shared_socket_path();
    // Only reached when no daemon answers there, so the file is stale.
    let _ = std::fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(err) => {
            tracing::warn!("cannot listen on {}: {err}", path.display());
            return None;
        }
    };
    if let Err(err) = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o660)) {
        tracing::warn!("cannot open {} to its group: {err}", path.display());
    }
    Some(listener)
}

/// The next connection on the user's socket or the shared one.
async fn accept_any(
    own: &UnixListener,
    shared: Option<&UnixListener>,
) -> std::io::Result<UnixStream> {
    let shared_accept = async {
        match shared {
            Some(listener) => listener.accept().await,
            None => std::future::pending().await,
        }
    };
    tokio::select! {
        accepted = own.accept() => accepted.map(|(stream, _)| stream),
        accepted = shared_accept => accepted.map(|(stream, _)| stream),
    }
}

/// Recomputes the desired tunnels from the hosts and applies them.
async fn reconcile_now(config_path: Option<&Path>, manager: &Shared) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let local = config.local_host().name.clone();
    let (stacks, errors) = inventory::collect(&config).await?;
    let (mut desired, conflicts) = desired_tunnels(&local, &stacks);
    let gateway = docker::bridge_gateway().await;

    // A host that did not answer keeps its tunnels: a network hiccup must not close them.
    let unreachable: BTreeSet<&str> = errors.iter().map(|e| e.host.as_str()).collect();
    let mut manager = manager.lock().await;
    manager.set_gateway(gateway);
    for spec in manager.specs() {
        if unreachable.contains(spec.host.as_str()) && !desired.contains(&spec) {
            desired.push(spec);
        }
    }

    let mut with_targets = Vec::with_capacity(desired.len());
    for spec in desired {
        let target = config.host(&spec.host)?.ssh_target().to_owned();
        with_targets.push((spec, target));
    }
    manager.apply(with_targets, conflicts).await;
    Ok(())
}

/// Serves one client connection: one request line, one response line.
async fn serve(
    stream: UnixStream,
    config_path: Option<&Path>,
    manager: &Shared,
) -> anyhow::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut line = String::new();
    // A client that only checks who owns the socket closes it without a request.
    if BufReader::new(reader).read_line(&mut line).await? == 0 {
        return Ok(());
    }
    let request: Request = serde_json::from_str(&line)?;

    let mut error = None;
    if let Request::Reconcile = request {
        if let Err(err) = reconcile_now(config_path, manager).await {
            error = Some(format!("{err:#}"));
        }
        // Give new ssh processes time to forward the port (or fail) before answering.
        for _ in 0..30 {
            let mut manager = manager.lock().await;
            manager.refresh().await;
            if !manager.settling() {
                break;
            }
            drop(manager);
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    let (tunnels, conflicts) = manager.lock().await.statuses();
    let response = Response {
        tunnels,
        conflicts,
        error,
    };
    let mut out = serde_json::to_string(&response)?;
    out.push('\n');
    writer.write_all(out.as_bytes()).await?;
    Ok(())
}
