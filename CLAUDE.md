# CLAUDE.md

Guía para trabajar en Softflow con Claude (y para cualquier persona nueva en el repo).

## Qué es

CLI en Rust (`sf`) que reparte stacks de `docker compose` entre varias máquinas de
desarrollo según sus recursos, sincroniza el código con Mutagen y reenvía los puertos a
`localhost`. Resumen en [`README.md`](README.md).

## Cómo leer la documentación (obligatorio)

La documentación está indexada para no tener que leerla entera:

1. **Leé primero [`docs/index.md`](docs/index.md).** Lista cada sección de `docs/` con
   una descripción de una línea.
2. Dentro de una sección con muchos archivos (`docs/adr/`, `docs/flows/`), **leé su
   `index.md`**: es un glosario con una descripción corta de cada archivo.
3. **Abrí solo los archivos cuya descripción coincida con lo que necesitás.** No leas
   todos los ADR o flujos "por las dudas".

Cuando agregues, renombres o borres un archivo en `docs/adr/` o `docs/flows/`,
**actualizá su `index.md` en el mismo commit**. Lo mismo con `docs/index.md` si agregás
una sección nueva.

## Arquitectura en una línea

Hexagonal en un solo crate: `src/core/` es dominio puro (sin I/O, testeable sin Docker);
`src/adapters/` habla con el mundo (docker, ssh, mutagen, métricas) llamando a sus CLIs;
`src/cli/` y `src/daemon/` son los puntos de entrada. Detalle en
[`docs/architecture.md`](docs/architecture.md).

Reglas:

- `core/` **no** importa nada de `adapters/`, `cli/` ni `daemon/`, ni hace I/O.
- Los adaptadores implementan traits definidos en `core/` (puertos).
- Docker, SSH y Mutagen se usan **llamando a sus CLIs**, no con librerías
  (ver ADR 0003).

## Comandos

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Correr todo antes de cada commit. Rust se instaló con `mise` (`mise use -g rust@stable`).

## Convenciones

- Código, nombres y mensajes de log en inglés. Documentación y mensajes al usuario en
  español.
- Commits en inglés, estilo Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`,
  `refactor:`, `test:`), uno por cambio lógico.
- Decisiones de diseño importantes → nuevo ADR en `docs/adr/` (+ index).
- Cambios en un flujo funcional → actualizar su archivo en `docs/flows/`.
- Errores: `thiserror` en `core/` y adaptadores, `anyhow` solo en `cli/` y `main.rs`.

## Máquinas

- `pc` — Linux (Omarchy / Hyprland), host principal, alias SSH `pc`.
- `notebook` — Windows con WSL2 (Ubuntu); Docker corre dentro de WSL.

Los proyectos viven en `/home/franquillo/proyectos` en **todas** las máquinas (misma ruta;
ver ADR 0006).
