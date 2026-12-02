# Flujo: túneles en `sf daemon`

## Objetivo

Que `localhost:<puerto>` del host de origen llegue al stack que corre en otro host, de
forma estable.

## Estados de un túnel

```mermaid
stateDiagram-v2
    [*] --> Abriendo: sf up pide túnel
    Abriendo --> Activo: ssh -L conectó
    Abriendo --> Fallido: puerto local ocupado / SSH rechazado
    Activo --> Reconectando: proceso ssh murió
    Reconectando --> Activo: reconectó
    Reconectando --> Fallido: 5 intentos sin éxito
    Fallido --> Abriendo: sf tunnels retry
    Activo --> [*]: sf down
    Fallido --> [*]: sf down
```

## Detalle

- Comando por puerto:
  `ssh -N -L 127.0.0.1:<p>:127.0.0.1:<p> -o ExitOnForwardFailure=yes -o ServerAliveInterval=10 <host>`.
- Backoff de reconexión: 1, 2, 4, 8 y 16 s.
- Al arrancar, el daemon reconstruye los túneles necesarios con `sf ls` (labels
  `softflow.origin` = este host), así sobreviven a un reinicio.
- `sf` habla con el daemon por `$XDG_RUNTIME_DIR/softflow.sock` (JSON por línea).

## Por qué escuchar en 127.0.0.1

Solo este host necesita el acceso. Los contenedores locales llegan igual con
`host.docker.internal`, que apunta al host.
