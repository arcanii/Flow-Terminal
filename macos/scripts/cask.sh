#!/usr/bin/env bash
#
# Write Flow's Homebrew cask for a published macOS release
# (docs/design/homebrew-tap.md): Casks/flow-terminal.rb, from the template
# in macos/packaging/homebrew/ and the release's checksum of its DMG, and
# the tap's README.
#
#   macos/scripts/cask.sh <version> [--out <dir>]
#
# <version> is the release's as its tag has it (0.1.49, or 0.1.49.1 for a
# patch). The checksum is the one the release publishes
# (SHA256SUMS-macos.txt), checked against target/dist's DMG of that
# version where there is one, so the cask names the very file people
# download. <dir> is a checkout of the tap's repository (git clone
# https://github.com/arcanii/homebrew-flow.git), by default
# target/homebrew/homebrew-flow. Where brew is, the cask is checked with
# `brew style`. Nothing is pushed: that's publishing, done by hand in <dir>.

set -euo pipefail

usage() {
  echo "usage: $(basename "$0") <version> [--out <dir>]" >&2
  exit 1
}
die() { echo "error: $*" >&2; exit 1; }

# This script is in macos/scripts; the repo root is two levels up.
repo="$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)"
version=""; out="$repo/target/homebrew/homebrew-flow"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --out) out="${2:-}"; [[ -n "$out" ]] || usage; shift 2 ;;
    -*) usage ;;
    *) [[ -z "$version" ]] || usage; version="$1"; shift ;;
  esac
done
# Numbers and dots alone: the version goes into a file name and a URL.
[[ "$version" =~ ^[0-9]+(\.[0-9]+){2,3}$ ]] || usage

file="Flow-$version-macos.dmg"
sums="https://github.com/arcanii/Flow-releases/releases/download/v$version-macos/SHA256SUMS-macos.txt"
published="$(curl -fsSL "$sums")" || die "couldn't read $sums: is v$version-macos published?"
sha="$(printf '%s\n' "$published" | awk -v f="$file" '$2 == f || $2 == "*" f {print $1}')"
[[ "$sha" =~ ^[0-9a-f]{64}$ ]] || die "$sums holds no checksum for $file"
if [[ -f "$repo/target/dist/$file" ]]; then
  built="$(shasum -a 256 "$repo/target/dist/$file" | cut -d' ' -f1)"
  [[ "$built" == "$sha" ]] || die "target/dist/$file isn't the published one ($built, not $sha)"
fi

mkdir -p "$out/Casks"
sed -e "s/@VERSION@/$version/g" -e "s/@SHA256@/$sha/g" "$repo/macos/packaging/homebrew/flow-terminal.rb" > "$out/Casks/flow-terminal.rb"
! grep -q '@[A-Z_0-9]*@' "$out/Casks/flow-terminal.rb" || die "the template's fields went unfilled"
cp "$repo/macos/packaging/homebrew/README.md" "$out/README.md"

# Homebrew's own style check, which its audit runs too, where brew is.
if command -v brew >/dev/null; then
  # By its path: brew loads no cask from one, but styles any Ruby file.
  # Its first run installs Homebrew's own style gems.
  HOMEBREW_NO_AUTO_UPDATE=1 brew style "$out/Casks/flow-terminal.rb" || die "brew style found something in the cask"
  echo "brew style finds nothing in the cask"
fi

echo "Wrote $out: Casks/flow-terminal.rb for Flow $version, and README.md"
echo "  $file, SHA-256 $sha (the release's)"
echo "Next, when asked to publish, in a checkout of https://github.com/arcanii/homebrew-flow:"
echo "  git add Casks/flow-terminal.rb README.md && git commit -m 'Update Flow to $version' && git push"
