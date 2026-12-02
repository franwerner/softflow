# CLAUDE.md

Guide for working on Softflow with Claude (and for anyone new to the repo).

## What it is

Rust CLI (`sf`) that spreads `docker compose` stacks across several development machines
based on their resources, syncs code with Mutagen, and forwards ports to `localhost`.
Summary in [`README.md`](README.md).

## How to read the documentation (required)

The documentation is indexed so you don't have to read all of it:

1. **Read [`docs/index.md`](docs/index.md) first.** It lists each section of `docs/` with
   a one-line description.
2. Inside a section with many files (`docs/adr/`, `docs/flows/`), **read its `index.md`**:
   it is a glossary with a short description of each file.
3. **Open only the files whose description matches what you need.** Don't read every ADR
   or flow "just in case".

When you add, rename or delete a file in `docs/adr/` or `docs/flows/`, **update its
`index.md` in the same commit**. The same goes for `docs/index.md` if you add a new section.

## Architecture in one line

Hexagonal architecture in a workspace: `crates/softflow-core` is pure domain (no I/O,
testable without Docker); `crates/softflow` is the `sf` binary, with `adapters/` (docker,
ssh, mutagen, metrics, calling their CLIs), `cli/` and `daemon/`. Details in
[`docs/architecture.md`](docs/architecture.md).

Rules (checked by `just check`, see ADR 0010):

- `softflow-core` only depends on `serde` and `thiserror`. Don't add another dependency
  without updating `scripts/check-core-deps.sh` and writing an ADR.
- `softflow-core` does no I/O: no `std::fs`, `std::process`, `std::net` or `tokio`.
- Adapters implement the traits defined in `softflow-core::ports`.
- Docker, SSH and Mutagen are used **by calling their CLIs**, not through libraries
  (see ADR 0003). Always with `tokio::process::Command`.

## Commands

```sh
just check     # everything: fmt, clippy, tests, cargo-deny, typos, docs indexes, core deps
just fmt       # format
just run hosts # cargo run -p softflow -- hosts
```

`just check` must pass before every commit (lefthook runs it in pre-commit).
Tools installed with `mise`: `rust`, `just`, `typos`, `lefthook`, `cargo-deny`.

## Conventions

- Everything is in English: documentation, code, comments, logs and CLI output (help,
  errors, tables). The main consumers of `sf` are LLM agents, so messages must be clear,
  specific and actionable (say what failed and what to do next).
- Commits in English, Conventional Commits style (`feat:`, `fix:`, `docs:`, `chore:`,
  `refactor:`, `test:`), one per logical change.
- Important design decisions → new ADR in `docs/adr/` (+ index).
- Changes to a functional flow → update its file in `docs/flows/`.
- Errors: `thiserror` in `core/` and adapters, `anyhow` only in `cli/` and `main.rs`.

## Hosts

- Hosts are defined in `softflow.toml` (see `softflow.example.toml`). Exactly one is
  `local = true`, the machine where `sf` runs; the rest are reached over SSH.
- Windows hosts run Docker inside WSL2 (see ADR 0008).
- The projects directory (`~/proyectos` by default) has the same absolute path on every
  host (see ADR 0006).
