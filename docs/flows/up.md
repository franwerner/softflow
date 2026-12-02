# Flujo: `sf up`

## Objetivo

Levantar el stack de compose del directorio actual en la máquina más conveniente,
dejando sus puertos disponibles en `localhost` del host de origen.

```
sf up                 # elige host automáticamente
sf up --on notebook   # fuerza un host
sf up -- -d --build   # todo lo que va después de -- se pasa a docker compose up
```

## Diagrama

```mermaid
sequenceDiagram
    actor U as Usuario
    participant CLI as sf up
    participant CORE as core::placement
    participant DC as docker compose (local)
    participant MUT as Mutagen
    participant RD as Docker del host elegido
    participant D as sf daemon

    U->>CLI: sf up (en /home/franquillo/proyectos/X)
    CLI->>DC: docker compose config --format json
    DC-->>CLI: servicios, puertos, volúmenes, network_mode
    CLI->>CLI: probe de todos los hosts (ver probe-and-hosts.md)
    CLI->>CORE: elegir host(stack, métricas, config)
    CORE-->>CLI: plan (host destino + pasos)
    alt host destino es remoto
        CLI->>MUT: asegurar sesión de sync del proyecto
        MUT-->>CLI: primera sync completa
    end
    CLI->>RD: docker --context <host> compose up -d (+ override con labels softflow.*)
    RD-->>CLI: contenedores arriba
    alt host destino es remoto
        CLI->>D: abrir túneles para los puertos publicados
        D-->>CLI: túneles listos
    end
    CLI-->>U: "X corriendo en <host>; puertos en localhost: ..."
```

## Reglas de ubicación

En orden:

1. `--on <host>` manda.
2. Proyecto fijado en la config (`[projects.X] pin = "pc"`).
3. Stack con restricciones de host (`network_mode: host`, `devices`, GPU, montaje de
   `/var/run/docker.sock`): va al host local.
4. Si no, el host con mayor puntaje. Si el local tiene puntaje ≥ `prefer_local_above`
   (por defecto 40), se queda local para evitar sync innecesaria.

## Labels que se agregan

Por override de compose, en todos los servicios:

```
softflow.managed=true
softflow.project=<proyecto>
softflow.origin=<host de origen>
softflow.path=<ruta absoluta>
```

## Errores y casos borde

- **Puerto ocupado en localhost** (al abrir el túnel): se informa qué proceso lo usa; el
  stack queda arriba en el remoto y se puede reintentar con `sf tunnels`.
- **Sync que no termina** (proyecto enorme): se muestra el progreso; `Ctrl+C` cancela sin
  levantar nada.
- **El stack ya corre en otro host:** no se duplica; se informa dónde está.
- **Host destino cae a mitad:** se muestra el error de compose tal cual; nada queda a
  medias en local.
