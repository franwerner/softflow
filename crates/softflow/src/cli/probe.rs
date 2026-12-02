//! `sf probe`: metrics of the local machine (flow `probe-and-hosts.md`).

use softflow_core::ports::HostProbe;

use super::output::{gb, print_json};
use crate::adapters::metrics::LocalProbe;

pub async fn run(json: bool) -> anyhow::Result<()> {
    let Ok(metrics) = LocalProbe::for_projects_dir().probe().await;

    if json {
        return print_json(&metrics);
    }

    let containers = metrics
        .containers_running
        .map_or_else(|| "docker unreachable".to_owned(), |n| n.to_string());
    println!("host:        {}", metrics.hostname);
    println!(
        "cpu:         {} cores, {:.0}% used, load {:.1}",
        metrics.cpu.cores, metrics.cpu.usage_pct, metrics.cpu.load_1m
    );
    println!(
        "memory:      {:.1} GB free of {:.1} GB",
        gb(metrics.memory.available_mb),
        gb(metrics.memory.total_mb)
    );
    println!(
        "disk:        {} GB free of {} GB ({})",
        metrics.disk.available_gb, metrics.disk.total_gb, metrics.disk.path
    );
    println!("containers:  {containers}");
    Ok(())
}
