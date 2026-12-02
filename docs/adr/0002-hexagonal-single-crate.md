# 0002 — Arquitectura hexagonal en un solo crate

**Estado:** reemplazado por [0010](0010-workspace-with-core-crate.md) (2026-12-02). La
parte hexagonal sigue vigente; cambia "un solo crate" por un workspace.

## Contexto

La lógica interesante (elegir host, validar restricciones, armar un plan) tiene que poder
probarse sin Docker ni red. A la vez, el proyecto es chico (estimado 4–8 mil líneas), y un
workspace de varios crates suma ceremonia sin beneficio todavía.

## Decisión

- Un solo crate binario `softflow` (binario `sf`).
- Módulos:
  - `core/`: dominio puro y traits (puertos). Sin I/O, sin dependencias de los demás
    módulos.
  - `adapters/`: implementaciones de los puertos (docker, ssh, mutagen, métricas).
  - `cli/` y `daemon/`: puntos de entrada; construyen adaptadores y llaman al core.
- Si el proyecto crece, `core` se extrae primero a su propio crate.

## Consecuencias

- Tests unitarios del core con adaptadores falsos (fakes) en memoria.
- La regla "core no importa adapters" se verifica en revisión de código. No la impone el
  compilador mientras sea un solo crate.
