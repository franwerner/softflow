# 0009 — Métricas sin agente, por SSH

**Estado:** aceptado (2026-12-02)

## Contexto

Para elegir host hacen falta CPU, RAM y disco de cada máquina. Un agente HTTP por host
suma un puerto abierto, autenticación y otro proceso que mantener.

## Decisión

- `sf probe --json` imprime las métricas de la máquina local y termina.
- Para un host remoto, `sf` ejecuta `ssh <host> sf probe --json` y parsea la salida.
- Las consultas a varios hosts van en paralelo con un timeout corto (3 s). Un host que no
  responde queda marcado como no disponible.

## Consecuencias

- Nada escuchando en la red; la seguridad es la de SSH.
- `sf` tiene que estar instalado en cada host (el mismo binario).
- Latencia por consulta de unos 100–300 ms; aceptable porque solo se consulta en
  `sf up` y `sf hosts`.
