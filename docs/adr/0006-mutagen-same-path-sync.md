# 0006 — Sync con Mutagen en la misma ruta absoluta

**Estado:** aceptado (2026-12-02)

## Contexto

Los compose de desarrollo montan código con bind mounts (`./src:/app/src`). Docker
resuelve esas rutas en el cliente a rutas absolutas y se las pasa al daemon remoto. Si la
ruta no existe en el host remoto con los mismos archivos, el contenedor arranca vacío.
Las alternativas (SSHFS/NFS, `docker compose watch`) son lentas, no propagan eventos de
inotify o exigen tocar cada compose.

## Decisión

- Los proyectos viven en `/home/franquillo/proyectos` en **todos** los hosts.
- Antes de levantar un stack remoto, Softflow asegura una sesión de Mutagen
  (`two-way-resolved`, alfa = host de origen) para la carpeta del proyecto.
- Se excluyen de la sync: `node_modules`, `.next`, `dist`, `target`, `.turbo`, `.venv`.
  Cada host instala sus dependencias.

## Consecuencias

- Los compose no se modifican; el hot reload funciona porque los archivos son locales
  para el contenedor.
- La primera sync de un proyecto grande tarda; después solo viajan los cambios.
- Requiere Mutagen instalado en el host de origen (el agente remoto lo instala Mutagen
  por SSH).
