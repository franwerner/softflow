# Flujo: `sf ls`

## Objetivo

Mostrar todos los stacks manejados por Softflow, en qué host corren y cómo acceder.

## Diagrama

```mermaid
sequenceDiagram
    actor U as Usuario
    participant CLI as sf ls
    participant H1 as Host 1
    participant H2 as Host 2
    participant D as sf daemon (local)

    U->>CLI: sf ls
    par en paralelo
        CLI->>H1: docker ps --filter label=softflow.managed=true --format json
        H1-->>CLI: contenedores + labels + puertos
    and
        CLI->>H2: ssh ... docker ps --filter ... --format json
        H2-->>CLI: contenedores + labels + puertos
    end
    CLI->>D: estado de túneles
    D-->>CLI: puertos con túnel activo
    CLI->>CLI: agrupar por softflow.project
    CLI-->>U: tabla: proyecto, host, servicios (up/total), puertos, túnel ok/caído
```

## Salida de ejemplo

```
PROYECTO          HOST       SERVICIOS  PUERTOS                    TÚNEL
fur272-supabase   notebook   8/8        52720, 52721, 52722        ok
fur269-ui         pc         1/1        3000                       local
consultor-ia      pc         2/2        55321                      local
```
