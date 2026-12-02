# Arquitectura

## Problema

Hay dos máquinas de desarrollo potentes (una PC Linux y una notebook Windows). Una se
satura de contenedores mientras la otra está ociosa. Softflow reparte los stacks de
`docker compose` entre ellas según los recursos libres, sin que el desarrollador cambie
su forma de trabajar: el código se edita en un solo lugar y todo responde en `localhost`.

## Vista general

```mermaid
flowchart LR
    subgraph PC["PC Linux"]
        CLI1["sf (CLI)"]
        D1["sf daemon"]
        DK1["Docker Engine"]
        SRC1["/home/franquillo/proyectos"]
    end
    subgraph NB["Notebook — WSL2 Ubuntu"]
        CLI2["sf (CLI)"]
        D2["sf daemon"]
        DK2["Docker Engine"]
        SRC2["/home/franquillo/proyectos"]
    end
    CLI1 -- "docker --context (SSH)" --> DK2
    CLI2 -- "docker --context (SSH)" --> DK1
    SRC1 <-- "Mutagen" --> SRC2
    D1 -- "túnel SSH -L" --> DK2
    D2 -- "túnel SSH -L" --> DK1
```

Todas las máquinas son simétricas: cada una tiene `sf`, su Docker y el daemon. Cualquiera
puede mandar trabajo a cualquiera.

## Componentes

| Componente | Responsabilidad |
|---|---|
| **Probe** (`sf probe`) | Devuelve en JSON CPU, RAM, disco y contenedores de la máquina local. Se invoca por SSH en cada host (sin agente residente). |
| **Planner** (`core::placement`) | Con las métricas de cada host y las restricciones del compose, elige el host y arma un plan de pasos. Lógica pura. |
| **Executor** (`adapters::docker`) | Ejecuta `docker compose` contra el host elegido usando `--context`. Etiqueta los contenedores con labels `softflow.*`. |
| **Sync** (`adapters::mutagen`) | Crea, pausa y termina sesiones de Mutagen por proyecto, en la misma ruta en ambos hosts. |
| **Tunnels** (`daemon`) | Mantiene reenvíos de puertos (`ssh -L`) desde `localhost` hacia los stacks remotos y los reconecta si se caen. |
| **Config** (`config.rs`) | Lee `softflow.toml`: hosts, umbrales, proyectos fijados a un host. |
| **MCP** (`sf mcp`, fase 7) | Servidor MCP por stdio para agentes de IA. Otro punto de entrada: usa el core y los adaptadores directamente (ADR 0011). |

Todo comando acepta `--json` con salida estable (incluye `schema_version`), pensado para
agentes y scripts (ADR 0011).

## Capas (hexagonal)

```mermaid
flowchart TB
    subgraph Entradas
        CLI["cli/ (clap)"]
        DAEMON["daemon/"]
        MCP["mcp/ (rmcp, stdio)"]
    end
    subgraph Core["core/ — dominio puro"]
        MODEL["host, stack, plan"]
        PLACE["placement"]
        PORTS["traits (puertos)"]
    end
    subgraph Adaptadores
        DOCKER["docker.rs"]
        SSH["ssh.rs"]
        MUT["mutagen.rs"]
        MET["metrics.rs"]
    end
    CLI --> Core
    DAEMON --> Core
    MCP --> Core
    DOCKER -. implementa .-> PORTS
    SSH -. implementa .-> PORTS
    MUT -. implementa .-> PORTS
    MET -. implementa .-> PORTS
```

- `core/` es el crate `softflow-core`: no hace I/O ni conoce a los adaptadores. Define
  traits (`HostProbe`, `ContainerRuntime`, `SyncEngine`, `TunnelManager`) y la lógica de
  decisión. Solo puede depender de `serde` y `thiserror` (ADR 0010).
- `adapters/` (en el crate `softflow`) implementan esos traits llamando a CLIs externos.
- `cli/` y `daemon/` arman los adaptadores concretos y llaman al core.

## Estructura de carpetas

```
softflow/
├── Cargo.toml                 # workspace + [workspace.lints]
├── CLAUDE.md
├── README.md
├── justfile                   # just check = todas las verificaciones
├── lefthook.yml               # hooks de git
├── clippy.toml  deny.toml  rustfmt.toml  _typos.toml
├── softflow.example.toml
├── docs/
│   ├── index.md
│   ├── architecture.md
│   ├── plan.md
│   ├── adr/      (index.md + NNNN-titulo.md)
│   └── flows/    (index.md + nombre-del-flujo.md)
├── scripts/                   # check-doc-indexes, check-core-deps, setup-notebook...
└── crates/
    ├── softflow-core/         # dominio puro (librería)
    │   └── src/  lib.rs, host.rs, placement.rs, ports.rs
    └── softflow/              # binario sf
        └── src/  main.rs, config.rs, cli/, adapters/, daemon/, mcp/
skills/softflow/SKILL.md       # skill para agentes (fase 2)
```

## Dependencias

| Crate | Para qué |
|---|---|
| `clap` | Parseo del CLI |
| `tokio` | Runtime async (daemon, procesos externos en paralelo) |
| `serde`, `serde_json`, `toml` | Config y JSON de `probe` / `docker` |
| `thiserror`, `anyhow` | Errores (tipados en core/adapters, `anyhow` en el borde) |
| `tracing`, `tracing-subscriber` | Logs |
| `sysinfo` | Métricas locales (CPU, RAM, disco) |

Docker, SSH y Mutagen se usan vía sus CLIs (ADR 0003).

## Límites conocidos

- **Los volúmenes con datos no se mueven solos.** Un stack se ubica al hacer `sf up` y se
  queda ahí; mudarlo implica copiar volúmenes y es un comando explícito (`sf move`,
  fase 6). Ver ADR 0005.
- **Contenedores atados al host** (`network_mode: host`, `docker.sock`, GPU, `devices`)
  no se mueven: el planner los fuerza al host local.
- **Conflictos de sync:** se edita desde un solo lado; si hay conflicto, Mutagen gana con
  la PC (`two-way-resolved`, alfa = PC).
