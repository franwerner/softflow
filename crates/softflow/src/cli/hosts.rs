//! `sf hosts`: status and score of all machines (flow `probe-and-hosts.md`).

use std::path::Path;

use serde::Serialize;
use softflow_core::SCHEMA_VERSION;
use softflow_core::host::{HostMetrics, HostReport};
use softflow_core::placement::{self, PlacementPolicy};
use softflow_core::ports::HostProbe;
use tokio::task::JoinSet;

use super::output::{gb, print_json};
use crate::adapters::metrics::LocalProbe;
use crate::adapters::ssh::SshProbe;
use crate::config::{Config, HostConfig};

#[derive(Debug, Serialize)]
struct HostsOutput<'a> {
    schema_version: u32,
    hosts: &'a [HostReport],
}

pub async fn run(json: bool, config_path: Option<&Path>) -> anyhow::Result<()> {
    let config = Config::load(config_path)?;
    let reports = collect_reports(&config).await?;
    if json {
        print_json(&HostsOutput {
            schema_version: SCHEMA_VERSION,
            hosts: &reports,
        })
    } else {
        print_table(&reports);
        Ok(())
    }
}

/// Probes every configured host in parallel (each with its own timeout), in config order.
pub(super) async fn collect_reports(config: &Config) -> anyhow::Result<Vec<HostReport>> {
    let policy = config.placement;
    let mut tasks = JoinSet::new();
    for (index, host) in config.hosts.iter().cloned().enumerate() {
        tasks.spawn(async move { (index, report(host, policy).await) });
    }
    let mut indexed = Vec::new();
    while let Some(result) = tasks.join_next().await {
        indexed.push(result?);
    }
    indexed.sort_by_key(|(index, _)| *index);
    Ok(indexed.into_iter().map(|(_, report)| report).collect())
}

async fn report(host: HostConfig, policy: PlacementPolicy) -> HostReport {
    let result: Result<HostMetrics, String> = if host.local {
        let Ok(metrics) = LocalProbe::for_projects_dir().probe().await;
        Ok(metrics)
    } else {
        SshProbe::new(host.ssh_target(), &host.sf_path)
            .probe()
            .await
            .map_err(|err| err.to_string())
    };
    match result {
        Ok(metrics) => HostReport::Available {
            score: placement::score(&metrics, &policy),
            name: host.name,
            metrics,
        },
        Err(reason) => HostReport::Unavailable {
            name: host.name,
            reason,
        },
    }
}

fn print_table(reports: &[HostReport]) {
    println!(
        "{:<12} {:<11} {:>9} {:>17} {:>9} {:>10} {:>6}",
        "HOST", "STATUS", "CPU", "FREE MEMORY", "FREE DISK", "CONTAINERS", "SCORE"
    );
    for report in reports {
        match report {
            HostReport::Available {
                name,
                score,
                metrics,
            } => {
                let cpu = format!("{:.0}%/{}", metrics.cpu.usage_pct, metrics.cpu.cores);
                let ram = format!(
                    "{:.1}/{:.1} GB",
                    gb(metrics.memory.effective_available_mb()),
                    gb(metrics.memory.total_mb)
                );
                let disk = format!("{} GB", metrics.disk.available_gb);
                let containers = metrics
                    .containers_running
                    .map_or_else(|| "?".to_owned(), |n| n.to_string());
                println!(
                    "{name:<12} {:<11} {cpu:>9} {ram:>17} {disk:>9} {containers:>10} {score:>6}",
                    "available"
                );
            }
            HostReport::Unavailable { name, reason } => {
                println!("{name:<12} {:<11} {reason}", "unavailable");
            }
        }
    }
}
