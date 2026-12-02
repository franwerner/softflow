# ADR — índice

Decisiones de arquitectura. Leé la descripción y abrí solo el ADR que necesites.
Formato de cada ADR: **Estado, Contexto, Decisión, Consecuencias.**
Para agregar uno: copiá el formato, usá el siguiente número y sumalo a esta tabla.

| ADR | Título | Descripción |
|---|---|---|
| [0001](0001-rust.md) | Rust como lenguaje | Por qué Rust y no Go: tamaño del proyecto ideal para aprender, sin necesidades que Go cubra mejor de forma decisiva. |
| [0002](0002-hexagonal-single-crate.md) | Hexagonal en un solo crate | **Reemplazado por 0010.** Dominio puro separado de adaptadores; la parte de "un solo crate" ya no aplica. |
| [0003](0003-shell-out-to-clis.md) | Llamar a los CLIs | Docker, SSH y Mutagen se usan ejecutando sus CLIs, no librerías: Compose completo y `~/.ssh/config` gratis. |
| [0004](0004-docker-labels-as-state.md) | Labels de Docker como estado | Qué corre dónde se lee de labels `softflow.*` en los contenedores; no hay base de datos propia. |
| [0005](0005-placement-at-up-time.md) | Ubicar al levantar, no migrar en vivo | El host se elige en `sf up`; mover un stack con volúmenes es una acción explícita (`sf move`). |
| [0006](0006-mutagen-same-path-sync.md) | Sync con Mutagen en la misma ruta | Los proyectos existen en la misma ruta absoluta en todos los hosts para que los bind mounts funcionen sin tocar el compose. |
| [0007](0007-ssh-tunnels-in-daemon.md) | Túneles SSH en el daemon | `sf daemon` mantiene `ssh -L` por cada puerto publicado en un host remoto, para que todo responda en `localhost`. |
| [0008](0008-docker-engine-in-wsl.md) | Docker Engine dentro de WSL2 | En Windows se usa Docker Engine en una distro WSL2 (no Docker Desktop) por velocidad de archivos, inotify y rutas Linux. |
| [0009](0009-agentless-probe-over-ssh.md) | Métricas sin agente, por SSH | Las métricas se obtienen corriendo `sf probe --json` por SSH en cada host; no hay servicio escuchando. |
| [0010](0010-workspace-with-core-crate.md) | Workspace con `softflow-core` aparte | El dominio es un crate propio con dependencias mínimas, para que el compilador y `just check` hagan cumplir la arquitectura. |
| [0011](0011-agent-interface-skill-and-mcp.md) | Interfaz para agentes | CLI con `--json` en todo, un skill para Claude Code y `sf mcp` (servidor MCP por stdio en el mismo binario, fase 7). |
