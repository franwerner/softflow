---
name: softflow
description: Start, stop and locate docker compose stacks across several development hosts with the `sf` CLI (Softflow). Use when you need to run a project's containers, check where a stack is running, free resources on the local machine by running a stack on another host, or see how loaded each host is. Prefer `sf up` / `sf down` over raw `docker compose up` / `down` in projects under the projects directory.
---

# Softflow (`sf`)

`sf` places `docker compose` stacks on one of several hosts (the local machine or another
machine reached over SSH) and tracks them with `softflow.*` Docker labels. Always pass
`--json` and parse the output: it is a stable contract with a `schema_version` field.

## When to use it

- You need a project's containers running → `sf up` (instead of `docker compose up -d`).
- You need to stop them → `sf down` (instead of `docker compose down`).
- You need to know what runs where, or which ports a stack exposes → `sf ls`.
- The local machine is short on RAM/CPU, or you must pick a host → `sf hosts`.

## Commands

| Command | What it does |
|---|---|
| `sf hosts --json` | CPU, RAM, disk, containers and a 0–100 score per host (higher = more free). |
| `sf ls --json` | Stacks managed by softflow: project, host, running/total services, ports, origin. |
| `sf up --json [--on <host>] [-f file] [-p name] [-- <compose up args>]` | Starts the compose project of the **current directory** on `<host>` (default: local). |
| `sf down --json [project] [-- <compose down args>]` | Stops a stack wherever it runs. Without `project`, uses the current directory's. |
| `sf probe --json` | Metrics of the local machine only. |
| `sf daemon install --json` | Installs and starts the daemon that forwards ports of remote stacks to `localhost` (systemd user service). Needed once per machine. |

Run `sf up` from the project directory (where the compose file is). Host names come from
`~/.config/softflow/softflow.toml` (`sf hosts` lists them).

## Reading the JSON

- Success: exit code `0` and a JSON object on stdout.
  - `sf up` → `{ "schema_version", "project", "host", "ports": [..], "tunnels": [{ "port", "host", "project", "state", "reason" }], "warnings": [..] }`
    — `state` is `active`, `starting` or `failed`; an active tunnel means `localhost:<port>` reaches the stack.
  - `sf down` → `{ "schema_version", "project", "hosts": [..] }`
  - `sf ls` → `{ "schema_version", "stacks": [{ "project", "host", "running", "total", "ports", "origin", "path", "tunnel" }], "errors": [{ "host", "reason" }] }`
    — `tunnel` is `active`, `starting`, `failed`, `missing`, `no_daemon`, or `null` for stacks that do not need one.
  - `sf hosts` → `{ "schema_version", "hosts": [{ "status": "available", "name", "score", "metrics" } | { "status": "unavailable", "name", "reason" }] }`
- Failure: exit code `1` and `{ "schema_version", "error": { "code", "message" } }` on stdout.
  Branch on `code`, not on the message text:

  | `code` | What to do |
  |---|---|
  | `already_running` | Ask whether to move it: `sf down <project>`, then `sf up --on <host>`. |
  | `host_tied` | Start it on the local host; use `--force` only if the user insists. |
  | `unknown_host` | Pick a host from `sf hosts`. |
  | `no_compose_file` | `cd` into the project directory or pass `-f <file>`. |
  | `compose_invalid` | The compose file is broken; show the message to the user. |
  | `stack_not_found` | Check the name with `sf ls`. |
  | `hosts_unreachable` | Some host is down; check `sf hosts`. |
  | `docker_unavailable` | Docker or the host's Docker context is not reachable. |
  | `docker_failed` | Read Docker's output on stderr and report it. |
  | `config_invalid`, `config_unreadable` | The user's `softflow.toml` needs fixing. |
  | `internal` | Unexpected; report the message. |
- Docker's own progress output goes to stderr; ignore it unless the command failed.

## Rules

- Always read `warnings` after `sf up` and relay them to the user.
- `sf up` refuses to start a project already running on another host: run `sf down` first
  if the user wants to move it.
- Stacks tied to the local host (`network_mode: host`, Docker socket, devices, GPU) are
  refused on remote hosts. Only add `--force` if the user explicitly asks.
- Never pass `-v` to `sf down` (`sf down -- -v`) unless the user explicitly asks: it deletes
  the stack's volumes and data.
- A stack on a remote host answers on `localhost:<port>` only while its tunnel is `active`.
  If `sf ls` says `no_daemon`, run `sf daemon install`. If a tunnel is `failed` because the
  local port is in use, tell the user which port and process conflict.
- Current limitation (until phase 4): code is not synced automatically, so bind mounts on a
  remote host need the same files at the same path.
