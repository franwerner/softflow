# 0006 — Mutagen sync at the same absolute path

**Status:** Accepted (2026-12-02)

## Context

Development compose files mount code with bind mounts (`./src:/app/src`). Docker resolves
those paths on the client into absolute paths and passes them to the remote daemon. If the
path does not exist on the remote host with the same files, the container starts empty.
The alternatives (SSHFS/NFS, `docker compose watch`) are slow, do not propagate inotify
events, or require changing every compose file.

## Decision

- Projects live in the projects directory (`~/proyectos` by default, same absolute path
  on **every** host).
- Before starting a remote stack, Softflow ensures a Mutagen session
  (`two-way-resolved`, alpha = the origin host) for the project folder.
- The synced root is the compose project directory; bind mounts outside it are reported,
  not synced.
- These are excluded from the sync: `node_modules`, `.next`, `dist`, `target`, `.turbo`,
  `.venv`. Each host installs its own dependencies.
- `sf down` pauses the session instead of removing it, so the next `sf up` to the same host
  only sends what changed; `sf sync prune` removes the leftovers.

## Consequences

- Compose files are not modified; hot reload works because the files are local to the
  container.
- The first sync of a large project takes a while; afterwards only changes travel.
- Requires Mutagen installed on the origin host (the remote agent is installed by Mutagen
  over SSH).
- Mutagen replaces files by renaming a new copy over them: watchers that do not follow
  renames (`node --watch`) miss edits after the first one; chokidar/watchpack-based ones
  (Vite, Next.js, nodemon) do not.
