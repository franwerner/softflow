# ADR index

Architecture decisions. Read the descriptions and open only the ADR you need.
Each ADR follows the format: **Status, Context, Decision, Consequences.**
To add one: copy the format, use the next number, and add it to this table.

| ADR | Title | Description |
|---|---|---|
| [0001](0001-rust.md) | Rust as the language | Why Rust and not Go: a project size that suits learning Rust, with no decisive need that Go covers better. |
| [0002](0002-hexagonal-single-crate.md) | Hexagonal in a single crate | **Superseded by 0010.** Pure domain separated from adapters; the "single crate" part no longer applies. |
| [0003](0003-shell-out-to-clis.md) | Call the CLIs | Docker, SSH, and Mutagen are used by running their CLIs, not libraries: full Compose support and `~/.ssh/config` for free. |
| [0004](0004-docker-labels-as-state.md) | Docker labels as state | Which stack runs where is read from `softflow.*` labels on the containers; there is no database of our own. |
| [0005](0005-placement-at-up-time.md) | Place at start-up, not live migration | The host is chosen in `sf up`; moving a stack with volumes is an explicit action (`sf move`). |
| [0006](0006-mutagen-same-path-sync.md) | Mutagen sync at the same path | Projects exist at the same absolute path on all hosts so bind mounts work without changing the compose file. |
| [0007](0007-ssh-tunnels-in-daemon.md) | SSH tunnels in the daemon | `sf daemon` keeps an `ssh -L` for each published port on a remote host, so everything answers on `localhost`. |
| [0008](0008-docker-engine-in-wsl.md) | Docker Engine inside WSL2 | On Windows, Docker Engine runs in a WSL2 distro (not Docker Desktop) for file speed, inotify, and Linux paths. |
| [0009](0009-agentless-probe-over-ssh.md) | Agentless metrics over SSH | Metrics are collected by running `sf probe --json` over SSH on each host; no service listens on the network. |
| [0010](0010-workspace-with-core-crate.md) | Workspace with a separate `softflow-core` | The domain is its own crate with minimal dependencies, so the compiler and `just check` enforce the architecture. |
| [0011](0011-agent-interface-skill-and-mcp.md) | Agent interface | CLI with `--json` everywhere, a skill for Claude Code, and `sf mcp` (stdio MCP server in the same binary, phase 7). |
