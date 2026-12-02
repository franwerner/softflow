# 0003 — Usar Docker, SSH y Mutagen a través de sus CLIs

**Estado:** aceptado (2026-12-02)

## Contexto

Opciones: librerías (`bollard` para la API de Docker, `russh`/`ssh2` para SSH) o ejecutar
los CLIs. Compose solo existe completo como plugin del CLI de Docker; ninguna librería de
Rust lo implementa. Mutagen no tiene API estable para usar como librería. Para SSH, las
librerías ignoran `~/.ssh/config`, ControlMaster y los agentes configurados.

## Decisión

Ejecutar `docker` (con `--context`), `ssh` y `mutagen` como procesos con
`tokio::process::Command`, pidiendo salida en JSON cuando exista (`--format json`).

## Consecuencias

- Compose funciona completo (build, depends_on, profiles, env files).
- Se reutiliza la config SSH del usuario (alias `pc`, claves, Tailscale).
- Dependencia de versiones de los CLIs: los adaptadores validan versión mínima en
  `sf doctor`.
- El parseo de salida queda encapsulado en cada adaptador.
