# Tareas del proyecto. `just` sin argumentos corre todas las verificaciones.

default: check

# Todas las verificaciones (las corre el hook de pre-commit).
check: fmt-check clippy test deny typos docs core-deps

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets -- -D warnings

test:
    cargo test --workspace --quiet

# Licencias, vulnerabilidades y dependencias prohibidas o duplicadas.
deny:
    cargo deny --log-level error check

typos:
    typos

# Cada archivo de docs/adr y docs/flows tiene que estar en su index.md.
docs:
    scripts/check-doc-indexes.sh

# softflow-core solo puede depender de serde y thiserror, y no hace I/O (ADR 0010).
core-deps:
    scripts/check-core-deps.sh

# Ejecutar sf: just run hosts --json
run *args:
    cargo run --quiet -p softflow -- {{args}}

# Instalar sf en ~/.cargo/bin
install:
    cargo install --path crates/softflow --locked
