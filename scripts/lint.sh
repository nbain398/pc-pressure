#!/usr/bin/env bash
# Runs clippy with warnings as errors. On GitHub Actions, each problem is also reported as
# an annotation, so it shows up next to the code without digging through logs.
set -uo pipefail
cd "$(dirname "$0")/.."

log=$(mktemp)
if CARGO_TERM_COLOR=never cargo clippy "$@" --message-format=short -- -D warnings 2> "$log"; then
  exit 0
fi
cat "$log" >&2
if [[ -n "${GITHUB_ACTIONS:-}" ]]; then
  # Lines look like: src/file.rs:12:5: error: message
  sed -n 's/^\([^ :]*\.rs\):\([0-9]*\):[0-9]*: \(.*\)$/::error file=\1,line=\2::\3/p' "$log"
  grep -E '^error' "$log" | grep -v '\.rs:' | sed 's/^/::error::/'
fi
exit 1
