# 0008 — Docker Engine dentro de WSL2 en hosts Windows

**Estado:** aceptado (2026-12-02)

## Contexto

En Windows, los contenedores Linux siempre corren en una VM. Docker Desktop la oculta y
monta el disco de Windows con una capa lenta, sin eventos de inotify (hot reload roto) y
con rutas `C:\...` que no coinciden con las de la PC Linux.

## Decisión

- En hosts Windows se instala una distro WSL2 (Ubuntu) con Docker Engine y `sshd`
  adentro. No se usa Docker Desktop.
- Red de WSL en modo `mirrored`, para que los puertos publicados se vean en la IP de la
  notebook.
- Los proyectos y Mutagen viven en el filesystem de la distro
  (`/home/franquillo/proyectos`).

## Consecuencias

- Rendimiento de archivos e inotify nativos.
- La ruta coincide con la de la PC (ADR 0006).
- La instalación inicial requiere permisos de administrador y probablemente un reinicio
  (script `scripts/setup-notebook.ps1`, fase 0).
- Ojo con la app de Claude en Windows: lo que se crea dentro de `AppData` desde ella queda
  virtualizado (MSIX). Los scripts de setup escriben fuera de `AppData`.
