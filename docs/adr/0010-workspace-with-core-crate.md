# 0010 — Workspace with `softflow-core` as a separate crate

**Status:** Accepted (2026-12-02). Replaces [0002](0002-hexagonal-single-crate.md).

## Context

ADR 0002 chose a single crate and left the rule "core neither imports adapters nor does
I/O" to code review. We want a tool, not a person, to verify that rule.

## Decision

A Cargo workspace with two crates:

- `crates/softflow-core` (library): pure domain and ports (traits). Its only allowed
  dependencies are `serde` and `thiserror`. No `tokio`, no `std::fs`, no `std::process`.
- `crates/softflow` (binary `sf`): CLI, adapters, config and, later, the daemon. It
  depends on `softflow-core`.

Three layers verify it:

1. **The compiler:** `softflow-core` does not have the adapters or `tokio` in its
   `Cargo.toml`, so it cannot use them.
2. **`scripts/check-core-deps.sh`:** fails if `softflow-core` declares a dependency outside
   the allowed list.
3. **`clippy.toml`:** `disallowed-methods` and `disallowed-types` forbid direct I/O
   (`std::fs`, `std::process`) across the workspace, except for explicit exceptions.

## Consequences

- An architecture error does not compile or breaks `just check`.
- Lints are defined once in `[workspace.lints]`.
- Adding a dependency to the core is an explicit decision: the allowed-list script must be
  updated (and an ADR is advisable).
