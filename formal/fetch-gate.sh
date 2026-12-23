#!/usr/bin/env bash
# Prints the directory of the proof gate scripts of bug-ops/pjs at the pinned commit, fetching it
# into formal/.lake first if needed. Nothing of the gate is vendored here.
# Usage: fetch-gate.sh
set -euo pipefail

commit=102648dc6ab7c00ceabbb37f12297122bbc9b0b7
dir=$(cd "$(dirname "$0")" && pwd)/.lake/pjs-gate

# A tree at another commit or with local changes is fetched again.
if [[ $(git -C "$dir" rev-parse HEAD 2>/dev/null || true) != "$commit" ]] ||
  [[ -n $(git -C "$dir" status --porcelain 2>/dev/null) ]]; then
  rm -rf "$dir"
  git init --quiet "$dir"
  git -C "$dir" fetch --quiet --depth 1 https://github.com/bug-ops/pjs "$commit"
  git -C "$dir" checkout --quiet FETCH_HEAD
fi
echo "$dir/formal/scripts"
