# Building and releasing STAMP

## What is built

| Package | Contents |
|---|---|
| `stamp-<version>-linux-x86_64.tar.gz` | `stamp` (application), `stamp-cli`, a `.desktop` entry and icon, examples, documentation |
| `stamp-<version>-windows-x86_64.zip` | `stamp.exe`, `stamp-cli.exe`, examples, documentation |
| `stamp-<version>-macos-arm64.zip`, `-macos-x86_64.zip` | `STAMP.app`, `stamp-cli`, examples, documentation |

Each desktop program is a single executable with nothing to install.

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

Packages hold two small example datasets. For a package with every dataset
in `examples/` (about 40 MB zipped), set `STAMP_EXAMPLES=all`, best with a
label of its own:

```bash
STAMP_EXAMPLES=all scripts/package.sh windows target/x86_64-pc-windows-msvc/release windows-x86_64-with-examples
```

## Continuous integration

`.github/workflows/ci.yml` runs on every push to `master` or `rust-port` and
on pull requests. It checks formatting, runs the linter with warnings as
errors, and runs the tests on Linux, Windows and macOS. The interface tests need no display.

## Making a release

1. Set the version in the root `Cargo.toml` (`[workspace.package]`), and
   commit.
2. Tag that commit with the same version and push the tag:

   ```bash
   git tag v3.0.0
   git push origin v3.0.0
   ```

3. `.github/workflows/release.yml` tests and builds every package and
   attaches them to a **draft** release. Review it on GitHub, edit the notes,
   and publish it.

The workflow can also be started by hand from the Actions tab to try the
builds without creating a release; the packages are then available as
artifacts of the run.

## Publishing the documentation

`.github/workflows/pages.yml` publishes the documentation (`docs/site`, built
by Sphinx) to GitHub Pages under `docs/`, at
<https://donovan-h-parks.github.io/STAMP/docs/>, the address Help >
Documentation opens (`DOCUMENTATION_URL` in `crates/stamp-gui/src/app.rs`);
the site's root, where the browser version used to be, sends visitors there.
It runs
only when started by hand, and needs Pages enabled for the repository with
"GitHub Actions" as the source (Settings > Pages). Run it after a release so
that the published documentation matches the released version.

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
