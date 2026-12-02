# Flujo: preparar un host Windows (fase 0)

## Objetivo

Dejar la notebook lista para recibir stacks: Docker Engine en WSL2, SSH accesible desde la
PC y la misma ruta de proyectos (ADR 0008).

## Pasos

```mermaid
flowchart TD
    A["Windows: habilitar WSL2<br/>(wsl --install, requiere admin)"] --> B{"¿Pide reinicio?"}
    B -- sí --> R["Reiniciar notebook"] --> C
    B -- no --> C["Instalar Ubuntu en WSL<br/>usuario: franquillo"]
    C --> D[".wslconfig: networkingMode=mirrored<br/>(fuera de AppData)"]
    D --> E["En Ubuntu: Docker Engine + compose plugin<br/>usuario en grupo docker"]
    E --> F["En Ubuntu: openssh-server en puerto 2222<br/>clave pública de la PC en authorized_keys"]
    F --> G["Arranque automático de WSL al iniciar sesión<br/>(tarea programada)"]
    G --> H["mkdir -p /home/franquillo/proyectos"]
    H --> I["Instalar sf en Ubuntu"]
    I --> J["En la PC: alias SSH 'notebook' + docker context"]
    J --> K["sf hosts muestra las dos máquinas"]
```

## Detalles

- **Puerto SSH 2222:** Windows no tiene `sshd` propio en el 22 hoy, pero se evita chocar si
  se habilita más adelante.
- **Mirrored networking:** los puertos publicados por Docker en WSL quedan en la IP de la
  notebook en la LAN, sin `portproxy`.
- **WSL tiene que estar vivo:** WSL se apaga si no hay procesos. Una tarea programada lo
  inicia al iniciar sesión y lo mantiene con `sshd` y `dockerd` corriendo.
- **Firewall de Windows:** abrir 2222/tcp solo para la red privada y Tailscale.
