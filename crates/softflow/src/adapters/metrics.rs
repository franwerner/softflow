//! Local machine metrics using `sysinfo` (implements [`HostProbe`]).

use std::convert::Infallible;
use std::path::{Path, PathBuf};

use softflow_core::SCHEMA_VERSION;
use softflow_core::host::{CpuMetrics, DiskMetrics, HostMetrics, MemoryMetrics};
use softflow_core::ports::HostProbe;
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System};

use super::docker;

const BYTES_PER_MB: u64 = 1024 * 1024;
const BYTES_PER_GB: u64 = 1024 * 1024 * 1024;

/// Measures the machine where `sf` runs.
#[derive(Debug, Clone)]
pub struct LocalProbe {
    /// Folder whose disk is measured (the projects folder).
    disk_path: PathBuf,
}

impl LocalProbe {
    /// Measures the disk of `~/proyectos` (or of `$HOME` if it does not exist).
    pub fn for_projects_dir() -> Self {
        let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
        let projects = home.join("proyectos");
        let disk_path = if projects.is_dir() { projects } else { home };
        Self { disk_path }
    }
}

impl HostProbe for LocalProbe {
    type Error = Infallible;

    async fn probe(&self) -> Result<HostMetrics, Infallible> {
        tracing::debug!(disk_path = %self.disk_path.display(), "probing local host");

        let mut system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        );
        // CPU usage is computed between two readings separated by a minimum interval.
        tokio::time::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL).await;
        system.refresh_cpu_usage();

        let containers_running = docker::count_running_containers().await;

        Ok(HostMetrics {
            schema_version: SCHEMA_VERSION,
            hostname: System::host_name().unwrap_or_else(|| "desconocido".to_owned()),
            cpu: CpuMetrics {
                cores: u32::try_from(system.cpus().len()).unwrap_or(u32::MAX),
                usage_pct: system.global_cpu_usage(),
                load_1m: System::load_average().one,
            },
            memory: MemoryMetrics {
                total_mb: system.total_memory() / BYTES_PER_MB,
                available_mb: system.available_memory() / BYTES_PER_MB,
            },
            disk: disk_metrics(&self.disk_path),
            containers_running,
            softflow_version: env!("CARGO_PKG_VERSION").to_owned(),
        })
    }
}

/// Metrics of the disk that contains `path` (the most specific mount point).
fn disk_metrics(path: &Path) -> DiskMetrics {
    let disks = Disks::new_with_refreshed_list();
    let disk = disks
        .list()
        .iter()
        .filter(|disk| path.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len());

    match disk {
        Some(disk) => DiskMetrics {
            path: disk.mount_point().display().to_string(),
            total_gb: disk.total_space() / BYTES_PER_GB,
            available_gb: disk.available_space() / BYTES_PER_GB,
        },
        None => DiskMetrics {
            path: path.display().to_string(),
            total_gb: 0,
            available_gb: 0,
        },
    }
}
