#!/usr/bin/env bash
# Checks that the refinement theorems have the types of Spec/, and that every L3 declaration depends
# only on the kernel's own axioms; sorryAx is rejected with every other one.
# `build` runs lake build, which runs project code, and exports the proofs; nothing it produces is
# trusted. `verify` builds Spec and Generated from a tree without proofs, and Verify.lean of the
# gate checks the export against them in the kernel. Its verdict counts only in a job that never ran
# `build`; without a subcommand both run here, which checks honest proofs but contains nothing.
# Before anything is sealed, `verify` checks the approval of the L2 and L3 statements itself.
# Run scripts/fetch-tools.sh and `lake exe cache get` first. Adapted from check-axioms.sh of
# bug-ops/pjs.
# Trust assumption: `verify` replays the exported proofs, not their imports. Those are loaded as
# compiled .olean files, among them Mathlib from the public cache of `lake exe cache get`, so a
# corrupted or poisoned cache could make the L3 verdict wrong. The L2 proofs do not use Mathlib.
# Usage: check-axioms.sh [build --export-out FILE | verify --export FILE [--base REF]]
# Exit codes: 0 passed, 1 failed, 2 usage.
set -euo pipefail

pkg=$(cd "$(dirname "$0")/.." && pwd -P)
formal=$(dirname "$pkg")
theorems=(classifyV4Refines classifyV6Refines)

die() {
  echo "::error::check-axioms: $*" >&2
  exit 1
}

usage() {
  echo "usage: check-axioms.sh [build --export-out FILE | verify --export FILE [--base REF]]" >&2
  exit 2
}

mode=all
export_file=
base=origin/main
case ${1:-}:${2:-}:$# in
  ::0) ;;
  build:--export-out:3 | verify:--export:3)
    mode=$1
    export_file=$3
    ;;
  verify:--export:5)
    [[ $4 == --base ]] || usage
    mode=$1
    export_file=$3
    base=$5
    ;;
  *) usage ;;
esac
[[ -z $export_file || $export_file == /* ]] || export_file=$PWD/$export_file

gate=$(bash "$formal/fetch-gate.sh")
# shellcheck source=/dev/null
source "$gate/seal.sh"

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
work=$(cd "$work" && pwd -P)

build_export() {
  local modules names
  (cd "$pkg" && lake build --wfail) || return 1
  modules=$(modules_in "$pkg" Generated Spec Proofs)
  names=$(printf 'Ssrf.Extracted.Proofs.%s ' "${theorems[@]}")
  # shellcheck disable=SC2086
  (cd "$pkg" && lake env lean --run "$gate/Export.lean" Proofs $modules -- $names) >"$1"
}

if [[ $mode == build ]]; then
  build_export "$export_file" || die "the build or the export failed"
  exit 0
fi
if [[ $mode == all ]]; then
  export_file=$work/proofs.ndjson
  build_export "$export_file" >"$work/build.log" 2>&1 || die "$(cat "$work/build.log")"
else
  python3 "$gate/trace-check.py" --formal-dir "$formal" check --require-approval >"$work/check.log" 2>&1 ||
    die "the L2 trace or its approval: $(cat "$work/check.log")"
  bash "$pkg/scripts/check-approval.sh" --base "$base" >"$work/approval.log" 2>&1 ||
    die "the L3 approval: $(cat "$work/approval.log")"
fi

sealed=$work/sealed/formal
# Only the approved statements, and Generated, which they import, are copied and built.
parent_modules=$(python3 "$gate/trace-check.py" --formal-dir "$formal" gate-file |
  awk '$1 == "import" { print $2 }')
parent_files=()
for module in $parent_modules; do parent_files+=("$(module_file "$module")"); done
seal "$formal" "$sealed" "${parent_files[@]}"
modules=$(modules_in "$pkg" Spec)
seal "$pkg" "$sealed/Extracted" Generated Spec
mkdir "$sealed/Extracted/.lake"
ln -s "$pkg/.lake/aeneas" "$pkg/.lake/packages" "$sealed/Extracted/.lake/"
# shellcheck disable=SC2046,SC2086
(cd "$sealed/Extracted" && lake build $(printf '+%s ' $parent_modules $modules)) >"$work/sealed.log" 2>&1 ||
  die "$(cat "$work/sealed.log")
$(sealed_hint)"
lean_bin=$(cd "$sealed/Extracted" && lean --print-prefix)/bin/lean

{
  echo 'specs Spec'
  for theorem in "${theorems[@]}"; do
    echo "statement Ssrf.Extracted.$theorem Ssrf.Extracted.Proofs.$theorem"
  done
  printf 'scan %s\n' Generated Spec
  # shellcheck disable=SC2086
  printf 'import %s\n' $parent_modules $modules
  echo "own $sealed/Extracted/.lake/build/lib/lean"
  echo "own $sealed/.lake/build/lib/lean"
  echo "path $(cd "$sealed/Extracted" && lake env printenv LEAN_PATH)"
  echo "export $export_file"
} >"$work/request"
env -u LEAN_PATH "$lean_bin" --run "$gate/Verify.lean" "$work/request" >"$work/verify.log" 2>&1 ||
  die "$(cat "$work/verify.log")"
echo "check-axioms: passed"
