# Flow: code sync with Mutagen

## Goal

Make the project's code exist, identical and at the same absolute path, on the host where
the stack runs (ADR 0006), so bind mounts and hot reload work without touching the compose
file.

## What gets synced

- **Root:** the directory `sf up` runs from (the compose project directory), at the same
  absolute path on the other host.
- A session is created only when the stack runs on another host **and** bind-mounts
  something inside the root. Bind mounts outside the root are not synced: `sf up` warns
  that the other host needs them at the same path.
- `--no-sync` skips the sync (the files must already be there).

## Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Creating: sf up to another host
    Creating --> Watching: mutagen sync create + flush (first full sync)
    Watching --> Paused: sf down
    Paused --> Watching: sf up to the same host (resume + flush)
    Paused --> [*]: sf sync prune
    Watching --> [*]: sf up to a different host (terminated, new one created)
```

```mermaid
sequenceDiagram
    participant CLI as sf up
    participant M as mutagen (origin host)
    participant B as other host

    CLI->>M: sync list --label-selector softflow.project=<p>
    CLI->>CLI: plan: terminate stale sessions, resume or create
    CLI->>M: sync create / resume
    M->>B: installs its agent over SSH (first time), copies the files
    CLI->>M: sync flush (waits for a full cycle)
    CLI->>B: docker compose up (the code is already there)
```

## Session

```
mutagen sync create \
  --name sf-<project>-<host> \
  --label softflow=true --label softflow.project=<project> --label softflow.host=<host> \
  --mode two-way-resolved \
  --ignore-vcs \
  --default-file-mode 0644 --default-directory-mode 0755 \
  --ignore node_modules --ignore .next --ignore dist --ignore target \
  --ignore .turbo --ignore .venv \
  <root> \
  <ssh target of the host>:<root>
```

- `two-way-resolved` with the origin as alpha: on a conflict, the host `sf up` ran on wins.
- `--ignore-vcs` excludes `.git`: the repository is managed only from the origin.
- File modes: Mutagen's defaults (0600/0700) would hide the code from containers that run
  as another user, so files land as 0644 and folders as 0755.
- The labels are how `sf` finds its sessions; `sf` keeps no state of its own (ADR 0004).
- A different host, root or SSH target for the same project terminates the old session
  before the new one is created, so two sessions never write the same project.

## Commands

| Command | Effect |
|---|---|
| `sf up --on <host>` | Creates or resumes the session and waits for the first sync before starting the stack. JSON: `sync: { session, root, state }`. |
| `sf down` | Pauses the project's sessions (no CPU or network while the stack is down). JSON: `paused_syncs`. |
| `sf sync ls` | Sessions with project, host, root and state (`watching`, `paused`, `error`, or Mutagen's status while it works). |
| `sf sync prune` | Terminates paused sessions whose stack no longer exists. Hosts that do not answer keep theirs. |

## Behavior to know

- Mutagen runs only on the origin host (the CLI and a small background daemon); it installs
  its agent on the other host over SSH. The daemon inherits `SSH_AUTH_SOCK` from the first
  `mutagen` command, so a passphrase key must already be in the agent.
- The first sync of a large project takes a while; later edits arrive in well under a second.
  Right after a session is created, the first edit can take a few seconds more.
- Mutagen writes each changed file as a new file renamed over the old one. File watchers
  that follow renames (chokidar, watchpack: Vite, Next.js, nodemon, webpack) reload on
  every edit; `node --watch` only notices the first one.
- Errors: `sync_unavailable` (no `mutagen` on this host), `sync_failed` (create, resume or
  the first sync failed; the message has Mutagen's last line).
