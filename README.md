# Softflow

Reparte contenedores de Docker entre dos (o más) máquinas de desarrollo según los
recursos libres de cada una, sin que tus apps se enteren: todo sigue respondiendo en
`localhost`.

```
sf up        # levanta el compose del proyecto en la máquina con más recursos libres
sf ls        # qué stack corre dónde
sf down      # baja el stack y cierra sus túneles
sf hosts     # CPU / RAM / disco de cada máquina
```

## Cómo funciona (resumen)

- **Docker por SSH:** cada máquina controla el Docker de la otra con contextos SSH.
- **Mutagen:** sincroniza las carpetas de proyectos en **la misma ruta** en todas las
  máquinas, así los bind mounts y el hot reload funcionan donde sea.
- **Túneles de puertos:** `sf daemon` reenvía los puertos de los stacks remotos a
  `localhost`, para que los `.env` no cambien.
- **Labels de Docker:** cada contenedor lleva `softflow.*`; Docker es la fuente de verdad
  de qué corre dónde.

Detalle completo en [`docs/`](docs/index.md).

## Estado

En desarrollo. Ver [`docs/plan.md`](docs/plan.md) para las fases.

## Requisitos

- Rust stable (para compilar)
- En cada máquina: Docker Engine con `docker compose`, servidor SSH y Mutagen
- Acceso SSH sin contraseña entre las máquinas

## Desarrollo

```sh
just check     # fmt, clippy, tests, cargo-deny, typos y chequeos de arquitectura/docs
just run hosts # cargo run -p softflow -- hosts
```

Herramientas (con `mise`): `rust`, `just`, `typos`, `lefthook`, `cargo-deny`.
Después de clonar: `lefthook install`.
