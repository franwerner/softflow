# 0005 — Ubicar al levantar; no migrar en vivo

**Estado:** aceptado (2026-12-02)

## Contexto

Muchos stacks tienen volúmenes con datos (por ejemplo, Postgres de Supabase). Moverlos de
host implica parar, copiar el volumen y volver a levantar. Hacerlo automáticamente
mientras se trabaja es riesgoso: pérdida de datos o cortes inesperados.

## Decisión

- El host se elige **una vez**, en `sf up`.
- No hay rebalanceo automático de stacks en ejecución.
- Mover un stack es explícito: `sf move <proyecto> --to <host>` (fase 6). Para, copia los
  volúmenes nombrados por SSH y levanta en el destino.

## Consecuencias

- Comportamiento predecible: un stack no cambia de lugar solo.
- Si un host se satura después, `sf hosts` lo muestra y el usuario decide.
- `sf up` puede sugerir otro host si el preferido está bajo presión.
