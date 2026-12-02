#!/usr/bin/env bash
# Hace cumplir el ADR 0010 sobre crates/softflow-core:
#   - solo puede depender de las crates de ALLOWED (dependencias normales);
#   - su código no puede hacer I/O ni usar tokio.
# Para permitir una dependencia nueva: agregala acá y escribí un ADR.
set -euo pipefail
cd "$(dirname "$0")/.."

ALLOWED=(serde thiserror)
CORE=crates/softflow-core
errors=0

deps=$(cargo tree -p softflow-core -e normal --depth 1 --prefix none --quiet | tail -n +2 | awk '{print $1}' | sort -u)
for dep in $deps; do
    allowed=false
    for ok in "${ALLOWED[@]}"; do [[ $dep == "$ok" ]] && allowed=true; done
    if ! $allowed; then
        echo "core-deps: softflow-core depende de '$dep', que no está permitida (ADR 0010)" >&2
        errors=$((errors + 1))
    fi
done

if grep -rnE '\b(std::(fs|process|net|env)|tokio)\b' "$CORE/src"; then
    echo "core-deps: softflow-core no puede hacer I/O ni usar tokio (ADR 0010)" >&2
    errors=$((errors + 1))
fi

((errors == 0)) || exit 1
echo "core-deps: OK"
