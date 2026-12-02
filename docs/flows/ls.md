# Flow: `sf ls`

## Goal

Show all stacks managed by Softflow, the host each one runs on, and how to reach it.

## Diagram

```mermaid
sequenceDiagram
    actor U as User
    participant CLI as sf ls
    participant H1 as Host 1
    participant H2 as Host 2
    participant D as sf daemon (local)

    U->>CLI: sf ls
    par in parallel
        CLI->>H1: docker ps --filter label=softflow.managed=true --format json
        H1-->>CLI: containers + labels + ports
    and
        CLI->>H2: ssh ... docker ps --filter ... --format json
        H2-->>CLI: containers + labels + ports
    end
    CLI->>D: tunnel status
    D-->>CLI: ports with active tunnel
    CLI->>CLI: group by softflow.project
    CLI-->>U: table: project, host, services (up/total), ports, tunnel ok/down
```

## Example output

```
PROJECT           HOST       SERVICES   PORTS                  ORIGIN   TUNNEL
shop-supabase     beta            8/8   52720, 52721, 52722    alpha    active
shop-ui           alpha           1/1   3000                   alpha    -
api               alpha           2/2   55321                  alpha    -
```

`TUNNEL` applies only to stacks running on another host that were launched from this one:
`active`, `starting`, `failed`, `missing` or `no daemon` (see `tunnels.md`). In `--json` it
is the `tunnel` field (`null` when it does not apply).

```
```
