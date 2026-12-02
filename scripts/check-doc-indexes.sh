#!/usr/bin/env bash
# Checks that the documentation is indexed (CLAUDE.md rule):
#   - every .md in docs/adr and docs/flows appears in the index.md of its folder;
#   - no index.md (including docs/index.md) links to a file that does not exist.
set -euo pipefail
cd "$(dirname "$0")/.."

errors=0
fail() { echo "docs: $*" >&2; errors=$((errors + 1)); }

check_links() {
    local index=$1 base
    base=$(dirname "$index")
    while read -r link; do
        [[ -e "$base/$link" ]] || fail "$index links to '$link', which does not exist"
    done < <(grep -oE '\]\([^)#[:space:]]+\)' "$index" | sed -E 's/^\]\((.*)\)$/\1/' | grep -vE '^https?://')
}

for dir in docs/adr docs/flows; do
    index="$dir/index.md"
    if [[ ! -f $index ]]; then
        fail "missing $index"
        continue
    fi
    for file in "$dir"/*.md; do
        name=$(basename "$file")
        [[ $name == index.md ]] && continue
        grep -q "($name)" "$index" || fail "$index does not list $name"
    done
    check_links "$index"
done

check_links docs/index.md

if ((errors > 0)); then
    echo "docs: $errors problem(s). Update the index.md files." >&2
    exit 1
fi
echo "docs: indexes OK"
