# Softflow

Spreads Docker containers across two (or more) development machines based on each
one's free resources, without your apps noticing: everything keeps responding on
`localhost`.

```
sf hosts               # CPU / RAM / disk and a score per host
sf up --on <host>      # starts the project's compose on that host (default: local)
sf ls                  # which stack runs where, and its tunnel state
sf down                # stops the stack and closes its tunnels
sf daemon install      # once per machine: forwards ports of remote stacks to localhost
```

Automatic host choice (`sf up` without `--on`) arrives in phase 5.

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

Under development. See [`docs/plan.md`](docs/plan.md) for the phases.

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
