Statistics explained
====================

This page explains the statistics STAMP uses, what each one tells you and
how to read it. It assumes no more statistics than an undergraduate course;
where a formula helps, it is given in words. The tests are grouped by the
kind of analysis they belong to (see :doc:`analyses`); for help choosing
among them, see :doc:`choosing_a_test`.

Ideas used throughout
---------------------

Features are tested one at a time
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Except for the community tests at the end of this page, every test in
STAMP asks a question about **one feature** (a genus, a pathway, a gene
family) and is repeated for every feature in the profile. Each feature is
measured as a **proportion**: the share of a sample's sequences that belong
to it, shown as a percentage. Using proportions makes samples sequenced to
different depths comparable.

p-values
^^^^^^^^

Every test starts from a **null hypothesis**: the feature makes up the same
proportion of both samples, or has the same average in every group. The
**p-value** is the probability of seeing a difference at least as large as
the one observed *if the null hypothesis were true*.

* A small p-value (by convention, below 0.05) says the data would be
  surprising if nothing were going on, which is taken as evidence of a real
  difference.
* A large p-value says the data are consistent with no difference. It does
  **not** show that there is no difference: the study may have had too few
  samples to detect it.
* A p-value says nothing about how *large* or how *important* a difference
  is. With thousands of sequences or hundreds of samples, a trivial
  difference can have a tiny p-value.

.. tip::

   Read a p-value together with the effect size and its confidence interval.
   "The genus makes up 26 percentage points more of group 1 (95% confidence
   interval 15 to 37, p = 0.0002)" is far more informative than
   "p = 0.0002".

Effect sizes
^^^^^^^^^^^^

An **effect size** says how large a difference is, in units that mean
something biologically. STAMP's effect sizes are:

Difference between proportions (DP)
   The proportion in the first sample or group minus that in the second, in
   percentage points. A feature making up 12% of one group and 4% of the
   other has a DP of 8. Positive values mean the feature is more abundant
   in the first sample or group.

Ratio of proportions (RP)
   The proportion in the first divided by that in the second. An RP of 3
   means three times as abundant; 0.5 means half as abundant. Ratios suit
   rare features, where a difference of 0.1 percentage points may be a
   ten-fold change. A small *pseudocount* (set in the preferences) is added
   where a feature is absent, so that the ratio stays finite.

Odds ratio (OR, two samples and adjusted two-group logistic regression)
   For two samples, the odds of a sequence belonging to the feature in the
   first sample, divided by the same odds in the second; for rare features
   it is nearly the same as the ratio of proportions. For Firth's logistic
   regression of two groups (*Adjust for*), the adjusted odds of a sample
   having the feature in the first group divided by those in the second.

Multiple groups: the measure that goes with the test
   Each multiple-group test has the effect size that is usually reported
   with it. All four lie between 0 (no difference between the groups) and
   1, so the effect size filter and the volcano plot work alike for each.
   The *Effect size* line of the Statistics panel, the heading of the
   feature table, the results table and the axis of the volcano plot name
   the measure in use.

   .. list-table::
      :header-rows: 1
      :widths: 26 22 52

      * - Test
        - Effect size
        - What it is
      * - ANOVA, Welch's ANOVA
        - Eta-squared (η²)
        - The share of the variation in the feature's proportion that is
          explained by which group a sample belongs to: 1 when all
          variation is between groups, none within them. Values above
          about 0.14 are often called large.
      * - Kruskal-Wallis H test
        - Eta-squared (H), η²(H)
        - Eta-squared based on the H statistic, (H − k + 1) / (n − k) for
          n samples in k groups: the share of the variation in the *ranks*
          that the groups explain. Read as eta-squared (0.06 moderate,
          0.14 large). It is 0 when H is below the value expected by
          chance. As ``rstatix::kruskal_effsize`` in R.
      * - Friedman test
        - Kendall's W
        - Kendall's coefficient of concordance, χ² / (n (k − 1)) for n
          subjects in k groups: how consistently the subjects rank the
          groups, 1 when every subject ranks them in the same order.
          About 0.3 is called moderate and 0.5 large. As
          ``rstatix::friedman_effsize``.
      * - Chi-square test (presence/absence)
        - Cramér's V
        - The strength of the association between group and presence,
          √(χ² / n) for n samples: 1 when the feature is found in every
          sample of some groups and in none of the others. About 0.3 is
          called moderate and 0.5 large. As ``DescTools::CramerV``.

   Eta-squared describes the proportions themselves; the other three come
   from the statistic of the test, so they describe what the test
   compared (ranks, or presence) and are computed from the values it ran
   on. An effect size is undefined when there is nothing to compare: the
   feature has the same proportion in every sample, a group has no
   samples, or the test could not be run. Tables then show *nan*, an
   effect-size filter removes the feature, and plots leave it out. (STAMP
   2 reported eta-squared whatever the test, and wrote −1 where it was
   undefined, which looked like a value.) A test adjusted for covariates
   reports **partial eta-squared** instead (see `Adjusting for other
   variables`_).

Correlation coefficient (correlation)
   *r* or *rho*, from −1 to 1; see `Correlation`_.

Confidence intervals
^^^^^^^^^^^^^^^^^^^^

A **95% confidence interval** is a range of plausible values for the true
effect size: computed the same way in many repeated studies, 95% of such
intervals would contain the true value. Its width shows how precisely the
data pin the effect down.

* As a rule of thumb for an uncorrected 95% interval, a **difference**
  interval that does not include **zero** means the difference is
  significant at the 5% level, and one that crosses zero means it is not;
  for a **ratio**, the corresponding value is **one**. Interval and p-value
  can occasionally disagree when they come from different methods (for
  example, a rank or presence test paired with a bootstrap interval, or a
  CLR p-value paired with a proportion interval) or after multiple-test
  correction.
* A narrow interval far from zero is a large, well-supported difference.
  A wide interval that only just misses zero is a difference whose size is
  very uncertain: it may be large or tiny.

*Coverage* in the statistics panel sets the confidence level (0.95 for 95%).

One-sided and two-sided tests
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

A **two-sided** test asks whether the feature differs in either direction.
A **one-sided** test for two groups asks only whether the feature is larger
(or more prevalent) in the first group, except for sparse features in
White's test; for two samples (matching STAMP 2) and sparse features in
White's test, it reports the smaller tail in the observed direction. A
one-sided test has more power in the direction it looks, but none in the
other, and it is only valid if the direction was chosen before the data
were seen. When in doubt, use two-sided tests.

Resampling and the random seed
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Several methods (bootstrap and permutation tests, White's test, bootstrap
confidence intervals, rarefying to the smallest sample and the community
tests) work by reshuffling or resampling the data (by default 1,000
replicates for feature tests and bootstrap intervals, and 999 permutations
for community tests). Their results vary slightly with the random numbers
drawn. STAMP uses a fixed **random seed** (1 by default; Settings >
Preferences), so the same data give the same results every time; changing
the seed shows how much the results depend on chance.

These methods share their work among the processor's cores. Each feature,
and each permutation, draws its random numbers from a stream of its own,
derived from the seed, so the results are the same on any computer and with
any number of threads (Settings > Preferences > Threads, or ``--threads`` on
the command line).

The bootstrap interval of the difference in mean proportions (*DP:
bootstrap*, used by the Mann-Whitney, Wilcoxon, McNemar, presence and
White's tests) is the percentile interval of 1,000 bootstrap samples, each
group's samples (or the pairs) drawn with replacement. Only the values that
are not zero add to a mean, and most values of a large profile are zero, so
STAMP draws how many of a bootstrap sample's draws land on a value that is
not zero (a binomial draw) and then which of those values they are. This
gives each bootstrap mean exactly the distribution of drawing from every
value, with far fewer random numbers.

A resampling p-value can only be as fine as the number of replicates
allows. With 999 permutations, the community tests cannot report a p-value
below 0.001, and a p-value of 0.001 then means "0.001 or less"; the
two-sample bootstrap and permutation tests report 0 when no replicate was
as extreme as the data, which likewise means "less than about one in the
number of replicates". Use more replicates if a finer value matters.

.. _multiple-testing:

Testing many features: multiple test correction
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

A profile may have hundreds of features. If none truly differed, testing
500 of them at p < 0.05 would still find about 25 "significant" features by
chance alone. A **multiple test correction** adjusts the p-values to allow
for the number of tests. STAMP offers two kinds.

**Family-wise error rate (FWER) corrections** keep the chance of even *one*
false positive among all features below 5%. They are strict, and suit
studies where a single false claim is costly, or where few features are
tested.

* **Bonferroni**: multiplies each p-value by the number of features. Simple
  and very conservative.
* **Holm-Bonferroni**: a step-wise version of Bonferroni that is never less
  powerful and controls the same error. Prefer it to Bonferroni.
* **Sidak**: slightly less conservative than Bonferroni when the tests are
  independent.

**False discovery rate (FDR) corrections** control the expected *share* of
false positives among the features called significant. A cut-off of 0.05
means that, on average, about 5% of the features kept are false
discoveries. This is the usual choice for exploratory studies of many
features, where some false leads are acceptable if most findings are real.
The corrected values are called **q-values** (see :ref:`how plots name
p-values <p-value-labels>`).

* **Benjamini-Hochberg FDR**: the standard method.
* **Storey FDR**: estimates the proportion of features that truly do not
  differ (*pi_0*, shown under *Correction info*) and uses it to gain power.
  When many features really differ, it finds more of them than
  Benjamini-Hochberg. The estimate is the share of p-values at or above a
  cut-off (*lambda*), divided by 1 − *lambda* (and capped at 1), so it
  needs many features with a flat run of high
  p-values; with a few dozen features it rests on a handful of p-values
  and can be far too low, which makes every q-value too small. STAMP uses
  the estimate only when its standard error is at most a quarter of it
  (roughly, when 16 or more p-values lie above *lambda*) and some p-value
  reaches 0.95, as R's *qvalue* requires. Otherwise it takes *pi_0* = 1,
  which gives the Benjamini-Hochberg q-values, and says so under the
  correction. *Correction info* shows the estimate, *lambda*, how many
  p-values lie above it, the standard error and the *pi_0* used. The
  estimate and *lambda* are those of R's *qvalue*
  (``pi0est(p, pi0.method = "bootstrap")``), and do not depend on the
  random seed.

.. tip::

   * With **No correction**, treat significant features as hypotheses to
     check, not findings.
   * If nothing survives a correction, the study may simply lack the samples
     to detect differences of the size present. The effect sizes and
     confidence intervals still describe what the data show.
   * The **p-value histogram** shows whether there is anything to find: see
     :ref:`plot-p-value-histogram`.

Two samples
-----------

With one sample on each side, each feature is summarised by four counts:
its sequences in each sample, and the other sequences of each sample. The
tests ask whether the feature's share differs between the two samples more
than random sampling of sequences would explain.

.. important::

   These tests treat each **sequence** as an independent observation. They
   can show that two *samples* differ, but not that the environments or
   treatments they came from differ: a second sample from the same site
   would also differ from the first. To compare conditions, sequence
   replicate samples and use :ref:`two-group tests <stats-two-groups>`.

Statistical tests
^^^^^^^^^^^^^^^^^

The list of tests starts with the two to choose from:

G-test (w/ Yates') + Fisher's
   Uses Fisher's exact test when any of the four counts is below 20, and the
   G-test with Yates' correction otherwise. This is the window's default
   (the command line defaults to Fisher's exact test with the
   Newcombe-Wilson interval): exact where it matters, fast where it does
   not. Two-sided only, since the G-test has no one-sided p-value; for a
   one-sided test use Fisher's.

Fisher's exact test
   Computes the p-value exactly, from all ways the sequences could be split
   between the samples. Valid for any counts, including very small ones.
   Fractional counts are rounded to whole numbers. Fast even for counts in
   the millions.

Below a line come the other tests:

G-test, G-test (w/ Yates')
   A test of a 2×2 table based on the likelihood ratio, using an
   approximation that is accurate when every count is large (as a rule of
   thumb, at least 5 to 20). Yates' correction makes the approximation more
   cautious for smaller counts: each count is moved half a sequence towards
   the count expected if the samples did not differ, but never past it, so
   two samples whose counts are within half a sequence of those expected
   give p = 1 (as R's ``chisq.test`` does). Two-sided only.

Chi-square test, Chi-square test (w/ Yates')
   The classic test of a 2×2 table, with the same kind of approximation as
   the G-test, and very similar results. Two-sided only.

Difference in proportions
   (STAMP 2's "Difference between proportions".) A z-test on the difference between the two proportions, using the
   pooled proportion. Its two-sided p-value is that of the chi-square test
   (without Yates' correction); it also gives a one-sided p-value.

Hypergeometric
   The one-sided Fisher's exact test; its two-sided p-value is twice the
   smaller tail, at most 1. Close to Fisher's test. As for Fisher's test,
   fractional counts are rounded to whole numbers.

Bootstrap, Permutation
   Resampling tests. Both simulate many pairs of samples in which the
   feature has the same proportion, and ask how often a difference as large
   as the observed one arises. The **bootstrap** draws each simulated
   sample's sequences from the pooled proportion; the **permutation** test
   reshuffles the pooled sequences between the two samples. They need no
   approximation but take longer, and their p-values are limited by the
   number of replicates. Sequences are drawn whole, so fractional counts
   are rounded to whole numbers, as for Fisher's test.

.. note::

   The tests below the line are kept for compatibility with STAMP 2, so
   that analyses made with it can be repeated, and scripts that use them
   keep working. None gives anything the first two do not:

   - The **chi-square** and **G-tests** approximate what Fisher's exact test
     computes exactly; they agree with it for abundant features and are
     less reliable for rare ones, which is where the default switches to
     Fisher's test.
   - The **difference in proportions** gives the chi-square test's
     p-value.
   - The **permutation** test keeps the totals of both samples and of the
     feature fixed, as Fisher's test does, so it estimates Fisher's p-value
     by resampling: the same answer with random error, more slowly, and
     never below about one in the number of replicates. After correction
     for testing hundreds of features, that limit can hide real
     differences. The **bootstrap** does not keep the totals fixed, but has
     the same limit.

.. tip::

   Fisher's exact test or the default G-test + Fisher's are good choices for
   almost every data set. The approximate tests give nearly the same
   answers for abundant features and differ mainly for rare ones, where the
   exact test is the one to trust.

Confidence intervals
^^^^^^^^^^^^^^^^^^^^

The *Confidence interval* method sets both the effect size and how its interval is
calculated. The name says which effect size: **DP** (difference between
proportions), **RP** (ratio of proportions) or **OR** (odds ratio).

DP: Asymptotic
   The textbook interval (difference ± 1.96 standard errors at 95%
   coverage; DP intervals are clamped to [−100%, 100%]). Too narrow when
   counts are small.

DP: Asymptotic-CC
   The same with a continuity correction, which widens it slightly for
   small counts. The window's default for two samples, as in STAMP 2.

DP: Newcombe-Wilson
   Built from the Wilson interval of each proportion. Reliable even for
   small counts and proportions near zero; the best general choice (and the
   command line's default).

RP: Asymptotic
   Interval for the ratio of proportions, computed on the log scale (with a
   0.5 pseudocount added where a count is zero).

OR: Haldane adjustment
   Interval for the odds ratio, computed on the log scale. When any count
   is zero, a small amount (the pseudocount) is added to every count
   (Haldane's adjustment) so that the ratio stays finite.

.. _stats-two-groups:

Two groups
----------

With several samples in each group, each feature is summarised by its
proportion in every sample, and the tests ask whether the groups differ
more than the samples within each group differ from one another. This is
what most studies need: the replicates show how much a feature varies
naturally, and a difference between groups must stand out from that.

The effect size is the **difference between the mean proportions** of the
two groups (or the adjusted odds ratio for Firth's logistic regression);
the ratio of proportions is also available for effect-size filtering.

Statistical tests
^^^^^^^^^^^^^^^^^

Welch's t-test
   Compares the group means, allowing each group its own variance. It is
   reliable even when the groups differ in size and spread, and is STAMP's
   default. Its interval (*DP: Welch's inverted*) is the matching interval
   for the difference in means.

t-test (equal variance)
   Student's t-test, which assumes the two groups vary equally. When that is
   not true, especially with groups of different sizes, its p-values can be
   misleading. Welch's test is almost always the safer choice.

White's non-parametric t-test
   A permutation test on the t statistic (White et al. 2009, *PLoS Comput
   Biol* 5:e1000352): the samples are shuffled between the groups many times
   to see how often a t statistic as large as the observed one arises. It
   makes no assumption about the shape of the data and suits small groups.
   For sparse features (fewer total sequences than samples in both groups),
   it pools the counts of each group, uses Fisher's exact test, and reports
   the difference of pooled proportions with the asymptotic-CC interval;
   all other features use the bootstrap interval.

   The method is that of the authors' R code (Metastats). The t statistic
   is Welch's; when either group has fewer than 8 samples, the shuffled
   statistics of all features that are not sparse are pooled into one null
   distribution, otherwise each feature has its own and its p-value is
   (more extreme + 1) / (permutations + 1). Each group needs at least two
   samples. The results are tested against R: the statistic against
   ``t.test``, the p-values against the exact permutation p-values found
   by trying every division of the samples into the two groups, and sparse
   features against ``fisher.test``. Three details differ from Metastats: a
   pooled p-value is divided by the number of pooled statistics (Metastats
   divides by one feature's worth more, which makes its pooled p-values too
   small); a feature with the same proportion in every sample (such as a
   class that is all of its phylum) shows no difference and gets a
   two-sided p-value of 1 and a one-sided one of 0.5 (Metastats and STAMP
   2 gave it p = 0, or 1/(permutations + 1), with groups of 8 or more, and
   with smaller groups the share of the other features' shuffled statistics
   above zero, 0 if every feature is constant); and STAMP also gives a
   one-sided p-value.

Mann-Whitney U test
   Also called the Wilcoxon rank-sum test. Ranks all the samples together
   and asks whether one group's samples tend to rank higher. It uses ranks
   rather than values, so a few extreme samples cannot drive the result,
   and it makes no assumption about the shape of the data. The p-value is
   exact when either group has at most 8 samples and there are no ties, and
   from the normal approximation otherwise. The interval for the difference
   in means comes from the bootstrap.

Paired t-test
   For paired samples (see :ref:`paired-tests`): tests whether the mean of
   the differences within pairs is zero.

Wilcoxon signed-rank test
   The rank-based version of the paired t-test: tests whether the
   differences within pairs tend to be positive or negative. Robust to
   extreme pairs. The p-value is exact for up to 50 non-zero pairs and from
   the normal approximation otherwise. Its interval comes from the
   bootstrap.

Fisher's exact test (presence/absence)
   Asks a different question from the tests above: not whether a feature
   is more *abundant* in one group, but whether it is *found* in more of
   that group's samples. Each sample counts as having the feature (any
   sequences at all) or not, and the test compares the two groups' shares
   of samples that have it. It is exact for any number of samples. Use it
   for features that are absent from many samples, where a difference in
   mean proportion says little. The effect size and its interval remain
   the difference in mean proportions (from the bootstrap), since the test
   itself measures no size; the **prevalence-abundance plot** shows the
   shares themselves.

McNemar's test (presence/absence)
   The same question for paired samples (see :ref:`paired-tests`): among
   the pairs in which only one of the two samples has the feature, is it
   more often the sample of one group? Pairs in which both or neither have
   it say nothing. The exact form of the test is used.

.. tip::

   * **Do the t-tests need normally distributed data?** Less than often
     thought. With about ten or more samples per group, the t-tests work
     well even for skewed data. With fewer, or with a few very extreme
     samples, compare with the Mann-Whitney U test or White's test: if they
     agree, the conclusion is robust.
   * **Rank tests with very small groups** cannot reach small p-values: with
     three samples in each group, the smallest two-sided Mann-Whitney
     p-value is 0.1, however large the difference.
   * A feature found in only one or two samples of a group can produce a
     "significant" mean difference that rests on those samples. Check the
     **box plot** or **bar plot** of any feature you plan to report.

.. _clr:

Centred log-ratio transform
^^^^^^^^^^^^^^^^^^^^^^^^^^^

Proportions always add up to 100%. If one feature blooms, every other
feature's *proportion* falls, even if its actual abundance did not change.
Data of this kind are called **compositional**, and they can make features
appear to differ when they do not.

The **centred log-ratio** (CLR) transform replaces each proportion by the
logarithm of the feature's abundance relative to the geometric mean of all
features in that sample. Ratios between features do not depend on the rest
of the sample, so a bloom of one feature no longer drags the others down.
With *Transform* set to *Centred log-ratio*, the p-values of the two-group
and multiple-group tests are computed on CLR values; effect sizes,
confidence intervals and plots stay in proportions, which are easier to
read. (The effect sizes that are computed from the statistic of the test,
eta-squared (H) and Kendall's W, follow the test.) It does not apply to
White's non-parametric t-test or to presence/absence tests. Zeros are
replaced multiplicatively by 1/*n*\ :sup:`2` (where *n* is the number of
features) before the logarithm is taken.

.. tip::

   Try both. Features significant on both scales are the most robust
   findings. A feature significant only on proportions may be riding on a
   large change in some other feature.

Multiple groups
---------------

Statistical tests
^^^^^^^^^^^^^^^^^

ANOVA
   One-way analysis of variance: do the group means differ by more than the
   variation within groups would explain? The multiple-group equivalent of
   the t-test, and STAMP's default. It assumes the groups are about equally
   spread out (see `Equal spread`_).

Welch's ANOVA
   Welch's (1951) analysis of variance: like ANOVA, but each group is
   weighted by how closely its samples agree (its size over its variance),
   so the groups need not be equally spread out. The multiple-group
   equivalent of Welch's t-test (with two groups it gives exactly the same
   p-value), and the overall test that belongs with the Games-Howell
   post-hoc test. Prefer it to ANOVA when the groups differ in size or in
   spread; with equal groups it loses little. The p-values are those of R's
   ``oneway.test(var.equal = FALSE)``. A group in which the feature has the
   same value in every sample (often: absent from all of them) has no
   variance and so infinite weight, which ``oneway.test`` cannot use; STAMP
   takes the test at its limit, comparing the other groups with that
   value, as Welch's t-test does. Constant groups with different values
   give p = 0, as for ANOVA.

Kruskal-Wallis H test
   The rank-based equivalent of ANOVA, and the multiple-group equivalent of
   the Mann-Whitney U test. Robust to skewed data and extreme samples.
   Wherever a plot writes the p-value of this test (the box and bar plots
   of a feature, the alpha diversity plot), it writes the **H** statistic
   of the test and its effect size, **eta-squared (H)**, before it (*H =
   26.050, η²(H) = 0.668*); so does the Community statistics section for
   each diversity measure. H is the statistic the p-value comes from, and
   grows with the difference between the groups' ranks. Eta-squared (H)
   is computed from it (see `Effect sizes`_), and is the number in the
   feature table.

Friedman test
   For **matched groups**: the same subjects (patients, sites) sampled once
   in every group, such as several time points. It is the rank-based test
   for this design, the multiple-group equivalent of the Wilcoxon
   signed-rank test: each subject's values are ranked across the groups,
   and the test asks whether some groups tend to rank higher. Because every
   subject is compared only with itself, differences between subjects do
   not hide a consistent change. In **Samples paired by** (the Design
   section), choose the metadata field that names the subject of each
   sample; subjects without exactly one sample in every group are left out.

Chi-square test (presence/absence)
   Asks whether a feature is *found* in the same share of the samples of
   every group, whatever its abundance where it is found: the
   multiple-group equivalent of Fisher's exact test of presence. A note
   marks features for which a group is expected to hold fewer than five
   samples with (or without) the feature, where the test's approximation is
   rough.

All of them answer only whether *some* groups differ. To find which, use a
post-hoc test.

The effect size is the one that goes with the test: **eta-squared** for
ANOVA and Welch's ANOVA, **eta-squared (H)** for the Kruskal-Wallis H test,
**Kendall's W** for the Friedman test and **Cramér's V** for the test of
presence (see `Effect sizes`_).

.. _equal-spread:

Equal spread
^^^^^^^^^^^^

ANOVA and the Tukey-Kramer test assume that the groups are about equally
spread out; when they are not, and especially when the groups also differ
in size, their p-values can be far too small or too large. Every
multiple-group analysis therefore also runs the **Brown-Forsythe test**
(Brown and Forsythe 1974) on each feature: Levene's test of equal variances
on the distances of the values from their group's *median*, which, unlike
Levene's original test about the means, is robust to skewed data. It is an
ANOVA of those distances; the p-values are those of R's
``car::leveneTest`` or ``DescTools::LeveneTest`` with their default
``center = median``. It is computed on the values the main test sees (the
centred log-ratios, if that transform is chosen), and needs two samples in
every group.

Each feature's p-value is in the last column of the results table,
**Equal spread p-value (Brown-Forsythe)**, uncorrected. Under the
statistics a summary counts the features whose spread differs (p < 0.05):

   Brown-Forsythe test: the spread differs between the groups for 272 of
   537 features (51%; p < 0.05, 5% expected by chance).

By chance alone about 5% of the features would differ. When clearly more
do (over 10%) and the test is ANOVA, a caution suggests **Welch's ANOVA**
with the **Games-Howell** post-hoc test; the analysis wizard uses the same
rule to choose between them (see :doc:`wizard`). The check informs the
choice of test: STAMP never switches the test because of it. The test of
presence and the Friedman test do not compare spreads, and show no
summary.

**Example.** The glacier-fed stream sediments, at family level and grouped
by mountain range, differ in spread for 42% of the families, and the
groups range from 2 to 37 samples: Welch's ANOVA and Games-Howell are the
better choice. The three enterotypes differ in spread for 14 of 248
genera (6%), as chance would give, and ANOVA serves.

.. _post-hoc-tests:

Post-hoc tests
^^^^^^^^^^^^^^

A post-hoc test compares every pair of groups for one feature (the one
selected in the feature table), shown in the **post-hoc plot**. Each pair
gets a difference in mean proportion, its confidence interval and a
p-value. Comparing many pairs raises the same problem as testing many
features, so most post-hoc tests widen their intervals to allow for the
number of pairs.

Tukey-Kramer
   The standard choice after ANOVA. Allows for the number of pairs while
   keeping good power. Assumes the groups vary about equally.

Games-Howell
   Like Tukey-Kramer but allows each group its own variance; the post-hoc
   counterpart of Welch's t-test, and the post-hoc test that goes with
   Welch's ANOVA (choosing Welch's ANOVA switches the post-hoc test from
   Tukey-Kramer to Games-Howell). A good choice when groups differ in size
   or spread.

Scheffé
   Very conservative: valid for any comparison of groups, not only pairs,
   so it is less likely than the others to call a pair different.

Welch's (uncorrected)
   A Welch's t-test for each pair, *without* allowing for the number of
   pairs. More pairs will look significant, so treat its results as
   exploratory.

Dunn's test (Bonferroni)
   The rank-based post-hoc test that goes with the Kruskal-Wallis H test. Its
   p-values are multiplied by the number of pairs. It tests ranks, so its
   interval for the difference in means is Welch's interval at the
   correspondingly stricter confidence level.

Wilcoxon signed-rank (Holm)
   The post-hoc test for matched groups, which goes with the Friedman test
   (and is the only one offered with it): a Wilcoxon signed-rank test for
   each pair of groups, with p-values corrected for the number of pairs by
   Holm's method. Its interval is that of the paired t-test at the
   Bonferroni-adjusted confidence level.

.. figure:: images/mg_post_hoc.png
   :width: 100%

   Post-hoc plot of *Prevotella* in the three enterotypes (Games-Howell).

**Example.** In the figure above, the interval for *Enterotype 1 :
Enterotype 2* lies entirely below zero (p = 0.017): *Prevotella* is about
22 percentage points less abundant in Enterotype 1. *Enterotype 2 :
Enterotype 3* lies entirely above zero (p = 0.019). The interval for
*Enterotype 1 : Enterotype 3* crosses zero (p = 0.351): these two
enterotypes cannot be told apart by *Prevotella*. Note how wide the first
two intervals are (from about 5 to 38 points): the difference is clearly
real, but its size is uncertain with this few samples.

.. tip::

   Use the post-hoc test that matches the main test: Tukey-Kramer or
   Games-Howell after ANOVA, Games-Howell after Welch's ANOVA, Dunn's test
   after the Kruskal-Wallis H test, the Wilcoxon signed-rank test after
   Friedman. Look at the post-hoc plot only for features the main test
   found significant.

Correlation
-----------

The correlation analysis asks, for each feature, whether its proportion
rises or falls with a number known for each sample (pH, temperature, age).

Pearson correlation (*r*)
   Measures how well a **straight line** describes the relationship. It is
   sensitive to a few extreme samples, which can create or hide a
   correlation.

Spearman rank correlation (*rho*)
   Pearson's correlation of the **ranks**: measures whether the feature
   tends to increase (or decrease) with the number, in a straight line or
   not. Robust to extreme values; STAMP's default.

The coefficient runs from −1 (the feature falls as the number rises) through
0 (no relationship) to +1 (it rises with the number). As a rough guide,
values beyond ±0.3 are moderate and beyond ±0.5 strong. The p-value tests
whether the coefficient differs from zero.

.. tip::

   * Look at the **correlation scatter plot** of any feature you report: a
     single outlying sample, or two clusters of samples, can produce a
     strong correlation.
   * A correlation does not show that the number *causes* the change.
     Samples with a high pH may also differ in temperature, depth or site.
   * Because proportions add up to 100%, a feature that rises strongly with
     a variable makes the others appear to fall (see :ref:`clr` for the
     compositional issue; STAMP offers the CLR *Transform* for group and
     co-occurrence analyses, not for correlation with a metadata field).

.. _co-occurrence:

Correlations between features (co-occurrence)
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

The :ref:`co-occurrence heatmap <plot-co-occurrence>` and ``stamp-cli
co-occurrence`` correlate features with each other across samples, with the
same Pearson and Spearman coefficients and p-values as above (computed as in
SciPy's ``pearsonr`` and ``spearmanr``, against which they are tested). The
q-values are Benjamini-Hochberg over the n(n − 1)/2 pairs of the n features
shown (or over the correlations of one feature with all others).

.. warning::

   Correlations between **proportions** are compositionally biased. Since
   the proportions of a sample add up to 100%, a rise in one feature forces
   the others down, so that unrelated features appear negatively correlated
   and the correlations of a dominant feature say little about it. The bias
   is worst with few features or a few dominant ones. Correlating **centred
   log-ratios** (see :ref:`clr`) removes the constraint; the CLR is taken
   over all the features of the profile level in each sample, zeros
   replaced by a small value as described there, before the chosen features
   are correlated (a parent level does not change it). Even so:

   * many zeros make correlations unreliable: a feature absent from most
     samples correlates with others mostly through being absent together
     (leave out rare features with a minimum prevalence);
   * samples from different environments create correlations between the
     features typical of each environment; correlate within one group to
     look for associations within an environment;
   * with many samples, even very weak correlations are significant: judge
     the coefficient, not only the q-value;
   * a correlation is not an interaction between the features.

.. _adjusting:

Adjusting for other variables
-----------------------------

A difference between two groups is not always a difference *caused* by the
groups. If the patients are older than the controls, take a drug the
controls do not, or were sampled at another site, a feature can differ
between the groups because of age, drug or site. Such a variable is called a
**confounder** (or **covariate**). Choosing it in *Adjust for* (in the
Design section of the Statistics panel) asks a narrower question: do the groups
differ once the other variable is taken into account? For a correlation, the
question is whether the feature follows the number among samples with the
same values of the other variables.

*Adjust for* takes any number of metadata fields. A field that holds
numbers (age, pH) is a **numeric** covariate; any other field (sex, site, a
yes/no medication column) is **categorical**. A field holds numbers if at
least three of its values are numbers and they make up at least 90% of the
values given, so that an occasional "unknown" does not turn a column of
measurements into categories. Samples with no value for one of the chosen
fields are left out of the analysis, and the Statistics panel says how many
of the samples compared those are: a sample has no value if its cell is
empty or reads NA, N/A, NaN, null or none, or, in a numeric field, is not a
number. A numeric covariate is centred and scaled before the models are
fitted, which changes no test and makes the fits independent of its units
(a year or a date written as a number is as good as an age).

With fields chosen, the test list offers only the tests that have an
adjusted form, each under the name of the method that then runs: the
t-test is listed as *Linear model*, Fisher's exact test as *Logistic
regression (Firth)*, and the Mann-Whitney U test as *Stratified Wilcoxon
test* for one categorical field or *Ordinal regression* for a numeric field
or several fields, so choosing a numeric field changes the name of a rank
test. If the test chosen has no adjusted form, choosing a field switches to
the nearest one that has: Welch's and White's t-tests and Welch's ANOVA to
the linear model, and Spearman's correlation to the partial correlation.
A paired design cannot be adjusted: while a field is chosen in *Samples
paired by*, *Adjust for* is greyed out, and the other way round (pairing
already removes whatever stays the same within a subject). Clearing
*Adjust for* brings the other tests back. The results name the test as it
ran, for example *Ordinal regression, adjusted for Age, Sex*.

.. list-table::
   :header-rows: 1
   :widths: 30 35 35

   * - Test
     - Adjusted form (its name in the test list)
     - Effect size
   * - t-test (equal variance), ANOVA, Pearson correlation
     - Linear model; for a correlation, Partial correlation (Pearson)
     - Adjusted difference in mean proportions; partial eta-squared;
       partial correlation
   * - Fisher's exact test, chi-square test (presence/absence)
     - Logistic regression (Firth)
     - Adjusted odds ratio (two groups); partial eta-squared
   * - Mann-Whitney U test, Kruskal-Wallis H test
     - Stratified Wilcoxon test or Stratified Kruskal-Wallis H test (one
       categorical field); Ordinal regression (a numeric field, or several)
     - Adjusted difference in mean proportions (from the linear model);
       partial eta-squared

Welch's t-test, White's test, the paired tests, Welch's ANOVA, the Friedman
test and Spearman's correlation have no adjusted form.

Linear model
   The proportion of the feature is described as a sum of an effect of the
   groups and an effect of each covariate (a straight line for a numeric
   one, a shift for each category of a categorical one), fitted by least
   squares. The p-value tests the effect of the groups. With two groups the
   effect size is the **adjusted difference in mean proportions**, with its
   confidence interval: the difference that remains between samples alike
   in the covariates. With more groups it is **partial eta-squared**, the
   share of the variation the covariates leave that the groups explain. In
   correlation mode it is the **partial correlation**, the correlation of
   the feature and the number once both are adjusted for the covariates.
   Without covariates the linear model *is* the t-test, ANOVA or Pearson
   correlation, with the same p-values and intervals. The centred log-ratio
   transform, if chosen, is applied before the test, and the effect size
   stays in proportions (see :ref:`clr`).

Logistic regression
   Models the chance that the feature is present in a sample. The p-value
   is that of the likelihood-ratio test of the groups, and with two groups
   the effect size is the **adjusted odds ratio**: how many times greater
   the odds of finding the feature are in the first group than in the
   second, with its confidence interval (from the profile likelihood). A
   feature found in every sample of one group would have an infinite odds
   ratio in ordinary logistic regression; STAMP uses **Firth's penalised
   likelihood** (Firth 1993, *Biometrika* 80:27–38), which keeps it finite,
   as R's ``logistf`` package does. The extended error bar plot shows odds
   ratios as it shows the ratios of two-sample analyses, and the volcano
   plot their base-2 logarithm. A feature present in every sample, or in
   none, cannot be tested and has a p-value of 1.

Stratified rank tests
   For **one categorical covariate**, the Mann-Whitney and Kruskal-Wallis
   tests become their **stratified** forms: the samples are ranked as
   before, but the ranks of the groups are compared only within each
   category of the covariate (each site, say), so a site with more
   patients and a higher abundance does not make the patients look
   different. STAMP computes them as R's ``coin`` package does
   (``wilcox_test(y ~ group | site)``), with p-values from the normal or
   chi-square approximation.

Ordinal regression
   For a **numeric covariate**, or more than one, the rank tests become a
   **proportional-odds (ordinal) regression**, which treats the values of a
   feature as ordered categories, so that, as for a rank test, only their
   order counts. It is tested by the likelihood-ratio test, and fitted
   anew for each feature, which takes longer than the other tests on large
   data sets. A feature whose values in one group all lie at or below those
   of the other (most often one absent from a group) has no finite
   coefficient; the test statistic is then that of the limit the likelihood
   approaches, as R's ``ordinal::clm`` reports it, so that the clearest
   differences are not lost.

Both rank-based forms report, as their effect size, the adjusted
difference in mean proportions (two groups) or partial eta-squared
(multiple groups) from the linear model with the same covariates; the
centred log-ratio transform applies to them too.

Wirbel et al. (2024, *Genome Biology* 25:247) found that linear models and
the stratified Wilcoxon test, adjusted for a confounder, kept the false
discovery rate under control in realistic simulations where unadjusted tests
did not. Pelto et al. (2025, *Briefings in Bioinformatics* 26:bbaf130)
found that the linear model (t-test), the Wilcoxon test or ordinal
regression, and logistic regression of presence and absence gave among the
most replicable results of the methods they compared.

.. tip::

   * Adjust only for variables that could affect the microbes *and* differ
     between the groups. A variable that is a consequence of the groups
     (a symptom of the disease being studied) should not be adjusted for.
   * A numeric covariate is adjusted for in a straight line. A strongly
     curved relationship (with age, say) is better adjusted for as age
     classes, in a categorical field.
   * Each covariate uses up information. With few samples, adjust for one
     or two variables, not many.
   * Only the main test is adjusted. The post-hoc tests, the box and bar
     plots, and the effect-size filters show the proportions as they are.
   * The community analysis follows *Adjust for* too: the diversity tests
     take their adjusted forms (the rank test a stratified test or ordinal
     regression, the t-test, ANOVA and Welch's tests the linear model, a
     correlation the partial correlation), and a multi-factor PERMANOVA tests
     the groups given the covariates (see :ref:`multi-factor PERMANOVA <multi-factor-permanova>`).

Whole communities
-----------------

The tests above look at one feature at a time. The following describe or
compare whole communities. Their results are shown in the plots listed
under *Community tests* in the plot selector (see :doc:`plots`, and
:ref:`plot-rarefaction` for rarefaction curves).
They are given the same profiles as the tests of features, so the
*Unclassified* choice applies to them too (see :doc:`input_files`, which
also says how distances and alpha diversity treat unclassified sequences
that are used only for calculating proportions).

Making samples comparable
^^^^^^^^^^^^^^^^^^^^^^^^^

Samples sequenced more deeply reveal more features. The community analyses
offer two ways of dealing with this (*Samples* in the *Community
statistics* section of the Statistics panel):

* **Proportions**: use each feature's share of its sample. Suits distances
  between samples.
* **Rarefy to the smallest sample**: randomly subsample every sample down to
  the number of sequences of the smallest one. Needed for counting
  features (observed features, Chao1) fairly, since otherwise deeper
  samples look richer. It discards data, so a sample far smaller than the
  others is better removed than allowed to set the depth for all. A sample
  with no sequences at all has nothing to draw: it does not set the depth,
  and stays empty, as it is in proportions; the note on the depth says how
  many there are (*Samples rarefied to 296 sequences (3 with none left
  empty)*). The
  sequences are drawn without replacement, as if one at a time, but
  computed feature by feature (how many of the sequences still to draw
  come from each feature, a hypergeometric draw), so samples of millions
  of sequences take a moment. The draw follows the random seed
  (Settings > Preferences, or ``--seed``), so the same seed gives the
  same rarefied samples.

Alpha diversity: diversity within a sample
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Observed features
   The number of features present. Depends strongly on sequencing depth;
   rarefy first.

Chao1 estimate
   An estimate of the true number of features, including those not yet
   seen, from how many features were seen once or twice. Needs counts.

Shannon index
   Combines richness and evenness: higher when there are more features and
   their abundances are more even. Uses natural logarithms.

Simpson index
   The chance that two sequences drawn at random belong to different
   features (0 to 1). Mostly reflects the dominant features: a community
   dominated by one feature has a value near 0.

The community analysis tests every measure (see `Community tests`_): between
groups with the **diversity test** of the Community statistics section, the
Mann-Whitney U test (two groups) or the Kruskal-Wallis H test by default, or
the t-test, ANOVA or Welch's tests; within subjects when the samples are
paired (see :ref:`paired-community-tests`); against a numeric field with
the correlation chosen for the analysis, Spearman's or Pearson's. The
Kruskal-Wallis H test of a measure is reported with its H statistic and
with eta-squared (H), the effect size computed from H (as for a feature:
see `Effect sizes`_). With more than
two groups, the Community statistics section also names the post-hoc test
that compares each pair of groups, the one that goes with the diversity
test: Dunn's test (Bonferroni) after the Kruskal-Wallis H test,
Tukey-Kramer after ANOVA, Games-Howell after Welch's ANOVA, and the
Wilcoxon signed-rank test with Holm's correction for matched groups (see
:ref:`post-hoc-tests`). The
**alpha diversity plot** shows the test of the
measure it draws, and its brackets come from that post-hoc test (see
:doc:`plots`). The test of the features chosen above
plays no part: diversity is one number for each sample, often skewed, and
needs a test of its own.

Distances between samples (beta diversity)
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

Bray-Curtis
   The share of the abundance that two samples do not have in common, from
   0 (identical) to 1 (no features shared). Dominated by the abundant
   features. The most widely used measure in community ecology.

Jaccard
   The share of features found in either sample that are found in only one.
   Ignores abundance, so rare features count as much as dominant ones: it
   asks *who* is there, not *how many*.

Sørensen
   The Sørensen (or Sørensen-Dice) dissimilarity: the number of features
   found in only one of the two samples, over the number of features of
   the one plus the number of features of the other. With *a* features
   shared and *b* and *c* found in only one sample each, it is
   (*b* + *c*) / (2\ *a* + *b* + *c*), where Jaccard is
   (*b* + *c*) / (*a* + *b* + *c*). It is Bray-Curtis of presence and
   absence, and like Jaccard it ignores abundance; a shared feature counts
   twice, so two samples are never further apart than by Jaccard. Because
   it is *J* / (2 − *J*) of the Jaccard distance *J*, the two put the
   pairs of samples in the same order: tests that use only that order
   (ANOSIM, the Mantel test with Spearman's correlation) give the same
   statistic for both, while tests and plots that use the distances
   themselves (PERMANOVA, PERMDISP, PCoA, the clustering) differ.

Aitchison
   The Euclidean distance between the CLR-transformed samples (see
   :ref:`clr`). Respects the compositional nature of the data.

Euclidean
   The straight-line distance between the proportions of two samples. A
   PCoA of it is a principal component analysis (PCA) of the proportions.
   Like Bray-Curtis, it is dominated by the most abundant features.

.. tip::

   If Bray-Curtis and Jaccard tell different stories, the groups differ in
   the abundance of common features but share the same members, or the
   other way round.

.. _community-tests:

Community tests
^^^^^^^^^^^^^^^

These tests ask whether groups of samples differ as a whole. They work on
the distances between samples and get their p-values by shuffling the
samples between groups (999 times by default). They are the **community
analysis**, which has a section of its own in the *Statistics* panel,
*Community statistics* (the
distance, how the samples are made comparable, the number of permutations
and the diversity test) and a table of its own, **View > Community**,
listing every test (see :ref:`community-analysis`). They are run for the
samples and groups of the analysis whatever plot is shown; the **ordination
plot** (PCoA or NMDS) shows them above the plot, and the distance box plot
shows PERMDISP. On the command line, ``stamp-cli community`` reports them
(see :ref:`cli-community`).

PERMANOVA
   Permutational analysis of variance (Anderson 2001): are samples more
   similar to the samples of their own group than to those of other groups?
   Its statistic, *pseudo-F*, is larger the more the groups are separated
   relative to their spread. With it STAMP gives **R²**, the share of the
   variation among the samples (the sum of squared distances) that lies
   between the groups: the size of the difference, where the p-value says
   only whether there is one. An R² of 0.27 means that the grouping
   accounts for 27% of the variation and the other 73% is among samples of
   the same group. With many samples a small R² can be highly significant.
   If the samples do not vary at all within their groups (each group a set
   of identical samples), the pseudo-F has nothing below the line and there
   is nothing to compare the groups with: STAMP does not run the test and
   says why where its result would be ("PERMANOVA cannot be run: the
   samples do not vary within groups, ..."). vegan's ``adonis2`` divides by
   rounding error there instead, giving a pseudo-F of 10\ :sup:`32` or so of
   either sign. If every group is a single sample, the groups take every
   degree of freedom the samples have and none is left to compare them
   with: STAMP does not run PERMANOVA, ANOSIM or PERMDISP and says so
   ("PERMANOVA cannot be run: each group has a single sample, ..."), as it
   does for each pair of single-sample groups among the pairwise tests
   (``adonis2`` gives the model alone, "No residual component"; ``anosim``
   stops: "there should be replicates within groups").

ANOSIM
   Analysis of similarities: compares the ranks of distances between and
   within groups. Its statistic *R* runs from about 0 (groups no more
   different than samples within them) to 1 (every sample closer to all of
   its own group than to any other). Being about ranks, it has a result
   for samples that do not vary within their groups, where PERMANOVA and
   PERMDISP cannot be run, and is run as usual.

PERMDISP
   Tests whether the groups differ in their **spread** (how variable the
   samples within each group are), not in their position: an analysis of
   variance of the distances of the samples to the centroid of their group
   (Anderson 2006), as vegan's ``betadisper`` computes them. Its p-value
   comes from shuffling the samples between the groups. When the samples of
   every group are all equally far from its centroid (groups of two
   samples, or of identical samples) the distances do not vary within the
   groups and there is nothing to compare: STAMP does not run the test and
   says why. It needs at least one group of three or more samples.

Pairwise tests
   With three or more groups, the tests above say only that *some* groups
   differ. PERMANOVA, ANOSIM and PERMDISP are then run for every two groups
   on their samples alone, and the p-values of each test are corrected for
   the number of pairs by Holm's method: the community-level counterpart of
   a post-hoc test. The ordination plot lists the pairwise PERMANOVA (or
   counts the pairs that differ, when there are many); the Community table
   lists every pair by every test. A pair of small groups cannot reach a
   small p-value (two groups of three samples allow only ten distinct
   groupings), so a pair that "does not differ" may simply have too few
   samples.

.. _multi-factor-permanova:

Multi-factor PERMANOVA
   When the analysis is adjusted for other fields (*Adjust for*, see
   :ref:`adjusting`), the community analysis adds a PERMANOVA of the group
   field and each of those fields together (McArdle and Anderson 2001),
   testing each **given the others**: whether the groups differ in
   composition beyond what age and sex, say, account for, and what share of
   the variation (R²) each field accounts for on its own. It is the test
   of vegan's ``adonis2(..., by = "margin")``: a field's statistic is what
   the model loses without it, per column, over what the whole model leaves
   per residual degree of freedom; the samples are shuffled against the
   fields as they are, every field is judged on the same permutations, and
   every eigenvalue of the distances is kept (as ``adonis2`` and ``dbrda``
   do), so with no other field it is exactly the PERMANOVA above. Its
   statistics, for the data and for given permutations, are those of vegan
   2.7. A field partly nested in another (each company sampling one or two
   of the environments) is tested on the columns it still adds. The
   PERMANOVA, ANOSIM and PERMDISP of the groups alone are still reported,
   unadjusted. In a correlation analysis the numeric field takes the place
   of the groups. When the fields account for all the variation (the
   samples of each group identical once pH is taken into account, say),
   nothing is left below the line of the pseudo-F and nothing to test the
   fields against: STAMP does not run the test and says why ("PERMANOVA
   cannot be run: the samples do not vary within groups once pH is taken
   into account, ..."), where vegan's ``adonis2`` gives a pseudo-F of
   rounding error, of either sign. When the fields take every degree of
   freedom the samples have (one for each numeric field and one for each
   category but the first, against one fewer than the samples: a group
   field of two groups and two numeric fields for four samples, say), the
   design is saturated and nothing is left to test the fields against;
   STAMP says so, with the numbers ("PERMANOVA cannot be run: with 4
   samples, Site, pH and Temp leave no residual degrees of freedom to test
   them against (4 samples have 3, and they take 3: ...); at least 5
   samples are needed, or fewer variables or categories."), where
   ``adonis2`` gives the model alone ("No residual component"). A shuffle
   of the samples that the fields happen to fit exactly counts as more
   extreme than the data.
   When the fields leave little variation (a pseudo-F of 10\ :sup:`5`, say),
   shuffles that only move samples within what the fields tell apart give
   the observed pseudo-F again but for rounding, which grows with it; STAMP
   counts a shuffled pseudo-F within a billionth of the observed one (or
   within 1.5 × 10\ :sup:`-8`, if that is more) as reaching it, where
   ``adonis2``'s fixed tolerance of 1.5 × 10\ :sup:`-8` counts some such
   shuffles and not others.
   A field whose partner accounts for none of the variation on its own (a
   soil type whose samples are, on average, like the others) is tested on
   the column it adds; vegan then gives it the degrees of freedom and
   statistic of the whole model.

.. _paired-community-tests:

Paired and matched samples
   When the samples are paired (*Samples paired by*, in the Design section
   of the Statistics panel; ``--pair-field`` on the command line), every
   subject has one sample in each group, and the samples of a subject are
   more alike than those of different subjects. The community tests then
   compare within subjects, as the paired tests of features do:

   * PERMANOVA, ANOSIM and PERMDISP, of all the groups and of every pair of
     groups, shuffle the samples only **within each subject** (a
     restricted permutation, the ``strata`` of vegan's ``adonis2``). The
     statistics are the same as without pairing; what changes is what they
     are compared with, a shuffled world in which each subject still has
     one sample in each group. Differences between subjects, which unpaired
     permutations would count as noise, no longer hide a change shared by
     the subjects.
   * Each diversity measure is tested within subjects: the Wilcoxon
     signed-rank test or the paired t-test for two groups, and the
     Friedman test for three or more (which stands in for ANOVA too; the
     Community table says so).

   The results say that the samples were permuted within subjects, and for
   how many subjects. With few subjects there are few distinct shuffles (two
   groups of six pairs allow 2\ :sup:`6` = 64, of which two, the data and
   the data with every pair swapped, give the observed statistic), so the
   p-value cannot fall much below 2/64, about 0.03, however clear the
   difference. A paired design is not also adjusted for other fields, so it
   has no multi-factor PERMANOVA.

.. figure:: images/mg_pcoa.png
   :width: 90%

   PCoA of the coal seam gas samples, with the community tests above it.

**Example.** For the coal seam gas samples above, PERMANOVA (pseudo-F =
6.1, R² = 0.31, p = 0.001) and ANOSIM (R = 0.45, p = 0.001) both say that
the four sample types differ in composition, the sample type accounting for
31% of the variation among the samples. But PERMDISP is also significant
(p = 0.004): the groups differ in how variable they are. The distance box
plot (see :ref:`plot-distance-box`) shows why: the shallow cuttings are
much more alike than the samples of the other groups. PERMANOVA can be
significant because of differences in spread alone, so here part of its
result may reflect spread rather than a shift in composition. The PCoA
confirms that the groups also sit in different places.

.. tip::

   * A significant PERMANOVA with a non-significant PERMDISP is the clearest
     result: the groups differ in composition.
   * If both are significant, look at the ordination plots to judge whether
     the groups also differ in position.
   * ANOSIM is more affected by differences in spread than PERMANOVA.

.. _constrained-tests:

Constrained ordination: db-RDA and CCA
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

The community tests compare the groups of one field. A **constrained
ordination** relates the samples to several metadata fields at once,
numbers and categories alike, and says how much of the variation among the
samples each accounts for given the others: whether pH matters once
temperature is allowed for, for example. It is chosen as the method of the
ordination plot (see :ref:`plot-constrained`).

Both methods regress a description of the samples on the explanatory
variables: a number enters as itself, a field of categories as one column
for each category but the first.

db-RDA
   Distance-based redundancy analysis (Legendre and Anderson 1999; McArdle
   and Anderson 2001) regresses the principal coordinates of the distances
   (as the PCoA finds them) on the variables. As in the PCoA, the axes with
   negative eigenvalues, which a distance such as Bray-Curtis can give, are
   left out, and shares of the variation are of what is left (vegan's
   ``capscale`` does the same; its ``dbrda`` keeps them). With a single
   field of categories, the test of the model is PERMANOVA on the positive
   part of the distances, and with the Euclidean or the Aitchison distance
   exactly PERMANOVA. With Bray-Curtis its R² can therefore differ a little
   from PERMANOVA's (for the mountain ranges of the glacier example, 25%
   against 27%).

CCA
   Canonical correspondence analysis (ter Braak 1986) regresses the
   chi-square residuals of the abundances, weighting each sample by its
   total, as vegan's ``cca`` does. It suits features that rise and fall
   along a gradient; rare features have a large influence. A sample with
   nothing in any feature has no weight and no proportions, so it is left
   out of the CCA, its tests and its plot, as samples without a value for
   every variable are, and a note above the plot says how many were (vegan
   refuses the whole analysis).

R²
   The share of the total variation (for CCA, the *inertia*) that the
   variables account for together. It always grows with more variables,
   even meaningless ones, so db-RDA also gives the **adjusted R²**
   (Ezekiel's formula, :math:`1 - (1 - R^2)(n - 1)/(n - k - 1)` for *n*
   samples and *k* columns), which does not. CCA has no simple adjusted
   R² (vegan estimates one by permutation), and STAMP gives none.

Tests
   These tests belong to the ordination (the variables are its own choice),
   and are shown with it rather than in the community analysis.
   The statistic is a pseudo-F: the variation explained per column over the
   variation left per residual degree of freedom. Its p-value comes from
   shuffling the samples (999 times by default). The **model** test shuffles
   the samples against all the variables. With more than one variable,
   each is also tested **given the others** (the *marginal* test of vegan's
   ``anova(..., by = "margin")``): what the model loses without it, per
   column, over what the whole model leaves per residual degree of freedom.
   The samples are shuffled against the variables as they are (in CCA each
   sample takes its weight with it), and every variable is judged on the
   same permutations. The statistics of given permutations are those of
   vegan 2.7, and the tests use the same seed as the other permutation
   tests. A variable partly nested in another is tested on the columns it
   still adds; one that adds nothing to the others (a combination of them)
   is noted as such. A model that accounts for all the variation leaves
   nothing
   to test it against: the ordination is drawn (its variables explain
   100%), but in place of the tests the plot says why they cannot be run
   (vegan's ``anova`` declines too: "No residual component"). Ties between
   shuffled and observed statistics, and a variable whose partner explains
   nothing, are treated as in the :ref:`multi-factor PERMANOVA
   <multi-factor-permanova>`.

.. tip::

   * Correlated variables share the variation they explain: each may then
     be "not significant given the others" although together they explain a
     great deal. Look at the test of the model and at the arrows: arrows
     pointing the same way belong to correlated variables.
   * Each numeric field and each category of a field (but the first) uses
     up a degree of freedom, and the samples have one fewer than their
     number. Variables that take them all (a field with as many categories
     as samples, say) leave nothing to test them against: STAMP does not
     draw the ordination, and the plot says why and how many samples would
     do ("The db-RDA cannot be run: with 6 samples, Sample leaves no
     residual degrees of freedom to test it against ..."). vegan fits such
     a model ("overfitted with no unconstrained (residual) component"), but
     its ``anova`` declines.

Mantel test
^^^^^^^^^^^

The Mantel test (the community analysis of a correlation analysis) asks
whether samples that differ more in a number (pH, say) also differ more in
composition. It correlates the distance between every pair of samples with
the difference in the number for that pair, using the correlation chosen
for the analysis, Spearman's or Pearson's (the one that tests the
features; on the command line, ``--method``), and gets its two-sided p-value
by shuffling the samples. A positive correlation means that samples with
similar values have
similar communities. It is not adjusted for the fields of *Adjust for*; the
multi-factor PERMANOVA is (see above).

The Mantel test complements the correlation of single features: a
community may change with pH as a whole even when no single feature
correlates strongly.

.. _ancom:

ANCOM
^^^^^

ANCOM (analysis of composition of microbiomes; Mandal et al. 2015, *Microb
Ecol Health Dis* 26:27663) finds features that differ between groups while
avoiding the compositional problem described under :ref:`clr`. For every
pair of features, it tests whether the logarithm of their **ratio** differs
between the groups (with ANOVA, Welch's ANOVA or the Kruskal-Wallis H test,
correcting each feature's log-ratio p-values by Holm-Bonferroni at the
chosen significance level, 0.05 by default). A feature that truly changes
differs from most other
features, so it is counted in many significant ratios. That count is the
feature's **W**, which is at most the number of other features. Features
whose W is above a cut-off are called **different**.

STAMP follows the reference implementation of ANCOM, ANCOM 2.1, from the
group of the method's senior author (Lin and Peddada; the same rule is the
``ancom()`` function of their R package ANCOMBC, Lin and Peddada 2020,
*Nat Commun* 11:3514): a feature is different when its W is above a
share of the other features, ``W > 0.7 × (n − 1)`` for *n* features by
default. The share is the **Detection threshold**, 60%, 70%, 80% or 90% as
in ANCOM 2.1 (its ``detected_0.6`` to ``detected_0.9``); a higher share
calls fewer features different. ANCOM 2.1 reports all four and its authors
recommend 70%, which is why it is STAMP's default.

The fifth choice, **Empirical**, is the rule of scikit-bio's
``ancom`` (and so of QIIME 2's ``composition ancom``): the cut-off is chosen
from the distribution of W, at a gap between low and high values. STAMP
follows it, except that the cut-off is never zero or negative: where the
rule would choose such a cut (when the largest W is below a quarter of the
features), which calls every feature different, STAMP takes the smallest
positive cut the rule considers.

STAMP's W, and the features called different with each threshold, are
checked against scikit-bio and against the rule of ANCOM 2.1 and ANCOMBC
(see ``tests/reference``). Changing the threshold only changes the cut-off,
so it takes effect at once, without testing the log-ratios again.

**Features in few samples.** A feature found in only a few samples has
mostly replaced zeros, and its log-ratios say little. As in ANCOMBC (its
``prv_cut``), ANCOM tests only the features present (with a count above
zero) in at least a share of the samples compared, 10% by default; *n*
above is the number of features tested. The others are left out of the
table and the plot, and the summary says how many. The share can be set
from 0% (every feature is tested) to 100%. The same rule, with the same
share, is checked against ANCOMBC's definition (see ``tests/reference``).

**Large profiles.** ANCOM tests the log-ratio of every pair of features, so
its work grows with the square of the number of features, times the number
of samples. With ANOVA, STAMP tests a feature against all the others
at once from sums kept for each feature, which makes it fast; Welch's ANOVA
and the Kruskal-Wallis H test work through every pair. ANCOM runs on all the
processor's cores (see :ref:`cli-threads`), with the same result on any
number of them. A profile too large to finish in about a minute is refused
with a message saying how many features the chosen test allows (at 540
samples, about 43,000 with ANOVA, 15,000 with Welch's ANOVA and 6,800 with
the Kruskal-Wallis H test); a higher share of samples, or a higher level of
the hierarchy, brings it within reach.

ANCOM gives no p-value for a feature, only "different" or "not different".
It is conservative: features it calls different are reliable, but it may
miss some real differences, especially with few samples.

In the window, ANCOM has a table and a plot of its own, each with its test,
significance level, detection threshold and share of samples (see :ref:`ancom-analysis`); on
the command line it is ``stamp-cli ancom``. It does not use the test, correction, filters, pairing or *Adjust
for* of the analysis.

.. figure:: images/mg_ancom.png
   :width: 80%

   ANCOM plot of the coal seam gas genera across the four sample types.

**Example.** In the figure (unclassified genera kept as features), 228 of
the 631 genera are in at least 10% of the samples and are tested; 37 of
them are called different (red): their W is above 70% of the other 227
tested genera, 158.9. They sit above the dashed cut-off line and also have large effects on the
CLR scale (the x-axis). A typical ANCOM plot looks like this: most features
have a low W, and a separate cloud of features stands out at the top.

.. tip::

   If ANCOM and the per-feature tests (with the CLR transform) agree on a
   feature, it is a robust finding. A feature significant by the t-test or
   ANOVA on proportions but not by ANCOM deserves a second look.

.. _nmds-stress:

NMDS stress
^^^^^^^^^^^

Non-metric multidimensional scaling (NMDS) places samples in two dimensions
so that their order of distances is kept as well as possible. **Stress**
measures how badly the picture fits the real distances, and is shown above
the ordination plot when its method is NMDS:

=============  =========
Stress         Fit
=============  =========
below 0.05     excellent
0.05 to 0.1    good
0.1 to 0.2     fair: the broad pattern can be trusted, details less so
0.2 or more    poor: do not interpret the plot in detail
=============  =========

There is no formula for the best layout: it is found by improving a layout
step by step (the SMACOF method, keeping equal distances equal) until the
stress stops falling, and a descent can stop in a layout that is better
than every layout near it but not the best there is. So, as vegan's
``metaMDS`` does, STAMP starts from the PCoA layout and from 20 random
layouts, takes each as far as it goes (until a step lowers the stress by
less than a part in a million), and keeps the layout of lowest stress. A
random start that is clearly settling above the best so far is given up
early, and the starts end as soon as one reaches a stress of 0.0001, which
counts as a perfect layout. The starts run on several cores at once; a start
is given up only against the starts before it, so with more cores some
starts run a little longer before they are settled where they would have
stopped had the starts been made one after another, and the layout is the
same with any number of cores. The random layouts are drawn from a fixed seed,
so the same data always give the same plot; the axes are turned to the
principal axes of the layout, the first spreading the samples most. On the
command line, ``--nmds-starts N`` sets the number of random starts (``0``
for the PCoA start alone, which is much faster for hundreds of samples); in
the window it is *Number of starts* in the *Method* group of the *Plot*
panel.
