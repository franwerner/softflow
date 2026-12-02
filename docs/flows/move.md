# Flujo: `sf move` (fase 6)

## Objetivo

Mudar un stack con datos de un host a otro de forma explícita (ADR 0005).

```
sf move fur272-supabase --to notebook
```

## Diagrama

```mermaid
sequenceDiagram
    actor U as Usuario
    participant CLI as sf move
    participant A as Host actual
    participant B as Host destino
    participant D as sf daemon

    U->>CLI: sf move X --to B
    CLI->>A: docker compose -p X stop
    CLI->>A: listar volúmenes nombrados de X
    loop por cada volumen
        CLI->>A: docker run --rm -v vol:/data alpine tar c /data
        A-->>B: stream por SSH
        CLI->>B: docker volume create + tar x
    end
    CLI->>B: sync de código (si hace falta) + compose up
    CLI->>D: mover túneles al nuevo host
    CLI->>A: docker compose -p X down (sin -v)
    CLI-->>U: "X movido a B; volúmenes originales conservados en A"
```

## Seguridad

- Los volúmenes originales **no se borran**. Se limpian aparte con `sf move --cleanup`.
- Si falla la copia de un volumen, se vuelve a levantar en A y no se toca B.
