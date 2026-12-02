# Flow: Prepare a Windows host (phase 0)

## Goal

Get a Windows host ready to receive stacks: Docker Engine inside WSL2, SSH reachable from
the other hosts, and the same projects path as the other hosts (ADR 0008).

Scripts:

- `scripts/setup-windows-host.ps1` — runs on the Windows host, as administrator.
- `scripts/setup-wsl-ubuntu.sh` — runs inside the distro as root (called by the script above).

## Steps

```mermaid
flowchart TD
    A["Enable WSL2<br/>(wsl --install --no-distribution, admin)"] --> B{"Reboot required?"}
    B -- yes --> R["Reboot, run the script again"] --> C
    B -- no --> C[".wslconfig: networkingMode=mirrored"]
    C --> D["Install and register Ubuntu<br/>(wsl --install -d Ubuntu --no-launch)"]
    D --> E["Stage base (root): user, /etc/wsl.conf with systemd,<br/>docker.io + docker-compose-v2 + openssh-server, ~/proyectos"]
    E --> F["Restart the distro (wsl --terminate)"]
    F --> G["Stage services (root): sshd on 2222, keys only;<br/>docker and ssh enabled in systemd"]
    G --> H["Authorize the public key of the other host"]
    H --> I["Firewall: Windows rule + Hyper-V rule for 2222,<br/>LAN and Tailscale only"]
    I --> J["Scheduled task 'Softflow WSL keepalive'<br/>(at sign-in, keeps the distro running)"]
    J --> K["On the other host: SSH alias, docker context,<br/>static sf binary in ~/.cargo/bin"]
    K --> L["sf hosts shows both hosts"]
```

## On the other host (the one that sends stacks)

```sh
# ~/.ssh/config
Host beta
    HostName <tailscale or LAN address of the Windows host>
    Port 2222
    User <your user>

docker context create beta --docker host=ssh://beta
cargo build --release --target x86_64-unknown-linux-musl -p softflow   # static binary
ssh beta mkdir -p .cargo/bin && scp target/x86_64-unknown-linux-musl/release/sf beta:.cargo/bin/sf
```

Then add `beta` to `softflow.toml` and check with `sf hosts` and
`docker --context beta run --rm hello-world`.

## Details and pitfalls

- **The distro is not registered by the first install.** `wsl --install -d Ubuntu --no-launch`
  run before the reboot only installs the WSL feature. After the reboot it has to be run
  again to register the distro.
- **Ubuntu enables SSH through socket activation on port 22.** The `Port 2222` setting is
  ignored until `ssh.socket` is disabled and `ssh.service` is enabled instead.
- **Two firewalls.** In mirrored mode, inbound traffic to WSL is filtered by the Windows
  firewall **and** by the Hyper-V firewall (`New-NetFirewallHyperVRule` with the WSL
  `VMCreatorId`). Both rules are needed, and the Hyper-V one only takes effect after
  `wsl --shutdown`.
- **The Wi-Fi network may be classified as Public**, so the Windows rule applies to every
  profile but is limited to the LAN and Tailscale address ranges.
- **WSL shuts down when idle,** taking `sshd` and `dockerd` with it: remote hosts then get
  connection timeouts. The keepalive task runs `wsl.exe -d Ubuntu --exec sleep infinity` in
  a loop.
- **SSH keys with a passphrase need an agent.** `sf` runs `ssh` non-interactively
  (`BatchMode`), so the key must be loaded in `ssh-agent` and `SSH_AUTH_SOCK` must be set in
  the shell that runs `sf`.
- **WSL memory:** by default the distro gets half of the Windows host's RAM. Raise it with
  `memory=<size>` under `[wsl2]` in `.wslconfig` if stacks need more.
- **MSIX-packaged tools** virtualize writes under `%APPDATA%` / `%LOCALAPPDATA%`; the
  scripts keep their files in `%USERPROFILE%\.softflow`.
