#!/usr/bin/env bash
# Downloads the Aeneas release pinned in tools.toml, checks its digest before unpacking it into
# .lake/aeneas, and installs the Rust nightly that its Charon needs.
# An archive already in .lake/dl is reused; it is digest-checked like a download.
set -euo pipefail

pkg=$(cd "$(dirname "$0")/.." && pwd)

die() {
  echo "::error::fetch-tools: $*" >&2
  exit 1
}

pin() {
  local value
  value=$(sed -n "s/^$1 = \"\(.*\)\"$/\1/p" "$pkg/tools.toml")
  [[ -n $value ]] || die "tools.toml has no $1"
  echo "$value"
}

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) platform=linux-x86_64 ;;
  Darwin-arm64) platform=macos-aarch64 ;;
  *) die "no pinned Aeneas archive for $(uname -s)-$(uname -m)" ;;
esac

tag=$(pin aeneas_tag)
sha256=$(pin "sha256_${platform//-/_}")
toolchain=$(pin rust_toolchain)
asset=aeneas-$platform.tar.gz
archive=$pkg/.lake/dl/$tag/$asset

mkdir -p "$(dirname "$archive")"
if [[ ! -f $archive ]]; then
  curl --proto '=https' --tlsv1.2 -sSfL -o "$archive.part" \
    "https://github.com/AeneasVerif/aeneas/releases/download/$tag/$asset" ||
    die "cannot download $asset of $tag"
  mv "$archive.part" "$archive"
fi

if command -v sha256sum >/dev/null; then
  check=(sha256sum -c -)
else
  check=(shasum -a 256 -c -)
fi
echo "$sha256  $archive" | "${check[@]}" || die "digest mismatch for $archive"

rm -rf "$pkg/.lake/aeneas"
mkdir -p "$pkg/.lake/aeneas"
tar -xzf "$archive" -C "$pkg/.lake/aeneas"

grep -qF "channel = \"$toolchain\"" "$pkg/.lake/aeneas/rust-toolchain" ||
  die "rust_toolchain $toolchain of tools.toml is not the one Charon was built with"
rustup toolchain install "$toolchain" --profile minimal \
  --component rustc-dev,llvm-tools,rust-src,miri --no-self-update
