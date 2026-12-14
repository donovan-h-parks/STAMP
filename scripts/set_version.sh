#!/usr/bin/env bash
# Sets STAMP's version, kept once in [workspace.package] of the root
# Cargo.toml, and the versions of STAMP's crates in Cargo.lock and the
# version in CITATION.cff to match.
#
#   scripts/set_version.sh patch|minor|major   3.0.0 -> 3.0.1 | 3.1.0 | 4.0.0
#   scripts/set_version.sh 3.1.0-beta.1        an explicit version
#   scripts/set_version.sh --dry-run minor     prints the new version, changes nothing
#   scripts/set_version.sh current             prints the current version
#
# Prints the new version. Used by .github/workflows/release.yml; see
# docs/RELEASING.md.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
manifest="$root/Cargo.toml"
citation="$root/CITATION.cff"

dry_run=false
if [ "${1:-}" = "--dry-run" ]; then
    dry_run=true
    shift
fi
[ $# -eq 1 ] || { echo "usage: $0 [--dry-run] current|patch|minor|major|X.Y.Z" >&2; exit 2; }

# The first `version = "..."` line of the root Cargo.toml is the one in
# [workspace.package] (scripts/package.sh reads it the same way).
current="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$manifest" | head -n 1)"
[ -n "$current" ] || { echo "could not read the version from Cargo.toml" >&2; exit 1; }

semver='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z.-]+)?$'

case "$1" in
    current)
        new="$current"
        ;;
    patch | minor | major)
        if ! [[ "$current" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]; then
            echo "the current version $current is not of the form X.Y.Z; give the new version itself" >&2
            exit 1
        fi
        major="${BASH_REMATCH[1]}" minor="${BASH_REMATCH[2]}" patch="${BASH_REMATCH[3]}"
        case "$1" in
            patch) new="$major.$minor.$((patch + 1))" ;;
            minor) new="$major.$((minor + 1)).0" ;;
            major) new="$((major + 1)).0.0" ;;
        esac
        ;;
    *)
        [[ "$1" =~ $semver ]] || { echo "not a version (X.Y.Z or X.Y.Z-pre): $1" >&2; exit 1; }
        new="$1"
        ;;
esac

if ! $dry_run && [ "$new" != "$current" ]; then
    # Only the first version line: the one in [workspace.package]. (awk
    # rather than sed -i, whose options differ between GNU and macOS.)
    awk -v old="version = \"$current\"" -v new="version = \"$new\"" \
        '!done && $0 == old { print new; done = 1; next } { print }' \
        "$manifest" > "$manifest.tmp"
    mv "$manifest.tmp" "$manifest"
    # Cargo rewrites the versions of the workspace's own crates in
    # Cargo.lock; every other dependency stays as locked.
    (cd "$root" && cargo update --workspace --quiet)
fi

# CITATION.cff's top-level `version:` line (the software's; the paper it
# names has none) follows, whether or not Cargo.toml changed, so that a
# file out of step is put right by any run that is not a dry run.
if ! $dry_run; then
    grep -q '^version: ' "$citation" || { echo "no version line in CITATION.cff" >&2; exit 1; }
    awk -v new="version: $new" \
        '/^version: / { print new; next } { print }' \
        "$citation" > "$citation.tmp"
    mv "$citation.tmp" "$citation"
fi

echo "$new"
