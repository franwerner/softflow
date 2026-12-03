# 0007 — SSH tunnels managed by `sf daemon`

**Status:** Accepted (2026-12-02)

## Context

Apps and `.env` files point to `localhost:<port>`. If a stack runs on another host, that
port exists there, not locally. Editing the `.env` files every time a stack changes
location is exactly what Softflow wants to avoid.

## Decision

- `sf daemon` runs on each host as a user service (systemd `--user` on Linux).
- For each published port of a remote stack launched from the local host, it keeps an
  `ssh -N -L 127.0.0.1:<p>:127.0.0.1:<p> <host>` running (with `ExitOnForwardFailure` and
  `ServerAliveInterval`). It also listens on the gateway of the local Docker bridge
  (amended 2026-12-03, see Consequences).
- If a tunnel dies, it is restarted with backoff. When the stack stops, it is closed.
- `sf` talks to the daemon through a Unix socket at `$XDG_RUNTIME_DIR/softflow.sock`.

## Consequences

- `localhost:<port>` works the same no matter where the stack runs.
- Local containers that call `host.docker.internal:<p>` also reach it, but only because the
  tunnel listens on the Docker bridge gateway as well: `host.docker.internal` resolves to that
  gateway, and a listener on `127.0.0.1` alone is invisible to containers (the first version
  of this ADR claimed otherwise). They need `host.docker.internal:host-gateway` in
  `extra_hosts`, and a host firewall must let the Docker networks reach the gateway
  (flow `tunnels.md`).
- If the port is already in use locally, the tunnel fails and `sf up` reports it.
