# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

STAMP (statistical analysis of taxonomic and functional profiles) being ported from Python 2 / PyQt4 to Rust. The Rust port lives in `crates/` on the `main` branch (merged from `rust-port`, December 2026). The original application, the reference for behaviour, is on the branch `v2-final` (read it with `git show origin/v2-final:<path>`); its copy in `legacy/` was removed from `main` in December 2026. The port runs as a desktop application on Linux, Windows and macOS and as a command-line program. (A browser/WebAssembly build existed earlier and was removed in November 2026; there is no web target.)

`docs/design/CHANGES_FROM_PYTHON.md` is the record of every deliberate difference from the Python version: bugs fixed, behaviour changes, what is not yet ported, and open questions. **Any change that makes the port behave differently from STAMP v2, or that fixes a v2 bug, gets an entry there.** Read it before concluding that a difference from the Python code is a mistake.

## Files to keep up to date

- **`.claude/CURRENT_TASK.md`** always says what is being worked on, so that a session that ends unexpectedly (a lost connection, a server crash) can be picked up by the next one. Read it at the start of a session. Update it when a task starts (what was asked, the plan), at each meaningful step (what is done, what is left, anything half-finished on disk), and when the task finishes (set the status to idle and note what was completed and whether it was committed).
- **`docs/design/NEW_FEATURES.md`** lists the features of the Rust port that STAMP v2 did not have. Add an entry whenever such a feature is added.
- **`docs/design/CHANGES_FROM_PYTHON.md`**, as described above, for differences from v2 and fixed v2 bugs.

## Where documents are

Documents are kept by who reads them:

- **Users:** `docs/site/` (the Sphinx user guide, published to GitHub Pages), `README.md`, and the `README.md` of each dataset in `examples/`.
- **Maintainers:** `docs/RELEASING.md` (packaging and releases) and the READMEs of `tests/data/`, `tests/golden/` and `tests/reference/`.
- **Records, design notes and plans:** `docs/design/`. `CHANGES_FROM_PYTHON.md` is the record of differences from v2 described above; it is also read by users (`scripts/package.sh` puts it in every package and the user guide's `changes.rst` links to it), so a move of it needs both updated. `NEW_FEATURES.md` lists what v3 has that v2 did not (`changes.rst` links to it too). `PROFILER_FORMATS.md` records what each profiler writes and how the readers in `crates/stamp-core/src/import/` treat it; `ROADMAP.md` lists the planned additions; `ASSISTANT_PLAN.md`, `LAYOUT_PLAN.md` and `WIZARD_PLAN.md` are the plans the assistant, the movable frames and the test selection wizard were built from (all built; kept as their design history, and referred to from the code). A new plan for a large feature goes here too.
- **Claude sessions only:** `.claude/`. `CURRENT_TASK.md` (above) and `skills/`, which Claude Code loads when a task matches a skill's description; `skills/windows-gui-testing/SKILL.md` is the checklist for testing the desktop application by hand on Windows with computer use. `.claude/notes/` holds the owner's private working notes (assessments, reviews, release to-dos) and, like local settings and worktrees, is not tracked (`.gitignore`).

## Version

The Rust port is **STAMP v3.0.0**. The version is set once, in `[workspace.package]` of the root `Cargo.toml`, and every crate and the About window take it from there. STAMP v2 is the Python version, on the branch `v2-final`.

## Commands

The compiler is pinned in `rust-toolchain.toml` (rustup installs it on first use).

```bash
cargo build --release                          # everything; binaries: target/release/stamp (GUI), stamp-cli
cargo test --workspace --release               # all tests (debug builds make the resampling tests slow)
cargo test -p stamp-core --release --lib dist  # tests whose name contains "dist" in one crate
cargo test -p stamp-gui --release --test ui tables_are_sorted   # one GUI test
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
```

CI (`.github/workflows/ci.yml`) runs fmt, clippy for both targets, and the tests on Linux, Windows and macOS; all of the checks above must pass before a change is done. `.github/workflows/coverage.yml` measures, after each push to `main`, the share of lines the tests run (cargo-llvm-cov; `scripts/coverage_summary.py`) for the coverage badge in `README.md`; `docs/RELEASING.md` says how to measure it locally.

GUI screenshots: the GUI tests render the real interface with a software rasteriser and can write PNGs, which is the only way to look at the interface on a machine without a display:

```bash
STAMP_SCREENSHOTS=/some/dir cargo test -p stamp-gui --release --test ui
```

Every statistical method is checked against a trusted source (R, then R packages, then SciPy, then scikit-bio), on ordinary data, too few samples, data that break its requirements and data with outliers, and on the glacier example. The scripts in `tests/reference` write the expected values, with the versions of their sources, to `tests/reference/values/*.json.gz`; `crates/stamp-core/tests/reference_*.rs` compare STAMP with them and fail if a method lacks one of the four kinds of data. `tests/reference/README.md` explains the scheme, where a source was found wanting, and where STAMP deliberately differs. **A new or changed statistical method needs cases there.**

```bash
cd tests/reference
pixi run Rscript cases_features.R                       # also cases_glacier.R, cases_adjusted.R
OMP_NUM_THREADS=1 pixi run Rscript cases_community.R    # about 9 minutes; much slower with a threaded BLAS
pixi run python cases_python.py                         # about 5 minutes
pixi run Rscript reference_values.R                     # the older values pasted into the unit tests
```

Reference outputs from the Python version (`tests/golden`) were generated by `legacy/golden`, which was removed with `legacy/`; `tests/golden/README.md` says how to bring it back to add reference cases.

User documentation (Sphinx, Read the Docs theme, in the style of CheckM's) is in `docs/site`; the Pages workflow publishes it under `docs/`. Build it locally with:

```bash
pip install -r docs/site/requirements.txt
sphinx-build -b html -W docs/site docs/site/_build   # _build is untracked
```

Its figures are in `docs/site/images`: plots made with `stamp-cli --plot ... --plot-dpi 100` from the example data, and GUI screenshots from the `STAMP_SCREENSHOTS` run above. When a control, label, default or test changes, update the page that describes it (`analyses.rst`, `statistics.rst`, `plots.rst`, `command_line.rst`).

Packaging and releases are described in `docs/RELEASING.md`: `scripts/package.sh` builds the packages, `scripts/set_version.sh` sets the version, and the release workflow is started from the Actions tab (choosing patch, minor or major, which it commits and tags once every platform has built) or by pushing a tag `v*`.

## Architecture

Four crates, each depending only on those above it:

- **`stamp-core`** — profiles, metadata, file import and all statistics. No file system access or UI, which keeps it easy to test and shared by the GUI and the CLI; callers hand it text or bytes. Long analyses take a progress callback and exist in a resumable form (`SampleRun`, `GroupRun`, `MultiGroupRun` in `stats/results.rs`) that can pause between chunks of features and gives identical results wherever it pauses. They split each chunk among the threads of the current `rayon` pool (`stats/parallel.rs`); the caller picks the pool, and results do not depend on its size, because resampling draws on a random-number stream per feature or permutation. A feature's counts are a `Counts` (`counts.rs`), which keeps only the samples where the count is not zero (profiles are mostly zeros) and reads like the dense vector; sums over it skip only zeros, which leaves every result unchanged to the bit, so code that adds things up should go through the nonzero entries in order rather than through `to_vec()`.
- **`stamp-plot`** — every plot builds a backend-neutral `Figure` (sizes in points; shapes plus `regions` that carry tooltips and the item each area stands for). Each plot's drawing function is wrapped in `axes::fitted`, which gives every figure the same margin (`axes::FIGURE_MARGIN`, 0.1 inch) around what it draws: it builds the plot, measures the white space, builds it again with that much more room (`axes::set_width`/`set_height`, which `Figure::with_size_inches` uses) and cuts the figure back, so a set size is kept; a new plot takes its size through those functions and is wrapped the same way. `fitted` also holds the figure to the width and height set: what a plot draws outside the figure it laid out (a legend beside it, long names) takes room from the plot, and no plot grows its figure past a set size on its own account. Where a plot decides its figure is too small it asks `axes::room(spare_across, spare_down)` (the room beyond the least it can be drawn in, negative when short) and returns its message when that is false; from what is short `fitted` finds the least size the plot fits in and shows "The plot does not fit in the figure size set. It needs a width of at least ... in." instead (`axes::too_small`). A fitted `Figure` records the size it was held to in `set_size`, and is exactly that size (a plot that cannot take up the room is put in the middle). A plot of fixed shape cannot be given both lengths: it takes its figure from `axes::SizedBy` (`figure`, `side`, `spare`, `close`), which holds it to the width, the height, or (`Smaller`, the default and the command line's) to both with the figure cut to it; in the window `Rows::shaped_size` (`plot_config.rs`) shows the figure's size in the box of the length that follows and makes the length set last the one that decides. The GUI tests `every_setting_keeps_*_within_its_set_size` change every setting of every plot in turn and fail if a figure is larger than set or a message names no size, so a new setting is covered without a test of its own. The unit tests of this crate see plots unfitted unless they call `axes::fitting`. `svg.rs` writes SVG and `pdf.rs` writes PDF directly (embedding the used glyphs of the figure's font); PNG is drawn from the SVG with resvg (`export.rs`). Text is drawn and measured with bundled fonts (`text.rs`: Liberation Sans, Serif and Mono, which have the letter widths of Arial, Times New Roman and Courier New, and DejaVu Sans; Arial by default), so layout is the same everywhere; each `Figure` records the font it was built with. Characters a plot font lacks (CJK) are measured and drawn, glyph by glyph, in the bundled Droid Sans Fallback (`text::fallback_data`, also the last fallback of the GUI's egui fonts); PDF embeds it as a second font only when used.
- **`stamp-cli`** — analyses, plots and file conversion from the command line; output tables keep STAMP v2's column headings, except *rel. freq. (%)*, which is *proportion (%)*, and the effect size of multiple groups, which is headed with the name of its measure (*Eta-squared*, *Eta-squared (H)*, *Kendall's W*, *Cramér's V*, *Partial eta-squared*; v2 wrote *Effect size*).
- **`stamp-gui`** — egui/eframe application, built as the `stamp` binary.

Inside `stamp-gui`:

- `session.rs` holds the state and logic of an analysis session (loaded data, settings, results, running jobs) with no UI code, so it is tested on its own. `app.rs` is the window and owns only presentation state.
- The same `Figure` is drawn on screen by `figure_painter.rs` using egui's painter (the "two renderers" design: native drawing on screen, SVG for export). `plots.rs` chooses and builds the figure from the session and holds `PlotSettings`, one options struct per plot, edited by `plot_config.rs`.
- `jobs.rs` runs analyses on their own thread, with shared progress and cancelling. Every plot is built on its own thread too, from `Session::snapshot()` (the analyses' outputs are shared in `Arc`s, so a snapshot is cheap); `StampApp::build_plot` waits `PLOT_WAIT` for quick plots. Slow parts of plots (ordinations, distances) are kept in `plots::OrdinationCache`, which a rebuilt plot waits on rather than computing them again. `platform.rs` puts file access (the system's file dialogs) behind a request/event queue, so tests can deliver files as events.
- `headless.rs` is the software renderer used by `tests/ui.rs`. GUI behaviour is exposed through public methods on `StampApp` (for example `set_plot_settings`, `open_profile_file`, `sort_feature_table`) so tests drive the same code paths as the controls.

## Testing against the Python version

`tests/golden/` holds 108 reference cases produced by the Python code (`manifest.json.gz` describes them; every file there is gzip-compressed, so read them with `zcat`). `crates/stamp-core/tests/golden_*.rs` compare the Rust results with them, with tolerances explained beside each constant. Where the port deliberately differs (a fixed bug, the standard Benjamini-Hochberg method, computed post-hoc p-values), the test asserts the intended relationship to the Python value rather than equality, and the difference is documented in `docs/design/CHANGES_FROM_PYTHON.md`.

`examples/` holds the example datasets, each with a `README.md` (and `examples/README.md` an overview); they are used by tests and three are built into the application. `tests/data/` holds data that are only for tests (v2's test tables, profiles made by v2's converters, the profiler outputs of `input_file_formats`, and profiles the loader intentionally rejects, listed under `load_errors` in the manifest), described in its README. Data files over about 100 kB, in both places, are kept gzip-compressed (`.gz`, `gzip -n -9`), which STAMP and the tests read directly; `.gitattributes` marks `*.gz` binary.

## Conventions specific to this repository

- Numerics: `libm` for `erfc`/`lgamma` and the project's own distribution functions in `stats/dist.rs`; do not swap in another crate's special functions without re-checking the reference tests, which are sensitive at the 1e-9 level.
- Random numbers are seeded (ChaCha8) so resampling results are repeatable; a change in the order random numbers are drawn changes results and reference tests.
- User-visible labels follow STAMP v2's wording where v2 has the control (see the Python `*.ui` files and `configGUI/*UI.py` on the branch `v2-final`).
- "color" is spelt the American way everywhere: labels, messages, documentation, comments and names (v2 wrote "Colour map:" and "Axis colour:"; change 144). The GUI test `color_is_spelt_the_american_way_everywhere` fails on the British spelling.
- Prefer pure-Rust dependencies; nothing that needs a C library to be installed, so the release binaries stay self-contained.
- Plot settings are remembered between runs. When a default in `PlotSettings::default()` changes, increase `DEFAULTS_VERSION` in `crates/stamp-gui/src/app.rs`; otherwise anyone who has run an earlier build keeps the old value.
- rustfmt rewraps code narrowly, so re-read a file after `cargo fmt` before making exact-text edits to it.
