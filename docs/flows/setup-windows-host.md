# Flow: Prepare a Windows host (phase 0)

## Goal

Get a Windows host ready to receive stacks: Docker Engine inside WSL2, SSH reachable from
the local host, and the same projects path as the other hosts (ADR 0008).

Script: `scripts/setup-windows-host.ps1`.

## Steps

```mermaid
flowchart TD
    A["Windows: enable WSL2<br/>(wsl --install, requires admin)"] --> B{"Reboot required?"}
    B -- yes --> R["Reboot the Windows host"] --> C
    B -- no --> C["Install Ubuntu in WSL<br/>user: your user"]
    C --> D[".wslconfig: networkingMode=mirrored<br/>(not under AppData)"]
    D --> E["In Ubuntu: Docker Engine + compose plugin<br/>user in the docker group"]
    E --> F["In Ubuntu: openssh-server on port 2222<br/>local host's public key in authorized_keys"]
    F --> G["Auto-start WSL at sign-in<br/>(scheduled task)"]
    G --> H["mkdir -p ~/proyectos"]
    H --> I["Install sf in Ubuntu"]
    I --> J["On the local host: SSH alias 'beta' + Docker context"]
    J --> K["sf hosts shows both hosts"]
```

## Details

- **SSH port 2222:** Windows does not run its own `sshd` on port 22 today, but using 2222
  avoids a clash if one is enabled later.
- **Mirrored networking:** ports published by Docker in WSL are exposed on the Windows
  host's LAN address, without `portproxy`.
- **WSL must stay alive:** WSL shuts down when no processes are running. A scheduled task
  starts it at sign-in and keeps `sshd` and `dockerd` running.
- **Windows firewall:** open 2222/tcp only for the private network and Tailscale.
