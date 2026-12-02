# 0009 — Agentless metrics over SSH

**Status:** Accepted (2026-12-02)

## Context

Choosing a host requires CPU, RAM, and disk metrics from each machine. An HTTP agent on
each host adds an open port, authentication, and another process to maintain.

## Decision

- `sf probe --json` prints the metrics of the local host and exits.
- For a remote host, `sf` runs `ssh <host> ~/.cargo/bin/sf probe --json` and parses the
  output. The full path is needed because non-interactive SSH sessions don't load the
  user's `PATH`; it is configurable per host with `sf_path`.
- Queries to several hosts run in parallel with a short timeout (3 s). A host that does not
  respond is marked as unavailable.

## Consequences

- Nothing listens on the network; security is that of SSH.
- `sf` must be installed on each host (the same binary).
- Latency per query is about 100–300 ms; acceptable because it is only queried in `sf up`
  and `sf hosts`.
