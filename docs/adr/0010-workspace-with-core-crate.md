# 0010 — Workspace con `softflow-core` como crate aparte

**Estado:** aceptado (2026-12-02). Reemplaza a [0002](0002-hexagonal-single-crate.md).

## Contexto

El ADR 0002 eligió un solo crate y dejaba la regla "core no importa adaptadores ni hace
I/O" a la revisión de código. Queremos que esa regla la verifique una herramienta, no una
persona.

## Decisión

Workspace de Cargo con dos crates:

- `crates/softflow-core` (librería): dominio puro y puertos (traits). Sus únicas
  dependencias permitidas son `serde` y `thiserror`. Sin `tokio`, sin `std::fs` ni
  `std::process`.
- `crates/softflow` (binario `sf`): CLI, adaptadores, config y, más adelante, daemon.
  Depende de `softflow-core`.

Lo verifican tres capas:

1. **El compilador:** `softflow-core` no tiene a los adaptadores ni a `tokio` en su
   `Cargo.toml`, así que no puede usarlos.
2. **`scripts/check-core-deps.sh`:** falla si `softflow-core` declara una dependencia
   fuera de la lista permitida.
3. **`clippy.toml`:** `disallowed-methods` y `disallowed-types` prohíben I/O directo
   (`std::fs`, `std::process`) en todo el workspace salvo excepciones explícitas.

## Consecuencias

- Un error de arquitectura no compila o rompe `just check`.
- Los lints se definen una sola vez en `[workspace.lints]`.
- Agregar una dependencia al core es una decisión explícita: hay que tocar el script de
  la lista permitida (y conviene un ADR).
