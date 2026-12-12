# New features in STAMP v3

Features of the Rust port (STAMP v3) that STAMP v2, the Python version, did
not have. Changes to how an existing v2 feature behaves, and v2 bugs that
were fixed, are recorded in `docs/design/CHANGES_FROM_PYTHON.md` instead; the
numbers in brackets refer to its "Behaviour changes" table.

Add an entry here whenever a feature is added that v2 did not have.

## Running STAMP

- **Analyses on several cores** (`crates/stamp-core/src/stats/parallel.rs`,
  `rayon`). The per-feature tests, White's test, the community permutation
  tests, the distance matrix, the starts of NMDS and the rarefaction curves
  by number of samples share their work among the processor's cores; the results are the same with any number of threads (each feature
  or permutation draws its own stream of random numbers from the seed).
  `--threads N` on the command line, *Threads* in Settings > Preferences;
  one per core by default. See `docs/design/CHANGES_FROM_PYTHON.md` (131).
- **Bootstrap intervals drawn from the values that are not zero**
  (`crates/stamp-core/src/stats/two_group.rs`, `Resample`). The bootstrap
  interval of the Mann-Whitney, Wilcoxon, presence and White's tests draws
  how many of each bootstrap sample's draws land on a value that is not zero,
  then which, which gives exactly the same distribution with far fewer random
  numbers: 46,529 OTUs in 260 samples, Mann-Whitney 65 s to 4 s on one core.
  See `docs/design/CHANGES_FROM_PYTHON.md` (132).
- **Movable frames** (`crates/stamp-gui/src/layout.rs`, `egui_tiles`).
  Profile and groups, Statistics (v2's Properties), the Feature table, the
  Metadata table, the Results table, Configure plot and the Assistant are
  frames that can be dragged by their tabs to any side of the plot or of
  each other, or tabbed together; the plot stays in the middle. Configure
  plot and the Results table, windows in v2, are frames. A closed frame's
  room goes to the plot; the View menu brings it back where it was, or to
  the front when it is behind another tab. The arrangement is remembered
  between runs; Settings > Preferences > Restore window position defaults
  restores the default and puts floating windows back. **The panels'
  names** (2026-12-09): their tabs and the View menu read Data (Profile
  and groups until then), Statistics, Plot (Configure plot until then),
  and for the tables Features, Metadata, Profile, Results, Community and
  ANCOM (each "... table" until then); entries of this file written
  before use the old names.
- **Asking an AI assistant** (Assistant menu, `crates/stamp-gui/src/assistant/`,
  `docs/site/assistant.rst`). "Copy description for AI" copies the data,
  the analysis settings, a description of the plot on screen (its text and
  every item with its tooltip values) and the top results, to paste into
  any chat assistant; "Edit > Copy image" copies the plot. On the desktop,
  "Open Claude Code" connects Anthropic's Claude Code (with the user's own
  Claude subscription) to the window through a Model Context Protocol
  server on 127.0.0.1 with a per-session token: it can read the session,
  results, samples and plot, show any plot, change plot options and the
  analysis, and undo; STAMP answers changes once the analysis and plot have
  caught up. Every change can be undone from the status bar; View >
  Chat activity lists every request. Opening an assistant that is not
  installed installs it with its maker's installer. What is shared, and
  with whom, is in the documentation (`assistant.rst`, "What is shared")
  rather than in a dialog before opening. **Claude
  Code runs inside STAMP**, in the assistant panel on the right of the
  window (opened from the Assistant menu): a terminal built on
  `alacritty_terminal` (ConPTY on Windows) drawn with egui
  (`assistant/terminal.rs`), with keys, paste, Ctrl+C, mouse selection
  (the text selected when the button is let go is kept for Copy, since
  the program's redrawing clears the highlight; 2026-12-08), a right-click
  menu of Copy and Paste (2026-12-08), a scroll bar, and the mouse wheel scrolling the scrollback or, for
  Claude Code's full-screen view, sent to it as mouse reports; the
  computer's own terminal remains available. Its dialog has "Don't show
  this again" (Preferences turns it back on). The tools include
  `set_group_colors` for the color of any group, `switch_samples` to
  leave samples out by name or metadata value ("remove the samples from
  the QS company"), and `set_plot_fonts` for the text sizes and font of
  every plot. **OpenCode** (opencode.ai) runs in the same panel
  (Assistant > Open OpenCode), connected to the same server, for people
  with a ChatGPT plan, GitHub Copilot or another provider rather than a
  Claude plan: STAMP writes `opencode.json` (the server and token, and
  ask-first rules for commands, edits and web fetches) and `AGENTS.md` in
  its assistant folder, in OpenCode 2's form or OpenCode 1's after asking
  `opencode --version`, and installs OpenCode 2 if asked. **Google
  Antigravity** (Google's Antigravity CLI, `agy`) runs there too
  (Assistant > Open Google Antigravity), for a Google account, free or with
  a Google AI Pro or Ultra plan: STAMP writes `.agents/mcp_config.json`
  (the server and token, read as the folder's MCP servers), settings for
  the run given with `--settings` that allow STAMP's tools, and
  `AGENTS.md`, and installs it with Google's installer if asked. **Several
  assistants at once, a panel each** (2026-12-09; before, tabs inside one
  panel named Assistant): OpenCode, Claude Code and Google Antigravity
  each have a panel of their own (`layout::Frame::OpenCode`, `ClaudeCode`,
  `Antigravity`; `assistant::State::panels`), shown when the assistant is
  opened, tabbed together on the right to start with and moved like any
  frame, so two assistants can be put side by side. A panel is the
  terminal with two buttons beneath it, **Separate terminal** (which
  closes the panel once the assistant is open in the computer's own
  terminal) and **Restart**; closing a panel's tab hides it and leaves
  the assistant running, and opening one that is running brings its panel
  to the front. All are connected to the same session. Plan:
  `docs/design/ASSISTANT_PLAN.md`.
- **The assistant can open data** (tool `load_data`,
  `crates/stamp-gui/src/assistant/tools.rs`): asked for other data, it
  opens a profile, a metadata file or both by their paths, in any format
  File > Load profile reads, including several SingleM or Sandpiper files
  combined, a BIOM table with the observation metadata field that gives
  its hierarchy, and a mothur taxonomy file with its groups and names
  files. Every file is read before anything changes, and what cannot be
  loaded is explained without changing the session.
- **Metadata fields added by the assistant** (tools `add_metadata_field`
  and `save_metadata_file`; `Metadata::add_field`, `Session::
  add_metadata_field`). Asked for a grouping or value the metadata file
  does not have, the assistant gives the samples a new field, as values
  per sample or as the samples of each value, which can be used at once
  like any field, for the session only. Without metadata, STAMP makes
  metadata for the profile's samples, grouped by the new field. The
  session description marks the fields added; Undo (the assistant's and
  Edit > Undo) takes them away and Redo brings them back; a saved session
  keeps them. The assistant then asks whether the user wants a metadata
  file with the field, and writes one only if so, never replacing a file
  without the user's agreement.
- **Custom plots drawn by the assistant** (tool `show_custom_plot`,
  `crates/stamp-plot/src/custom/`, `docs/site/assistant.rst`). When none of
  STAMP's plots shows what the user asks for, the assistant describes one
  in a subset of Vega-Lite and STAMP draws it in the middle of the window
  as a figure like its own plots: STAMP's axes, fonts and group colors,
  tooltips, saving as PNG, SVG or PDF, and a description for
  `get_current_plot`. The description can use STAMP's data by name
  ("profile", "samples", "results"), taken when the plot is drawn. Marks
  bar, point, circle, square, tick, line, area, rect, rule, text, boxplot
  and errorbar; stacked, grouped (xOffset) and normalised bars and areas;
  linear, log and sqrt scales; color schemes; layers; transforms filter,
  calculate (with Vega-Lite's expressions), aggregate, joinaggregate,
  window, fold, lookup and bin. What cannot be drawn is refused with the
  reason and changes nothing; what is ignored is reported. Every plot the
  assistant draws is kept and listed by its name under "Drawn by the
  assistant" in the plot selector. The name is required (`name`) and must
  be the assistant's own: one in use by another of its plots, or by one of
  STAMP's plots, is refused. A refinement names the plot it changes
  (`plot`) and replaces it in place; `show_plot` shows a plot drawn earlier
  by its name. Undone
  like any change of the assistant's.
- **The assistant finds every plot and every setting** (tools `list_plots`,
  `get_plot_options`, `show_plot`; `crates/stamp-gui/src/assistant/catalogue.rs`,
  `options.rs`). Several things people call a plot are a setting of another
  plot in STAMP: a violin plot or a beeswarm is the box plot with another
  style, a PCoA, NMDS, db-RDA or CCA the ordination plot with a method, a
  Venn diagram the shared features plot. An assistant that read only the
  names of the plots concluded that STAMP could not draw them. `list_plots`
  now says what each plot shows and lists its forms with the options that
  give each, lists the heatmap of groups, and names the plots of the other
  analysis types; `show_plot` takes the name of a form ("violin plot",
  "NMDS", "Venn diagram", "stacked bar chart") and shows the plot with its
  options, and answers a name it does not know with the plots it may mean.
  `get_plot_options` says what each option takes: the choices of every
  option with a fixed list, which options may be `null`, lists and ranges.
  This is found from the settings themselves (a value is put in an
  option's place and the settings are read back), so a setting added to a
  plot is described without a list to keep up to date. Options may be
  given loosely: a choice as Configure plot words it ("Upper right in
  plot") or in any case, a color as `#rrggbb` or by name; a value that is
  not taken is answered with what is ("box_plot.style cannot be "pie": it
  takes "Box", "Violin" or "Swarm""). A choice that carries a value
  (`{"Cluster": "Ward"}`) now replaces the one before instead of being
  merged into it, and showing the heatmap of groups with options no longer
  puts its columns back to the samples.
- **The assistant reads the distances between samples** (tool
  `get_distances`; `plots::sample_distances`). The distance between every
  pair of samples of the analysis, by the distance of the community tests
  or another named (Bray-Curtis, Jaccard, Aitchison, Euclidean), as a
  matrix of samples by samples or a row for each pair with the groups of
  its samples, for all samples or those named. They are the distances the
  distance heatmap, the sample dendrogram and the distance box plot draw,
  kept with theirs, so that they are computed once. More than 5,000 pairs
  are returned only when asked for, and never cut short without saying.
- **Plot windows that can be saved** (View > Send plot to window, which v2
  had): each plot window has Save as PNG, Save as SVG and Save as PDF
  buttons, so a plot sent to a window can be saved after the main window
  has moved on; the window can be moved outside STAMP's, onto another
  screen.
- **One program per platform, no Python.** A single executable for Linux,
  Windows and macOS with no interpreter or libraries to install.
- **Command line.** `stamp-cli` runs every analysis, writes the result
  tables with v2's column headings, draws every plot, and converts files
  from other tools, so analyses can be scripted.
- **Built-in example data.** File > Open example data offers datasets
  without any files: "Enterotypes" (proportions of phyla and genera in gut
  samples), "Coal seam gas" (sequence counts with a full taxonomy, which
  suits the rarefaction curves) [26], and "Glacier-fed streams": SingleM
  coverage against GlobDB, domain to species, of 158 sediment metagenomes,
  each subsampled to 10 million read pairs, of glacier-fed
  streams in nine mountain ranges (Michoud et al. 2025), an upstream and a
  downstream reach of each stream, with the measurements made at each
  (`examples/GlacierFedStreams`). It opens in the two-group analysis with
  the downstream reaches compared with the upstream ones by the
  Mann-Whitney U test, unpaired like any data when first loaded; choosing
  *Glacier* in "Samples paired by" gives the Wilcoxon signed-rank test. The documentation has a worked
  example on it (`docs/site/example_glacier_streams.rst`): map, PCoA and
  group heatmap of the mountain ranges, the paired test with the paired
  box plot, correlation with pH, co-occurrence.
- **Online documentation** (`docs/site`, published on GitHub Pages), replacing v2's PDF user's guide: installation, a quick start on
  the example data, every control of the window and command, and pages
  that explain each test, post-hoc test, correction and plot for
  biologists, with worked examples and what to look for.
- **Progress of slow work, and cancelling it.** Analyses, every plot
  (those that take a while to compute, such as PCoA with its community
  tests, NMDS, the distance box and Mantel plots and ANCOM, and those
  slow to draw for large profiles), and reading large profiles run in
  the background (on another thread) and show what they are doing with
  a progress bar ("PERMANOVA 412/999") or a spinner, in the status bar and,
  for plots and loading, over the plot area, with a Cancel button; the
  window stays usable meanwhile. `stamp-cli` shows progress bars and
  spinners on standard error when it is a terminal (`--quiet` turns them
  off), and writes results tables row by row instead of building them in
  memory. The window's results and Feature tables are made only when
  shown and write only the rows on screen, so a table of tens of
  thousands of features and hundreds of samples shows at once; moving a
  group in the group list puts the results in the new order without
  computing anything again (community tests and ordinations take the
  groups in alphabetical order whatever order they are listed in).
  Profiles, the tables community analyses work from and the data of the
  composition, rank-abundance, shared-features and rarefaction plots
  keep only the counts that are not zero, so a profile of mostly absent
  features (46,529 OTUs in 540 samples, 99.6% zeros) takes an eighth of
  the memory (145 MB rather than 1.1 GB at its peak) and is turned into
  each of them 4 to 100 times faster, with the same results to the last
  digit. Reading such a profile takes 0.8 s rather than 2.2 s: whole
  counts are read without the general number parser, and the checks of
  the hierarchy look at its columns only.
- **Repeatable resampling.** Bootstrap and permutation tests use a seed that
  can be set in the preferences, so results can be reproduced exactly.

## Files

- **BIOM 2.x (HDF5) tables**, as well as the JSON format v2 read, opened
  directly from File > Load profile and on the command line [9, 48].
- **Profiles in other formats open directly.** BIOM tables and mothur files
  are loaded from File > Load profile without first being converted and
  saved [48].
- **PDF export** of plots, alongside PNG and SVG. The
  PDF is written directly from the plot, with its text as selectable text
  in the embedded plot font.
- **SingleM and Sandpiper profiles.** SingleM condensed taxonomic profiles
  (`singlem pipe -p`, `singlem summarise`, also the variant with extras;
  many samples per file) and Sandpiper condensed profiles (the JSON of
  `sandpiper.qut.edu.au/api/condensed/<run>`, GTDB or GlobDB, one sample
  per file) become profiles of seven ranks, Domain to Species, with
  coverages as values. A taxon's own coverage (SingleM's coverage does not
  include descendants) that stops above species goes into a row padded with
  `unclassified <prefixed taxon>` (`unclassified f__Oscillospiraceae`);
  named taxa lose their rank prefixes; a name with two parents at one rank
  becomes `name (parent)`. Opened from File > Load profile file (several
  files of either kind chosen together are combined) and `stamp-cli
  convert singlem|sandpiper`, and read directly by every `stamp-cli`
  analysis (`--profile`). 1,307 Sandpiper runs (12,276 features) convert in
  about two seconds.
- **Load profile directory.** File > Load profile directory loads the
  SingleM or Sandpiper profiles directly in a directory (typically one
  `singlem pipe -p` output per sample) as one profile, skipping other files
  (only their first 64 KB are read) and naming them in a message. `stamp-cli --profile` and
  `stamp-cli convert singlem|sandpiper` take a directory as well.
- **mOTUs, MetaPhlAn, Kraken, Bracken and HUMAnN outputs**, read directly
  and recognised by their contents: mOTUs 2, 3 and 4 profiles and merged
  tables (with or without full taxonomy, counts or relative abundances);
  MetaPhlAn 3 and 4 profiles (relative abundance, or estimated reads with
  `rel_ab_w_read_stats`), merged tables and GTDB profiles, with the SGB as
  a level; Kraken 1 and 2 reports (also with minimizer columns) and
  MPA-style reports, with a Strain level when reads were assigned below
  species; Bracken tables, combined tables and reports; HUMAnN 3 gene
  families (gene family, genus, species), pathway abundance and pathway
  coverage, joined or not. Clade values become own values, unplaced reads
  `unclassified Root`, missing NCBI ranks `<parent> (no <rank>)`. From a
  file, several files of one tool, or a directory (the window asks which
  kind to load when a directory holds several, such as HUMAnN's three
  tables; `--profile-format` on the command line), and
  `stamp-cli convert profiles`. Design notes and supported versions:
  `docs/design/PROFILER_FORMATS.md`.
- **Example inputs in every format read**, in
  `tests/data/input_file_formats`: one made-up community of ten gut
  metagenomes (healthy and IBD) written as SingleM, Sandpiper, mOTUs,
  MetaPhlAn, Kraken 2, Bracken, HUMAnN, BIOM (JSON and HDF5), mothur and
  IMG/M COG files, with metadata, by `make_examples.py`. Beside them, in
  `<tool>/stool_SRR17283923/`, real output of every profiler for one human
  stool metagenome subsampled to 1,000,000 read pairs, read by the tests in
  `crates/stamp-core/tests/stool_sample.rs`. All of them are kept
  gzip-compressed.
- **IMG/M function tables**, read directly and recognised by their
  contents (`Func_id`, `Func_name`, a column per genome or metagenome;
  `import/cog.rs`, `ProfilerFormat::ImgFunctions`): a COG table gets the
  COG classes and categories as upper levels and `COG0061: annotation`
  features; other tables (Pfam, KO, EC, TIGRFAM) one level of `id: name`.
  One file or several together, or a directory (CHANGES #101). v2 needed
  *Assign COG categories* first, and could not load what it wrote (bug 37).
- **PICRUSt2 tables**, read directly and recognised by their contents
  (`import/picrust2.rs`): predicted functions (EC, KO, COG, Pfam, TIGRFAM;
  one level named after the kind), MetaCyc pathway abundance and coverage,
  the contributions of each sequence (`--stratified`, long or
  `--wide_table`; levels function and Sequence), and the tables
  `add_descriptions.py` writes (`<id>: <description>`). From a file or a
  directory as PICRUSt2 writes it (the window asks whether to load the
  functions or their contributions), with
  `--profile-format picrust2-...` on the command line. Real PICRUSt2 2.6.4
  output for the tutorial's 24 mouse stool samples, with metadata, is in
  `tests/data/input_file_formats/PICRUSt2`, read by
  `crates/stamp-core/tests/picrust2_chemerin.rs`. (STAMP v2 read PICRUSt 1
  output only as BIOM tables.)
- **Gzip-compressed files** (`stamp_core::text::decompress`): every file
  STAMP reads, profiles, metadata, profilers' outputs and the other formats,
  can be gzip-compressed, in the window and on the command line,
  and in directories of profiles. A compressed file is told by its contents,
  not its name; `.gz` is left out of sample names taken from file names. A
  compressed file cut short is reported as such. (STAMP v2 read only plain
  text, and BIOM tables in this port already could be compressed.)

## Statistics

- **The effect size of a multiple-group analysis goes with its test, and
  is named wherever it is shown** (asked by the user, 2026-12-11). STAMP v2
  reported eta-squared, computed from the proportions, whatever the test.
  Now each test has the measure usually reported with it: **eta-squared**
  (η²) for ANOVA and Welch's ANOVA, as before; **eta-squared (H)**, η²(H) =
  (H − k + 1)/(n − k), for the Kruskal-Wallis H test; **Kendall's W** for
  the Friedman test; **Cramér's V** for the chi-square test of presence;
  partial eta-squared when adjusting for covariates, as before. All lie
  between 0 and 1, so the effect size filter and the volcano plot work the
  same way for each. The measure is named on the *Effect size* line of the
  Statistics panel (hover for what each one is), in the heading of the
  feature table, on the effect size filter, along the volcano plot, and in
  the heading of the results table and of `stamp-cli multi-groups`, where
  v2's *Effect size* column is now *Eta-squared*, *Eta-squared (H)*,
  *Kendall's W* or *Cramér's V*. The values agree with R's
  `rstatix::kruskal_effsize`, `rstatix::friedman_effsize` and
  `DescTools::CramerV` on the reference cases and the glacier data. See
  `docs/design/CHANGES_FROM_PYTHON.md` (149).
- **The Kruskal-Wallis H test is reported with its H statistic and its
  effect size; the Community statistics section names the post-hoc test**
  (asked by the user, 2026-12-11). Wherever the p-value of the
  Kruskal-Wallis H test is written, H and eta-squared (H) are written
  before it: above the alpha diversity plot ("H = 10.633, η²(H) = 0.201, p
  = 0.031 (Kruskal-Wallis H test)"), on each measure's line of the
  Community statistics section (the same numbers, so the plot and the
  section can be matched), and on the box and bar plots of a feature in a
  multiple-group analysis ("H = 26.050, η²(H) = 0.668, Uncorrected p-value
  = 3.09e-5"; with several features, above each feature's p-value), where
  it is the number in the feature table. Where a plot is too narrow for
  the line, the statistics go on a line of their own above the p-value.
  With more than two groups the Community statistics section ends with
  "Post-hoc test: Dunn's test (Bonferroni)" (or Tukey-Kramer,
  Games-Howell, Wilcoxon signed-rank (Holm)): the test behind the brackets
  of the alpha diversity plot, which nothing in the window named before.
  The Community table (and `stamp-cli community`) has the H under
  *Statistic* and *Value* and a new **Eta-squared (H)** column. H agrees
  with R's `kruskal.test` on the reference cases. A stratified (adjusted)
  Kruskal-Wallis test is another test and shows neither. See
  `docs/design/CHANGES_FROM_PYTHON.md` (148).

- **Welch's ANOVA** (`MultiGroupTest::WelchAnova`, "Welch's ANOVA",
  `stats/multi_group.rs`): the multiple-group test of means that does not
  assume equal spread, each group weighted by its size over its variance
  (Welch 1951). p-values agree with R's `oneway.test(var.equal = FALSE)`;
  with two groups it equals Welch's t-test. A group with no variance (a
  feature with one value, usually zero, in all its samples) is taken at
  the limit of infinite weight, which R cannot compute; constant groups
  that differ give p = 0. Choosing it in the Statistics panel switches the
  post-hoc test from Tukey-Kramer to Games-Howell. It is also offered for
  ANCOM's log-ratio tests. Command line: `multi-groups --test welch-anova`
  (and `ancom --test welch-anova`).
- **Brown-Forsythe test of equal spread** (`multi_group::brown_forsythe`,
  `results::SpreadSummary`): Levene's test on distances from the group
  medians, run on every feature of every multiple-group analysis, on the
  values the test sees (centred log-ratios with that transform). p-values
  agree with R's `DescTools::LeveneTest(center = median)` (as
  `car::leveneTest`); NaN when a group has fewer than two samples. Each
  feature's p-value is a new last column of the multiple-group results
  table, *Equal spread p-value (Brown-Forsythe)*, after STAMP v2's
  columns. The Statistics panel and `stamp-cli multi-groups` (on stderr)
  report how many features differ in spread (p < 0.05), and caution when
  more than 10% do (twice chance) and the test is ANOVA. Not shown for the
  test of presence or the Friedman test. The analysis wizard uses the same
  count to choose Welch's ANOVA (see the wizard entry).
- **Friedman test** for matched groups in the multiple-group analysis: the
  same subjects (patients, sites) sampled once in every group. A "Subject
  field" of the metadata names the subject of each sample
  (`Metadata::matched_groups`); subjects without exactly one sample in
  every chosen group are left out and the number matched is shown. The
  p-value is the tie-corrected chi-square approximation and agrees with
  SciPy. Its post-hoc test, the only one offered with it, is **Wilcoxon
  signed-rank (Holm)**: the signed-rank test for each pair of groups with
  Holm's correction, and paired t intervals at the level a Bonferroni
  adjustment gives each pair. Command line: `multi-groups --test friedman
  --pair-field FIELD`, `post-hoc --test wilcoxon --pair-field FIELD`.
- **Tests of presence or absence** (`stats/presence.rs`): is a feature
  found in more of the samples of one group, whatever its abundance where
  it is found? **Fisher's exact test (presence/absence)** for two groups,
  **McNemar's test (presence/absence)**, exact, for paired samples, and the
  **Chi-square test (presence/absence)** for multiple groups, which notes
  features with expected counts below five. They agree with SciPy. The
  effect size and interval of the two-group tests stay the difference in
  mean proportions (bootstrap); the centred log-ratio transform does not
  apply. Command line: `--test fisher-presence`, `--test mcnemar
  --pair-field FIELD`, `--test chi-square-presence`.
- **Pairwise PERMANOVA, ANOSIM and PERMDISP**: with three or more groups,
  the community tests are followed by each test between every two groups,
  on their samples alone, with Holm-corrected p-values
  (`community::PairwiseRun::of`, resumable like the other tests; its random
  numbers are drawn after theirs, so their results are unchanged). The
  ordination plot lists up to six pairs of the PERMANOVA and counts more;
  the Community table and the command line list every pair.
- **Mann-Whitney U test** (Wilcoxon rank-sum test) for two groups: a
  rank-based test that does not assume the proportions are normally
  distributed. The p-value is exact when there are no ties and either
  group has eight samples or fewer, and otherwise from the normal
  approximation with corrections for ties and continuity; it agrees with
  SciPy. The confidence interval for the difference in mean proportions is
  a bootstrap interval, as for White's test.
- **Dunn's test** as a post-hoc test, the rank-based companion of the
  Kruskal-Wallis H test: every pair of groups compared by their mean ranks,
  with the Bonferroni adjustment. Its confidence intervals are Welch
  intervals at the adjusted level, since the test itself gives none.

- **ANCOM** (analysis of composition of microbiomes), for two or more
  groups: for every pair of features, the logarithm of their ratio is
  compared between the groups (ANOVA, or Kruskal-Wallis), each feature's
  p-values are adjusted by the Holm-Bonferroni method, and W counts the
  features it differs from. Features whose W is above the detection
  threshold are called different: by default W above 70% of the other
  features, as in the reference implementation ANCOM 2.1 and ANCOMBC's
  `ancom()` (60%, 80% and 90% can be chosen too), or scikit-bio's
  empirical cut-off (CHANGES #100). W agrees with scikit-bio 0.7.4, and
  the calls with scikit-bio and with ANCOMBC's rule. Zeros are replaced as
  for the centred log-ratio transform. On the command line: `stamp-cli
  ancom`, which writes a table of W, the call and the effect on the
  log-ratio scale for every feature (`--test`, `--alpha`, `--detection`,
  `--group`, `--present-in`).
  - *For large profiles* (2026-12-06): as in ANCOMBC (`prv_cut`), only the
    features present in at least 10% of the samples are tested by default
    (**Test features in at least** in the window, `--present-in` on the
    command line; 0% tests every feature), checked against ANCOMBC's rule
    in `tests/reference`. ANCOM runs on several cores with the same result
    on any number of them; with ANOVA it tests a block of features against
    all the others from sums kept per feature, and the other tests work
    out each feature's p-values on their own, so memory grows with the
    features rather than with their square. A profile too large to finish
    in about a minute (features² × samples, weighted by the test) is
    refused with a message giving the most features the test allows.
- **Mantel test** (correlation tab): are the distances between samples'
  communities related to how far apart the samples are in a numeric
  metadata field? The statistic is the Spearman or Pearson correlation
  chosen for the analysis; the two-sided p-value comes from permuting the
  samples. The statistic agrees with scikit-bio.
- **NMDS** (non-metric multidimensional scaling) of the samples by
  Bray-Curtis, Jaccard or Aitchison distance, in two dimensions, with
  Kruskal's stress. It keeps the best of the PCoA layout and 20 random
  starts (as vegan's `metaMDS`), each run until its stress no longer
  falls, from a fixed seed, so it is the same every time. The starts run
  on several cores, each given up only against the starts before it and
  settled in order afterwards, so the layout is the one made by running them
  one after another (2026-12-06: 540 samples, 19 s on one core, 7 s on
  four).
- **Correlation with a numeric metadata field**, as a fourth kind of
  analysis beside multiple groups, two groups and two samples. Every
  feature's proportion is correlated with a number known for each sample
  (a depth, an age, a concentration) by Spearman's rank correlation or
  Pearson's r, with a two-sided p-value and the usual multiple-test
  corrections; the values agree with SciPy. Samples with no number in the
  field are left out, and the status bar says how many. Features can be
  filtered by corrected p-value and by the size of the correlation. On the
  command line: `stamp-cli correlation --field FIELD`, with `--method
  spearman|pearson`, `--correction`, `--significance` and
  `--min-correlation`.
- **Paired tests for two groups**: the **paired t-test** and the
  **Wilcoxon signed-rank test**, for designs where each sample of one
  group belongs with a sample of the other (the same subject before and
  after, say). A "Pair field" names the metadata field that says which
  samples belong together; a value shared by exactly one sample of each
  group makes a pair, and samples without such a partner are left out of
  the analysis and its plots, with a count of both shown. The signed-rank
  p-value is exact for up to 50 pairs (tied differences included) and from
  the normal approximation beyond that, as in SciPy; its confidence
  interval is a bootstrap over the pairs. On the command line: `--test
  paired-t|wilcoxon --pair-field FIELD`.
- **Centred log-ratio transform** as an option ("Transform") before the
  two-group and multiple-group tests. Proportions sum to one, so a rise in
  one feature lowers all the others; with the transform, each p-value is
  computed from the logarithm of the feature relative to the geometric
  mean of all the features of its sample (zeros replaced as for the
  Aitchison distance). Only the p-values change: effect sizes, confidence
  intervals, group means, the post-hoc tests and the plots stay in
  proportions. It does not apply to White's test, which works on counts.
  On the command line: `--transform clr`.
- **Tests on the community as a whole**, for two or more groups, on the
  distances between samples: **PERMANOVA** (do the groups differ?),
  **PERMDISP** (do the groups differ in how spread out their samples are,
  which can by itself make PERMANOVA significant?) and **ANOSIM** (the
  older rank-based alternative). Each p-value comes from permuting the
  group labels (999 times unless changed), with the random numbers seeded
  so that a result can be repeated. The statistics agree with vegan's
  `adonis2`, `anosim` and `betadisper` (PERMDISP by Anderson's definition,
  with every principal coordinate, which is not scikit-bio's for distances
  that are not Euclidean). They are written above the PCoA plot, and printed by the command line
  when it draws one.
- **The community analysis**: the tests of whole communities have a place
  of their own, apart from the tests of features. A **Community** section
  at the foot of the Statistics frame holds their settings (distance,
  proportions or rarefied, permutations, the diversity test or the
  correlation) and their main results, and **View > Community table** lists
  every test (with **Download**). For groups: PERMANOVA (with R²), ANOSIM
  and PERMDISP of all the groups, the same three tests between every pair
  of groups (Holm-corrected), and the test of each alpha diversity measure
  (Mann-Whitney U / Kruskal-Wallis by default, or the t-test / ANOVA, or
  Welch's tests). For a numeric field (correlation): the Mantel test and the
  correlation of each diversity measure. They run in the background for the
  samples and groups of the analysis's results, whatever plot is shown, with
  their progress and Cancel in the status bar; the ordination plot (PCoA,
  NMDS), the distance box plot (PERMDISP), the Mantel plot and the alpha
  diversity plots show them. `stamp-cli community` writes the same table
  without a plot (`--numeric` for a numeric field, `--adjust-for`,
  `--distance`, `--rarefy`, `--permutations`, `--diversity-test`, `--seed`).
  Core: `stats::community_analysis` (`CommunityAnalysisRun`, resumable),
  `table::community_table`; GUI: `Session::update_community`,
  `layout::Frame::Community`.
- **Multi-factor PERMANOVA**: with fields in *Adjust for*, the community
  analysis tests the group field (or the numeric field) and each of those
  fields given the others, with R² for each, as vegan's `adonis2(...,
  by = "margin")` (every eigenvalue kept; the samples permuted against the
  fields as they are, all fields on the same permutations; permuted
  statistics reproduced exactly, also for a field partly nested in another;
  `stats::permanova`). The diversity tests are adjusted too.
- **A Design section**, at the top of the Statistics frame (two groups,
  multiple groups, correlation; shown once metadata is loaded), says how
  the samples belong together, once, for every test beneath it: **Samples
  paired by** (the field naming the subject of each sample; *Not paired*
  by default) and **Adjust for**. Choosing a pair field makes the design
  paired: the test of the features takes its paired form (paired t-test,
  Wilcoxon signed-rank, McNemar; Friedman for several groups), the tests
  of unpaired samples are greyed out, and the community tests compare
  within subjects. Pairing and adjusting exclude each other. Samples are
  paired only by that field, never by name or order.
  `Session::set_pair_field`, `fit_test_to_pairing`.
- **Community tests of paired and matched samples.** With a pair field,
  PERMANOVA, ANOSIM and PERMDISP (of all groups and of every pair of
  groups) permute the samples only within each subject (vegan's `strata`),
  and each diversity measure is compared within subjects: the Wilcoxon
  signed-rank test or the paired t-test for two groups, the Friedman test
  for more. The section, the table ("Permuted within subjects") and the
  ordination plot say so, and the alpha diversity plot can join the two
  samples of each pair (*Join paired samples*, `--box-pairs`).
  In the glacier-fed stream example the two reaches of a stream differ in
  composition within streams (PERMANOVA p = 0.002) though not when
  permuted freely (p = 0.25). Command line: `stamp-cli community
  --pair-field FIELD`, and the community plots of `two-groups` and
  `multi-groups` run with `--pair-field`. `CommunityTest::start_within`,
  `PairwiseRun::within`, `CommunityDesign::Groups::subjects`.
- **The Statistics frame by what each part acts on** (2026-12-02):
  *Design* (what is compared and how the samples relate, shared by all
  tests), *Feature statistics* (with the filters as its *Filters* part)
  and *Community statistics*. The sample, group and numeric-field choosers moved into
  Design (`compared_rows`); see CHANGES #89.
- **Click a sample in a plot to find it in the Metadata table**
  (2026-12-05). The Metadata table comes to the front, scrolls to the
  sample's row and highlights it: a point of an ordination (PCoA, NMDS,
  db-RDA, CCA), correlation or map plot, a sample's bar in the bar plot, a
  sample's point in a box plot, a sample's rarefaction or rank-abundance
  curve, and the name or color strip of a sample in the composition plot
  and heatmap. The pointer turns into a hand over samples that can be
  clicked; clicking a feature still selects the feature. Regions carry a
  kind (`figure::ItemKind`, `Figure::sample_region`);
  `StampApp::show_sample_in_metadata`, `shown_sample`. The Metadata table
  no longer keeps a 200-point minimum height, which clipped its last rows
  in a short frame.
- **Several rows selected at once, marked in the plots**
  (`crates/stamp-gui/src/row_selection.rs`, `app.rs`, 2026-12-05). In the
  Metadata, Feature, Profile, Results and ANCOM tables a click selects a
  row alone, Ctrl+click (Command+click on macOS: egui's `command`) adds or
  removes one, and Shift+click selects the rows from the one last clicked
  (Ctrl+Shift adds them); Ctrl+click on a sample or feature in a plot adds
  or removes it too. The tables of features share one selection, whose
  last-clicked feature is the session's selected feature (the
  single-feature plots show it). Every plot marks the samples and features
  selected on screen: a red ring round points (volcano, scatter, ANCOM,
  prevalence-abundance, ordination and the other sample plots), a red
  outline round rows, bars, boxes and strips (extended error bar, heatmap
  rows, the group heatmap's rows, composition segments), and a red dot
  above a selected sample's bar in the bar and composition plots;
  the single-feature plots and the co-occurrence matrix do not mark
  features. Saved images are unchanged. `StampApp::selected_features`,
  `selected_samples`, `click_feature_row`, `click_sample_row`,
  `click_sample_in_plot`; `figure_painter::Marked`, `mark_items`;
  `Figure::mark_last`; `headless::Renderer::click_with`. A click on a
  selected row, or a selected point in a plot, deselects it (the others
  stay selected).
- **Highlighting samples by group or metadata** (`app.rs`
  `sample_highlight_controls`, `SampleHighlight`; `Figure::highlight_samples`;
  `PlotKind::shows_samples`, 2026-12-05). The Highlight controls below the
  plot gained a first box: *Feature* (fixed) in the plots that highlight
  features, *Group* or *Metadata* in the plots that draw samples. *Group*
  then offers the groups of the group field and, for the group chosen,
  *All samples* or one of its samples; *Metadata* the metadata fields and
  (categorical fields only) then their values. The samples are ringed in
  red in the figure itself, so saved images have it; the bar and
  composition plots put a red dot above each one's bar (`Region::dot`,
  `Figure::dot_last`), and a heatmap outlines its column. The map, the
  rank-abundance curves and the rarefaction curves highlight no samples
  (`PlotKind::highlights_samples`). Kept in saved sessions and stepped
  through by Undo.
- **Highlighting selects in the tables** (`StampApp::locked_samples`,
  `locked_features`, `with_locked`, `set_highlight_enabled`, 2026-12-05).
  The samples or features the Highlight controls choose are selected in
  the Metadata table or the tables of features (while the plot shown
  highlights that kind of item) and held there: clicks select more rows
  beside them but cannot deselect them. A tick box beside "Highlight:"
  switches highlighting off, in the plots and the tables, keeping the
  choices; kept in sessions and stepped through by Undo.
- **Metadata rule that highlights** (`app.rs` `metadata_panel`,
  `StampApp::select_samples`, `highlight_matching_samples`, 2026-12-05).
  The Add/Remove box of the Metadata table's rule (its *Filter:* label
  gone) also offers *Highlight*: Apply then selects the matching samples'
  rows, as clicking them would, and the plots mark them.
- **Group legends select their samples** (`ItemKind::Legend`,
  `Figure::legend_region`, `StampApp::click_group_in_legend`, 2026-12-05).
  Each entry of a legend has an area; clicking a group's entry selects the
  group's samples in the Metadata table, which comes to the front
  (Ctrl/Command+click adds them); its tooltip gives the number of samples
  in the group (and how many are switched on, when not all).
- **Selected features drawn as highlighted** (`StampApp::chosen_features`,
  2026-12-05). Features selected in the tables or clicked in a plot are
  added to the features highlighted, so the plots that highlight features
  draw them in red and name them (volcano: *Name highlighted features*).
  The feature STAMP picks for the single-feature plots when none was chosen
  is not.
- **Selection and highlighting drawn alike** (`StampApp::marked_items`,
  `Figure::highlight_features`, `Region::outline`, `Region::members`,
  `Figure::legend_members`, 2026-12-05). A feature or sample selected in a
  table (or clicked in a plot, or chosen by a legend or a Metadata rule) is
  drawn exactly as the Highlight controls draw it, in the figure and so in
  saved images, in every plot of every analysis; the screen-only rings and
  outlines are gone, except for a selected feature in the plots that draw
  samples (heatmap rows, the boxes of a box plot of several features);
  the composition plots mark samples only, never features. The map, rank-abundance and rarefaction plots, and
  the composition plot of two samples, mark nothing selected and switch
  the Highlight controls off (`PlotKind::marks_nothing`). The group heatmap outlines highlighted rows and the
  co-occurrence heatmap the row and column of each highlighted feature, and
  both take the Highlight controls' *Feature*; a heatmap outlines a
  highlighted sample's whole column; the profile bar plot puts a red dot
  above a highlighted feature's bars instead of reddening its name.
  Clicking an entry of an ordination's legend of colors or shapes from
  metadata selects the samples drawn so. A click on a legend entry whose
  samples are all selected deselects them, and a marker of the map selects
  every sample at its place, those of markers beneath it too
  (`StampApp::click_samples`, `Figure::members_last`). A GUI test compares, for every
  plot and analysis, the figure highlighted by the controls with that of
  the same items selected in the tables.
- **The Profile table follows the selected feature** (`PROFILE_TABLE`,
  2026-12-05). Like the Feature, Results and ANCOM tables, the Profile
  table scrolls to a feature selected elsewhere, and a feature clicked in
  it scrolls the others.
- **Names beside points stay inside the plot** (`crates/stamp-plot/src/axes.rs`,
  2026-12-05). The names of features in the volcano, scatter and ANCOM
  plots, and of samples in the ordination plot, go to the right or left of
  their points where they cover no other name or point, and otherwise to
  the nearest free place anywhere in the plot (a line up or down, a step
  further across), joined to the point by a thin line; where none is
  free, to the place covered least. The most significant features are
  placed first. Before, a name that met another moved down a line at a
  time, up to eight lines, never up and with no line to its point: names
  of features near the bottom of a volcano plot (many highlighted Archaea
  of the glacier example) went below the x-axis, over the tick labels and
  each other, and off the figure. `point_labels_avoiding`,
  `PointLabel::priority`. The prevalence-abundance plot's names are placed
  the same way, clear of its legend too (`point_labels_clear_of`); they
  had moved down past the bottom of the panel.
- **Select a sample in the Metadata table and see it marked in the plots**
  (2026-12-05). Clicking a row of the Metadata table (anywhere but its
  tick box, which is now apart from the name) selects the sample, as a
  row of the Feature table selects a feature; so does clicking a sample in
  a plot. Every plot that shows samples marks the selected one on screen:
  a red ring, with a thin white edge inside, round its point (each panel
  of an ordination plot; the start of a rank-abundance curve and the end
  of a rarefaction curve), the marker repainted on top of any others; a
  red outline round a sample's bar or color strip. Saved images are
  unchanged. Regions carry a `figure::Mark` (ring, outline, none; the
  ring for small square areas); `figure_painter::mark_sample`; the plot
  windows mark it too.
- **Font-size labels that switch their text off** (2026-12-05): in
  Configure plot of the ordination plot, *Notes above the plot*,
  *Explanatory variables* and *Sample names* under Font sizes are tick
  boxes that show or hide that text (the notes, the names of db-RDA and
  CCA variables, the sample names; "Name the samples" left Styling), and
  the shared features plot's *Notes above the plot* likewise
  (`ordination_plot::Options::show_notes`, `label_variables`,
  `shared_features::Options::show_notes`; `Rows::font_check`). The map of
  sample locations has the same tick box, *Notes above the map*
  (2026-12-09; `map_plot::Options::show_notes`).
  The alpha diversity plot has it too, in place of *Show p-value* and the
  size *Titles and p-values*: its notes are the p-value with its test and
  the note that the samples were rarefied (2026-12-09; the plot's
  `BoxOptions::show_p_value` and `title_font_size`, read by
  `community_plots::alpha_plot` as the switch and size of both).
- **Restore defaults in the Statistics frame** (2026-12-05), below its
  scrolled sections, for the analysis shown: its test and options, the
  post-hoc test (multiple groups), the filters and the community
  statistics' settings (shared by the analyses of groups and the
  correlation) go back to those of a new session; what is compared, the
  pairing and the fields adjusted for are kept, as are the other analyses.
  One step for Undo (`Session::restore_defaults`,
  `StampApp::restore_statistics_defaults`; test
  `restore_defaults_resets_only_the_analysis_shown`).
- **ANCOM's settings are beside its results** (2026-12-02): its test of
  the log ratios and significance level are at the top of the ANCOM table
  and in Configure plot for the ANCOM plot (one pair of settings, shown in
  both); the ANCOM section of the Statistics frame and its Run ANCOM
  button are gone. ANCOM runs only while its plot is shown or its table is
  the tab in front, when something that changes its result has changed
  (`StampApp::ancom_wanted`, `ancom_settings`).
- **ANCOM as an analysis of its own in the window** (as first added; see
  the entry above for where its settings are now): an **ANCOM** section
  at the foot of the Statistics frame (two groups, multiple groups) holds
  its test of the log ratios (ANOVA, Welch's ANOVA or Kruskal-Wallis) and
  significance level, runs it when asked (**Run ANCOM**, or by showing its
  plot or table) with progress and Cancel in the status bar, and says how
  many features differ; **View > ANCOM table** lists W, the verdict and
  the effect of every feature, with Download. `Session::update_ancom`,
  `layout::Frame::Ancom`.
- **`stamp-cli community --group1/--group2`** compares two groups (the
  second, if not named, being all other samples), as `two-groups` does.
- **Distances between samples**: Bray-Curtis (on proportions), Jaccard (on
  which features are present) and Aitchison (Euclidean distance after the
  centred log-ratio transform, with zeros replaced multiplicatively).
  **Sørensen** (asked by the user, 2026-12-10; `Distance::Sorensen`,
  `--distance sorensen`, "Sorensen" or "Sørensen" for the assistant): the
  Sørensen-Dice dissimilarity, Bray-Curtis of presence and absence,
  (b + c) / (2a + b + c) for a shared features and b and c in only one
  sample each. It is J / (2 - J) of the Jaccard distance J, so the two
  order the pairs of samples alike (the same ANOSIM R) but give
  different PERMANOVA, PERMDISP, PCoA and clustering. Every test, plot
  and table of the community analysis takes it; two empty samples are at
  no distance, as with the others. Checked against vegan's
  `vegdist(x, "bray", binary = TRUE)` on the four kinds of data and the
  glacier example (`tests/reference/cases_community.R`,
  `distance_sorensen`).
- **Alpha diversity** of each sample: observed features, the Shannon index
  (natural logarithm), the Simpson index (1 - sum of squared proportions)
  and the Chao1 estimate, compared between groups with the Kruskal-Wallis
  H-test.
- **A stated normalisation** for these analyses: the proportions of each
  sample as they are, or every sample rarefied (randomly subsampled,
  seeded; an exact draw without replacement, made feature by feature, so
  samples of millions of sequences take milliseconds) to the depth of the smallest sample, which the plot then states.
  A sample without sequences does not set the depth (which would rarefy
  every sample to nothing) and stays empty, as in proportions; the note on
  the depth says how many there are.
  Rarefying needs counts of sequences, as does Chao1; a profile of
  fractional values is refused with a message. Unclassified features are
  treated as the "Unclassified" setting says, as everywhere else.

- **Computed post-hoc p-values.** Tukey-Kramer and Games-Howell report a
  p-value rather than a bound such as `< 0.05`, and confidence intervals at
  any coverage rather than five tabulated ones [47].
- **Adjusting for other variables (covariates).** *Adjust for* in the
  Statistics panel (two groups, multiple groups, correlation;
  `--adjust-for FIELDS` on the command line) takes any number of metadata
  fields, numeric or categorical, and runs the test in its adjusted form:
  the t-test, ANOVA and Pearson correlation as a **linear model**
  (adjusted difference in mean proportions with its confidence interval,
  partial eta-squared, partial correlation; without covariates it is the
  t-test, ANOVA or Pearson correlation exactly); Fisher's and the
  chi-square presence tests as **Firth's penalised logistic regression**
  (penalised likelihood-ratio test; adjusted odds ratio with its profile
  interval, drawn as the two-sample ratios are); and the Mann-Whitney and
  Kruskal-Wallis H tests as the **stratified Wilcoxon or Kruskal-Wallis
  test** for one categorical covariate (as R's `coin` with `| block`) or
  **proportional-odds (ordinal) regression** otherwise (likelihood-ratio
  test), with the linear model's adjusted difference as effect size. While
  fields are chosen the test list offers only the adjusted methods, under
  their own names ("Linear model", "Logistic regression (Firth)",
  "Stratified Wilcoxon test", "Ordinal regression", "Partial correlation
  (Pearson)"), and a test with no adjusted form switches to the nearest
  method (Welch's t-test to the linear model, for example). Samples
  with no value for a covariate (an empty cell, "NA" and the like, or text
  in a field of numbers) are left out, and the number of the samples
  compared that were is shown. A field is numeric if at least three of its
  values are numbers, making up 90% of those given; numeric covariates are
  centred and scaled, so that their units do not matter to the fits. The
  analysis wizard asks whether another variable differs between the groups
  (a third answer to its design question) and recommends an adjusted test.
  Reference values from R's `lm`, `logistf`, `coin` and `ordinal::clm`
  (`tests/reference/reference_values.R`). Not adjusted: the post-hoc
  tests, the box and bar plots, and the effect-size filters.

## Window

- **Select samples by name in the Metadata table** (2026-12-09): the list
  of fields of the table's rule (*Add / Remove / Highlight all samples
  where ...*) starts with *Sample*, whose values are the sample names, so
  one sample among hundreds is switched off or highlighted by typing part
  of its name (`MetadataFilterUi::sample`, `Session::samples_named`).
- **Long drop-down lists are searched by typing** (2026-12-09): a list of
  more than ten choices (`drop_down::SEARCH_FROM`) opens with a Search box
  that has the keyboard. Typing keeps the choices that contain the text,
  in any case, those that start with it first (`drop_down::matching`);
  Enter takes the first, Esc closes the list. The list opens at the choice
  made now, keeps its height while open, and draws only the rows in view,
  so a list of thousands of samples costs no more than a short one. One
  implementation (`drop_down::show`) serves every list: the panels
  (`choose`, `choose_grouped`, `choose_allowed`), the bars above the
  tables, the Highlight boxes, Configure plot (its rows and the *Against*
  feature list), the Assistant's lists, and *Adjust for*, where Enter
  ticks or unticks the first field listed and the list stays open.
- **Edit menu**: **Undo** and **Redo** (Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y)
  step through up to 50 changes to the analysis and the plot, whichever
  control or assistant made them: changes are found by comparing the
  settings with how they were at the last frame (`History`,
  `StampApp::undo`, `redo`), changes within 0.75 s of each other are one
  step, selecting a feature is none, a step that in the end changed
  nothing is passed over, and loading data clears the history. Undo covers
  the analysis settings, filters (including the Sample filter), the
  unclassified choice, ANCOM's settings and features selected by hand
  (follow-up review, 2026-12-04).
  *Copy image* puts the plot on the clipboard as a picture (it was "Copy
  plot image" in the Assistant menu), *Copy feature name* the name of the
  selected feature, and *Copy feature statistics* its row of the results
  table with the headings, without the columns of each sample
  (`copy_plot_image`, `copy_feature_name`, `copy_feature_statistics`).
- **Find features in the Feature table**: a search box shows only the
  features whose name contains the text typed, whatever its case
  (`set_feature_search`).
- **The Results table shows the statistics alone**; *Show sample specific
  results* adds the columns of each sample. The saved table always has
  them (`set_results_sample_columns`).
- **A Results table button in the Statistics section**, like the Community
  table and ANCOM table buttons of theirs; all three now bring their table
  to the front when it is already shown behind another tab (they did so
  only when it was hidden; `StampApp::open_frame`). The Profile section
  has a Profile table button in the same way.
- **Menus and tabs tidied**: the tables along the bottom start in the
  order Metadata, Profile, Results, Community, ANCOM (`LAYOUT_VERSION` 7,
  so a remembered arrangement is reset once); *View > Assistant* is gone
  (the panel opens from the Assistant menu) and *View > Assistant
  activity* is *Assistant > Chat activity*, in a section with *Stop
  sharing*.
- **PNG images on a transparent background**: *Transparent background* in
  the Save plot as PNG window (remembered between runs), and
  `--plot-transparent` on the command line, which also leaves the
  background out of an SVG or PDF (`Figure::without_background`).
- **The Feature, Results and ANCOM tables are linked**: a feature clicked
  in any one is selected in all three and the others scroll to it (before,
  only the Feature table followed the Results table).
- **The Load profile file dialog lists each kind of file**: *All profile
  files* (as before), then *STAMP profile (\*.spf, \*.spf.gz)*, *BIOM
  table*, *mothur taxonomy* and one for each profiler, then *All files*
  (`platform::profile_filters`).
- **More keyboard shortcuts**, rearranged: Ctrl with a letter for files
  and settings (Ctrl+T Load metadata, Ctrl+L Load session, Ctrl+S Save
  session, Ctrl+P Preferences, Ctrl+G Analysis wizard, Ctrl+D
  Documentation, Ctrl+F Forum) and Ctrl+Shift with a letter for each frame
  of the View menu (G, S, E, F, M, P, R, C, A) and Send plot to window
  (W). See *Keyboard shortcuts* in the user guide.
- **Sessions**: *File > Save session* writes the profile, the metadata and
  the whole state of the window (analysis, design, filters, plots and
  their options, selected feature, group colors and order, frames,
  preferences, table sorting) to one `.stm` file; *File > Load session*,
  or `stamp file.stm`, brings STAMP back exactly as it was. Results are
  recomputed, identically, from the saved seed. `session_file.rs`;
  `StampApp::session_bytes`, `load_session`. Column widths of the tables
  now start afresh with each profile loaded.
- **The groups can be put in any order.** Each row of the group list has
  a handle to drag it by; a line shows where it will go. The
  multiple-group analysis, its tables and every plot list the groups in
  that order (v2 and earlier builds: always alphabetical). A group has
  the color and the marker shape of its place in the list (2026-12-09;
  before, of its place in alphabetical order, so that moving a group left
  them as they were): moving a group gives it those of its new place, and
  a color chosen for a group stays with it (`Groups::position`,
  `Session::group_color`, `group_markers`). Undo covers it; another group field starts
  alphabetically (`Session::set_group_order`, `move_group`,
  `Groups::in_order`). Not on the command line.
- **Help > Documentation and Help > Forum** open the user guide
  (donovan-h-parks.github.io/STAMP/docs/) and the users' group
  (groups.google.com/g/stamp_help) in the web browser.
- **Fisher's exact test is quick for counts in the millions.** It added up
  every table with the margins of the observed one: 26 million for a
  feature of a PICRUSt profile, over two minutes for its 333 features. It
  now adds up the tables that can change the sum (those within a part in
  10^20 of it), with the same results; the example takes half a second.
- **Analysis wizard** (Assistant > Analysis wizard, Ctrl+G;
  `crates/stamp-gui/src/wizard.rs`, `wizard_ui.rs`,
  `docs/site/wizard.rst`), in front of STAMP's other windows; it stays open
  after setting up an analysis, so that each recommended plot can be shown in
  turn. A few questions lead from what the user wants to
  know to the analysis, test and plots that answer it: what is compared
  (two samples, two groups, multiple groups, samples along a measured
  variable), the research question (features that differ, that follow the
  variable, that occur together; communities; diversity; composition;
  sequencing depth), and, for features that differ between groups, whether
  the same subjects were sampled in every group and what the data look
  like. Each choice is a card with a small drawing and an "i" button for a
  longer explanation with an example. Every choice is always shown; those
  the loaded data cannot support are greyed and say why (no metadata, too
  few groups, no numeric field, no field that matches subjects, proportions
  where counts are needed). The size of the smallest group, or the number
  of matched subjects, marks one answer about the data as suggested. The
  last page names the test, lists what will be set, explains why, lists the
  plots with what each is for, alternatives and what to report; "Set up
  this analysis" chooses the settings (with the Benjamini-Hochberg FDR),
  runs the analysis and shows the first plot. For multiple groups with
  "most data" it chooses Welch's ANOVA with Games-Howell over ANOVA with
  Tukey-Kramer when the groups differ twofold in size or when the
  Brown-Forsythe test finds the spread of over 10% of the features
  different (`Facts::spread`, `Facts::spread_clr`), and says which and why.
  The flow chart it follows is in `docs/design/WIZARD_PLAN.md`. "At a glance" in the same window shows the
  tests as one table (`wizard::GLANCE`): a row for each of 18 tests under
  what it is for, with its drawing, when to use it, what it does and what
  it assumes; rows the data cannot support are greyed with the reason, and
  "Show" on a row opens its recommendation. The first page chooses the
  parent level, profile level and group field, each with an "i" that
  explains it (as each choice's "i" does, in its tooltip and when clicked), and the recommendation's "Data used"
  chooses the samples, groups, pairing or subject field, or numeric field
  among those the data allow, and the feature shown by the single-feature
  plots (from a list with a search box; selected in the Feature table too,
  which scrolls to it); undoing the analysis the wizard set up
  (Assistant > Undo assistant's last change) puts these back too.
- **Sample filter.** Below the group field, a metadata field and the values
  whose samples every analysis and plot uses (tick or untick each value);
  samples left out are excluded from everything, groups left empty
  disappear, and the number of samples kept is shown. The command line has
  the same choice for every command that reads metadata: `--where
  FIELD=VALUE` (repeat for alternatives of one field; different fields must
  all match), numeric `--where "FIELD>=X"` (`<`, `<=`, `>`, `>=`), and
  `--where-not FIELD=VALUE`. Both use `SampleSelection` in
  `stamp-core/src/selection.rs`.
- **Color schemes** [27]: Settings > Preferences > Color scheme chooses dark, light,
  "Classic light" (STAMP v2's colors: grey panels, white boxes and plot
  area), one of the four Catppuccin schemes (Latte, Frappé, Macchiato, Mocha), or
  Solarized Light or Dark (`crates/stamp-gui/src/theme.rs`). Classic light
  is the default.
- **A color for each group**, kept across every plot and chosen with a
  color picker in the group list [27, 28].
- **Pool unclassified features into one** ("Pool into a single feature" in
  the Unclassified box, `--unclassified pool`): all the unclassified
  features of a profile level are added together into one feature,
  "Unclassified", which is tested and plotted like any other; with a parent
  level, one per parent category ("Unclassified (Firmicutes)"). Useful for
  profiles such as SingleM's, where each taxon has its own unclassified
  row [75].
- **Sortable tables.** The feature, results and metadata tables sort by any
  column [38].
- **Profile table** (View > Profile table; `crates/stamp-gui/src/profile_table.rs`).
  The loaded profile as a table, a row per feature at the profile level and
  a column per sample, so the values behind a result can be read without
  opening the file. It follows the Profile level, Parent level and
  Unclassified settings, and shows either the proportion of the parent
  level in percent (what the tests compare) or the values of the file
  summed to the level. Options: only the active samples; a column for each
  higher level of the hierarchy; a search box over the names at every
  level; sorting by any column; Copy, which puts the rows shown on the
  clipboard as tab-separated text. Clicking a row selects its feature. It
  is a movable frame, tabbed with the Metadata and Results tables.
- **Feature table beside every plot**, with each feature's effect size and
  p-values, not only beside the single-feature plots [30, 33].
- **Hover tooltips on plots**, where v2 showed a message box on a click.
- **Zoom** of the plot on screen, independent of the size it is saved at,
  shown as a percentage beside the slider that can be clicked to type a
  zoom. It starts at 100%, and Reset returns to 100% (both were 115% until
  2026-12-02; a remembered 115% becomes 100% once, `ZOOM_VERSION`).
- **Live plot settings.** Changes in "Configure plot" show at once, and each
  plot's settings can be returned to their defaults [32].
- **One order for the groups of Configure plot** (2026-12-02; group names
  and placement made the same on every plot 2026-12-03): every plot lists
  Figure size, Values, Sorting (or Sort rows and Sort columns) and its own
  groups, Figure elements, Markers or Boxes, Feature names, Significance,
  Axes, Colors, Legend position, Font sizes and Styling, in that order,
  showing only those it needs; a setting is in the same group on every
  plot (log axes and custom limits under Axes, marker size and opacity
  under Markers, fitted lines and intervals under Figure elements). A unit
  test checks the order for every plot in every analysis.
  The title of each group is written on the top line of its frame, as on
  v2's group boxes (`plot_config::titled_group`).
- **Menu icons** (Phosphor Icons) [49].
- **Font sizes of plots.** Settings > Preferences sets the size of the
  tick labels, axis labels and legend text of every plot (8, 9 and 9
  points to start with). Text particular to a kind of plot (titles,
  notes, feature names, curve labels, Venn counts) is sized in a "Font
  sizes" frame of that plot's Configure plot window. v2's text was a fixed
  8 points [57]. On the command line: `--tick-font-size`,
  `--axis-label-font-size` and `--legend-font-size`.
- **Font of plots.** Settings > Preferences chooses the font of all plot
  text: Arial (the default), Times New Roman, Courier New or DejaVu Sans
  (v2's font) [58]. The fonts are bundled (Liberation Sans, Serif and Mono,
  free fonts with the same letter widths as Arial, Times New Roman and
  Courier New), so plots look the same on every system;
  SVG files name the original font first. On the command line: `--font`.
- **Chinese, Japanese and Korean characters in names** (2026-12-03,
  Windows testing W-25). Characters that the plot and interface fonts lack,
  such as 日本 in a feature named `Bactériophage_ß_日本`, are drawn with a
  bundled fallback font (Droid Sans Fallback, Apache-2.0), character by
  character. This applies to the tables, tooltips and dialogs, to plots on
  screen, and to PNG, SVG and PDF exports. Plot layout still measures them
  with the bundled font, so it is the same on every system. SVG files name
  the fallback font where text needs it. PDF files embed only the glyphs
  used, as a second font, with a ToUnicode map so the characters can be
  copied and searched.
- **Plots kept once drawn.** A plot is redrawn only when something it is
  drawn from changes: its data, filters, colors or settings, or the
  selected feature for plots of one feature. Returning to a plot, or
  selecting a feature while a plot of the whole data set (ANCOM, PCoA,
  rarefaction) is shown, is immediate.
- **Plots listed by group.** The plot selector beneath the plot lists the
  plots of an analysis under five headings, by the analysis whose results
  they show: "Feature tests: one feature", "Feature tests: all features",
  "Feature tests: other methods" (ANCOM, co-occurrence; first called
  "Other analyses"), "Community tests" (alpha diversity, ordination,
  distance box, Mantel) and "Exploratory plots" (first called "Describing
  the samples"; plots with no test behind them: composition, heatmaps,
  rarefaction, map, ...). Within a heading the plots are in alphabetical
  order (since 2026-12-02; before, the feature tests came first for all
  features, and the plots were in an order of their own with the p-value
  histogram and multiple comparison plots last). Each analysis still opens
  on the same plot.
- **A "Correlation" tab** beside the three kinds of analysis of v2, with
  its own statistics, filters, feature table, results table and plots.
- **Fit zoom** (`crates/stamp-gui/src/app.rs`; Windows testing W-19,
  2026-12-03). A Fit checkbox beside the zoom shrinks or enlarges the plot
  on screen until it fills the plot area with the whole of it showing (up
  to 400%; until 2026-12-05 it only shrank, so it did nothing to a plot
  that already fitted, such as an ordination plot), following the window,
  the panels and the plot as they change size; the saved size and
  exported images are unchanged. It is remembered between
  runs and in sessions; Reset returns to 100% and unticks it. Configure
  plot's Fit to window fits at 100% while it is ticked.
- **Profile table names stay in place** (`crates/stamp-gui/src/app.rs`,
  2026-12-03). The feature names (and higher levels, when shown) stay put
  while the sample columns scroll sideways under them; the two halves
  scroll down together and share sorting and selection.
- **Suggested file names for saved plots** (`crates/stamp-gui/src/app.rs`,
  `platform.rs`; Windows testing W-10, 2026-12-03). The save dialogs (File >
  Save plot as and the buttons of plot windows) offer a name made from the
  profile file and the plot, for example
  `Enterotypes.profile_extended_error_bar_plot.png`, with characters that
  Windows refuses replaced.

## Plots

- **Color scales that follow the data or limits set by hand**
  (2026-12-08). The distance heatmap, the heatmap, the heatmap of groups
  and the co-occurrence heatmap have a **Color scale range**: the full
  range of the values (the default; for the distance heatmap, 0 to the
  largest distance the measure can take, 1 for Bray-Curtis) or **from the
  smallest to the largest value drawn** (`--color-range data`). **Custom
  color limits** set both ends by hand on these plots and on the numeric
  colors of the ordination plot and the map (`--color-limits MIN,MAX`).
  See `docs/design/CHANGES_FROM_PYTHON.md` (136).
- **Two groups are drawn as the Groups list orders them** (reported by the
  user, 2026-12-10: "The Box plot does not respect the ordering of Groups
  in the Data panel when the Order setting is set to "As in Groups
  list""). With two groups compared, the box plot, the bar plot, the alpha
  diversity plot and the distance box plot drew *Group 1* of the test and
  then *Group 2*, whichever the Groups list had first; several groups
  already followed the list. Ordered **As in Groups list**, the one listed
  first is now drawn first (`BoxOptions::groups_list`,
  `BarOptions::groups_list`, filled in `plots::build`;
  `multi_box::group_order`). The other two-group plots that name the
  groups do the same, in their panels, bars, columns and legends (the
  composition plot, both heatmaps, the prevalence, shared-features,
  rarefaction, rank-abundance, ordination, dendrogram and distance heatmap
  plots and the map: `listed_groups` in `plots::build_plain`). The test,
  its table and the sign of the difference still go by Group 1 and Group
  2, as do the extended error bar, scatter and volcano plots. Change 143.
- **Groups put in order in more plots, "As in Groups list"** (2026-12-06).
  The choice that keeps the groups in the order of the Groups list of the
  Profile and groups panel is called **As in Groups list** (it was "As in
  the analysis") in the box, alpha diversity, distance box and group
  heatmap plots. The order of the groups can now be chosen in more plots,
  the Groups list's order staying the default:
  - composition bar plot, **Group order**: also Alphabetical, Composition
    (groups with alike mean profiles side by side, average-linkage
    clustering of the means) and Dominant feature (highest mean proportion
    of the most abundant feature first); it orders the bars of the groups,
    or the groups' runs of sample bars (`--composition-group-order`);
  - bar plot, **Order** under Groups: Alphabetical, Highest median first
    (`--bar-group-order`);
  - shared features plot, **Group order** (UpSet rows, Venn circles):
    Alphabetical, Most features first (`--shared-group-order`);
  - prevalence-abundance plot, **Panel order** of the one-panel-per-group
    view: Alphabetical, Most features first (`--prevalence-group-order`);
  - post-hoc plot, **Order**: As in Groups list, the pairs of groups in
    that order, beside p-values, effect sizes and names
    (`--plot-sort-by given`).
- **The ordination plot shows its height at a fixed scale** (2026-12-06):
  with *Fixed scale* ticked, *Height* is greyed out and shows the height
  the plot has at its width, rather than the setting, which is kept for
  when the scale is free again.

- **Points on top of one another drawn as one** (2026-12-06,
  `crates/stamp-plot/src/merge.rs`). In the volcano, ANCOM, scatter,
  prevalence-abundance, multiple comparison and Mantel test plots, points
  whose centres lie within half a point of the first of a group, drawn in
  the same color, are drawn as one point, as opaque as the stack it
  replaces; the scatter plot's spread lines on top of one another are drawn
  once. The picture is the same; the figure is far smaller, on screen and
  in PNG, SVG and PDF. The tooltip says how many features (or pairs of
  samples) the point stands for ("29,146 features at this point"), gives
  the values of the first and names five others; highlighted features keep
  their own point. On 46,529 OTUs the volcano plot draws 30 to 630 points
  instead of 46,529, and the Mantel plot 8,411 instead of 142,311 for 534
  samples. The multiple comparison plot's points gained tooltips.

- **Fit to window** (2026-12-03): a "Fit to window" button beside each
  length in Configure plot's Figure size group, on every plot, sets that
  length so the plot, at the current zoom, just fits the plot area,
  leaving 2% of the area empty at each side: across for Width, Column
  width and Cell width, down for Height, Row height and Cell height, and
  whichever is tighter for a square Cell size, the map's Width and the
  ordination plot's Width while its scale is fixed (their heights follow
  their widths). Every length box in Figure size has the same width, so the
  buttons line up. The first step scales the
  setting in proportion; where the figure does not follow it in
  proportion (row heights, fixed labels), the setting is refined by the
  secant method over up to six redraws. Lengths are rounded to a
  hundredth of an inch (a thousandth for rows and cells) and kept within
  their ranges. `plot_config::Fit`, `FitAxis`, `Rows::fitted`; the app
  records the room for the plot each frame (`plot_room`) and counts the
  figures shown (`figures_shown`). The ordination plot's "Fixed pixels per
  unit distance (recommended)" tick box is now above the grid of its
  group (`Dialog::group_ticked`), so its long label no longer pushes the
  buttons out of view.
- **The same settings on every plot, and many more of them** (2026-12-02).
  Settings that some plots had and similar plots lacked are now on all of
  them, under one name each:
  - **Grid lines** behind every plot with axes of numbers, except the
    composition bar plot: "Show horizontal grid lines" and "Show vertical
    grid lines" under Styling, both on by default in the window
    (only the direction an axis of numbers allows on plots with names
    along the other); `--plot-grid`. Both panels of the extended error bar
    and post-hoc plots have them.
  - **Metadata field names with spaces for underscores** (2026-12-03) in
    plot labels, legends, notes and tooltips: "Mountain_range" is
    "Mountain range".
  - **Legends above, below, left or right of the plot** (above and below
    2026-12-03, left and right 2026-12-08), wherever a plot has a legend:
    above or below, centred on the plot in as few rows as keep it within
    the figure's width; beside it, a column from the plot's top; the
    figure grows to hold it only where the margin beside the plot has no
    room. **Compact legends for small figures** (2026-12-08; asked for
    publication figures 3.5 or 7 inches wide): one set of measures for
    every legend (`LEGEND_MARK` 10 pt, `LEGEND_MARK_GAP` 3 pt,
    `LEGEND_COLUMN_GAP` 10 pt, `legend_line` = font + 2 pt,
    `LEGEND_OUTSIDE_GAP` 4 pt from the nearest thing drawn, found by
    `drawn_bounds`, in `stamp-plot/src/axes.rs`); the composition bar
    plot's list has columns as wide as their longest name; the map's and
    ordination's legends of colors, shapes and sizes are laid out across
    the figure above or below the plot, sections side by side and a long
    section in several columns under its title
    (`ordination_style::legend_flow`). Every plot offers the same positions, named by
    whether they are outside the plot or in it (*Above plot*, ..., *Upper
    right in plot*, ...); the composition bar plot and the map can put
    their legend in the plot, on a white box
    (`docs/design/CHANGES_FROM_PYTHON.md` 134).
  - **Truncate group/sample names to** (2026-12-03) beside *Truncate
    feature names to*, on every plot that shows both kinds of name
    (bar, box, composition, heatmaps, extended error bar, post-hoc,
    two-sample bar plots, prevalence-abundance, volcano and correlation
    scatter).
  - **Marker size** (area in square points) and **Opacity** on every plot
    with markers: scatter, volcano, correlation and alpha diversity
    scatter, Mantel, ANCOM, prevalence-abundance, box, ordination and map.
  - **Custom axis limits** for the volcano, scatter and correlation scatter
    plots and the value axis of the bar and box plots; **logarithmic axes**
    for the scatter, correlation scatter and profile bar plots.
  - **Label angle** for the bar, profile bar, heatmap, group heatmap,
    box (features, alpha diversity, distances), distance heatmap and sample
    dendrogram plots (`LabelRotation::Angle` in `stamp-plot/src/axes.rs`),
    always in the *Styling* group; **Only active features** for the volcano, scatter and
    co-occurrence plots; **feature names** beside the points of the
    volcano, scatter and ANCOM plots (highlighted features, and the first
    few by significance, difference or W; `--volcano-label-top`).
  - *Box plots* (features, alpha diversity, distances): **brackets with
    p-values between groups** on the box plots of features and of alpha
    diversity (the test of two groups; for several, the post-hoc test of
    the analysis, or for alpha diversity the one that goes with the
    diversity test: Dunn's test after Kruskal-Wallis, Tukey-Kramer after
    ANOVA, Games-Howell after Welch's ANOVA, Wilcoxon signed-rank with
    Holm's correction for matched groups), **notched boxes**, outliers on
    or off; the alpha diversity
    and distance box plots gain the order of the groups, the number of
    samples, horizontal boxes, and (distances) violins, swarms, every
    distance as a point and a choice of the boxes: within groups, between
    groups or both.
  - *Ordination*: an **ellipse** (95% of a normal distribution with the
    group's covariance, as vegan's `ordiellipse`) or **convex hull** around
    each group (`--group-outline`), and sample names beside the markers.
  - *Heatmap*: **z-scores** of each feature, a logarithmic color scale,
    zeros in grey, the most abundant features only, values in the cells,
    a figure fitted to cells of a chosen size, and a **second color bar**
    for any metadata field.
  - *Co-occurrence scatter plot*: the second feature is chosen from a
    searchable list of every feature (2026-12-03); left to *Most strongly
    correlated*, the list shows the feature that is.
  - *Composition*: horizontal bars, raw values, a choice of nine
    palettes (each listed with its number of colors: matplotlib's tab20
    without greys as Standard, Tableau's classic 20 and its version-10
    Tableau 20 as Classic and Classic muted, without their greys,
    ColorBrewer's 12-class Paired, Set3 and Set1 as Paired, Pastel and
    Vivid, Paul Tol's muted as Color-blind safe, and the gradients
    viridis and ColorBrewer's Spectral, one color per feature), and the
    legend on the right, the left, above or below. *Map*:
    the same legend positions.
  - *Rarefaction*: line width, a logarithmic x-axis, a **standard error
    band** (Heck et al. 1975, as vegan's `rarefy(se = TRUE)`) and a line at
    a chosen number of sequences.
  - *Correlation and alpha diversity scatter*: the **confidence band** of
    the fitted line. *Scatter*: fold-change lines. *p-value histogram*: the
    counts expected if no feature differed. *Extended error bar*: a maximum
    number of features. *Profile bar* and *bar*: sorting of the features or
    samples. *ANCOM*: the W threshold line can be hidden.

- **Plots of the samples of a correlation.** The correlation analysis
  gains the ordination plot (the samples colored by the numeric field on
  a color scale, the Mantel test above PCoA and NMDS, and the field as
  the default explanatory variable of db-RDA and CCA), the composition bar
  plot (samples in the order of the field), the heatmap (the group field
  as its color strip; the order of the field when not clustered), and
  rarefaction and rank-abundance curves of each sample. Command line:
  `stamp-cli correlation --plot-type ordination|composition|heatmap|
  rarefaction|rank-abundance`.
- **Map of sample locations** (two groups, multiple groups, correlation;
  plot group "Exploratory plots"). Samples placed by latitude and
  longitude metadata fields (found by name or chosen) on a map of the
  world, a continent, the area around the samples (the default) or a box of
  longitudes and latitudes, in the Equal Earth (default), Robinson,
  equirectangular or Mercator projection; countries, coasts and large
  lakes from Natural Earth (public domain; 1:110m for wide maps, 1:50m
  for regions, compiled in: about 170 KB), with optional sea color,
  country outlines and labelled lines of longitude and latitude. Samples at
  one site (within a grid cell sized to the map, or set in degrees) share a
  marker per color, sized by the number of samples, a numeric field or a
  feature's abundance (or fixed; linear or log, with a size legend) and
  colored and shaped as in the ordination plots (a site takes the mean or
  maximum of a number); or one marker per sample, optionally spread around
  the site. Tooltips list the samples, groups and values; samples without
  coordinates or outside the area are counted above the map. Follows the
  sample filter. Command line `--plot-type map` with `--map-lat-field`,
  `--map-lon-field`, `--map-extent`, `--map-projection`,
  `--map-resolution`, `--map-size-by`, `--map-aggregate`/
  `--no-map-aggregate`, `--map-site-precision`, `--map-jitter`,
  `--map-graticule`/`--no-map-graticule`, `--no-map-ocean`,
  `--no-map-borders`, and the ordination plots' `--color-by`, `--shape-by`,
  `--color-scale`, `--color-map` (also offered by the correlation command
  for the map). The data are converted by
  `scripts/naturalearth/convert.py`. The legend of the colors and shapes
  and the legend of the sizes each have a position (*Legend position*:
  *Colors and shapes* and *Sizes*; 2026-12-09), so they can go on
  different sides of the map, one in it and one beside it, or one without
  the other; in the same place they are one legend. The groups or a
  field's values are listed without a heading, and the sizes by number of
  samples are headed *Samples* (`map_plot::Options::size_legend_position`,
  `legend_blocks`).
- **Ordination plots colored and shaped by any field** (PCoA, NMDS, in
  every analysis that has them). Color by the groups (as before), another
  categorical metadata field, a numeric field on a continuous color scale
  (viridis by default, plasma, magma, cividis or any heatmap color map;
  linear or log10 with zeros at a floor of half the smallest positive
  value; a color bar beside the plot), or the relative abundance of a
  feature (the selected one, following the selection, or one named). A
  second categorical field gives the marker shapes (twelve shapes; beyond
  them the rarest values share an "Other" shape, with a note); without
  one, samples colored by anything else keep a shape per group. Samples
  without a value are small grey hollow markers, counted in the legend.
  The legend goes beside the plot with a section for colors and one for
  shapes, each with sample counts; tooltips give the sample, its group and
  both values; high values are drawn on top by default (or low, or in
  sample order); opacity is adjustable. The PCoA community tests still
  compare the analysis groups, and the plot says so. Command line:
  `--color-by group|field:NAME|category:NAME|feature:NAME`, `--shape-by`,
  `--color-scale`, `--color-map`, `--draw-order`, `--marker-size`,
  `--opacity`. Viridis, plasma, magma and cividis are also offered for the
  heatmaps.
- **Twenty group colors.** The palette continues after v2's ten with ten
  stronger colors (Tableau 10 without its grey, and a yellow), so up to
  twenty groups are distinct; beyond twenty the colors repeat (with a
  warning on the command line) [60].
- **Group palettes** (`crates/stamp-plot/src/axes.rs`, `GroupPalette`;
  Palette in the Groups section). The colors of the groups come from
  Standard (the twenty above) or one of the composition bar plot's lists of
  colors for features (Classic, Classic muted, Paired, Pastel, Vivid,
  Color-blind safe); choosing a group's color by hand shows the palette as
  Custom, and choosing a palette again sets the chosen colors aside. Kept
  in sessions and by Undo.

- **Box plot of several features, on a logarithmic axis.** The box plot
  (two groups, multiple groups) can show several features at once: side by
  side with a box per group (colored, with a legend) at each feature, or
  one panel per feature with the same or independent value axes. The
  features are the selected one, the N most significant that pass the
  filters, or a list (typed in Configure plot, or Ctrl+click in the feature
  table). Options: a log10 value axis (labelled 0.001, 0.01, 0.1, 1, 10;
  zeros on a line labelled 0 below a break in the axis; quartiles and
  whiskers are those of the values themselves), every sample drawn as a
  jittered semi-transparent point, the number of samples after each group's
  name, horizontal boxes, and the order of the groups (as given,
  alphabetical, highest median first, or by a coarser metadata field such
  as host order, with dashed lines between its categories). The bar plot of
  one feature in every sample has the log10 axis too. Command line:
  repeatable `--plot-feature`, `--box-top`, `--box-layout`,
  `--box-independent-axes`, `--box-log`, `--box-points`, `--box-counts`,
  `--box-horizontal`, `--box-group-order`, `--box-order-field`, `--bar-log`.
- **Paired samples joined in the box plot.** After a paired test (paired
  t-test or Wilcoxon signed-rank, two groups) the box plot can draw a line
  between the two boxes for every pair of samples, with a point at each
  end, colored by the group in which the value is higher (grey for a tie);
  the tooltip between the boxes counts the pairs each way. It shows what
  the paired test tests, which two boxes cannot. Several features get a
  panel each. *Configure plot > Samples > Join paired samples*;
  command line: `--box-pairs`.
- **Prevalence-abundance plot** (occupancy-abundance), for two groups and
  multiple groups: every feature placed by its mean relative abundance (log
  axis; over all samples of the group or only those where it is present)
  and the percentage of samples in which it is present (above zero, or at
  least a chosen proportion). One panel per group on shared axes; all
  groups in one panel colored by group (or one chosen group); or a
  specificity view with each feature once, at the group where it is most
  prevalent, colored by that group when its prevalence there exceeds that
  in every other group by a chosen number of percentage points and grey
  when shared. Highlighted features (the selected feature, a typed list or
  the highlight control; `--highlight` on the command line) are drawn in
  red and named; tooltips give the numbers. Command line: `--plot-type
  prevalence-abundance` with the `--prevalence-*` options, and
  `--prevalence-table` for the prevalence and mean abundance of every
  feature in every group. Markers are 20 square points at opacity 0.7 by default,
  and shared features a darker grey (150), so that points are visible
  (Windows testing W-21, 2026-12-03; were 12, 0.45 and grey 179). The
  points of samples on the box, alpha diversity and distance plots are 14
  square points by default (were 6).
- **Heatmap of groups**, for two groups and multiple groups: the heatmap
  with **Columns: Groups (a summary of each)**, features against
  groups rather than samples, each cell the feature's mean, median or
  largest proportion in the group, or its prevalence (the percentage of the
  group's samples in which it is present, optionally above a minimum
  proportion). Linear or log10 colors with zeros in grey, values written in
  the cells, the most abundant features (50 by default), clustering of rows
  and columns, or groups ordered and labelled by a coarser metadata field
  (host species by host order, say). It has no limit on the number of
  samples, unlike the heatmap of samples. It is one plot with the heatmap
  of samples: *Columns* at the top of the Values settings switches between
  them, each keeping its own settings, and a session saved when they were
  separate plots opens on the heatmap of groups. Command line: `--plot-type
  heatmap --heatmap-columns groups` (`--plot-type group-heatmap` still
  works) with the `--heatmap-*` options, and `--heatmap-table` for the
  values.
- **Co-occurrence heatmap**, for two groups, multiple groups and
  correlation: Spearman or Pearson correlations between every pair of the
  most abundant (or prevalent) features, plus any named, of proportions or
  centred log ratios, clustered, with Benjamini-Hochberg-significant cells
  marked; or the strongest correlations of the selected feature with every
  other, as bars. Within all samples of the analysis or one group. Command
  line: `stamp-cli co-occurrence`, which writes the pairs (coefficient,
  p-value, q-value) as a table.
- **Feature against feature scatter plot**: a third view of the
  co-occurrence heatmap ("Selected feature against one other"), a point
  for each sample with the selected feature's proportion against another's
  (named, or the most strongly correlated), colored by group, with the
  fitted line, the correlation and its p-value. Its size, markers, fitted
  line and axes are set in Configure plot when it is shown, apart from
  those of the correlation scatter plot (2026-12-03). Command line:
  `stamp-cli co-occurrence --with A --against B`.
- **p-value histogram for the group analyses**: v2's plot for two samples
  is offered for two groups and multiple groups too (and for correlation),
  as the check that some features truly differ. Command line:
  `--plot-type p-value-histogram`.
- **Alpha diversity scatter plot** (Correlation tab): the chosen diversity
  measure of each sample against the numeric field, colored by group, with
  the fitted line and the Spearman or Pearson correlation and its p-value.
  Command line: `stamp-cli correlation --plot-type alpha-diversity`.
- **Volcano plot**, in all three analysis types: the effect size of every
  feature against -log10 of its p-value. Features past the chosen
  significance level (and, optionally, a minimum effect size) are colored
  by the sample or group they are more abundant in; the rest are grey.
  Dashed lines mark the thresholds. Corrected or uncorrected p-values can
  be plotted, features can be highlighted, and clicking a point selects
  the feature. On the command line: `--plot-type volcano`. The y axis
  reaches only as high as the features (since 2026-12-02; it used to reach
  at least 1 and the significance line, squeezing large p-values against
  its bottom), and can be linear in the p-value instead of -log10, the
  smallest at the top ("Y-axis scale", `--volcano-y-scale linear`).
- **Correlation scatter plot** (Correlation tab): the proportion of the
  selected feature against the numeric field, one point per sample
  colored by the group field, with the least-squares line and the
  correlation, its p-value and the number of samples written above. The
  line and the text can be switched off. On the command line:
  `stamp-cli correlation --plot FILE` (`--plot-feature`, `--group-field`).
  The **volcano plot** and **p-value histogram** are also available for
  correlations; the volcano plot then shows the correlation of every
  feature against its p-value, colored by its direction.
- **ANCOM plot**, for two groups and multiple groups: W of every feature
  against how much it differs on the centred log-ratio scale (the
  difference in means for two groups, eta-squared for more), with the
  features called different in red and the cut-off as a dashed line. The
  test and significance level are those at the top of Configure plot and
  of the ANCOM table. On the command line:
  `stamp-cli ancom --plot FILE`, or `--plot-type ancom` with
  `two-groups` and `multi-groups`.
- **NMDS**, for two groups and multiple groups, as a method of the
  ordination plot, with the stress written above it. On the command line:
  `--plot-type ordination --ordination nmds`; `--nmds-starts N` sets the
  number of random starts (default 20), as does *Number of starts* in the
  Method group of Configure plot (active for NMDS; 0 to 1,000;
  `PlotSettings::ordination_nmds_starts`, 2026-12-05).
- **Two-sample bar plot: which features to show.** *Only active
  features* (ticked by default, as in v2, which always showed only the
  features that pass the filters) can be unticked to show every feature,
  and *Maximum features* draws at most that many (the first in
  the plot's order when sorted, otherwise the most significant), like the
  extended error bar and profile bar plots.
- **Shared features plot**, in all three analysis types: which features
  each group (or sample) has, and which combinations of groups share
  them, as an UpSet plot (the largest combinations, with a matrix of dots
  beneath) or as a Venn diagram for two or three groups. A feature counts
  as present in a group if it is found in at least a chosen percentage of
  the group's samples (50% to start with). Hovering a bar or a count
  lists its features. On the command line: `--plot-type shared-features`,
  with `--shared-style upset|venn` and `--min-prevalence`. The Venn
  diagram's circles are filled with their group's color, half
  see-through, and sized to fit the figure with the group names above and
  below them.
  **A Styling group for its numbers** (asked by the user, 2026-12-10):
  *Show number of shared features* (the number of each combination of
  groups, above its column of the UpSet plot or in its area of the Venn
  diagram; `shared_features::Options::show_shared_counts`,
  `--no-shared-counts`) and *Show number of group features* (the number
  in parentheses after each group's name; `show_group_counts`,
  `--no-shared-group-counts`). Both are ticked to begin with, as the plot
  was; without the numbers above them the bars take their room, and the
  tooltips still give the numbers and the features.
  **Grid lines** (asked by the user, 2026-12-10): *Show grid lines* in
  the same Styling group draws pale horizontal lines across the bars of
  the UpSet plot at the ticks of its axis of features, behind the bars
  (`PlotSettings::has_grid` now gives the plot horizontal lines;
  `plain_grid_label` names the switch without a direction). Ticked to
  begin with, as in every plot with grid lines, and greyed for a Venn
  diagram, which has no axis. The command line already drew them with
  `--plot-grid`.
  **The axis of the bars names the profile level** (asked by the user,
  2026-12-10): *Genus*, say, in place of *Features*
  (`shared_features::Data::with_level`, from the session's profile level
  in the window and the profile's last heading on the command line).
- **The distance heatmap names its rows and columns where asked** (asked
  by the user, 2026-12-11). Under *Styling*: **Row label position** (a
  tick box, and Left, Right or None), **Column label position** (a tick
  box, and Top, Bottom or None) and **Column label angle** (the former
  *Label angle*, which only ever turned the columns' names). A fourth
  setting made with them, **Column labels**, which named the columns by a
  metadata field, was taken out again the same day at the user's request
  ("Remove the 'Column labels' setting from the Distance heatmap"). On the side of a tree the names are between the tree and the
  cells. Choosing None unticks the box and greys the list; ticking the box
  puts the names back on their default side. Options `row_labels`,
  `column_labels` (`distance_heatmap::RowLabels`, `ColumnLabels`). Not on
  the command line, which draws the default. Tests:
  `the_names_of_rows_and_columns_go_on_the_side_chosen`
  (distance_heatmap.rs),
  `the_distance_heatmap_names_its_rows_and_columns_where_asked` (ui).
- **The Figure size boxes show the size the figure has** (asked by the
  user, 2026-12-10: "Fixed-shape plots should update the dimension (Width
  or Height) that is being dynamically updated so it always reflects the
  actual size of the full plot"). A plot with a shape of its own cannot be
  given both a width and a height. The distance heatmap and the
  co-occurrence heatmap (when not fitted to its cells) are squares of
  cells: set *Width* and the plot is drawn that wide and *Height* shows
  the height the figure then has; set *Height* and it is the other way
  about; the one set last decides (`sized_by` in their options,
  `stamp_plot::axes::SizedBy`). "Fit to window" beside either fits the
  whole square and makes that length the one that decides. Until one is
  set, and on the command line, both are limits as before and the figure
  is cut to the square (`SizedBy::Smaller`); the box of the length it
  does not reach then shows the figure's size, not the setting. The map
  shows its height, greyed out, beneath its *Width*, as the ordination
  with a fixed scale already did. Every other plot is now exactly the
  size set: one that cannot take up the room is drawn in the middle of
  it, not cut smaller. Tests:
  `a_plot_sized_by_one_length_is_as_large_the_other_way_as_it_comes`,
  `a_fitted_plot_is_the_size_set_even_where_it_cannot_fill_it` (axes.rs),
  `the_matrix_is_sized_by_its_width_or_its_height`
  (co_occurrence_plot.rs),
  `the_size_boxes_of_a_square_plot_show_the_size_of_its_figure` and
  `fit_to_window_fits_the_map_both_ways` (ui).
- **A figure is never larger than the width and height set** (asked by
  the user, 2026-12-10: "The Width and Height set in Figure size always
  needs to be properly respected ... If a plot can't fit within the
  specified width or height an error message should indicate the minimum
  required size. This constraint includes all figure labels and the
  legend"). Everything a plot draws counts towards the *Width* and
  *Height* under *Figure size*: axis titles, names, notes and a legend
  outside the plot. Changing a setting that needs more room (a legend
  moved beside the plot, names turned, a larger font) makes the plot
  itself smaller and leaves the figure the size set; before, a legend
  outside the plot made the figure that much larger. A plot that cannot
  be drawn in the size set is replaced by "The plot does not fit in the
  figure size set. It needs a width of at least 5.35 in." (the width, the
  height or both, to the next twentieth of an inch); the command line
  writes that figure and prints the message as a warning. The size named
  is the least that works: set to it the plot is drawn, a tenth of an
  inch less and it is not. How: `axes::fitted` now fits each plot to the
  size its settings set (it used to keep whatever size the plot's first
  layout came to), giving the plot less room as well as more; each
  plot's own check that its figure is large enough goes through
  `axes::room`, which tells `fitted` how much is short, and `fitted`
  searches for the least size (`least_size`), fitting the plot at each
  size the way a plot set to it would be. A plot whose layout jumps
  across the set size (a note that wraps) is drawn a few points smaller,
  in the middle of a figure of the size set, rather than turned away.
  Sizes that follow what is drawn (row height, column width, cell size)
  are not limited. Also: the pairs view of the co-occurrence
  plot no longer widens a *Width* under 3.5 inches to 3.5; an ordination
  with a fixed scale in a figure too narrow says what width it needs
  (it said "Degenerate plot" or "The plot would be too tall"). Tests:
  `a_fitted_plot_is_held_to_its_set_size`,
  `a_plot_that_does_not_fit_names_the_size_it_needs`,
  `a_plot_whose_layout_jumps_is_left_smaller_than_its_set_size`
  (axes.rs); `every_setting_keeps_a_plot_of_two_samples_within_its_set_size`
  and its three fellows (every setting of every plot changed in turn, at
  the default size and in a two-inch figure, on the coal data) and
  `a_legend_beside_a_plot_stays_within_the_width_set` (ui).
- **The same white space around every plot** (asked by the user,
  2026-12-10: box plots had a lot around them, extended error bar plots
  little). Every figure, on screen, saved and from the command line, has a
  tenth of an inch (7.2 points; ten pixels at 100 dots per inch) between
  what it draws and each edge. Before, the plots left from 2 to 36 points,
  different at each side. How: `stamp_plot::axes::fitted` wraps each
  plot's drawing function; it builds the plot, measures the white space,
  builds it again with that much more room and cuts the figure back, so a
  set width or height is still the figure's and the plot takes the room.
  Plots of fixed shape (distance heatmap, map, ordination with a fixed
  scale) are cut to what they draw, so their figure can be smaller than
  set; sizes that follow rows or columns have the margin added; custom
  plots are cut the same way (`cut_to_margin`); a message in place of a
  plot is left alone. "Fit to window" now puts a length back if the
  figure does not follow it. Tests: `a_fitted_plot_*` and
  `the_plots_of_this_crate_are_fitted` (axes.rs),
  `every_plot_leaves_the_same_margin` (ui, every plot on three datasets).
  The plot figures of the documentation were made before this and show
  the old margins.
- **"Show figure border" in the Preferences** (asked by the user,
  2026-12-10), unticked to begin with: a border one point wide along the
  edges of every figure, in the color of axes of the Preferences, drawn
  over the rest (`Figure::border`, set last in `plots::build`;
  `PlotSettings::figure_border`). On screen only (asked by the user,
  2026-12-11: "The border ... should NOT be saved as part of saved
  images"): it is a field of the figure, `Figure::border`, that the
  screen's painter draws (`Figure::border_shape`) and the SVG, PNG and
  PDF writers leave out, so a plot saved or copied to the clipboard is
  the same to the byte with it and without. Figures that only hold a
  message have it too. Remembered between runs, kept
  when the plot defaults change, and cleared by the Preferences' "Restore
  defaults". Not on the command line.
- **Every Font sizes setting is a tick box that shows or hides its text**
  (asked by the user, 2026-12-10, in three messages: split "Titles and
  p-values" into a title and a p-value setting with a box each; give
  every font size a box; and leave no other setting that only shows or
  hides the same text). By plot, with the option of `stamp-plot` each box
  sets:
  - bar, box and distance box plots: **Title(s)** (`show_title`, new) and
    **p-value(s)** (`show_p_value`, with a size of its own,
    `p_value_font_size`); the "Show p-value" rows are gone. The alpha
    diversity plot keeps its one "Notes above the plot".
  - extended error bar and post-hoc plots: **Feature names** / **Group
    labels** (`show_labels`, new), **p-values** (`show_p_values`, with
    `p_value_font_size`; "Show p-values" under Figure elements is gone)
    and **Titles** (`show_titles`, new).
  - prevalence plot: **Panel titles** (`show_titles`, new) and **Feature
    names** (`label_highlighted`; "Name highlighted features" is gone).
  - scatter plot: **R² value** (`show_r2`; "Show R² value" is gone) and
    **Feature names** (`show_labels`, new). Volcano plot: **Feature
    names** (`show_labels`). ANCOM plot: **Summary** (`show_notes`, new)
    and **Feature names** (`show_labels`).
  - rarefaction curves: **Names at the curve ends** (`label_samples`;
    "Name the curves" is gone).
  - shared-features plot: **Group names** (`show_group_names`, new),
    **Counts above the bars** and **Counts in the Venn diagram**
    (`show_shared_counts`, the first with a size of its own,
    `bar_count_font_size`; "Show number of shared features" is gone).
  - dendrogram: **Sample names** (`show_labels`; "Show sample names" is
    gone). Distance heatmap: **Names** and **Values in the cells**
    (`show_labels`, `show_values`; "Show names" and "Show values in the
    cells" are gone).
  - heatmap, heatmap of groups and co-occurrence plot: the names beside
    the rows and beneath the columns (`show_labels`, new).
  Text that had room of its own gives it to the plot. Tests:
  `every_font_size_setting_is_a_tick_box` (every dialog) and
  `text_is_removed_from_a_plot_by_the_tick_box_of_its_font_size` (ui).
  Someone who had changed "Titles and p-values" keeps that size for the
  titles; the p-values start again at the default size.
- **The title and the correlation of the scatter plots can be hidden**
  (asked by the user, 2026-12-10). Under *Font sizes*, *Title* and
  *Correlation and p-value* (*Mantel test* on the Mantel plot) are tick
  boxes beside their sizes; cleared, the line is not written and the plot
  takes its room (`correlation_plot::Options::show_title`, beside the
  existing `show_statistics`, whose own row "Show correlation and p-value"
  under *Figure elements* this replaces). The correlation scatter plot, the
  alpha diversity scatter plot, the Mantel plot and the co-occurrence
  plot's scatter plot of two features.
- **The number of samples after a group's name, in every plot that names
  groups** (asked by the user, 2026-12-10). *Show samples in group*, a
  tick box under Styling, writes each group's number of samples in
  parentheses after its name, *Greenland (7)*, wherever the plot names the
  group: the legends of the extended error bar, volcano, correlation
  scatter, alpha scatter, ordination, dendrogram, distance heatmap,
  rarefaction, rank-abundance, heatmap and bar plots, the pairs of the
  post-hoc plot, the axis titles of the scatter plot of two groups, the
  names beneath boxes (box, alpha diversity and distance box plots, the
  last giving samples, not distances) and bars (bar and composition
  plots), the columns of the heatmap of groups and the panel titles and
  legend of the prevalence-abundance plot. One option per plot
  (`show_group_sizes` in each plot's options; `axes::group_label` writes
  the name, shortened first, then the size). It replaces the *Show number
  of samples* boxes of the box, composition and group-heatmap dialogs and
  their "(n=7)" form; settings saved with those are still read. Off to
  begin with, except where the numbers were already written: the map, the
  heatmap of groups and the prevalence-abundance plot. In an ordination
  or a map colored or shaped by another field it gives the samples with
  each value (which the ordination always wrote before; "No value (n)"
  still counts). Plots of two samples have no row. Command line:
  `--group-sizes` for every plot, `--no-group-sizes` for the three that
  write them unasked (`PlotArgs::group_sizes`); `--box-counts` stays.
  A legend entry written with its size still stands for its group
  (`axes::group_of_label`): its tooltip and the click that selects the
  group's samples. The distance heatmap of every pair of groups also
  writes the sizes beside its rows and beneath its columns (fixed
  2026-12-10: only its legend did, and the box was greyed with the group
  colors hidden); a test draws every plot of groups with the setting on
  and finds no group named without its size.
- **A Styling group for the map of sample locations** (asked by the user,
  2026-12-10): *Show samples in group* (ticked, as the map always gave the
  numbers) and *Truncate group names to* (50 characters;
  `map_plot::Options::truncate_names`), for the names in the legend of
  colors and shapes.
- **Rank-abundance curves**, in all three analysis types: each sample's
  (or each group's mean) features from the most abundant to the least,
  against their proportion on a logarithmic scale. On the command line:
  `--plot-type rank-abundance`, with `--rank-curves samples|groups`.
  **Each group (median)** (asked by the user, 2026-12-10): a third choice
  of *Curves for*, beside *Each sample* and *Each group (mean)*: the
  median proportion of each feature over every sample of the group, a
  sample without the feature counting as zero, as it does in the mean
  (`rank_abundance::Curves::GroupMedians`,
  `composition::Data::by_group_median`; `--rank-curves group-medians`). A
  feature that fewer than half of a group's samples have has a median of
  zero and is not on the group's curve, so the curve shows the features
  typical of the group; the tooltip of a median curve says so ("Features
  in at least half of its samples").
  **Selected samples on top** (asked by the user, 2026-12-10): clicking a
  group in the legend selects its samples, as in every plot, and the
  curves of the samples selected (also by a click on the end of a curve or
  in the Metadata table) are drawn last, above the others; a group's mean
  curve when any of its samples is selected
  (`rank_abundance::Options::on_top`, filled from
  `PlotSettings::raised_samples`; not saved). Clicking the group again
  puts the curves back.
  **A scale for each axis** (asked by the user, 2026-12-10): *X-axis
  scale* and *Y-axis scale* under Axes, each a list of Linear, Log2 and
  Log10 (`rank_abundance::AxisScale`; `Options::x_scale`, linear to begin
  with, and `y_scale`, log10; `--rank-x-scale` and `--rank-y-scale`
  `linear|log2|log10`). They replace the *Log10 y-axis* tick box, and
  settings saved with it are read as the scale it stood for
  (`log_scale`). A logarithmic axis has ticks at the powers of its base,
  labelled with the values (every second or third power over a long
  range; powers of two below one to three significant digits), and its
  title names the base, "Rank (log2 scale)", "Proportions (%) (log10
  scale)" (the title of the default plot was "(log scale)"). A log10 axis
  of ranks ends at the first of 1, 2 and 5 times a power of ten beyond the
  last rank, with ticks at those steps, rather than at the next power of
  ten, which could leave half the plot empty.
- **Mantel test plot** (correlation tab): the community distance of every
  pair of samples against their difference in the numeric field, with
  the Mantel test above it. On the command line: `stamp-cli correlation
  --plot-type mantel`, which also prints the test.
- **Alpha diversity plot**, for two groups and multiple groups: the chosen
  diversity measure of the samples of each group, with the p-value of the
  community analysis's diversity test. The value axis names the measure and the profile level
  ("Simpson index (Genus)"). On the command line:
  `--plot-type alpha-diversity`, with
  `--alpha-metric observed|shannon|simpson|chao1` and `--rarefy`.
- **Box, violin or swarm** ("Plot style" in Configure plot, `--box-style`),
  for the alpha diversity plot and the box plot of features: the samples of
  each group as a box; as a violin (a kernel density outline that ends at
  the lowest and highest sample, with a narrow box and median inside); or
  as a swarm (every sample a point, moved aside so that points do not
  overlap, with a line at the median). `stamp_plot::feature_plots::BoxStyle`,
  drawn in `multi_box.rs` (`violin_profile`, `swarm_offsets`).
- **R² with PERMANOVA.** The PERMANOVA line above the PCoA plot (and in the
  command line's report) gives R², the share of the variation among the
  samples that lies between the groups, beside the pseudo-F and p-value
  (`community_plots::permanova_r2`).
- **PCoA plot**, for two groups and multiple groups, and the first plot
  shown for multiple groups: the samples laid out by principal coordinates
  analysis of a chosen distance (Bray-Curtis, Jaccard, Aitchison, or
  Euclidean, which reproduces a PCA of the proportions), with the outcome
  of PERMANOVA, ANOSIM and PERMDISP above it. It replaces v2's PCA plot
  [64]. On the command line: `--plot-type pcoa`, with
  `--distance bray-curtis|jaccard|aitchison|euclidean`.
- **Distance box plot**, for two groups and multiple groups: the distances
  between samples of the same group, group by group, beside the distances
  between samples of different groups. On the command line:
  `--plot-type distance-box`.
- **Sample dendrogram** (`crates/stamp-plot/src/dendrogram_plot.rs`), for
  two groups, multiple groups and correlation: the samples clustered by the
  community distance (average, nearest, furthest, centroid or Ward linkage,
  as SciPy's `linkage` of the distance matrix, against which it is checked),
  drawn as a tree down the right side or along the bottom, with a strip of
  group colors beside the leaves and the branches of a single group in its
  color. It shares its distances with the distance box plot; with too many
  samples to name it keeps the strip and says so. On the command line:
  `--plot-type dendrogram`, `--dendrogram-linkage`, `--dendrogram-vertical`.
  In Configure plot (2026-12-08): one *Show grid lines* switch for lines
  across the axis of distances whichever way the tree lies
  (`PlotSettings::one_grid_switch`), and *Notes above the plot* to size or
  hide the note of the linkage, as on the ordination plot.
- **Distance heatmap** (`crates/stamp-plot/src/distance_heatmap.rs`), for
  two groups, multiple groups and correlation: the community distance
  between every pair of samples as a square of colors, clustered with any
  of the dendrogram's linkages (trees above and to the left) or ordered by
  group, with group strips, names when they fit and the distance in each
  cell when it fits. *Cells: Every pair of groups (mean)* draws the mean
  distance between the samples of each pair of groups, and within each
  group on the diagonal. It shares its distances with the distance box plot
  and the dendrogram. Up to 1000 samples; cell colors are rounded to 100
  levels and runs of one color drawn as one rectangle, and the window
  paints long runs of cells as one mesh, so a heatmap of 540 samples
  (about 200,000 cells) stays responsive. On the command line: `--plot-type
  distance-heatmap`, `--distance-heatmap-groups`,
  `--distance-heatmap-by-group`. The color bar goes above, below, left or
  right of the plot (upright beside it, its label running up along it),
  and *Notes above the plot* sizes or hides the note, as on the ordination
  plot (2026-12-08; `ScalePosition`, `upright_bar`). *Legend position*
  places the legend of the groups with the choices of every other legend:
  outside the plot next to what is drawn there, or in it, where the best
  place is the empty corner between the trees (below the plot when the
  legend does not fit there) and the others are on a white box
  (2026-12-08; `Options::legend`, in place of `show_legend`). *Show group
  colors* hides the strips of group colors at the leaves of the trees,
  and the legend with them (2026-12-08; `show_group_colors`).
- **Composition bar plot**, in all three analysis types: a stacked bar for
  each sample, or the mean of each group, showing the most abundant
  features in their own colors, the rest as "Other" and the unclassified
  sequences as "Unclassified" at the top; Other and Unclassified can each be
  left off, and the axis then reaches only as high as the bars (the color
  of Unclassified is a preference). A strip beneath
  each bar shows its group. The number of features shown is an option; the
  samples can be sorted within their groups by composition (clustered, the
  default), by name, by their dominant feature, by a metadata field or as
  in the file; the groups are
  set apart by a space (an option, in points) and named once each beneath
  their bars at 30 degrees, or every bar is named, at an angle that can
  be chosen. A bar for each group can carry the group's number of samples
  after its name (*Show samples in group*). Horizontal bars list the
  features from the most abundant down, as their stacks run from the
  left. On
  the command line: `--plot-type composition`.

- **Rarefaction curves.** A new plot in all three analysis types: for each
  sample, the number of features expected against the number of its
  sequences read, so that samples of different depth can be compared and it
  can be seen whether sampling has levelled off.
  - One curve per sample, colored by group (by sample for two samples),
    with the sample names at the ends of the curves.
  - The expectation is exact (the hypergeometric formula of Hurlbert 1971),
    not an average of random subsamples, so the curves are smooth and the
    same every time.
  - Features are the categories at the profile level, with unclassified
    ones treated as the "Unclassified" setting says (used only for
    calculating proportions, they count as one category, as when pooled).
  - For groups, "Curves for" offers two further kinds, one curve per group:
    - pooled sequences: the counts of a group's samples added up and
      rarefied as one sample, to see whether the group as a whole has been
      sequenced deeply enough;
    - by number of samples: the features expected in one, two, three ...
      of the group's samples, averaged exactly over every choice of them
      (a species accumulation curve), to see whether more samples would
      find more features. Its estimate of the total is Chao2.
  - Options: the number of points computed; ending every curve at the depth
    of the smallest sample (for curves by number of samples, rarefying
    every sample to that depth first, so that deep samples do not count
    for more); the Chao estimate as a dashed line (Chao1 against
    sequences, Chao2 against samples; both in the bias-corrected form,
    which is defined when no feature is seen exactly twice); labels at the curve ends; and the
    legend position.
  - A profile must hold counts of sequences for the curves against
    sequences. One with fractional values (proportions, normalised counts)
    is refused with a message, which names the curves by number of
    samples: those only ask which features each sample has, and are drawn
    for any profile (2026-12-09; `rarefaction::Data::counted`,
    `Data::refusal`). Such a profile gives its samples no number of
    sequences to be rarefied to, so "Truncate to the smallest sample" is
    greyed in Configure plot and has no effect on its curves
    (`Session::holds_counts`, `plot_config::Context::fractional`).
  - The axis of features names the profile level: "Expected features
    (Genus)" (2026-12-09).
  - On the command line: `--plot-type rarefaction`, with
    `--rarefaction-curves samples|pooled|accumulated`.
  - The idea follows the rarefaction plot of the GenomicaMicrob fork of
    STAMP; the implementation is independent of it.

- **Presence and absence filters in the shared features plot.** A feature
  is present in a group if found in at least a share of its samples (the
  presence filter, on, 50%) and, with the absence filter (off, 50%),
  absent only below another share; features in between are left out, so
  the plot can pick out features common to some groups and rare in the
  others. Command line: `--no-presence-filter`, `--absent-below`.
- **Constrained ordination: db-RDA and CCA.** The PCoA and NMDS plots are
  now one *Ordination plot* whose Method also offers distance-based
  redundancy analysis (db-RDA, on the plot's distance) and canonical
  correspondence analysis (CCA, on the abundances). They relate the samples
  to several metadata fields at once (numbers and categories, ticked under
  *Explanatory variables*): the samples are placed along the directions the
  fields explain, numeric fields drawn as arrows and categories as the
  centroids of their samples, with R² (adjusted for db-RDA) and permutation
  tests of the model and of each field given the others, which match
  vegan's `capscale`/`cca` and `anova(..., by = "margin")`. Command line:
  `--plot-type ordination --ordination db-rda|cca --constrain FIELDS`.
  Samples with nothing in any feature are left out of a CCA, with a note
  (vegan refuses it), as samples without a value for every field are; an
  ordination plot leaves out samples without a position.
- **Group names beneath the bar plot and the heatmap.** "Labels for:" in
  Configure plot names each sample (as in v2), each group (once beneath its
  bars, or beneath each run of its columns in the heatmap), or nothing, as
  the composition bar plot does. The bar plot's bars can also be widened up
  to filling their column ("Bar width", 45% by default, which v2 fixed).
  Command line: `--bar-labels`, `--bar-width`, `--heatmap-labels`. Slanted
  group names (bar and composition plots) are written at 30 degrees, or as
  steeply as needed, up to upright, to keep each clear of its neighbour when
  no angle is chosen (2026-12-03, Windows testing W-17;
  `composition::group_label_angle`).
- **"Best" legend position for the ordination plots and the heatmap**, and legends
  on the left and right sides as well as in the corners [36, 43].
- **Any confidence level** for the post-hoc plot [47].
