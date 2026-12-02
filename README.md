# Softflow

Spreads Docker containers across two (or more) development machines based on each
one's free resources, without your apps noticing: everything keeps responding on
`localhost`.

```
sf up        # starts the project's compose on the host with the most free resources
sf ls        # which stack runs where
sf down      # stops the stack and closes its tunnels
sf hosts     # CPU / RAM / disk of each host
```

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
- On each host: Docker Engine with `docker compose`, an SSH server, and Mutagen
- Passwordless SSH access between hosts

## Development

```sh
just check     # fmt, clippy, tests, cargo-deny, typos and architecture/docs checks
just run hosts # cargo run -p softflow -- hosts
```

Tools (via `mise`): `rust`, `just`, `typos`, `lefthook`, `cargo-deny`.
After cloning: `lefthook install`.
