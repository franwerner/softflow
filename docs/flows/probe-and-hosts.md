# Flow: `sf probe` and `sf hosts`

## Goal

Know how many free resources each host has, to display them (`sf hosts`) and to choose
where to start a stack (`sf up`).

## `sf probe --json`

Runs on the local host and exits. Agents and scripts consume the JSON output. Example:

```json
{
  "hostname": "alpha",
  "cpu": { "cores": 16, "usage_pct": 41.2, "load_1m": 5.8 },
  "memory": { "total_mb": 31800, "available_mb": 4100 },
  "disk": { "path": "/home", "total_gb": 900, "available_gb": 210 },
  "containers_running": 24,
  "softflow_version": "0.1.0"
}
```

On a WSL2 host, `memory` also has `"windows": { "total_mb", "available_mb" }`: the memory of
the Windows machine, read through interop with `powershell.exe` (`Get-CimInstance
Win32_OperatingSystem`, about 0.7 s, run while the CPU is being measured). The VM's own
numbers miss what Windows apps use, and the VM only grows by taking memory from Windows, so
the score and the `FREE MEMORY` column use the lower of the two free values. If
`powershell.exe` does not answer, the field is left out and only the VM counts.

## `sf hosts`

```mermaid
sequenceDiagram
    actor U as User
    participant CLI as sf hosts
    participant CFG as Config
    participant L as Local host
    participant R as Remote host
    U->>CLI: sf hosts
    CLI->>CFG: read softflow.toml (host list)
    par in parallel, 3 s timeout
        CLI->>L: sf probe --json (local process)
        L-->>CLI: metrics
    and
        CLI->>R: ssh <host> ~/.cargo/bin/sf probe --json
        R-->>CLI: metrics
    end
    CLI->>CLI: compute score of each host
    CLI-->>U: table: host, CPU, free RAM, disk, containers, score
```

The remote probe runs `ssh <host> ~/.cargo/bin/sf probe --json`. Non-interactive SSH
sessions do not load the user's `PATH`, so the binary is called by its full path. This path
is configurable with `sf_path`. Each remote probe has a 3 s timeout.

## Score

The score (0 to 100, higher = more free) is computed by `core::placement`:

- 60% available RAM (relative; on WSL2, the lower of the VM's and Windows' free memory),
- 30% free CPU (100 − usage),
- 10% available disk.

A host below the minimum free RAM threshold (`min_free_mem_mb` in the config) gets a score
of 0.

## Errors

- Host that does not respond within 3 s: shown as `unavailable` with the reason (timeout,
  SSH refused, `sf` not installed).
- Invalid JSON or a different `sf` version: a warning is shown and the other hosts are
  still listed.
