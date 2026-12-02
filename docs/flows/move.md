# Flow: `sf move`

## Goal

Move a stack with data from one host to another, explicitly (ADR 0005).

```
sf move shop-supabase --to beta              # move it, copying its named volumes
sf move shop-supabase --to alpha --overwrite-volumes   # back, replacing old copies there
sf move shop-supabase --cleanup              # delete the copies left on other hosts
```

## Diagram

```mermaid
sequenceDiagram
    actor U as User
    participant CLI as sf move (origin host)
    participant A as Current host
    participant B as Target host
    participant D as sf daemon

    U->>CLI: sf move X --to B
    CLI->>A: list X's named volumes (label com.docker.compose.project=X)
    CLI->>B: any of them already there? (stop unless --overwrite-volumes)
    CLI->>A: docker compose -p X stop
    loop for each volume
        CLI->>B: docker volume create (same labels)
        CLI->>A: docker run alpine tar -c /data
        A-->>B: tar stream through the origin host
        CLI->>B: docker run -i alpine tar -x --numeric-owner
    end
    CLI->>A: docker compose -p X down (without -v)
    CLI->>D: reconcile (close A's tunnels)
    CLI->>B: sf up --on B (code sync + compose up + tunnels)
    CLI-->>U: "X moved from A; the originals stay there until --cleanup"
```

## Rules

- Runs on the stack's **origin host** (its `softflow.origin` label): that is where the
  compose files live and where the tunnels end. Otherwise: `not_origin`.
- Only Compose-created named volumes move. Bind-mounted code comes along through code sync
  (flow `sync.md`); external volumes and bind mounts outside the project are not copied.
- Volumes are copied with `tar` from a helper `alpine:3` container, keeping numeric owners
  and permissions (a database keeps working with its own user), and recreated with the
  same labels so Compose adopts them.
- Pass the same `-f` files as for `sf up` if the project does not use the default compose
  file names.

## Safety

- The original volumes are **never deleted** by a move. `sf move X --cleanup` deletes X's
  volumes on every reachable host where X is not running.
- A target host that already has volumes with the same names (for example, the originals
  of an earlier move) stops the move with `volume_exists`; `--overwrite-volumes` replaces
  them with the current data.
- If copying a volume fails, the stack is started again on A and nothing runs on B.
  If it fails to start on B, it is brought back up on A from the volumes kept there.
  Either way the error is `move_failed`.

## Output (`--json`)

`{ schema_version, project, from, to, volumes: [{ name, bytes }], up: <sf up output> }`;
with `--cleanup`: `{ schema_version, project, running_on, removed: [{ host, name }] }`.
