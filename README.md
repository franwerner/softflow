# Softflow

Spreads Docker containers across two (or more) development machines based on each
one's free resources, without your apps noticing: everything keeps responding on
`localhost`.

```
sf hosts               # CPU / RAM / disk and a score per host
sf up                  # starts the project's compose on the best host and explains why
sf up --on <host>      # ... or on the host you name
sf ls                  # which stack runs where, and its tunnel state
sf logs <project>      # recent logs, wherever it runs
sf down                # stops the stack, closes its tunnels, pauses its code sync
sf move <p> --to <h>   # moves a stack and its volumes to another host
sf doctor              # checks tools, SSH and Docker on every host
sf daemon install      # once per machine: forwards ports of remote stacks to localhost
```

## Install

Linux x86_64 (static binary, no dependencies), on every host:

```sh
mkdir -p ~/.local/bin
curl -fsSL https://github.com/franwerner/softflow/releases/latest/download/sf-x86_64-unknown-linux-musl.tar.gz \
  | tar -xz -C ~/.local/bin
sf --version
```

Or build from source: `cargo install --locked --git https://github.com/franwerner/softflow softflow`.

Then, on the host you work from:

1. Copy [`softflow.example.toml`](softflow.example.toml) to `~/.config/softflow/softflow.toml`
   and list your hosts.
2. `sf doctor` to check SSH, Docker and Mutagen on every host.
3. `sf daemon install` to forward the ports of remote stacks to `localhost`.

See [Requirements](#requirements) for what each host needs.

## For agents

Every command takes `--json` (stable output and error codes, see
[`docs/error-codes.md`](docs/error-codes.md)). Two ways to plug Softflow into an agent:

- **MCP:** `claude mcp add softflow -- sf mcp` (tools `sf_hosts`, `sf_ls`, `sf_up`,
  `sf_down`, `sf_logs`, `sf_move`, `sf_doctor`).
- **Skill:** copy [`skills/softflow`](skills/softflow/SKILL.md) into the agent's skills
  folder (for Claude Code, `~/.claude/skills/`).

## How it works (summary)

- **Docker over SSH:** each host controls the Docker of the other hosts through SSH contexts.
- **Mutagen:** syncs the project directories at the **same path** on all hosts, so bind
  mounts and hot reload work wherever a stack runs.
- **Port tunnels:** `sf daemon` forwards the ports of remote stacks to `localhost`, so
  `.env` files don't change.
- **Docker labels:** each container carries `softflow.*` labels; Docker is the source of
  truth for what runs where.

Full details in [`docs/`](docs/index.md).

## Status

All planned features are done and verified on real hosts.

## Requirements

- Stable Rust (to build)
- On each host: Docker Engine with `docker compose` and an SSH server
- On the hosts you run `sf up` from: Mutagen (it installs its own agent on the others)
- Passwordless SSH access between hosts. `sf` runs `ssh` non-interactively, so a key with a
  passphrase must be loaded in `ssh-agent` (with `SSH_AUTH_SOCK` set)
- Windows hosts: WSL2, prepared with `scripts/setup-windows-host.ps1`
  (see `docs/flows/setup-windows-host.md`)

## Development

```sh
just check     # fmt, clippy, tests, cargo-deny, typos and architecture/docs checks
just test-docker # integration tests that start real containers (needs Docker)
just run hosts # cargo run -p softflow -- hosts
```

Tools (via `mise`): `rust`, `just`, `typos`, `lefthook`, `cargo-deny`.
After cloning: `lefthook install`.
