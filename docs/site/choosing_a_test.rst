Choosing a test
===============

STAMP starts every analysis with a sensible default, so a test need only be
changed for a reason. This page gives those reasons. The tests themselves
are explained in :doc:`statistics`.

The :doc:`analysis wizard <wizard>` (**Assistant > Analysis wizard**) asks the
questions of this page one at a time, shows which answers your data
support, and sets the analysis up.

Which analysis?
---------------

.. list-table::
   :header-rows: 1
   :widths: 45 25 30

   * - Your design
     - Analysis
     - Default test
   * - One sample of each condition, no replicates
     - Two samples
     - G-test (w/ Yates') + Fisher's
   * - Replicate samples of two conditions
     - Two groups
     - Welch's t-test
   * - The same subjects or sites measured twice
     - Two groups, paired test
     - Paired t-test or Wilcoxon signed-rank
   * - Three or more conditions
     - Multiple groups
     - ANOVA, Tukey-Kramer post-hoc (Welch's ANOVA, Games-Howell, if the
       groups differ in size or spread)
   * - The same subjects or sites in three or more conditions
     - Multiple groups, matched
     - Friedman test, Wilcoxon signed-rank (Holm) post-hoc
   * - A measured number (pH, age, depth)
     - Correlation
     - Spearman rank correlation
   * - Groups (or a number) that also differ in another variable: age,
       sex, site, medication
     - Two groups, Multiple groups or Correlation (unpaired) with *Adjust
       for*
     - The test's adjusted form (see `Adjusting for another variable`_)

Two samples
-----------

* Keep the default, **G-test (w/ Yates') + Fisher's**, or use **Fisher's
  exact test** throughout; both are reliable for rare and abundant
  features alike.
* For the interval, **DP: Newcombe-Wilson** is the most reliable for small
  counts; use **RP: Asymptotic** if you think in fold changes.
* Remember that with no replicates you are comparing two samples, not two
  conditions.

Two groups
----------

.. list-table::
   :header-rows: 1
   :widths: 50 50

   * - Situation
     - Suggested test
   * - Most data sets
     - **Welch's t-test** (default)
   * - Small groups (fewer than about 5 to 10 samples each), or skewed
       data with extreme samples
     - **Mann-Whitney U test** or **White's non-parametric t-test**,
       alongside Welch's test
   * - Many features that are absent from most samples
     - **White's non-parametric t-test**, which handles sparse features
       (fewer total sequences than samples in both groups) with Fisher's
       exact test
   * - Paired samples (before and after, two seasons at the same sites)
     - Choose the field that pairs them in *Samples paired by* (the Design
       section), then the **paired t-test**, or the **Wilcoxon signed-rank
       test** for small numbers of pairs or extreme values
   * - Concern that a few features dominate the composition
     - Add the **centred log-ratio** transform, or confirm with **ANCOM**
   * - The question is whether a feature is *found* in more samples of one
       group, not whether it is more abundant
     - **Fisher's exact test (presence/absence)**, or **McNemar's test
       (presence/absence)** for paired samples

Avoid the *t-test (equal variance)* unless you have a reason to assume the
groups vary equally: Welch's test is as powerful when they do and much
more reliable when they do not.

Multiple groups
---------------

* **ANOVA** with **Tukey-Kramer** for most data; **Welch's ANOVA** with
  **Games-Howell** if the groups differ in size or in spread. The
  Brown-Forsythe line under the statistics says how many features differ
  in spread (see :ref:`equal-spread`).
* **Kruskal-Wallis H test** with **Dunn's test** for small groups or skewed
  data.
* **Scheffé** if you want to be especially cautious about calling pairs
  different; **Welch's (uncorrected)** only for exploration.
* The **Friedman test** when the same subjects were sampled in every group
  (time points, treatments in turn); its post-hoc test is the Wilcoxon
  signed-rank test with Holm's correction.
* The **Chi-square test (presence/absence)** to ask whether a feature is
  found in the same share of the samples of every group.

Correlation
-----------

* **Spearman** (default) unless you expect a straight-line relationship;
  it is not thrown by a few extreme samples.
* **Pearson** when the relationship is linear and the data have no extreme
  values.
* To ask whether the community as a whole changes with the number, look at
  the Mantel test in the **Community statistics** section of the Statistics panel (and
  the **Mantel test plot**).
* To ask which features rise and fall with *each other*, use the
  **Co-occurrence heatmap**, and its scatter view to look at any one pair.

Adjusting for another variable
------------------------------

When the groups differ in something besides the condition being studied
(patients older than controls, samples from several sites or sequencing
runs), choose that metadata field in *Adjust for*, so that a difference of
age or site is not taken for a difference between the groups (see
:ref:`adjusting`). Only some tests can be adjusted, and each then runs as
another method, which the test list names in its place:

.. list-table::
   :header-rows: 1
   :widths: 50 50

   * - Situation
     - Suggested test, with *Adjust for*
   * - Most data sets
     - **t-test (equal variance)** or **ANOVA**: listed as *Linear model*,
       which reports the adjusted difference between the groups (two
       groups) or partial eta-squared (multiple groups)
   * - Small groups or extreme samples
     - **Mann-Whitney U test** or **Kruskal-Wallis H test**: listed as
       *Stratified Wilcoxon test* or *Stratified Kruskal-Wallis H test* for
       one categorical field, and as *Ordinal regression* for a numeric
       field or several
   * - Whether a feature is *found* in more samples of one group, or
       features absent from most samples
     - **Fisher's exact test** or the **Chi-square test
       (presence/absence)**: listed as *Logistic regression (Firth)*, which
       reports the adjusted odds ratio (two groups) or partial eta-squared
       (multiple groups)
   * - A measured number
     - **Pearson correlation**: listed as *Partial correlation (Pearson)*

Welch's t-test, White's test, Welch's ANOVA and Spearman's correlation have
no adjusted form: choosing a field switches the first three to the linear
model (which assumes the groups vary equally once the covariates are taken
into account) and Spearman's correlation to the partial correlation. With
few samples, adjust for one or two variables, not many.

Multiple test correction
------------------------

.. list-table::
   :header-rows: 1
   :widths: 50 50

   * - Situation
     - Suggested correction
   * - Exploratory study of many features (the usual case)
     - **Benjamini-Hochberg FDR**
   * - Many features expected to differ
     - **Storey FDR** (falls back to Benjamini-Hochberg when too few high
       p-values exist to estimate *pi_0* reliably)
   * - A few features tested, or any false positive is costly
     - **Holm-Bonferroni**
   * - A first look, generating hypotheses
     - **No correction**, with results treated as tentative

Community-level questions
-------------------------

The community tests are run for every analysis of groups or of a numeric
field, whatever plot is shown; their main results are in the **Community
statistics** section of the Statistics panel, and every test in the **Community table**
(see :ref:`community-analysis`). The plots show them. They follow the
design of the analysis: with a field in *Samples paired by* they compare
within subjects, and with fields in *Adjust for* they allow for them.

.. list-table::
   :header-rows: 1
   :widths: 50 50

   * - Question
     - Where to look
   * - Do the groups differ in composition overall?
     - PERMANOVA, ANOSIM and PERMDISP (Community statistics section); the
       **ordination plot** (PCoA, NMDS) shows them
   * - Which of three or more groups differ in composition?
     - Pairwise PERMANOVA (Community table; the **ordination plot**)
   * - Are the samples of one group more variable than another?
     - PERMDISP (Community statistics section); **Distance box plot**
   * - Do the groups differ once other fields are allowed for?
     - Multi-factor PERMANOVA, with fields in *Adjust for* (Community table)
   * - Do paired or matched samples (the same subjects in every group)
       differ in composition or diversity?
     - The same tests with a field in *Samples paired by*: permutations
       within subjects, and a paired test of diversity
   * - How much of the composition do several metadata fields explain?
     - **Ordination plot**: db-RDA or CCA, with a test of each field
   * - Do the groups differ in diversity?
     - The diversity tests (Community statistics section); **Alpha diversity plot**
   * - Does diversity change with a measured number?
     - The diversity correlations (Community statistics section, of a correlation
       analysis); **Alpha diversity scatter plot**
   * - Have the samples been sequenced deeply enough?
     - **Rarefaction curves**
   * - Does composition change with a measured number?
     - The Mantel test (Community statistics section, of a correlation analysis);
       **Mantel test plot**, and the **ordination plot** colored by the
       number
   * - Which features differ, robustly to compositional effects?
     - ANCOM; **ANCOM plot** and ANCOM table, which hold its settings

Checks before reporting a result
--------------------------------

1. **Is anything there?** Look at the :ref:`p-value histogram
   <plot-p-value-histogram>`: a peak near zero means that some features
   truly differ.
2. **Is the difference large enough to matter?** Look at the effect size and
   its confidence interval in the extended error bar plot, not just the
   p-value.
3. **Does it rest on a few samples?** Look at the box plot or bar plot of the
   feature.
4. **Does it survive correction for testing many features?** Use an FDR
   correction.
5. **Is it robust to the choice of test?** A finding that holds with Welch's
   t-test, the Mann-Whitney U test and on the CLR scale is one to trust.
