Analyses
========

STAMP offers four kinds of analysis, chosen by the tabs at the top of the
Statistics panel. Each tests every feature of the profile on its own, then
lets you filter the results and explore them in plots. Beside the tests of
the features, the **community tests** ask whether the groups differ as
whole communities (see `Community tests`_), and **ANCOM** is a second way
of finding the features that differ (see `ANCOM`_).

The Statistics panel follows that order, from top to bottom: **Design**
(what is compared and how the samples belong together, see `Design`_),
**Feature statistics** (the test of each feature and, in its **Filters**
part, which features are kept) and **Community statistics** (the tests of
whole samples). Design is shared by the sections beneath it; for groups,
nothing in Feature statistics changes a community result (for a correlation,
both sections share the choice of Spearman or Pearson).

.. list-table::
   :header-rows: 1
   :widths: 20 40 40

   * - Analysis
     - Question
     - Example
   * - **Two samples**
     - Does a feature make up a different proportion of two samples?
     - One metagenome from a polluted site against one from a clean site.
   * - **Two groups**
     - Does a feature differ in proportion between two groups of samples?
     - Ten healthy and ten diseased gut samples.
   * - **Multiple groups**
     - Does a feature differ between three or more groups of samples?
     - Soils from four land uses.
   * - **Correlation**
     - Does a feature rise or fall with a number known for each sample?
     - Gut samples and the patients' age; lake samples and depth.

:doc:`statistics` explains each test, and :doc:`choosing_a_test`
suggests which to use.

Every analysis uses the samples kept by the **Sample filter** on the left
of the window (or ``--where`` and ``--where-not`` on the command line, see
:ref:`cli-sample-filter`): to compare host groups within one host order,
say, choose the order's field and tick only that order. Samples can also be
left out one by one in the metadata table.

Two samples
-----------

Choose *Sample 1* and *Sample 2*. Each feature is tested on its counts in
the two samples: is its proportion different, given how many sequences each
sample has? With no replicate samples, these tests can say only that the
two *samples* differ, not that the conditions they came from do. Use them
for exploration, or where only one sample of each kind exists.

The window starts with the *G-test (w/ Yates') + Fisher's* test and the
*DP: Asymptotic-CC* confidence interval, as STAMP 2 did.

Two groups
----------

Choose *Group 1* and *Group 2*, or *All other samples* as the second group
to compare one group with everything else. Each feature is tested on its
proportions in the samples of each group. The window starts with Welch's
t-test.

.. _paired-tests:

Paired samples
^^^^^^^^^^^^^^

When each sample of one group belongs with one sample of the other (the
same patient before and after treatment, the same plot in two seasons),
say so in the Design section: in **Samples paired by**, choose the
metadata field that says which samples belong together (the patient's
identifier, say). STAMP pairs the samples of the two groups with the same
value in that field; a sample without exactly one partner is left out, and
the number of pairs is shown beneath the field. The test of the features
is then a paired test, the **paired t-test** or the **Wilcoxon signed-rank
test** (see `Design`_).

Pairing removes the differences between subjects from the comparison, so a
paired test finds smaller consistent changes than an unpaired one.

**McNemar's test (presence/absence)** is paired in the same way; it and
**Fisher's exact test (presence/absence)** ask whether a feature is found
in more samples of one group, not whether it is more abundant (see
:doc:`statistics`). The *Transform* does not apply to them.

Multiple groups
---------------

Tick the groups to compare in the group list. Each feature is tested for
any difference between the groups (ANOVA, Welch's ANOVA or the
Kruskal-Wallis H test). A significant result says that *some* groups differ,
not which ones; the **post-hoc test** chosen in the statistics panel then
compares every pair of groups for the selected feature, shown in the
post-hoc plot. The window starts with ANOVA and the Tukey-Kramer post-hoc
test; choosing Welch's ANOVA, for groups that are not equally spread out,
switches the post-hoc test to Games-Howell.

Under the statistics, a line from the **Brown-Forsythe test** says for how
many features the spread differs between the groups, a check of ANOVA's
assumption of equal spread; when clearly more differ than chance would
give, a caution suggests Welch's ANOVA. Each feature's Brown-Forsythe
p-value is the last column of the results table (tick *Show sample specific
results* to display it in the window; it is always included in the
downloaded table; see :ref:`equal-spread`).

When the same subjects were sampled in every group (several time points,
say), choose in **Samples paired by** (the Design section) the metadata
field that names the subject of each sample. The test is then the
**Friedman test**. Only subjects with exactly one sample in every ticked
group take part; their number is shown beneath the field. The post-hoc
test is then the Wilcoxon signed-rank test with Holm's correction.

The **Chi-square test (presence/absence)** asks whether a feature is found
in the same share of the samples of every group.

.. _correlation:

Correlation
-----------

Choose a **Numeric field**, a metadata field holding a number for each
sample. Each feature's proportion is correlated with it by Spearman's rank
correlation (the default) or Pearson's correlation. Samples without a number
in the field are left out; the status bar says how many. The same choice
of correlation is used by the community tests of the field (the Mantel
test and the correlation of each diversity measure).

.. _design:

Design
------

The **Design** section, at the top of the Statistics panel, says what is
compared and how the samples belong together. It applies to everything
beneath it: the test of the features and the community tests.

What is compared
   **Sample 1** and **Sample 2** (two samples); **Group 1** and **Group 2**
   (two groups; the second may be *All other samples*); the **Numeric
   field** (correlation). For multiple groups the groups are those ticked
   in the *Data* panel, and the section says how many. Two samples have
   nothing further: they are neither paired nor adjusted.

Samples paired by (two groups, multiple groups)
   The metadata field that says which samples came from the same subject
   (patient, site, plot), sampled once in every group; *Not paired* (the
   default) when the groups hold different subjects. Samples are never
   paired by their names or their order: only this field pairs them.
   Choosing a field makes the design paired:

   * the test of the features takes its paired form: Welch's and the other
     t-tests become the paired t-test, the Mann-Whitney U test and White's
     test the Wilcoxon signed-rank test, Fisher's exact test McNemar's
     test, and every multiple-group test the Friedman test. The tests of
     unpaired samples are greyed out in the test list while a field is
     chosen, and the paired tests while none is;
   * the community tests permute the samples only within each subject, and
     compare diversity within subjects (see `Community tests`_);
   * a subject without exactly one sample in every group is left out, and
     the line beneath the field says how many pairs or subjects remain.

   Choosing *Not paired* again returns the test to its unpaired form.

Adjust for (two groups, multiple groups, correlation)
   Other metadata fields that may differ between the groups, or vary with
   the numeric field, and that the tests should take into account; see
   *Adjust for* under `Common settings`_.

A paired design cannot also be adjusted for other fields (pairing already
removes everything that stays the same within a subject), so each control
is greyed out while the other is in use.

.. figure:: images/gui_design.png
   :width: 100%

   The Design section above the Feature statistics section: the enterotypes
   compared with *Adjust for* set to Gender, so the test list names the
   adjusted method (here logistic regression for a test of presence) and
   *Samples paired by* is greyed out.

Common settings
---------------

Type
   For two samples and two groups, a **two-sided** test asks whether the
   feature differs in either direction; a **one-sided** test asks whether it
   is larger in the first sample or group. Use two-sided unless you decided
   on the direction before looking at the data. Some tests are two-sided
   only.

Coverage
   The confidence level of the intervals: 0.95 gives 95% confidence
   intervals.

Transform
   For two groups and multiple groups, *Centred log-ratio* applies the
   test to log-ratios rather than proportions; effect sizes, confidence
   intervals and plots stay in proportions. It does not apply to White's
   non-parametric t-test or to presence/absence tests. See :ref:`clr`.

Adjust for
   In the `Design`_ section, for two groups, multiple groups and
   correlation: other metadata fields
   (age, sex, site) that may differ between the groups, or vary with the
   numeric field, and that the test should take into account. Tick any
   number of fields; *Clear* removes them all (a long list of
   fields has a search box: see :doc:`main_window`). With fields chosen, the
   test list names the method that runs in place of each test: *Linear
   model* for the t-test and ANOVA (*Partial correlation (Pearson)* for
   Pearson correlation), *Logistic regression (Firth)* for the
   presence/absence tests, and *Stratified Wilcoxon test* or *Stratified
   Kruskal-Wallis H test* (one categorical field) or *Ordinal regression* (a
   numeric field, or several) for the rank tests. Tests with no adjusted
   form leave the list; if one was chosen, the nearest adjusted method
   takes its place (Welch's and White's t-tests and Welch's ANOVA become
   the linear model, Spearman's correlation the partial correlation). Samples with no value for a chosen field (an
   empty cell, NA and the like, or text in a field of numbers) are left out,
   and a line beneath the control says how many of the samples compared
   those are. The field that makes the
   groups (or the numeric field) cannot also be adjusted for. See
   :ref:`adjusting`.

Multiple test correction
   Adjusts the p-values for the number of features tested; see
   :ref:`multiple-testing`.

Filters
-------

The **Filters** part of Feature statistics, which folds away, decides which features are **active**: listed in the plots of all
features and kept by "Only active features". They do not change the
statistics of any feature, only which are shown.

Select specific features
   Choose features by hand, at any level of the hierarchy: choosing a phylum
   chooses every feature beneath it.

p-value filter
   Keeps features whose p-value (corrected, if a correction is chosen) is at
   or below the threshold. It starts on, at 0.05.

Sequence filter and parent sequence filter (two samples, two groups)
   Remove features seen in too few sequences to judge, or whose parent
   category has too few. *Maximum* keeps a feature if its count reaches the
   threshold in at least one sample; *minimum* keeps it only if every sample
   reaches it. The *independent* choices set a separate threshold for each
   sample or group (for two groups: *independent, maximum* needs some sample
   of each group to reach its group's threshold, *independent, minimum*
   every sample).

Effect size filters
   Keep features whose difference is large enough to matter, whatever their
   p-value. Up to two filters can be combined: *either filter (OR)* removes
   a feature that fails either one, *both filters (AND)* removes it only if
   it fails both. The measures are:

   * two samples: difference in proportions (in percentage points),
     ratio of proportions, odds ratio;
   * two groups: difference in proportions (of the group means), ratio
     of proportions;
   * multiple groups: the effect size that goes with the test, each from 0
     to 1: eta-squared (ANOVA, Welch's ANOVA), eta-squared (H) (the
     Kruskal-Wallis H test), Kendall's W (the Friedman test) or Cramér's V
     (the test of presence); see :doc:`statistics`. The filter is labelled
     with the measure, and starts at 0.8;
   * correlation: the size of the correlation, whatever its sign (starts at
     0.5).

   Ratios count in either direction: a filter of 2 keeps features at least
   twice as abundant in either sample or group.

.. tip::

   A good habit is to combine a p-value filter with an effect size filter:
   the first keeps differences that are unlikely to be chance, the second
   those large enough to matter. With many samples, tiny differences become
   "significant"; with few, large differences can fail to.

The number of active features is shown at the bottom of the Filters
section and in the status bar.

.. _community-analysis:

Community tests
---------------

The tests above are of each feature. The **Community statistics** section of the
Statistics panel, beneath Feature statistics, tests whole communities: whether the groups differ
in composition and in diversity, or whether composition and diversity
follow the numeric field. (Two samples are not groups of communities, and
the section is not shown for them.) They run, in the background, for the samples and
groups of the analysis (those its results are for, after the sample filter,
the paired or matched samples, and the samples left out for want of a
covariate's value), whatever plot is shown, and again whenever their
settings or the analysis change. The status bar shows their progress, with a
**Cancel** button; once cancelled, **Run again** in the section starts them
again.

Distance
   The distance between samples of the tests of composition and of the
   plots of whole communities: Bray-Curtis, Jaccard, Sørensen, Aitchison or
   Euclidean (see :doc:`statistics`).

Samples
   *Proportions* uses every sequence; *Rarefy to the smallest sample*
   first draws as many sequences from every sample as the smallest has
   (needs counts of sequences; a sample with none stays empty and does not
   set the depth).

Permutations
   The permutations of each permutation test (999 by default), from 9 to
   999,999; the smallest p-value a test can give is 1 / (permutations +
   1). (On the command line, ``--permutations`` takes any number from 1.)

Diversity test (two groups, multiple groups)
   The test of each alpha diversity measure between the groups: the
   Mann-Whitney U test or the Kruskal-Wallis H test (the default), the
   t-test or ANOVA, or Welch's t-test or Welch's ANOVA. For paired samples
   the choice is between the Wilcoxon signed-rank test and the paired
   t-test (two groups); matched groups (three or more) have one test, the
   Friedman test. With *Adjust for* set, the choice is between the rank
   test in its adjusted form (the stratified Wilcoxon or stratified
   Kruskal-Wallis H test for one categorical field, ordinal regression
   otherwise) and the linear model, which both tests of means become. The
   list always names
   the tests that will run, as the test list of the features does: when
   only two groups of a multiple-group analysis are ticked, it offers the
   two-group tests, since with two groups ANOVA is the t-test, Welch's
   ANOVA is Welch's t-test and Kruskal-Wallis is the Mann-Whitney U test.

Correlation (correlation)
   Shows the correlation of the Mantel test and of each diversity measure
   with the numeric field. It is the one chosen for the features, under
   Feature statistics, so that the features and the communities are tested the
   same way; change it there.

Beneath the settings, under **Results** (which folds away), are the main
results, a line each: for groups,
PERMANOVA (with R²), ANOSIM and PERMDISP of all the groups, how many pairs
of groups differ by pairwise PERMANOVA, and the test of each diversity
measure; for a numeric field, the Mantel test and the correlation of each
diversity measure. The diversity measures are listed under the name of
their test, each with its p-value; the Kruskal-Wallis H test is shown with
its H statistic and its effect size, eta-squared (H), as well (*H = 10.633,
η²(H) = 0.201, p = 0.031*), the numbers written above the alpha diversity
plot of that measure. With more than two groups, the last line names the **post-hoc
test** that compares each pair of groups: the test behind the brackets of
the alpha diversity plot (see :ref:`plots <plot-alpha-diversity>`). With fields chosen in *Adjust for*, the diversity tests
are adjusted for them and a multi-factor PERMANOVA tests the group field (or
the numeric field) and each of them given the others; the PERMANOVA, ANOSIM
and PERMDISP of the groups alone are not adjusted, nor is the Mantel test.
See :ref:`community-tests` for what each test asks. A test the data do not
suit is not run, and its line, in red, says why (for example, *PERMANOVA
cannot be run: the samples do not vary within groups, so there is no
residual variation to compare the groups with*); the other tests are run as
usual.

With a field chosen in *Samples paired by*, the design is paired and the
community tests respect it: the permutations of PERMANOVA, ANOSIM and
PERMDISP (and of every pair of groups) move samples only within their
subject, and the diversity tests compare the samples of each subject. A
line at the top of the results says so (*Paired: permuted and compared
within the 12 subjects*), as does a line above the ordination plot
(*Paired: the samples were permuted within each of the 12 subjects*), and
the Community table notes *Permuted within subjects*. See
:ref:`paired-community-tests`.

**Community table** (beneath the results, or **View > Community**)
lists every test, along the bottom of the window: the tests of all the
groups, then each test of every pair of groups (with Holm-corrected
p-values; the pairs in alphabetical order of the groups, which the
tests take in that order whatever order they are listed in), the Mantel test, the multi-factor PERMANOVA, and the test of each
diversity measure. Its columns are *Measure* (the distance or the diversity
measure), *Test*, *Comparison* (*All groups*, a pair such as *Core vs Deep
cutting*, a field given others, or the numeric field), *Statistic* and its
*Value*, *R-squared* (PERMANOVA), *Eta-squared (H)* (the Kruskal-Wallis H
test of a diversity measure, whose statistic is *H*), *p-value*, *p-value
(Holm)* (pairs), *Permutations* and a *Note* where a test could not be run. With two groups
the comparison is named after them (*Before vs After*). **Download**
saves it as tab-separated text. On the command line, ``stamp-cli community``
writes the same table (see :ref:`cli-community`).

The plots show these results: the ordination plot (PCoA and NMDS) writes the
tests of the groups above the samples, the distance box plot gives
PERMDISP, the Mantel test plot the Mantel test, and the alpha diversity
plots the diversity test of their measure.

.. figure:: images/gui_community.png
   :width: 100%

   The Community statistics section of the Statistics panel and the Community table,
   for the four sample types of the coal seam gas example.

.. _ancom-analysis:

ANCOM
-----

*Two groups, multiple groups.* ANCOM is another way of asking which
features differ between the groups, by the ratios between features rather
than their proportions (see :ref:`ancom`). It is an analysis of its own:
it has its own test, gives each feature a count (W) and a verdict rather
than a p-value, and so the test, correction and filters of the Feature statistics
section do not apply to it, nor do pairing and *Adjust for*. Its four
settings are beside its results: at the top of the **ANCOM table**, and in
the *Plot* panel for the ANCOM plot. They are one set of settings, so the
two places always show the same.

Test of log-ratios
   The test applied to the log-ratio of every pair of features: ANOVA (the
   default), Welch's ANOVA or the Kruskal-Wallis H test.

Significance level
   The level of each of those tests, after the Holm-Bonferroni correction
   of each feature's tests (0.05 by default).

Different when W is above
   The detection threshold: the share of the other features (60%, 70%,
   80% or 90%) that a feature's W must exceed for it to be called
   different, as in ANCOM 2.1, the method's reference implementation; 70%
   by default, as its authors recommend. **Empirical** chooses
   the cut-off from the values of W instead, as scikit-bio and QIIME 2 do
   (see :ref:`ancom`). A change of threshold applies at once to the result
   already computed.

Test features in at least
   The share of the samples compared a feature must be present in to be
   tested, 10% by default as in ANCOMBC; 0% tests every feature. Features
   in fewer samples are left out of the table and the plot, and the table
   says how many.

ANCOM tests every pair of features, which is quick for hundreds of
features and slower for thousands; a profile too large to finish in about
a minute is refused, with a message saying how many features the test
allows (see :ref:`ancom`). It runs only while its results are
looked at: while the ANCOM plot is the plot shown, or the ANCOM table is
the tab in front. It then runs again whenever something that changes its
result does: the profile level, the samples or groups compared, its
test, its significance level or the share of samples a feature must be in
(the last two are taken when their box is let go, not at every step of a
drag). While neither is shown nothing is computed;
a change made meanwhile is taken up when the plot or table is next shown.
The status bar shows *ANCOM:* with its progress and a **Cancel** button;
once cancelled, **Run again** beside the settings starts it again. The
table says how many features are called different, with the cut-off on W.

**ANCOM table** (**View > ANCOM**, Ctrl+Shift+A)
lists every feature tested along the bottom of the window, most different first,
with its *W*, whether the null hypothesis is rejected (the feature is
called different) and its effect size on the CLR scale, as ``stamp-cli
ancom`` writes it; **Download** saves it as tab-separated text. The
:ref:`ANCOM plot <ancom>` draws the same result.

.. figure:: images/gui_ancom.png
   :width: 100%

   The ANCOM plot and the ANCOM table of the genera of the coal seam gas
   sample types.
