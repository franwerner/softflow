# 0011 — Agent interface: CLI with JSON, skill, and `sf mcp`

**Status:** Accepted (2026-12-02)

## Context

Softflow will not be used by people alone: AI agents will use it to start and stop
containers. The options were a separate MCP server, a skill that teaches the agent how to
use the CLI, or both.

## Decision

1. **A CLI designed for agents from day one.** Every command accepts `--json` and returns a
   stable object. Errors also come out as JSON, with a stable `code`. Exit codes are
   documented. Nothing is interactive: confirmations are skipped with `--yes`.
2. **Skill** (`skills/softflow/SKILL.md`): explains to the agent when to use `sf`, which
   commands exist, and how to read the JSON. It arrives in phase 2.
3. **`sf mcp`** (phase 7): a subcommand of the same binary that exposes an MCP server over
   stdio using the `rmcp` crate. It is another entry point of the hexagonal architecture,
   just like `cli/` and `daemon/`: it calls the core and the adapters directly, without
   running the CLI. Planned tools: `sf_hosts`, `sf_ls`, `sf_up`, `sf_down`, `sf_logs`.

## Consequences

- There is no extra server or process running: the MCP client starts `sf mcp` when it
  needs it.
- The JSON outputs are a contract: changing them breaks the skill and the MCP server. They
  are versioned with a `schema_version` field.
- Per-tool MCP permissions can, for example, leave `sf_ls` open and ask for confirmation
  before `sf_up`.
