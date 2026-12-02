# Flow: `sf down`

## Goal

Stop the current project's stack wherever it runs, and clean up what Softflow opened for it
(tunnels, sync).

```
sf down              # project of the current directory
sf down X            # by name
sf down -- -v        # passes flags to docker compose down (careful: -v deletes volumes)
```

## Diagram

```mermaid
sequenceDiagram
    actor U as User
    participant CLI as sf down
    participant H as Hosts (docker ps over SSH)
    participant RD as Docker on the host where it runs
    participant D as sf daemon
    participant MUT as Mutagen

    U->>CLI: sf down
    CLI->>H: look up label softflow.project=X on all hosts
    H-->>CLI: runs on <host>
    CLI->>RD: docker --context <host> compose -p X down
    RD-->>CLI: ok
    CLI->>D: close tunnels of X
    CLI->>MUT: pause sync session of X
    CLI-->>U: "X stopped on <host>"
```

## Notes

- The sync is **paused**, not terminated: the next `sf up` on the same host starts without
  copying everything again. `sf sync prune` terminates paused sessions.
- If the stack is not found on any host, `sf down` runs a local `docker compose down` for
  compatibility and prints a warning.
