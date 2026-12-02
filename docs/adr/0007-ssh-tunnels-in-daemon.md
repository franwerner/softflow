# 0007 — Túneles SSH gestionados por `sf daemon`

**Estado:** aceptado (2026-12-02)

## Contexto

Las apps y los `.env` apuntan a `localhost:<puerto>`. Si un stack corre en otro host, ese
puerto existe allá, no acá. Editar los `.env` cada vez que un stack cambia de lugar es
justo lo que Softflow quiere evitar.

## Decisión

- `sf daemon` corre en cada host como servicio de usuario (systemd `--user` en Linux).
- Por cada puerto publicado de un stack remoto lanzado desde este host, mantiene un
  `ssh -N -L 127.0.0.1:<p>:127.0.0.1:<p> <host>` (con `ExitOnForwardFailure` y
  `ServerAliveInterval`).
- Si el túnel muere, lo relanza con backoff. Cuando el stack baja, lo cierra.
- `sf` se comunica con el daemon por un socket Unix en `$XDG_RUNTIME_DIR/softflow.sock`.

## Consecuencias

- `localhost:<puerto>` funciona igual sin importar dónde corre el stack.
- Contenedores locales que llaman a `host.docker.internal:<p>` también llegan, porque
  el túnel escucha en el host.
- Si el puerto ya está ocupado localmente, el túnel falla y `sf up` lo informa.
