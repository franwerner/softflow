# Project tasks. `just` without arguments runs all checks.

default: check

# All checks (run by the pre-commit hook).
check: fmt-check clippy test deny typos docs core-deps

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

test:
    cargo test --workspace --quiet

# Integration tests that start real containers (need a running Docker engine).
test-docker:
    cargo test --quiet -p softflow --test cli -- --ignored

# Licenses, vulnerabilities and banned or duplicated dependencies.
deny:
    cargo deny --log-level error check

typos:
    typos

# Every file in docs/adr and docs/flows must be listed in its index.md.
docs:
    scripts/check-doc-indexes.sh

# softflow-core may only depend on serde and thiserror, and does no I/O (ADR 0010).
core-deps:
    scripts/check-core-deps.sh

# Run sf: just run hosts --json
run *args:
    cargo run --quiet -p softflow -- {{args}}

# Install sf into ~/.cargo/bin
install:
    cargo install --path crates/softflow --locked
