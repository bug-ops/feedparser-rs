#!/usr/bin/env bash
# Builds the L3 package and checks that both refinement theorems have their approved types and
# depend only on the kernel's own axioms (sorryAx is rejected with every other one).
# Run scripts/fetch-tools.sh and `lake exe cache get` first.
# Usage: check-axioms.sh
set -euo pipefail

pkg=$(cd "$(dirname "$0")/.." && pwd)

die() {
  echo "::error::check-axioms: $*" >&2
  exit 1
}

cd "$pkg"
lake build --wfail
report=$(lake lean scripts/Axioms.lean) || die "$report"
[[ $(grep -c "depends on axioms" <<<"$report") == 2 ]] || die "expected two axiom reports: $report"
# Lean wraps long lists, so the report is flattened before the allowed names are removed.
extra=$(tr '\n' ' ' <<<"$report" | grep -o '\[[^]]*\]' | tr -d '[] ' | tr ',' '\n' |
  grep -vxE 'propext|Classical\.choice|Quot\.sound' || true)
[[ -z $extra ]] || die "axioms beyond the kernel's own: $extra"
echo "check-axioms: passed"
