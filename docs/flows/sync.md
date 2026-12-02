# Flujo: sync de código con Mutagen

## Objetivo

Que el código del proyecto exista, idéntico y en la misma ruta, en el host donde corre el
stack (ADR 0006).

## Ciclo de vida

```mermaid
stateDiagram-v2
    [*] --> Inexistente
    Inexistente --> Creando: sf up a host remoto
    Creando --> SyncInicial: mutagen sync create
    SyncInicial --> Vigilando: primera sync completa
    Vigilando --> Pausada: sf down
    Pausada --> Vigilando: sf up al mismo host
    Pausada --> [*]: sf sync prune
    Vigilando --> Conflicto: mismo archivo cambiado en ambos lados
    Conflicto --> Vigilando: gana el origen (two-way-resolved)
```

## Sesión

```
mutagen sync create \
  --name sf-<proyecto>-<host> \
  --label softflow=true \
  --mode two-way-resolved \
  --ignore-vcs \
  --ignore node_modules --ignore .next --ignore dist --ignore target \
  --ignore .turbo --ignore .venv \
  /home/franquillo/proyectos/<proyecto> \
  <host>:/home/franquillo/proyectos/<proyecto>
```

- `two-way-resolved` con el origen como alfa: si hay conflicto, gana el host desde donde
  se lanzó.
- `--ignore-vcs` excluye `.git`: el repo se maneja solo desde el origen.
- Antes de levantar, `sf up` espera a que la sesión esté en estado "watching"
  (`mutagen sync flush`).
