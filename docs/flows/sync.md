# Flow: code sync with Mutagen

## Goal

Make the project's code exist, identical and at the same absolute path, on the host where
the stack runs (ADR 0006).

## Lifecycle

```mermaid
stateDiagram-v2
    [*] --> NonExistent
    NonExistent --> Creating: sf up to a remote host
    Creating --> InitialSync: mutagen sync create
    InitialSync --> Watching: first sync complete
    Watching --> Paused: sf down
    Paused --> Watching: sf up to the same host
    Paused --> [*]: sf sync prune
    Watching --> Conflict: same file changed on both sides
    Conflict --> Watching: origin wins (two-way-resolved)
```

## Session

```
mutagen sync create \
  --name sf-<project>-<host> \
  --label softflow=true \
  --mode two-way-resolved \
  --ignore-vcs \
  --ignore node_modules --ignore .next --ignore dist --ignore target \
  --ignore .turbo --ignore .venv \
  ~/proyectos/<project> \
  <host>:~/proyectos/<project>
```

- `two-way-resolved` with the origin as alpha: on a conflict, the host the command was
  launched from wins.
- `--ignore-vcs` excludes `.git`: the repository is managed only from the origin.
- Before starting, `sf up` waits for the session to reach the "watching" state
  (`mutagen sync flush`).
