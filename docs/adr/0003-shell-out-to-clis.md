# 0003 — Use Docker, SSH, and Mutagen through their CLIs

**Status:** Accepted (2026-12-02)

## Context

Options: libraries (`bollard` for the Docker API, `russh`/`ssh2` for SSH) or running the
CLIs. Compose only exists in full as a plugin of the Docker CLI; no Rust library
implements it. Mutagen has no stable API to use as a library. For SSH, libraries ignore
`~/.ssh/config`, ControlMaster, and the configured agents.

## Decision

Run `docker` (with `--context`), `ssh`, and `mutagen` as processes via
`tokio::process::Command`, requesting JSON output where available (`--format json`).

## Consequences

- Compose works in full (build, depends_on, profiles, env files).
- The user's own SSH config is reused (host aliases, keys, Tailscale).
- Dependency on the CLI versions: the adapters check a minimum version in `sf doctor`.
- Output parsing is encapsulated in each adapter.
