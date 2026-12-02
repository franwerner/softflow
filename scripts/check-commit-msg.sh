#!/usr/bin/env bash
# Verifica que el mensaje de commit siga Conventional Commits (ver CLAUDE.md).
set -euo pipefail

first_line=$(head -n 1 "$1")
pattern='^(feat|fix|docs|chore|refactor|test|perf|build|ci|style|revert)(\([a-z0-9-]+\))?!?: .+'

if [[ $first_line =~ $pattern || $first_line =~ ^(Merge|Revert|fixup!|squash!) ]]; then
    exit 0
fi

cat >&2 <<EOF
commit-msg: el mensaje no sigue Conventional Commits:
  "$first_line"
Formato: tipo(alcance opcional): descripción
Tipos: feat, fix, docs, chore, refactor, test, perf, build, ci, style, revert
Ejemplo: feat(cli): add sf hosts command
EOF
exit 1
