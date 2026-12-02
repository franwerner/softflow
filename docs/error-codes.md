# Error codes

Every failure of `sf --json` prints, on stdout and with exit code `1`:

```json
{ "schema_version": 1, "error": { "code": "already_running", "message": "..." } }
```

`code` is stable (ADR 0011): agents branch on it instead of parsing `message`. The codes
are defined in `crates/softflow-core/src/error.rs`; renaming or removing one is a breaking
change. Without `--json`, the same error is printed to stderr as `error (<code>): <message>`.
Usage errors (unknown flags, missing arguments) come from the argument parser with exit
code `2` and are not JSON.

| Code | Meaning | What to do next |
|---|---|---|
| `config_unreadable` | `softflow.toml` exists but cannot be read (or the `--config` path is wrong). | Fix the path or the file permissions. |
| `config_invalid` | `softflow.toml` has a syntax error or breaks a rule (not exactly one `local = true` host, duplicated host names, unknown fields). | Fix the file; the message says which rule failed. |
| `unknown_host` | `--on <host>` is not a host in the config. | Use one of the hosts listed in the message (or in `sf hosts`). |
| `no_compose_file` | The current directory has no compose file. | Run from the project directory or pass `-f <file>`. |
| `compose_invalid` | `docker compose config` rejected the compose files. | Fix the compose file; the message has Compose's error. |
| `host_tied` | The stack can only run on the local host (`network_mode: host`, Docker socket, devices, GPU). | Start it locally, or pass `--force` only if the user explicitly wants it remote. |
| `already_running` | The project already runs on another host. | `sf down <project>` first, then `sf up --on <host>`. |
| `stack_not_found` | No softflow stack with that name on any reachable host. | Check the name with `sf ls`. |
| `hosts_unreachable` | The stack was not found, and some hosts could not be queried. | Check `sf hosts`; the stack may be on an unreachable host. |
| `docker_unavailable` | The Docker CLI could not run or did not answer in time (local or through a context). | Check that Docker is running and the Docker context of the host exists. |
| `docker_failed` | A Docker or Compose command failed (e.g. `compose up`). | Read the Docker output on stderr; the message names the command. |
| `sync_unavailable` | The stack needs its code synced to another host, but `mutagen` is not installed on this host. | Install Mutagen, or pass `--no-sync` if the files are already there. |
| `sync_failed` | A Mutagen command failed or the first sync did not finish (e.g. the host dropped). | Read the message (Mutagen's last line) and check `sf sync ls`. |
| `not_origin` | `sf move` ran on a host other than the one the stack was started from. | Run `sf move` on the host named in the message. |
| `volume_exists` | `sf move` would overwrite volumes that already exist on the target (often the originals of an earlier move). | Pass `--overwrite-volumes` to replace them with the current data, or remove them. |
| `move_failed` | Copying a volume or starting the stack on the target failed; the stack was started again on its original host. | Read the cause in the message; nothing was lost on the original host. |
| `internal` | Anything else. | Report it with the message. |
