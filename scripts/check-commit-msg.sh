#!/usr/bin/env bash
# Checks that the commit message follows Conventional Commits (see CLAUDE.md).
set -euo pipefail

first_line=$(head -n 1 "$1")
pattern='^(feat|fix|docs|chore|refactor|test|perf|build|ci|style|revert)(\([a-z0-9-]+\))?!?: .+'

if [[ $first_line =~ $pattern || $first_line =~ ^(Merge|Revert|fixup!|squash!) ]]; then
    exit 0
fi

cat >&2 <<EOF
commit-msg: the message does not follow Conventional Commits:
  "$first_line"
Format: type(optional scope): description
Types: feat, fix, docs, chore, refactor, test, perf, build, ci, style, revert
Example: feat(cli): add sf hosts command
EOF
exit 1
