# Flujos — índice

Cómo funciona Softflow a nivel funcional, con diagramas Mermaid. Leé la descripción y
abrí solo el flujo que necesites. Si cambiás el comportamiento de un comando, actualizá su
flujo en el mismo commit.

| Flujo | Descripción |
|---|---|
| [`probe-and-hosts.md`](probe-and-hosts.md) | `sf probe` y `sf hosts`: cómo se miden CPU, RAM y disco de cada máquina por SSH y cómo se muestran. |
| [`up.md`](up.md) | `sf up`: analizar el compose, elegir host, sincronizar código, levantar con labels y abrir túneles. El flujo principal. |
| [`down.md`](down.md) | `sf down`: encontrar dónde corre el stack, bajarlo, cerrar túneles y pausar la sync. |
| [`ls.md`](ls.md) | `sf ls`: reconstruir qué stack corre dónde leyendo labels de Docker en todos los hosts. |
| [`tunnels.md`](tunnels.md) | Ciclo de vida de los túneles en `sf daemon`: abrir, vigilar, reconectar y cerrar. |
| [`sync.md`](sync.md) | Ciclo de vida de una sesión de Mutagen por proyecto: crear, esperar la primera sync, pausar y terminar. |
| [`setup-notebook.md`](setup-notebook.md) | Fase 0: preparar un host Windows (WSL2, Docker Engine, sshd, red mirrored, Mutagen, `sf`). |
| [`move.md`](move.md) | `sf move` (fase 6): mudar un stack con volúmenes de un host a otro de forma explícita. |
