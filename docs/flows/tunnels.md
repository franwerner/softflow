# Flow: tunnels in `sf daemon`

## Goal

`localhost:<port>` on the host a stack was launched from reaches that stack when it runs on
another host, without editing `.env` files (ADR 0007).

## Design: reconciliation, not events

The daemon keeps no state of its own. It recomputes the **desired** tunnels from the Docker
labels of every host (ADR 0004): one tunnel per published port of each stack that runs on
another host **and** was launched from this one (`softflow.origin`). Then it opens what is
missing and closes what is no longer needed.

It reconciles:

- every 10 s while it has tunnels, every 60 s when it has none (idle polling only catches
  stacks started without `sf`, so it stays cheap);
- right away when `sf up` or `sf down` asks for it (request over the Unix socket).

A restarted daemon therefore rebuilds every tunnel by itself.

```mermaid
sequenceDiagram
    participant CLI as sf up / sf down
    participant D as sf daemon
    participant H as Hosts (docker ps via labels)
    participant S as ssh -N -L processes

    CLI->>D: {"op":"reconcile"} (Unix socket)
    D->>H: list softflow stacks on every host
    H-->>D: stacks, ports, origin
    D->>D: desired = remote stacks launched from here, one tunnel per port
    D->>S: open missing tunnels, kill extra ones
    D->>D: wait until new tunnels are active or failed (≤ 3 s)
    D-->>CLI: tunnels with state and reason
```

## Tunnel states

```mermaid
stateDiagram-v2
    [*] --> Starting: desired, ssh started
    Starting --> Active: ssh still running after 2 s
    Starting --> Failed: ssh exited (port in use, SSH refused...)
    Active --> Failed: ssh died (network drop)
    Failed --> Starting: retry after 1, 2, 4, 8, 16, then 30 s
    Active --> [*]: no longer desired (sf down)
    Failed --> [*]: no longer desired
```

## Details

- Command per port:
  `ssh -N -o BatchMode=yes -o ExitOnForwardFailure=yes -o ServerAliveInterval=10 -o ServerAliveCountMax=3 -L 127.0.0.1:<p>:127.0.0.1:<p> <ssh target of the host>`.
- Before starting `ssh`, the daemon checks that `localhost:<p>` is free, so the reason says
  `localhost:<p> is already in use by another process on this host` instead of ssh's vague
  message.
- **Two stacks with the same port:** the first one (by project name) gets the tunnel; the
  others are reported as conflicts in the `sf up` warnings.
- **A host that does not answer** keeps its current tunnels: a network hiccup must not
  close them.
- Socket: `$XDG_RUNTIME_DIR/softflow.sock`, plus `/run/softflow/softflow.sock` when that
  directory exists (see "Several users on one machine"). Protocol: one JSON line per request
  (`{"op":"status"}` or `{"op":"reconcile"}`) and one per response
  (`{"tunnels":[...],"conflicts":[...],"error":null}`).
- **Local containers:** each tunnel also listens on the gateway of the local Docker bridge
  (`docker0`, usually `172.17.0.1`, read with `docker network inspect bridge`), with a second
  `-L <gateway>:<p>:127.0.0.1:<p>`. `127.0.0.1` alone is not enough: a container reaches the
  host through `host.docker.internal`, which resolves to that gateway, not to loopback.
  - The container needs `extra_hosts: ["host.docker.internal:host-gateway"]` (Linux does not
    define `host.docker.internal` by itself).
  - A host firewall must accept TCP from the Docker networks to the gateway. With `ufw`
    (default input policy `DROP`):
    `ufw allow proto tcp from 172.16.0.0/12 to 172.17.0.1` and the same from
    `192.168.0.0/16` (Docker's default address pools).
  - The gateway listener is best effort: if that address or port is taken, the tunnel still
    works on `localhost` and the daemon logs a warning.

## Installing the daemon

```sh
sf daemon install   # writes ~/.config/systemd/user/softflow.service, enables and starts it
journalctl --user -u softflow -f
```

The unit sets `SSH_AUTH_SOCK=%t/ssh-agent.socket` so keys with a passphrase come from the
user's ssh-agent. Run `sf daemon install` again after updating `sf` (it restarts the
service). `sf daemon` alone runs it in the foreground.

## Several users on one machine

The daemon tunnels every remote stack, whoever started it, and the ports on `127.0.0.1`
serve every user. So a machine runs **one** daemon that all its users share:

1. Once, as root, create the shared directory on every boot (`/run` is a tmpfs), for a
   group that holds the users:

   ```sh
   groupadd -f softflow && usermod -aG softflow <user>   # for each user
   echo 'd /run/softflow 2770 root softflow -' > /etc/tmpfiles.d/softflow.conf
   systemd-tmpfiles --create /etc/tmpfiles.d/softflow.conf
   ```

2. One user runs `sf daemon install`, and enables lingering (`loginctl enable-linger`) so it
   keeps running without a session. Their daemon also listens on
   `/run/softflow/softflow.sock` (mode `0660`, the directory's group).
3. The other users install nothing. `sf` tries their own socket, then the shared one, so
   `sf up`, `sf down` and `sf ls` reach the shared daemon right away. `sf daemon install`
   then answers `"unit": null, "shared_daemon_of": "<user>"`, and `sf daemon` exits
   without starting, so no second daemon fights for the ports. `sf doctor` shows
   `shared daemon of <user>`.

The shared daemon uses its owner's `softflow.toml` and SSH access, so every user should
list the same hosts. Without `/run/softflow`, each user keeps a private daemon as before.

## What the commands show

- `sf up` (remote host): `tunnels` with each port's state, and a warning per failed port.
  Without a daemon: a warning that the ports are reachable only on the remote host.
- `sf ls`: a `tunnel` field per remote stack launched from here — `active`, `starting`,
  `failed`, `missing` (not reconciled yet) or `no_daemon`.
- `sf down`: closes the stack's tunnels right away.
