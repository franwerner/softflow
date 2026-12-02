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
   stdio using the `rmcp` crate. Tools: `sf_hosts`, `sf_ls`, `sf_up`, `sf_down`, `sf_logs`,
   `sf_move`, `sf_doctor`, with read-only/destructive annotations.
   - **Amended at implementation:** each tool runs `sf --json <command>` as a child process
     and returns its JSON as the structured result, instead of calling the core directly.
     The tools then have exactly the CLI's contract (fields and error codes) with no second
     code path to keep in sync, and nothing a command prints (Docker progress) can reach
     the MCP stream on stdout. The cost, one process per call, is negligible next to Docker.
   - Deliberately not exposed: `sf down -v`, `sf move --cleanup` and extra compose
     arguments, which delete data; an agent needs the CLI (and the user's approval) for
     those.

## Consequences

- There is no extra server or process running: the MCP client starts `sf mcp` when it
  needs it.
- The JSON outputs are a contract: changing them breaks the skill and the MCP server. They
  are versioned with a `schema_version` field.
- Per-tool MCP permissions can, for example, leave `sf_ls` open and ask for confirmation
  before `sf_up`.
