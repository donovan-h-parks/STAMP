# Building and releasing STAMP

## What is built

| Package | Contents |
|---|---|
| `stamp-<version>-linux-x86_64.tar.gz` | `stamp` (application), `stamp-cli`, a `.desktop` entry and icon, examples, documentation |
| `stamp-<version>-windows-x86_64.zip` | `stamp.exe`, `stamp-cli.exe`, examples, documentation |
| `stamp-<version>-macos-arm64.zip`, `-macos-x86_64.zip` | `STAMP.app`, `stamp-cli`, examples, documentation |

Each desktop program is a single executable with nothing to install. Every
package also holds `README.md`, `CHANGES_FROM_PYTHON.md`, STAMP's licence
(`LICENSE.txt`), `THIRD-PARTY-LICENSES.txt` (see below) and, in `fonts/`, the
licences of the fonts STAMP bundles.

The Linux package's `stamp.desktop` (`Exec=stamp`, `Icon=stamp`) and
`stamp.png` (64 x 64) are not installed by anything: users who want STAMP in
their desktop's menus copy them, with the programs, as described in
`docs/site/installing.rst`.

## Building by hand

```bash
cargo build --release -p stamp-gui -p stamp-cli
scripts/package.sh linux target/release linux-x86_64     # or: macos, windows
```

The archive is written to `dist/`.

The compiler version is pinned in `rust-toolchain.toml`; `rustup` installs it
on first use.

### Windows executables from Linux

The Windows programs can be cross-compiled on Linux with
[cargo-xwin](https://github.com/rust-cross/cargo-xwin), which downloads
Microsoft's C runtime and Windows SDK on first use (accepting Microsoft's
licence) and caches them in `~/.cache/cargo-xwin`. The icon and version
details are embedded with `llvm-rc` (from LLVM), which must be on the `PATH`;
without it the build still succeeds, with a warning and a generic icon.

```bash
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin --locked
cargo xwin build --release --target x86_64-pc-windows-msvc -p stamp-gui -p stamp-cli
scripts/package.sh windows target/x86_64-pc-windows-msvc/release windows-x86_64
```

The executables cannot be run on Linux (without Wine); try them on Windows
before release.

### The C runtime on Windows

The Windows programs link Microsoft's C runtime (vcruntime and the
Universal CRT) into the executable, so that they start on a PC without the
Visual C++ redistributable installed; built the default way, they would
need `VCRUNTIME140.dll` and the `api-ms-win-crt-*.dll` files, and on such a
PC stop with "VCRUNTIME140.dll was not found". The setting,
`-C target-feature=+crt-static`, is in `.cargo/config.toml`, which applies
to every build for `x86_64-pc-windows-msvc`: native builds on Windows and
cross-builds with cargo-xwin (which keeps the file's flags) alike. A
`RUSTFLAGS` environment variable replaces it, so the workflows set none; if
you set one for a Windows build, include the flag. The same file passes
`/ignore:4099` to the linker, which would otherwise warn on every build
that the static runtime's debug files (which Microsoft does not ship) are
missing.

`scripts/check_windows_imports.sh` fails if an executable imports a
C-runtime DLL (`vcruntime*`, `msvcp*`, `msvcr*`, `ucrtbase` or
`api-ms-win-crt-*`). The release workflow runs it on `stamp.exe` and
`stamp-cli.exe` after building them and before packaging, and CI runs it
after the Windows tests, so a change that brings the dependency back fails
both. It reads the import table with `llvm-objdump` (on the `PATH` of
GitHub's Windows runners and of most Linux machines with LLVM) or, failing
that, Visual Studio's `dumpbin`. To check a cross-build:

```bash
scripts/check_windows_imports.sh target/x86_64-pc-windows-msvc/release/stamp.exe target/x86_64-pc-windows-msvc/release/stamp-cli.exe
```

Packages hold two small example datasets (Enterotypes and the iron mine).
For a package with every dataset in `examples/` (about 1.4 MB more), set
`STAMP_EXAMPLES=all`, best with a label of its own:

```bash
STAMP_EXAMPLES=all scripts/package.sh windows target/x86_64-pc-windows-msvc/release windows-x86_64-with-examples
```

Every file in `examples/` opens in STAMP; the files that STAMP refuses, which
the tests check, are in `tests/data/` and are never packaged.

## Third-party licences

`THIRD-PARTY-LICENSES.txt`, at the top of the repository, holds the licences
of every Rust library compiled into `stamp` and `stamp-cli` on any of the
release platforms (Linux, Windows, Intel and Apple silicon macOS; build
scripts and test-only libraries excluded), and of the fonts egui bundles
(Hack, Ubuntu Light and a few icons from emoji-icon-font). It is generated
by [cargo-about](https://github.com/EmbarkStudios/cargo-about) from the
sources of the locked dependencies, with the configuration and template in
`scripts/licenses/`, and committed, so that changes to it can be reviewed.
Regenerate it, and commit the result, whenever `Cargo.lock` changes:

```bash
cargo install cargo-about --locked --features cli --version 0.9.3
scripts/third_party_licenses.sh            # rewrites THIRD-PARTY-LICENSES.txt
scripts/third_party_licenses.sh --check    # fails if it is out of date
```

A dependency under a licence not listed under `accepted` in
`scripts/licenses/about.toml` stops the script; check that licence before
adding it there. The release workflow runs the check on Linux and fails if
the file is out of date. STAMP's own crates are left out
(`publish = false`); their licence is `LICENSE.txt`.

## Continuous integration

`.github/workflows/ci.yml` runs on every push to `main` and
on pull requests. It checks formatting, runs the linter (clippy) with
warnings as errors on Linux and on Windows, so that code for Windows only is
linted too, and runs the tests on Linux, Windows and macOS. The interface
tests need no display. On Windows it also checks that the programs the
tests built need no C runtime installed (see above).

`.github/workflows/coverage.yml` runs on every push to `main` (and by hand)
and measures how much of the code the tests run, with
[cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) on Linux.
`scripts/coverage_summary.py` works out the share of lines run in each
crate and overall, leaving out the tests' own code (unit-test modules),
and writes it to the run's summary and to `coverage.json`, which the
workflow puts, alone, on the branch `badges` (replacing its one commit each
time); the coverage badge in `README.md` is drawn by shields.io from that
file. It is a workflow of its own so that the CI badge says only whether
the tests pass: code runs slower with coverage measured, so a GUI test that
times out there gives a warning and a lower figure rather than a failure
(`STAMP_TEST_SETTLE_SECS` gives the GUI tests longer to wait for an
analysis there). To measure it locally:

```bash
rustup component add llvm-tools
cargo install cargo-llvm-cov --locked
cargo llvm-cov --workspace --release --ignore-run-fail --lcov --output-path coverage.lcov
scripts/coverage_summary.py coverage.lcov
```

The lcov file gives the count of every line, for finding what the tests
miss.

## Making a release

Versions follow [semantic versioning](https://semver.org): a **patch**
release (3.0.0 → 3.0.1) fixes bugs, a **minor** release (→ 3.1.0) adds
features, and a **major** release (→ 4.0.0) changes what users rely on, for
example a file format, a command-line option or a default that changes
results. Which kind a release is, is your choice; nothing infers it from the
commits.

Before a release, check that CI passed on the commit, that
`THIRD-PARTY-LICENSES.txt` is up to date (above; the workflow fails if it is
not) and that `docs/design/CHANGES_FROM_PYTHON.md` and `docs/design/NEW_FEATURES.md` are
current.

### From the Actions tab (usual)

Actions > Release > *Run workflow*, on the branch to release from, choosing:

| Choice | What happens |
|---|---|
| *build only* (default) | tests and builds every package; no release. The packages are artifacts of the run. |
| *current version* | releases the version in `Cargo.toml` as it is (for v3.0.0, the first release) |
| *patch*, *minor*, *major* | raises the version and releases that |

and whether the release is a **draft** (the default). The workflow
(`.github/workflows/release.yml`):

1. works out the version (`scripts/set_version.sh`) and stops at once if
   its tag already exists;
2. on Linux, Windows, Intel macOS and Apple silicon macOS, sets that
   version, runs the tests and builds and packages STAMP, so the programs
   and the About window carry the new version (on Windows, after checking
   that the programs need no C runtime installed);
3. only when all four have passed, commits the version (*Version X.Y.Z*,
   by github-actions[bot], changing `Cargo.toml`, `Cargo.lock` and the
   `version` of `CITATION.cff`) to the
   branch, tags it `vX.Y.Z` and pushes both, then creates the release with
   the packages attached and notes generated from the pull requests and
   commits since the previous tag.

A failed run leaves no commit, tag or release behind. If the branch has
moved on while the run was building, the push is refused and nothing is
released: start it again. Pushes by the workflow start no other workflow
(GitHub's rule for its own token), so the version commit does not run CI
again; the tests have just run on it.

The same can be started from the command line with the GitHub CLI:

```bash
gh workflow run release.yml --ref main -f release=minor -f draft=true
```

GitHub offers *Run workflow* only for workflows on the repository's default
branch, `main`, so this route works once the Rust port is merged into
`main`. (STAMP v2 is kept on the branch `v2-final`.)

Review a draft release on GitHub, edit the notes (for v3.0.0, write them by
hand: the generated notes would run from v2.1.3) and publish it.

### By pushing a tag

Set the version, commit it, and push a tag of the same version:

```bash
scripts/set_version.sh minor        # or patch, major, or a version: 3.1.0-beta.1
git commit -m "Version 3.1.0" Cargo.toml Cargo.lock CITATION.cff
git tag v3.1.0
git push origin HEAD v3.1.0
```

The workflow checks that the tag matches `Cargo.toml`, tests and builds every
package, and attaches them to a **draft** release. This route works from any
branch.

## Publishing the documentation

`.github/workflows/pages.yml` publishes the documentation (`docs/site`, built
by Sphinx) to GitHub Pages under `docs/`, at
<https://donovan-h-parks.github.io/STAMP/docs/>, the address Help >
Documentation opens (`DOCUMENTATION_URL` in `crates/stamp-gui/src/app.rs`);
the site's root, where the browser version used to be, sends visitors there.
It runs
whenever a push to `main` changes a file under `docs/site`, and when started
by hand from the Actions tab; it needs Pages enabled for the repository with
"GitHub Actions" as the source (Settings > Pages). Run it by hand after a
release so that the published documentation shows the released version: the
version comes from `Cargo.toml`, and a change to that file alone does not
start the workflow.

## Citation

`CITATION.cff`, at the top of the repository, gives GitHub's "Cite this
repository" button (and Zenodo, if a release is archived there) the
software's authors and licence, and names the 2014 paper as the one to
cite (`preferred-citation`). Its `version` is set with `Cargo.toml`'s by
`scripts/set_version.sh`; change the authors there by hand. Check the file
after editing it:

```bash
pixi exec --spec cffconvert cffconvert --validate
```

## Known limits

* **macOS: the application is not signed or notarised.** That needs an Apple
  Developer ID. Until then, users must right-click `STAMP.app` and choose
  Open the first time, or clear the quarantine flag with
  `xattr -dr com.apple.quarantine STAMP.app`.
* **Windows: the executable is not signed**, so SmartScreen may warn on first
  run.
* **Linux: the build links against the C library of Ubuntu 22.04** (glibc
  2.35) and will not start on older distributions. Build from source there.
* The Linux application needs OpenGL, and an XDG desktop portal for its file
  dialogs, as provided by current desktop environments.
