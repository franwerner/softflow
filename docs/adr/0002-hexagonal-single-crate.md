# 0002 — Hexagonal architecture in a single crate

**Status:** Superseded by [0010](0010-workspace-with-core-crate.md) (2026-12-02). The
hexagonal part still applies; "a single crate" changes to a workspace.

## Context

The interesting logic (choosing a host, validating constraints, building a plan) must be
testable without Docker or the network. At the same time, the project is small (estimated
4–8k lines), and a workspace of several crates adds ceremony with no benefit yet.

## Decision

- A single binary crate `softflow` (binary `sf`).
- Modules:
  - `core/`: pure domain and traits (ports). No I/O, no dependencies on the other
    modules.
  - `adapters/`: implementations of the ports (docker, ssh, mutagen, metrics).
  - `cli/` and `daemon/`: entry points; they build the adapters and call the core.
- If the project grows, `core` is extracted first into its own crate.

## Consequences

- Unit tests for the core with in-memory fakes of the adapters.
- The rule "core does not import adapters" is checked in code review. The compiler does
  not enforce it while this is a single crate.
