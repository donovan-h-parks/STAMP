#!/usr/bin/env bash
# Package the release builds of STAMP for one platform.
#
#   scripts/package.sh linux   <target-dir> <label>   -> dist/stamp-<version>-<label>.tar.gz
#   scripts/package.sh macos   <target-dir> <label>   -> dist/stamp-<version>-<label>.zip  (STAMP.app + stamp-cli)
#   scripts/package.sh windows <target-dir> <label>   -> dist/stamp-<version>-<label>.zip
#
# <target-dir> is the directory holding the built binaries, for example
# target/release or target/aarch64-apple-darwin/release. Build first with
#   cargo build --release -p stamp-gui -p stamp-cli
#
# Packages hold two small example datasets; with STAMP_EXAMPLES=all they
# hold every dataset in examples/.
set -euo pipefail

platform="${1:?platform: linux, macos or windows}"
bin_dir="${2:?directory containing the release binaries}"
label="${3:?label for the archive name, for example linux-x86_64}"

case "$platform" in
  linux | macos | windows) ;;
  *)
    echo "unknown platform '$platform'" >&2
    exit 1
    ;;
esac

root="$(cd "$(dirname "$0")/.." && pwd)"
bin_dir="$(cd "$bin_dir" && pwd)"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)"
[ -n "$version" ] || { echo "could not read the version from Cargo.toml" >&2; exit 1; }

name="stamp-$version-$label"
out="$root/dist"
stage="$out/$name"
rm -rf "$stage"
mkdir -p "$stage"

# Documentation and a small set of example data go in every package.
cp "$root/README.md" "$root/LICENSE.txt" "$stage/"
cp "$root/docs/CHANGES_FROM_PYTHON.md" "$stage/"
# The licences of the libraries compiled into the programs, and of egui's
# fonts (scripts/third_party_licenses.sh writes it).
cp "$root/THIRD-PARTY-LICENSES.txt" "$stage/"
# The fonts of plots and of the menu icons are compiled into the programs;
# their licenses go with them.
mkdir -p "$stage/fonts"
cp "$root/crates/stamp-plot/fonts/LICENSE-Liberation.txt" \
   "$root/crates/stamp-plot/fonts/LICENSE-DejaVu.txt" \
   "$root/crates/stamp-plot/fonts/LICENSE-DroidSansFallback.txt" \
   "$root/crates/stamp-gui/assets/Phosphor-LICENSE.txt" "$stage/fonts/"
mkdir -p "$stage/examples"
if [ "${STAMP_EXAMPLES:-}" = all ]; then
  # Every example dataset (about 50 MB), for a package that shows them all,
  # except the files STAMP cannot open. They stay in the repository, where
  # the tests check that they are rejected (tests/golden/manifest.json,
  # crates/stamp-core/tests/import_examples.rs), but in a package they would
  # only give an error.
  cp -r "$root/examples/." "$stage/examples/"
  rejected=(
    # Not a strict hierarchy (load_errors in tests/golden/manifest.json).
    EBPR/MartinEBPR.spf
    EBPR/MartinEBPR_A_phosphatis.spf
    FinegoldAutism # Autism.spf, with only its metadata left
    # Their KEGG_Pathways hierarchy, the one STAMP offers for them, is
    # rejected; they are test data for the BIOM reader.
    BIOM-test/kegg_predictions_L3.biom
    BIOM-test/predicted_metagenomes.L3.biom
    BIOM-test/predicted_metagenomes.biom
    # Inputs to v2's CoMet, RITA and MG-RAST converters, which STAMP v3 does
    # not have (docs/CHANGES_FROM_PYTHON.md); the profiles made from them stay.
    NineBiomes-GO-Profiles-CoMet # only CoMet files
    NineBiomes-Pfam-Profiles-CoMet/profilePfam_*.fa.txt
    CowRumen-MG-RAST/CowRumen-MG-RAST.tsv
    EnterotypesRITA/Enterotype.Arumugam.genus.tsv
    EnterotypesRITA/Enterotype.RITA.genus.tsv
  )
  for path in "${rejected[@]}"; do
    # A listed file that has moved is an error, not something to skip.
    matches=("$stage"/examples/$path)
    [ -e "${matches[0]}" ] || { echo "examples/$path not found" >&2; exit 1; }
    rm -rf "${matches[@]}"
  done
else
  cp -r "$root/examples/EnterotypesArumugam" "$root/examples/IronMineEdwards" "$stage/examples/"
fi
assets="$root/crates/stamp-gui/assets"
# zip and 7-Zip add to an archive that already exists, which would keep
# files from an earlier package, so start afresh.
rm -f "$out/$name.zip" "$out/$name.tar.gz"

case "$platform" in
  linux)
    cp "$bin_dir/stamp" "$bin_dir/stamp-cli" "$stage/"
    cp "$assets/stamp.desktop" "$stage/"
    cp "$assets/icon.png" "$stage/stamp.png"
    (cd "$out" && tar -czf "$name.tar.gz" "$name")
    archive="$out/$name.tar.gz"
    ;;
  macos)
    app="$stage/STAMP.app/Contents"
    mkdir -p "$app/MacOS" "$app/Resources"
    cp "$bin_dir/stamp" "$app/MacOS/"
    cp "$assets/STAMP.icns" "$app/Resources/"
    sed "s/@VERSION@/$version/g" "$assets/Info.plist" > "$app/Info.plist"
    cp "$bin_dir/stamp-cli" "$stage/"
    (cd "$out" && zip -qry "$name.zip" "$name")
    archive="$out/$name.zip"
    ;;
  windows)
    cp "$bin_dir/stamp.exe" "$bin_dir/stamp-cli.exe" "$stage/"
    if command -v zip >/dev/null 2>&1; then
      (cd "$out" && zip -qr "$name.zip" "$name")
    else
      # GitHub's Windows runners have 7-Zip but not zip.
      (cd "$out" && 7z a -bso0 "$name.zip" "$name")
    fi
    archive="$out/$name.zip"
    ;;
esac

rm -rf "$stage"
echo "$archive"
