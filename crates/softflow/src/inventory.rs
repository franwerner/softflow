//! Which softflow stack runs on which host, rebuilt from Docker labels on every host
//! (ADR 0004). Used by `sf ls`, `sf up`, `sf down` and the daemon.

use serde::Serialize;
use softflow_core::stack::{StackStatus, group_stacks};
use tokio::task::JoinSet;

use crate::config::Config;

/// A host that could not be queried.
#[derive(Debug, Clone, Serialize)]
pub struct HostError {
    pub host: String,
    pub reason: String,
}

/// Stacks of every configured host, queried in parallel. Hosts that fail go to `errors`.
/// Stacks are sorted by project, then host.
pub async fn collect(config: &Config) -> anyhow::Result<(Vec<StackStatus>, Vec<HostError>)> {
    let mut tasks = JoinSet::new();
    for host in config.hosts.clone() {
        tasks.spawn(async move {
            let result = host.docker_target().list_managed().await;
            (host.name, result)
        });
    }

    let mut stacks = Vec::new();
    let mut errors = Vec::new();
    while let Some(joined) = tasks.join_next().await {
        let (host, result) = joined?;
        match result {
            Ok(containers) => stacks.extend(group_stacks(&host, &containers)),
            Err(err) => errors.push(HostError {
                host,
                reason: err.to_string(),
            }),
        }
    }
    stacks.sort_by(|a, b| (&a.project, &a.host).cmp(&(&b.project, &b.host)));
    errors.sort_by(|a, b| a.host.cmp(&b.host));
    Ok((stacks, errors))
}
