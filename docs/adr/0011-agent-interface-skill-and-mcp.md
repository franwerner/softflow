# 0011 — Interfaz para agentes: CLI con JSON, skill y `sf mcp`

**Estado:** aceptado (2026-12-02)

## Contexto

Softflow no lo va a usar solo una persona: agentes de IA lo van a usar para levantar y
bajar contenedores. Las opciones eran un servidor MCP aparte, un skill que enseñe a usar
el CLI, o ambos.

## Decisión

1. **CLI pensado para agentes desde el día uno.** Todo comando acepta `--json` y devuelve
   un objeto estable. Los errores también salen en JSON, con un `code` estable. Los
   códigos de salida están documentados. Nada interactivo: las confirmaciones se saltan
   con `--yes`.
2. **Skill** (`skills/softflow/SKILL.md`): le explica al agente cuándo usar `sf`, qué
   comandos hay y cómo leer el JSON. Llega en la fase 2.
3. **`sf mcp`** (fase 7): subcomando del mismo binario que expone un servidor MCP por
   stdio con el crate `rmcp`. Es otro punto de entrada de la arquitectura hexagonal, igual
   que `cli/` y `daemon/`: llama al core y a los adaptadores directamente, sin ejecutar el
   CLI. Tools previstas: `sf_hosts`, `sf_ls`, `sf_up`, `sf_down`, `sf_logs`.

## Consecuencias

- No hay un servidor ni un proceso extra corriendo: el cliente MCP lanza `sf mcp` cuando
  lo necesita.
- Las salidas JSON son un contrato: cambiarlas rompe al skill y al MCP. Se versionan con un
  campo `schema_version`.
- Los permisos por tool del MCP permiten, por ejemplo, dejar `sf_ls` libre y pedir
  confirmación para `sf_up`.
