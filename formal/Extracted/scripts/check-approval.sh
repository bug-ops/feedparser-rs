#!/usr/bin/env bash
# Checks that the L3 statements (Spec/) are the ones a human approved. Needs no Lean.
# Usage: check-approval.sh [--base REF] | --digest
#   --base    approvals/ must only have grown since the merge base of REF and HEAD
#             (default origin/main)
#   --digest  print the digest of the statements and exit
# This script never writes an approval.
set -euo pipefail

pkg=$(cd "$(dirname "$0")/.." && pwd)

die() {
  echo "::error::check-approval: $*" >&2
  exit 1
}

if command -v sha256sum >/dev/null; then
  sha=(sha256sum)
else
  sha=(shasum -a 256)
fi

digest() {
  (cd "$pkg" && find Spec -type f -name '*.lean' | LC_ALL=C sort | while IFS= read -r path; do
    printf '%s\0' "$path"
    cat "$path"
  done) | "${sha[@]}" | cut -d' ' -f1
}

base=origin/main
while (($#)); do
  case $1 in
    --digest) digest; exit 0 ;;
    --base) base=${2:?}; shift 2 ;;
    *) echo "check-approval: unknown argument: $1" >&2; exit 2 ;;
  esac
done

merge_base=$(git -C "$pkg" merge-base "$base" HEAD) || die "no merge base with $base (shallow clone?)"
changed=$(git -C "$pkg" diff --no-renames --name-only --diff-filter=a "$merge_base" -- approvals)
[[ -z $changed ]] || die "approval records are immutable, but these changed: $changed"

statements=$(digest)
for record in "$pkg"/approvals/*.yaml; do
  [[ -f $record ]] || continue
  if grep -qx "l3_statements_sha256: \"$statements\"" "$record" &&
    grep -qx 'event: l3_statements_approved' "$record"; then
    echo "check-approval: $statements approved by $record"
    exit 0
  fi
done
die "the L3 statements $statements are not approved"
