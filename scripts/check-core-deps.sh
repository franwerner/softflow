#!/usr/bin/env bash
# Enforces ADR 0010 on crates/softflow-core:
#   - it may only depend on the crates in ALLOWED (normal dependencies);
#   - its code cannot do I/O or use tokio.
# To allow a new dependency: add it here and write an ADR.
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
        echo "core-deps: softflow-core depends on '$dep', which is not allowed (ADR 0010)" >&2
        errors=$((errors + 1))
    fi
done

if grep -rnE '\b(std::(fs|process|net|env)|tokio)\b' "$CORE/src"; then
    echo "core-deps: softflow-core cannot do I/O or use tokio (ADR 0010)" >&2
    errors=$((errors + 1))
fi

((errors == 0)) || exit 1
echo "core-deps: OK"
