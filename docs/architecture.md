# Architecture

## Problem

There are two powerful development machines (a Linux host and a Windows host). One gets
saturated with containers while the other sits idle. Softflow spreads the `docker compose`
stacks across them based on free resources, without the developer changing how they work:
code is edited in one place and everything responds on `localhost`.

## Overview

```mermaid
flowchart LR
    subgraph ALPHA["alpha (local host)"]
        CLI1["sf (CLI)"]
        D1["sf daemon"]
        DK1["Docker Engine"]
        SRC1["Projects directory"]
    end
    subgraph BETA["beta (a Windows host, WSL2 Ubuntu)"]
        CLI2["sf (CLI)"]
        D2["sf daemon"]
        DK2["Docker Engine"]
        SRC2["Projects directory"]
    end
    CLI1 -- "docker --context (SSH)" --> DK2
    CLI2 -- "docker --context (SSH)" --> DK1
    SRC1 <-- "Mutagen" --> SRC2
    D1 -- "SSH tunnel -L" --> DK2
    D2 -- "SSH tunnel -L" --> DK1
```

All hosts are symmetric: each one has `sf`, its own Docker and the daemon. Any host can
send work to any other.

## Components

| Component | Responsibility |
|---|---|
| **Probe** (`sf probe`) | Returns the local machine's CPU, RAM, disk and containers as JSON. Invoked over SSH on each host (no resident agent). |
| **Planner** (`core::placement`) | Using each host's metrics and the compose constraints, picks the host and builds a list of steps. Pure logic. |
| **Executor** (`adapters::docker`) | Runs `docker compose` against the chosen host using `--context`. Labels containers with `softflow.*` labels. |
| **Sync** (`adapters::mutagen`) | Creates, pauses and terminates Mutagen sessions per project, at the same path on both hosts. |
| **Tunnels** (`daemon`) | Keeps port forwards (`ssh -L`) from `localhost` to the remote stacks and reconnects them if they drop. |
| **Config** (`config.rs`) | Reads `softflow.toml`: hosts, thresholds, projects pinned to a host. |
| **MCP** (`sf mcp`, phase 7) | stdio MCP server for AI agents. Another entry point: uses the core and the adapters directly (ADR 0011). |

Every command accepts `--json` with stable output (including `schema_version`), intended
for agents and scripts (ADR 0011).

## Layers (hexagonal)

```mermaid
flowchart TB
    subgraph Entry points
        CLI["cli/ (clap)"]
        DAEMON["daemon/"]
        MCP["mcp/ (rmcp, stdio)"]
    end
    subgraph Core["core/ — pure domain"]
        MODEL["host, stack, plan"]
        PLACE["placement"]
        PORTS["traits (ports)"]
    end
    subgraph Adapters
        DOCKER["docker.rs"]
        SSH["ssh.rs"]
        MUT["mutagen.rs"]
        MET["metrics.rs"]
    end
    CLI --> Core
    DAEMON --> Core
    MCP --> Core
    DOCKER -. implements .-> PORTS
    SSH -. implements .-> PORTS
    MUT -. implements .-> PORTS
    MET -. implements .-> PORTS
```

- `core/` is the `softflow-core` crate: it does no I/O and knows nothing about the adapters.
  It defines traits (`HostProbe`, `ContainerRuntime`, `SyncEngine`, `TunnelManager`) and
  the decision logic. It may only depend on `serde` and `thiserror` (ADR 0010).
- `adapters/` (in the `softflow` crate) implement those traits by calling external CLIs.
- `cli/` and `daemon/` wire up the concrete adapters and call the core.

## Folder structure

```
softflow/
├── Cargo.toml                 # workspace + [workspace.lints]
├── CLAUDE.md
├── README.md
├── justfile                   # just check = all checks
├── lefthook.yml               # git hooks
├── clippy.toml  deny.toml  rustfmt.toml  _typos.toml
├── softflow.example.toml
├── docs/
│   ├── index.md
│   ├── architecture.md
│   ├── plan.md
│   ├── adr/      (index.md + NNNN-title.md)
│   └── flows/    (index.md + flow-name.md)
├── scripts/                   # check-doc-indexes, check-core-deps, setup-windows-host...
└── crates/
    ├── softflow-core/         # pure domain (library)
    │   └── src/  lib.rs, host.rs, placement.rs, ports.rs
    └── softflow/              # `sf` binary
        └── src/  main.rs, config.rs, cli/, adapters/, daemon/, mcp/
skills/softflow/SKILL.md       # agent skill (phase 2)
```

## Dependencies

| Crate | Purpose |
|---|---|
| `clap` | CLI parsing |
| `tokio` | Async runtime (daemon, external processes in parallel) |
| `serde`, `serde_json`, `toml` | Config and JSON for `probe` / `docker` |
| `thiserror`, `anyhow` | Errors (typed in core/adapters, `anyhow` at the edge) |
| `tracing`, `tracing-subscriber` | Logs |
| `sysinfo` | Local metrics (CPU, RAM, disk) |

Docker, SSH and Mutagen are used through their CLIs (ADR 0003).

## Known limits

- **Volumes with data don't move on their own.** A stack is placed at `sf up` time and stays
  there; moving it means copying volumes, and is an explicit command (`sf move`, phase 6).
  See ADR 0005.
- **Host-bound containers** (`network_mode: host`, `docker.sock`, GPU, `devices`) don't move:
  the planner forces them to the local host.
- **Sync conflicts:** edits are made on one side only; on conflict, Mutagen keeps alpha's
  version (`two-way-resolved`, where alpha = the local host).
