# Flujo: `sf down`

## Objetivo

Bajar el stack del proyecto actual esté donde esté, y limpiar lo que Softflow abrió para
él (túneles, sync).

```
sf down              # proyecto del directorio actual
sf down X            # por nombre
sf down -- -v        # pasa flags a docker compose down (ojo: -v borra volúmenes)
```

## Diagrama

```mermaid
sequenceDiagram
    actor U as Usuario
    participant CLI as sf down
    participant H as Hosts (docker ps por SSH)
    participant RD as Docker del host donde corre
    participant D as sf daemon
    participant MUT as Mutagen

    U->>CLI: sf down
    CLI->>H: buscar label softflow.project=X en todos los hosts
    H-->>CLI: corre en <host>
    CLI->>RD: docker --context <host> compose -p X down
    RD-->>CLI: ok
    CLI->>D: cerrar túneles de X
    CLI->>MUT: pausar sesión de sync de X
    CLI-->>U: "X detenido en <host>"
```

## Notas

- La sync se **pausa**, no se termina: el próximo `sf up` en el mismo host arranca sin
  volver a copiar todo. `sf sync prune` termina las sesiones pausadas.
- Si el stack no aparece en ningún host, `sf down` corre `docker compose down` local por
  compatibilidad y avisa.
