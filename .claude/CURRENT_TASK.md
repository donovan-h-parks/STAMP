# Current task

What is being worked on right now, so that work can be picked up again if a
session ends unexpectedly. Update this file when a task starts, at each
meaningful step, and when it finishes.

## Status

**Idle. Last finished 2026-12-16 (main checkout, `main`), committed and
pushed: the
glacier-fed streams example opens grouped by Mountain_range on the
Ordination plot.** Asked: "Change the Glacier-fed stream example data set so
it opens with the Group field set to Mountain_range" and "Start the example
on the Multiple Group Ordination plot". Done: `glacier_settings` in app.rs
(group field Mountain_range, Two groups no longer pre-set to Downstream vs
Upstream since the group field is shared; Ordination plot for Multiple
groups), `glacier_example_loads_with_its_own_settings` (asserts the new
start, then sets Reach/Downstream/Upstream itself), docs
(example_glacier_streams.rst, input_files.rst, examples/GlacierFedStreams/README.md).
Full checks passed (1423 tests).

Before that: **Idle. Last finished 2026-12-16 (main checkout, `main`), committed and
pushed: merge, check and push.**
Asked: "Merge, check and push". Done: FAQ committed (edf620d); merged
refs/heads/claude/funny-lalande-9c7720 (Windows static C runtime, check in
CI and release) and refs/heads/claude/angry-lederberg-3ac9e7 (BIOM/mothur
lineages strict); FAQ's last paragraph on strict hierarchies now says BIOM
tables and mothur files are made strict (`lineage-gaps`). Full checks
passed (1423 tests; actionlint clean). Pushed. Left: CI's first run of
check_windows_imports.sh on GitHub.

Before that: **Idle. Last finished 2026-12-16 (main checkout, `main`), NOT committed:
the FAQ (`docs/site/faq.rst`).** Asked: check every FAQ answer is still
accurate, and whether the old STAMP FAQs (beikolab wiki) should be added.
Checked against the code; changed: the profile-load answer (negative values,
unclassified parent), the NMDS answer (*Number of starts* in the Plot panel,
not only --nmds-starts); added: how to fix "does not form a strict
hierarchy" / "has an unclassified parent" (tested: `Gammaproteobacteria (no
order)` loads), and which other programs' outputs STAMP reads (mothur,
QIIME). Old FAQs not added: email contacts, plugins, VC++ 2008 runtime.
Sphinx builds. Found, not fixed: stamp.exe imports VCRUNTIME140.dll (not
statically linked; fails on a Windows without the VC++ redistributable);
a Greengenes-style BIOM table with empty ranks (`o__`) under two classes
converts but does not load (multiple parents).

Before that: **Idle. Last finished 2026-12-16 (worktree `funny-lalande-9c7720`, branch
`claude/funny-lalande-9c7720`), committed there, merged into `main` 2026-12-16: the
Windows programs link the C runtime statically.** Asked (by the main
session, for the owner): the Windows `stamp.exe`/`stamp-cli.exe` imported
`VCRUNTIME140.dll` and `api-ms-win-crt-*`, so they would not start without
the Visual C++ redistributable; link it statically and have the release
workflow check it. Done: `.cargo/config.toml` (`[target.x86_64-pc-windows-msvc]`
rustflags `+crt-static` and `/ignore:4099` for the static runtime's
missing-PDB linker warning); cargo-xwin keeps those flags, and the
cross-built exes import no C-runtime DLL (icon resource still embedded).
`scripts/check_windows_imports.sh` (llvm-objdump, else rustup's
llvm-tools, else dumpbin via vswhere; fails if KERNEL32.dll is not found,
so an unread import table cannot pass) runs in release.yml's Windows build
before packaging and after the Windows tests in ci.yml. Tested locally on
the new exes (pass) and on the old alpha exes (fail); not yet run on
GitHub. Documented in docs/RELEASING.md ("The C runtime on Windows").
actionlint/shellcheck, fmt, clippy (Linux and Windows target) and the
tests passed.

Before that: **Idle. Last finished 2026-12-16 (worktree `angry-lederberg-3ac9e7`,
branch `claude/angry-lederberg-3ac9e7`), committed on that branch, merged
into `main` 2026-12-16: BIOM and mothur lineages made strict (bug 51).** Asked
by the main session: a BIOM table whose taxonomy has empty Greengenes
ranks (`o__`) under two parents converted but could not be loaded; also a
mothur `unclassified` gap above a named rank. Found too: a BIOM row with a
shorter taxonomy was padded with `unclassified` above its observation id
("has an unclassified parent"), and PICRUSt's KEGG L3 example was rejected
for the same reason. Done: `import::fill_gaps`/`is_gap` (gap = empty, bare
prefix, or unclassified; above a named rank it becomes `<parent> (no
<rank>)`, the rank from the prefix or `level N`; trailing gaps dropped);
BIOM keeps ranks positional, pads with `unclassified <last name>` (or
`unclassified Root`), qualifies reused names, keeps prefixes; mothur uses
`fill_gaps`. Tests in biom.rs, mothur.rs, import/mod.rs and
`biom_with_kegg_pathway_hierarchy` (now loads). input_files.rst has a new
section `lineage-gaps`; CHANGES_FROM_PYTHON bug 51 and the open question
on the KEGG example updated. Not done here: the FAQ entry on strict
hierarchies is uncommitted in the main checkout; its last paragraph needs
updating there. fmt, clippy, all tests and the Sphinx build passed.

Before that: **Idle. Last finished 2026-12-15 (main checkout, `main`), committed and
pushed: version 3.0.0-alpha.1.** Asked: "Make the 3.0.0-alpha.1 version
commit and push the tag". `scripts/set_version.sh 3.0.0-alpha.1` (Cargo.toml,
Cargo.lock, CITATION.cff); licences check passed; commit 7ea5849 "Version
3.0.0-alpha.1", pushed. Release run 49391661523 made no release: its
Apple-silicon build asked for the runner macos-14, which GitHub retired
("The configuration 'macos-14-arm64-us-default' is not supported"). Asked:
"fix and re-tag": release.yml now uses macos-15 for macos-arm64; committed
and pushed, and the tag v3.0.0-alpha.1 deleted on GitHub and made again on
that commit, which started the Release workflow again. Left for the
owner: replace the generated notes, tick "Set as a pre-release", publish;
later `scripts/set_version.sh 3.0.0` and commit before the 3.0.0 release.

Before that: **Idle. Last finished 2026-12-15 (main checkout, `main`), committed and
pushed: the three bugs the new unit tests found, fixed.** Asked: "Fix the three bugs the new tests found".
Done (uncommitted): custom plot (`custom/mod.rs`): a bar whose band axis
has no field fills that axis, and a quantitative x with no y makes the bar
run across, as in Vega-Lite (`a_bar_without_a_band_axis_is_drawn`); a
point or text whose category is missing is left out instead of drawn at
the middle of the axis (`place` in `unit_items`;
`a_point_of_a_missing_category_is_left_out`, now also for text);
`describe::percent` rounds to ten decimals and drops trailing zeros (0.57
gives 57). The three tests are no longer ignored. Port bugs, not
differences from v2, so no CHANGES_FROM_PYTHON entry. Full checks passed (1420 tests).

Before that: **Done 2026-12-14/15 (main checkout, `main`), committed and pushed: unit tests for the four
least-covered large files, and a coverage job and badge in CI.** Asked:
"Consider these results and add appropriate unit test for the 4
least-covered large files. Then commit these additional unit tests along
with a coverage job and badge to CI." Coverage (cargo-llvm-cov, whole
workspace) was 92.6% of lines without the tests' own code; least covered:
stamp-plot/src/custom/mod.rs 72%, assistant/launch.rs 74%,
assistant/describe.rs 81%, assistant/terminal.rs 81%.
Done (uncommitted, in the main checkout): `.github/workflows/coverage.yml`
(push to main + by hand; cargo-llvm-cov 0.9.4, --ignore-run-fail with a
warning; pushes coverage.json alone to the branch `badges`, force, one
commit), `scripts/coverage_summary.py` (share of lines per crate without
unit-test modules; writes the shields endpoint JSON), Coverage badge in
README.md, `STAMP_TEST_SETTLE_SECS` for the GUI tests' settle limit
(`settle_limit()` in tests/ui.rs), RELEASING.md and CLAUDE.md notes.
Two subagents wrote the tests in worktrees; copied here: 59 tests in
`custom/tests.rs` (mod.rs 72% -> 98.6% by stamp-plot's tests), tests in
describe.rs, launch.rs, terminal.rs (launch.rs: `find_program` split into
`find_program_in`/`on_search_path` taking PATH, home, APPDATA, behaviour
the same). Bugs found, recorded as #[ignore] tests, not fixed: custom plot
bar without a band axis draws nothing (`a_bar_without_a_band_axis_is_drawn`);
custom plot point of a missing category drawn on the middle category
(`a_point_of_a_missing_category_is_left_out`); `describe::percent(0.57)`
gives "56.99999999999999" (`percents_are_written_as_people_write_them`).
Committed (597e4d7); merged refs/heads/claude/happy-kalam-d2b427 (fix of
the flaky slow-plot cancel test, from session fix-flaky-slow-plot-canc);
full checks on the merged result passed (1417 tests); pushed. Left: the
first Coverage workflow run on GitHub, which creates the branch `badges`
that the badge reads; a local coverage run of the merged result.

Before that: **Idle. Last finished 2026-12-14 (worktree `happy-kalam-d2b427`, branch
`claude/happy-kalam-d2b427`), committed there, merged into `main` 2026-12-15: a
cancelled plot no longer comes back on its own.** Asked (by another
session): find why the GUI test
`a_slow_plot_shows_its_progress_and_can_be_cancelled` failed on Windows in
CI run 203 and make it reliable. Cause, in the application:
`OrdinationCache::cancel` cancelled only the slow parts the cancelled
plot was already waiting for. A plot built a moment before (here after
the p-value filter changed) whose thread had not yet asked for its slow
part when the user pressed Cancel cancelled nothing; the calculation
started by the plot before it went on, and the plot built again when the
community tests were cancelled waited for it and drew it (50,000,000
permutations, about 95 s on one thread). Reproduced on Linux by delaying
such a plot's thread by 300 ms. Fixed in `plots.rs`: the cache remembers
the plot the user cancelled, and when that plot comes to ask for its slow
part it cancels it as if it had been waiting (under the same lock as
`cancel`, so no order of the two misses). New unit test
`a_plot_cancelled_before_it_asks_for_its_slow_part_cancels_it` fails
without the fix.

Before that: **Idle. Last finished 2026-12-14 (main checkout, `main`), committed and
pushed: README badges and CITATION.cff.** (1) Asked: add the CI, latest release,
licence, platforms and paper DOI badges: five lines under the title of
README.md (the CI badge read "failing" because of a flaky Windows GUI test
in run 203; a separate session, fix-flaky-slow-plot-canc, is on it). (2)
Asked: add a CITATION.cff. Done: CITATION.cff (the software: STAMP 3.0.0,
Parks, Mussig, Chaumeil, GPL-3.0-or-later; `preferred-citation` the 2014
Bioinformatics paper, Parks, Tyson, Hugenholtz, Beiko), valid by
`cffconvert --validate`; scripts/set_version.sh rewrites its `version:`
line (tried in a throwaway worktree: patch gave 3.0.1 in all three files,
--dry-run changed nothing); release.yml's version commit and
docs/RELEASING.md (a Citation section) include it. A coverage run
(cargo-llvm-cov, installed this day) is going in the background, output in
the session's scratchpad.

Before that: **Idle. Last finished 2026-12-14 (main checkout, `main`), committed, NOT
pushed: THIRD-PARTY-LICENSES.txt regenerated, and the owner's README.md
edits.** Asked, while preparing the v3.0.0 release: "Regenerate
THIRD-PARTY-LICENSES.txt and commit this along with the README.md edits."
The licence file lacked rayon, rayon-core, crossbeam-deque and
crossbeam-epoch (added to Cargo.lock on 2026-12-06), which would have
stopped the release workflow; `scripts/third_party_licenses.sh --check`
now passes. README.md is the owner's text, committed as written (a shorter
description, the build-from-source and command-line sections removed);
told the owner of a doubled word ("profiles) profiles") and trailing
spaces. Release itself (Actions > Release > "current version", draft) not
started.

Before that: **Idle. Last finished 2026-12-14 (main checkout, `main`), committed and
pushed: the authors in Cargo.toml and the Sphinx conf.py are Donovan Parks, Aaron
Mussig and Pierre-Alain Chaumeil.** Asked: "Update Cargo.toml and Sphinx
conf.py to indicate Donovan Parks, Aaron Mussig and Pierre-Alain Chaumeil."
Done: `authors` of `[workspace.package]` (every crate takes it from there;
nothing prints it), and `author` and, once the user confirmed it,
`copyright` ("2010-2026, Donovan Parks, Aaron Mussig and Pierre-Alain
Chaumeil", the footer of every page of the user guide) in
docs/site/conf.py. (README.md has an uncommitted change that is the
owner's, left out of the commit.) `cargo metadata` and the Sphinx build
pass. The push is the first to start the Pages workflow by its new
trigger.

Before that: **Idle. Last finished 2026-12-14 (main checkout, `main`), committed and
pushed: Aaron Mussig is the middle author in the About window.** Asked: "Add Aaron
Mussig as the middle author in the STAMP About dialog box." Done:
`ABOUT_AUTHORS` (app.rs) is "Donovan Parks, Aaron Mussig and Pierre-Alain
Chaumeil"; the GUI test `the_about_window_names_the_version_and_the_authors`
expects it. (README.md has an uncommitted change that is the owner's, not
part of this, and was left out of the commit.)

Before that: **Idle. Last finished 2026-12-14 (main checkout, `main`), committed and
pushed: the Pages workflow also runs on pushes to `main` that change `docs/site`.**
Asked: "I'd like future pushes to main that modify docs/site/** to publish
automatically, add a push trigger to pages.yml." Done:
`.github/workflows/pages.yml` has `push: branches: [main], paths:
["docs/site/**"]` beside `workflow_dispatch`; docs/RELEASING.md says so,
and that it should still be run by hand after a release (the version shown
comes from Cargo.toml, which does not start it).

Before that: **Idle. Last finished 2026-12-13 (main checkout, `main`), committed and
pushed; fmt, clippy, all workspace tests and doc checks pass: full
documentation review and six accompanying code fixes.** Reviewed all 16
Sphinx pages (`docs/site/*.rst`) against the codebase and applied all
accepted factual fixes, missing details, structural clarifications, copy
edits, and six code changes: (1) content-based mothur taxonomy detection
(`import::mothur::looks_like_mothur_taxonomy`) plus an *Unknown file
format* dialog in the GUI when a profile format cannot be inferred; (2)
direct BIOM 1.0/2.x loading in `stamp-cli --profile` and a helpful mothur
conversion message; (3) 1-based `Line N: ` prefixes on hierarchy errors in
`ProfileTree::read`; (4) persisted visibility for all five bottom tables
(`show_community_table`, `show_ancom_table` in `Saved`); (5) `"Stratified
Kruskal-Wallis H test"` everywhere; (6) `"Scheffé"` in `PostHocTest::name()`
(keeping `"Scheffè"` alias in `from_name()`). Regenerated
`docs/site/images/gui_main_window.png` from the default Enterotypes open
state, removed unused `docs/site/images/mg_box.png`, and added behaviour
change 150 in `docs/design/CHANGES_FROM_PYTHON.md`.

Before that: **Finished 2026-12-14 (main checkout, `main`), committed and
pushed; fmt, clippy for Linux and Windows, 1325 tests and Sphinx pass: the
note on groups of one sample is short, and a note that goes gives its room
back.** Asked: the "with one sample" note of the Multiple groups panel can
be very long; make it "<X> groups with only one sample left out of test,
e.g. ..." naming at most three; and, more importantly, after the Group
field changes the controls of the panel keep the positions the long note
gave them (and other notes that come and go may do the same). Cause: in a
cell of an `egui::Grid`, `ui.add_enabled_ui`/`ui.scope` take the height
the row had the frame before and report it as their own, so the row that
takes a removed tall row's place (here "Transform:") never shrinks. Done on
disk: `app::cell` (a `ui.horizontal` that can be switched off) replaces
every `add_enabled_ui`/`scope` that sits directly in a grid cell (app.rs:
filters, Design, Community, the four statistics grids; plot_config.rs:
three drop-downs); `MultiState::{too_small_note, too_small_list}`
(session.rs) give the note and its hover text (up to 30 names "and N
more"); `too_small` is cleared when the analysis cannot start; GUI tests
`a_note_that_goes_gives_its_room_back` and
`a_grid_row_after_a_tall_one_that_goes_shrinks` (both fail with egui's
`add_enabled_ui`); main_window.rst.

Before that: **Finished 2026-12-13 (main checkout, `main`), committed and
pushed, #24 closed: GitHub issue #24 (mothur files classified against
SILVA would not load).** Also
done this day: all 26 open GitHub issues reviewed; 21 closed with "Issue
expected to be resolved in STAMP v3."; #8, #14, #24, #30, #32 left open.
Fix: `qualify_reused_names` moved from import/lineage.rs to import/mod.rs
(skipping `unclassified`) and used by import/mothur.rs, so a name with
several parents becomes `name (parent)`; two unit tests in mothur.rs; bug
50 in CHANGES_FROM_PYTHON.md; input_files.rst mothur row. fmt, clippy,
Sphinx and all 1323 tests pass.

Before that: **Finished 2026-12-13 (main checkout, `main`): documents sorted
by reader.** Asked: move the Claude-specific Markdown files out of docs/
and say in CLAUDE.md what and where they are. Done: the plans
(ASSISTANT, LAYOUT, WIZARD), PROFILER_FORMATS.md and ROADMAP.md to
docs/design/ (references in code, docs and tests updated); the Windows GUI
checklist to .claude/skills/windows-gui-testing/SKILL.md (with skill
frontmatter); this file to .claude/CURRENT_TASK.md; the owner's untracked
notes (assessments, benchmark, RELEASE_PENDING.md) to .claude/notes/,
ignored with local settings and worktrees in .gitignore; then, as asked,
CHANGES_FROM_PYTHON.md and NEW_FEATURES.md to docs/design/ too (package.sh,
changes.rst's GitHub links, comments and docs updated); a "Where documents
are" section in CLAUDE.md; the color spelling test now walks
.claude/skills and reads .claude/CURRENT_TASK.md.

Before that: **Finished 2026-12-13 (main checkout, `main`), committed and
pushed: test data out of examples/, large files gzipped, READMEs.** Asked:
move BIOM-test, LargeDataset, Melainabacteria, EBPR, FinegoldAutism,
CowRumen.spf, NineBiomes-Pfam.spf and input_file_formats to tests/data;
gzip the files in tests/ the tests can read compressed; add the Cryosphere
example with a README citing every study and BioProject; an
examples/README.md overview; readme.txt -> README.md as proper Markdown;
gzip *.spf and metadata in examples/ over 100 kB. Done: the moves; 132
files in tests/golden and tests/data and coal.spf, glacier_streams.spf and
EdwardsIronMine.spf gzipped (`gzip -n -9`), with the tests' readers
decompressing and the paths in tests, manifest.json.gz, docs and the R
reference scripts changed; the GUI builds in the two compressed profiles
directly (build.rs compresses only the glacier metadata); loading a file
by path now names the profile e.g. coal.spf.gz (tests updated); `*.gz
binary` in .gitattributes; package.sh's rejected list removed (everything
in examples/ loads); every README written (citations checked in PubMed);
RELEASING.md, CLAUDE.md, CHANGES_FROM_PYTHON.md (69), golden README
updated. fmt, clippy, Sphinx and all 1321 tests pass; a STAMP_EXAMPLES=all
Linux package builds (24.6 MB) and the CLI opens every compressed example.

Before that: **Finished 2026-12-13 (main checkout, `main`), committed and pushed:
examples/ is now only example datasets (24 MB).** Asked: "Remove
coal.metadata.single_column_test.tsv and createLargeDataset.py. Remove
CoMet and MG-RAST converter inputs. Shouldn't the six top-level files by
moved to the 'test' directory." Done: those files removed (the converter
inputs stay on v2-final, as the CowRumen and NineBiomes-Pfam readmes now
say); package.sh's list and RELEASING.md no longer name them; the six
top-level files moved to `tests/data/` (with a README), paths changed in
tests/golden/manifest.json, cli.rs, golden_profiles.rs,
import_examples.rs; golden README and CLAUDE.md say so. Full and default
Linux packages build; fmt, clippy and 1321 tests pass.

Before that: **Finished 2026-12-13 (main checkout, `main`), committed and
pushed: examples/ trimmed from 43 to 29 MB.** Asked: "Remove any subdirectories
where no files are used in a test. Remove any image (*.png) files. Remove
any top file files that aren't used in any tests. Rename
Austism.metadata.tsv to Autism.metadata.tsv." Done: CostelloBodyHabitats,
EnterotypesRITA and NineBiomes-GO-Profiles-CoMet removed (no test read any
of their files), all 23 PNGs removed, FinegoldAutism/Austism.metadata.tsv
renamed Autism.metadata.tsv; every top-level file is read by a test
(golden cases, cli.rs, import_examples.rs), so none removed.
scripts/package.sh's list of files left out of full packages and
RELEASING.md updated (a STAMP_EXAMPLES=all Linux package builds); fmt and
all 1321 tests pass.

Before that: **Finished 2026-12-13 (main checkout, `main`), committed and
pushed to main: `manual/` (v2 user's guide, 2014) and `wiki/` (v2 images,
2013) removed; nothing referred to them. Also 2026-12-13: branch
`python3_migration` (13 commits by pchaumeil) deleted on GitHub, kept as
the tag `archive/python3_migration` (60375de).**

Before that: **Finished 2026-12-13 (main checkout, now on `main`),
committed and pushed to main: `legacy/` removed, and the `rust-port`
branch deleted (locally and on GitHub; work now happens on `main`, and CI
runs on pushes to main and on pull requests).** Asked: "Remove the legacy directory and the
'STAMP v2' section from README.md". Done: `legacy/` deleted (311 tracked
files, and the untracked 249 MB pixi Python 2.7 environment in
legacy/golden/.pixi); `legacy/test_case.spf` moved to
`tests/golden/test_case.spf` (golden_profiles.rs reads it there; same blob
as v2-final:test_case.spf); make_examples.py reads whog.txt with `git show
origin/v2-final:stamp/data/whog.txt` (regenerated examples are identical);
tests/golden/README.md says the generator comes back with `git checkout
8f89f16 -- legacy`; README's STAMP v2 section and the .gitattributes line
gone; CLAUDE.md, CHANGES_FROM_PYTHON.md (header), lib.rs, cog_codes.tsv
and ui.rs comments point at the branch v2-final. Left as history:
CHANGES_FROM_PYTHON 144 ("`legacy/` is unchanged") and the manifest's
"generator" field. fmt, clippy, 1321 tests and Sphinx -W pass.

Before that: **Finished 2026-12-13 (main checkout, rust-port), committed
and pushed to both main and rust-port: the branches.** `master` was renamed `main` on GitHub (the
default branch); `v2-final` keeps v2 (088aacd); `rust-port` was
fast-forwarded into `main` (a038b6f, pushed), so main and rust-port are the
same commit and the Release workflow's Run workflow button is offered. CI
runs on main and rust-port (a038b6f). Then: references to
`rust-port` changed to `main` in README.md (and where v2 is kept),
installing.rst, changes.rst, conf.py (Edit on GitHub), RELEASING.md,
CLAUDE.md; Sphinx -W passes; README opens with a "STAMP v3 is in active
development" note (remove or reword before v3.0.0, since README goes into
every package). Afterwards (2026-12-13): GitHub Pages enabled
(source GitHub Actions; the github-pages environment deploys from main)
and Publish documentation run from 8f89f16: the documentation is live at
https://donovan-h-parks.github.io/STAMP/docs/.

Before that: **Finished 2026-12-13 (main checkout, rust-port), committed as
cbae22f and pushed: a release started from the Actions tab that bumps the
version.** Asked: "I'd like to have CI automatically bump version numbers
using semantic versioning, run the unit tests, automatically create a new
Release, and have this release contain a Windows, Linux, and macOS
executable." Done: `scripts/set_version.sh` (current/patch/minor/major/
X.Y.Z, `--dry-run`; Cargo.toml by awk, Cargo.lock by `cargo update
--workspace`, which changes only STAMP's four crates); release.yml's
workflow_dispatch takes *build only / current version / patch / minor /
major* and *draft* (default true); a `version` job decides the version and
refuses an existing tag, every build job sets it, and the `release` job
commits *Version X.Y.Z*, tags it and pushes both atomically, then `gh
release create --verify-tag`. Tag pushes work as before (always a draft).
Checked: actionlint and shellcheck clean; the version and commit steps
dry-run against a local bare origin (each choice, existing tag, wrong tag,
branch moved on: push refused, no tag). Not checked: a real run on GitHub
(the Run workflow button needs the file on the default branch, master,
still v2). Documents: RELEASING.md (Making a release), CLAUDE.md.

Before that: **Finished 2026-12-11 (main checkout, rust-port), committed and
pushed, Windows zip rebuilt from it; fmt, clippy for Linux and Windows,
1321 tests and Sphinx pass: (1)
the Kruskal-Wallis H test is shown with its H statistic and effect size,
and the Community statistics section names the post-hoc test; (2) the
effect size of a multiple-group analysis goes with its test and is named
wherever it is shown.** Asked first: "the Community statistics panel needs
to name the post-hoc test that is being applied ... the Kruskal-Wallis H
test should report the H test statistic and the eta-squared effect size
... in both the Community statistics panel and in the Alpha diversity
label. Any other plot reporting the Kruskal-Wallis H test p-value should
also report the H value and eta-squared value." Then, after discussion,
the user agreed to make the effect size follow the selected test (feature
tables, filter, volcano plot, plot labels; eta-squared (H) for the
diversity test) and added: "also change the header in tables and labels to
reflect common naming, e.g. Cramér's V for Chi-square or just V for short
when this makes more sense."

Done on disk: `MultiGroupEffectSize::{EtaSquared, EtaSquaredH, KendallW,
CramerV}` with `name`, `symbol`, `run`, `from_statistic`;
`MultiGroupTest::{effect_size, run_with_statistic}`; `kruskal_wallis_h`,
`h_and_effect_size` (multi_group.rs); `chi_square_presence_with_statistic`
(presence.rs); `MultiGroupAnalysis::effect_size()` (a method now, the field
is gone), `MultiGroupRow::h`, `MultiGroupResults::effect_size_name`,
`PARTIAL_ETA_SQUARED` (results.rs); `DiversityResult::{statistic ("H"),
eta_squared_h, statistics()}` and `CommunityResults::post_hoc`
(community_analysis.rs); the Community table's *Eta-squared (H)* column
and `multi_group_effect_heading` = the measure's name (table.rs; v2's
*Effect size* heading is gone for multiple groups);
`FeatureData::{statistics, p_lines}` drawn by the bar plot and the box
plot's layouts (feature_plots.rs, multi_box.rs); the volcano plot's axis
(volcano.rs); the window: *Effect size* line with hover text, Features
list heading, filter label, `Session::multi_effect_size_name`, the
panel's diversity lines and "Post-hoc test: ..." line (app.rs,
session.rs, plots.rs, assistant/describe.rs); `--min-effect-size` help
(args.rs). Tests: unit tests in multi_group.rs and community_analysis.rs,
GUI tests `the_kruskal_wallis_test_is_shown_with_its_h_and_eta_squared`
and `the_effect_size_of_multiple_groups_goes_with_the_test`, command-line
test `the_effect_size_of_multiple_groups_is_named_for_its_test`; R
reference values (rstatix `kruskal_effsize`, `friedman_effsize`, DescTools
`CramerV`) added to cases_features.R and cases_glacier.R, values
regenerated (only the new fields changed) and checked in
reference_features.rs and reference_glacier.rs; golden_stats.rs and the
command-line comparison with v2 assert the intended relationship.
Documents: statistics.rst, plots.rst, analyses.rst, command_line.rst,
NEW_FEATURES, CHANGES_FROM_PYTHON 148 and 149, tests/reference/README.md,
CLAUDE.md (the sentence on the command line's headings). Open point told
to the user: eta-squared (ANOVA, Welch's ANOVA) is of the proportions even
with the CLR transform, while eta-squared (H) and Kendall's W follow the
values the test ran on.

Before that: **Finished 2026-12-11 (main checkout, rust-port), committed as 8bb8734
and pushed, Windows zip rebuilt from it; fmt, clippy for Linux and
Windows, 1314 tests and Sphinx pass: the distance heatmap's "Column
labels" setting is removed.** Asked: "Remove
the 'Column labels' setting from the Distance heatmap." Done: the row of
the Styling group, `PlotSettings::distance_heatmap_column_field`,
`FieldLabels` and `draw_distance_heatmap_labelled` are gone (a saved
settings file that has the field is read as before: unknown fields are
ignored); the unit test of it is removed and the GUI test
`the_distance_heatmap_names_its_rows_and_columns_where_asked` checks the
row is absent; plots.rst and NEW_FEATURES. Row/Column label position and
Column label angle stay.

Before that: **Finished 2026-12-11 (main checkout, rust-port), committed as 291f8b5
and pushed, Windows zip rebuilt from it; fmt, clippy for Linux and
Windows, 1315 tests and Sphinx pass: the figure border is for the screen
only.** Asked: "The border drawn with the
'Show figure border' setting should NOT be saved as part of saved images
(e.g. PNG or SVG)". Done: the border is a field of `Figure` (`border`,
set by `Figure::border`, drawn by `figure_painter::paint` from
`Figure::border_shape`), no longer one of its shapes, so svg.rs, pdf.rs
and the PNG made from the SVG leave it out (saving and copying a plot
both go through `platform::encode_plot`); tests
`a_border_is_shown_on_screen_and_left_out_of_saved_images` (figure.rs)
and `a_border_is_shown_around_figures_when_the_preference_is_set` (ui);
hover text, main_window.rst, NEW_FEATURES.

Before that: **Finished 2026-12-11 (main checkout, rust-port), committed as 6dfad5a
and pushed, Windows zip rebuilt from it; fmt, clippy for Linux and
Windows, 1315 tests and Sphinx pass: the distance heatmap's labels.** Asked: in the Styling group, "Row label
position" (tick box; left, right, None), "Column label position" (tick
box; top, bottom, None), "Column labels" (a searchable list of the
metadata columns), and "Label angle" renamed "Column label angle". Done:
`RowLabels`, `ColumnLabels`, `FieldLabels` and
`draw_distance_heatmap_labelled` in distance_heatmap.rs (layout, names,
hover areas, trees, legend corner); `distance_heatmap_column_field` in
PlotSettings (plots.rs, describe.rs); `Rows::label_position` and
`angle_of` in plot_config.rs; two unit tests and the GUI test
`the_distance_heatmap_names_its_rows_and_columns_where_asked`; plots.rst
and NEW_FEATURES. No default changed (no DEFAULTS_VERSION bump). Not on
the command line.

Before that: **Finished 2026-12-10 (main checkout, rust-port), committed
as 2c6132b and pushed, Windows zip rebuilt from it; fmt, clippy for Linux and
Windows, 1312 tests and Sphinx pass: two requests, one change set of 33
files. (2, the later) "Fixed-shape plots should update
the dimension (Width or Height) that is being dynamically updated so it
always reflects the actual size of the full plot": `axes::SizedBy`
(Smaller/Width/Height) in the options of the distance heatmap and the
co-occurrence heatmap; `Rows::shaped_size` in plot_config.rs shows the
figure's size in the box that follows and makes the length set last the
one that decides; the map shows its height greyed out; every other plot
is exactly the size set (`axes::cut` with `fill`; only `Smaller` is cut).
Tests added in axes.rs, co_occurrence_plot.rs and ui.rs
(`the_size_boxes_of_a_square_plot_show_the_size_of_its_figure`); docs:
plots.rst, NEW_FEATURES, CHANGES row 147, CLAUDE.md. Not done: the plot
images in docs/site/images predate both changes. (1, the earlier:) a figure
is never larger than the Width and Height set; a plot that cannot fit
says the least size it needs.** Asked: "The Width and Height set in
Figure size always needs to be properly respected. That is, a plot should
never exceed these settings. If a plot can't fit ... an errors message
should indicate the minimum required size. This constraint includes all
figures labels and the legend ... enforced whenever a plot settings is
changed ... Go through all plots and all settings". Done in code:
`axes::fitted` (stamp-plot) fits to the size the settings set
(`set_width`/`set_height` record it; `Figure::set_size` keeps it), in
`fit_in`; every plot's "too small" check goes through `axes::room(spare
across, spare down)`; `least_size` finds the least size when a plot does
not fit and `too_small` writes the message. Fixed on the way: heatmap
asked for a set width in cells mode, co-occurrence pairs view widened a
width under 3.5 in, ordination fixed scale said "Degenerate plot"/"too
tall" when too narrow, the CLI's "the plot is empty" warning for messages
of several lines. Tests: three in axes.rs (`a_fitted_plot_is_held_...`,
`a_plot_that_does_not_fit_names_...`, `a_plot_whose_layout_jumps_...`),
`every_setting_keeps_*_within_its_set_size` (4) and
`a_legend_beside_a_plot_stays_within_the_width_set` in ui.rs. Docs:
plots.rst (Figure size), command_line.rst, CLAUDE.md, NEW_FEATURES.md,
CHANGES row 146. Also: `content_bounds` measures text in the figure's
own font. Checked by hand as well: the same sweep on the enterotypes and
glacier data, with every setting at 2 and 3.5 inches. Decided without
asking (told to the user): a plot's own least data area stands as
"cannot fit"; row height, column width and cell size are not limited;
the command line writes the message figure and warns. Not done: the
plot figures in docs/site/images are from before. No default changed
(no DEFAULTS_VERSION bump).

Before that: **the same white space around every plot; committed
(7bb87c5) and pushed, Windows zip rebuilt from it.**
Asked:
"different plots have different amounts of white space surrounding them
... adjust them so they have a consistent amount of white space around
them. Ideally, only a small amount like 5 or 10 px." Measured: 2 to 36
points, different at each side. Done: `axes::fitted` (stamp-plot) wraps
the 28 functions that make a plot's figure (`*_unfitted` is the plot as
it lays itself out); it rebuilds the plot with the excess white space
added to a set width/height (`axes::set_width`, `set_height`, used by
`Figure::with_size_inches`) and cuts the figure to what is drawn plus
`FIGURE_MARGIN` (7.2 pt). Custom plots: `cut_to_margin`. The unit tests of
stamp-plot see plots unfitted (`cfg(test)`) unless they call
`axes::fitting`. "Fit to window" puts back a length the figure does not
follow (distance heatmap width). Tests: `a_fitted_plot_*`,
`the_plots_of_this_crate_are_fitted` (axes.rs),
`every_plot_leaves_the_same_margin` (ui), a margin check in the custom
plot test (assistant.rs); cli.rs sizes updated (163.806 pt, 700x228).
Docs: plots.rst ("Figure size" bullet), command_line.rst, CLAUDE.md,
NEW_FEATURES, change 145. Not done: the plot figures in docs/site/images
still show the old margins.

Before that:

**Idle. Last finished (2026-12-10, main checkout, rust-port): "Show
figure border" in the Preferences, and "color" spelt the American way
throughout; fmt, clippy (Linux, Windows), 1293 tests and Sphinx pass;
committed and pushed, Windows zip rebuilt from it.**

1. Asked: 'Add a Preferences option called "Show figure border" which is
   unchecked by default, but when checked draws a 1 px border at the edges
   of any rendered figure in the "Color of axes" color.' Done:
   `Figure::border` (figure.rs), `PlotSettings::figure_border` (false),
   added last in `plots::build`; the row in the Preferences after "Color
   of axes"; kept by `Saved::up_to_date` and cleared by the Preferences'
   "Restore defaults". Tests: `a_border_runs_along_the_edges_of_a_figure`
   (figure.rs), `a_border_is_drawn_around_figures_when_the_preference_is_set`
   (ui). Docs: main_window.rst, NEW_FEATURES. Not on the command line;
   the assistant can set it (`figure_border` in `SHARED_OPTION_FIELDS`).
2. Asked (mid-turn): go through STAMP and make the British spelling of
   "color" American everywhere. Done in every tracked text file outside
   `legacy/` (69 files: labels, messages, plot notes, docs, comments,
   names, test names, doc anchors; `mg_pcoa_colored.png` renamed). The
   palette's saved name has a serde alias for the old one, so old settings
   load (test `a_palette_saved_under_its_old_spelling_is_read`). Guard:
   GUI test `color_is_spelt_the_american_way_everywhere`; convention in
   CLAUDE.md; change 144. Doc images that showed the old spelling were
   remade: gui_main_window, gui_frames, gui_plot_progress (same test
   names), gui_ancom (ancom_table), gui_metadata_table (metadata_table),
   gui_plot_selector (plot_selector_open), gui_profile_table
   (profile_table), gui_custom_plot (custom_plot, tests/assistant.rs),
   mg_pcoa_colored (stamp-cli, the command of its caption). The untracked
   assessment files at the root were left as they are.

Before that:

**Idle. Last finished (2026-12-10, main checkout, rust-port): a tick box
on every Font sizes setting, and two groups drawn as the Groups list
orders them (next entry); fmt, clippy (Linux, Windows), 1289 tests and
Sphinx pass; committed and pushed, Windows zip rebuilt from it.** Asked,
in three messages: split "Title and p-values" into "Title" and "p-value"
with a tick box each; "All Font sizes settings that are to set the size of
a font should be a checkbox in order to allow the corresponding text to be
removed from the plot"; and remove any other setting that only shows or
hides the same text (the box plot's "Show p-value"). Every row of a Font
sizes group in plot_config.rs is now `font_check`; the options behind each
are listed in NEW_FEATURES ("Every Font sizes setting is a tick box").
New options default to shown and new sizes to the old shared size, so no
`DEFAULTS_VERSION` bump. Not on the command line. The "Font size:" rows of
the "Values in the cells" groups (group heatmap, co-occurrence, heatmap)
are not under Font sizes and keep their own "Show values" box. Tests:
`the_title_and_the_p_value_can_each_be_left_out` (feature_plots),
`every_font_size_setting_is_a_tick_box`,
`text_is_removed_from_a_plot_by_the_tick_box_of_its_font_size` (ui).
Docs: plots.rst (the "Font sizes" bullet), NEW_FEATURES.

**Done, committed with the entry above (2026-12-10): two groups drawn as the Groups list
orders them.** Reported: "The Box plot does not respect the ordering of
Groups in the Data panel when the Order setting is set to "As in Groups
list"."; then "Yes, fix those too" for the other two-group plots. Box,
bar: `BoxOptions::groups_list` / `BarOptions::groups_list`
(`#[serde(skip)]`, filled in `plots::build`), used by
`multi_box::group_order(.., list)`. Other plots that name the groups:
`listed_groups` / `listed_colors` / `listed_sample_groups` in the
TwoGroups branch of `plots::build_plain`. Extended error bar, scatter,
volcano and ANCOM keep Group 1, Group 2. Tests: `group_orders`
(multi_box), `the_two_groups_of_a_plot_are_drawn_as_the_groups_list_orders_them`
and `every_two_group_plot_names_its_groups_as_the_groups_list_orders_them`
(ui). Docs: plots.rst, NEW_FEATURES, CHANGES_FROM_PYTHON 143 (next free:
144). The full checks passed (1285) before the second part; not rerun
since. Also: re-ran the macOS CI job of 49655b7.

Before that:

**Idle. Last finished (2026-12-10, main checkout, rust-port): tick boxes
for the title and the correlation line of the scatter plots, and "Show
samples in group" in the distance heatmap of groups (next entry); fmt,
clippy (Linux, Windows), 1284 tests and Sphinx pass; committed and pushed,
Windows zip rebuilt from it.** Asked: "The Correlation scattplot needs
checkboxes next to the Title and "COrrelation and p-value" settings so
these can be turned off." `correlation_plot::Options::show_title` (new,
default true; no `DEFAULTS_VERSION` bump); `Rows::scatter_fonts`
(plot_config.rs) writes *Title* and *Correlation and p-value* / *Mantel
test* as `font_check` rows under Font sizes for CorrelationScatter,
AlphaScatter, Mantel and the co-occurrence pair view; the old "Show
correlation and p-value" / "Show Mantel test" rows under Figure elements
are gone (same `show_statistics` field). Tests:
`the_title_and_the_correlation_can_be_left_out` (plot),
`the_title_and_statistics_of_a_scatter_plot_can_be_hidden` (ui). Docs:
plots.rst, NEW_FEATURES. Not on the command line (neither was
`show_statistics`).

Before that:

**Done, committed with the entry above (2026-12-10, main checkout, rust-port): "Show
samples in group" in the distance heatmap of groups; fmt, clippy (Linux,
Windows), 1282 tests and Sphinx pass.** Reported: "The "Show samples in group" setting doesn't
work in the Distance heatmap." Cause: only the legend followed it; with
*Cells: Every pair of groups (mean)* the names beside the rows and beneath
the columns are group names and were written plain, and the dialog greyed
the box when the group colors were hidden. Fixed: `Square::labels`
(distance_heatmap.rs; names with sizes, measured and drawn; region items
and tooltips keep plain names); the box applies when the cells are groups
or the colors are shown. Tests:
`rows_and_columns_of_groups_can_give_their_sizes` (plot),
`the_distance_heatmap_gives_the_sizes_of_its_groups` and
`no_plot_names_a_group_without_its_size_when_sizes_are_shown` (ui: every
plot of TwoGroups and MultipleGroups, found nothing else). Docs:
plots.rst, NEW_FEATURES.

Before that:

**Idle. Last finished (2026-12-10, main checkout, rust-port): "Show grid
lines" for the shared-features plot, and its bar axis titled with the
profile level; fmt, clippy (Linux, Windows), 1279 tests and Sphinx pass;
committed and pushed, Windows zip rebuilt from it.** Also asked: "The
y-axis label of the bar plot should reflect what the feature is, .e.g.
Genus instead of generically being Features." Done:
`shared_features::Data::profile_level` (`with_level`; "Features" when
empty), passed by `proportion_plot` (plots.rs, `session.profile_level`)
and `proportion_figure` (commands.rs, the profile's last heading); tests
in shared_features.rs, ui.rs and cli.rs; figure mg_shared_upset.png
redrawn (coal, Genus, `--plot-type shared-features --plot-dpi 110`).
Asked: "The shared features plot should have a "Show grid lines" settings
in the Styling group box to show horizontal gridlines in the bar plot."
Done: the UpSet plot already drew the lines when grid lines were on
(`axes::y_axis`, so `--plot-grid` worked); the window had no switch.
`PlotSettings::has_grid` now gives SharedFeatures horizontal lines (on by
default, like every plot: `no_horizontal_grid` holds the plots without),
`PlotSettings::plain_grid_label` labels its switch "Show grid lines" (as
the dendrogram's), and `Dialog::grids_apply` greys it for a Venn diagram.
Tests: `shared_features::tests::grid_lines_run_behind_the_bars_of_an_upset_plot`,
`the_shared_features_plot_has_grid_lines` (ui),
`grid_lines_go_only_where_an_axis_has_numbers` (plot_config). Docs:
plots.rst (common settings, shared features), NEW_FEATURES.

Before that:

**Idle. The three pieces of work below (2026-12-10) were committed
together and pushed, and the Windows zip rebuilt from the commit: fmt,
clippy (Linux, Windows), 1276 tests and Sphinx pass on the combined
tree.**

**Done, committed and pushed (2026-12-10, another fork of the session below,
same checkout, rust-port): a Styling group for the shared-features plot.**
Asked: "For the Shared feature plot, add a Styling group box with the
settings: Show number of shared features: a checkbox that shows or hides
the numbers on the top of each column; Show number of group features: a
checkbox that shows or hides the number of features in a group that is in
parenthesis next to the group label." Done:
`shared_features::Options::show_shared_counts` and `show_group_counts`
(both true, as the plot was, so `DEFAULTS_VERSION` stays); the first also
hides the counts in the areas of a Venn diagram, and an UpSet plot gives
the room above its bars to the bars; Styling group after Font sizes in
the dialog (plot_config.rs); CLI `--no-shared-counts`,
`--no-shared-group-counts`. Tests:
`the_numbers_of_features_can_be_left_out` (shared_features.rs),
`shared_feature_counts_are_styling_settings` (ui), cli.rs (in the test
that draws the Venn diagram). Docs: plots.rst, command_line.rst,
NEW_FEATURES. fmt, clippy (Linux, Windows), 1276 tests and Sphinx pass
over the tree with the two tasks below in it.

Committed with it (each its own session's work):

**Done, committed and pushed (2026-12-10, a fork of the session below, same
checkout, rust-port): "Each group (median)" for the rank-abundance curves.
fmt, clippy (Linux, Windows), Sphinx and the tests pass over the combined
tree (1275 of 1276 in the full run; the one failure,
`the_claude_code_panel_runs_a_terminal`, is a timing test of the terminal
panel that failed under load and passes when the assistant tests are run
again on their own).** Asked: "Add an "Each group
(median)" option to the Rank-abundance curves". Done:
`rank_abundance::Curves::GroupMedians` (the list *Curves for* gains "Each
group (median)"; `--rank-curves group-medians`; an assistant catalogue
form), drawn from `composition::Data::by_group_median`: the median of each
feature over every sample of the group, zeros counted as in the mean
(`median_with_zeros`, which works on the values that are not zero), so a
feature in fewer than half of a group's samples is not on its curve; the
tooltip of a median curve reads "Features in at least half of its
samples". No default changed (`DEFAULTS_VERSION` stays). Tests:
`composition::tests::group_medians_count_the_samples_without_a_feature`,
`rank_abundance::tests::group_curves_can_be_of_medians`, ui
`rank_abundance_curves_are_of_samples_or_of_group_means_or_medians` and
the shared-features/rank-abundance test, cli (`rank-medians`). Docs:
`plots.rst` (Rank-abundance curves), `command_line.rst`,
`NEW_FEATURES.md`. These edits sit on top of the uncommitted work of the
entry below and are to be committed with or after it, never before.

Before that:

**Done, committed and pushed (2026-12-10, main checkout, rust-port): "Show
samples in group" for every plot that names groups, a Styling group for
the map, and rank-abundance curves of the selected samples drawn on top.
fmt, clippy (Linux, Windows), 1271 tests and Sphinx pass (run before the
forked session's "Each group (median)" rank-abundance edits landed in
this checkout; those are that session's, uncommitted too).** Asked: (1) "All plots
that support showing group labels should have Styling option "Show
samples in group" checkbox that when checked means the number of samples
in the group is shown in parenthesis, e.g. Greenland (7). The Map of
sample locations appears to show the number of samples by default. This
should be an option in a Styling group. This Styling group for the Map
plot should also have a "Truncate group names to" setting." (2) "Clicking
on a group in the legend of the Rank-abundance curves plot should cause
all samples in the group to be drawn on top." Done: (1)
`axes::group_label(name, truncate, size)` and `show_group_sizes` in the
options of every plot that names groups (extended error bar/post-hoc,
bar, box, multi-box, scatter, volcano, correlation scatter, heatmap,
composition, rarefaction, rank-abundance, ordination, dendrogram,
distance heatmap, distance box, alpha plots, group heatmap, prevalence,
map); "(n=7)" is now "(7)"; `show_counts` of the box and composition
options is read as an alias; defaults unchanged where a plot already
wrote the numbers (map, group heatmap, prevalence: on), off elsewhere, so
`DEFAULTS_VERSION` stays; ordination and map field values follow the
option ("No value (n)" always counted). Dialogs: `Rows::group_sizes`
under Styling (hidden for two samples; volcano only for two groups); the
old "Show number of samples" rows removed; map: new Styling group with it
and "Truncate group names to:" (`map_plot::Options::truncate_names`, 50).
CLI: `--group-sizes`, `--no-group-sizes` (`PlotArgs::group_sizes`).
`axes::group_of_label` lets a legend entry written with its size stand
for its group (tooltip in `describe_group_legends`, click in
`legend_entry_samples`). (2) `rank_abundance::Options::on_top` (not
saved), filled from `PlotSettings::raised_samples` = the samples selected
by clicking, when the plot is the rank-abundance curves. Tests: one per
plot module, `plots_that_name_groups_can_show_their_sizes` and
`a_legend_click_raises_the_curves_of_a_group` (ui),
`plots_give_the_sizes_of_their_groups_when_asked` (cli). Docs: plots.rst
(common settings, map Styling, rank-abundance), command_line.rst,
main_window.rst, NEW_FEATURES; figures mg_group_heatmap,
glacier_group_heatmap, mg_prevalence_abundance (`--plot-height 6.5`),
mg_prevalence_specificity (`--plot-height 5`) redrawn (dpi 100).

Before that:

**Idle. Last finished (2026-12-10, main checkout, rust-port): a scale for
each axis of the rank-abundance curves, and the Sørensen distance below —
fmt, clippy (Linux, Windows), 1253 tests and Sphinx pass on the two
together; committed together and pushed, Windows zip rebuilt from it.** Asked: "The Rank-abundance curves plots
needs a setting to put the x-axis on a log scale. Make both the y-axis and
x-axis a drop-down box with the options: linear, log2, and log10." Done:
`rank_abundance::AxisScale` (Linear, Log2, Log10), `Options::x_scale`
(Linear) and `y_scale` (Log10) in place of `log_scale` (still read from
saved settings through the `Read` shadow struct; `given` reads the bare
values RON writes); `Axis::covering` and `Axis::ranks` (a log10 rank axis
ends at 1/2/5 times a power of ten); titles "(log2 scale)"/"(log10
scale)". Dialog: *X-axis scale*, *Y-axis scale* lists under Axes
(plot_config.rs). CLI: `--rank-x-scale`, `--rank-y-scale`
(`AxisScaleArg`). Assistant catalogue form. Tests: rank_abundance.rs unit
tests, `rank_abundance_axes_have_a_scale_each` (ui), cli.rs. Docs:
plots.rst, command_line.rst, NEW_FEATURES; figure
`docs/site/images/mg_rank_abundance.png` remade (coal, `--field
Environment --profile-level Phylum --rank-curves groups --plot-dpi 110`;
its title now says log10). No default changed, so `DEFAULTS_VERSION` stays. Sørensen (below)
is finished apart from the same full checks; neither is committed.

Before that:

**Done, committed with the above (2026-12-10, main checkout, rust-port):
Sørensen as a distance of the community statistics; `values/community.json.gz`
regenerated (15 `distance_sorensen` cases and `sorensen` in
`glacier_distances` added, nothing else changed).** Asked: "Add
Sørensen as a community statistics Distance measure." Done:
`Distance::Sorensen` (name "Sørensen", after Jaccard in `Distance::ALL`;
(either - both) / (either + both) of the presence vectors, bound 1) in
`stats/diversity.rs`; `--distance sorensen` (args.rs); the assistant's
`choose_distance` takes "Sorensen" or "Sørensen" (names are compared by
ASCII letters, so ø is mapped to o); wizard text. Tests: diversity.rs
unit tests, resumable.rs, `sorensen_is_a_distance_of_the_community_tests`
(ui), assistant `distances_between_samples_are_returned`, cli.rs
(ordination). Reference: `distance_sorensen` cases and `sorensen` in
`glacier_distances` added to `tests/reference/cases_community.R`
(`vegdist(x, "bray", binary = TRUE)`); `values/community.json.gz` is being
regenerated (the old one is saved as
`<scratchpad>/community_before.json.gz` to check that nothing else in it
changes). Docs: statistics.rst, plots.rst, input_files.rst,
command_line.rst, analyses.rst, changes.rst, assistant.rst, NEW_FEATURES.

Before that:

**Idle (2026-12-09, main checkout, rust-port): group colors and shapes
by place in the Groups list — done, checks pass (fmt, clippy on both
targets, 1,248 tests, Sphinx); committed and pushed, Windows zip rebuilt
from it.** Asked: "I'd like both the color and shape assigned to a group
to reflect their order in the Groups section. So, moving a group in this
ordering should change its color and shape." Done: `Groups::position`
(place in the listed order) replaces `alphabetical_position`;
`Session::group_color`, `group_markers`, the swatches of the Groups list
and the colors given to custom plots use it. Places are among all groups
of the field, ticked or not, so unticking still changes nothing; a color
chosen for a group stays with it. Tests:
`a_group_has_the_marker_and_color_of_its_place_in_the_list` (session),
`a_group_has_the_shape_and_color_of_its_place_in_the_list` and
`groups_are_put_in_order_by_dragging` (ui), metadata.rs. Docs:
main_window.rst, plots.rst, CHANGES_FROM_PYTHON row 142 (and 87),
NEW_FEATURES (groups in any order).

Before that:

**Idle (2026-12-09, main checkout, rust-port): short names for the
panels — done, checks pass (fmt, clippy on both targets, 1,248 tests,
Sphinx); committed and pushed with the assistant-panels change below,
Windows zip rebuilt from it.** Asked: "Rename the
Profile and groups panel to Data. Rename Configure plot to Plot. Rename
the Results table to Results, and do the same for all other tables." Done:
`Frame::title` gives Data, Statistics, Plot, Features, Metadata, Profile,
Results, Community, ANCOM (tabs and View menu); shortcut descriptions,
messages and hover text say "the Data panel", "the Plot panel", "the
Metadata panel"; the buttons that open tables keep their labels (Profile
table, Metadata table, Results table, Community table). Tests: five ui
tests updated (`box_beside` now takes the label with the box in its row,
since a tab can share a label's text), `the_panels_have_short_names`
(layout.rs). Docs: every page of docs/site that named the panels; 14 GUI
screenshots in docs/site/images replaced from the STAMP_SCREENSHOTS run
(gui_ancom from ancom_table.png, gui_metadata_table from
metadata_table.png, gui_profile_table from profile_table.png,
gui_plot_selector from plot_selector_open.png, gui_design from
adjusted_odds_ratios.png, gui_custom_plot from custom_plot.png, the rest
by their own names); CHANGES_FROM_PYTHON row 141; NEW_FEATURES (Movable
frames). Open: the plot's own tab (seen only when another panel is tabbed
with the plot) is also titled "Plot".

Before that:

**Idle (2026-12-09, main checkout, rust-port): a panel for each
assistant, its two buttons at the right beneath the terminal — done,
checks pass (1,247 tests); committed and pushed with the panel names
above.** Asked: "Right
now, there is a panel called Assistant that can contain OpenCode, Claude,
etc. I want OpenCode, Claude, and Antigravity to be panels. These panels
should have the terminal at the top and then two buttons at the bottom:
Separate terminal and Restart." Done: `layout::Frame` has `OpenCode`,
`ClaudeCode` and `Antigravity` (titles: the programs' names, "OpenCode",
"Claude Code", "Google Antigravity"; `Frame::ASSISTANTS`), tabbed together
on the right in the default layout (`LAYOUT_VERSION` 10, so a remembered
arrangement is replaced by the default once). `assistant::State` holds
`panels: [Panel; 3]` (a terminal and whether shown) in place of `tabs`,
`active` and `show_terminal`; `window::panel(app, ui, agent)` draws the
terminal with "Separate terminal" and "Restart" beneath it (and "X has
ended" beside them); the bar above the terminal (tab names, title, Hide)
is gone. Separate terminal closes the panel only once the outside start
succeeded. `Terminal::forget_focus` before the frames are drawn, so a
terminal behind another tab does not keep STAMP's shortcuts off.
`StampApp::assistant_panels()` replaces `assistant_tabs()`. Test:
`each_assistant_has_a_panel_of_its_own` (tests/assistant.rs). Docs:
assistant.rst, main_window.rst, NEW_FEATURES, CHANGES_FROM_PYTHON row 63.

Before that:

**Idle (2026-12-09, main checkout, rust-port): rarefaction curves by
number of samples without counts; level on the y-axis; truncation greyed
without counts — done, checks pass (fmt, clippy on both targets, 1,247
tests, Sphinx); committed and pushed, Windows zip rebuilt from it.** Asked later: "what does this do if samples don't have sequence
counts and instead indicate relative proportions? ... this setting needs to
be effectively disabled if there is no sequence count data." Done for
that: `truncate_to_smallest` is ignored when `!Data::counted`
(`plot_by_samples`; `refusal` no longer refuses it, `NOT_COUNTS_TO_TRUNCATE`
removed); `Session::holds_counts()` (found once as the profile is set,
carried by `snapshot`) feeds `plot_config::Context::fractional`, which
greys the tick box and shows it unticked, with hover text saying why (the
saved choice is kept); `check_hint` hints now show on disabled controls.
Tests updated: the plot unit test and the ui test (greyed box does
nothing on enterotypes; live box lowers the curves on coal). Docs:
plots.rst, NEW_FEATURES. First asked: "For the Rarefaction curves, it is
strictly necessary that there be count data? This doesn't seem necessary
for the 'Each group, by number of samples'. When this is the setting, what
does 'Truncate to the smallest sample' setting do? In this setting, the
y-axis should reflect what the feature is: 'Expected features (<profile
level>)'." Done: `rarefaction::Data` has `counted` (false for a profile of
fractional values: each feature a sample has counts once) and
`profile_level`; `Data::refusal(options)` says why curves cannot be drawn
(against sequences: `NOT_COUNTS`, or `NOT_COUNTS_BUT_SAMPLES` where a
group has two samples); `plot` shows it as the figure's message and the
CLI as an error. The y-axis of all three kinds of curve reads "Expected
features (Level)" (was "Expected number of features"). The truncation tick
box has hover text saying what it does for the curves shown. Tests:
`fractional_profiles_give_only_curves_by_number_of_samples` (plot),
`curves_by_number_of_samples_need_no_counts` (ui), cli.rs. Docs:
plots.rst (rarefaction), command_line.rst, NEW_FEATURES (rarefaction
entry), figures `mg_rarefaction.png` and `mg_rarefaction_accumulated.png`
regenerated (coal, `--field Environment --profile-level Genus
--plot-dpi 110`).

Before that:

**Idle (2026-12-09, main checkout, rust-port): the alpha diversity
plot's notes as one setting — done, checks pass (fmt, clippy on both
targets, 1,246 tests, Sphinx); committed and pushed, Windows zip rebuilt
from it.** Asked: "For the Alpha diversity plot, 'Titles and p-values'
and 'Show p-value' settings should be removed and replaced with a single
'Notes above the plot' setting analogous to the Ordination plot." Done:
Configure plot of the alpha diversity plot has
`rows.font_check("Notes above the plot", show_p_value, title_font_size)`
under Font sizes and no "Show p-value" under Significance (the brackets
stay there); `community_plots::alpha_plot` leaves out the rarefying note
as well as the p-value when `show_p_value` is off. The same two settings
of the distance box plot (and the box plots of features) are unchanged:
not asked. Tests: the rarefied case of the alpha plot's unit test,
`alpha_diversity_notes_have_one_setting` (ui). Docs: plots.rst (alpha),
NEW_FEATURES (font-size tick boxes entry). No default changed.

Before that:

**Idle (2026-12-09, main checkout, rust-port): three changes — done,
checks pass (fmt, clippy on both targets, 1,245 tests, Sphinx); committed
together and pushed, Windows zip rebuilt from it.**
(1) Composition bar plot, asked: "needs more white space for the Legend
when set to 'Right of plot' since it nearly touches the 100." With
horizontal bars the last number of the value axis is centred on the
plot's edge, so half of it is beyond the plot; the list right of the plot
now starts that half-width further out (`right_gap` in
`composition.rs`; test
`the_list_right_of_sideways_bars_is_clear_of_the_axis`). Upright bars are
unchanged. (2) The Metadata table's rule by sample name, below. (3) The
map's two legends, further below (its own checks passed: 1,243 tests).

**The Metadata table's rule by sample name — done.** Asked: "The Metadata table should support
searching by 'Sample'. It seems like this was removed from the 'all
samples where' drop-down box." It was never there (v2 listed the fields
only, and so did the port from its first version). Done: the list of
fields starts with *Sample* (`SAMPLE_COLUMN`, also the table's first
heading); `MetadataFilterUi::sample` (serde default false) says the rule
is about the names; the values are then the sample names, in name order;
`Session::samples_named(relation, value)`; metadata without fields has
*Sample* only. Tests: `samples_are_switched_off_by_their_metadata`
(session), `metadata_table_selects_samples_by_name` (ui). Docs:
main_window.rst, NEW_FEATURES (Window), CHANGES 140.

Before that, in the same working tree:

**The map's two legends placed independently — done.** Asked: "Allow the 'Color by' and 'Samples at site' legends be
placed independently. Remove the label from the 'Color by' Legend, e.g.
'Ecosystem'. Simplify 'Samples at site' to 'Samples'." Done:
`map_plot::Options::size_legend_position` (default right, as
`legend_position`); `marks` returns `Legends { markers, sizes }` and
`legend_blocks` makes one block when both are in the same place (as
before) or one each; the layout takes room on each side, above and
beneath, and places in-map legends fixed ones first, then "best" (which
falls back to right of the map for that legend only). No heading over the
groups or a field's categories (a color scale keeps its label, shapes
their field's name); "Samples at site" is "Samples". Configure plot:
*Legend position* has *Colors and shapes* and *Sizes* (greyed when the
markers are one size). Tests: `the_two_legends_are_placed_independently`
(plot), `map_legends_have_a_position_each` (ui), cli.rs map test updated.
Docs: plots.rst (map), `images/mg_map.png` regenerated, NEW_FEATURES (map
entry). No existing default changed, so `DEFAULTS_VERSION` stays; a
remembered legend position now applies to the colors and shapes only.

Before that:

**Idle (2026-12-09, main checkout, rust-port): a tick box for the
map's notes — done, checks pass (fmt, clippy on both targets, 1,241
tests, Sphinx); committed and pushed, Windows zip rebuilt from it.** Asked: "The
'Notes above the map' setting for the 'Map of sample locations' should
have a checkbox to disable it analogous to how plot notes are handled in
the Ordination plot." Done: `map_plot::Options::show_notes` (default
true; the notes are dropped and no room is kept for them);
`plot_config.rs` uses `rows.font_check("Notes above the map", ...)`.
Tests: `map_plot::tests` (the outside-the-area case) and
`map_notes_are_hidden_by_their_tick_box` (ui). Docs: plots.rst (map),
NEW_FEATURES (the font-size tick boxes entry). No default changed, so
`DEFAULTS_VERSION` stays.

Before that:

**Idle (2026-12-09, main checkout, rust-port): search in long
drop-down lists — done, checks pass (fmt, clippy on both targets, 1,240
tests, Sphinx); committed and pushed, Windows zip rebuilt from it.** Asked: "add search to the shared drop-down. This should
include the drop-downs in the different tables such as the Metadata
table." Done: new `crates/stamp-gui/src/drop_down.rs` (`show`,
`show_with`, `matching`, `SEARCH_FROM` = 10): a list of more than ten
choices opens with a Search box (focus on open; contains, any case,
names starting with the text first; Enter takes the first; opens scrolled
to the current choice; constant height while open because an egui pop-up
cannot grow after it opens; only rows in view drawn). Used by
`choose_grouped` (so `choose` and every table bar, Highlight, Configure
plot rows), `choose_allowed`, `adjust_for_control` (Enter ticks; Clear
always shown, greyed when nothing ticked), `plot_config::feature_choice`,
and the Assistant's `pick`/`pick_named` (replacing `pick_searching` and
two bare combo boxes). Tests: `drop_down::tests`,
`a_long_drop_down_list_is_searched_by_typing`,
`table_and_tick_lists_are_searched_by_typing` (ui). Docs: main_window.rst,
analyses.rst, NEW_FEATURES (Window), CHANGES 139. Two older ui tests
updated for the new behaviour (`numeric_fields_are_listed_alphabetically`:
a long list opens at the current choice;
`legend_positions_say_whether_they_are_in_the_plot`: 13 positions, so
searched, and the list may open above the box).

**Idle (2026-12-08, main checkout, rust-port): a group keeps its marker
shape when groups are unticked or reordered — done, checks pass (fmt,
clippy on both targets, 1,237 tests, Sphinx); committed and pushed.** Asked ("Yes, fix shapes"
after "How are shapes determined for Groups?"). Done:
`Session::group_markers` (by `Groups::alphabetical_position`, as colors;
names that are no group take the next free shape); `group_markers` on
`ordination_plot::Data`, `correlation_plot::Data`, `Community`,
`PairGroups` (empty = by place, so the CLI and tests are unchanged);
ordination colored by something else uses the groups' own markers when
distinct. Tests: `groups_keep_the_markers_they_are_given` (stamp-plot),
`a_group_keeps_its_marker_when_groups_are_left_out_or_moved` (session),
`a_group_keeps_its_shape_when_groups_are_unticked_or_moved` (ui).
plots.rst, main_window.rst, CHANGES 138 (87 amended). Also asked, as a
question only: recommend more shapes than the six of `Marker::for_group`
whose color stays clear — the user chose eleven ("Yes, eleven shapes"):
`Marker::TriangleLeft`/`TriangleRight` added, `Marker::ALL` is twelve
(pentagon last, for Shape by), `Marker::FOR_GROUPS` = 11 (coprime with
palette sizes 20, 18, 12, 9, 8; NOT with Pastel's 11 — told the user).
plots.rst, command_line.rst, NEW_FEATURES (twelve shapes), CHANGES 138.
Checks pass after this too (fmt, clippy on both targets, 1,237 tests,
Sphinx); glacier PCoA by Country (eleven groups) rendered and looked at.
Committed and pushed with the fix; Windows zip rebuilt from it.

**Idle (2026-12-08, main checkout, rust-port): compact legends for
publication-size figures — done, checks pass (fmt, clippy on both targets,
1,234 tests, Sphinx); committed and pushed with the entries below.** Asked: less white space between legend
entries, between mark and text, and between an outside legend and the
plot; more columns (fewer rows) above/below without making the plot
wider. Done: shared measures in `axes.rs` (`LEGEND_MARK` 10 [was 14],
`LEGEND_MARK_GAP` 3 [5], `LEGEND_COLUMN_GAP` 10 [16], `legend_line` font+2
[+4/+3], `LEGEND_OUTSIDE_GAP` 4) used by every legend (axes, composition,
ordination_style, multi_box, heatmap, group_heatmap); `outside_block`
places the legend 4 pt from `drawn_bounds` and grows the figure only as
needed; `outside_legend` rows fit the figure's width, not the plot's;
composition list columns per-column widths (`legend_grid`); map and
ordination field legends above/below use `legend_flow` (sections side by
side, long section in columns under its title); gaps beside the plot 8 pt
(were 12-14.4). Tests added in axes, ordination_style, composition; small
figures (3.5 in) rendered and looked at. plots.rst, NEW_FEATURES, CHANGES
137. NOT done: the docs figures with legends are not regenerated
(spacing differs slightly from the build).

**Idle (2026-12-08, main checkout, rust-port): three changes done, checks
pass (fmt, clippy on both targets, 1,231 tests, Sphinx); committed and pushed:
"Label angle" always in the Styling group (this entry); the distance
heatmap's legend also drawn for the heatmap of groups ("Every pair of
groups (mean)"; docs figure mg_distance_heatmap_groups.png regenerated);
and the two distance heatmap entries below. Also: the ui test
`several_rows_can_be_selected_and_are_marked_in_the_plots` now settles
before reading the redrawn ordination plot (it failed now and then on a
busy machine). Seen once and not repeated: assistant test
`the_claude_code_panel_runs_a_terminal` lost the command typed after
Ctrl+C in a full run (passes alone and in the next full run); not looked
into.** Asked: "The 'Label angle' setting should always be
in the Styling group box for all plots." Done in `plot_config.rs`: moved
from Boxes (box plot, alpha diversity, distance box: `Rows::box_angle`,
the last two gain a Styling group) and from Figure elements (sample
dendrogram, distance heatmap, which gains a Styling group); the bar,
profile bar, composition, heatmap and group heatmap plots already had it
there. `Rows::angle` asserts under `cfg(test)` that its group is Styling,
so `every_plot_has_settings_and_can_be_reset` fails if it is put
elsewhere. plots.rst, NEW_FEATURES.

**Idle (2026-12-08, main checkout, rust-port): distance heatmap — "Show
group colors" under Figure elements — done, checks pass (fmt, clippy on
both targets, 1,231 tests, Sphinx); committed and pushed.** Asked: a Figure elements
option to turn the group color rectangles at the leaves of the
dendrograms on or off. Done: `Options::show_group_colors` (default true;
off = no strips, no legend, cells take the room), Configure plot check,
tests `the_strips_of_group_colors_can_be_hidden` (stamp-plot) and ui
`distance_heatmap_group_colors_can_be_hidden`, plots.rst, NEW_FEATURES.

**Idle (2026-12-08, main checkout, rust-port): distance heatmap — legend
position for the legend of the groups — done, checks pass (fmt, clippy on
both targets, 1,229 tests, Sphinx); committed and pushed.** Asked: "The Distance
heatmap needs to have options on where the Groups legend goes." Done:
`distance_heatmap::Options::legend: LegendPosition` (default Best) in place
of `show_legend`; outside positions sit next to what is drawn (Right and
Below use room the square plot leaves, the figure growing only if needed);
in the plot = trees + cells, the corner between the trees clear, other
places on a white box; Best = that corner if the legend fits, else Below
(the look before). Configure plot: the "Legend position" group replaces
"Show legend of groups". Tests: `the_legend_of_groups_goes_where_asked`
(stamp-plot), ui `distance_heatmap_legend_position`; plots.rst,
NEW_FEATURES; docs figure mg_distance_heatmap.png regenerated (legend
nearer the color bar). Rendered positions looked at. The command line has no flag for it (`--plot-legend` is the
extended error bar plot's only).

**Idle (2026-12-08, main checkout, rust-port, forked session): the
assistant's MCP tools — plot catalogue, option schema, distances — done,
checks pass (fmt, clippy on both targets, 1,227 tests, Sphinx); committed
and pushed.** Asked
(after the review in `MCP_ASSESSMENT.md`, untracked): implement its first
group and the option schema, and return the distance between all pairs of
samples. Done: `assistant/catalogue.rs` (what each
plot shows, its forms with their options, the names people use);
`assistant/options.rs` (what each option takes, found by probing the
settings with serde; loose values read as written; merge with errors that
say what is taken); `tools.rs` (`list_plots`, `get_plot_options`,
`show_plot` rewritten; new `get_distances`; INSTRUCTIONS);
`plots::sample_distances` + `community_key`; `Session::community_samples`;
tests in `tools.rs`, `options.rs`, `catalogue.rs`, `tests/assistant.rs`
(`forms_of_plots_are_listed_and_shown_by_name`,
`plot_options_list_their_choices_and_are_read_loosely`,
`distances_between_samples_are_returned`); `docs/site/assistant.rst`,
`NEW_FEATURES.md`. Not part of this: assessment items B, C (except
distances), D. Other sessions' uncommitted edits are in `plot_config.rs`,
`tests/ui.rs`, `distance_heatmap.rs`, `plots.rst`.

**Idle (2026-12-08, main checkout, rust-port, forked session): Label angle
for the box plots (features, alpha diversity, distance box), the distance
heatmap and the sample dendrogram; the dendrogram sizes names along the
bottom from the figure's width; the distance heatmap lost its grid-line
checkboxes — done, committed and pushed.** `LabelRotation::Angle` (axes.rs);
`label_angle` in `BoxOptions`, `distance_heatmap::Options`,
`dendrogram_plot::Options`; GUI controls; tests
`names_beneath_the_*_take_the_angle_chosen`,
`names_along_the_bottom_are_sized_by_the_width`. No CLI option. Committed
from a clean worktree, as other sessions' uncommitted work shares the same
files.

**Idle (2026-12-08, forked session, main checkout, rust-port): Assistant
terminal copy/paste — done, checks pass (fmt, clippy on both targets,
1,215 tests, Sphinx), committed alone (only these files and hunks) and
pushed.** Asked: a right-click menu (Copy, Paste)
and keeping the selected text when the mouse is released. Done:
`assistant/terminal.rs` (`kept`, `text_to_copy`, `context_menu`, selection
by the left button only), `headless.rs` (`copied`, `pastes_asked`,
`right_click`, `drag`), tests `a_selection_written_over_can_still_be_copied`
and `tests/terminal.rs` (unix), assistant.rst, NEW_FEATURES.

**Idle (2026-12-08, main checkout, rust-port, forked session): review of
what the assistant's MCP tools expose compared with STAMP — done; a
review only, no code changed, nothing to commit.** Asked: why an
assistant does not find the violin and box-and-whisker plots; compare the
MCP with STAMP's plots and Configure plot settings; list additions and
improvements. Result: `MCP_ASSESSMENT.md` (untracked, not to be
committed), items A1-A8, B1-B8, C1-C5, D1-D6 with a suggested order. None
of the recommendations is implemented.

**Idle (2026-12-08, main checkout, rust-port, forked session):
color scale range — Full (distance heatmap: 0 to the measure's bound, 1
for Bray-Curtis) / Smallest to largest / custom limits — done and
committed, not pushed.** Done: `Distance::upper_bound`; `ColorRange`,
`color_scale_ends` (axes.rs); distance heatmap, heatmap, group heatmap,
co-occurrence matrix (`color_range`, `color_limits`); ordination and map
`color_limits` (`ValueScale::new`); Configure plot rows
`Rows::color_range` ("Color scale range:", "Custom color limits:"); CLI
`--color-range`, `--color-limits`; unit tests; plots.rst,
command_line.rst, CHANGES 136, NEW_FEATURES. Committed alone (only these
hunks; the staged tree passed fmt, clippy, tests and Sphinx on its own).

**Idle (2026-12-08, main checkout, rust-port, forked session): distance
heatmap — "Notes above the plot" and the color bar above, below, left or
right — done, checks pass (fmt, clippy on both targets, 1,227 tests,
Sphinx; the ordination ui test that failed once earlier passed in the full
run); committed and pushed, and the Windows zip rebuilt from it.** Done: `distance_heatmap::Options` `show_notes`,
`note_font_size`, `color_scale_position: ScalePosition` (Above, Below
[default], Left, Right; names = the legend positions'); upright bar
`upright_bar`/`upright_bar_width` (label written upwards on the outer
side); color-scale values computed before the layout; Configure plot
(Colors: "Color bar position:"; Font sizes: "Notes above the plot");
tests `the_note_above_the_plot_can_be_hidden`,
`the_color_bar_goes_on_any_side`, ui
`distance_heatmap_notes_and_color_bar_side`; plots.rst, NEW_FEATURES.
Other sessions' edits share these files (distance_heatmap.rs,
plot_config.rs, ui.rs).

**Idle (2026-12-08, main checkout, rust-port, forked session):
ladderized trees — done, checks pass (fmt, clippy on both targets, all
tests, Sphinx); committed (80cc150) and pushed.** Asked: every hierarchical tree shown or used for
layout ladderized. Done: `from_condensed` (stamp-core `stats/cluster.rs`)
puts the smaller cluster of each merge on the left (ties: as joined), =
SciPy `dendrogram(count_sort="ascending")`; test `trees_are_ladderized`;
`tests/reference/cases_python.py` leaves now count_sort ascending,
`values/python.json.gz` regenerated (`pixi run python cases_python.py
core`; only leaves changed); docs figures regenerated where the command
reproduces the committed figure exactly (mg_dendrogram, mg_distance_heatmap,
mg_group_heatmap [--unclassified retain], glacier_group_heatmap,
co_occurrence [--unclassified retain]); mg_heatmap and mg_composition not
reproducible, left; plots.rst `ladderized-trees`; CHANGES 135. Not committed; the legend and label-angle work share the checkout.

**Idle (2026-12-08, main checkout, rust-port; forked session): sample
dendrogram — one "Show grid lines" switch and "Notes above the plot" —
done, checks pass (fmt, clippy on both targets, 1,204 tests, Sphinx, with
every session's edits in the checkout); committed with the legend
positions below and pushed.** Done: `PlotSettings::one_grid_switch`/`grids` (plots.rs; the one
switch is stored as the vertical one and drawn both ways), the Configure
plot label (plot_config.rs `Dialog::one_grid`); dendrogram `Options::
show_notes`/`note_font_size` (dendrogram_plot.rs) with the Font sizes row;
tests `the_note_above_the_plot_can_be_hidden`, ui
`dendrogram_has_one_grid_switch`, plot_config grid test; plots.rst,
NEW_FEATURES. Other sessions are editing
dendrogram_plot.rs, multi_box.rs, distance_heatmap.rs, feature_plots.rs and
the wizard in this checkout at the same time (label angles); build with a
private CARGO_TARGET_DIR.

**Idle (2026-12-08, main checkout, rust-port, forked session): analysis
wizard — the PCoA recommendation also lists the Sample dendrogram and the
Distance heatmap under "Plots to look at" — done, committed as 74b0aa0
(wizard.rs and wizard.rst only) and pushed.** Changed
`crates/stamp-gui/src/wizard.rs` (plots of the community recommendation;
the wizard test checks all four) and `docs/site/wizard.rst`. Wizard tests,
fmt and clippy pass; the full checks were not run, because the legend work
below is unfinished in the same checkout.

**Earlier, idle (2026-12-08, main checkout, rust-port): legend positions named
in/outside the plot, every position on every plot with a legend position —
done, checks pass (fmt, clippy on both targets, 1,199 tests, Sphinx);
committed with the sample dendrogram's switches above and pushed.** Another session's uncommitted edits (multi_box.rs,
distance_heatmap.rs, feature_plots.rs, wizard.rs, wizard.rst) are in the
checkout and are not part of this task. Done: `LegendPosition` (axes.rs) gains Left/Right (outside,
`outside_block` grows the figure), names "Above plot" ... "Upper right in
plot", ALL outside first; serde aliases UpperCenter/LowerCenter ->
Above/Below; composition and map `Legend` = LegendPosition (in-plot on a
white box via `block_place`/`legend_backdrop`, Best falls back to Right by
redrawing); ordination field legend placed anywhere (Right keeps reserved
room); EEB uses the shared legend (in-plot frame = CI panel); GUI
plot_config uses one `legend()` list; CLI `--plot-legend` new values
(upper-center/lower-center aliases); tests (axes, composition, map,
ordination, EEB, ui `legend_positions_say_whether_they_are_in_the_plot`);
docs plots.rst, command_line.rst, example (now `--plot-legend below`, image
regenerated), CHANGES 134, NEW_FEATURES.

**Earlier, idle (2026-12-08, main checkout, rust-port): group palette — done,
checks pass (fmt, clippy on both targets, 1,196 tests, Sphinx),
committed (7184eb9) and pushed.**
Asked: a Palette option in the Groups section for the colors of the
groups; changing a group's color switches it to Custom. Done:
`GroupPalette` (`stamp-plot/src/axes.rs`: Standard = GROUP_COLORS, plus the
composition feature palettes Classic..Color-blind safe); session
`group_palette` (`group_palette()` is None = Custom while any color is
chosen; `set_group_palette` clears chosen colors; kept on a new group
field), in undo snapshot and SessionState (`#[serde(default)]`); GUI
`group_palette_row` in app.rs; tests `groups_are_colored_from_the_palette`,
ui `group_palette_can_be_chosen`; main_window.rst, plots.rst anchor,
NEW_FEATURES. ui `groups_are_put_in_order_by_dragging` now finds the
rows by their text (the Palette row moved them down).

**Earlier, idle (2026-12-08, main checkout, rust-port): composition bar plot
legend order and group sizes — done, checks pass (fmt, clippy on both
targets, 1,194 tests, Sphinx), committed and pushed; Windows zip rebuilt.** Asked: (1) with Horizontal bars, reverse the
legend (most abundant at the top, Unclassified at the bottom); (2) a setting
to show each group's number of samples with "Each group (mean)". Done:
`draw_legend(.., upright, ..)` in
`stamp-plot/src/composition.rs`; `Options::show_counts` ("A (n=2)" after a
group bar's name), GUI "Show number of samples" under Bars (enabled for
group bars only); no CLI option (the CLI draws bars of samples only);
tests `the_legend_follows_the_direction_of_the_bars`,
`group_bars_can_show_their_number_of_samples`, ui
`volcano_and_composition_plots` (screenshot `composition_horizontal`);
plots.rst, NEW_FEATURES.

**Earlier, idle (2026-12-08, main checkout, rust-port): p-value under the title
in small plots — done, checks pass (fmt, clippy on both targets, 1,192
tests, Sphinx), committed and pushed.** Asked: titles and p-values overlap in small plots (3"x3");
put the p-value under the title then. Checked every plot at 3x3: only the
single box plot and the distance box plot (both `multi_box.rs`, title
centred, p-value in the corner) overlapped. Done:
`stacked` in `multi_box::plot` (title width + p width collide → p-value
centred under the title, frame moved down if needed; `TITLE_GAP`), test
`the_p_value_goes_under_a_title_it_would_run_into`, plots.rst sentence.

**Earlier, idle (2026-12-08, main checkout, rust-port): fitted lines on top of
the points — done, checks pass (fmt, clippy on both targets, 1,191 tests,
Sphinx), committed and pushed.** Asked: best-fit lines (as in the Mantel plot) drawn over all
sample points. Done: `correlation_plot.rs` keeps the
line's pieces and draws them after the points (band still beneath), which
covers the correlation scatter, the Mantel plot and the co-occurrence
scatter; test `the_line_lies_on_top_of_the_points`; plots.rst sentence.

**Earlier, idle (2026-12-08, main checkout, rust-port): drop-down lists of names
in alphabetical order — done, checks pass (fmt, clippy on both targets,
1,190 tests, Sphinx), committed and pushed.** Asked: the Correlation "Numeric field" list, and
every combo box, alphabetical. Done: `name_order` /
`alphabetical` in `stamp-gui/src/app.rs` (case-insensitive, numbers by
value), applied to every list of data names (fields, values, groups,
samples, features, BIOM fields) in app.rs, wizard_ui.rs, wizard.rs and the
plot_config Context; fixed lists (tests, levels, orders) unchanged; tests
`numeric_fields_are_listed_alphabetically`, `names_are_ordered_alphabetically`
(ui.rs); docs main_window.rst; CHANGES_FROM_PYTHON #133.

**Earlier, idle (2026-12-07): distance heatmap, and Heatmap + Group heatmap merged
— done, checks pass (fmt, clippy on both targets, 1,188 tests, Sphinx),
committed with the sample dendrogram and pushed (rust-port).** Asked ("Both"): a Distance heatmap under Community, and one
Heatmap with Columns: Samples / Groups. Done:
`stamp-plot/src/distance_heatmap.rs`; GUI `PlotKind::DistanceHeatmap` +
config; the merge (plots.rs `HeatmapColumns`, `heatmap_kind`, `listed`,
`is_offered`; app.rs `plot_kind`/`set_plot_kind`, old sessions' group
heatmap opens as Heatmap with Columns Groups); mesh painting of long rect
runs in figure_painter.rs; CLI `distance-heatmap`,
`--distance-heatmap-groups`, `--distance-heatmap-by-group`,
`--heatmap-columns` (`group-heatmap` kept, hidden); tests in ui.rs and
cli.rs; docs (plots.rst merged Heatmap section + Distance heatmap with
`images/mg_distance_heatmap*.png`, command_line.rst, faq, input_files,
main_window, glacier example), NEW_FEATURES. A row/column swap of the
heatmap was not done (both layouts would need redoing).

**Earlier (2026-12-07): sample dendrogram plot done,
checks pass (fmt, clippy on both targets, 1,183 tests, Sphinx), committed
and pushed with the distance heatmap.**
Asked: add a sample dendrogram, and give an opinion on merging Heatmap
and Group heatmap (axes Feature/Group/Sample) or adding a Distance heatmap
(answer only; nothing to build until decided). Done: `cluster_distances` in `stamp-core/src/stats/cluster.rs` with
SciPy cases (`cluster_distance_cases` in `tests/reference/cases_python.py`,
`values/python.json.gz` regenerated: 8 cases added, none changed;
`hierarchical_clustering_of_distances` in `reference_python.rs`);
`stamp-plot/src/dendrogram_plot.rs`; GUI `PlotKind::Dendrogram` ("Sample
dendrogram", community group, shares the distance box plot's cached
distances), Configure plot, assistant list; CLI `--plot-type dendrogram`,
`--dendrogram-linkage`, `--dendrogram-vertical`; docs (plots.rst with
`images/mg_dendrogram.png`, command_line.rst, main_window.rst),
NEW_FEATURES, reference README; GUI test in `community_plots_for_groups`
(screenshot `sample_dendrogram`), CLI test in `cli.rs`; the dendrogram
counts as a plot that shows samples (Highlight by group or metadata).

**Idle (2026-12-07): example metadata column SO4_ug_l renamed SO4_mg_l
(glacier-fed project session); done, workspace tests pass (1,177),
committed.** Asked by Donovan: the sulphate
values are mg/l (the major ions in the same BioSample records predict the
measured conductivity only as mg/l). Changed
`examples/GlacierFedStreams/glacier_streams.metadata.tsv` (header only,
copied from the project's `globdb/example/`) and its `readme.txt`. No code
or reference value uses the column.

**Earlier, idle (2026-12-06): benchmark fixes 2, 5, 6 and idea 1 (bootstrap from
nonzero values) done, committed (2b681f0) and pushed (main checkout, rust-port).** Asked: (2) run the NMDS starts on several cores
with the same layout, (5) check a PNG's size before rendering the SVG,
(6) handle samples with no sequences in --rarefy and CCA; then present
ideas 1, 3 and 4 of BENCHMARK_2026-12-06.md in detail. Done: NmdsRun runs
up to one start per thread, each given up against settled earlier starts,
settled in order (diversity.rs NmdsStart/settle/layout_at,
parallel::for_each_mut; byte-identical SVG at 1 and 4 threads, 18.8 s ->
6.9 s); export::to_png checks the size first (1.45 GB -> 150 MB); rarefy
depth is the smallest non-empty sample, CommunityTable::empty_samples,
community_plots::rarefied_note, CommunityResults.empty_samples; CCA leaves
out empty samples (fit_cca, with_left_out, NaN positions skipped by
plot_ordination). Tests added; docs statistics/analyses/command_line,
NEW_FEATURES. fmt (my files), clippy Linux and Windows, workspace tests (1174 pass; the
one failure, highlight_controls_share_the_zoom_row_when_they_fit, is the
other session's unfinished test) and Sphinx pass. Ideas 1, 3, 4 presented
to the user. Another session (Highlight controls
layout spacing) has its own uncommitted edits in app.rs and ui.rs; my
app.rs change is only community_summary_lines. Previous task (group order
"As in Groups list") was committed and pushed as 2d32efc.
Idea 1 (asked 2026-12-06): two_group.rs Resample (binomial count of draws
landing on nonzero values, then draws among them), used by bootstrap_ci and
the paired bootstrap; White skips the bootstrap of sparse features (its
result was discarded). Tests the_binomial_draws_have_their_probabilities,
bootstrap_means_drawn_from_the_values_that_are_not_zero_are_exact; stamp-core
tests pass; glacier: only CI columns change, as much as a seed change;
Mann-Whitney OTU 65 -> 4.1 s. Docs: statistics.rst, CHANGES #132,
NEW_FEATURES. fmt, clippy (Linux, Windows), workspace tests (1177, 0
failed) and Sphinx pass. Committed ("NMDS starts on several cores;
bootstrap from nonzero values; ..."), not pushed.

**Idle (2026-12-06): sparse profiles (branch sparse-profiles, merged
into rust-port).** Asked: store profiles sparsely (the glacier-fed dataset,
540 x 46,529 OTUs, is 99.6% zeros), then list the remaining
recommendations. Done: `Counts` (stamp-core/src/counts.rs:
nonzero values only, reads like the dense vector, sums bit-identical) for
profile-tree leaves and features; profile building and reordering; the
community table (`abundances: Vec<Counts>`, `dense_abundances()` for CCA)
and DistanceRun (`of_counts`; Euclidean keeps the four running sums);
`percentages` scatters the nonzeros; composition `values: Vec<Counts>`
(by_group, in_counts, reordered, Other, clustering), rank abundance and
shared features walk the nonzeros; rarefaction `Sample` has `counts` and
`features` of the nonzeros only, and the accumulation curve skips
features no member has; the GUI profile table keeps `Counts` rows. Tests:
Counts unit tests, sparse_distances_are_the_dense_ones_to_the_bit; the
golden and reference tests pass unchanged. Bench (540 x 46,529, loaded
machine): OTU profile 290 -> 65 ms, clone 203 -> 49, community table 215
-> 3.5, rarefied 662 -> 6.6, Bray-Curtis 179 -> 24, composition data 351
-> 17, rarefaction accumulated 4.2 s -> 1.1 s, peak RSS 1.12 GB -> 145 MB.
NEW_FEATURES and CLAUDE.md updated. fmt, clippy (Linux, Windows) and the
workspace tests (1156) pass. Committed and merged into rust-port, not
pushed. Remaining ideas (not started): faster reading (1.7 s), profiles
shared between plots, drawn plots kept between frames, community tests
only when shown, ANCOM's first frame, the adaptive plot wait, the
by-number-of-samples rarefaction curve on several cores.

**Idle (2026-12-06, session "Glacier dataset plot complexity"): points
on top of one another drawn as one.** Asked: in point plots, markers
within 1/2 pt of each other (and drawn alike) become one marker, on
screen and in PNG, SVG and PDF; the tooltip says how many features (or
pairs of samples) it stands for. Done: `stamp-plot/src/merge.rs` (`Dot`,
`groups`, `draw`, `distinct_segments`, `count_text`); used by volcano,
ANCOM, scatter (also its spread lines), prevalence-abundance, multiple
comparison (whose points gained tooltips) and Mantel
(`correlation_plot::plot_pairs`; points of one sample are never merged).
Merged opacity is that of the stack; highlighted features keep their own
point; a merged point's item is its first feature. Measured on the globdb
OTUs: volcano 46,583 shapes -> 86-685, Mantel 142,355 -> 8,455. Tests:
merge.rs unit tests, `features_on_top_of_one_another_are_drawn_as_one`,
Mantel and multiple-comparison tests updated; GUI tests that counted a
region per feature count what merged points stand for (`items_drawn`,
`draws_item` in tests/ui.rs). Docs: plots.rst,
NEW_FEATURES.md. fmt, clippy (Linux, Windows), workspace tests and
Sphinx pass. Committed on rust-port.

**Idle (2026-12-06): analyses on several cores (branch
claude/youthful-spence-aaa541).** Asked: run the long analyses on several
cores with results independent of the thread count. Done:
stats/parallel.rs (Streams: a ChaCha8 key drawn once, stream i per feature
or permutation; in_chunks/extend_in_chunks/map; thread_pool, with_pool);
SampleRun, GroupRun, MultiGroupRun, CorrelationRun, White's test,
PermutationRun, PairwiseRun (through it), MantelRun, ModelRun, the db-RDA
and CCA tests, DistanceRun and alpha_values run in parallel, pausing between
chunks. CLI `--threads`/`-t`; GUI Preferences > Threads (jobs.rs: per
spawning thread, pools shared per count). Tests: tests/threads.rs (1 vs 2,
3, 8 threads, every analysis), parallel::tests, jobs test; resumable tests
on one thread; CLI seed test uses seed 3; the slow-plot GUI test runs on one
thread. Docs: CHANGES #131 (with timings), NEW_FEATURES, command_line,
main_window, statistics.rst; CLAUDE.md and lib.rs rules. fmt, clippy
(Linux, Windows), workspace tests (1144) and Sphinx -W pass. Committed on
the branch, not pushed. Follow-ups not done: reading the profile (2 s) and
writing wide tables (2.4 s) are single-threaded; rarefying is sequential.

**Idle (2026-12-06): sluggishness on a large dataset (540 samples,
46,529 OTUs).** Asked: fix the slow mode switches, results table and
composition plot, and the freeze after moving a group. Done:
the results table formats only the rows on screen (a sort formats one
column; `*_table_column` in stats/table.rs) instead of every cell of
every row in slices; refresh_view skips rebuilding the feature rows
when nothing they depend on changed; the plot is not rebuilt while the
analysis it shows is rerunning (it was built twice per group move);
the composition plot precomputes means and sums "Other" feature by
feature; clustering skips features absent from both samples (exact,
same sums bit for bit; test `distances_of_sparse_profiles_are_exact`);
numeric metadata fields and off-screen profile-table columns no longer
cost every frame. Measured at OTU level: mode switch 4-11 s -> ~70 ms,
select feature 60 -> 6 ms, composition build 1.6 -> 0.6 s.
Then (asked: build plots in the background; the user suggested all
plots alike): every plot is built on its own thread from
`Session::snapshot()` (analysis outputs are now `Arc`s, `Output<P, R>`);
`StampApp::build_plot` waits 25 ms (`PLOT_WAIT`) so quick plots show at
once, else the plot before stays up (greyed with progress after 0.3 s).
The request/RunningPlot machinery is gone: `OrdinationCache` computes
slow parts in the build thread, shares one in flight with a rebuilt plot
that needs it (stops 1 s after no plot wants it), and remembers a user
cancel (`cancel`, `forget_cancelled`). Tests:
`slow_parts_of_plots_report_progress_and_are_kept`,
`a_plot_built_again_waits_for_its_slow_part` (fails without sharing).
Measured at OTU level: worst frame showing any plot 16-45 ms (was
0.3-0.85 s). Left: a 125-170 ms frame when a group moves (analysis
restart and results arriving, not plots; was there before); ANCOM's first
frame 359 ms; volcano draws 46k points (~37 ms a frame).
fmt, clippy (Linux, Windows), workspace tests and Sphinx pass. Docs:
main_window.rst, NEW_FEATURES.md, CLAUDE.md. Not committed.
Then (asked: no reruns for display-only changes, lazy tables and
per-frame caches): done. Done: moving a group puts the
multiple-group results in the new order in a quick job
(`MultiGroupProfile::with_groups_in_order`,
`MultiGroupResults::with_groups_in_order`; regroup/regrouping flags in
Session) and leaves Two groups alone unless group 2 is "all other
samples"; community tests and ordinations are computed in one order
whatever the group order (`Session::computing_order`: groups
alphabetical, as stamp-cli), so they are kept after a move and equal a
fresh run; ANCOM's key is cheap and its matrix built in the job; the
results and Feature tables are made only when shown (`tables_made`) and
the Feature table writes only rows on screen (`FeatureEntry`,
`FeatureView`); grouping cached by `Metadata::revision()`; status-bar
counts cached; community key gated by a cheap hash; replaced results are
freed on another thread. Measured: group move frames 110-180 ms ->
40-80 ms (25 ms of it the plot wait), steady frame 2.7 -> 1.4 ms. Tests
added: `multi_group_results_put_in_another_group_order`,
`moving_a_group_reorders_the_results`,
`moving_a_group_computes_nothing_again`, `hidden_tables_are_not_made`,
`every_change_gives_another_revision`,
`the_kept_grouping_follows_every_change`. Docs: main_window.rst,
analyses.rst (community pairs in alphabetical order of the groups),
NEW_FEATURES.md. fmt, clippy (Linux, Windows), workspace tests and Sphinx
pass. Not committed. Another session ("Glacier dataset plot
complexity") works in this checkout too and leaves zz_* tests in
crates/stamp-gui/tests; those are its own.

**Idle (2026-12-06): heatmap color scale stays inside the figure.**
Asked: fix the heatmap color scale running past the right edge. Cause:
with the group legend lower left, the scale started right of the legend
at a fixed 1.5 inches, so a long group name in a narrow figure pushed it
off. Done (heatmap.rs): the scale narrows to the room left (as the group
heatmap's does); with less than 0.6 inch it goes against the right edge;
its title is kept inside the figure; the band kept for it is now its real
height (it was 0.45 inch, a few points short, so the title touched the
longest column names). Test `the_color_scale_stays_inside_the_figure`
(fails without the fix). fmt, clippy and workspace tests pass.
Committed, not pushed. Seen, not changed: a long group name in the lower-left legend
can cover the row dendrogram and cells.

**Idle (2026-12-06): every slanted name stays inside the figure.**
Asked: find and fix other plots where a slanted name runs off the left
edge (8af7ef5 fixed only the first name of box plots). Cause: each plot
made room for its first name only; a long later name (or, in the feature
bar plot, any sample name) still reached past the edge. Done:
`axes::name_reach` and `axes::room_for_names` (every name, allowing for
plots that narrow); used by box/dot plots, feature bar plot (group and
sample names), profile bar plot, composition plot, heatmap and custom
plots. Tests with a long second name in each (they fail without the fix),
plus a unit test of the helper. fmt, clippy and the workspace tests pass
(only the untracked zz_* scratch tests fail). Committed, not pushed. Seen but not
changed: a 4-inch heatmap puts its color-scale label past the right edge.

**Idle (2026-12-06): scroll bars that kept swapping (another session,
forked from the sluggishness one).** Asked: scroll bars sometimes appear
and disappear in an endless loop. Cause: egui decides each bar from the
last frame, and the bars take room; content that fits the room but not
the room less a bar both ways got the vertical bar, then the horizontal
one, in turn, forever (reproduced in the plot area after a resize; both
bars could also stay although nothing overflowed). Done:
`scroll_bars::show_both` works out the bars from the whole room and the
content's size (the figure's, or the last frame's) and draws them;
egui's own are hidden. Used by the plot area, plot windows, Profile and
Statistics; `wide_table::vertical_bar` now draws with
`scroll_bars::bar_along`. `Renderer::resize` added. Tests: unit tests in
scroll_bars.rs; `scroll_bars_settle_when_the_plot_almost_fills_its_area`
(fails without the fix). fmt, clippy (Linux and Windows) and the
workspace tests pass (only the untracked zz_* scratch tests fail).
Committed and pushed.

**Idle (2026-12-06): brackets on the alpha diversity plot.**
Asked: the alpha diversity plot gets the box plot's "Show brackets between
groups" and "Significance level". Done: `DiversityTest::post_hoc` (Dunn,
Tukey-Kramer, Games-Howell; Wilcoxon-Holm for matched groups), brackets
from `alpha_comparisons` in `community_plots.rs`, the two controls in
plot_config.rs; unit test `alpha_diversity_brackets_compare_pairs_of_groups`,
GUI checks in `grid_lines_and_options_that_use_the_session`; plots.rst,
NEW_FEATURES. fmt, clippy (Linux and Windows), workspace tests and Sphinx
pass, apart from the untracked zz_* scratch tests, which need env vars.
Committed, not pushed.
(The zz_*.rs tests in crates/stamp-gui/tests are untracked scratch tests
of the sluggishness investigation, not to be committed.)

**Idle (2026-12-06): box/dot plots keep a slanted first name inside.**
Asked: the first group name of the alpha diversity plot was cut off at the
left edge. Cause: `multi_box.rs` never made room for a 45-degree first
category name. Done: `slanted_name_room` widens the left margin in the
panel and grouped layouts; test
`a_long_slanted_first_name_stays_inside_the_figure`. fmt, clippy and the
workspace tests pass (only the untracked zz_* scratch tests fail, wanting
their env vars). Committed, not pushed.

**Idle (2026-12-05): committed and pushed d8d9d0c; Windows zips built.**
The three tasks below (legend toggles and map places; two-sample
composition plot; glacier example from GlobDB) were committed together as
d8d9d0c and pushed to rust-port. Windows clippy clean; dist/ has
stamp-3.0.0-windows-x86_64.zip and -with-examples.zip from that commit.

**Idle (2026-12-05): composition plots mark no features.**
Asked: no feature highlighting in any composition bar plot, only the red
dots of samples. Done: `marked_items` leaves out the composition plot (its
on-screen segment outlines are gone); the all-plots test checks that a
selected feature changes no composition plot, in the figure or on screen,
in all four analyses. Docs: main_window.rst; NEW_FEATURES. Committed and
pushed; Windows zips built.

**Idle (2026-12-05): legend toggles; map selects a whole place.**
Asked: a legend click selects its group's samples, or deselects them when
all are selected; a map marker selects every sample at its location (only
the top one was). Done: `StampApp::click_samples` (legend entries, map
markers), `Region::members` set on map markers by `Figure::members_last`.
Tests: `legend_entries_and_map_markers_select_all_their_samples`, map unit
test, older legend test updated. Docs: main_window.rst; NEW_FEATURES.
Checks run in a separate target folder: the "Glacier fed example"
session is replacing the glacier data in this checkout, which fails the
two glacier reference tests and made the linker crash in `target/`. Not
committed.

**Idle (2026-12-05): two-sample composition plot highlights nothing.**
Asked: no highlighting in the Two samples composition plot; Highlight
controls off; selections have no effect. Done: `PlotKind::marks_nothing`
(map, rank-abundance, rarefaction, composition in two samples) used by
`highlights_samples` and `marked_items`; the all-plots test checks that
these plots are unchanged, in the figure and on screen, by selections and
the Highlight controls. Docs: main_window.rst; NEW_FEATURES. Not
committed.

**Idle (2026-12-05): glacier-fed stream example data from GlobDB.**
Asked: make File > Open example data > Glacier-fed streams use the new
SingleM profiles against GlobDB R232, each of the 158 runs randomly
subsampled to exactly 10 M read pairs (made in
/srv/projects/donovan/stamp/glacier-fed/globdb/, see GLACIER_FED.md there).
Plan: build glacier_streams.spf and .metadata.tsv from those profiles;
replace examples/GlacierFedStreams (and its readme); regenerate the R
reference values that read it (tests/reference cases_glacier.R,
cases_adjusted.R, cases_community.R); fix tests with numbers from the data;
update app.rs description, docs pages and figures. Not committed.
Done: example files and readme; app.rs/build.rs text; import_examples.rs,
cli.rs and ui.rs numbers (537 families, 19 significant, 272 of 537); R
values glacier.json.gz and adjusted.json.gz regenerated and their tests
pass; example_glacier_streams.rst rewritten from reruns of its commands,
its nine figures redrawn; command_line, statistics, wizard, input_files,
NEW_FEATURES, tests/reference README updated; fmt, clippy, Sphinx -W pass.
community.json.gz regenerated too; reference_community and the full
workspace test suite pass. Not committed.

**Idle (2026-12-05): wide tables' scroll bar; PICRUSt2 test diagnosed.**
Asked: the vertical scroll bar of a wide table showed only when scrolled
all the way right. Done: `wide_table.rs` (`show`, `vertical_bar`,
`bar_room`) hides the table's own bar and draws one at the frame's right
edge; used by the ANCOM, community, Metadata, Feature and Results tables,
and the Profile table's values half. Test
`wide_tables_show_their_vertical_scroll_bar`. Asked also why
`a_picrust2_output_directory_loads_the_chosen_table` fails: it fails every
full GUI suite run (reading still under way after 13-17 s; alone 0.7 s,
40 separate processes at once 1 s each). Stacks of an unstripped build:
`picrust2::read_table` in malloc/free/realloc, contended with the ~100
other threads of the test process (two String clones per value: about a
million small allocations for the 3.2 MB stratified table). Fixed:
`picrust2::read_table` names each row once (`Table::rows`, values as
row/sample/value) and leaves out values at or below zero as it reads
(`to_spf` left them out anyway); profiles written are byte-identical for
the six chemerin tables, 20-30% faster alone. The GUI test feeds the first
300 rows of the contributions (0.73 s -> 0.09 s); `settle` in ui.rs and
assistant.rs waits up to `SETTLE_LIMIT` (120 s) instead of 2000 rounds.
Full GUI suite: 3/3 pass in 16-22 s (was failing, 32-38 s); with the whole
file the test also passes. Committed as 2e85b26 with the highlighting
and scroll bar work, pushed; Windows zips built in dist/.

**Idle (2026-12-05): selection drawn as highlighting, in every plot.**
Asked (several messages): highlighting by selection and by the Highlight
controls identical (controls' way wins); group heatmap and co-occurrence
heatmap take the controls (row; row and column outlines); heatmap
outlines a sample's whole column; profile bar plot red dot; ordination
legend entries select their samples; map and rank-abundance mark nothing;
review all modes. Done: `marked_items` keeps only feature marks in plots
that cannot highlight features; selected samples go into
`highlighted_samples`; `Figure::highlight_features`, `outline_highlighted`,
`Region::outline`, `Region::members`, `legend_members`; `translate` moves
dots and outlines. Tests: `features_selected_and_highlighted_are_drawn_alike`,
`highlighting_is_the_same_however_it_is_chosen` (every mode and plot),
`clicking_an_ordination_legend_entry_selects_its_samples`,
`the_co_occurrence_heatmap_outlines_highlighted_features`; older tests
updated. Docs: main_window.rst; NEW_FEATURES. Committed in 2e85b26.

**Idle (2026-12-05): selected bars marked with a dot on screen.**
Asked: the new exe still marked bars as before. The Highlight controls
drew dots, but a sample selected by a click (row, legend, Metadata rule)
was still marked on screen by an outline round its whole column. Now
`figure_painter::mark_items` draws a red dot at `Region::dot` for such
regions. Test `a_selected_sample_has_a_dot_above_its_bar`; main_window.rst,
NEW_FEATURES. Checks: fmt, clippy (Linux and Windows targets), 1121
tests and Sphinx -W pass. Not committed.

**Idle (2026-12-05): bar/composition highlight dots; prevalence names.**
Asked: bar and composition plots put a red dot above each highlighted
sample's bar; map, rank-abundance and rarefaction plots switch the
Highlight controls off and highlight nothing; prevalence-abundance names
stay inside the plot. Done: `Region::dot`, `Figure::dot_last`,
`HIGHLIGHT_DOT`/`HIGHLIGHT_DOT_GAP` (figure.rs), set in feature_plots.rs
(bar) and composition.rs (both orientations); `highlights_samples` leaves
out the three plots; `point_labels_clear_of` (axes.rs) used by
prevalence_plot.rs. Tests: prevalence `names_stay_inside_the_plot` (fails
on the old code), GUI highlight test extended. Docs: main_window.rst,
plots.rst; NEW_FEATURES. Checks: fmt, clippy (Linux and Windows
targets), Sphinx -W pass; 1120 tests pass (the PICRUSt2 loading test timed
out once with the load average near 70, and passes on its own). Not
committed.

**Idle (2026-12-05): Highlight choices held selected in the tables.**
Asked: what the Highlight controls choose (Group -> Caucasus -> All
samples) is selected in the Metadata table (features likewise in the
feature tables), cannot be deselected by clicks (only via the controls),
more rows can be added; a tick box beside "Highlight:" switches it off.
Done on disk: `locked_samples`/`locked_features` (only while the shown plot
highlights that kind), `clicked_samples`/`clicked_features`, `with_locked`;
`selected_*` = locked + clicked; plot screen marks use clicked only;
`highlight_enabled` (state, session `#[serde(default = "switched_on")]`,
Undo snapshot), tick box in `plot_bar`. Test
`highlighted_rows_stay_selected_in_the_tables`; main_window.rst,
NEW_FEATURES. Also asked meanwhile: group legend tooltips with the number
of samples (`plots::describe_group_legends`); Metadata highlight offers
categorical fields only; a plain click on a selected point in a plot
deselects it (`click_sample_in_plot`, plot feature clicks via
`click_feature_row`; `show_sample_in_metadata` always selects). Checks:
fmt, clippy (Linux and Windows targets), 1119 tests and Sphinx -W pass.
Not committed.

**Idle (2026-12-05): Highlight by group/metadata, and selection follow-ups.**
Asked: (1) Highlight controls get a first box: Feature (disabled) for
feature plots, Group/Metadata for sample plots; Group -> group -> All
samples or a sample; Metadata -> field -> value. (2) Metadata table: drop
"Filter:", add Highlight to Add/Remove; Apply with Highlight selects the
matching rows. (3) A click on a selected row deselects it. (4) Clicking a
group in a legend selects its samples in the Metadata table. (5) Feature
table and Profile table scroll to each other's selection. (6) Features
selected in the tables are drawn as highlighted (red, named in volcano).
Done, all on disk: `SampleHighlight`/`HighlightBy` and
`sample_highlight_controls` (app.rs), `Figure::highlight_samples`,
`Shape::bounds`, `PlotKind::shows_samples`/`highlights_samples`,
`PlotSettings.highlighted_samples`; Metadata rule `highlight` flag,
`select_samples`, `highlight_matching_samples`; `row_selection` deselect;
`ItemKind::Legend`, `Figure::legend_region` (axes legends, ordination
style entries), `click_group_in_legend`; `PROFILE_TABLE` scroll;
`chosen_features`. Tests added in ui.rs; main_window.rst, NEW_FEATURES.
Legend areas are kept in `Figure.legend`, apart from `regions`. The
prevalence plot adds selected features only while its "Highlight selected
feature" is ticked. Checks: fmt, clippy (Linux and Windows targets), 1117
tests and Sphinx -W all pass. Not committed.

**Idle (2026-12-05): several rows selected at once, marked in the plots.**
Asked: Metadata, Feature, Profile and Results tables select several rows
(Ctrl+click on Windows, the platform's standard elsewhere), highlighted in
the plots. Done: `row_selection.rs` (click, Ctrl/Command+click,
Shift+click ranges; `effective`), app state `feature_selection`,
`feature_anchor`, `sample_selection`, `sample_anchor`; the five tables
(ANCOM too) and plot clicks (Ctrl adds); `figure_painter::Marked` marks
samples and features (feature regions: composition Outline, heatmap rows
Outline, group heatmap a row region under the cells, co-occurrence cells
None; single-feature plots do not mark features). Test
`several_rows_can_be_selected_and_are_marked_in_the_plots`; headless
`click_with` (ModifiersChanged events). main_window.rst, NEW_FEATURES.
Checks: fmt, clippy (Linux and Windows targets), 1112 tests and Sphinx -W all pass. Not committed (nor is the volcano label-placement fix below).

**Idle (2026-12-05): names beside points stay inside the plot.** Asked:
highlighted names of the volcano plot went below the plot (glacier,
Family, Domain=Archaea). Cause: `point_labels` moved a clashing name only
down, up to 8 lines, never checked the frame, wrote it anyway. Now
`point_labels_avoiding` (axes.rs): candidates nearest first (lines up and
down, steps of two lines across, right before left) inside the frame,
avoiding names and all points (dense grid `Taken` over the frame), the
nearest LABEL_TRIES = 2000 places then least-covered, leader line when
moved; `PointLabel::priority` (volcano p, scatter -|x-y|, ANCOM -W,
ordination 0). 600 names in one panel take about 90 ms. Test
`point_labels_stay_inside_the_frame_and_apart`; plots.rst, NEW_FEATURES.
fmt, clippy (Linux and Windows target), 1109 tests and Sphinx -W pass.
`a_picrust2_output_directory_loads_the_chosen_table` timed out in some
runs while the server's load average was 75-115 (other users' jobs);
the GUI suite takes 13 s with or without the change when the load is
lower. docs image tg_volcano_names.png predates this and no longer
matches the current results (left as it was). Not committed.

**Idle (2026-12-05): select a sample in the Metadata table, marked in the
plots.** Asked: rows of the Metadata table selectable like the Profile and
Feature tables, the selected sample highlighted in the ordination plot;
user chose a red ring, every sample plot, screen only. Done: Metadata rows
sense clicks (tick box apart from the name), `shown_sample` is the
selection; `figure::Mark` on regions (Ring for small square areas,
Outline otherwise, heatmap strips Outline, rarefaction marked only at a
curve's end); `figure_painter::show(.., marked)` and `mark_sample`
(white+red ring, marker repainted on top; red outline); plot windows too.
Tests `selecting_a_sample_in_the_metadata_table_marks_it_in_the_plot`,
rarefaction `one_rising_curve_per_sample`; main_window.rst, NEW_FEATURES.
Also answered: Highlight works in Two groups (extended error bar, scatter,
volcano, prevalence-abundance, ANCOM), Multiple groups (volcano,
prevalence-abundance, ANCOM) and Correlation (volcano). fmt, clippy
(Linux and Windows target), 1108 tests and Sphinx -W pass. Committed
("Select a sample in the Metadata table; plots mark it in red") and pushed.

**Idle (2026-12-05): the zoom's Fit also enlarges.** Asked: Fit
seemed to do nothing on the ordination plot (it only shrank plots larger
than the plot area, never above 100%); the user chose to have it enlarge
small plots too. Done: `fit_zoom` clamps to `MAX_ZOOM` (4.0, the slider's
top; new constants MIN_ZOOM/MAX_ZOOM), tooltip, comments, test
`fit_zoom_shows_the_whole_plot`, main_window.rst, plots.rst,
NEW_FEATURES. fmt, clippy (Linux and Windows target), 1107 tests and
Sphinx -W pass. Committed ("The zoom's Fit also enlarges small plots") and pushed.

**Idle (2026-12-05, assistant session). Metadata fields added by the
assistant.** Tools `add_metadata_field` (values per sample or samples per
value, default; makes metadata if none is loaded, grouped by the field) and
`save_metadata_file` (full path, overwrite only when asked);
`Metadata::for_samples/add_field/remove_field`,
`Session::add_metadata_field/restore_added_fields`, `AddedFields` in the
undo snapshot (assistant undo and Edit > Undo/Redo); `get_session` marks
added fields; the answer tells the assistant to ask the user about a
metadata file. GUIDE, INSTRUCTIONS, assistant.rst, NEW_FEATURES. fmt,
clippy (Linux and Windows target), 1107 tests and Sphinx -W pass.
Committed ("Let the assistant add metadata fields"); not pushed.

**Idle (2026-12-05). "Restore defaults" button in the Statistics
frame for the analysis shown (user's request): `Session::restore_defaults`,
`StampApp::restore_statistics_defaults`, button fixed below the scrolled
settings; GUI test `restore_defaults_resets_only_the_analysis_shown`;
main_window.rst, NEW_FEATURES. Also "Number of starts" for NMDS in the
ordination plot's Configure plot (`PlotSettings::ordination_nmds_starts`,
0..=1000, default 20; plots.rst, statistics.rst, NEW_FEATURES, CHANGES 130;
test `ordination_method_group_has_the_number_of_nmds_starts`). Merged from
a worktree agent: clicking a sample in a plot shows and highlights it in
the Metadata table (NEW_FEATURES). Also:
Font-size labels Notes above the plot / Explanatory variables / Sample
names as tick boxes (ordination; shared features notes); "Name the
samples" removed from Styling. fmt, clippy (Linux and Windows target), 1103
tests, Sphinx -W pass. Committed in the commit that adds this text, and
pushed.**

**Idle (2026-12-04). Pre-release work chosen from `RELEASE_PENDING.md`
done; committed in the commit that adds this text, and pushed.**
Runner macos-15-intel; README for v3; THIRD-PARTY-LICENSES.txt
(scripts/third_party_licenses.sh, cargo-about 0.9.3, CR stripped; release
workflow checks it); clippy on Windows in CI; package.sh leaves out
rejected examples; ROADMAP; H10 rarefying by hypergeometric draws; NMDS
PCoA + 20 random starts (--nmds-starts); saturated community designs
refused (row 119 e); CHANGES 130; NEW_FEATURES NMDS/rarefying/CLI lines;
docs images gui_profile_table, gui_metadata_table, mg_pcoa, mg_nmds redrawn,
3 unused deleted. Not releasing yet; stays on rust-port. New open items
are listed in RELEASE_PENDING.md.

**Idle (2026-12-04). Latent guards done (all 19 of group 3; N4 visible:
log-axis labels 1e−7/1e9, CHANGES behaviour 129); Windows-target clippy fixed
(tests/assistant.rs); committed with the pre-release work above.
fmt, clippy (Linux and Windows target), 1086 tests, Sphinx -W pass.
Pre-release survey in `RELEASE_PENDING.md` (untracked), awaiting the
user's decisions.**

**Idle (2026-12-04). Follow-up review: the "worth doing" group of
`CODE_REVIEW_FOLLOWUP_ASSESSMENT.md` (untracked) fixed; committed with the pre-release work above.**
Stats (H1, N9, L2; reference case white/violated_tied_proportions now
deliberate for the constant feature), import (N2, M13, L1, M29), window
(M44+L9 Undo, M48, N16, L10, N8), assistant/CLI (M51, M52 a/b, M40 b/c),
plots (N12+H32, N15, H36, H33, M33). CHANGES: bugs 48-49, #32 and #103
amended, behaviour 120-128; NEW_FEATURES Undo line. fmt, clippy (Linux),
1074 tests, Sphinx -W pass; Windows packages rebuilt from the uncommitted
tree. Windows-target clippy shows a pre-existing dead-code warning in
tests/assistant.rs (CI does not run it). Left: latent guards (group 3).

**Idle (2026-12-04). CI fixed (committed in the commit that adds this text,
pushed).** Windows and macOS CI had failed since d10a699 on two timing-
dependent tests: `singlem_and_sandpiper_profiles_are_read_without_converting`
(the progress thread could first draw after "Converting" had ended; with
STAMP_FORCE_PROGRESS the first line is now drawn at once, progress.rs) and,
once, `a_saved_session_is_loaded_as_it_was` (the test harness's `settle`
returned while a scroll animation was still running; it now runs frames
until the interface is still, `Renderer::run_until_still`).

**Idle (2026-12-04). Follow-up review: the "fix now" group of
`CODE_REVIEW_FOLLOWUP_ASSESSMENT.md` (untracked) fixed, committed in the
commit that adds this text, and pushed.** N1 (IMG/COG crash), N3, N10,
N13, N14, M18, M35, N7, "NA" in numeric metadata (bug 47), pseudocount
minimum 0.01 (#103), H9. CHANGES: bug 44 amended, bugs 46-47, behaviour 18,
85 (j, k), 103 amended, 117-119. H9 as asked: community tests refuse data
that fit exactly (PERMANOVA one-way and multi-factor, PERMDISP with no
spread, db-RDA, CCA; vegan gives noise or declines); ties use
max(EPS, 1e-9·|F|); vegan's margin bug (partner explains nothing) checked
against the definition (STAMP already right). 369 stored vegan cases
unchanged, 18 added. `stamp-cli community` exits 1 when a test is refused
(table still written). fmt, clippy, 1053 tests, Sphinx -W pass.
Left (not asked): the rest of the follow-up assessment ("worth doing" and
latent guards); saturated designs still give "no statistic" rather than a
refusal; residual shares 1e-12 to ~1e-7 neither refused nor reliably tied.

**Idle (2026-12-03). Windows GUI findings (W-1 to W-28) fixed and committed
in the commit that adds this text; pushed; Windows package built from it.**
Report: `~/.claude/uploads/local_f2cd221f-…/stamp_windows_findings.md`;
causes and fixes in `WINDOWS_FINDINGS_ASSESSMENT.md` (untracked). Decisions:
W-1 left as is (zoom is the user's); undefined eta-squared is NaN (CHANGES
bug 45); CJK fallback font bundled (Droid Sans Fallback, Apache-2.0,
behaviour 113); W-28 Pages settings left to the user (URL now
`…/STAMP/docs/`); everything else as recommended (behaviour 112, 114-116;
NEW_FEATURES: Fit zoom, frozen Profile table names, suggested plot file
names, CJK, marker sizes, slanted group names). DEFAULTS_VERSION 7,
LAYOUT_VERSION 9. fmt, clippy, all 1026 tests and Sphinx -W pass.
Not verified (Windows only, compiles): W-3 focus, W-10 dialog parent,
W-9 placement on real monitors, dialogs after the W-5 delay.
For the user's eye: Classic/Light scroll-bar handle is now black (heavy);
specificity-view shared grey (150 at 0.7) is about as dark as the pastel
group colors.
Follow-up review (`code_review_rust_port_followup.md`) verified; verdicts
and proposed fixes in `CODE_REVIEW_FOLLOWUP_ASSESSMENT.md` (untracked); no
fixes asked yet.

**Idle (2026-12-03). Code review: the "Cheap fixes worth doing when nearby" table of `CODE_REVIEW_ASSESSMENT.md` plus H19 and H17 — committed as c01cd66, pushed; Windows zip packaged from c01cd66. fmt, clippy, all 985 tests and Sphinx -W pass.**
Then every finding H1–L10 was re-checked against c01cd66 (three read-only
agents): all fixed or deliberately left in the assessment's scope.
`CODE_REVIEW_STATUS.md` (untracked) has the table and six small items
outside that scope (Unclassified-name collision, H20 crash via the
assistant, "p = < 1e-15" in two summary lines, nan filter values,
get_results feature/rows, HUMAnN trailing tab). Those six then fixed in
1309775 (pushed): profile_tree.rs `names_on_several_levels`
(CHANGES bug 44, input_files.rst), custom `parse_color` non-ASCII, diversity
summary lines via `p_value_text` (app.rs, commands.rs), CLI `numbers` finite,
`get_results` feature for ancom / refused for community, HUMAnN empty
headings. Tests added for each but the summary lines. fmt, clippy, all
986 tests and Sphinx -W pass.
Asked: "Remove the review worktree and branch. Do the small fixes and the
optional hardening (H19 and H17)." Review worktree and branch removed;
rust-port fast-forwarded to e809bdf. Plan: three subagents in their own
worktrees (stamp-core + H17; stamp-plot + H19; stamp-gui/assistant/CLI),
none commits; their diffs are applied here, then records (CHANGES,
NEW_FEATURES) and the full checks. All three diffs applied here,
uncommitted; agent worktrees removed.
- stamp-core: H3 H13 H17 M8 M9 M10 M14 M15 M17 M23 M26 L1 L2 L3 L4.
- stamp-plot: H19 H22-H26 H34 M30 M31 M33 M34 M36-M39 L7 L8
  (mg_rank_abundance.png regenerated).
- GUI/assistant/CLI: H37 H45 H46 M12 M42 M46 (test only) M47 M48 (part)
  M49 M50 M51 M52 L9.
- CHANGES bugs 42-43, behaviour 104-111.

**Also (2026-12-03, another session): co-occurrence pair view settings, committed (not pushed).**
The scatter view has its own `co_occurrence_pair_options`
(correlation_plot::Options; plots.rs, reset, assistant describe.rs) and
Configure plot shows its Figure size, Figure elements, Markers, Axes,
Legend, Font sizes and Styling in place of the heatmap's groups
(plot_config.rs; test `co_occurrence_views_show_their_own_settings`,
ui.rs `co_occurrence_heatmap_and_one_feature`). plots.rst, NEW_FEATURES.
Checked: stamp-gui tests, fmt, clippy, Sphinx. Files: plot_config.rs,
plots.rs, assistant/describe.rs, tests/ui.rs, plots.rst, NEW_FEATURES.md.

**Earlier (2026-12-03). Code review fixes committed (942bb1c) and merged; rust-port fast-forwarded to e809bdf, not pushed.**
The "Next: visible misbehaviour" items of `CODE_REVIEW_ASSESSMENT.md`
(untracked, in the main checkout) plus M1: non-finite/negative counts
rejected in `ProfileTree::read`; M18, H2 (zero-variance one-sided p), M22
(numeric field of interest centred), M4, L6 in stamp-core; H31, H36, H28,
H27, H21 in stamp-plot; H43, M43, M44, H38, H39, H40, M54, H47, H48, H49,
H50 in stamp-gui; M40/M41 (ranges and refused flags) in stamp-cli. Each
has a test. CHANGES bug rows 39-41 and behaviour rows 102-103 (after
rust-port's 37-38 and 100-101). Guide: plots.rst, command_line.rst,
wizard.rst, input_files.rst. Merge conflicts (CURRENT_TASK, CHANGES,
tests/assistant.rs) kept both sides.
`ts_profile_bar.png` regenerated (EdwardsIronMine, Red vs Black, Subsystem,
`--correction benjamini-hochberg --significance 0.05 --plot-type profile-bar
--plot-dpi 110`). Checked after the merge: fmt, clippy, all 928 tests, Sphinx -W.

**Earlier (2026-12-03). COG import fix and ANCOM detection threshold committed.**
Asked: "Fix COG import. Implement option (b) for the ANCOM situation.
Document ANCOM and say it follows a reference implementation." Committed on
rust-port; the code review "visible misbehaviour" fixes (worktree branch
`claude/musing-volhard-b0a12b`) are to be merged onto this commit next:
- ANCOM: `ancom::Detection` (0.6/0.7/0.8/0.9 × (n − 1) as ANCOM 2.1 and
  ANCOMBC `ancom()`, default 0.7; or Empirical (scikit-bio) with the
  floor). `AncomResult::with_detection` re-applies without re-running. GUI
  row "Different when W is above:" (app.rs `ancom_settings`), session
  re-applies on change; CLI `--detection`; assistant table text has the
  summary line. Tests in ancom.rs, reference_python.rs, ui.rs, cli.rs.
- COG: cog.rs leaf `COG0061: annotation` (levels COG classes / category
  names / category codes / COGs), ` - #n` copies for assign-to-each,
  joined names and class/"Multiple classes" for multi-code COGs;
  `img_function_table(s)_to_spf`; `ProfilerFormat::ImgFunctions`
  (`img-functions`). profile.rs: suffixed copy first no longer doubles
  counts (v2 bug). Tests in cog.rs, import_examples.rs,
  profiler_examples.rs, ui.rs, cli.rs, profile.rs.
- Docs: statistics.rst, analyses.rst, plots.rst, command_line.rst,
  input_files.rst, citing.rst, mg_ancom.png (48 of 631 now), CHANGES bugs
  37-38 and behaviour 100-101, NEW_FEATURES, PROFILER_FORMATS.md,
  tests/reference/README.md, examples/MouseGut-IMG-M/readme.txt.
- Also fixed a v2 bug found on the way (CHANGES bug 38): a ` - #n` copy
  met before the original doubled the feature and the sample total (742 of
  4,284 CowRumen functions). The golden case s_cowrumen_function_chi2 now
  checks the relationship (golden_profiles.rs) and runs its statistics on
  v2's own counts from the reference table (golden_stats.rs, cli.rs).
- The GUI summary is "k of n features differ (W of at least c)" (the rule
  is in the drop-down beside it, which keeps the row on one line); the
  assistant's text adds the rule (`ancom_summary_with_rule`).
- gui_ancom.png regenerated (tier_four_plots, ancom_table screenshot).
Checked: fmt, clippy (workspace), all 912 tests, Sphinx with -W. Every
modified file in `git status` is part of this work; the two untracked
assessment files are not to be committed.

**Earlier (2026-12-03). Configure plot regrouping committed (232b1fd) and pushed; Windows zip packaged from a clean worktree at 232b1fd.**
From `CONFIGURE_PLOT_ASSESSMENT.md` (untracked), approved by the user with
the prevalence font named "Feature names". All plots regrouped in
plot_config.rs (shared order in `SHARED_ORDER`, checked by
`every_plot_has_settings_and_can_be_reset`); composition in correlation
mode forces per-sample bars (plots.rs); ordination message relabelled
(ordination_plot.rs). plots.rst, NEW_FEATURES, CHANGES row 99 (row 92
corrected), gui_frames.png. Checked in a clean worktree at e27c4e8 plus
these files (another session's ANCOM detection edits in the shared
checkout did not compile at the time): fmt, clippy (workspace), stamp-gui,
stamp-plot and stamp-cli tests, Sphinx. Commit only: plot_config.rs,
plots.rs, ordination_plot.rs, plots.rst, gui_frames.png, NEW_FEATURES.md,
CHANGES_FROM_PYTHON.md, CURRENT_TASK.md.

**Earlier (2026-12-03).** Follow-up to the code review fixes (16e0c6b):
CHANGES_FROM_PYTHON behaviour change 98 records the ANCOM cut-off rule
(M20), and plots.rst names the ordination plot's "Figure elements" group
(it said Styling). Committed (not pushed). Checked against 16e0c6b: fmt,
clippy, all 904 tests and the guide build pass. `CODE_REVIEW_ASSESSMENT.md`
(untracked) holds the verdicts on all 114 review findings.

**Configure plot tick boxes (2026-12-03)**, committed as a1a1e7a and pushed;
Windows zip packaged (built from a clean worktree at a1a1e7a). A tick
box on a row of its own has its label in the left column, right-aligned,
and the box alone in the right column (`Rows::check`/`check_hint`;
clicking the label ticks it). "Sort values" is in the two-sample bar
plot's Values group. "Maximum features:" (was "Maximum number of
features:"). "Show null expectation" (was "Show the counts expected if no
feature differed", now the tooltip). Test
`tick_boxes_have_their_labels_in_the_first_column`; plots.rst,
NEW_FEATURES, CHANGES row 92, gui_frames.png. Checked: GUI tests, clippy
(stamp-gui), Sphinx. Files: plot_config.rs, tests/ui.rs, plots.rst,
NEW_FEATURES.md, CHANGES_FROM_PYTHON.md, gui_frames.png.

**Code review fixes (2026-12-03), done in a side session, committed as 16e0c6b and packaged.**
The twelve "Fix first" items of `CODE_REVIEW_ASSESSMENT.md` (untracked) are
fixed, with tests:
- M20: ANCOM cut-off never zero or negative (`ancom::cutoff`). Reference
  case 331 (scikit-bio's cut-off -1) is DELIBERATE in reference_python.rs.
- H1: White's test, unpooled only; Metastats reference DELIBERATE in
  reference_adjusted.rs.
- H5+H4: GTestFisher has no one-sided p-value; Šidák keeps an infinite p.
  golden_stats expects inf.
- H6: hypergeometric uses `fisher`.
- H12: totals clamped only at zero (profile, wilson, effect_size,
  sample_plots).
- M5: `text::spf_name` and `check_spf_levels` in the lineage, mothur and
  BIOM writers.
- H35: the CLI Mantel test uses the analysis's method.
- H44: `load_metadata` unpairs the tests; `reset_groups`.
- H42: `use_metadata` resets the sort; the table uses `.get`;
  `sort_metadata_table`.
- L10: filter indices clamped; start-up file errors shown in the window.
- M45: Preferences kept across a `DEFAULTS_VERSION` reset. The Results
  table acts like the other tables (the user, 2026-12-03, replacing
  cb3825a's "shown at every start"): its visibility is in `Saved`
  (`show_results_table`, true when missing), so it is remembered between
  runs and in sessions; a loaded session keeps its front tabs (the
  Metadata table comes to the front only at start, `metadata_to_front`).
  Tests `the_metadata_table_is_in_front_at_start`,
  `sessions_keep_the_tables_as_they_were`; main_window.rst.
- Configure plot's last group "Other options" is "Styling" (the user,
  2026-12-03): `plot_config::STYLING`, plots.rst, NEW_FEATURES, CHANGES
  rows 46, 96, 97. The alpha diversity, distance box and ordination plots' "Style"
  group is "Figure elements" (the user, 2026-12-03).
- M53: `platform::write_replacing`; dead `Request::Convert`/`Source`
  removed.

Also updated: CHANGES bugs 32–36 and behaviour change 15, statistics.rst,
and tests/reference/README.md. Checked: fmt, clippy, every test suite
(`cargo test --workspace --release`) and Sphinx. Committed as 16e0c6b
and pushed; Windows zip packaged (built from the working tree at 16e0c6b).
Still to do: regenerate `docs/site/images/gui_configure_plot.png`, which
shows the old floating window and "Other options".

Earlier: **"Fit to window" on every plot** committed as
475d6c4 on top of 9340e15 (which held part of it), pushed; Windows zip
packaged. Checked: fmt, clippy, every test suite, Sphinx.
Committed as 53c05b7 (pushed; Windows zip packaged): in Configure plot, ANCOM's "Log-ratio tests" group
comes after Figure size (was above every group): `plot_config::show_with`
takes the caller's own settings, drawn by `Dialog::own_group`; tests
`ancom_settings_follow_the_figure_size` and Figure size first in
`every_plot_has_settings_and_can_be_reset`; plots.rst.
Also in 53c05b7: every Figure size length box has one fixed width
(`WIDEST_LENGTH` "00.000 in"), so the boxes match and the "Fit to window"
buttons line up; `fit_to_window_on_every_plot` checks the alignment.
With the ordination plot's fixed scale ticked, and on the map, the Width
button fits both ways (`FitAxis::Both`); tested (the map in
`fit_to_window_fits_the_map_both_ways`).
`FIT_MARGIN` 0.02; `Rows::fitted`/`fitted_if` with `FitAxis`
(Across/Down/Both) replace `inches` for every length in a Figure size
group (Width, Height, Row height, Column width, Cell width/height/size);
a fit is refined over redraws (`FitInProgress` in egui temp data,
secant method, up to `FIT_STEPS` 6) using `Fit::generation` =
`StampApp::figures_shown` (counts cache hits too). Ordination's
fixed-scale tick box is drawn above its grid (`Dialog::group_ticked`).
`Renderer::text_rects` in headless.rs; GUI tests
`fit_to_window_sizes_the_composition_plot` and
`fit_to_window_on_every_plot` (every mode and plot; buttons inside the
panel; 96% across or down). Guide: plots.rst "Settings the plots
share"; NEW_FEATURES.

- **Two-sample bar plot: Only active features and Maximum number of
  features** (committed as ecee998, pushed; Windows zip packaged): `PlotSettings::stat_bar_only_active`
  (true), `StatBarOptions::max_features` (None; sorted: first N, unsorted:
  smallest p-values in the given order). Tests
  `stat_bar_draws_at_most_the_features_asked_for` and in
  `new_plot_options_change_the_plots`; plots.rst, NEW_FEATURES.
  The shortened labels (Only active features, Show intervals, Show
  standard deviations, Log10 ...) are in the same commit.

- **Configure plot labels and layout** (committed as ecee998, pushed; Windows zip packaged): units moved
  into the boxes (`Rows::measure`/`measure_if`, `optional_unit`):
  %, pp, pt, ° and "% of samples" (band coverage, bar width, present at
  or above, specific at, inset width/height, space between groups,
  site size, label angle, shared-features and co-occurrence prevalence).
  Highlight group: "Highlight selected feature", "Also highlight:", font
  "Feature labels:". Layout: labels right-aligned (`Rows::label_cell`),
  tick boxes used as labels right-aligned (`label_check`), standalone
  tick boxes in the control column (`Rows::check`); ANCOM's settings
  follow. gui_frames.png redrawn. Recommendations for shorter labels
  given to the user, not yet applied. Revisited the 2026-12-02 wording:
  Only active features/samples, Log10 x-axis (etc.), Show standard
  deviations, Show intervals (error bar CI group); CHANGES row 92.
  "Show spread of each group" -> "Show group spread" (scatter plot).

- **Composition palettes reordered; Spectral added** (committed as
  556f71f, pushed):
  `composition::Palette::ALL` is Standard, Classic, Classic muted, Paired,
  Pastel, Vivid, Color-blind safe, Viridis, Spectral; Spectral steps
  along ColorBrewer's 11-class Spectral (red to blue) via the new
  `heatmap::interpolate`, shared with `ColorMap::color`. Guide and
  NEW_FEATURES updated.

- **Group names in black; Venn diagram fits and is filled**
  (committed as 2113713; Windows zip packaged): rarefaction curve names (`label_curve_ends`) and the shared
  features plot's group names (UpSet and Venn) are drawn in black, not
  the group colors. `shared_features::venn` sizes the radius to the
  space under the note (names above, and below for three groups; half an
  inch at each side; at most 1.8 inches) and centres the diagram, so it
  no longer runs off the bottom; circles are filled with the group color
  at 50% (fills first, then outlines). Guide figures tg_shared_venn.png,
  mg_rarefaction.png, mg_rarefaction_accumulated.png redrawn (CoalSeamGas,
  Genus, `--plot-dpi 110`).

- **Heatmaps, field names, prevalence plot** (committed as 73089dc; Windows zip packaged): the
  sample heatmap has no "features of highest mean value" note and shows
  25 features by default (`heatmap::Options::max_features` Some(25),
  DEFAULTS_VERSION 6; the CLI sets None); `axes::field_label` writes
  metadata field names with spaces for underscores (ordination/map
  styling labels, group label, group heatmap category legend, heatmap
  annotation, correlation x axis via `Data::from_profile`, Mantel notes,
  volcano sides, "Samples by"); the prevalence plot's grid lines follow
  `horizontal_grid`/`vertical_grid` and `supports_highlight` includes it.

- **Group heatmap: no "The N features of highest mean proportion" note**
  (committed as 519cf6b, pushed, Windows package rebuilt from it):
  removed from `group_heatmap.rs` and its tests (plot,
  CLI, GUI); guide figure mg_group_heatmap.png redrawn with
  `stamp-cli multi-groups` on CoalSeamGas, Genus, `--unclassified retain
  --plot-type group-heatmap --heatmap-top 30 --heatmap-scale log10
  --heatmap-order-field "Core vs. Water" --plot-dpi 100`.

- **Diversity and distance box plots: "Style" group** (committed as
  9a9c0d6, pushed, Windows package rebuilt from it):
  the "Samples" group is "Style" and holds "Show average of each group"
  (was under Other options), `plot_config.rs`.
  The ordination plot gains a "Style" group (marker size, opacity, around
  each group, ellipse coverage, unique shapes, rotate PCo3 labels), moved
  from Other options, which keeps naming the samples.

- **Co-occurrence "Against:" is a searchable feature list** (committed
  with the Tableau palettes without greys, pushed, Windows package
  rebuilt): `Rows::feature_choice` in `plot_config.rs` (search box,
  "Most strongly correlated" first); `Context::features`
  (`Session::analysed_features`) and `Context::pair_partner`; the plot
  records the automatically chosen partner (`co_occurrence_plot::
  strongest_partner`, `plots::take_pair_partner`, kept with each cached
  figure in `app.rs`). The hint beneath the box is gone.

- **Plot settings, 2026-12-03** (committed as 28a0c36, pushed, Windows
  package rebuilt from it): composition palettes
  Paired, Classic and Classic muted (Tableau's classic 20 from its help
  page and its v10 Tableau 20 from ggthemes, both without their greys, 18
  colors each; serde aliases for the earlier names; renamed after
  9811283, NOT committed), each listed with its
  number of colors; legends Above/Below (shared `LegendPosition`,
  `axes::outside_legend` grows the figure, `Figure::translate`;
  composition and map have their own); "Truncate group/sample names to"
  (`truncate_names`) on every plot with both kinds of name; horizontal
  and vertical grid lines set apart (`plots::Grid`, `no_horizontal_grid`,
  `no_vertical_grid`, `has_grid(mode, kind, grid)`; `axes::with_grids`),
  both on by default (DEFAULTS_VERSION 5), in both panels of the error
  bar/post-hoc plots; no Close button in Configure plot;
  p-value inset 5% in from the corner. After 9811283 (NOT committed):
  the volcano/scatter/ANCOM font label is "Feature names" again (it was
  briefly "Labels beside points"); the box plot's layout choice "A box
  per group at each feature" is "Grouped by feature".
- **No file names in Profile and groups** (committed in 28a0c36): the profile's
  and metadata's file names under the Profile and Groups headings are
  removed (`app.rs` `profile_section`, `groups_section`); the drag test's
  pixel positions moved up; guide screenshots gui_main_window, gui_frames,
  gui_plot_progress and gui_wizard_* regenerated.

The next item was committed as b3fb531, the rest as 480efdc; both are pushed to `rust-port`, and the
Windows package (`dist/stamp-3.0.0-windows-x86_64.zip`) was rebuilt from
b3fb531.

- **No plot titles; grid lines under Other options** (user's request
  after 480efdc). Removed the user-defined title everywhere
  (`Figure::with_title`, `translate`, `is_message`, `plots::Decoration`,
  the "Title and grid lines" group, `--plot-title`,
  `--plot-title-font-size`). `PlotSettings.grid_lines` is the set of plot
  ids drawn with grid lines (`grid_lines()`, `set_grid_lines()`,
  `has_grid()`, which now excludes the composition bar plot;
  `composition::plot` never draws them, CLI included). "Show grid lines"
  is the last row of Other options (`Dialog::group`); a plot without
  other options gets the group for it. Other options is always the last
  group: checked by `every_plot_has_settings_and_can_be_reset` through
  `show_groups`. Assistant option `grid_lines`. Guide, NEW_FEATURES,
  CHANGES #97 and `tg_volcano_names.png` (redrawn without a title)
  updated.

- **"All of A and B": the same settings on every plot, and new ones**
  (the user's answer to the review of Configure plot). DONE in the plot
  library, the window, the command line, the guide and the records.
  - *Shared names*: "Marker size" (area, square points; `marker_size`
    replaces `point_size` in `BoxOptions` and `prevalence_plot::Options`),
    Opacity, Custom axis limits, Logarithmic axes, Label angle, "Show only
    active features" (`volcano_only_active`, `scatter_only_active`,
    `co_occurrence_only_active` in `PlotSettings`;
    `co_occurrence_plot::Settings.only`), feature names beside points
    (`axes::point_labels`), Legend position for the composition plot and
    the map (`composition::Legend`). `DEFAULTS_VERSION` is 4.
  - *Every plot*: title and grid lines (titles since removed; see the
    first item).
  - *New per plot*: box brackets (`FeatureData.comparisons`,
    `post_hoc_comparisons` in plots.rs), notches (`feature_plots::notch`),
    outliers; alpha and distance box options (`DistanceBoxes`,
    `distance_box_show`); ordination ellipses/hulls and sample names
    (`GroupOutline`, `--group-outline`); heatmap z-scores, log scale, grey
    zeros, cap, values, fit to cells, second color bar
    (`heatmap::Annotation`, `heatmap_annotation_field`); composition
    horizontal bars, raw values, palettes; rarefaction line width, log
    axis, standard error band (`rarefaction::richness_standard_error`),
    depth line; confidence band of the fitted line
    (`correlation::FittedLine`); scatter fold lines; p-value histogram
    uniform line; extended error bar maximum number of features; sorting
    of the profile bar (`ProfileOrder`) and bar (`BarOrder`) plots;
    `--volcano-label-top`.
  - *Reference values*: `least_squares_band` (features.json.gz),
    `richness_se` (community.json.gz), notches (python_plot.json.gz;
    `cases_python.py` now writes its gzip files with a fixed time stamp,
    which it failed to do before).
  - *Decisions made without asking* (reported to the user): brackets only
    where groups lie along the axis (one feature, or panels); the
    rarefaction band, log axis and depth line only for curves against
    sequences; z-scores ignore the log scale and grey zeros; "Show only
    active features" not added to the composition, shared features and
    rank-abundance plots (they describe whole samples); the ANCOM
    threshold line existed, so it became a switch.
  - *Guide*: plots.rst has a new section "Settings the plots share" and a
    paragraph per plot; figures `tg_volcano_names.png` (enterotypes 1
    against 3, Genera, `--plot-uncorrected-p-values
    --plot-grid --volcano-label-top 5 --plot-dpi 110`) and
    `mg_pcoa_ellipses.png` (coal, `--field Environment --profile-level
    Genus --unclassified remove --plot-type ordination --group-outline
    ellipses --plot-dpi 100`). NEW_FEATURES; CHANGES #97;
    tests/reference/README.md.
  - *Noticed, not changed*: the test renderer (`headless.rs`, feathering
    off) can drop a hairline that falls exactly between two rows of pixels
    (seen for one row of brackets in a screenshot); the figure, the SVG
    and a real window draw it.

- **Volcano plot y axis**: it reached at least 1 and the significance line
  (1.30), so large p-values were drawn in the lowest part of the plot. It
  now reaches only as high as the features (`volcano.rs`); the dashed
  significance line is drawn only inside the axis. New `volcano::YScale`
  (-log10, Linear: the p-value itself, largest at the bottom, 0 at the
  top); "Y-axis scale:" in Configure plot; `--volcano-y-scale`.
- **p-value histogram inset**: it was left out when no p-value was at or
  below its x limit (common for corrected p-values); now drawn empty with
  "No corrected p-value <= 0.05" (`histogram.rs`; CHANGES #95).
- **Zoom**: starts at 100% and Reset returns to 100% (`DEFAULT_ZOOM`; a
  remembered 115% becomes 100% once, `ZOOM_VERSION`, `Saved::zoom_version`).
- **Bar plot "Error bar on average" removed** (`AverageError`, the row in
  Configure plot, `--bar-error`, its tests and docs; the hunks of 11f992a
  reversed).
- **Configure plot: one order of groups, titles on the frame line** (user
  approved the proposal): Figure size; Values ("Field to plot") and other
  data groups; arrangement; what is drawn; Colors; Legend position; Font
  sizes; Other options. Changed panels: extended error bar, post-hoc,
  ordination (`method_groups` closure of `Dialog::ordination`), map, group
  heatmap, co-occurrence (Figure split into Figure size, Sorting, Colors),
  heatmap (Values, Colors), bar (both), box, profile bar, p-value
  histogram, multiple comparison. `titled_group`, `VALUES` in
  plot_config.rs. NEW_FEATURES, CHANGES #96. Noticed, not changed: the
  co-occurrence Features group is wider than the panel (its long "Against
  (...)" label).
- **Configure plot vocabulary** (labels only, plot_config.rs): "p-values
  (corrected)" in the two-sample bar plot; "Dendrogram width/height";
  "X-axis limit"; "Custom limits" (group "X-axis limits"); "Sort by"
  (error bar) and "Order" (heatmaps); "Number of features" (composition),
  "Maximum number of features" (profile bar); "Color scale" (group
  heatmap); groups "Histogram", "Inset size", "Inset histogram"; "Show
  p-values"; "Selected feature against ..." (co-occurrence). A list of
  proposed new settings was given to the user; none is implemented.
- **Box plot Configure plot**: Show choices are "Selected feature", "Most
  significant features", "Features listed below"; Figure size is the top
  group.

NOT committed, DONE: loading metadata or an example opens Multiple groups
(was Two groups); default plots: two samples extended error bar, two and
multiple groups composition bar plot (`PlotKind::available`); loading a
profile or metadata file brings Profile and groups forward
(`bring_profile_panel_forward`; not on a session load; `toggle_frame`
cancels a pending one); `layout::bring_to_front` now opens only the tabs
holding the frame (egui_tiles `make_active` changed other tabs). Test
harnesses set Two groups + extended error bar explicitly. Docs:
quick_start, main_window, example_glacier_streams; CHANGES #94.

NOT committed: the plot selector's groups are in
the order Feature tests: one feature, all features, other methods;
Community tests; Exploratory plots (`PlotGroup::ALL`), and the plots in
each group are alphabetical (`PlotKind::grouped`; the rule putting the
p-value histogram and multiple comparison plots last is gone, with
`checks_the_tests`). plots.rst sections reordered to match; main_window.rst,
NEW_FEATURES. Also NOT committed: the bottom tables are a third less
tall by default (147 of 780 points, were 220; `LAYOUT_VERSION` 8, so a
remembered arrangement is reset once). Before that, committed and pushed:
the plot group "Other analyses"
is "Feature tests: other methods". Before that, committed and pushed:
terminology review. Group A
(panels, group list, parent, undo label, Running/Drawing, log-ratio,
effect-size labels; CHANGES #91) and the v2 wordings 13-19 plus the saved
tables' "rel. freq. (%)" -> "proportion (%)" (CHANGES #92). Item 8 done: "Mann-Whitney U test" and
"Kruskal-Wallis H test" (no hyphen) everywhere (CHANGES #93).

Also NOT committed: the plot group "Describing the
samples" is "Exploratory plots" (`PlotGroup::Samples` in plots.rs).

Before that, committed and pushed: "Difference in proportions" in the
test and effect size lists (`label()` beside `name()`, which keeps v2's
wording for saved tables; CHANGES #90); the Filters and Results headings
are bold (`sub_panel` in app.rs, drawn twice). The diversity results are
listed as items under the name of their test, set apart from the tests
of composition (`community_summary_lines`).

Before that, committed and pushed: the filters are a "Filters"
sub-panel of Feature statistics (the top-level Feature filters section is
gone); docs, NEW_FEATURES and CHANGES #89 follow.

Before that, committed and pushed: the parts of the wizard's result
page are collapsible panels (`section` in wizard_ui.rs is now a
CollapsingHeader, open by default; the bold heading with a line is gone);
a Metadata table button ends the Groups section of Profile and groups. Shorter
labels: "Groups: N groups" in Design (multiple groups); the Community
statistics correlation line without "(set in Feature statistics)"; the
diversity result lines without the test's name in brackets. The Diversity
test list names each choice by the test that runs for the design
(`diversity_choices`, `diversity_test_name` in app.rs): adjusted, the
stratified rank test or ordinal regression and the linear model; a measure
that cannot be computed is named for the adjusted test too (core,
community_analysis.rs). Test `diversity_tests_are_named_as_they_run`.
The results of the community tests are in a collapsible "Results"
sub-panel of Community statistics (open by default).

Before that, committed and pushed: the Statistics frame's sections are
Design (now also holding what is compared: `compared_rows`; shown for two
samples too), Feature statistics, Feature filters and Community statistics
(renamed; CHANGES #89). The app's and the guide's references to the old
names are updated.

Before that, committed and pushed: **ANCOM's two settings moved** from a
section of the Statistics frame (removed, with Run ANCOM and
`ancom_requested`) to the top of the ANCOM table and of Configure plot for
the ANCOM plot (`StampApp::ancom_settings`; both edit `session.ancom`).
ANCOM runs only while its plot is shown or its table is the tab in front
(`ancom_wanted`); `request_ancom` (the assistant) opens the table. The
level is taken when its box is let go. Test
`ancom_runs_only_while_its_table_or_plot_is_shown`. NOT done: recounting
W from kept p-values when only the level changes; not rerunning when only
the order of the groups changes.

Before that, committed and pushed: the wizard's "Adjust for" and the
Statistics panel's are one choice (`sync_wizard_adjust_for` before the
wizard is drawn; `wizard_adjust_for_changed` on both of the wizard's
controls). None is valid: `apply_wizard` sets up the community tests
unadjusted, and for a test of features the recommendation of the same
answers with Design::Independent; the Show buttons are never disabled.

Before that, committed and pushed: "Adjust for" on the wizard's result
page is applied at once (`StampApp::wizard_adjust_for_changed`): fields
chosen set the analysis up as the button does, and None leaves the
analysis unadjusted (it stayed adjusted for the fields last chosen). The
Analysis wizard button is gone from the Statistics section (the wizard
opens from the Assistant menu, Ctrl+G). Test
`adjust_for_in_the_wizard_is_applied_at_once`.

Before that, committed and pushed: wizard result page: headings bold
(drawn twice, the interface font has no bold), 2 points larger, with a line
to the right edge (`section` in wizard_ui.rs); **the "Data used" rows no
longer overlap** when the group tick boxes wrap: they were in an egui Grid,
whose rows are one line high; now `data_row` lays each out with its own
height. Test `the_wizard_result_page_holds_many_groups`.

Before that, committed and pushed: the body text of the wizard's result
page rewritten (76 of its texts, in the recommendation functions of
wizard.rs): no second person ("Report ...", "the selected feature"),
"the measurement" for the metadata value, permuting, proportion, variance
and dispersion for shuffling, share and spread, the idioms replaced, the
four longest "Why" texts shortened, and White's test said to use Fisher's
exact test on pooled counts for sparse features.

Before that, committed and pushed: wizard Step by step: no hint under
the first two headings; "Each sample has an associated measurement, e.g.
pH, age, depth, dose."; the seven question descriptions rewritten; a
question that never applies to the comparison is left out, not greyed
(`Question::applies_to`). The question descriptions start "Identify"
(a test follows) or "Explore" (plots only); the Design hint mentions the
adjusted design; every explanation behind an "i" button (`Choice::info`,
`Setting::info`) and the hover texts of the wizard rewritten: formal,
shorter, for a reader who knows statistics. Result page: the "... analysis"
line under the heading removed, and the Set up this analysis button the
size of its text. Combo boxes of the side panels are as wide as their
longest choice, between `COMBO_MIN_WIDTH` and `COMBO_WIDTH` (were all
132 points; `choose_grouped` in app.rs). Also committed: At a glance drawings 5% smaller
(`GLANCE_SCALE`) and no longer cut off at the edge of their place, and
every other row of a section shaded (`glance` in wizard_ui.rs).

Before that, committed and pushed: in the wizard's At a glance table
every "What it does" starts "Asks whether ..." and "What it assumes" lists
its items in one order (who the samples are; the metadata needed; the data
it suits; the shape assumed; how the data must be prepared; the samples
needed or other limits; notes). The UI test checks the first two columns'
openings. Also committed: **a drawing of its own for each of the 24
tests** (`wizard::Picture`, `Row::picture`; `draw_picture`, `draw_groups`
and `picture_sheet` in wizard_ui.rs): columns of dots by number of groups,
lines for matched designs, green outlines for adjusted ones, the data kind
by where the dots are; Mantel has a drawing of distances. Test
`every_test_of_the_wizard_has_its_own_drawing` (writes
`wizard_pictures.png`).

Before that, committed and pushed: the wizard's **At a glance** page
tidied (no title or note above the table, no "Test" heading, the column
headings on the line of the first section heading, the Show button's
tooltip "Setup analysis with this test"; `glance` in wizard_ui.rs). A
review of the text of the 24 rows (`GLANCE` in wizard.rs) was given to the
user and applied on their word: every "Use it when" now
starts "You want to know ..." and states the question; the conditions it
held moved to "What it assumes"; the Mann-Whitney assumption kept as it
was. "Loaded: N samples (M active)." when samples are left out
(`wizard_ui::loaded_label`). Test
`the_wizard_says_what_each_test_answers_and_how_many_samples_are_active`.

Before that: Latest work, DONE, committed and pushed (2026-12-02): **keyboard
shortcuts rearranged** as the user listed (`shortcut::ALL` in app.rs;
Send plot to window moved to Ctrl+Shift+W because Ctrl+W became the
wizard's; CHANGES #88; test
`keyboard_shortcuts_are_distinct_and_do_what_their_menu_items_do`) and
**a file type for each kind of profile in the Load profile file dialog**
(`platform::profile_filters`). Neither can be tried without a display.
Also DONE, committed: session dialogs name the type "STAMP session
file (*.stm)"; **transparent PNG** (`Figure::without_background`, the
box in the PNG window, `Saved::png_transparent`, `--plot-transparent`);
**linked tables** (`scroll_to_selected` is now a flag per table;
`select_feature_from`; test
`a_feature_clicked_in_one_table_is_shown_in_the_others`). Then, on the
user's choice (committed): the Analysis wizard is Ctrl+G and Load
metadata Ctrl+T, since Ctrl+W and Ctrl+M are the Mac's close and minimise
keys; both are now unused. Also DONE, committed: bottom tabs
default to Metadata, Profile, Results, Community, ANCOM (`LAYOUT_VERSION`
7); View > Assistant removed; View > Assistant activity is now Assistant
> Chat activity (window title too), in a section with Stop sharing.

Before that (2026-11-30): (a) **Group order by drag and drop**: DONE,
committed and pushed. `Groups` (core) has an order (`in_order`,
`alphabetical_position`); `Session::group_order` applied in `grouping()`
and the adjusted-metadata paths; handles (`DOTS_SIX_VERTICAL`), insertion
line and drop in `groups_section` (app.rs); in the Undo snapshot; test
`groups_are_put_in_order_by_dragging`; docs, NEW_FEATURES, CHANGES #87.
(b) **Error bars on group means**: DONE, committed and pushed. Taken to mean the
Bar plot, whose "Show average of each group" draws the group means:
`feature_plots::AverageError` (std. dev., std. error, 95% CI; default
none), "Error bar on average" in Configure plot, `--bar-error`; tests in
`feature_plots.rs`; plots.rst, command_line.rst, NEW_FEATURES. (c)
**Sessions (.stm)**: DONE, committed and pushed. `crates/stamp-gui/src/
session_file.rs` (gzip JSON: profile as SPF text, metadata text, state);
`SessionState`, `session_bytes`, `save_session`, `load_session`,
`open_session_file` in app.rs; `Request::OpenSession`/`Event::Session`;
File menu items; `stamp file.stm`; serde derives on the analysis settings
types in stamp-core; `table_epoch` salts table ids. Tests
`a_saved_session_is_loaded_as_it_was` (pixel-identical window),
`a_session_keeps_the_design_and_the_sample_filter`. Not kept in a session:
plot windows, assistant plots, window size.

Before that: Latest work, DONE, committed and pushed (user requests of
one session): (1) **Fisher's exact test is quick for large counts**: the CLI
test `convert_and_output_file` ran for over two minutes because the
two-sample run on the converted PICRUSt profile added up every table (26
million for one feature); `fisher` in `stats/two_sample.rs` now finds the
tables no more likely than the observed one by bisection and stops each sum
when negligible. New unit tests compare it with the sum over every table
(kept in the test module as `fisher_every_table`); old and new output on
the PICRUSt profile agree to 1e-14. CHANGES #86, NEW_FEATURES. (2) A
**Profile table** button ends the Profile section (`open_frame`). (3) A
separator after Configure plot in the View menu. (4) **Title bar of a plot
window on Windows**: it was near black until the window lost and regained
focus; the window now sends `ViewportCommand::SetTheme` once it has focus
(`PlotWindow::title_bar_themed`). NOT verifiable on Linux: needs a look on
Windows. (5) **About window**: authors "Donovan Parks and Pierre-Alain
Chaumeil" (`ABOUT_AUTHORS`), the icon top right (`stamp_gui::icon()`, moved
from `main.rs`), the description line removed, blank lines after the
version and the authors; test `the_about_window_names_the_version_and_the_authors`.
(6) **Help > Documentation** and **Help > Forum** open `DOCUMENTATION_URL`
and `FORUM_URL` in the web browser (`ctx.open_url`; icons `BOOK_OPEN`,
`CHATS`, font subset rebuilt); opening a browser is not exercised by the
tests.

Before that: **two small changes**: Last task: **two small changes to the Community
section of the Statistics frame** (user). DONE, committed and pushed (2026-11-30). (1) Its
result lines no longer end "(N permutations)" (the number is in the
Permutations control above them; plots and the command line keep it):
`groups_test_summary` in `crates/stamp-plot/src/community_plots.rs`, used by
`community_summary_lines` in `crates/stamp-gui/src/app.rs`. (2) The section
is not shown for two samples (`app.rs`, where the sections are drawn).
Docs: `analyses.rst`, `main_window.rst`, image `gui_community.png`. fmt,
clippy, `cargo test --workspace --release` and Sphinx clean.
Then (user): an **Edit menu** between File and View with Undo, Redo, Copy
image (was Assistant > Copy plot image), Copy feature name and Copy feature
statistics; a **Find features** box in the Feature table; the **Results
table hides the columns of each sample** until "Show sample specific
results" is ticked; a **Results table button** in the Statistics section,
and the three table buttons bring their tab to the front
(`StampApp::open_frame`, `front_wanted`). DONE, committed and pushed (2026-11-30). Code:
`app.rs` (`History`, `track_changes`, `undo`, `redo`, `feature_statistics`,
`matches_search`, `results_columns`), `icons.rs` (three icons; font subset
rebuilt with `scripts/icons/subset.sh`), `assistant/window.rs`. Tests in
`tests/ui.rs`. Docs: `main_window.rst`, `assistant.rst`, NEW_FEATURES, the
`gui_*` images the tests render. Six images the tests do not reproduce
(`gui_configure_plot`, `gui_correction_info`, `gui_custom_plot`,
`gui_metadata_table`, `gui_profile_table`, `gui_select_features`) still
show the old window.

Then (user): **data start unpaired and unadjusted**. The glacier example
no longer opens paired by Glacier with the Wilcoxon signed-rank test: it
opens with the Mann-Whitney U test and *Not paired* (`glacier_settings` in
`app.rs`); new metadata also clears the pair field of multiple groups
(`Session::load_metadata`; it cleared only that of two groups). Test
`glacier_example_loads_with_its_own_settings`; docs
`example_glacier_streams.rst`, NEW_FEATURES. Committed and pushed (2026-11-30).

Before that: **full review of the unit tests of every
statistical method** (user: validate every method against a trusted source,
R > R packages > SciPy/Matplotlib > scikit-bio > authors' implementation;
four kinds of data; the glacier data; flag sources that look wrong). DONE,
committed and pushed to `rust-port` ("Check every statistical method against a trusted source"). At the end: `cargo fmt --check`,
clippy `-D warnings`, `cargo test --workspace --release` (every suite) and
the Sphinx build all clean.
- The scheme, the sources found wanting, deliberate differences and known
  limitations: `tests/reference/README.md`. Scripts `tests/reference/cases_*.R`,
  `cases_python.py`, `common.R`; values `tests/reference/values/*.json`
  (gzip, 1.8 MB); tests `crates/stamp-core/tests/reference_{features,glacier,
  community,adjusted,python}.rs`, `reference_support/mod.rs`,
  `crates/stamp-plot/tests/reference_plot_statistics.rs` (+ test-only code
  in stamp-plot `multi_box.rs`, `scatter.rs`). pixi env: R 4.5.3, SciPy
  1.18.1, scikit-bio 0.7.4 (`tests/reference/pixi.toml`, `pixi.lock`).
- STAMP fixes: CHANGES #85 (a)-(n). Result-changing ones: PERMDISP
  (Anderson/vegan), Storey pi0 (qvalue's estimator, no seed), chi-square
  and Yates, DP interval limits, Games-Howell one constant group.
- Docs: statistics.rst, command_line.rst, example_glacier_streams.rst,
  faq.rst, main_window.rst; images mg_pcoa, mg_nmds, mg_distance_box,
  mg_pcoa_enterotypes, mg_pcoa_colored, glacier_pcoa, gui_community,
  gui_plot_selector, gui_plot_progress; NEW_FEATURES; CLAUDE.md.
- Open, for the user to decide: NMDS (500-iteration cap, single start);
  rank-test rules that follow SciPy rather than R's defaults; three 99%
  Firth upper limits follow logistf's branch (README "Known limitation").
- The Windows package is not rebuilt.

**Idle (2026-11-30).** Last task: **the ten design items of the review**
(user: "Implement all ten items, using your recommended options"), DONE,
**committed and pushed** to `rust-port` (f84a23d, "One design for every
test; plots grouped by the analysis they show"). Builds in
`target/community`. Run at the
end, all clean: `cargo fmt --all -- --check`, clippy (`-D warnings`),
`cargo test --workspace --release` (every suite passed) and the Sphinx
build (`-W`, via `pixi exec`, see memory). The Windows package is not
rebuilt.

What was done (CHANGES #84, NEW_FEATURES, user guide):
- 1. Community tests honour pairing: `CommunityDesign::Groups.subjects`;
  permutations within subjects (PERMANOVA, ANOSIM, PERMDISP, pairwise);
  diversity: Wilcoxon signed-rank / paired t (two groups), Friedman (more).
- 2. One correlation choice: the Community "Correlation" control is a
  label; Mantel and diversity use the analysis's method
  (`Session::community_settings`).
- 3. **Design** section at the top of the Statistics frame: "Samples
  paired by" and "Adjust for". A pair field MAKES the design paired
  (`fit_test_to_pairing`); pairing and Adjust for exclude each other.
- 4. Correlation gains Ordination (colored by the field, Mantel line),
  Composition, Heatmap, Rarefaction, Rank-abundance (window and CLI).
- 5. ANCOM: its own section (test, level, Run ANCOM), `Frame::Ancom`
  table, run on demand (`Session::update_ancom`). Its tests are ANOVA,
  Welch's ANOVA, Kruskal-Wallis only (`stats::ancom::TESTS`; the CLI
  refuses friedman and chi-square-presence).
- 6+7. Plot selector headings: "Feature tests: all features", "Feature
  tests: one feature", "Community tests", "Describing the samples", "Other
  analyses".
- 8. Wizard: design question for communities, diversity and a numeric
  variable; At a glance rows for adjusted tests and multi-factor
  PERMANOVA; Mantel under whole communities; its rows read "Samples paired
  by" (were "Pair field" / "Subject field").
- 9. Assistant `set_analysis` (pair_field, adjust_for, community
  settings) and `get_results` (`table: community|ancom`).
- 10. `stamp-cli community --group1/--group2/--pair-field`.
- Also: the alpha diversity plot can join paired samples (Configure plot,
  `--box-pairs`); the Chao1 "needs counts" row names the paired test.
- Docs: `analyses.rst` (Design, ANCOM sections; labels `design`,
  `ancom-analysis`), `statistics.rst` (label `paired-community-tests`),
  `plots.rst` (reorganised under the five headings), `main_window.rst`,
  `command_line.rst`, `wizard.rst`, `choosing_a_test.rst`, `changes.rst`,
  `assistant.rst`, `example_glacier_streams.rst` (paired community tests;
  PCoA colored by pH, `images/glacier_ph_pcoa.png`). Images regenerated
  from the `STAMP_SCREENSHOTS` run: `gui_community`, `gui_plot_selector`
  (test screenshot `plot_selector_open`), `gui_plot_progress`,
  `gui_wizard_*`; new `gui_design` (`adjusted_odds_ratios`) and `gui_ancom`
  (`ancom_table`).

Noted, not asked for: a partial Mantel test; the manuscript
(`/srv/projects/donovan/stamp/manuscript/manuscript.md`) does not describe
covariates, the Community section or these design changes.

**Review fixes (2026-11-29, the color-scheme session). The user asked
for a full review of the Community changes and of covariate adjustment
(e4d20ce), then "Fix every bug listed". Items 1-4 below are FIXED (with
tests, docs, CHANGES #83; R reference lines added); item 5 (logic and
design suggestions) is NOT done and awaits the user's decisions.
Committed and pushed with the Community section (2026-11-30, "Community
tests: a section, table and command of their own; review fixes"); the
Windows package is not rebuilt. Findings as reported:**
1. `adjusted.rs` ordinal regression: a feature that separates the groups
   (e.g. absent from one group) "did not converge", p = 1 (glacier, Genus,
   Hemisphere, `--test mann-whitney --adjust-for pH`: 2114 of 5015; R's clm
   gives small p). Fix: converge on the likelihood. In pushed e4d20ce.
2. `adjusted.rs` Firth: step cap + 1000 iterations returns an unconverged
   fit with no note for badly scaled numeric covariates (Age + 1e6, dates
   as YYYYMMDD). Fix: centre/scale numeric covariate columns; flag the
   iteration limit.
3. `permanova.rs` (uncommitted) and `constrained.rs` marginal tests (pushed
   a414205): when the tested field is partly nested in a given field
   (coal: Environment given Company) the permuted bases gain rank and
   p ~ 1 (vegan `anova(by="margin")`/adonis2: 0.06). Also the null is
   vegan's permutest(Condition) scheme, not by="margin" as the docs say.
   Fix: permute the response against fixed full/reduced bases
   (anova.ccabymargin); also removes the always-zero `given_ss` cost.
4. Smaller: wizard Adjusted design with no field applies an unadjusted
   t-test; "NA" makes a numeric covariate categorical; left-out count
   includes samples outside the analysis; wizard texts still say the
   distance is in Configure plot; stale test lines while the feature
   analysis reruns; job key reruns permutations for the diversity test;
   `--permutations 0` accepted by plot commands; "-0" R-squared; two-group
   diversity note dropped; duplicate `--adjust-for` names; MG panel label
   "Eta-squared" when partial.
5. Logic: community tests ignore pairing (regression for the alpha plot
   vs #78); two "Correlation" choices in correlation mode (CLI uses one);
   Adjust for sits in the feature section but drives both; no ordination
   in Correlation; ANCOM and co-occurrence still own their tests in
   Configure plot; two-sample Bar plot under "One feature"; assistant
   cannot set Adjust for or community settings; At a glance table lacks
   adjusted tests / multi-factor PERMANOVA and files Mantel under
   relationships.


Idle. **Finished and committed** (2026-11-30, the color-scheme session): **Community section.**
User asked: community-level tests get their own place, separate from the
per-feature tests: a Community section in the Statistics panel (distance,
permutations; runs PERMANOVA, ANOSIM, PERMDISP whatever plot is shown); a
results table of the overall tests and every pairwise comparison, savable
like the other tables; a command-line command that reports them without a
plot; the line above the ordination plot stays, as a view of those
results; multi-factor PERMANOVA with "Adjust for". Agreed design (my
proposal, user said "Yes, build it"): Mantel and diversity tests move
there too; the alpha diversity plot gets its own test choice (rank test by
default) instead of the analysis's test; db-RDA/CCA tests stay with the
ordination plot; distance/normalisation/permutations move from Configure
plot to Statistics > Community; CLI flags become analysis flags.

Plan / progress:
- [x] core `stats/permanova.rs` (multi-factor PERMANOVA on Gower's matrix,
  adonis2 by="margin"; matches vegan exactly, incl. permuted F; R lines
  added to reference_values.R)
- [x] core `stats/community_analysis.rs` (CommunitySettings, DiversityTest,
  CommunityDesign, CommunityAnalysisRun, CommunityResults,
  diversity_test, alpha_values); `PairwiseRun::of(test, ..)`;
  `permanova_r2` moved to core; `Covariates::term_columns`;
  `table::community_table`
- [x] GUI: Session community settings + job per mode
  (`update_community`, `community_outcome`, cancel/rerun); Statistics >
  Community section; status bar progress; `Frame::Community` (Community
  table, LAYOUT_VERSION 5); plots read results (ordination notes for
  PCoA/NMDS, distance box PERMDISP p-value, Mantel); alpha plots use
  DiversityTest; distance/normalisation/permutations removed from
  PlotSettings (Saved::community); wizard sets the diversity test;
  assistant description lists the community results
- [x] CLI `community` command (`--numeric`, `--method`, `--adjust-for`);
  `CommunityArgs` (`--distance`, `--rarefy`, `--permutations`,
  `--diversity-test`) flattened into PlotArgs
- [x] tests (core, plot, GUI `community_tests_have_their_own_section_and_table`,
  CLI `the_community_command_tests_whole_communities`); docs (analyses
  "Community tests" section, statistics, plots, main_window,
  command_line, choosing_a_test, wizard, faq, glacier example, changes);
  images gui_community.png, gui_plot_progress.png (now NMDS),
  mg_nmds.png, mg_distance_box.png; NEW_FEATURES; CHANGES #82; Sphinx
  build passes with -W (via `pixi exec --spec sphinx ...`).
- [x] fmt, clippy and `cargo test --workspace --release` pass (builds in
  `target/community`). Committed and pushed; the Windows package is
  not rebuilt. Left for later: partial Mantel test; a numeric-field
  PERMANOVA without covariates; the manuscript (outside the repo) does not
  describe the Community section.

Before this task: Idle. Finished and committed (2026-11-29, the covariate-adjustment
session; test lists renamed to the adjusted methods afterwards): **covariate adjustment** ("Adjust for"), items 1-3 of the plan:
linear model, Firth logistic regression on presence/absence, rank-based
adjusted tests. fmt, clippy and `cargo test --workspace --release` pass.
Labels chosen without asking (open to
change): table headings "Difference between means (adjusted)", "Odds
ratio", "Effect size (partial eta-squared)", "Partial correlation (r)";
CI method "DP: linear model" / "OR: profile likelihood"; feature-table
headings "Odds ratio", "Partial eta-squared", "Partial correlation".

Decisions (asked of the user, 2026-11-29):
- Rank tests: both. Automatic: exactly one categorical covariate ->
  stratified (blocked) Wilcoxon / stratified Kruskal-Wallis (= coin
  wilcox_test / kruskal_test with `| block`, asymptotic); otherwise
  ordinal (proportional-odds) regression with likelihood-ratio test.
- Covariates: any number of fields, categorical or numeric (numeric if
  every non-empty value is a number). Samples with an empty value in a
  chosen covariate are left out; the number left out is reported.
- Test names follow the method that runs (user, 2026-11-29, revised):
  with covariates set the test list offers only the adjustable tests,
  named "Linear model", "Logistic regression (Firth)", "Stratified
  Wilcoxon test" / "Stratified Kruskal-Wallis test" (one categorical
  field) or "Ordinal regression" (numeric or several), "Partial
  correlation (Pearson)"; other tests are hidden. A chosen test with no
  adjusted form switches to the nearest (Welch/White -> t-test, Welch's
  ANOVA -> ANOVA, Spearman -> Pearson; paired tests and Friedman kept
  and refused). Results say e.g. "Ordinal regression, adjusted for Age,
  Sex"; the CLI keeps --test values and prints "Test: ...; it replaces
  the Mann-Whitney U test."
- Modes: two groups, multiple groups, correlation (Pearson only ->
  partial correlation; no logistic in correlation mode).
- Linear model effect: adjusted difference in mean proportions (%) with
  t-based CI; multi-group partial eta-squared; correlation partial r.
  CLR changes only the p-value (model on CLR values).
- Logistic: Firth penalised likelihood throughout, penalised LR test,
  adjusted odds ratio (group 1 vs 2) with CI as the effect size; plots
  reuse the two-sample odds-ratio display (mirrored bars; volcano
  log2(Odds ratio)).
- Adjusted rank tests' effect size: the LM adjusted difference and CI.
- Papers read (Methods): Wirbel et al. 2024 (coin wilcox_test
  `feature ~ label | confounder`; LM via lmer random effect, fixed
  effect "little difference"); Pelto et al. 2025 (ORM/Wilcoxon,
  MaAsLin2/t-test on log TSS, LogR on presence/absence).

Plan / progress:
- [x] core: stats/adjusted.rs (design matrix, QR least squares, Firth
  logistic, stratified rank tests, ordinal regression), Covariates,
  Metadata::leave_out_missing, profiles carry `covariates`, wiring in
  GroupRun / MultiGroupRun / CorrelationRun; results carry `adjustment`
  and `test_name()`; GroupResults::effect_is_odds_ratio()
- [x] R reference values (lm, logistf, coin, ordinal::clm; end of
  reference_values.R; r-coin, r-logistf, r-ordinal added to pixi.toml)
  + core tests (all match). coin ranks over all samples (not within
  strata) and conditions on strata; matched.
- [x] GUI: session `adjust_for` per mode (GroupState, MultiState,
  CorrelationState), Session::set_adjust_for / adjustment_problem;
  app.rs "Adjust for:" control (adjust_for_control), tests greyed out
  (choose_allowed), left-out note; StampApp::set_adjust_for. Table
  headings (table.rs group_effect_heading etc.), plots (odds ratio as
  two-sample ratio display; volcano log2(Odds ratio)).
- [x] CLI --adjust-for (two-groups, multi-groups, correlation) + tests
  (cli.rs tests_can_be_adjusted_for_other_fields,
  adjusted_odds_ratios_are_plotted_as_ratios). Builds use
  CARGO_TARGET_DIR=target/adjust (another session builds in target/).
- [x] wizard: Design::Adjusted (third design card, "No, but another
  variable differs between the groups"), Wizard::covariates picked on the
  data step and result page; Mostly absent -> logistic regression
  (user, 2026-11-29). Assistant describe.rs lists the fields.
- [x] GUI tests: session analyses_can_be_adjusted_for_other_fields,
  wizard adjusted_paths_end_on_the_adjustable_tests, ui.rs
  adjusted_tests_keep_every_plot_usable.
- [x] docs: statistics.rst (new section "Adjusting for other variables",
  label `adjusting`), analyses.rst, command_line.rst, wizard.rst,
  choosing_a_test.rst, changes.rst; NEW_FEATURES; CHANGES #81.
- [x] full test run, fmt, clippy pass; Sphinx not installed here (docs
  build not run). ui.rs filter_is_named_for_q_values... pixel offset moved
  down one row for the new "Adjust for" row.

Previous status (before this task):

Finished and committed (2026-11-29, the color-scheme session): **constrained
ordination**. The PCoA and NMDS plots are now one "Ordination plot"
(`PlotKind::Ordination`, settings `ordination_method`, `ordination`,
`ordination_show_tests`, `ordination_variables`) with Method PCoA, NMDS,
db-RDA, CCA. CLI: `--plot-type ordination --ordination ... --constrain
A,B` (old plot types removed; user: no CLI backward compatibility).
Decisions: negative eigenvalues left out (= vegan capscale); samples at
weighted-average scores, scaling 1; arrows = correlation x sqrt(eigenvalue);
tests: model + each variable given the others (vegan by="margin", permuted
statistics reproduced exactly); no per-axis tests. Fixed-scale plots pad an
axis shorter than 25% of the longest.
Done: core `stamp-core/src/stats/constrained.rs` + vegan reference values
(end of tests/reference/reference_values.R); stamp-plot (biplot arrows and
centroids in ordination_plot.rs; OrdinationMethod, explanatory_variables,
CommunityJob::Constrained in community_plots.rs); GUI merge (plots.rs,
plot_config.rs, wizard, assistant); CLI; tests; docs (plots.rst,
statistics.rst, command_line.rst, glacier example, others), NEW_FEATURES,
CHANGES #79; doc images glacier_db_rda.png (stamp-cli, dpi 100) and
gui_plot_selector.png. Arrow names that would cross a panel edge are moved
inside it. fmt, clippy and all tests pass. The Sphinx build was not run
(Sphinx is not installed here).

Finished and committed (2026-11-28, the color-scheme session): **the
alpha diversity plot uses the analysis's test** (Statistics panel /
`--test`) instead of always Kruskal-Wallis: `community_plots::AlphaTest`
(`TwoGroups(GroupTest)`, `MultipleGroups(MultiGroupTest)`) with
`p_value`, falling back to Mann-Whitney / Kruskal-Wallis for presence
tests, White's, and paired/Friedman with unequal groups, and naming the
test it replaces. GUI `community_plot` and CLI `community_figure` pass it.
The wizard's diversity recommendation now sets Mann-Whitney (two groups)
or Kruskal-Wallis + Dunn (more). Docs: plots.rst, statistics.rst,
wizard.rst; CHANGES #78. Tests: community_plots
`the_alpha_diversity_plot_runs_the_analysis_test`, ui
`community_plots_for_groups`.

Finished and committed (2026-11-27, the color-scheme session):
- **"Labels for:" on the Bar plot and the Heatmap** (`labels:
  composition::Labels`; Each sample by default, as before) and **"Bar width
  (%)"** on the bar plot (`bar_width_percent`, 45 = v2's width; bars are
  now centred in their columns, CHANGES #76). CLI `--bar-labels`,
  `--bar-width`, `--heatmap-labels`. Composition already had Labels for;
  no other group plot writes sample names along an axis (rarefaction names
  its curves and can draw them per group).
- **Configure plot**: the button beside the plot selector is gone; the
  frame is shown at start (a tab behind Profile and groups;
  `Saved.show_plot_config`, true when missing) and is in View, under
  Statistics (Phosphor paint-brush icon, subset regenerated).
- **Zoom** shows its percentage beside the slider; click to type one
  (`parse_zoom`).
- **Shared features tooltip** says "Common only to X" with the prevalence
  rule ("found in at least 50% of its samples, and in less than 50% of
  those of every other group"); docs example reworded.
- Docs: plots.rst, main_window.rst (gui_main_window.png, gui_frames.png
  regenerated), command_line.rst, NEW_FEATURES, CHANGES #76.
- Follow-up (same session): tooltip shortened ("Common to X: in >=50% of
  its samples and <50% of samples from other groups"); **presence and
  absence filters** in the shared features plot (`shared_features::Rule`,
  `Options::{presence_filter, absence_filter, absence_threshold}`,
  `Data::left_out`; CLI `--no-presence-filter`, `--absent-below`);
  "Proportion of sequences (%)" -> "Proportions (%)" and "Number of
  sequences" -> "Raw values" (CHANGES #77; rarefaction x axis kept);
  Profile table Show: "Raw values".
- Doc figures regenerated for the new axis titles and shared-features
  note: tg_bar, tg_box, mg_box_features, mg_heatmap (Enterotypes 1-3,
  `--unclassified retain --significance 0.05`), mg_composition,
  mg_rank_abundance (`--rank-curves groups`), mg_shared_upset,
  tg_shared_venn (Core vs Produced water; its counts now agree with the
  UpSet plot), ts_extended_error_bar (`--effect-size-filter
  diff-between-prop=0.5 --plot-legend lower-center`, dpi 100), ts_bar,
  ts_profile_bar (`--significance 0.05`), glacier_reach_pairs, glacier_ph.

Finished and committed (2026-11-27, the glacier/example-data session):
**Alpha diversity plot: level on the axis, box/violin/swarm; R2 with
PERMANOVA.**
- The plot is named "Alpha diversity plot" (was "... box plot";
  `PlotKind::name`, wizard). Its value axis reads "<measure> (<level>)",
  from the new `Community::profile_level`; it has no title unless the
  samples were rarefied (the title is then that note). `box_plot` and
  `multi_box::panels` draw no title for an empty `FeatureData::feature`.
- `feature_plots::BoxStyle` (Box, Violin, Swarm) in `BoxOptions::style`,
  drawn by `multi_box::draw_box` (`violin_profile`: Gaussian KDE,
  Silverman bandwidth, cut at the data's range; `swarm_offsets`: beeswarm,
  squeezed if it does not fit). "Plot style:" in Configure plot for the
  Box plot and the Alpha diversity plot (the latter also gained "Show
  every sample as a point" and "Point size"); `--box-style` (PlotArgs) on
  the command line for both.
- `community_plots::permanova_r2`; the PERMANOVA line reads
  "PERMANOVA: pseudo-F = 6.060, R² = 0.312, p = ...".
- Tests: multi_box.rs (three new), community_plots.rs
  (`alpha_diversity_by_group`, the PCoA test), cli.rs
  `every_plot_type_can_be_drawn`, ui.rs `community_plots_for_groups`.
- Docs: plots.rst (the section, with mg_alpha_diversity/violin/swarm.png),
  statistics.rst (R2; the coal example's numbers, which had been left at
  their values from before the Unclassified change), command_line.rst,
  choosing_a_test.rst, wizard.rst, example_glacier_streams.rst,
  NEW_FEATURES; mg_pcoa.png regenerated.

Finished and committed (2026-11-27, the color-scheme session):
**Classic light is the default color scheme, and the Results table is
shown at start** (cb3825a). Follow-up: a stored
Dark from before (the old default) becomes Classic light once
(`Saved.scheme_version`, `SCHEME_VERSION` = 1, in `Saved::up_to_date`);
the first layout pass at start does not bring newly shown frames to the
front and puts the Metadata table in front (`layout_started`,
`sync_visibility(.., bring_forward, ..)`). Tests:
`an_earlier_default_scheme_becomes_classic_light`,
`the_metadata_table_is_in_front_at_start`.

Also: **the group legend of the PCoA/NMDS and correlation
scatter plots shows each group's marker** (shape and color) when groups
have their own shapes (`axes::marker_legend`/`marker_legend_at`; swatches
otherwise). Tests `the_legend_shows_the_shape_of_each_group` in
ordination_plot.rs and correlation_plot.rs. plots.rst; figures
regenerated with stamp-cli --plot-dpi 100 (110 for enterotypes):
mg_pcoa.png and mg_nmds.png (coal, --field Environment --profile-level
Genus --unclassified remove; nmds --plot-legend upper-right),
mg_pcoa_enterotypes.png (--where Enterotype=Enterotype 1/2/3,
--profile-level Genera --unclassified remove), glacier_pcoa.png (the
command in example_glacier_streams.rst). The PCoA figures now also list
pairwise PERMANOVA, as the plot does today.

Also: **composition bar plot: Unclassified segment, Show
Other / Show Unclassified, Label angle.** `composition::Data.unclassified`
(the set-aside share, 100 minus the features, from `from_profile`;
averaged by `by_group`, carried by `reordered`); features named
unclassified join it in `plot` (dark grey `UNCLASSIFIED_COLOR`, top of the
stack). `Options.show_other`, `show_unclassified` (true), `label_angle:
Option<f64>` (None = 30 degrees for groups, auto for samples; `slanted`).
The axis reaches the tallest drawn stack. Configure plot rows in
plot_config.rs. Tests in composition.rs. plots.rst, NEW_FEATURES;
mg_composition.png regenerated (enterotypes, Genera, default unclassified,
dpi 110). No CLI flags (the CLI has no composition options).
Other is (164,164,164) and Unclassified (216,216,216) by default; the
color of Unclassified is a preference (`PlotSettings.unclassified_color`,
Preferences "Color of Unclassified:", restored by Restore defaults; passed
to the plot through `composition::Options.unclassified_color`, which is
`#[serde(skip)]`, by `plots::composition_options`; in the assistant's
shared option fields). Tests: composition.rs, ui.rs
`unclassified_is_drawn_in_the_color_of_the_preferences`. main_window.rst.

Finished and committed (2026-11-27, the glacier/example-data session):
**The Unclassified setting: new default, applies everywhere, reworded, and
a Pool option** (CHANGES #74, #75).
- `stamp_core::Unclassified` is now Retain, Remove, ProportionsOnly (was
  FrequencyOnly) and Pool, with `Unclassified::ALL`, `name()` (the labels
  of the window: "Retain unclassified features", "Remove unclassified
  features", "Use only for calculating feature proportions", "Pool into a
  single feature"), `is_unclassified_feature` and `POOLED_UNCLASSIFIED`.
  Pool is made in `ProfileTree::profile` (profile.rs): one feature
  "Unclassified", or "Unclassified (Parent)" per parent category when a
  parent level is set.
- Default is ProportionsOnly: `Session::default` and `--unclassified`
  (values retain, remove, proportions-only, pool; frequency-only is gone).
- Community analyses follow the setting: `Community::from_tree` and
  `rarefaction::Data::from_tree` (stamp-plot) take it; `CommunityTable`
  (diversity.rs) has `set_aside` (what of each sample is in no feature,
  under ProportionsOnly), `distances`/`distance_run` (Bray-Curtis and
  Euclidean on proportions of the whole sample), `alpha_abundances` (the
  set-aside part as one more category, as when pooled; rarefaction maps
  ProportionsOnly to Pool for the same reason). shared_features.rs and
  rank_abundance.rs no longer drop unclassified features by name. The GUI's
  ordination and Mantel cache keys include the setting (plots.rs).
- Tests written under Retain set it explicitly (ui.rs `Harness::enterotypes`,
  the coal tests, assistant.rs `enterotypes`, five cli.rs tests). New
  tests: profile.rs `unclassified_features_are_pooled_into_one`;
  diversity.rs `community_tables_follow_the_treatment_of_unclassified_
  features`; import_examples `unclassified_categories_count_in_totals_but_
  are_not_features`; cli.rs `unclassified_categories_are_used_only_for_
  frequencies_by_default` and `every_analysis_follows_the_treatment_of_
  unclassified_features`; ui.rs the same name, and the default asserted in
  `built_in_example_and_opened_files_are_loaded`.
- Glacier example under the new default: 1,392 named families (1,936 with
  the unclassified ones), 37 differ between reaches (was 23), 806 between
  ranges (was 1,038), spread differs for 673 (was 814); family PCoA
  PERMANOVA pseudo-F 6.85 (was 6.87), PERMDISP p 0.75.
- Docs: input_files.rst (the section on Unclassified), command_line.rst,
  quick_start.rst, plots.rst, statistics.rst, wizard.rst,
  example_glacier_streams.rst, the example's readme, NEW_FEATURES; figures
  tg_extended_error_bar.png, glacier_reach_families.png and
  glacier_pcoa.png regenerated.
- NOT redone: other docs screenshots that still show an "Unclassified"
  row (made with Retain); the manuscript analyses in
  /srv/projects/donovan/stamp/glacier-fed (run_analyses.sh uses the CLI
  default, so a rerun now gives numbers different from GLACIER_FED.md, at
  species level especially, where 72% of the coverage is unclassified).

Finished and committed (2026-11-27, the glacier/example-data session):
**Profile table**. New frame `Frame::ProfileTable` ("Profile table", View
menu, icon GRID_FOUR added with scripts/icons/subset.sh), a tab along the
bottom with the Metadata and Results tables; `LAYOUT_VERSION` 4, so
remembered layouts start again from the default. Data and logic in the new
`crates/stamp-gui/src/profile_table.rs` (`ProfileTable::build/order/to_tsv`,
`CellValues`, `cell_text`; unit tests there); drawn by
`StampApp::profile_table_panel` in app.rs; the table is cached under a hash
of what it is made from (`StampApp::profile_table`). Follows the session's
profile level, parent level and unclassified setting; all samples, or only
the active ones. Public methods for tests: `show_profile_table`,
`set_profile_table_values`, `set_profile_table_columns`,
`search_profile_table`, `sort_profile_table`, `profile_table_order`.
`Saved::show_profile_table`. ui.rs
`the_profile_table_shows_the_values_of_the_loaded_profile`; main_window.rst
(with images/gui_profile_table.png), NEW_FEATURES. fmt, clippy and the
workspace tests pass.

Finished and committed (2026-11-27, the layout/assistant session):
**composition bar plot options**. stamp-plot `composition.rs`:
`SampleOrder` (Composition = UPGMA leaf order, the default; Name,
DominantFeature, MetadataField with `Options::sort_field` and
`Data::sort_keys` filled by plots.rs `composition_sort_keys`; File),
`Labels` (Groups = one per group at 30 degrees, Samples, None; replaces
`label_bars`), `group_space` (points, default 6). Configure plot rows;
DEFAULTS_VERSION 3. Tests in composition.rs; plots.rst, NEW_FEATURES;
docs image mg_composition.png regenerated (stamp-cli, dpi 110).

Finished and committed (2026-11-27, the layout/assistant session):
**Classic light color scheme** (STAMP v2's colors, sampled from a v2
screenshot): `ColorScheme::ClassicLight`, `classic_light()` in theme.rs;
the scheme shown is kept in egui's memory (`ColorScheme::of`) so the plot's
central panel is white in it (`ColorScheme::plot_area`, app.rs plot_panel).
ui.rs `color_schemes` covers it; main_window.rst, NEW_FEATURES, CHANGES #27.

Finished and committed (2026-11-27, the layout/assistant session):
**wizard Feature choice**. "Feature" in the wizard's Data used when a
recommended plot shows one feature (`PlotKind::uses_selected_feature`),
from `Facts.features` (every feature at the profile level, alphabetical);
choosing calls `select_feature`, which now also scrolls the Feature table to
it (`scroll_to_selected`). Test in `the_wizard_lets_the_data_used_be_chosen`;
wizard.rst, NEW_FEATURES; wizard screenshots refreshed. Then: search box in
the Feature list (`pick_searching` in wizard_ui.rs; Enter picks the first
match).

Finished and committed (2026-11-27, the layout/assistant session):
**Assistant menu**. Analysis wizard moved from Help to the top of the
Assistant menu (own group); the Copy items moved to their own group just
above Undo; `apply_wizard` calls `remember_for_undo`, so Undo assistant's
last change undoes the wizard's set-up (test in
`documentation_screenshots_of_the_wizard`). Docs: wizard.rst,
choosing_a_test.rst, assistant.rst, NEW_FEATURES. Then: Solarized Light and
Dark color schemes in theme.rs (palette copied, not the egui_solarized
crate, whose light scheme is marked dark), ui.rs `color_schemes`,
main_window.rst, NEW_FEATURES, CHANGES #27. Then: wizard data choices:
Profile level drop-down on the Comparison page (`data_summary`); "Data used"
section on the result page (`wizard_ui::data_used`: samples, groups, pair or
subject field, group tick boxes, numeric field), rows removed from "What
will be set"; `StampApp::wizard_will_change` keeps a snapshot from before
the wizard's first change so undo covers it; test
`the_wizard_lets_the_data_used_be_chosen`; wizard.rst, NEW_FEATURES. Then:
Parent level drop-down; "i" buttons for Parent level, Profile level and
Group field (`wizard::Setting`, `Wizard::setting_info`, `setting_info` in
wizard_ui.rs); every "i" tooltip shows the full explanation
(`explanation_tip`). Plot list: the line before the checks on the tests
(p-value histogram, multiple comparison plots) removed; they stay last.
Then: group ticks switch samples off (`Session::set_group_ticked`,
`group_members`, `samples_switched`; active_groups = groups with a sample
switched on; every group starts ticked; multi-group tests skip one-sample
groups, `MultiState::too_small`, shown in the Statistics panel; wizard
`Facts.groups` only groups of 2+; assistant `set_analysis` groups switch
samples). Docs: main_window.rst, faq.rst, quick_start.rst, CHANGES #73.

Finished and committed (2026-11-27, the layout/assistant session): **two-sample test
order**. Asked for: list the preferred tests first and say the others are
kept for compatibility. Done: `SampleTest::PREFERRED`/`OTHERS` (two_sample.rs,
with a test that the z-test gives the chi-square p-value), grouped combo in
the GUI (`choose_grouped`), CLI value order, statistics.rst note,
command_line.rst, CHANGES_FROM_PYTHON #72. fmt, clippy and the full test
suite (668 tests) pass.
Then: the analysis wizard stays an egui::Window, now in the foreground
order, stays open after Set up / Show (`apply_wizard` no longer closes it),
and has a Close button at the bottom (a separate system window was tried
and reverted at the user's request). Docs: wizard.rst, NEW_FEATURES. Plot windows: Close button
removed, Save as PNG/SVG/PDF buttons (PNG asks the resolution in that
window; `png_resolution_dialog`, `save_vector_plot` in app.rs).

Finished and committed (2026-11-27, the layout/assistant session):
**color schemes, menus, assistant dialog, wizard reasons**. Done:
`crates/stamp-gui/src/theme.rs` (`ColorScheme`: Dark, Light and the four
Catppuccin flavours, palettes copied from catppuccin-egui, which does not
support egui 0.37); Preferences > Color scheme (Restore defaults resets it),
Settings > Dark mode removed, `Saved.color_scheme` (old `dark_mode` still
read); View menu: Reset layout removed, Results table under Feature table,
Assistant and Assistant activity (moved from the Assistant menu) in a group
of their own; the "Open <assistant>" dialog and its Preferences option
removed (opening installs if needed), "What is shared" section in
assistant.rst; wizard reasons for unavailable choices shortened to the fact.
Wizard At a glance: more space after the intro, after "Loaded:" and above
each Show button; docs image gui_wizard_glance.png refreshed.
Tests: theme.rs unit tests, ui.rs `color_schemes`. fmt, clippy and the full test suite (666 tests) pass.

Finished and committed (2026-11-26, the citation-analysis session): **Welch's ANOVA and
the Brown-Forsythe test of equal spread**. Asked for: implement both, update
the analysis wizard, all documentation, unit tests, and
/srv/projects/donovan/stamp/manuscript/manuscript.md (outside the repository). Done:
stamp-core `MultiGroupTest::WelchAnova` and `multi_group::brown_forsythe`
(R reference values in tests/reference/reference_values.R, unit tests in
multi_group.rs), `MultiGroupRow.spread_p_value`, `results::SpreadSummary`
(10% rule), table column `SPREAD_HEADING` last (after sample columns);
CLI `--test welch-anova`, stderr summary and caution, cli.rs test; GUI
summary/caution under the statistics (`StampApp::spread_note`), Welch's
ANOVA switches Tukey-Kramer to Games-Howell; wizard `Facts.spread`/
`spread_clr`, recommendation and texts, wizard.rs and ui.rs tests. Docs:
statistics.rst (Welch's ANOVA, "Equal spread" section), analyses,
choosing_a_test, wizard, changes, command_line; NEW_FEATURES;
CHANGES_FROM_PYTHON #71; WIZARD_PLAN gaps marked done. Manuscript: Table 1
rows, wizard paragraph; methods_outline and results_outline notes (citation
candidates Welch 1951, Brown & Forsythe 1974 listed, not cited). fmt,
clippy, Sphinx -W and the full release test suite pass. Separate from the PICRUSt2
task below (another session); this one does not touch import code.

Finished and committed (2026-11-26): **PICRUSt2 functional profiles**.
Asked for: read PICRUSt2's functional profiles; find a 16S data set, run it
through PICRUSt2, add tests. Done: `import/picrust2.rs` and four
`ProfilerFormat`s (`picrust2-functions`, `-pathabundance`,
`-pathcoverage`, `-contributions`): unstratified functions (heading EC, KO,
COG, Pfam, TIGRFAM or Function, from the ids), pathways (coverage told by
values in 0..1, same header as abundance), contributions long (taxon_function_abun)
or wide (`function|pathway, sequence`), descriptions as `<id>: <desc>`.
Sequence names become `<ASV> (<function>)` (one parent per name). Data:
PICRUSt2 2.6.4 (pixi env in the session scratchpad `picrust2/`, reference
files installed by hand from the package's post-link script) on the
tutorial's chemerin_16S (24 mouse stool samples, 37 ASVs);
`examples/input_file_formats/PICRUSt2/chemerin` (wide stratified run,
--coverage, descriptions, metadata) and `chemerin_4_samples` (long
contrib tables, EC and pathways, from a 4-sample run; full-size ones are
4-7 MB); `make_picrust2_outputs.sh`. Tests: unit tests in picrust2.rs (6),
`tests/picrust2_chemerin.rs` (7, values against PICRUSt2's and
contributions adding up), cli.rs `picrust2_outputs_are_read`, ui.rs
`a_picrust2_output_directory_loads_the_chosen_table`. Docs:
input_files.rst (format, versions, PICRUSt2 section, examples),
command_line.rst, PROFILER_FORMATS.md, examples README, NEW_FEATURES;
tool lists in CLI help and GUI messages.

Finished and committed (2026-11-26): **removed the browser (WebAssembly)
build**. Asked for: STAMP is now only a desktop (Linux, Windows, macOS) and
CLI tool. Done: wasm32 code paths removed (platform.rs is now synchronous
native dialogs, no async/run_now; jobs.rs threads only; main.rs, app.rs,
assistant/*); wasm-only deps, trunk files (index.html, initializer.js,
Trunk.toml), the `web` profile and the wasm target in rust-toolchain.toml
removed; stamp-plot's optional `png` feature and `svg::to_svg_with_font`
(+ base64) removed, resvg always on; release profile `strip = "symbols"`
(GUI 44.8 -> 34.8 MB, CLI 16.0 -> 12.2 MB on Linux); CI/release workflows
without the web jobs; Pages publishes only the docs, with a redirect from
the site root to docs/. Docs: CLAUDE.md, README, NEW_FEATURES,
CHANGES_FROM_PYTHON (behaviour changes 25 and 51 marked removed, White's
test open question dropped), RELEASING, docs/site (installing, faq,
assistant, main_window, input_files, index, changes), scripts READMEs.
docs/ASSISTANT_PLAN.md and LAYOUT_PLAN.md left as historical plans. Checks:
fmt, clippy (native), full release test suite, Sphinx -W all pass.

Previous task, finished and committed (2026-11-26, the glacier-fed stream session):
**glacier-fed streams replace the Eggerthellaceae examples**. Asked for:
add the 158 analysed glacier-fed stream samples and metadata as an example
data set; remove the Eggerthellaceae data sets as examples. Done:
`examples/GlacierFedStreams/` (glacier_streams.spf, 158 samples x 12,446
species rows, Domain to Species, SingleM coverage; metadata 38 columns;
readme.txt), written by
`/srv/projects/donovan/stamp/glacier-fed/scripts/make_example.py` from the
data set documented in that directory's GLACIER_FED.md.
`examples/Eggerthellaceae/` and docs/site/images/egg_*.png deleted (git
rm). GUI: `Example::GlacierFedStreams` ("Glacier-fed streams") replaces the
two Eggerthellaceae entries (build.rs compresses the two files, 890 kB in
the binary against 550 kB before); it opens in Two groups at Family level,
Downstream vs Upstream, Wilcoxon signed-rank paired by Glacier,
Benjamini-Hochberg (`glacier_settings` in app.rs), correlation field pH.
Tests: ui.rs `glacier_example_loads_with_its_own_settings` (23 families at
q <= 0.05, paired box plot, map), import_examples.rs
`glacier_fed_streams_example`, golden_profiles.rs list. Docs:
`example_glacier_streams.rst` replaces `example_eggerthellaceae.rst`
(figures images/glacier_*.png, made with the commands on the page at
--plot-dpi 100); every Eggerthellaceae command in command_line.rst
rewritten for the new data and run once; input_files, faq, quick_start,
plots, index, README, NEW_FEATURES updated. Checks: fmt, clippy native and
wasm32, whole test suite pass; Sphinx built with -W at commit time
(the profiler session), so the new page's cross-references are checked. The sample
heatmap's 1,000-sample refusal is no longer shown by an example (still
tested in stamp-plot/src/heatmap.rs).

Finished and committed (2026-11-26): **gzip-compressed input files**.
Asked for: gzip all the example input files; make STAMP read compressed or
plain profile and metadata files. Done: `stamp_core::text::{is_gzip,
decompress, decompressed_start}` (flate2 rust backend, multi-member, a
file cut short is an error); `sample_name_of` drops `.gz`; CLI `read_bytes`
decompresses every input and directory detection decompresses the first
64 KiB; GUI `OpenedFile::new` decompresses (desktop dialogs, browser picker
and directories, assistant `load_data`, command-line arguments),
`OpenedFile::is_mothur_taxonomy` accepts `.taxonomy.gz`, every file dialog
filter offers `gz`; `imp::open` now returns Result (an unreadable file is
reported instead of skipped). Every file in examples/input_file_formats is
now `.gz` (make_examples.py writes gzip with mtime 0, byte-identical
reruns; stool outputs `gzip -9 -n`); the two mOTUs 3 mOTU-level tables
(235/435 kB compressed) are now included and tested. Tests: text.rs (2),
mod.rs sample names, cli.rs `gzip_compressed_profiles_and_metadata_are_read`,
ui.rs `compressed_files_open_like_plain_ones`, example tests read `.gz`.
Docs: input_files.rst, command_line.rst, CLI help, examples README,
make_stool_outputs.sh, NEW_FEATURES.

Finished and committed (2026-11-26): **human stool sample replaces the
glacier sample as the real profiler outputs**. Asked for: find a human stool
Illumina run on the SRA, subsample to 1M read pairs, run every profiler, use
the outputs as the parsing test cases. Done: SRR17283923 (PRJNA787665, Hong
Kong population survey, NovaSeq, 4.6M pairs, ENA MD5s checked), seqtk seed
20261126; outputs in `examples/input_file_formats/<tool>/stool_SRR17283923/`
(glacier_SRR23617190 folders deleted); `make_stool_outputs.sh` replaces
make_glacier_outputs.sh; `crates/stamp-core/tests/stool_sample.rs` (8 tests,
checking values against the tools' own numbers) replaces glacier_sample.rs;
new unit test metaphlan.rs `a_profile_with_nothing_above_zero_is_refused`
(the glacier files had tested that message). HUMAnN gene families table kept
(8.9 MB); mOTUs 3 mOTU-level tables (2.3, 6.8 MB) left out (since added,
compressed). README there,
PROFILER_FORMATS ("Checked against real output"), input_files.rst,
NEW_FEATURES updated. Work dir: session scratchpad `stool/` (disposable).

Finished and committed (2026-11-26): **real profiler outputs of one
glacier-fed sample** (since replaced by the stool sample, above). Asked for: take a glacier-fed run, subsample to
100,000 read pairs, run every profiler STAMP reads, make sure STAMP reads
the outputs, put them in examples/input_file_formats, add unit tests on
them. Done: SRR23617190 (GL126_DN) subsampled with seqtk (seed 20261126);
outputs in `examples/input_file_formats/<tool>/glacier_SRR23617190/`
(SingleM 0.21.4, Sandpiper whole-run JSON, mOTUs 3.1 -g 1 -A and -k genus,
mOTUs 4.1 default and -g 1, MetaPhlAn 4.1.1 rel_ab / read stats / GTDB,
HUMAnN 3.9, Kraken 2.17.2 report / minimizers / mpa, Bracken 3.1 species and
genus tables and reports); `make_glacier_outputs.sh` records the commands
(work dir was the session scratchpad, now disposable); README section;
tests `crates/stamp-core/tests/glacier_sample.rs` (8). Code changes from
real data: Bracken reports read by clade reads (Bracken 3.1 genus reports
have 0 direct reads on genera); a profile with no value above zero now says
so ("Nothing in the files has a value above zero"). Docs: PROFILER_FORMATS
("Checked against real output"), input_files.rst, NEW_FEATURES. Not
included: two mOTUs 3 tables of 2.3 and 6.8 MB (every database mOTU listed).
A MetaPhlAn run briefly created lib/python3.12/... with a partial database
download inside the shared env /opt/centos7/sw/miniconda3/envs/
metaphlan_4.1.1; it was removed (the tree was created by this session).

Finished and committed (2026-11-26): **profiles of mOTUs, MetaPhlAn,
Kraken, Bracken and HUMAnN loaded natively, from a file or a directory;
CoMet, RITA and MG-RAST removed; example inputs for every format**. Asked
for (in one task, with three later additions): research the formats
(`docs/PROFILER_FORMATS.md`, with a table of supported versions, also in
input_files.rst), parse them in `stamp-core`, directory loading in GUI,
browser and CLI, examples, tests, docs; then remove CoMet/RITA/MG-RAST, add
HUMAnN 3, generate examples of the formats already read, and tabulate the
supported versions. Done:
- stamp-core: `import/profiler.rs` (was coverage.rs: `ProfilerFormat`, 11
  formats, detection from the first 64 KiB, `combine`, `formats_of`,
  `directory_to_spf(dir, files, only)`), new `motus.rs`, `metaphlan.rs`,
  `kraken.rs` (Kraken report, MPA style, Bracken report and table),
  `humann.rs`; `lineage.rs` (owned `Ranks`, `add_ranked` with `(no <rank>)`
  fillers, `own_values` for clade tables, `add_clades`); `mod.rs`
  (`sample_name_of`, `complete_lines`, `check_unique`); comet/rita/mgrast
  deleted. Unit tests in each module; `tests/profiler_examples.rs`.
- CLI: `--profile` reads all formats and directories; new
  `--profile-format`; new `convert profiles [--format]`; convert
  mgrast/comet/rita gone; tests in tests/cli.rs (convert test now on BIOM).
- GUI: Load profile file/directory accept all formats; a directory with
  several kinds opens a "Profile directory" window to choose
  (`PendingProfile::Directory`, `StampApp::choose_directory_format`);
  messages updated; GUI tests `directories_of_profiler_outputs_load`,
  `a_directory_of_several_kinds_asks_which_to_load`; assistant tool text.
- Examples: `examples/input_file_formats/` (README, make_examples.py, run
  with pixi Python 3.12 + h5py).
- Docs: input_files.rst, command_line.rst, README.md, NEW_FEATURES.md,
  CHANGES_FROM_PYTHON #69 (removal) and #70 (new formats), golden README.
Checks: fmt, clippy (native and wasm32), `cargo test --workspace --release`
(625 passed, 0 failed) and Sphinx -W all pass. Not verified: the browser build in a real
browser, and the readers against real tool output (only the documented
formats and made-up examples). Old example data sets of the removed formats
kept (their .spf files feed golden tests). Nothing staged or committed.

Finished and committed (2026-11-26, separate session): **White's
non-parametric t-test verified against Metastats**. The original
detect_DA_features.r (Metastats 4/14/2009, archived copy in that session's
scratchpad only) was the method reference. R reference values
(tests/reference/reference_values.R, "White's non-parametric t-test"
section): t.test statistic, exact permutation p-values by enumerating every
split (4 v 5 pooled, 8 v 9 per feature), fisher.test and waldcc for sparse
features. Tests in stats/two_group.rs: `white_statistic_is_welchs_t`,
`white_test_estimates_the_exact_permutation_p_values`,
`white_test_sparse_features_match_fisher_test`,
`white_test_needs_two_samples_in_each_group`. Fix: a group of one sample
gives the "at least 2 samples" degenerate case (was p = 1; v2 p = 0),
CHANGES_FROM_PYTHON bug #31. Docs: statistics.rst (validation, the two
differences from Metastats). Checks: workspace tests pass; clippy native
and wasm32 clean except a type_complexity error in import/kraken.rs (the
profiler session's file); Sphinx not built (no sphinx-build here).

Finished and committed (2026-11-24): **analysis wizard** and the six
plots and tests it needed. Asked for: a wizard from research question to
test and plots, for non-statisticians, with pictures and "i" buttons on
the choices, every choice always visible and only those the loaded data
supports selectable. `docs/WIZARD_PLAN.md` has how such guides are
structured, the flow chart (Mermaid), the selectable-when rules and what
STAMP still lacks against such guides (assumption checks, linear models
and smaller additions). Order decided by the owner: comparison first,
research question second; dead ends of the chart filled first: (1) p-value
histogram in the two-group and multiple-group analyses; (2) pairwise
PERMANOVA (`community::PairwiseRun`, `Layout::pairwise`, PCoA notes, CLI
prints all pairs); (3) `PlotKind::AlphaScatter` (correlation;
`community_plots::alpha_correlation`; CLI `correlation --plot-type
alpha-diversity`); (4) co-occurrence `View::Pair` (`pair_plot`, setting
`co_occurrence_pair`, CLI `--with A --against B`); (5)
`MultiGroupTest::Friedman` with `PostHocTest::WilcoxonHolm`,
`Metadata::matched_groups`, `MultiState::pair_field` ("Subject field"),
CLI `--test friedman --pair-field`; (6) `stats/presence.rs`:
`GroupTest::FisherPresence`, `GroupTest::McNemar`,
`MultiGroupTest::ChiSquarePresence`. Reference values from SciPy 1.18.1
(`pixi exec --spec python=3.12 --spec scipy`), named in each test; they
are not in tests/reference/reference_values.R. No default changed
(DEFAULTS_VERSION as it was). The wizard: `wizard.rs` (questions, `Facts`
about the loaded data, availability with reasons, `Recommendation` and
`Change`; unit tests), `wizard_ui.rs` (window, cards with painted
drawings, "i" explanations, trail of answers, result page),
`StampApp::{show_wizard, wizard_facts, apply_wizard}`, Help > Analysis
wizard and a button in the Statistics panel. GUI tests
`plots_and_tests_the_wizard_leads_to`, `the_wizard_leads_to_an_analysis`
and `documentation_screenshots_of_the_wizard` (writes gui_wizard_*.png,
copied by hand to docs/site/images). Docs: new wizard.rst, plots.rst,
statistics.rst, analyses.rst, command_line.rst, choosing_a_test.rst,
NEW_FEATURES.md. The **"At a glance" table** was added afterwards
(2026-11-24, committed): `wizard::{GLANCE, Row, Goal}`,
`Wizard::{glance, follow}`, `wizard_ui::glance`, unit test
`every_test_at_a_glance_is_where_its_answers_lead`, screenshot
gui_wizard_glance.png, wizard.rst section. **Not done**:
an icon of its own (it uses the sliders icon); figures of the six new
plots in the documentation; trying it by hand with a mouse (clicks on
cards and "i" buttons are not covered by a test, which drives
`Wizard::choose`); the browser build was only linted, not run.

Finished (2026-11-19), committed 2026-11-24: **SingleM profiles loaded
natively, and directories of them**. New `stamp-core` module
`import/coverage.rs` (`CoverageFormat::detect` by content, `combine`,
`directory_to_spf`, mixture of SingleM and Sandpiper refused). GUI: File >
"Load profile file..." (renamed, file icon added to the Phosphor subset)
combines several SingleM or Sandpiper files; new "Load profile
directory..." (`Request::OpenProfileDirectory`, `Event::ProfileDirectory`,
`App::open_profile_directory`; desktop `platform::read_directory` reads
only the first 64 KiB of non-profiles; browser uses its own hidden
`<input webkitdirectory>` as rfd has no folder picker on wasm; skipped
files named in a notice). CLI: `--profile` reads SingleM/Sandpiper files
and directories; `convert singlem|sandpiper` take directories. Tests in
coverage.rs, ui.rs, cli.rs. Docs: input_files.rst (new "Loading a
directory of profiles", stale "File > Convert" removed: that menu no
longer exists), command_line.rst, index.rst, main_window.rst,
NEW_FEATURES, CHANGES_FROM_PYTHON #59 and new #68. **Not verified**: the
browser folder picker in a real browser (it compiles, clippy-clean).

Finished and committed (2026-11-19, assistant session): **several named
custom plots**. Each new plot from `show_custom_plot` is kept and listed by
name, without a prefix, under "Drawn by the assistant" (`Session::
custom_plots` + `shown_custom` replace `custom_plot`; `CustomPlot::name`;
`StampApp::plot_name`, `choose_custom_plot`). `name` and `spec` are required
(schema and code); a name used by another custom plot or by one of STAMP's
plots is refused; `plot` names one to change in place; `show_plot` shows an
earlier one by name; undo restores the list. Tests in tests/assistant.rs;
docs assistant.rst, plots.rst, NEW_FEATURES.md, GUIDE. fmt, clippy (both
targets), stamp-gui tests and Sphinx pass. Committed ("Keep every plot the
assistant draws, by name").

Earlier: Finished and committed (2026-11-19, assistant session): **assistant tool
`load_data`**, which opens a profile and/or metadata file by full path ("~/"
for the home folder): one file in any format File > Load profile reads,
several SingleM or Sandpiper files combined, a BIOM table with
`biom_metadata_field`, a mothur taxonomy file with `mothur_groups` and
`mothur_names`. Every file is read before anything changes; errors end
"Nothing was changed". app.rs gained `choose_mothur_files`,
`cancel_pending_profile` and `use_metadata` (loading metadata now clears
the assistant's undo, as loading a profile did). GUIDE, INSTRUCTIONS,
assistant.rst, NEW_FEATURES.md; tests in tests/assistant.rs. fmt, clippy
(both targets), stamp-gui tests and Sphinx pass. Committed ("Let the
assistant load a profile and metadata"). Follow-up once directory loading
is committed: let `load_data` take a directory.

Earlier: Finished and committed (2026-11-18, assistant session): **custom plots
drawn by the assistant** (tool `show_custom_plot`). The plot is described in
a subset of Vega-Lite and drawn as a STAMP `Figure` by the new module
`crates/stamp-plot/src/custom/` (mod.rs: marks, scales, axes, legends;
data.rs: tables and transforms; expr.rs: expressions; tests.rs, with an
ignored `gallery` test that writes PNGs to `STAMP_CUSTOM_PLOTS`). In the
GUI: `PlotKind::Custom`, `plots::CustomPlot` (spec + STAMP's tables
"profile", "samples", "results" taken when drawn), `Session::custom_plot`,
undo, the plot menu ("Drawn by the assistant"), `describe` repeats the
spec, GUIDE and INSTRUCTIONS mention the tool. Docs: assistant.rst
(Custom plots, image gui_custom_plot.png), plots.rst, NEW_FEATURES.md.
fmt, clippy (both targets), the whole test suite and the Sphinx build
pass. Committed and pushed ("Let the assistant draw custom plots").

Done and committed (2026-11-18): **Antigravity not using STAMP's tools**.
Report from Windows (agy 1.5.10, Google AI Pro, Gemini): asked about the
data, the model read the folder's files, found `~/.gemini/config/
mcp_config.json` empty and began writing its own `mcp_client.py`. Here
(Linux, agy 1.5.9, isolated HOME, fake key) `/mcp` shows `stamp` connected
with its tools, so the likely cause is that Antigravity leaves MCP tools to
be discovered on demand (through `call_mcp_tool`) and the model did not.
Changes: every tool in `tools/list` carries `_meta:
{"antigravity/alwaysLoad": true}` (`assistant/server.rs`, asserted in its
test), and the guide (`launch::GUIDE`, CLAUDE.md/AGENTS.md of the working
folder) tells the assistant to reach STAMP only through the tools and to
say so if it cannot see them. `/mcp` still lists the tools with 1.5.9;
fmt, clippy (Linux, wasm) and stamp-gui tests pass. **Not verified**: a
real Gemini model using the tools (needs a Google sign-in), and Windows,
where the cause could instead be the workspace `.agents/mcp_config.json`
not being loaded or the connection failing; if it still fails, `/mcp` in
Antigravity on Windows shows which. assistant.rst has a note on `/mcp`.

Finished, committed and pushed (2026-11-18, the layout session; "Rework
the window layout, add assistant tabs and table arrow keys"): **layout,
Statistics, assistant tabs**. In the working tree: arrow keys in the
Feature and Results tables (`table_keys`/`table_focus` in app.rs); bar plot
p-value under the title (feature_plots.rs); Properties renamed Statistics
(`Frame::Statistics`, serde alias "Properties"); new default layout
(layout.rs, LAYOUT_VERSION 2); Preferences > Restore window position
defaults (`restore_window_positions`); View menu brings a frame behind a tab
to the front (`toggle_frame`); the comparison corrections moved out of the
Statistics panel into `keep_choices_valid`, run each frame; Assistant menu
order OpenCode, Claude Code, Antigravity; several assistants as tabs in the
panel (`assistant::Tab`, `show_agent`). The left frame is made exactly as wide
as the four analysis buttons need in one row when the default layout is
first drawn (`analysis_buttons_width`, `layout::set_frame_width`,
LAYOUT_VERSION 3). Docs (main_window, assistant,
quick_start, analyses), images gui_main_window, gui_frames (test
`documentation_screenshots_of_the_window`) and tg_bar (stamp-cli, 110 dpi),
CHANGES_FROM_PYTHON 63 and 67, NEW_FEATURES. fmt, clippy (both targets), all
tests and the Sphinx build pass. Another session has uncommitted edits in
assistant/server.rs (alwaysLoad), the guide in assistant/launch.rs, the
Antigravity /mcp paragraph of assistant.rst and NEW_FEATURES.md (a moved
entry): not mine, leave them out of my commit.

Finished and committed (2026-11-17, assistant session): **Assistant > Open
Google Antigravity**, Google's Antigravity CLI (`agy`) in the assistant
panel. `launch::Agent::Antigravity`: finds `agy` on the PATH, in
`~/.local/bin` or `%LOCALAPPDATA%\agy\bin`; writes
`.agents/mcp_config.json` (url, Bearer header, timeoutSeconds 900),
`stamp-antigravity-settings.json` (allow `mcp(stamp/*)`, passed with
`--settings`, never saved) and `AGENTS.md`; installs with
antigravity.google/cli/install.sh or .ps1. Tested with agy 1.5.9 in the
panel (isolated HOME, fake GEMINI_API_KEY): it reads the folder's MCP
config, connects to STAMP over http://127.0.0.1 and lists all 13 tools
(it connects lazily, on first need); the log shows the allow rule
applied. Not tested: a real Google sign-in and a model answering, Windows,
macOS. Test `antigravity_in_the_panel` (ignored) shares a helper with
`opencode_in_the_panel`. Docs: assistant.rst, main_window.rst,
NEW_FEATURES.md. My files: crates/stamp-gui/src/{app.rs,layout.rs,
assistant/{launch,window,mod}.rs}, tests/assistant.rs, the two .rst files,
and the Antigravity sentence in NEW_FEATURES.md. Committed and pushed
("Open Google's Antigravity CLI in the assistant panel").

Finished and committed (2026-11-17, the glacier-fed stream session):
**paired samples joined in the box plot**. `BoxOptions::show_pairs` and
`FeatureData::paired` (`stamp-plot/src/feature_plots.rs`), drawn by
`draw_pairs` in `multi_box.rs` (panels layout); CLI `--box-pairs`
(two-groups with a paired test, an error otherwise); GUI checkbox "Join
paired samples with lines (paired tests)" in the box plot's Configure plot;
tests in `multi_box.rs`, `stamp-cli/tests/cli.rs` and
`stamp-gui/tests/ui.rs` (screenshot `box_plot_pairs`); NEW_FEATURES.md,
plots.rst, command_line.rst. fmt, clippy (both targets) and the whole test
suite pass. No figure of it in the documentation yet. Other uncommitted
changes in the checkout (assistant, app.rs, layout.rs, main_window.rst)
belong to another session.

Idle. Last task (2026-11-16): **Claude Desktop removed, Assistant menu
icons**. Deleted `assistant/bridge.rs`, `assistant/bundle.rs`,
`src/bridge_main.rs` and the `stamp-mcp` binary; the server no longer
writes `connection.json` (`Server::publish` gone, `start_sharing_with`
folded into `start_sharing`); package.sh, RELEASING.md, assistant.rst,
NEW_FEATURES.md updated, ASSISTANT_PLAN.md notes the removal. Assistant
menu items have icons (clipboard-text, image, terminal-window, plugs,
pulse, arrow-counter-clockwise; Phosphor subset regenerated). assistant.rst
explains Stop sharing; the panel's Stop button is removed (quit the
program with /exit); the HTTP test checks that Stop sharing closes the
port. Committed and pushed ("Remove Claude Desktop sharing; add icons to
the Assistant menu").

Previous task (2026-11-16): **Storey FDR reliability**: pi_0 is used only
when its standard error is at most a quarter of it, some p-value reaches
0.95 and some lies above lambda; otherwise pi_0 = 1 (BH q-values) with a
warning (Properties frame under the correction, CLI, assistant). Correction
info adds pi_0 used, lambda, p-values above lambda, standard error.
Prompted by the coal seam gas data (41 phyla, pi_0 = 0.12 from 2
p-values). Committed and pushed ("Fall back to Benjamini-Hochberg when
Storey's pi_0 is too uncertain").

Previous task (2026-11-16): **code review fixes**, on `rust-port`
(commits "Fix crashes and wrong results found in the code review" and "Fix
plot labels, speed up tests and the window, shrink the web build"). Crashes
(10 shapes, Scheffé with single-sample groups), stale GUI results (per-mode
errors, cancel, correction during a run, empty groups), Storey pi_0 = 0,
Fisher fractional counts, ANOVA zero within-variance, metadata header with
a leading tab, empty grouping values, composition with a parent level,
histogram p = 1; plot labels (post-hoc, volcano log2 ratios, bar tooltips,
log scale, mirrored ratios); exact Mann-Whitney and White's memory; profile
loading race; per-frame caches; direct PDF writer (`stamp-plot/src/pdf.rs`)
and canvas PNGs in the browser (no resvg/svg2pdf in wasm); icon font subset
(`scripts/icons/subset.sh`). Not tested in a real browser: PNG saving and
Copy plot image. Remaining review items are listed in the session that did
the review (BIOM depth, ordination tooltip order, file errors, conversion
speed, DejaVu subset, ...).

Previous: Idle. Last task (2026-11-16): **OpenCode in the assistant panel**, on
`rust-port`, committed and pushed; Windows package built. `launch::Agent {ClaudeCode, OpenCode}` (name,
accounts, find, command, prepare, prepare_install, installer);
`find_opencode`, `opencode_major` (`--version`, cached per path+mtime),
`opencode_config` (v2: `mcp.servers.stamp` with `oauth:false`,
`codemode:false`, `timeout.execution`; `permissions` ask for shell, edit,
webfetch, allow `stamp_*`; v1: `mcp.stamp`, `permission`), `--standalone`
for v2; install: `opencode.ai/v2/install` or the GitHub zip on Windows,
into ~/.opencode/bin. window.rs: `open_agent_or_ask`, `open_agent`,
`open_agent_outside`, `Ask::Agent`, menu "Open OpenCode...", "Stop
sharing"; status bar "Sharing with assistant"/"Assistant connected";
`State.agent`, `Saved.assistant_program`, tab and View menu named after the
program (`layout::Behavior.terminal_title`); `assistant_connections()`.
Tests: launch unit tests; ignored `opencode_in_the_panel`. Both config forms
validate against opencode.ai/config.json. fmt, clippy (Linux, wasm), all
tests, sphinx -W pass. Docs: assistant.rst (OpenCode section, "assistant
panel"), main_window.rst, NEW_FEATURES. Checked with the real OpenCode
(user's OK; XDG dirs in the scratchpad): v2.3.0 and v1.19.5 both connect,
answer with get_session/get_current_plot using the free default model
("Big Pickle"), and v2 shows "Permission required" before a shell command;
`--standalone` leaves no process behind. `run_in_panel` now takes the
`Agent` (tab named after it). Not checked: Windows (the zip install,
ConPTY), macOS, a ChatGPT or Copilot sign-in.

Previous: Idle. Last task (2026-11-16): two more assistant tools, on `rust-port`,
committed and pushed: `switch_samples` (off or on by names, by a metadata
`where` {field, relation, value; "=" values matched as the metadata spells
them}, or `all`) and `set_plot_fonts` (tick, axis label, legend sizes and
font). Undo restores switched-off samples (`Session::switched_off_samples`,
`set_switched_off_samples`, `Metadata::is_switched_on` in stamp-core).
Tests `samples_are_switched_off_by_metadata_and_undone` (coal data),
`plot_fonts_are_changed_and_undone`; the ignored panel test takes
`STAMP_CLAUDE_DATA=coal`. Checked with the real Claude Code: "Remove
samples from the QS Company. Then make the tick labels 12 point and the
axis labels 14 point" worked. Tests, fmt, clippy (Linux, wasm), sphinx -W
pass. Untracked `examples/GlacierFedStreams/` is another session's.

Previous: Idle. Last task: **movable frames** (2026-11-15), on `rust-port`, committed
and pushed. Plan `docs/LAYOUT_PLAN.md`. Done: `crates/stamp-gui/src/
layout.rs` (egui_tiles 0.18: `Frame` enum, default tree with v2's widths as
shares around 1.0, `sync_visibility` (a hidden frame's room goes to the
plot and comes back), `Behavior`: plot fixed without tab bar, × hides,
no keyboard tab cycling); `app.rs` draws the frames in the central panel,
`frame_shown`/`show_frame`, `layout`/`layout_mut`/`reset_layout`, Results
table and Configure plot are frame functions (`results_table_ui`,
`plot_config_ui`), `Saved.layout` + `layout_version` (LAYOUT_VERSION 1;
incomplete or other-version layouts fall back to the default), View >
Reset layout; Claude Code is `assistant::window::terminal_frame`. Tests:
layout unit tests; GUI tests `frames_can_be_moved_and_the_layout_is_
remembered`, `frames_are_hidden_and_shown_and_open_where_they_belong`; the
q-value label test finds its pixels relative to the Properties frame. All
tests, fmt, clippy (Linux, wasm), sphinx -W, trunk build (wasm 16.2 MB,
6.4 MB gzipped) pass. Docs: main_window.rst "Arranging the window",
images gui_main_window/gui_metadata_table regenerated, new gui_frames.png;
NEW_FEATURES; CHANGES_FROM_PYTHON behaviour change 63. Dragging with the
mouse itself is not covered by a test (moves are made through egui_tiles'
API) and has not been tried by hand.

Previous: Also (2026-11-15, another session in this checkout): **p-value labels of
plots**, committed and pushed (`7df19f7`, `cb59fac`): "Uncorrected
p-value", "Corrected p-value" (Bonferroni, Holm, Sidak), "q-value"
(Benjamini-Hochberg, Storey), via `stamp-plot/src/p_values.rs`; change 61.

Idle. Last task (2026-11-15, after testing on Windows), on `rust-port`,
committed and pushed: the Claude Code panel's mouse wheel did nothing because
Claude Code runs a full-screen view that asks for mouse reports, which the
panel ignored. Now `terminal::wheel_input` sends wheel reports (SGR or
X10) to programs in mouse mode, arrows on the alternate screen, and
scrolls the scrollback otherwise (3 lines a notch, from raw MouseWheel
events); a scroll bar beside the terminal (drag/click). Dialog "Don't
show this again" (`Saved::skip_claude_code_dialog`, Preferences turns it
back on; `window::open_claude_code_or_ask`). New tool `set_group_colors`
(names or #rrggbb; colors listed in get_session; undoable via
`Session::chosen_group_colors`). Checked with the real Claude Code here:
the wheel scrolled its view, and "make Enterotype 2 red" worked. Tests,
fmt, clippy (Linux, wasm, Windows) pass.

Previous: Idle. Last task: **Claude Code panel inside STAMP** (phase D2,
2026-11-15), committed on `rust-port` and pushed. Done:
`assistant/terminal.rs` (alacritty_terminal 0.26, desktop-only dependency;
egui drawing; keys, paste, Ctrl+C/copy, scrollback, selection; look-alikes
for ⏺⏵⎿⏸⏹), bundled `assets/DejaVuSansMono.ttf` (licence note in
`crates/stamp-plot/fonts/LICENSE-DejaVu.txt`), `icons::TERMINAL`, bottom
panel `window::terminal_panel` with Hide/Stop/Restart/Separate terminal,
View > Claude Code, shortcuts skipped while it has focus,
`launch::claude_command`/`script_command`, `headless::send_events`. Tests:
`the_claude_code_panel_runs_a_terminal`; ignored `claude_code_in_the_panel`
ran the real Claude Code 2.1.325 here (answered via 4 STAMP tools,
switched to the volcano plot). Whole suite, fmt, clippy (Linux, wasm,
Windows via cargo-xwin) and sphinx -W pass. Not tried on Windows/macOS.
Docs: assistant.rst (panel section), main_window.rst, NEW_FEATURES,
ASSISTANT_PLAN.

Previous: Idle. Last task: **Claude Desktop connection** (2026-11-15), branch
`rust-port-llm`. Done: bridge `stamp-mcp` (`src/bridge_main.rs`,
`assistant/bridge.rs`); connection file while sharing
(`Server::publish`, `window::start_sharing_with`); Assistant menu: Share
with Claude Desktop, Install in Claude Desktop (`assistant/bundle.rs`
builds `stamp.mcpb`), Open Claude Code, Stop sharing with Claude;
`scripts/package.sh` ships `stamp-mcp`; docs (`assistant.rst` rewritten,
RELEASING, NEW_FEATURES, ASSISTANT_PLAN). Tests: bridge subprocess test in
`tests/assistant.rs`; whole suite, fmt, clippy (both targets) and
`sphinx-build -W` pass. Checked with the real Claude Code starting
`stamp-mcp` as a stdio server. Not checked: Claude Desktop itself, macOS
Gatekeeper on the unsigned bridge, Claude Desktop's tool-call time limit.
Committed on `rust-port-llm`, in the commit after the Windows icon change
(`023f7a7`: build.rs, build-dependency, RELEASING "Windows executables from
Linux"). Merged into `rust-port` (fast-forward, 2026-11-15); not pushed.

Previous task: **LLM assistant built on Claude Code** (2026-11-15), branch
`rust-port-llm` (from `rust-port`). Plan in `docs/ASSISTANT_PLAN.md`
(phases A, B, C, D1 now; D2 later). Code in
`crates/stamp-gui/src/assistant/`. Progress:

- [x] A: `assistant/describe.rs`, Assistant menu (copy description/image)
- [x] B: `assistant/server.rs` (hand-written MCP over HTTP), `tools.rs`
- [x] C: show_plot, set_analysis, undo (snapshots in `app.rs`)
- [x] D1: `assistant/launch.rs`, `assistant/window.rs`
- [x] Unit tests, `tests/assistant.rs`, whole workspace suite pass; fmt,
      clippy (desktop and wasm) clean; `sphinx-build -W` passes
- [x] Checked against the real Claude Code 2.1.325 (ignored test
      `serve_for_claude_code` + `claude -p`): it connected, read the plot,
      switched to the volcano plot and explained both. Permissions had to be
      passed with `--settings stamp-settings.json`; a project
      `.claude/settings.json` was not applied in an untrusted folder.
- [x] Docs: `docs/site/assistant.rst` (in index), NEW_FEATURES entry, plan
      status updated.

Not done / not verified: the terminal launch on macOS and Windows (only the
Linux terminal choice is unit-tested; no display here to open one); the
interactive (non `-p`) first run of Claude Code with its folder-trust
prompt; Phase D2 (terminal inside STAMP). Known limit: while STAMP's window
is hidden, read tools are answered (`App::logic`) but changes wait for the
window to redraw. Committed on `rust-port-llm`, since merged into `rust-port`.

## Last completed

- **Windows icon when cross-compiling** (2026-11-15), on `rust-port-llm`:
  `winresource` is now a build-dependency on every host and `build.rs`
  embeds the icon and version details whenever the target is Windows
  (llvm-rc on Linux). Checked with `cargo xwin build` on Page:
  ICON/GROUP_ICON/VERSIONINFO present; `scripts/package.sh windows`
  works. `docs/RELEASING.md` has a "Windows executables from Linux"
  section. Not run on Windows. Not committed.
- **Eggerthellaceae built-in example dataset** (2026-11-15), on top of
  HEAD 5352966. `examples/Eggerthellaceae/` (eggerthellaceae.spf 1,289 x
  544 Domain..Genus, eggerthellaceae_mgr_species.spf, metadata, readme.txt
  with provenance/caveats/reuse). GUI: `Example::EggerthellaceaeGenera`
  and `EggerthellaceaeSpecies` ("Eggerthellaceae (genera)", "Eggerthellaceae
  (focus species)"), gzipped by `build.rs`, `unpack`, and
  `StampApp::eggerthellaceae_settings` (level Genus/Species, species with
  Unclassified = frequency-only, group field Host_group, two groups
  Domestic horse vs Feral horse (Sable Island), correlation field
  Equivita_relab, Multiple groups mode). Heatmap refusal now says samples or
  features and points to the group heatmap (`Figure::message` draws one
  line per `\n`); results table window lays out only visible cells (frame
  150 -> 100 ms with 3,903 columns; still slow, columns are not
  virtualised). Load 65 ms, analysis + PCA settled ~0.8 s, ~47 MB resident
  (peak 86 MB), results table +140 MB. Size: desktop +591 KB (40.18 ->
  40.77 MB), wasm 14.71 -> 15.30 MB, gzipped 5.56 -> 6.15 MB. Tests: GUI
  `eggerthellaceae_examples_load_with_their_own_settings`,
  `both_built_in_examples_load` names, core `eggerthellaceae_example`,
  golden_profiles list, heatmap limits. Docs: new
  `example_eggerthellaceae.rst` (4 figures egg_*.png), input_files,
  quick_start, faq (two entries), index, plots note, command_line examples
  now name the example files (all checked to run), NEW_FEATURES, README;
  sphinx -W passes (`pixi exec --spec sphinx --spec sphinx_rtd_theme`).
  **Not committed** (instructed to leave changes uncommitted).

- **Map of sample locations (Natural Earth)** (2026-11-15), on top of the
  other uncommitted work. Data: `scripts/naturalearth/convert.py` + README
  (Natural Earth v5.1.2 GeoJSON, SHA-256 pinned, stdlib Python, varint
  delta format), blobs `crates/stamp-plot/data/ne_{110m,50m}_{countries,
  lakes}.bin` (170 KB, 151 KB gzipped). stamp-plot: `geo.rs` (decoder,
  Equal Earth / Robinson / equirectangular / Mercator, Sutherland-Hodgman
  ring clipping with undrawn seam/clip edges, Liang-Barsky lines),
  `map_plot.rs` (auto/world/region/custom extents, auto resolution, site
  aggregation on a grid sized to the map, jitter, size by count/field/
  feature, legends, tooltips, notes), `Shape::Area` (earcut 0.4 triangles,
  new pure-Rust dependency; SVG path, egui mesh), legend/value scale/shape
  plan moved from pca_plot into `ordination_style.rs` (`LegendItem`,
  `ValueScale`, `ShapePlan`). CLI `--plot-type map` + `MapArgs` (two-groups,
  multi-groups, correlation; correlation also got `OrdinationArgs`). GUI
  `PlotKind::Map` in new plot group "Where the samples are from",
  `PlotSettings::{map, map_lat_field, map_lon_field}` (new fields only, so
  DEFAULTS_VERSION stays 2), dialog (`Dialog::map`, shared `Dialog::styles`),
  About credit. Tests: geo, map_plot, CLI `samples_are_drawn_on_a_map`, GUI
  `samples_are_placed_on_a_map`, `map_settings_dialog`,
  `a_plot_part_way_through_its_community_tests` (regenerates
  docs/site/images/gui_plot_progress.png: PERMANOVA 408/999, 40%, on
  LargeDataset). Docs: plots.rst section + mg_map.png (from new
  examples/EnterotypesArumugam/Enterotypes.metadata.locations.tsv,
  illustrative cohort cities), command_line.rst, citing.rst, main_window.rst,
  NEW_FEATURES, README. Web wasm 14.71 MB (5.56 MB gzipped). Not done: a
  single "lat_lon" field, central meridians other than 0, country
  tooltips. **Not committed** (instructed to leave changes uncommitted).

- **Progress bars, spinners and cancelling for slow work** (2026-11-15), on
  top of the other uncommitted work. stamp-core: resumable `DistanceRun`,
  `NmdsRun`, `PermutationRun` (`CommunityTest::start`), `MantelRun` (ranks
  Spearman distances once: CLI Mantel at 927 samples 94 s -> 6.3 s, also run
  once instead of twice), `AncomRun`; `table::write_{group,multi_group,
  correlation}_table` (row by row, byte-identical; CLI `-o` at 1,307
  samples 4.7 s / 1.67 GB -> 2.9 s / 204 MB). Tests `tests/resumable.rs`,
  Mantel naive-vs-fast, tables streamed = to_tsv. stamp-plot:
  `community_plots::{CommunityRun, CommunityJob, CommunityOutput,
  StagePace, draw_mantel, draw_distance_box}`. GUI: `jobs::Progress` stage
  labels, `jobs::now_ms`; `plots::OrdinationCache` requests
  (`take_request`, `PlotRequest`, `RunningPlot`, `set_synchronous`) for
  PCA, PCoA+tests, NMDS, distance box, Mantel, ANCOM; app.rs plot overlay
  (greyed previous plot, label + bar, Cancel / Compute again, 0.3 s delay),
  status bar, `StampApp::{plot_progress, is_busy, cancel_plot,
  compute_plot, loading, cancel_loading, results_table_progress}`; profile
  loading from file events in a job (`Loading`, `profile_text`); large
  results tables built in 30 ms slices while the window is open. GUI test
  `a_slow_plot_shows_its_progress_and_can_be_cancelled`, plots test
  `slow_plots_are_computed_in_a_job`. CLI: `progress.rs` (stderr, TTY only,
  0.5 s delay, `STAMP_FORCE_PROGRESS` for tests), global `--quiet`; test
  `progress_is_shown_only_on_a_terminal`. Docs: main_window.rst (Progress
  and cancelling, figure gui_plot_progress.png), command_line.rst
  (Progress), faq.rst, NEW_FEATURES. Not done: eigen decompositions are one
  indivisible piece (browser freezes for them with the label shown); File >
  Convert in the browser converts without an indicator. **Not committed**
  (instructed to leave changes uncommitted).

- **Ordination performance** (2026-11-15), on top of the other uncommitted
  work. 619 samples x ~6,000 genera (CLI, SVG): PCoA+tests 35.1 -> 3.6 s,
  PCA 15.6 -> 2.5 s, NMDS 17.0 -> 4.5 s; 1,307 samples: 651 -> 10.4 s,
  409 -> 4.6 s, 241 -> 14.0 s. Plots byte-identical and test lines
  identical to before. stamp-core: `stats/eigen.rs` (nalgebra 0.35, pure
  Rust, new dependency: full decomposition and eigenvalues; Lanczos for
  the leading pairs, checked against the eigenvalues, falls back on the
  full decomposition), `pca::{pca_leading, coordinates, double_centre}`
  (sparse Gram matrix), `diversity::pcoa_leading`, sparse Bray-Curtis /
  Jaccard (bit-identical), Aitchison in four sums, `CommunityTest::run_with`
  (precomputed squared distances / ranks / group sizes, flat PERMDISP
  points; RNG draws unchanged), NMDS Guttman transform pair by pair and a
  division- and branch-free monotone regression; `table::num` writes whole
  numbers as integers. stamp-plot: `community_plots::{Layout, pcoa_layout,
  draw_pcoa, nmds_layout, draw_nmds}`, `pca_plot::{layout, draw}`. CLI:
  community tests run once. GUI: `plots::OrdinationCache`
  (`Session::ordinations`, `StampApp::ordinations_computed`), results table
  rebuilt only when results/filters change (`table_key`), generation kept
  increasing across profile loads (the figure cache could otherwise show a
  plot of the previous data). Tests: eigen fast paths vs Jacobi, distances
  / PCoA / NMDS vs first implementations, GUI
  `styling_an_ordination_does_not_compute_it_again`. FAQ entry on timings.
  Still slow (>2 s): NMDS at 1,307 (~9 s), PCoA at 1,307 (distances 1.8 s,
  full eigen 1.8 s, tests 2.9 s), results table output (~1.1 s / 600 MB at
  619, ~2.2 s / 1.3 GB at 1,307). **Not committed** (instructed to leave
  changes uncommitted).

- **Ordination colors and shapes, and a 20-color palette** (2026-11-15),
  on top of the other uncommitted work. stamp-plot:
  `ordination_style.rs` (`ColorSource`, `ColorScale`, `DrawOrder`,
  `Styling`, `resolve`, `is_numeric_field`, `is_missing`), `pca_plot.rs`
  (`Options::{color_by, shape_by, color_map, color_scale, draw_order,
  opacity}`, `Data::styling`, legend beside the plot with color bar and
  shape section, hollow grey "No value" points, draw order, tooltips),
  `community_plots::Community::styling` (PCoA note that the tests compare
  the groups), `axes::{GROUP_COLORS (20), group_color cycles,
  repeated_colors_note, Marker::ALL (10 shapes), marker_styled}`,
  `heatmap::ColorMap::{Viridis, Plasma, Magma, Cividis}`. CLI:
  `OrdinationArgs` (`--color-by`, `--shape-by`, `--color-scale`,
  `--color-map`, `--draw-order`, `--marker-size`, `--opacity`), warning
  beyond 20 groups. GUI: "Colors and shapes" group in the PCA/PCoA/NMDS
  dialogs (`plot_config::Context::numeric_fields`), styling resolved in
  `plots.rs` (`ordination_styling`), figure cache keyed on the selected
  feature when coloring by it. Tests (plot, CLI, GUI incl.
  `ordination_settings_dialogs`), docs (plots.rst section and figure
  `mg_pcoa_colored.png`, command_line.rst), NEW_FEATURES,
  CHANGES_FROM_PYTHON 60. No existing default changed, so DEFAULTS_VERSION
  stays 2. **Not committed** (instructed to leave changes uncommitted).

- **Multi-feature box plot with a log axis, and the prevalence-abundance
  plot** (2026-11-15), on top of the (also uncommitted) SingleM/sample
  filter/group heatmap/co-occurrence work. stamp-plot: `multi_box.rs`
  (`feature_plots::box_plot` now delegates to it; grouped boxes or one
  panel per feature, shared/independent axes, log10 axis with a 0 line
  below a break, jittered points, n per group, horizontal, group order
  given/alphabetical/median/metadata field with dashed category lines),
  `BoxOptions` fields, `BarOptions::log_scale`, `axis::log_ticks*`,
  `prevalence_plot.rs` (panels, combined, specificity views; highlighted
  features). stamp-core: `stats/prevalence.rs` (`occupancy`,
  `profile_occupancy`, `FeatureOccupancy::{home_group, specificity}`),
  `table::prevalence_table`. CLI: repeatable `--plot-feature`, `BoxArgs`
  (`--box-*`, `--bar-log`), `PrevalenceArgs` (`--prevalence-*`,
  `--highlight`), plot type `prevalence-abundance`. GUI:
  `PlotKind::PrevalenceAbundance`, `BoxFeatures` (selected / most
  significant N / listed; Ctrl+click in the feature table,
  `StampApp::toggle_box_feature`), dialogs. Tests (core, plot, CLI, GUI incl.
  `box_and_prevalence_settings_dialogs`), docs (plots.rst three new figures,
  command_line.rst, main_window.rst), NEW_FEATURES, README. No existing
  default changed, so DEFAULTS_VERSION stays 2. **Not committed**
  (instructed to leave changes uncommitted). Sphinx not installed; RST
  checked by eye.

- **Group heatmap and co-occurrence heatmap** (2026-11-15), on top of the
  (also uncommitted) SingleM/Sandpiper + sample filter work. stamp-core:
  `stats/group_summary.rs` (`GroupStatistic`, `summarise`,
  `majority_values`), `stats/co_occurrence.rs` (`co_occurrence`,
  `partners`, `top_features`; reference values from SciPy 1.16.0),
  `co_occurrence_table`, `partner_table`, `group_summary_table` in
  `stats/table.rs`; serde on `CorrelationMethod`. stamp-plot:
  `group_heatmap.rs` (separate plot type; reuses `heatmap::{arrange,
  dendrogram, ColorMap, Order}`), `co_occurrence_plot.rs` (matrix and
  one-feature views). CLI: `--plot-type group-heatmap` with `HeatmapArgs`
  (`--heatmap-*`, flattened into two-groups and multi-groups; color map,
  order, linkage and dendrograms also apply to the sample heatmap);
  `stamp-cli co-occurrence`. GUI: `PlotKind::GroupHeatmap`,
  `PlotKind::CoOccurrence`, their dialogs (`plot_config::show` now takes a
  `Context` of metadata fields and groups; the Configure plot window
  scrolls). Tests (core, plot, CLI, GUI incl. `heatmap_settings_dialogs`),
  docs (plots.rst with three new figures, statistics.rst caveat,
  command_line.rst), NEW_FEATURES, README. No default of existing plots
  changed, so DEFAULTS_VERSION stays 2. **Not committed** (instructed to
  leave changes uncommitted). Sphinx not installed; RST checked by eye.

- **SingleM/Sandpiper importers and the sample filter** (2026-11-15):
  `stamp-core/src/import/{lineage,singlem,sandpiper}.rs` (seven ranks,
  `unclassified <prefixed taxon>` padding, prefixes stripped from named
  taxa, `name (parent)` for a name with two parents at one rank, values to
  six significant digits; fixtures in `crates/stamp-core/tests/data/singlem`
  with a reference from the Python script); `stamp-cli convert
  singlem|sandpiper`; File > Load profile detects both (several files at
  once for Sandpiper) and File > Convert offers them.
  `stamp-core/src/selection.rs` (`SampleSelection`, `Condition`) with
  `Metadata::set_selection`; `--where`/`--where-not` on every command that
  reads metadata (and `info`); the window's Sample filter in the groups
  section (`Session::set_sample_filter`, `StampApp::set_sample_filter`).
  Tests, docs (input_files, command_line, analyses, main_window),
  NEW_FEATURES, CHANGES_FROM_PYTHON (59), README. **Not committed**
  (instructed to leave changes uncommitted). Sphinx was not installed, so
  the docs build was not checked.

- **User documentation** (2026-11-15): a Sphinx site in the style of
  CheckM's (Read the Docs theme) in `docs/site/`: installing, quick start,
  FAQ, input files, the main window, analyses, command line, a statistics
  guide for biologists (`statistics.rst`: p-values, effect sizes, CIs,
  corrections, every test and post-hoc test, CLR, diversity, distances,
  community tests, Mantel, ANCOM, NMDS stress, with worked examples from
  the figures), `choosing_a_test.rst`, a plots guide (`plots.rst`, every
  plot with "what to look for"), changes from v2 and citing. Builds with
  `sphinx-build -W` without warnings. The Pages workflow now also builds it
  into `dist/docs`. Small code changes made along the way: the command
  line's PCA/PCoA/NMDS plots get a legend, its p-value histogram honours
  `--plot-uncorrected-p-values`, and the window's correlation p-value
  histogram labels uncorrected p-values correctly. Committed and pushed.

- **Optimisation and fixes** (2026-11-15): rarefaction curves computed once
  per distinct count (6.9 s to 0.7 s on 120 samples x 3000 features);
  ANCOM's ANOVA path compares F with Holm critical values instead of
  computing p-values (2.7 s to 1.0 s, 4.0 s to 1.35 s with four groups;
  identical W); the window keeps the last six figures by a fingerprint of
  their inputs (`Session::plot_fingerprint`, `figure_cache` in `app.rs`);
  web build with the `web` profile (fat LTO, one codegen unit) and one copy
  of resvg/usvg (0.45, as svg2pdf uses) without image or system-font
  features: 21.3 MB to 13.4 MB (8.4 to 5.1 MB gzipped); a download progress
  bar (`crates/stamp-gui/initializer.js`). Also: plot text placed by each
  figure's own font (was wrong for every font but Arial), group headings of
  the plot selector at the size of plot names, feature names and p-values
  at 9 pt (`DEFAULTS_VERSION` 2). Committed and pushed.
- **Plot font choice** (2026-11-15): `PlotFont` in `stamp-plot/src/text.rs`
  (Arial default, Times New Roman, Courier New, DejaVu Sans; bundled as
  Liberation Sans/Serif/Mono 2.1.5 under the SIL OFL, downloaded with the
  user's consent from the liberation-fonts GitHub release, and DejaVu
  Sans); part of `axes::Fonts`, recorded in each `Figure`, used by
  measuring, the egui painter, SVG and PNG/PDF export; Preferences "Plot
  font", command line `--font`. Committed and pushed.
- **Plots grouped in the selector** (2026-11-15): `PlotGroup` and
  `PlotKind::group`/`grouped` in `stamp-gui/src/plots.rs`, drawn by
  `choose_plot` in `app.rs`; `PlotKind::available` still sets each mode's
  default (its first plot). Committed and pushed.
- **Plot font sizes** (2026-11-15): ticks 8 pt, axis labels and legends 9
  pt by default, set in Settings > Preferences (`PlotSettings::fonts`,
  `stamp_plot::axes::Fonts`, applied with `axes::with_fonts` while a figure
  is built); text particular to a plot sized by fields of its options
  (`title_font_size`, `note_font_size`, `label_font_size`,
  `count_font_size`) in a "Font sizes" frame of Configure plot; command
  line `--tick-font-size`, `--axis-label-font-size`, `--legend-font-size`.
  Committed and pushed.
- **Review of the statistics against trusted references** (2026-11-15):
  every test, post-hoc test, effect size, interval and correction in
  `stamp-core/src/stats` now has unit tests whose values come from R 4.4.3
  (stats, DescTools, PMCMRplus, dunn.test, vegan, qvalue), SciPy,
  statsmodels or scikit-bio, each naming its source; the R values are
  reproduced by `tests/reference/reference_values.R`. Fixed: the
  Asymptotic-CC interval, exact Newcombe-Wilson limits, the hypergeometric
  p-value cap, p-values below 1e-16, Storey's caps, the ratio-of-proportions
  pseudocount (CHANGES_FROM_PYTHON bugs 22-27, behaviour 55). Golden tests
  assert the intended relationship to v2's values. Then, at the user's
  request, Kruskal-Wallis follows R for groups of any size (behaviour
  change 56). Committed and pushed.
- **Roadmap tier 4** (2026-11-14): ANCOM (`stats/ancom.rs`, matches
  scikit-bio 0.7.4), the Mantel test (`community::mantel`), NMDS
  (`diversity::nmds`), and the plots `PlotKind::{Ancom, Nmds,
  SharedFeatures, RankAbundance, Mantel}` (`ancom_plot.rs`,
  `shared_features.rs`, `rank_abundance.rs`, `community_plots.rs`); the
  `stamp-cli ancom` command and plot types `ancom`, `nmds`,
  `shared-features`, `rank-abundance`, `mantel`. Tests, lint and web
  bundle done. Committed and pushed.
- **Roadmap tier 3** (2026-11-14): paired t-test and Wilcoxon signed-rank
  test (`GroupTest::PairedT`, `WilcoxonSignedRank`; pairs from
  `Metadata::paired_groups`, the session's `groups.pair_field`); centred
  log-ratio `Transform` on the two-group and multiple-group analyses
  (p-values only); correlation with a numeric metadata field as a fourth
  mode (`Mode::Correlation`, `stats/correlation.rs`, `CorrelationRun` in
  `stats/results.rs`, `stamp-plot/src/correlation_plot.rs`,
  `PlotKind::CorrelationScatter`); command line `--test paired-t|wilcoxon
  --pair-field`, `--transform clr`, and the `correlation` command. Values
  checked against SciPy 1.17. Tests, lint and web bundle done. Committed
  as `bac1bc4` and pushed.
- **Roadmap tier 2** (2026-11-14): alpha diversity, distances
  (Bray-Curtis, Jaccard, Aitchison) and PCoA in
  `stamp-core/src/stats/diversity.rs`; PERMANOVA, PERMDISP and ANOSIM in
  `stats/community.rs`; the plots in `stamp-plot/src/community_plots.rs`
  (`PlotKind::AlphaDiversity`, `Pcoa`, `DistanceBox`, in the two group
  modes) with their Configure plot groups and `--plot-type
  alpha-diversity|pcoa|distance-box` (`--alpha-metric`, `--distance`,
  `--rarefy`). Values checked against scikit-bio 0.7.4. Chao1 and Chao2
  switched to the bias-corrected form. Unclassified categories are not
  features in these analyses. Committed as `ff2ba03`.
- **Roadmap tier 1** (2026-11-14): Mann-Whitney U test
  (`GroupTest::MannWhitney`), Dunn's post-hoc test (`PostHocTest::Dunn`),
  volcano plot (`stamp-plot/src/volcano.rs`) and composition bar plot
  (`stamp-plot/src/composition.rs`), each in the GUI and on the command
  line, with tests. Recorded in `NEW_FEATURES.md` and ticked in
  `docs/ROADMAP.md`. Check `git status` for whether it is committed.
- **Remembered plot settings versioned** (2026-11-14): `DEFAULTS_VERSION`
  and `Saved::up_to_date` in `stamp-gui/src/app.rs`, so that settings
  stored before a default changed no longer override it (this was why
  legends were not at "Best"). Rule added to `CLAUDE.md`. Check
  `git status` for whether it is committed.
- **Group-level rarefaction curves** (2026-11-14): "Curves for" in the
  rarefaction plot offers each sample, each group pooled by sequences, and
  each group by number of samples (`accumulation`, `chao2` and
  `absence_probability` in `stamp-core/src/stats/rarefaction.rs`; `Curves`
  in `stamp-plot/src/rarefaction.rs`; `--rarefaction-curves` on the command
  line). Tests, lint and web bundle done; check `git status` for whether it
  is committed.
- **Example data sub-menu** (2026-11-14): File > Open example data offers
  "Enterotypes" and "Coal seam gas"; the coal profile is compressed by
  `crates/stamp-gui/build.rs` and unpacked when loaded.
- **Rarefaction curve plot** (2026-11-14): `stats/rarefaction.rs` in
  `stamp-core`, `rarefaction.rs` in `stamp-plot`, `PlotKind::Rarefaction` in
  all three analysis types with its Configure plot group, and
  `--plot-type rarefaction` on the command line. Decisions from the user:
  all three analysis types; profiles with fractional counts are refused
  with a message; unclassified categories are never counted as features.
  Recorded in `NEW_FEATURES.md`. Tests, lint and the web bundle were done;
  check `git status` for whether it has been committed.
- Before that: `NEW_FEATURES.md`, this file, the rules in `CLAUDE.md`, and
  version 3.0.0.

## State of the repository

- Branch `rust-port`, pushed to `origin` (tag `feature-parity` is on
  `6b834ba`).
- Tiers 1 to 3 are committed and pushed: `466fc38`, `ff2ba03`, `bac1bc4`.

## Next

- **Manuscript to update for covariate adjustment** (noted 2026-11-29,
  commit e4d20ce). `/srv/projects/donovan/stamp/manuscript/manuscript.md`
  (outside the repository) does not yet describe the adjusted tests:
  "Adjust for" with the linear model, Firth logistic regression, the
  stratified Wilcoxon and Kruskal-Wallis tests and ordinal regression;
  the test list naming the method that runs; the wizard's third design
  answer; `--adjust-for`. Likely places: Table 1 rows, the wizard
  paragraph, and the methods and results outlines. Citation candidates
  (not yet cited): Firth 1993, Heinze & Schemper 2002 (logistf),
  Hothorn et al. 2006 (coin), McCullagh 1980 (proportional odds),
  Wirbel et al. and Pelto et al. for the use in microbiome studies.

A plan for an assistant built on Claude Code (local MCP
server in the desktop app, launching Claude Code) is in
`docs/ASSISTANT_PLAN.md`, saved but not started. What v2 has that the port still lacks is listed under "Not
yet ported" in `docs/CHANGES_FROM_PYTHON.md`; `docs/ROADMAP.md` lists what
was considered and left out.
