# Plan

Phases in order. Each one ends with something usable and its "done" criteria.

## Status

| Phase | Status |
|---|---|
| 0 | Done: Windows host with WSL2 Ubuntu, Docker and sshd on 2222; reachable over LAN and Tailscale. |
| 1 | Done. |
| 2 | Done: a stack started with `sf up --on <remote>`, listed by `sf ls` and stopped with `sf down`. The agent skill exists. |
| 3 | Done: `sf daemon` (systemd user service via `sf daemon install`) reconciles `ssh -L` tunnels; verified with a stack on a remote host answering on `localhost`, reconnection and port-in-use reporting. |
| 4 | Done: `sf up` syncs the project folder with Mutagen before starting a remote stack, `sf down` pauses it, `sf sync ls`/`prune`; verified with a nodemon server on a remote host reloading ~150 ms after each edit on the origin. |
| 5 | Done: `sf up` without `--on` places the stack (already running, pin, local constraints, missing Mutagen, `prefer_local_above`, best score) and explains why; verified with a stack sent to a remote host when the local one was busy and a `network_mode: host` stack kept local. |
| 6 | Done: `sf move` (named volumes copied with tar, rollback on failure, `--overwrite-volumes`, `--cleanup`), `sf doctor`, CLI integration tests (`just test-docker` for the ones that start containers); verified moving a Postgres database between hosts and back with identical data. |
| 7 | Done: `sf mcp` (rmcp, stdio) with `sf_hosts`, `sf_ls`, `sf_up`, `sf_down`, `sf_logs`, `sf_move`, `sf_doctor`, plus `sf logs`; verified with an MCP client running a stack's whole lifecycle through tools only. |

## Phase 0 — Prepare the Windows host

- WSL2 + Ubuntu, Docker Engine, `sshd` on port 2222, mirrored networking mode, automatic
  startup (flow [`setup-windows-host.md`](flows/setup-windows-host.md)).
- Script `scripts/setup-windows-host.ps1` (idempotent).
- On the local host (alpha): SSH alias `beta` and `docker context create beta`.

**Done when:** from alpha, `docker --context beta run --rm hello-world` works and
`ssh beta` logs in without a password.

## Phase 1 — Skeleton, `sf probe` and `sf hosts`

- Rust project with the hexagonal structure (ADR 0002), lints, and `cargo test` green.
- `sf probe --json` with local metrics.
- `softflow.example.toml` and config loading.
- `sf hosts`: local probe plus remote probes over SSH in parallel, with a score.

**Done when:** `sf hosts` shows the local host (and beta, if it already exists) with CPU,
RAM, disk and score; an unreachable host appears as "unavailable" without breaking the command.

## Phase 2 — `sf up` / `sf down` / `sf ls` with manual host

- Compose analysis (`docker compose config --format json`).
- `sf up --on <host>`: start with `softflow.*` labels using `--context`.
- `sf ls` reads labels from all hosts (ADR 0004).
- `sf down` finds the host by label.

- `--json` for `up`, `down` and `ls` (ADR 0011).
- Skill `skills/softflow/SKILL.md` for Claude Code.

**Done when:** a Supabase stack from a worktree starts on beta with `sf up --on beta`,
shows up in `sf ls`, `sf down` stops it, and an agent with the skill can do the same by
reading the JSON.

## Phase 3 — Tunnels (`sf daemon`)

- Daemon with a Unix socket, a `systemd --user` service.
- `ssh -L` tunnels per published port, with reconnection (flow [`tunnels.md`](flows/tunnels.md)).
- `sf up` and `sf down` open and close tunnels.

**Done when:** with a stack on beta, `psql -h localhost -p <port>` from alpha connects,
and the tunnel recovers on its own if it drops.

## Phase 4 — Code sync (Mutagen)

- Mutagen adapter: create, flush, pause, terminate (flow [`sync.md`](flows/sync.md)).
- `sf up` syncs before starting a remote stack with bind mounts.

**Done when:** a frontend with hot reload running on beta reloads when a file is edited on alpha.

## Phase 5 — Automatic placement

- Score per host and rules (flow [`up.md`](flows/up.md)): `pin`, host constraints,
  `prefer_local_above`.
- `sf up` without `--on` picks a host by itself and explains why.

**Done when:** `sf up` sends an unconstrained stack to beta when alpha has little RAM, and
keeps one with `network_mode: host` local.

## Phase 6 — `sf move` and polish

- `sf move` with volume copying (flow [`move.md`](flows/move.md)).
- `sf doctor` (versions of docker, ssh and mutagen; connectivity; config).
- Integration tests.

**Done when:** a Supabase stack with data moves to another host without losing the database.

## Phase 7 — `sf mcp` for agents

- stdio MCP server with `rmcp` (ADR 0011).
- Tools: `sf_hosts`, `sf_ls`, `sf_up`, `sf_down`, `sf_logs`, with the same JSON schemas as the CLI.
- Instructions to register it in Claude Code (`claude mcp add softflow -- sf mcp`).

**Done when:** an agent without shell access starts and stops a stack using only the MCP tools.

## Estimate

| Phases | Approx. lines of Rust |
|--------|------------------------|
| 1–2 (MVP) | ~1,500 |
| 3–5 (daily use) | ~3,500–4,500 |
| 6 (complete) | ~6,000–8,000 |
| 7 (MCP) | +500–800 |
