# Flow: `sf up`

## Goal

Start the compose stack of the current directory on the most suitable host, leaving its
ports available on `localhost` of the origin host.

```
sf up                 # picks the host automatically
sf up --on beta       # forces a host
sf up -- -d --build   # everything after -- is passed to docker compose up
```

## Diagram

```mermaid
sequenceDiagram
    actor U as User
    participant CLI as sf up
    participant CORE as core::placement
    participant DC as docker compose (local)
    participant MUT as Mutagen
    participant RD as Docker on the chosen host
    participant D as sf daemon

    U->>CLI: sf up (in ~/proyectos/<project>)
    CLI->>DC: docker compose config --format json
    DC-->>CLI: services, ports, volumes, network_mode
    CLI->>CLI: probe all hosts (see probe-and-hosts.md)
    CLI->>CORE: choose host(stack, metrics, config)
    CORE-->>CLI: plan (target host + steps)
    alt target host is remote
        CLI->>MUT: ensure project sync session
        MUT-->>CLI: first sync complete
    end
    CLI->>RD: docker --context <host> compose up -d (+ override with softflow.* labels)
    RD-->>CLI: containers up
    alt target host is remote
        CLI->>D: open tunnels for published ports
        D-->>CLI: tunnels ready
    end
    CLI-->>U: "<project> running on <host>; ports on localhost: ..."
```

## Placement rules

In order (`core::placement`, `fixed_choice` then `by_score`):

1. `--on <host>` wins.
2. The project already runs on a host: it stays there (`sf up` updates it in place).
3. Project pinned in the config (`[projects.X] pin = "beta"`).
4. Stack with host restrictions (`network_mode: host`, `devices`, GPU, mounting
   `/var/run/docker.sock`): goes to the local host.
5. The stack bind-mounts code and `mutagen` is not installed: stays local (it could not
   be synced).
6. Otherwise the hosts are probed (as in `sf hosts`). If the local host scores ≥
   `prefer_local_above` (default 40), the stack stays local to avoid syncing code and
   tunneling ports. If not, it goes to the host with the highest score; ties and hosts
   that do not answer keep it local.

Hosts are probed only when rule 6 is reached, so `sf up --on`, re-runs and constrained
stacks start without waiting for SSH.

The decision is always explained: on stderr as `<project> -> <host>: <reason>`, and in
`--json` as `placement: { host, reason: { kind, ... } }`, with `kind` one of `explicit`,
`already_running`, `pinned`, `host_tied`, `sync_unavailable`, `local_preferred`
(`local_score`, `threshold`) or `best_score` (`score`, `local_score`).

A stack tied to the local host is refused on another host (`host_tied`) unless `--force`
is passed, whether the host came from `--on` or from a pin.

## Labels added

Added by a compose override, on all services:

```
softflow.managed=true
softflow.project=<project>
softflow.origin=<origin host>
softflow.path=<absolute path>
```

## Errors and edge cases

- **Port already in use on localhost** (when opening the tunnel): the process using it is
  reported; the stack stays up on the remote host and you can retry with `sf tunnels`.
- **Sync that does not finish** (very large project): progress is shown; `Ctrl+C` cancels
  without starting anything.
- **Stack already running on another host:** it is not duplicated; the output says where it
  is.
- **Target host fails mid-way:** the compose error is shown as-is; nothing is left half-done
  on the local host.
