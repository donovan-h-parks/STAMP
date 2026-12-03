#!/usr/bin/env bash
# Write THIRD-PARTY-LICENSES.txt: the licences of the Rust libraries compiled
# into stamp and stamp-cli on every release platform, and of the fonts that
# egui bundles. scripts/package.sh puts it in every package.
#
#   scripts/third_party_licenses.sh           rewrite THIRD-PARTY-LICENSES.txt
#   scripts/third_party_licenses.sh --check   fail if it is out of date
#
# Needs cargo-about (pure Rust; the version the release workflow checks with):
#   cargo install cargo-about --locked --features cli --version 0.9.3
# Run it after any change to Cargo.lock, and commit the result.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
out="THIRD-PARTY-LICENSES.txt"

command -v cargo-about >/dev/null 2>&1 || {
  echo "cargo-about is not installed: cargo install cargo-about --locked --features cli" >&2
  exit 1
}

# Download the sources of every platform's dependencies, then read the
# licence files from them without the network, so that the result depends
# only on Cargo.lock.
cargo fetch --locked --quiet
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
cargo about generate --frozen --fail \
  -c scripts/licenses/about.toml scripts/licenses/about.hbs -o "$tmp"

# egui's fonts (eframe's default_fonts feature) are in the epaint_default_fonts
# crate. cargo-about lists the crate under its licence expression, but these
# files carry the copyright notices of the fonts themselves.
fonts="$(cargo metadata --format-version 1 --frozen |
  grep -o '"manifest_path":"[^"]*epaint_default_fonts-[^"]*"' | head -n 1 |
  sed 's/^"manifest_path":"//; s/Cargo\.toml"$/fonts/')"
[ -d "$fonts" ] || { echo "cannot find the sources of epaint_default_fonts" >&2; exit 1; }
version="$(basename "$(dirname "$fonts")")"
section() {
  printf '\n================================================================================\n%s\n' "$1"
  printf -- '--------------------------------------------------------------------------------\n\n'
  cat "$fonts/$2"
}
{
  printf '\n################################################################################\n'
  printf 'FONTS BUNDLED BY EGUI (%s)\n' "$version"
  printf '################################################################################\n'
  section "Hack Regular (monospaced text)" Hack-Regular.txt
  section "Ubuntu Light (proportional text): Ubuntu Font Licence 1.0" UFL.txt
  section "egui-icons (five logos, a subset of emoji-icon-font)" egui-icons.txt
  section "emoji-icon-font: MIT License" emoji-icon-font-mit-license.txt
  # Only with epaint_default_fonts' monochrome_emoji_fonts feature.
  if cargo tree --frozen --target all -e features -i epaint_default_fonts |
    grep 'feature "monochrome_emoji_fonts"' >/dev/null; then
    section "Noto Emoji: SIL Open Font License 1.1" OFL.txt
  fi
} >>"$tmp"

# Some crates ship licence files with Windows line endings; git stores the
# file with Unix ones (.gitattributes text=auto), so write it that way too.
tr -d '\r' <"$tmp" >"$tmp.lf" && mv "$tmp.lf" "$tmp"

if [ "${1:-}" = --check ]; then
  if ! cmp -s "$tmp" "$out"; then
    echo "$out is out of date: run scripts/third_party_licenses.sh and commit it" >&2
    diff "$out" "$tmp" | head -n 40 >&2 || true
    exit 1
  fi
  echo "$out is up to date"
else
  mv "$tmp" "$out"
  trap - EXIT
  echo "wrote $out"
fi
