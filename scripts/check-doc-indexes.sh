#!/usr/bin/env bash
# Verifica que la documentación esté indexada (regla de CLAUDE.md):
#   - cada .md de docs/adr y docs/flows aparece en el index.md de su carpeta;
#   - ningún index.md (incluido docs/index.md) enlaza a un archivo que no existe.
set -euo pipefail
cd "$(dirname "$0")/.."

errors=0
fail() { echo "docs: $*" >&2; errors=$((errors + 1)); }

check_links() {
    local index=$1 base
    base=$(dirname "$index")
    while read -r link; do
        [[ -e "$base/$link" ]] || fail "$index enlaza a '$link', que no existe"
    done < <(grep -oE '\]\([^)#[:space:]]+\)' "$index" | sed -E 's/^\]\((.*)\)$/\1/' | grep -vE '^https?://')
}

for dir in docs/adr docs/flows; do
    index="$dir/index.md"
    if [[ ! -f $index ]]; then
        fail "falta $index"
        continue
    fi
    for file in "$dir"/*.md; do
        name=$(basename "$file")
        [[ $name == index.md ]] && continue
        grep -q "($name)" "$index" || fail "$index no lista $name"
    done
    check_links "$index"
done

check_links docs/index.md

if ((errors > 0)); then
    echo "docs: $errors problema(s). Actualizá los index.md." >&2
    exit 1
fi
echo "docs: índices OK"
