# Flow: `sf move` (phase 6)

## Goal

Move a stack with data from one host to another, explicitly (ADR 0005).

```
sf move shop-supabase --to beta
```

## Diagram

```mermaid
sequenceDiagram
    actor U as User
    participant CLI as sf move
    participant A as Current host
    participant B as Target host
    participant D as sf daemon

    U->>CLI: sf move X --to B
    CLI->>A: docker compose -p X stop
    CLI->>A: list named volumes of X
    loop for each volume
        CLI->>A: docker run --rm -v vol:/data alpine tar c /data
        A-->>B: stream over SSH
        CLI->>B: docker volume create + tar x
    end
    CLI->>B: code sync (if needed) + compose up
    CLI->>D: move tunnels to the new host
    CLI->>A: docker compose -p X down (without -v)
    CLI-->>U: "X moved to B; original volumes kept on A"
```

## Safety

- Original volumes are **not deleted**. They are cleaned up separately with
  `sf move --cleanup`.
- If copying a volume fails, the stack is brought back up on A and B is left untouched.
