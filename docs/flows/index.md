# Flows — index

How Softflow works at a functional level, with Mermaid diagrams. Read the descriptions
first and open only the flow you need. If you change the behavior of a command, update its
flow in the same commit.

| Flow | Description |
|---|---|
| [`probe-and-hosts.md`](probe-and-hosts.md) | `sf probe` and `sf hosts`: how CPU, RAM and disk are measured on each host over SSH, and how they are shown. |
| [`up.md`](up.md) | `sf up`: analyze the compose file, choose a host, sync code, start the stack with labels, and open tunnels. The main flow. |
| [`down.md`](down.md) | `sf down`: find where the stack runs, stop it, close its tunnels, and pause the sync. |
| [`ls.md`](ls.md) | `sf ls`: rebuild which stack runs where by reading Docker labels on all hosts. |
| [`tunnels.md`](tunnels.md) | Lifecycle of tunnels in `sf daemon`: open, watch, reconnect, and close. |
| [`sync.md`](sync.md) | Lifecycle of a Mutagen sync session per project: create, wait for the first sync, pause, and terminate. |
| [`setup-windows-host.md`](setup-windows-host.md) | Phase 0: prepare a Windows host (WSL2, Docker Engine, sshd, mirrored networking, Mutagen, `sf`). |
| [`move.md`](move.md) | `sf move`: explicitly move a stack with its named volumes to another host, with rollback, `--overwrite-volumes` and `--cleanup`. |
