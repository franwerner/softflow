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
| `sf up --json [--on <host>] [-f file] [-p name] [-- <compose up args>]` | Starts the compose project of the **current directory** on `<host>`; without `--on`, Softflow picks the host and says why in `placement`. |
| `sf down --json [project] [-- <compose down args>]` | Stops a stack wherever it runs. Without `project`, uses the current directory's. |
| `sf move --json <project> --to <host> [--overwrite-volumes]` | Moves a running stack and its named volumes to another host (originals kept). |
| `sf move --json <project> --cleanup` | Deletes the volume copies a move left on hosts where the stack is not running. |
| `sf logs --json <project> [--service s] [--tail n]` | Recent logs of a stack, wherever it runs. |
| `sf doctor --json` | Checks docker, compose, mutagen, ssh-agent, the daemon, and SSH/`sf`/Docker on every host. |
| `sf sync ls --json` | Code sync sessions (Mutagen) of remote stacks: project, host, root, state. |
| `sf sync prune --json` | Removes paused sync sessions whose stack no longer exists. |
| `sf probe --json` | Metrics of the local machine only. |
| `sf daemon install --json` | Installs and starts the daemon that forwards ports of remote stacks to `localhost` (systemd user service). Needed once per machine; returns `"unit": null, "shared_daemon_of": "<user>"` without installing when another user's daemon already serves the machine. |

If the `softflow` MCP server is connected (tools `sf_hosts`, `sf_ls`, `sf_up`, `sf_down`,
`sf_logs`, `sf_move`, `sf_doctor`), prefer the tools: they return the same JSON as below.
`sf_up` takes the absolute project folder as `path`; `sf_down` takes the project name
(`project`) or that same `path`.

Run `sf up` from the project directory (where the compose file is). Host names come from
`~/.config/softflow/softflow.toml` (`sf hosts` lists them).

## Reading the JSON

- Success: exit code `0` and a JSON object on stdout.
  - `sf up` → `{ "schema_version", "project", "host", "placement": { "host", "reason": { "kind", .. } }, "ports": [..], "sync": { "session", "root", "state" } | null, "tunnels": [{ "port", "host", "project", "state", "reason" }], "warnings": [..] }`
    — tunnel `state` is `active`, `starting` or `failed`; an active tunnel means `localhost:<port>` reaches the stack.
    `sync` is set when the project folder was synced to a remote host.
  - `sf down` → `{ "schema_version", "project", "hosts": [..], "paused_syncs": [..] }`
  - `sf sync ls` → `{ "schema_version", "sessions": [{ "name", "project", "host", "root", "state", "last_error" }] }`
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
  | `not_origin` | Run `sf move` on the host named in the message. |
  | `volume_exists` | Ask the user before retrying with `--overwrite-volumes` (it replaces data on the target). |
  | `move_failed` | The stack is back on its original host; report the cause. |
  | `sync_unavailable` | Mutagen is missing on this host; tell the user to install it. |
  | `sync_failed` | Code sync failed; report the message and `sf sync ls`. |
  | `config_invalid`, `config_unreadable` | The user's `softflow.toml` needs fixing. |
  | `internal` | Unexpected; report the message. |
- Docker's own progress output goes to stderr; ignore it unless the command failed.

## Rules

- Prefer plain `sf up` and let Softflow choose; tell the user where the stack went and the
  `placement.reason` (e.g. `best_score`: the local machine was busy). Use `--on` only when
  the user names a host.
- Always read `warnings` after `sf up` and relay them to the user.
- `sf up` refuses to start a project already running on another host: run `sf down` first
  if the user wants to move it.
- Stacks tied to the local host (`network_mode: host`, Docker socket, devices, GPU) are
  refused on remote hosts. Only add `--force` if the user explicitly asks.
- To free a host, prefer `sf move <project> --to <host>` over `sf down` + `sf up`: it keeps
  the data. Only run `--cleanup` or `--overwrite-volumes` when the user agrees, since both
  delete volumes.
- When something fails for unclear reasons (SSH, Docker context, versions), run
  `sf doctor --json` and relay the checks with `status` `fail` or `warn`.
- Never pass `-v` to `sf down` (`sf down -- -v`) unless the user explicitly asks: it deletes
  the stack's volumes and data.
- A stack on a remote host answers on `localhost:<port>` only while its tunnel is `active`.
  If `sf ls` says `no_daemon`, run `sf daemon install` (it does nothing when the machine
  already shares another user's daemon; then report that daemon's owner). If a tunnel is `failed` because the
  local port is in use, tell the user which port and process conflict.
- On a remote host, `sf up` syncs the project folder first (the first time can take a
  while on a large project). Edit files on the local host only: the local copy wins
  conflicts. Bind mounts outside the project folder are not synced (`sf up` warns).
- Hot reload on a remote host needs a watcher that follows file renames (Vite, Next.js,
  nodemon); `node --watch` reloads only once.
- The sync is two-way: what a remote container writes inside the project folder comes back
  to the local host. If a stack writes uploads, logs or database files there, suggest adding
  those folders to `sync_ignore` under `[projects.<name>]` in `softflow.toml`.
- A local container reaches a remote stack's port at `host.docker.internal:<port>` only with
  `extra_hosts: ["host.docker.internal:host-gateway"]`, and only if the host firewall lets
  Docker networks reach the bridge gateway (`sf daemon` listens there too).
