# Planificación

Fases en orden. Cada una termina con algo usable y su criterio de "terminado".

## Fase 0 — Preparar la notebook

- WSL2 + Ubuntu, Docker Engine, `sshd` en 2222, red mirrored, arranque automático
  (flujo [`setup-notebook.md`](flows/setup-notebook.md)).
- Script `scripts/setup-notebook.ps1` (idempotente).
- En la PC: alias SSH `notebook` y `docker context create notebook`.

**Terminado cuando:** desde la PC, `docker --context notebook run --rm hello-world`
funciona y `ssh notebook` entra sin contraseña.

## Fase 1 — Esqueleto, `sf probe` y `sf hosts`

- Proyecto Rust con la estructura hexagonal (ADR 0002), lints y `cargo test` en verde.
- `sf probe --json` con métricas locales.
- `softflow.example.toml` y carga de config.
- `sf hosts`: probe local + remoto por SSH en paralelo, con puntaje.

**Terminado cuando:** `sf hosts` muestra la PC (y la notebook si ya existe) con CPU, RAM,
disco y puntaje; un host caído aparece como "no disponible" sin romper el comando.

## Fase 2 — `sf up` / `sf down` / `sf ls` con host manual

- Análisis del compose (`docker compose config --format json`).
- `sf up --on <host>`: levantar con labels `softflow.*` usando `--context`.
- `sf ls` leyendo labels de todos los hosts (ADR 0004).
- `sf down` encontrando el host por label.

- `--json` en `up`, `down` y `ls` (ADR 0011).
- Skill `skills/softflow/SKILL.md` para Claude Code.

**Terminado cuando:** un Supabase de un worktree se levanta en la notebook con
`sf up --on notebook`, aparece en `sf ls` y `sf down` lo baja, y un agente con el skill
puede hacer lo mismo leyendo el JSON.

## Fase 3 — Túneles (`sf daemon`)

- Daemon con socket Unix, servicio `systemd --user`.
- Túneles `ssh -L` por puerto publicado, con reconexión (flujo
  [`tunnels.md`](flows/tunnels.md)).
- `sf up` y `sf down` abren y cierran túneles.

**Terminado cuando:** con un stack en la notebook, `psql -h localhost -p <puerto>` desde la
PC conecta, y el túnel se recupera solo si se corta.

## Fase 4 — Sync de código (Mutagen)

- Adaptador de Mutagen: crear, flush, pausar, terminar (flujo [`sync.md`](flows/sync.md)).
- `sf up` sincroniza antes de levantar un stack remoto con bind mounts.

**Terminado cuando:** un frontend con hot reload levantado en la notebook recarga al
editar un archivo en la PC.

## Fase 5 — Ubicación automática

- Puntaje por host y reglas (flujo [`up.md`](flows/up.md)): `pin`, restricciones de host,
  `prefer_local_above`.
- `sf up` sin `--on` elige solo y explica por qué.

**Terminado cuando:** `sf up` manda a la notebook un stack sin restricciones cuando la PC
tiene poca RAM, y deja local uno con `network_mode: host`.

## Fase 6 — `sf move` y pulido

- `sf move` con copia de volúmenes (flujo [`move.md`](flows/move.md)).
- `sf doctor` (versiones de docker, ssh y mutagen; conectividad; config).
- Tests de integración.

**Terminado cuando:** un Supabase con datos se muda de host sin perder la base.

## Fase 7 — `sf mcp` para agentes

- Servidor MCP por stdio con `rmcp` (ADR 0011).
- Tools: `sf_hosts`, `sf_ls`, `sf_up`, `sf_down`, `sf_logs`, con los mismos esquemas JSON
  del CLI.
- Instrucciones para registrarlo en Claude Code (`claude mcp add softflow -- sf mcp`).

**Terminado cuando:** un agente sin acceso a shell levanta y baja un stack usando solo las
tools MCP.

## Estimación

| Fases | Líneas de Rust aprox. |
|---|---|
| 1–2 (MVP) | ~1.500 |
| 3–5 (uso diario) | ~3.500–4.500 |
| 6 (completo) | ~6.000–8.000 |
| 7 (MCP) | +500–800 |
