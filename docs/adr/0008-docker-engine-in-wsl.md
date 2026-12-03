# 0008 — Docker Engine inside WSL2 on Windows hosts

**Status:** Accepted (2026-12-02)

## Context

On Windows, Linux containers always run in a VM. Docker Desktop hides that VM and mounts
the Windows disk through a slow layer, with no inotify events (hot reload breaks) and with
`C:\...` paths that differ from the Linux paths on other hosts.

## Decision

- On a Windows host, install a WSL2 distro (Ubuntu) with Docker Engine and `sshd` inside.
  Docker Desktop is not used.
- WSL networking in `mirrored` mode, so published ports are reachable on the Windows
  host's IP.
- Projects and Mutagen live in the distro's filesystem (`~/proyectos`, same absolute path
  as on the other hosts).

## Consequences

- Native file and inotify performance.
- The path matches the one on the other hosts (ADR 0006).
- The initial installation requires administrator rights and probably a restart (script
  `scripts/setup-windows-host.ps1`; flow in `docs/flows/setup-windows-host.md`).
- Metrics measured inside the VM do not see Windows: its apps' memory is invisible to the
  VM. `sf probe` therefore also reads Windows' memory through interop and the score uses
  the lower free value (flow `probe-and-hosts.md`). The VM's disk is a virtual disk, so its
  free space can overstate what Windows really has.
- Caution with tools packaged as MSIX apps (including some desktop apps): writes they make
  under `%APPDATA%` or `%LOCALAPPDATA%` are virtualized. Setup scripts therefore write
  outside AppData.
