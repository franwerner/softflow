# Flujo: `sf probe` y `sf hosts`

## Objetivo

Saber cuántos recursos libres tiene cada máquina, para mostrarlos (`sf hosts`) y para
elegir dónde levantar (`sf up`).

## `sf probe --json`

Corre en la máquina local y termina. Devuelve:

```json
{
  "hostname": "omarchy",
  "cpu": { "cores": 16, "usage_pct": 41.2, "load_1m": 5.8 },
  "memory": { "total_mb": 31800, "available_mb": 4100 },
  "disk": { "path": "/home", "total_gb": 900, "available_gb": 210 },
  "containers_running": 24,
  "softflow_version": "0.1.0"
}
```

## `sf hosts`

```mermaid
sequenceDiagram
    actor U as Usuario
    participant CLI as sf hosts
    participant CFG as Config
    participant L as Host local
    participant R as Host remoto
    U->>CLI: sf hosts
    CLI->>CFG: leer softflow.toml (lista de hosts)
    par en paralelo, timeout 3 s
        CLI->>L: sf probe --json (proceso local)
        L-->>CLI: métricas
    and
        CLI->>R: ssh <host> sf probe --json
        R-->>CLI: métricas
    end
    CLI->>CLI: calcular puntaje de cada host
    CLI-->>U: tabla: host, CPU, RAM libre, disco, contenedores, puntaje
```

## Puntaje

El puntaje (0 a 100, más alto = más libre) lo calcula `core::placement`:

- 60 % RAM disponible relativa,
- 30 % CPU libre (100 − uso),
- 10 % disco disponible.

Un host bajo el umbral de RAM mínima (`min_free_mem_mb` en la config) recibe puntaje 0.

## Errores

- Host que no responde en 3 s: aparece como `no disponible` con el motivo (timeout,
  SSH rechazado, `sf` no instalado).
- JSON inválido o versión de `sf` distinta: se muestra la advertencia y se sigue con los
  demás hosts.
