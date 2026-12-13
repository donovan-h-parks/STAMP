Command line
============

``stamp-cli`` runs STAMP's analyses without a window: for scripts, servers
and pipelines. Each command reads a profile (and metadata), writes a
tab-separated results table with STAMP 2's column headings (except that
STAMP 2's *rel. freq. (%)* is *proportion (%)*, and that the effect size of
several groups is headed with the name of its measure), and can also draw a
plot.

.. code-block:: text

   stamp-cli <COMMAND> [OPTIONS]

==================  =======================================================
Command             What it does
==================  =======================================================
``info``            Describe a profile: its levels, samples and metadata
                    fields
``two-samples``     Compare the features of two samples
``two-groups``      Compare the features of two groups of samples
``multi-groups``    Compare the features of several groups of samples
``post-hoc``        Compare every pair of groups for one feature
``correlation``     Correlate every feature with a numeric metadata field
``ancom``           Find features that differ between groups by ANCOM
``co-occurrence``   Correlate features with each other across samples
``community``       Test whole communities: PERMANOVA, ANOSIM, PERMDISP
                    and diversity between groups, or the Mantel test and
                    diversity against a numeric field
``convert``         Convert another tool's output to a STAMP profile
==================  =======================================================

``stamp-cli <COMMAND> --help`` lists every option of a command, with its
default.

.. _cli-threads:

Threads
-------

The analyses share their work among the processor's cores: the features of
the per-feature tests, the permutations of White's test and of the community
tests, the rows of the distance matrix, the starts of NMDS, and the features
of the rarefaction curves by number of samples. ``--threads N`` (``-t N``), given
with any command, uses ``N`` threads instead of one per core; the results are
the same with any number, so it only changes how long they take and how much
of the computer they occupy.

.. _cli-progress:

Progress
--------

Steps that take a while (reading a large profile, testing every feature,
computing distances, each permutation test, the starts of NMDS, ANCOM, drawing
the plot and writing the results table) show their progress on standard
error: a progress bar with a count where the work can be counted, for
example::

   / PERMANOVA [###########                   ] 372/999 0:01

and otherwise a spinner with what is being done. Progress appears only for a
step still running after half a second, is drawn over one line and cleared
when the step ends, and is shown only when standard error is a terminal:
nothing is added when the output goes to a file, a pipe or a log, so scripts
see exactly what they saw before. ``--quiet`` (``-q``), given with any
command, turns it off altogether.

The results table is written to the file row by row as it is produced, so
that tables with a column for every sample of a large study (millions of
cells) need little memory.

Describing a profile
--------------------

Start with ``info`` to see the level names and metadata fields to pass to
the other commands::

   stamp-cli info --profile coal.spf.gz --metadata coal.metadata.tsv

The examples on this page use the data sets in the ``examples`` directory of
the source repository: ``coal.spf.gz`` (``examples/CoalSeamGas``),
``Enterotypes.profile.spf`` (``examples/EnterotypesArumugam``), and
``glacier_streams.spf.gz`` and ``glacier_streams.metadata.tsv``
(``examples/GlacierFedStreams``, SingleM profiles of the sediment of
glacier-fed streams, an upstream and a downstream reach of each, with the
measurements made at each; see :doc:`example_glacier_streams`). The larger
profiles are gzip-compressed (``.gz``); STAMP reads them as they are.

Options common to the analyses
------------------------------

``-p, --profile FILE``
   The profile: a STAMP profile, a BIOM table (JSON or HDF5), a file written
   by SingleM, Sandpiper, mOTUs, MetaPhlAn, Kraken, Bracken, HUMAnN or
   PICRUSt2, an IMG/M function table (see :ref:`img-tables`), or a directory
   of profiler outputs or IMG/M tables (see :ref:`profile-directory`), read
   without first being converted. (mothur files need a separate groups file
   and are converted first with ``stamp-cli convert mothur``.)
   Files may be gzip-compressed (``.gz``).
``--profile-format FORMAT``
   The kind of profile to read from a directory that holds several kinds
   (HUMAnN's three tables per sample, Kraken and Bracken reports side by
   side, PICRUSt2's functions and their contributions); a file given as
   ``--profile`` must be of this kind. One of ``singlem``, ``sandpiper``,
   ``motus``, ``metaphlan``, ``kraken``, ``kraken-mpa``, ``bracken-report``,
   ``bracken``, ``humann-genefamilies``, ``humann-pathabundance``,
   ``humann-pathcoverage``, ``picrust2-functions``,
   ``picrust2-pathabundance``, ``picrust2-pathcoverage``,
   ``picrust2-contributions`` and ``img-functions``.
``-m, --metadata FILE``
   The metadata (all commands but ``two-samples``), plain or
   gzip-compressed.
``--profile-level HEADING``
   The level to analyse, by its heading in the profile (default: the most
   specific level).
``--parent-level HEADING``
   The level that proportions are taken against (default: the entire
   sample).
``--unclassified retain|remove|proportions-only|pool``
   The treatment of unclassified features, in every analysis and plot
   (default: ``proportions-only``, which counts them in the total of each
   sample and then sets them aside; ``pool`` adds them together into one
   feature, *Unclassified*; see :doc:`input_files`).
``-o, --output FILE``
   Write the results table to a file instead of the screen.
``-f, --field FIELD``
   The metadata field that defines the groups (or holds the numbers, for
   ``correlation``).
``--exclude-sample SAMPLE``
   Leave a sample out; repeat for more.
``--where CONDITION``, ``--where-not FIELD=VALUE``
   Choose the samples by their metadata (all commands that read metadata,
   including ``info``); see :ref:`cli-sample-filter`.
``--correction``
   ``none`` (default), ``benjamini-hochberg``, ``bonferroni``,
   ``holm-bonferroni``, ``sidak`` or ``storey``.
``--significance P``
   Keep only features whose corrected p-value is at most P.
``--seed N``, ``--replicates N``, ``--pseudocount X``
   As in the preferences of the window (see :doc:`main_window`).

A number outside the values an option allows is refused with a message
that gives the range: ``--replicates`` from 10 to 1,000,000,
``--pseudocount`` from 0.01 to 10 (with 0, a ratio with a count of zero
would be infinite), ``--coverage`` and significance levels
between 0 and 1, font sizes from 1 to 72 points, and figure sizes above 0.
So is an option the command would otherwise ignore, such as
``--parent-level`` for ``community``, ``--field`` for ``co-occurrence``
without ``--group`` or without ``--metadata``, ``--transform`` with a test of presence, or
``--box-pairs`` where the samples are not paired.

.. _cli-sample-filter:

Choosing samples by their metadata
----------------------------------

``--where`` keeps only the samples whose metadata meet a condition, and
``--where-not`` leaves out the samples with a value. Samples left out take
no part in anything: groups, group statistics, distances, ordinations and
plots. Groups none of whose samples are kept disappear. The number of
samples kept is reported, for example
``Sample filter (Reach = Upstream; Mountain_range is not Rwenzori): kept 76 of 158 samples.``

``--where FIELD=VALUE``
   Keep samples whose value of FIELD is VALUE. Repeat it with the same field
   for alternatives: ``--where Nationality=japanese --where
   Nationality=french`` keeps the samples of either. Conditions on
   different fields must all hold.
``--where "FIELD<X"``, ``"FIELD<=X"``, ``"FIELD>X"``, ``"FIELD>=X"``
   Keep samples whose value of FIELD is a number in that relation to X.
   Samples without a number in the field are left out. Quote these, since
   ``<`` and ``>`` mean something to the shell.
``--where-not FIELD=VALUE``
   Leave out samples whose value of FIELD is VALUE; repeat for more.

The condition is split at its first ``=``, ``<`` or ``>``, so the value may
contain any character, spaces included (quote it); a field name cannot
contain those three characters. Spaces around the operator are ignored. A
field that is not in the metadata, or a value that no sample has, is an
error that lists the fields or values, which catches misspellings.

::

   stamp-cli multi-groups --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --field Mountain_range --profile-level Family \
       --where "Reach=Upstream" \
       --where-not "Mountain_range=Rwenzori"

``--exclude-sample`` can be combined with the filter. The ``two-samples``
command names its two samples and reads no metadata, so it has no filter.

Two samples
-----------

::

   stamp-cli two-samples --profile EdwardsIronMine.spf.gz \
       --sample1 Red --sample2 Black --profile-level Subsystem \
       --correction benjamini-hochberg --significance 0.05 \
       --effect-size-filter diff-between-prop=0.5 \
       --output red_vs_black.tsv --plot red_vs_black.png

``--test``
   ``fisher`` (default) or ``g-test-fisher``; or, kept for compatibility
   with STAMP 2 (see :doc:`statistics`), ``g-test-yates``, ``g-test``,
   ``chi-square-yates``, ``chi-square``, ``diff-between-prop``,
   ``hypergeometric``, ``bootstrap``, ``permutation``.
``--type``
   ``two-sided`` (default) or ``one-sided``.
``--ci``
   ``dp-newcombe-wilson`` (default), ``dp-asymptotic``,
   ``dp-asymptotic-cc``, ``odds-ratio``, ``ratio-proportions``.
``--coverage``
   Confidence level (default 0.95).
``--sequence-filter``, ``--parent-sequence-filter``
   ``maximum=N``, ``minimum=N`` or ``independent=N1,N2`` (see
   :doc:`analyses`).
``--effect-size-filter MEASURE=MINIMUM``
   ``diff-between-prop``, ``odds-ratio`` or ``ratio-proportions``; give it
   twice for two filters, combined by ``--effect-size-operator or|and``.

.. note::

   The command line starts with Fisher's exact test and the Newcombe-Wilson
   interval, while the window starts with STAMP 2's choices (G-test +
   Fisher's and the asymptotic interval with continuity correction). Name
   the test and interval to get the same results from both.

Two groups
----------

::

   stamp-cli two-groups --profile Enterotypes.profile.spf \
       --metadata Enterotypes.metadata.tsv --field Enterotype \
       --group1 "Enterotype 1" --group2 "Enterotype 3" \
       --correction benjamini-hochberg --plot e1_vs_e3.svg

``--group2`` may be left out to compare ``--group1`` with all other
samples.

``--test``
   ``welch`` (default), ``t-test``, ``white``, ``mann-whitney``,
   ``paired-t``, ``wilcoxon``, and the tests of presence or absence
   ``fisher-presence`` and ``mcnemar`` (paired).
``--pair-field FIELD``
   For ``paired-t``, ``wilcoxon`` and ``mcnemar``: the field that pairs the
   samples (see :ref:`paired-tests`). The plots of whole communities then
   show the paired community tests (permutations within subjects, a paired
   diversity test; see :ref:`paired-community-tests`), and
   ``--box-pairs`` joins the pairs in the box plot and the alpha diversity
   plot.
``--type``
   ``two-sided`` (default) or ``one-sided``.
``--coverage``
   Confidence level (default 0.95).
``--transform``
   ``none`` (default) or ``clr`` (see :ref:`clr`).
``--adjust-for FIELD,FIELD``
   Adjust the test for other metadata fields, separated by commas (see
   :ref:`adjusting`): ``t-test`` becomes a linear model,
   ``fisher-presence`` logistic regression, and ``mann-whitney`` a
   stratified Wilcoxon test (one categorical field) or ordinal regression.
   Other tests are refused. Samples with no value for one of the fields are
   left out, and the number is reported on standard error, with the test
   as it ran, for example ``Test: Ordinal regression, adjusted for Age,
   Sex; it replaces the Mann-Whitney U test.`` The effect-size column is then *Difference between means
   (adjusted)*, or *Odds ratio* for logistic regression.

::

   stamp-cli two-groups --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --profile-level Family --field Reach --group1 Upstream --group2 Downstream \
       --test t-test --adjust-for Water_temp_C,Hemisphere > reach.tsv

Filters as for two samples, except that the effect sizes are
``diff-between-prop`` and ``ratio-proportions``, and the sequence filters
take ``maximum=N``, ``minimum=N``, ``independent-minimum=N1,N2`` or
``independent-maximum=N1,N2``.

Multiple groups and post-hoc tests
----------------------------------

::

   stamp-cli multi-groups --profile Enterotypes.profile.spf \
       --metadata Enterotypes.metadata.tsv --field Enterotype \
       --group "Enterotype 1" --group "Enterotype 2" --group "Enterotype 3" \
       --test kruskal-wallis --correction benjamini-hochberg

   stamp-cli post-hoc --profile Enterotypes.profile.spf \
       --metadata Enterotypes.metadata.tsv --field Enterotype \
       --group "Enterotype 1" --group "Enterotype 2" --group "Enterotype 3" \
       --feature Prevotella --test games-howell --plot prevotella.png

``--group`` chooses the groups (default: every group). ``multi-groups``
takes ``--test anova`` (default), ``welch-anova``, ``kruskal-wallis``,
``friedman`` or ``chi-square-presence``, and ``--transform none`` (default)
or ``clr``; ``post-hoc`` takes ``--test tukey-kramer``
(default), ``games-howell``, ``scheffe``, ``welch``, ``dunn`` or
``wilcoxon``, ``--coverage`` (default 0.95), and ``--feature`` (repeat for
several features).

The effect size of ``multi-groups`` is the one that goes with the test, and
its column is headed with the name of the measure (STAMP 2 gave eta-squared
for every test, under *Effect size*): *Eta-squared* (``anova``,
``welch-anova``), *Eta-squared (H)* (``kruskal-wallis``), *Kendall's W*
(``friedman``) or *Cramér's V* (``chi-square-presence``); see
:doc:`statistics`. ``--min-effect-size`` keeps the features whose effect
size is at least the value given; every measure lies between 0 and 1.

``multi-groups`` ends its table with the column *Equal spread p-value
(Brown-Forsythe)*, after STAMP 2's columns, and reports on standard error
how many features differ in spread between the groups (see
:ref:`equal-spread`). If that is clearly more than chance gives and the
test is ANOVA, it suggests Welch's ANOVA with the Games-Howell post-hoc
test:

::

   stamp-cli multi-groups --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --field Mountain_range --profile-level Family > ranges.tsv
   Brown-Forsythe test: the spread differs between the groups for 272 of 537 features (51%; p < 0.05, 5% expected by chance).
   note: ANOVA assumes the groups are equally spread out; consider --test welch-anova (and the games-howell post-hoc test)

``--adjust-for FIELD,FIELD`` adjusts ``anova`` (a linear model),
``chi-square-presence`` (logistic regression) or ``kruskal-wallis`` (a
stratified Kruskal-Wallis H test or ordinal regression) for other fields, as
for two groups; the effect-size column is then *Partial eta-squared*. The
post-hoc tests are not adjusted.

``friedman`` (and the ``wilcoxon`` post-hoc test) are for matched groups
and need ``--pair-field FIELD``, the metadata field that names the subject
of each sample; subjects without exactly one sample in every group are left
out, and the number matched is reported. The community tests of the plots
are then permuted within subjects, and diversity is compared by the
Friedman test.

With ``--plot-type ordination`` (PCoA or NMDS), the community tests the plot
shows are also reported on standard error: PERMANOVA, ANOSIM and PERMDISP
and, with three or more groups, PERMANOVA between every pair of groups with
Holm-corrected p-values (every pair, though the plot lists at most six).
``stamp-cli community`` reports every community test without a plot (see
:ref:`cli-community`).

Correlation
-----------

::

   stamp-cli correlation --profile soil.spf --metadata soil.metadata.tsv \
       --field pH --method spearman --correction benjamini-hochberg \
       --min-correlation 0.5

``--method`` is ``spearman`` (default) or ``pearson``.
``--adjust-for FIELD,FIELD`` (with ``--method pearson`` only) reports the
partial correlation given other fields, in the column *Partial correlation
(r)*; samples with no value for one of them are left out.
``--min-correlation`` keeps features whose coefficient is at least that far
from zero. ``--group-field`` colors the points of the correlation scatter
plot by group. ``--plot-type alpha-diversity`` plots the diversity of each
sample (``--alpha-metric``, ``--rarefy``) against the field instead, with
their correlation by ``--method`` (the partial correlation with
``--adjust-for``); ``--plot-type mantel`` the distances against the
differences in the field, with the Mantel test (``--distance``,
``--permutations``, and the correlation of ``--method``).

A correlation also has plots of its samples:

``--plot-type ordination``
   The samples by PCoA or NMDS, colored by the field on a color scale
   (unless ``--color-by`` says otherwise) and shaped by the groups of
   ``--group-field``, with the Mantel test above the plot; with
   ``--ordination db-rda`` or ``cca``, the field is the explanatory
   variable unless ``--constrain`` names others (see
   :ref:`cli-ordination-colors`).
``--plot-type composition``, ``rank-abundance``, ``map``, ``volcano``, ``p-value-histogram``
   Each sample's composition as a stacked bar in the order of the field
   (smallest first), rank-abundance curves, a map of sample locations, a
   volcano plot, or a p-value histogram.
``--rank-curves``, ``--rank-x-scale``, ``--rank-y-scale``
   For ``--plot-type rank-abundance``: a curve for each of the ``samples``
   (default), for the mean of each of the ``groups``, or for the median of
   each group (``group-medians``: the features that at least half of a
   group's samples have); and the scale of
   the ranks (default ``linear``) and of the proportions (default
   ``log10``), each ``linear``, ``log2`` or ``log10``.
``--plot-type heatmap``
   The heatmap of the features, with the options of the heatmap of groups
   (clustering, colors, labels); ``--group-field`` gives the color strip
   above the samples.
``--plot-type rarefaction``
   A rarefaction curve for each sample, colored by ``--group-field``.
   ``--rarefaction-curves pooled`` draws one for each group's pooled
   sequences and ``--rarefaction-curves accumulated`` one for each group by
   number of samples; the last is the only one drawn for a profile without
   counts of sequences.

::

   stamp-cli correlation --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --profile-level Family --field Water_temp_C \
       --plot-type ordination --plot temperature_pcoa.png

.. _cli-community:

Community tests
---------------

::

   stamp-cli community --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --field Mountain_range --profile-level Family > ranges_community.tsv

Tests whole communities rather than each feature, and writes the table of
the community tests (as **View > Community** shows it; see
:ref:`community-analysis`) without drawing a plot. By default it compares
the groups of ``--field`` (every group with samples, or those named by
``--group``): PERMANOVA (with R²), ANOSIM and PERMDISP of all the groups,
the same three tests between every pair of groups when there are three or
more (Holm-corrected for the number of pairs), and the test of each alpha
diversity measure between the groups. ``--group1 GROUP`` compares two
groups as ``two-groups`` does: that group with ``--group2``, or with all
other samples when ``--group2`` is left out. With ``--numeric``, ``--field`` holds
a number for each sample, and the table holds the Mantel test of the
distances against the differences in the number and the correlation
(``--method``, ``spearman`` by default, or ``pearson``) of each diversity
measure with it; samples without a number are left out.

The columns are ``Measure`` (the distance, or the diversity measure),
``Test``, ``Comparison`` (``All groups``, a pair such as ``Caucasus vs
Greenland``, which is also how the comparison of just two groups is named, a
field given others, or the numeric field), ``Statistic``,
``Value``, ``R-squared`` (PERMANOVA), ``Eta-squared (H)`` (the effect size
of the Kruskal-Wallis H test of a diversity measure, whose ``Statistic`` is
``H``), ``p-value``,
``p-value (Holm)`` (pairs), ``Permutations`` and ``Note``, which says why a
test could not be run. A test that the data do not suit is refused rather than run (a
PERMANOVA of groups whose samples do not vary within them, or PERMDISP when
every sample is as far from its group's centre as the others; see
:ref:`community-analysis`): its row has no value, its ``Note`` gives the
reason, and the reason is also written to the standard error as a line
starting ``error:``. The other tests are still run and written, and
the command then ends with a non-zero exit status, so that a script can
tell that not every test was run. For the
glacier-fed streams::

   Measure               Test       Comparison                    Statistic  Value   R-squared  Eta-squared (H)  p-value  p-value (Holm)
   Bray-Curtis distance  PERMANOVA  All groups                    pseudo-F   6.6244  0.2624                      0.001
   Bray-Curtis distance  ANOSIM     All groups                    R          0.3378                              0.001
   Bray-Curtis distance  PERMDISP   All groups                    F          1.2012                              0.623
   Bray-Curtis distance  PERMANOVA  Caucasus vs Ecuadorian Andes  pseudo-F   7.8997  0.1759                      0.001    0.036
   ...
   Shannon index         Kruskal-Wallis H test  All groups        H          26.267             0.1226           0.00095

(numbers shortened here; the file holds them in full). The mountain ranges
differ in composition (PERMANOVA R² = 0.26) without differing in spread
(PERMDISP p = 0.62).

``--pair-field FIELD``
   The groups are paired or matched: the field says which samples came
   from the same subject. The samples are then permuted only within
   subjects, diversity is compared within them (the Wilcoxon signed-rank
   test or, with ``--diversity-test means`` or ``welch``, the paired
   t-test for two groups; the Friedman test for more), and the ``Note``
   column says *Permuted within subjects* (see
   :ref:`paired-community-tests`). Subjects without exactly one sample in
   every group are left out, and the number kept is reported. It cannot be
   combined with ``--adjust-for``. For example, the two reaches of each
   glacier-fed stream::

      stamp-cli community --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
          --field Reach --group1 Upstream --group2 Downstream \
          --pair-field Glacier --profile-level Family

``--adjust-for FIELD,FIELD``
   Adds a multi-factor PERMANOVA (``PERMANOVA (multi-factor)``) of
   ``--field`` and each of these fields, each given the others (see
   :ref:`multi-factor PERMANOVA <multi-factor-permanova>`), and adjusts the diversity tests. Samples
   with no value for one of the fields are left out. For example,
   ``--adjust-for Water_temp_C,Reach`` gives *Mountain_range, given
   Water_temp_C, Reach*: pseudo-F = 6.45, R² = 0.25, p = 0.001.
``--distance``, ``--rarefy``, ``--permutations N``, ``--diversity-test``
   As for the plots (below): the distance (default ``bray-curtis``),
   rarefying to the smallest sample, the permutations of each test (default
   999) and the diversity test between groups (``rank``, the default:
   Mann-Whitney U or Kruskal-Wallis; ``means``: t-test or ANOVA;
   ``welch``: Welch's t-test or Welch's ANOVA).
``--seed``
   The seed of the permutations and of rarefying (default 1).

The usual options choose the samples (``--where``, ``--where-not``,
``--exclude-sample``) and the profile level, and ``--output`` names the
file.

.. _cli-co-occurrence:

Co-occurrence
-------------

::

   stamp-cli co-occurrence --profile glacier_streams.spf.gz --profile-level Family \
       --metadata glacier_streams.metadata.tsv --where Reach=Downstream \
       --top 40 --feature JACQAP01 --feature RBC074 --clr \
       --mark-min-coefficient 0.3 --plot families.png --output families.tsv

Correlates the features with each other across the samples: every sample
of the profile, or with ``--metadata`` those that ``--where``,
``--where-not`` and ``--exclude-sample`` keep, or only those of one group
(``--field`` and ``--group``; these options need ``--metadata``). The table has one row per pair of features
(``Feature 1``, ``Feature 2``, the coefficient, ``p-value``, ``q-value
(Benjamini-Hochberg)``), most significant first; ``--plot`` draws the
:ref:`co-occurrence heatmap <plot-co-occurrence>` (or the partner bars or
scatter plot with ``--with`` / ``--against``; ``co-occurrence`` does not
take ``--plot-type``).

``--method``
   ``spearman`` (default) or ``pearson``.
``--clr``
   Correlate centred log-ratios instead of proportions (recommended; see
   :ref:`co-occurrence`).
``--top N``, ``--rank-by``
   The N features (default 30) of highest ``mean-abundance`` (default) or
   ``prevalence``.
``--feature FEATURE``
   A feature to include whatever its rank (repeat for several); with
   ``--top 0`` only these are correlated.
``--min-feature-prevalence PERCENT``
   Leave out features present in fewer than this percentage of the samples
   (unless named).
``--with FEATURE``, ``--partners N``
   Correlate one feature with every other feature instead; the table lists
   every correlation, strongest first, and the plot shows the N strongest
   (default 30) as bars.
``--against FEATURE``
   With ``--with``: the plot is a scatter plot of the two features, a point
   for each sample, with their correlation.
``--q-threshold Q``, ``--mark-min-coefficient R``, ``--no-marks``
   Asterisks mark correlations with a Benjamini-Hochberg q-value below Q (default 0.05) and,
   optionally, at least R from zero; or none.
``--order``, ``--no-dendrograms``, ``--show-values``, ``--color-map``
   Order of the features (``cluster``, default, or ``original``), the
   dendrograms, the coefficients written in the cells, and the color map
   (``red-to-blue`` by default, red for positive).
``--cell-size INCHES``, ``--fixed-size``
   The figure is sized to give each cell 0.16 inches unless
   ``--fixed-size`` asks for ``--plot-width`` by ``--plot-height``.

ANCOM
-----

::

   stamp-cli ancom --profile coal.spf.gz --metadata coal.metadata.tsv \
       --field Environment --profile-level Genus --plot ancom.png

``--test`` is ``anova`` (default), ``welch-anova`` or ``kruskal-wallis``,
the test applied to the log-ratio of every pair of features; ``--alpha`` its
significance level (default 0.05; range 0.0001 to 0.5). ``--detection`` is
the detection threshold: ``0.6``,
``0.7`` (default), ``0.8`` or ``0.9``, the share of the other features a
feature's W must exceed to be called different, as in ANCOM 2.1, or
``empirical``, scikit-bio's cut-off chosen from the values of W (see
:ref:`ancom`). ``--present-in PERCENT`` is the share of the samples a
feature must be present in to be tested (default 10, as in ANCOMBC; 0
tests every feature); the others are left out of the table and the plot.
The message on standard error says how many features differ, by which
threshold, and how many were not tested. In the window these are the settings at the top of
the ANCOM table and in the options of the ANCOM plot, and the table is the
ANCOM table (see :ref:`ancom-analysis`).

Plots
-----

Any analysis command draws a plot with ``--plot FILE``; the extension
chooses the format (``.png``, ``.svg`` or ``.pdf``). The plot shows the
features left after the filters.

``--plot-type``
   Any plot available for the analysis: ``extended-error-bar``, ``bar``,
   ``box``, ``profile-bar``, ``scatter``, ``sequence-histogram``,
   ``p-value-histogram``, ``multiple-comparison``, ``heatmap``,
   ``post-hoc``, ``rarefaction``, ``volcano``, ``composition``,
   ``alpha-diversity``, ``ordination``, ``distance-box``, ``dendrogram``,
   ``correlation-scatter``, ``shared-features``, ``rank-abundance``, ``ancom``,
   ``distance-heatmap``, ``mantel``, ``prevalence-abundance``, ``map``. The
   default is the extended error bar plot for two samples or two groups,
   the heatmap for several groups, ``correlation-scatter`` for
   ``correlation``, ``post-hoc`` for ``post-hoc``, and ``ancom`` for
   ``ancom``. The heatmap has a column for each sample, or with
   ``--heatmap-columns groups`` :ref:`for each group <cli-group-heatmap>`.
``--plot-feature FEATURE``
   The feature of the bar, box and correlation scatter plots (default: the
   most significant). Repeat it for a :ref:`box plot of several features
   <cli-box-plots>`.
``--plot-width``, ``--plot-height``, ``--plot-row-height``
   Size in inches. The width and height are those of the whole figure;
   every plot leaves a tenth of an inch of white space at each edge and
   fills the rest (see *Figure size* under :doc:`plots`). The figure is
   never larger than this: a legend outside the plot, long names and
   large fonts take their room from the plot. A plot that cannot be drawn
   in the size asked is replaced by a message naming the least width and
   height it needs, and the same message is printed as a warning::

      warning: the plot is empty: The plot does not fit in the figure size set. It needs a width of at least 5.35 in.
``--plot-dpi``
   Resolution of PNG files (default 300).
``--plot-transparent``
   Leave the page of the plot clear instead of white: a PNG image is then
   transparent wherever nothing is drawn, and an SVG or PDF has no
   background.
``--color-range full|data``
   Where the color bar of the distance heatmap, the heatmaps and the
   co-occurrence heatmap starts and ends: ``full`` (the default) covers
   every value possible, from 0 to the largest distance of the measure
   (1 for Bray-Curtis), from zero for proportions and from −1 to 1 for
   correlations; ``data`` runs from the smallest to the largest value
   drawn. See :ref:`Settings the plots share <plot-common-settings>`.
``--color-limits MIN,MAX``
   Both ends of the color bar set by hand, for the plots above and for
   the numeric colors of the ordination plot and the map; values beyond
   them take the color of the nearer end (for example
   ``--color-limits 0,1`` or ``--color-limits=-0.5,0.5``).
``--plot-grid``
   Draw pale grid lines across the plot at the numbered ticks of its axes
   (not on the composition bar plot, the heatmaps or the map).
``--plot-sort-by``
   ``p-values``, ``effect-sizes``, ``feature-labels`` or ``given``: the
   features in the order of the profile, and in the post-hoc plot the
   pairs of groups in the order of the groups.
``--group-sizes``, ``--no-group-sizes``
   Write the number of samples of each group in parentheses after its
   name, as in *Greenland (7)*, in every plot that names groups (in its
   legend, along an axis or above a panel; see :doc:`plots`). The map, the
   prevalence-abundance plot and the heatmap of groups write the numbers
   unless ``--no-group-sizes`` is given; the other plots only with
   ``--group-sizes``. In an ordination plot or a map colored or shaped by
   another field (``--color-by``, ``--shape-by``) it gives the number of
   samples with each value.
``--plot-legend``
   Where to put the legend of the extended error bar plot: outside the
   plot, ``above``, ``below``, ``left`` or ``right``; in it (among the
   confidence intervals), ``best``, ``upper-right``, ``centre-right``,
   ``lower-right``, ``upper-left``, ``centre-left`` or ``lower-left``; or
   ``none`` (default). ``upper-center`` and ``lower-center``, from earlier
   versions, mean ``above`` and ``below``.
``--plot-uncorrected-p-values``
   Show uncorrected p-values in the plots that show p-values: the extended
   error bar, volcano and p-value histogram, and the bar and box plots of
   groups.
``--volcano-y-scale``
   The y axis of the volcano plot: ``neg-log10`` (default), −log\ :sub:`10`
   of the p-values, or ``linear``, the p-values themselves with the
   smallest at the top.
``--volcano-label-top N``
   Name the N most significant features of the volcano plot beside their
   points (default 0: none).
``--font``, ``--tick-font-size``, ``--axis-label-font-size``, ``--legend-font-size``
   Font (``arial``, ``times-new-roman``, ``courier-new``, ``dejavu-sans``)
   and sizes in points.
``--alpha-metric``
   The measure of the alpha diversity plots: ``observed``, ``shannon``
   (default), ``simpson`` or ``chao1``.
``--distance``, ``--rarefy``, ``--permutations N``, ``--diversity-test TEST``
   The settings of the community tests, which the plots of whole
   communities use and show (the Community statistics section of the Statistics
   panel): the distance, ``bray-curtis`` (default), ``jaccard``,
   ``sorensen`` (Sørensen), ``aitchison`` or ``euclidean`` (a PCoA of Euclidean distances is a PCA
   of the proportions); rarefying every sample to the smallest before
   distances and diversity are measured; the permutations of each test
   (default 999, at least 1; also those of db-RDA and CCA); and the test of the alpha
   diversity plot, ``rank`` (default; Mann-Whitney U or Kruskal-Wallis),
   ``means`` (t-test or ANOVA) or ``welch`` (Welch's t-test or Welch's
   ANOVA), whatever the ``--test`` of the features. With ``--adjust-for``
   the diversity test is adjusted, and the PCoA reports the multi-factor
   PERMANOVA too.
``--shared-style``, ``--min-prevalence PERCENT``, ``--no-presence-filter``, ``--absent-below PERCENT``
   The shared-features plot: ``upset`` (default) or ``venn``; a feature is
   present in a group if found in at least ``--min-prevalence`` percent of
   its samples (default 50), or in any of them with
   ``--no-presence-filter``. With ``--absent-below``, a feature is absent
   from a group only if found in less than that percentage of its samples,
   and features in between in some group are left out; without it, a
   feature is absent wherever it is not present.
``--shared-group-order``
   The order of the groups of the shared-features plot (the rows of an
   UpSet plot, the circles of a Venn diagram): ``given`` (default),
   ``alphabetical`` or ``most-features`` (the group with the most features
   present first).
``--no-shared-counts``, ``--no-shared-group-counts``
   Leave out of the shared-features plot the number of features of each
   combination of groups (above its column of an UpSet plot, in its area
   of a Venn diagram), and the number of features of each group, written
   in parentheses after its name.
``--composition-group-order``
   The order of the groups of the composition bar plot: ``given``
   (default), ``alphabetical``, ``composition`` (groups with similar mean
   profiles side by side, by average-linkage clustering) or
   ``dominant-feature`` (the highest mean proportion of the most abundant
   feature first).

On the command line the groups are given sorted by name, so ``given`` is
their alphabetical order (with capitals before small letters); in the
window it is the order of the Groups list.

With more than twenty groups the group colors repeat, and the command
prints a warning.

.. _cli-ordination-colors:

The ordination plot
^^^^^^^^^^^^^^^^^^^

``--plot-type ordination`` (``two-groups``, ``multi-groups`` and
``correlation``) places the samples by the method of ``--ordination``; see
:ref:`plot-ordination`.

``--ordination METHOD``
   ``pcoa`` (default) or ``nmds``, with PERMANOVA, ANOSIM and PERMDISP;
   ``db-rda`` (distance-based redundancy analysis of ``--distance``) or
   ``cca`` (canonical correspondence analysis of the abundances).
``--nmds-starts N``
   NMDS: the number of random starts besides the start from the PCoA
   layout (default 20, as vegan's ``metaMDS``); the layout of lowest stress
   is kept (see :ref:`nmds-stress`). ``0`` makes the PCoA start alone, much
   faster for hundreds of samples. The starts are drawn from a fixed seed,
   not ``--seed``, so the layout depends on the data alone.
``--constrain FIELD,FIELD...``
   db-RDA and CCA: the metadata fields that explain the samples, separated
   by commas (default: ``--field``). Numeric fields are drawn as arrows,
   others as the centroids of their values; samples without a value for
   every field are left out.

db-RDA and CCA report on standard error (after the notes on the feature
tests), as on the plot, the samples left
out, what the fields explain together and the permutation tests
(``--permutations``, 999 by default, with ``--seed``) of the model and of each field given the
others; see :ref:`constrained-tests`. For example, the families of the
glacier-fed streams on the water chemistry and glacier coverage::

   stamp-cli multi-groups --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --field Mountain_range --profile-level Family \
       --plot db_rda.png --plot-type ordination --ordination db-rda \
       --constrain Water_temp_C,pH,Conductivity_uS_cm,Glacier_coverage > ranges.tsv
   7 samples without a value for every variable left out
   db-RDA of Bray-Curtis distances
   Water_temp_C + pH + Conductivity_uS_cm + Glacier_coverage explain 13.4% of the variation (adjusted R² = 0.111)
   Model: pseudo-F = 5.660, p = 1.00e-3 (999 permutations)
   Water_temp_C given the others: 1.9% of the variation, pseudo-F = 3.277, p = 1.00e-3 (999 permutations)
   pH given the others: 4.5% of the variation, pseudo-F = 7.512, p = 1.00e-3 (999 permutations)
   Conductivity_uS_cm given the others: 1.8% of the variation, pseudo-F = 2.991, p = 1.00e-3 (999 permutations)
   Glacier_coverage given the others: 2.7% of the variation, pseudo-F = 4.573, p = 1.00e-3 (999 permutations)

The samples are colored by group unless asked otherwise; see
:ref:`ordination-colors`. For example, the mountain ranges (but the
single stream of the Rwenzori) by Bray-Curtis distance, colored by the
abundance of Acidobacteriaceae on a log scale and shaped by reach::

   stamp-cli multi-groups --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --field Mountain_range --where-not Mountain_range=Rwenzori \
       --profile-level Family --unclassified remove \
       --plot pcoa.png --plot-type ordination \
       --color-by feature:Acidobacteriaceae --color-scale log10 --shape-by Reach

``--color-by SOURCE``
   ``group`` (default); ``field:NAME``, a metadata field: a color scale if
   its values are numbers (``field:Latitude``), otherwise a color per
   value (``field:Country``); ``category:NAME``, a color per value even
   for numbers; ``feature:NAME``, the abundance (% of the sample) of a
   feature at the profile level. The community tests of a PCoA still
   compare the groups of ``--field``.
``--shape-by FIELD``
   A categorical metadata field for the marker shapes (twelve shapes; the
   rarest values beyond eleven share one, as *Other*). Without it, samples
   colored by anything but their group are shaped by group.
``--color-scale``
   ``linear`` (default) or ``log10`` for coloring by a number; on the log
   scale zeros are drawn at half the smallest positive value.
``--color-map MAP``
   ``viridis`` (default), ``plasma``, ``magma``, ``cividis`` or any color
   map of ``--heatmap-color-map``.
``--draw-order``
   ``high-on-top`` (default), ``low-on-top`` or ``sample-order``: which
   samples are drawn last when colored by a number.
``--marker-size``, ``--opacity``
   Marker area in square points (default 30) and opacity from 0 to 1
   (default 1).
``--group-outline``
   ``none`` (default), ``ellipses`` or ``hulls``: outline the samples of
   each group of the ordination plot with the ellipse of their covariance
   (drawn to hold 95% of a normal distribution, as vegan's
   ``ordiellipse(kind = "sd", conf = 0.95)``) or with their convex hull.

The sample dendrogram
^^^^^^^^^^^^^^^^^^^^^

``--plot-type dendrogram`` (``two-groups``, ``multi-groups`` and
``correlation``, colored there by ``--group-field``) clusters the samples by
``--distance``; see :ref:`plot-dendrogram`. For example, the coal seam gas
samples by sample type::

   stamp-cli multi-groups --profile coal.spf.gz --metadata coal.metadata.tsv \
       --field Environment --profile-level Genus \
       --output types.tsv --plot dendrogram.png --plot-type dendrogram

``--dendrogram-linkage``
   ``average`` (default, UPGMA), ``nearest``, ``furthest``, ``centroid`` or
   ``ward``.
``--dendrogram-vertical``
   The samples along the bottom, the tree growing upwards, rather than down
   the right side. With many samples, ``--plot-height`` (or
   ``--plot-width`` for samples along the bottom) makes room for their
   names.

The distance heatmap
^^^^^^^^^^^^^^^^^^^^

``--plot-type distance-heatmap`` (``two-groups``, ``multi-groups`` and
``correlation``) draws the ``--distance`` between every pair of samples,
clustered with ``--dendrogram-linkage``; see :ref:`plot-distance-heatmap`.
At most 1000 samples are drawn.

``--distance-heatmap-groups``
   A cell for every pair of groups instead: the mean distance between their
   samples, and on the diagonal the mean distance within each group.
``--distance-heatmap-by-group``
   The rows and columns by group, in the order of the groups, rather than
   clustered; no dendrograms are drawn.

.. _cli-box-plots:

Box plots of several features
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

``--plot-type box`` (``two-groups`` and ``multi-groups``) draws the
:ref:`box plot <plot-box-features>` of one feature or, with
``--plot-feature`` repeated or ``--box-top N``, of several. For example,
three families in the upstream reaches of each mountain range on a log
axis, with every sample as a point, the groups ordered by their median::

   stamp-cli multi-groups --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --field Mountain_range --where Reach=Upstream \
       --profile-level Family --unclassified remove \
       --plot box.png --plot-type box --plot-feature Acidobacteriaceae \
       --plot-feature Nitrospiraceae --plot-feature Leptolyngbyaceae \
       --box-log --box-points --box-counts --box-group-order median

``--box-top N``
   Without ``--plot-feature``, the N most significant features that pass
   the filters (default 1).
``--box-layout``
   ``grouped`` (default): the features along the axis, a box per group at
   each, colored by group. ``panels``: one panel per feature;
   ``--box-independent-axes`` gives each panel its own value axis.
``--box-log``
   A log10 value axis; zeros are drawn on a line labelled 0 below a break in
   the axis. The quartiles and whiskers are those of the values themselves.
``--box-style box|violin|swarm``
   How the samples of each group are shown, in the box plot and in the
   alpha diversity plot: boxes (the default), violins (the distribution as
   a smoothed outline with a narrow box inside) or swarms (every sample a
   point, spread so that points do not overlap, with a line at the median).
   See :doc:`plots`.
``--box-points``, ``--box-counts``, ``--box-horizontal``
   Every sample as a point; the number of samples after each group's name
   (as ``--group-sizes`` does for every plot);
   horizontal boxes.
``--box-pairs``
   For ``two-groups`` with a paired test (``--test paired-t``, ``wilcoxon``
   or ``mcnemar`` and ``--pair-field``): a line between the boxes for every
   pair of samples, colored by the group in which the value is higher, in
   both the box plot and the alpha diversity plot. Several features get a
   panel each.
``--box-group-order``, ``--box-order-field FIELD``
   The order of the groups: ``given`` (default), ``alphabetical``,
   ``median`` (highest median of the first feature first) or ``field``, by
   the value of a metadata field most common among each group's samples
   (the default when ``--box-order-field`` is given), for example
   ``--box-order-field Hemisphere``.
``--bar-log``
   A log10 axis for the bar plot of one feature in every sample.
``--bar-labels {samples,groups,none}``
   The names beneath the bars of the bar plot: each sample (default), each
   group (once, beneath its bars) or none.
``--bar-width PERCENT``
   The width of each bar of the bar plot, as a percentage of its sample's
   column (default 45; 100 leaves no space between bars).
``--bar-group-order``
   The order of the groups of the bar plot: ``given`` (default),
   ``alphabetical`` or ``median`` (highest median first).

.. _cli-prevalence-abundance:

Prevalence-abundance plot
^^^^^^^^^^^^^^^^^^^^^^^^^

``--plot-type prevalence-abundance`` (``two-groups`` and ``multi-groups``)
draws the :ref:`prevalence-abundance plot <plot-prevalence-abundance>` of
every feature of the profile level, whatever the filters (unless
``--prevalence-only-filtered``). For example, the families of every
mountain range but the Rwenzori, three of them named::

   stamp-cli multi-groups --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --field Mountain_range --where-not Mountain_range=Rwenzori \
       --profile-level Family --unclassified remove \
       --plot prevalence.png --plot-type prevalence-abundance \
       --highlight Acidobacteriaceae --highlight Nitrospiraceae --highlight Leptolyngbyaceae \
       --prevalence-table prevalence.tsv

``--prevalence-view``
   ``panels`` (default, one per group), ``combined`` (every group in one
   panel, or only ``--prevalence-group GROUP``) or ``specificity`` (each
   feature at the group where it is most prevalent, colored when its
   prevalence there exceeds that in every other group by at least
   ``--prevalence-specificity`` percentage points, default 50).
``--prevalence-group-order``
   The order of the panels of the groups: ``given`` (default),
   ``alphabetical`` or ``most-features`` (the group with the most features
   present first).
``--prevalence-min-abundance PERCENT``
   Present means above zero and at least this proportion (default 0).
``--prevalence-mean``
   ``all`` (default): the mean over all of a group's samples; ``present``:
   only over the samples where the feature is present.
``--highlight FEATURE``
   Draw a feature in red and name it (may be repeated).
``--prevalence-table FILE``
   Also write, for every feature and group (and all samples together), the
   number of samples, the number where the feature is present, the
   prevalence, and the mean proportion over all samples and where present.

.. _cli-map:

Map of sample locations
^^^^^^^^^^^^^^^^^^^^^^^

``--plot-type map`` (``two-groups``, ``multi-groups`` and ``correlation``)
draws the :ref:`map of sample locations <plot-map>` from latitude and
longitude fields of the metadata. Markers are colored and shaped with
``--color-by``, ``--shape-by``, ``--color-scale``, ``--color-map``,
``--draw-order``, ``--marker-size`` (the smallest markers) and ``--opacity``,
as for the :ref:`ordination plots <cli-ordination-colors>`; in the
correlation command the groups are those of ``--group-field``. For
example, a world map of the mountain ranges, one marker per site sized by
its number of samples, and the European Alps alone colored by the
abundance of Acidobacteriaceae (the area is then found around them, at
1:50m)::

   stamp-cli multi-groups --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --field Mountain_range --profile-level Family \
       --plot map.png --plot-type map --map-extent world

   stamp-cli multi-groups --profile glacier_streams.spf.gz --metadata glacier_streams.metadata.tsv \
       --field Reach --where "Mountain_range=European Alps" --profile-level Family \
       --plot alps.png --plot-type map --color-by feature:Acidobacteriaceae

``--map-lat-field FIELD``, ``--map-lon-field FIELD``
   The fields holding latitude and longitude in decimal degrees (an ``N``
   or ``S`` after a latitude, and an ``E`` or ``W`` after a longitude, is
   understood; ``-1.95S`` is south, and ``-1.95N``, which contradicts
   itself, is left out). Default: a field
   named ``latitude`` or ``lat``, and ``longitude``, ``lon``, ``long`` or
   ``lng`` (any case). Samples without both are left out, and counted.
``--map-extent EXTENT``
   ``auto`` (default: around the samples, or the world if they are spread
   widely), ``world``, ``europe``, ``africa``, ``asia``, ``north-america``,
   ``south-america``, ``oceania``, or ``WEST,EAST,SOUTH,NORTH`` in degrees,
   such as ``-10,30,35,60``.
``--map-projection``
   ``equal-earth`` (default), ``robinson``, ``equirectangular`` or
   ``mercator``.
``--map-resolution``
   ``auto`` (default: ``110m`` for maps wider than 90° of longitude,
   ``50m`` otherwise), ``110m`` or ``50m``: Natural Earth's outlines.
``--map-size-by SOURCE``
   ``count`` (default: the number of samples a marker stands for),
   ``fixed``, ``field:NAME`` (a numeric field) or ``feature:NAME`` (a
   feature's abundance, %); the mean at a site. ``--map-max-marker-size``
   is the area of the largest markers (default 400 square points) and
   ``--map-size-log`` sizes by the logarithm.
``--map-aggregate``, ``--no-map-aggregate``
   One marker per site and color (default), or one per sample.
   ``--map-site-precision DEGREES`` sets the size of a site (default:
   about 3 points on the page); ``--map-jitter`` spreads the samples at a
   site when they are drawn one by one.
``--map-site-value``
   ``mean`` (default) or ``max``: how the values of the samples at a site
   color its marker.
``--map-graticule``, ``--no-map-graticule``, ``--no-map-ocean``, ``--no-map-borders``
   Lines of longitude and latitude (drawn by default), the color of the
   sea, and the outlines of countries and coasts.

The command line reports how many samples have no coordinates.

.. _cli-group-heatmap:

Heatmap of groups
^^^^^^^^^^^^^^^^^

``--plot-type heatmap --heatmap-columns groups`` (``two-groups`` and
``multi-groups``) draws the :ref:`heatmap with a column for each group
<plot-group-heatmap>`: features against groups, each cell a summary of the
feature in the group's samples (``--plot-type group-heatmap`` is the same). It summarises the
features that pass the filters, so filter with care. For example, the
prevalence of phyla in each country, the countries ordered by their
mountain range::

   stamp-cli multi-groups --profile glacier_streams.spf.gz \
       --metadata glacier_streams.metadata.tsv --profile-level Phylum \
       --field Country --plot prevalence.png \
       --plot-type heatmap --heatmap-columns groups \
       --heatmap-statistic prevalence --heatmap-order-field Mountain_range \
       --heatmap-table prevalence.tsv

``--heatmap-columns {samples,groups}``
   A column for each sample (default) or for each group. The correlation
   command has only samples.
``--heatmap-statistic``
   ``mean`` (default), ``median``, ``max`` or ``prevalence`` (the percentage
   of the group's samples in which the feature is present).
``--heatmap-min-abundance PERCENT``
   For prevalence: present means above zero and at least this proportion.
``--heatmap-top N``
   The N features of highest mean proportion (default 50; 0 for all).
``--heatmap-scale``, ``--heatmap-log-floor``
   ``linear`` (default) or ``log10``; on the log scale, values below the
   floor (default 0.001) take its color.
``--heatmap-no-grey-zeros``
   Color zeros by the scale instead of grey.
``--heatmap-values``, ``--heatmap-value-format``, ``--heatmap-value-digits``
   Write each value in its cell, with a number of ``decimals`` (default) or
   ``significant`` digits (default 1).
``--heatmap-row-order``, ``--heatmap-column-order``, ``--heatmap-linkage``, ``--heatmap-no-dendrograms``
   Rows: ``cluster`` (default), ``mean-abundance``, ``alphabetical`` or
   ``original``. Columns: ``cluster``, ``category`` (by
   ``--heatmap-order-field``, the default when that is given),
   ``alphabetical`` or ``original``. The color map, order, linkage and
   dendrograms apply to the heatmap of samples too.
``--heatmap-labels {samples,groups,none}``
   The names beneath the columns of the heatmap of samples: each sample
   (default), each group (once beneath each run of its samples) or none.
``--heatmap-order-field FIELD``
   A metadata field shown as a colored strip above the groups, each group
   taking the value most common among its samples (host order for groups of
   host species, say).
``--heatmap-color-map MAP``
   One of the color maps of the window, such as ``blues`` (default for
   sample heatmaps), ``yellow-to-orange-to-red`` (default for group
   heatmaps), ``red-to-blue`` or ``viridis``.
``--heatmap-cell-width``, ``--heatmap-cell-height``, ``--heatmap-fixed-size``
   The figure is sized to its cells (0.22 by 0.16 inches) unless
   ``--heatmap-fixed-size`` asks for ``--plot-width`` by ``--plot-height``.
``--heatmap-table FILE``
   Also write the value of every cell, features by groups.

.. _cli-convert:

Converting other formats
------------------------

``stamp-cli convert`` turns the output of other tools into a STAMP profile,
written to the screen or to ``-o FILE``:

.. code-block:: text

   stamp-cli convert profiles kraken_reports/ -o profile.spf
   stamp-cli convert profiles humann/ --format humann-pathabundance -o profile.spf
   stamp-cli convert profiles a_profile.txt b_profile.txt -o profile.spf
   stamp-cli convert mothur --taxonomy x.taxonomy --groups x.groups --names x.names -o profile.spf
   stamp-cli convert biom table.biom --metadata-field taxonomy -o profile.spf
   stamp-cli convert cog img_profile.tsv -o profile.spf
   stamp-cli convert singlem condensed_profile.tsv -o profile.spf
   stamp-cli convert singlem singlem_profiles/ -o profile.spf
   stamp-cli convert sandpiper runs/*.json -o profile.spf

* **profiles**: the outputs of SingleM, Sandpiper, mOTUs, MetaPhlAn,
  Kraken, Bracken, HUMAnN or PICRUSt2, or IMG/M function tables, recognised by their contents (see
  :ref:`supported-versions`), given as files or directories; files of one
  tool are combined, one sample per file or per column. ``--format`` (the
  names of ``--profile-format``) chooses the kind read from directories that
  hold several.
* **mothur**: a taxonomy file and a groups file, and optionally a names
  file.
* **biom**: a BIOM table (JSON or HDF5, optionally gzip-compressed).
  ``--metadata-field`` names the observation metadata holding the hierarchy,
  such as ``taxonomy`` or ``KEGG_Pathways`` (passing a BIOM file directly
  to ``--profile`` picks the sole metadata field or ``taxonomy``
  automatically; use ``convert biom`` to choose another field explicitly).
* **cog**: adds COG categories to an IMG/M COG table, as loading the
  table does (see :ref:`img-tables`). ``--assign-to-each-code`` gives a COG
  with several category codes to each of its categories instead of
  treating the combined code as a category of its own; its second and
  later copies are named ``COG0059: ... - #1``, ``- #2``, so that the COG is
  counted once among all COGs of a sample and once in each of its
  categories.
* **singlem**: SingleM condensed profiles (``singlem pipe -p`` or
  ``singlem summarise``); a file may hold many samples, and several files
  or directories of them may be given (other files in a directory are
  skipped).
* **sandpiper**: Sandpiper condensed profiles (JSON), one file per sample,
  given as files or directories.
  Converting 1,307 runs takes about two seconds.

:ref:`profiler-rules` describes how the profilers' outputs become profiles:
their levels, values, and the names given to what stops at a higher rank or
was not classified.

Scripting
---------

Results go to the screen unless ``-o`` is given, and messages to the error
stream, so commands combine with other tools. For example, to run the same
comparison at every level of a profile:

.. code-block:: bash

   for level in Phylum Class Order Family Genus; do
       stamp-cli two-groups --profile coal.spf.gz --metadata coal.metadata.tsv \
           --field "Core vs. Water" --group1 Core --group2 "Produced water" \
           --profile-level "$level" --correction benjamini-hochberg \
           --output "core_vs_water.$level.tsv"
   done
