# 0005 — Place at start-up; no live migration

**Status:** Accepted (2026-12-02)

## Context

Many stacks have volumes with data (for example, a Postgres database). Moving them to
another host means stopping the stack, copying the volume, and starting it again on the
destination. Doing this automatically while work is in progress is risky: data loss or
unexpected outages.

## Decision

- The host is chosen **once**, in `sf up`.
- There is no automatic rebalancing of running stacks.
- Moving a stack is explicit: `sf move <project> --to <host>` (phase 6). It stops the
  stack, copies the named volumes over SSH, and starts it on the destination.

## Consequences

- Predictable behavior: a stack never moves on its own.
- If a host becomes saturated later, `sf hosts` shows it and the user decides.
- `sf up` explains every choice (`placement.reason`), so the user can see why a stack went
  where it did and override it with `--on` or a `pin`.
- Re-running `sf up` for a running stack keeps it on its host, even if another host now
  scores higher.
