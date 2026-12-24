#!/usr/bin/env bash
# Extracts the SSRF classifier of feedparser_rs with Charon and Aeneas, normalizes the output, and
# compares it with Generated/. Run scripts/fetch-tools.sh first.
# Usage: extract.sh [--update]
#   --update    overwrite Generated/ instead of comparing
# Exit codes: 0 no drift, 1 drift or failed precondition, 2 usage error.
set -euo pipefail

pkg=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$pkg/../.." && pwd)
tools=$pkg/.lake/aeneas

die() {
  echo "::error::extract: $*" >&2
  exit 1
}

update=false
while (($#)); do
  case $1 in
    --update) update=true; shift ;;
    *) echo "extract: unknown argument: $1" >&2; exit 2 ;;
  esac
done

[[ -x $tools/charon && -x $tools/aeneas ]] || die "run scripts/fetch-tools.sh first"
cmp -s "$pkg/lean-toolchain" "$pkg/../lean-toolchain" ||
  die "lean-toolchain differs from formal/lean-toolchain"

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

# Caller flags, wrappers and warning levels must not change what Charon sees.
(
  cd "$root"
  unset RUSTC_WRAPPER CARGO_ENCODED_RUSTFLAGS
  RUSTFLAGS='' CARGO_BUILD_WARNINGS=allow CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$pkg/.lake/target}" \
    "$tools/charon" cargo --preset=aeneas \
    --start-from feedparser_rs::util::ssrf::classify_v4 \
    --start-from feedparser_rs::util::ssrf::classify_v6 \
    --dest-file "$work/feedparser_rs.llbc" -- -p feedparser-rs --no-default-features --locked
)
[[ -s $work/feedparser_rs.llbc ]] || die "charon wrote no LLBC"

"$tools/aeneas" -backend lean -split-files -abort-on-error -no-progress-bar \
  -dest "$work/out" -subdir Generated "$work/feedparser_rs.llbc"

mkdir "$work/generated"
for file in Types.lean Funs.lean; do
  # Source line numbers would report drift on unrelated edits of the same file.
  sed -E -e "s#Source: '[^']*', lines [0-9:-]+#Source: <normalized>#" \
    "$work/out/Generated/$file" >"$work/generated/$file"
done

if $update; then
  mkdir -p "$pkg/Generated"
  cp "$work/generated/Types.lean" "$work/generated/Funs.lean" "$pkg/Generated/"
  echo "extract: Generated/ updated"
  exit 0
fi

if diff -ru "$pkg/Generated" "$work/generated"; then
  echo "extract: Generated/ matches the code"
  exit 0
fi
die "the code and formal/Extracted/Generated differ; run extract.sh --update and review the diff"
