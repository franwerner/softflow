# 0004 — Docker labels as the source of truth

**Status:** Accepted (2026-12-02)

## Context

Softflow needs to know which stack runs on which host in order to list, stop, and open
tunnels. A file or database of its own gets out of sync if someone uses `docker` directly
or if a host restarts.

## Decision

When a stack starts, Softflow adds labels to its containers (via a compose override):

- `softflow.managed=true`
- `softflow.project=<compose project name>`
- `softflow.origin=<host the stack was launched from>`
- `softflow.path=<absolute path of the project>`

The state is rebuilt by querying `docker ps --filter label=softflow.managed=true` on each
host. The daemon only caches in memory.

## Consequences

- `sf ls` always reflects reality, even if `docker` was used by hand.
- Querying the state requires one SSH call per host (acceptable with a few hosts).
- Stacks started without Softflow do not appear, and that is expected.
