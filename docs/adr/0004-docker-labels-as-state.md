# 0004 — Labels de Docker como fuente de verdad

**Estado:** aceptado (2026-12-02)

## Contexto

Softflow necesita saber qué stack corre en qué host para listar, bajar y abrir túneles.
Un archivo o base de datos propia se desincroniza si alguien usa `docker` directamente o
si un host se reinicia.

## Decisión

Al levantar un stack, Softflow agrega labels a sus contenedores (vía override de compose):

- `softflow.managed=true`
- `softflow.project=<nombre del proyecto compose>`
- `softflow.origin=<host desde el que se lanzó>`
- `softflow.path=<ruta absoluta del proyecto>`

El estado se reconstruye consultando `docker ps --filter label=softflow.managed=true` en
cada host. El daemon solo cachea en memoria.

## Consecuencias

- `sf ls` siempre refleja la realidad, aunque se haya usado `docker` a mano.
- Consultar el estado requiere una llamada SSH por host (aceptable con pocos hosts).
- Stacks levantados sin Softflow no aparecen, y es lo esperado.
