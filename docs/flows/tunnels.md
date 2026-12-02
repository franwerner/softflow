# Flow: tunnels in `sf daemon`

## Goal

Make `localhost:<port>` on the origin host reach the stack running on another host, in a
stable way.

## Tunnel states

```mermaid
stateDiagram-v2
    [*] --> Opening: sf up requests a tunnel
    Opening --> Active: ssh -L connected
    Opening --> Failed: local port in use / SSH refused
    Active --> Reconnecting: ssh process died
    Reconnecting --> Active: reconnected
    Reconnecting --> Failed: 5 failed attempts
    Failed --> Opening: sf tunnels retry
    Active --> [*]: sf down
    Failed --> [*]: sf down
```

## Details

- Command per port:
  `ssh -N -L 127.0.0.1:<p>:127.0.0.1:<p> -o ExitOnForwardFailure=yes -o ServerAliveInterval=10 <host>`.
- Reconnect backoff: 1, 2, 4, 8 and 16 s.
- On startup, the daemon rebuilds the required tunnels using `sf ls` (labels
  `softflow.origin` = this host), so they survive a restart.
- `sf` talks to the daemon through `$XDG_RUNTIME_DIR/softflow.sock` (one JSON message per
  line).

## Why listen on 127.0.0.1

Only this host needs access. Local containers still reach it through
`host.docker.internal`, which points to the host.
