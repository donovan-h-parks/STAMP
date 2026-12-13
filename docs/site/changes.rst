Changes from STAMP 2
====================

STAMP 3 is a rewrite of STAMP 2 (Python 2 and PyQt4) in Rust. It keeps
most of STAMP 2's analyses, plots, file formats and result-table column
headings—with *rel. freq. (%)* renamed to *proportion (%)*, multiple-group
effect sizes headed with the name of their measure, a Brown-Forsythe
equal-spread column added to multiple-group tables, and adjusted-test
headings when *Adjust for* is used—and gives the same results for almost
every test. It runs as a desktop program on Linux, Windows and macOS, and
as a command line program.

New in STAMP 3
--------------

Analyses
   Mann-Whitney U, paired t and Wilcoxon signed-rank tests for two groups;
   Kruskal-Wallis H test for any group size; Friedman test for matched
   groups (with Wilcoxon signed-rank Holm post-hoc); Welch's ANOVA, with
   the Brown-Forsythe test of equal spread reported for every feature;
   Dunn's post-hoc test; presence/absence tests (Fisher's exact, McNemar's
   and chi-square); Holm-Bonferroni correction; correlation with a numeric
   metadata field (Pearson or Spearman); feature co-occurrence; the centred
   log-ratio transform; ANCOM, with a table and plot of its own; tests
   adjusted for other variables (*Adjust for*: a linear model, Firth's
   logistic regression, stratified rank tests and ordinal regression; see
   :ref:`adjusting`); a Design section that says once, for every test,
   which samples are paired and what is adjusted for (see :ref:`design`).

Communities
   Rarefaction and rank-abundance curves; alpha diversity (observed
   features, Shannon, Simpson, Chao1); Bray-Curtis, Jaccard, Sørensen,
   Aitchison and Euclidean distances; PCoA, NMDS, db-RDA and CCA;
   PERMANOVA, ANOSIM, PERMDISP and the Mantel test, with pairwise tests and
   a multi-factor PERMANOVA, in a Community statistics section and table of
   their own (``stamp-cli community``), permuted within subjects when the
   samples are paired; sample dendrogram, distance box plot and distance
   heatmap; shared-feature plots (UpSet and Venn).

Plots
   Volcano, composition, correlation, prevalence-abundance, co-occurrence
   heatmap, group heatmap and map plots; violin and swarm styles for box
   and alpha diversity plots; plots grouped by the analysis whose results
   they show; a choice of font and font sizes; PDF and transparent PNG/SVG
   export; hover tooltips; zoom; custom group order and a color for each
   group, used in every plot.

Program
   The command line program, with converters and direct import for nine
   profiler and function-table formats (SingleM, Sandpiper, mOTUs,
   MetaPhlAn, Kraken, Bracken, HUMAnN, PICRUSt2, IMG/M), BIOM 1 and 2
   (HDF5), gzip-compressed files and profile directories; saved sessions
   (``.stm``); the Analysis wizard and AI assistant integration (with
   custom plots); movable panels, Profile table, Sample filter, Undo/Redo,
   built-in example data, repeatable resampling with a set seed, and nine
   color schemes.

Differences in results
----------------------

STAMP 3 fixes a number of STAMP 2 bugs and changes some methods to the
standard ones. The most noticeable are:

* the default treatment of unclassified sequences is *Use only for
  calculating feature proportions* (``proportions-only``), whereas STAMP 2
  started with *Retain unclassified features*;
* the **Benjamini-Hochberg** correction follows the published method, so its
  q-values can be lower than STAMP 2's;
* **Storey FDR** is deterministic (independent of the random seed) and
  falls back to Benjamini-Hochberg when too few high p-values exist to
  estimate *pi_0* reliably;
* the **Kruskal-Wallis H** test is run for groups of any size, as in R;
* the **Tukey-Kramer** and **Games-Howell** tests report computed p-values,
  where STAMP 2 reported a bound read from tables (such as "< 0.05").

Every difference is listed, with the reason for it, in
`CHANGES_FROM_PYTHON.md
<https://github.com/donovan-h-parks/STAMP/blob/main/docs/design/CHANGES_FROM_PYTHON.md>`_,
and every new feature in `NEW_FEATURES.md
<https://github.com/donovan-h-parks/STAMP/blob/main/docs/design/NEW_FEATURES.md>`_.

Not available
-------------

A few features of STAMP 2 are not part of STAMP 3:

* STAMP 2's plugin system, which loaded user-written Python tests and plots;
* the legacy CoMet, RITA and MG-RAST converters, and the standalone
  ``checkHierarchy.py`` script (STAMP checks hierarchies on load);
* the standalone PCA plot (use the Ordination plot with Euclidean distance,
  which is mathematically identical);
* PostScript (PS/EPS) plot export (use SVG or PDF instead);
* Barnard's exact test, the pause-recalculation toggle, and GUI
  multi-category COG assignment (use ``stamp-cli convert cog
  --assign-to-each-code`` on the command line).
