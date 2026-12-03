//! Local machine metrics using `sysinfo` (implements [`HostProbe`]).

use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use softflow_core::SCHEMA_VERSION;
use softflow_core::host::{CpuMetrics, DiskMetrics, HostMetrics, MemoryMetrics, WindowsMemory};
use softflow_core::ports::HostProbe;
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System};
use tokio::process::Command;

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
        // CPU usage is computed between two readings separated by a minimum interval; the
        // Docker and Windows queries run meanwhile.
        let (containers_running, windows, ()) = tokio::join!(
            docker::count_running_containers(),
            windows_memory(),
            tokio::time::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL),
        );
        system.refresh_cpu_usage();

        Ok(HostMetrics {
            schema_version: SCHEMA_VERSION,
            hostname: System::host_name().unwrap_or_else(|| "unknown".to_owned()),
            cpu: CpuMetrics {
                cores: u32::try_from(system.cpus().len()).unwrap_or(u32::MAX),
                usage_pct: system.global_cpu_usage(),
                load_1m: System::load_average().one,
            },
            memory: MemoryMetrics {
                total_mb: system.total_memory() / BYTES_PER_MB,
                available_mb: system.available_memory() / BYTES_PER_MB,
                windows,
            },
            disk: disk_metrics(&self.disk_path),
            containers_running,
            softflow_version: env!("CARGO_PKG_VERSION").to_owned(),
        })
    }
}

/// Where `powershell.exe` lives when the Windows PATH is not in the environment (SSH sessions).
const POWERSHELL_FALLBACK: &str = "/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe";
/// Prints `<total KB> <free KB>` of the Windows machine.
const WINDOWS_MEMORY_SCRIPT: &str = "$o = Get-CimInstance Win32_OperatingSystem; \
     \"$($o.TotalVisibleMemorySize) $($o.FreePhysicalMemory)\"";
const POWERSHELL_TIMEOUT: Duration = Duration::from_secs(5);

/// Memory of the Windows machine when this host runs inside WSL2 (ADR 0008), through
/// Windows interop. `None` elsewhere or if `powershell.exe` does not answer.
async fn windows_memory() -> Option<WindowsMemory> {
    let release = std::fs::read_to_string("/proc/sys/kernel/osrelease").ok()?;
    if !release.to_ascii_lowercase().contains("microsoft") {
        return None;
    }
    for program in ["powershell.exe", POWERSHELL_FALLBACK] {
        let output = Command::new(program)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                WINDOWS_MEMORY_SCRIPT,
            ])
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output();
        match tokio::time::timeout(POWERSHELL_TIMEOUT, output).await {
            Ok(Ok(output)) if output.status.success() => {
                return parse_windows_memory(&String::from_utf8_lossy(&output.stdout));
            }
            Ok(Err(err)) if err.kind() == std::io::ErrorKind::NotFound => {}
            other => {
                tracing::debug!(?other, "cannot read Windows memory");
                return None;
            }
        }
    }
    None
}

/// Parses `<total KB> <free KB>` (Windows may end the line with `\r`).
fn parse_windows_memory(text: &str) -> Option<WindowsMemory> {
    let mut numbers = text.split_whitespace().map(str::parse::<u64>);
    let total_kb = numbers.next()?.ok()?;
    let free_kb = numbers.next()?.ok()?;
    Some(WindowsMemory {
        total_mb: total_kb / 1024,
        available_mb: free_kb / 1024,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_powershell_memory_output() {
        assert_eq!(
            parse_windows_memory("16057404 6917348\r\n"),
            Some(WindowsMemory {
                total_mb: 15_681,
                available_mb: 6755,
            })
        );
        assert_eq!(parse_windows_memory(""), None);
        assert_eq!(parse_windows_memory("error text"), None);
    }
}
