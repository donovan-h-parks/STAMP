The analysis wizard
===================

The wizard asks a few questions about what you want to know and leads to
the analysis, statistical test and plots in STAMP that answer it. It is for
anyone who is unsure which test suits their data; it chooses nothing that
cannot also be chosen by hand in the Statistics panel. Open it with **Assistant >
Analysis wizard** (Ctrl+G).

A choice that the loaded data cannot support is greyed and says why (for
example, "No metadata field holds a number"), so that the wizard also shows
what a data set would need for an analysis. A question that can never be
asked of the comparison chosen is left out: "Which features rise or fall
with the variable?" is offered only for samples along a measured variable,
"Which features differ?" only for samples or groups, and "Which features
occur together?" not for two samples.
Each choice has a small drawing of what it means and an **i** button with
a longer explanation and an example: pointing at it shows the explanation,
and clicking it shows it above the choices until closed.

.. figure:: images/gui_wizard_question.png
   :width: 100%

   The second question, for the groups of the enterotype example. One
   question is greyed: the profile holds proportions rather than counts of
   sequences.

The questions
-------------

1. **What are you comparing?**

   * *Two samples*: one sample of each condition, without replicates.
   * *Two groups*: several samples of each of two conditions.
   * *Multiple groups*: several samples of each of three or more
     conditions.
   * *Samples along a measured variable*: each sample has an associated
     measurement (pH, age, depth, dose) in the metadata.

   The **parent level** (what each feature's proportion is a proportion
   of), the **profile level** (the level of the hierarchy whose features
   are compared) and the **group field** can be changed at the top of this
   step; the groups and their sizes are listed beside them. The **i**
   beside each explains it, as the **i** on a choice does.

2. **What is your research question?**

   The questions that lead to a statistical test begin "Identify"; those
   that lead to plots alone begin "Explore".

   * *Which features differ?* Identify taxa or functions that are more
     abundant in one sample or group than in another.
   * *Which features rise or fall with the variable?* Identify features
     that become more or less abundant as the measurement increases (only
     for samples along a measured variable).
   * *Which features occur together?* Explore which features tend to be
     abundant in the same samples, and which avoid each other.
   * *Do the communities differ as a whole?* Identify whether the samples
     differ in overall composition, taking all features together.
   * *Does diversity differ?* Identify whether the samples differ in how
     many features they hold, and in how evenly abundant those features
     are.
   * *What are the samples made of?* Explore what each sample contains,
     with plots and no test.
   * *Were the samples sequenced deeply enough?* Explore whether sequencing
     the samples further would have found more features.

   Three questions about groups go on to the design (question 3), since
   their tests depend on it: which features differ, whether the communities
   differ, and whether diversity differs. So does "Which features rise or
   fall with the variable?". Only "Which features differ?" also needs
   question 4; every other question leads straight to a recommendation.

3. **Were the same subjects sampled in every group?** Different subjects in
   each group (patients and controls), or the same subjects in every group
   (before and after a treatment). The second can be chosen when a metadata
   field names the subject of each sample; the wizard finds the fields that
   do, and how many subjects each one matches.

   The answer is the design of the analysis, the **Design** section of the
   Statistics panel, which the recommendation sets (see :ref:`design`):
   *Samples paired by* for the same subjects, *Adjust for* for the third
   answer below, and neither for different subjects. The tests of features
   and the community tests both follow it, so the same answer leads to the
   paired t-test for features, to a PERMANOVA permuted within subjects for
   communities, and to a paired test of diversity.

   The third answer, *No, but another variable differs between the groups*,
   is for different subjects in groups that also differ in something else
   that affects the microbes: patients older than the controls, or lakes
   sampled by two laboratories. The test is then adjusted for that variable
   (see :ref:`adjusting`). **Adjust for**, above the next question's
   choices and again on the last page, chooses the metadata fields that
   hold it; any field but the group field can be chosen, numeric or not.
   It is the same choice as **Adjust for** in the Design section of the
   Statistics panel: the wizard opens showing the fields chosen there, and
   a change in either shows in the other at once. *None* is a valid
   choice: the analysis is then set up unadjusted (for a test of features,
   the test the same answers lead to with different subjects in each
   group; features absent from most samples, which the adjusted test
   compares by their presence, are then compared by presence too, with
   Fisher's exact test for two groups and the chi-square test for more).
   The result page says so beneath **Set up this analysis**, and *What will
   be set* lists the unadjusted test. For communities the adjusted design leads to the
   multi-factor PERMANOVA, and for diversity to the adjusted rank test.

   For samples along a measured variable there are no groups to pair, so
   the middle (same-subjects) card is greyed out and the question is only
   whether another variable should be allowed for: *No* leads to Spearman's
   rank correlation, *another variable* to the partial correlation (Pearson),
   adjusted for the fields chosen in **Adjust for** on the last page, which
   offers every metadata field but the numeric one.

4. **What kind of difference, in what kind of data?**

   * *More or less abundant: most data* (about ten or more samples in each
     group).
   * *More or less abundant: small groups or extreme samples.*
   * *More or less abundant: features absent from most samples.*
   * *Found in more samples of one group* (presence, whatever the
     abundance).
   * *A few features dominate every sample.*

   STAMP counts the samples of your smallest group (or the subjects your
   groups share) and marks one of the first two answers as **suggested**,
   with the number it is based on. You can still choose another.

   With an adjusted design, the answers lead to adjusted methods, named as
   the test list names them: a **linear model** for most data and for a
   few dominant features; for small groups or extreme samples, the
   **stratified Wilcoxon** or **stratified Kruskal-Wallis H test** when the
   field chosen is a single categorical one and **ordinal regression**
   otherwise (both are named until a field is chosen); and **logistic
   regression (Firth)** both for features found in more samples and for
   features absent from most samples, with two groups or more.

.. figure:: images/gui_wizard_data.png
   :width: 100%

   The fourth question. The smallest enterotype has two samples, so the
   rank-based tests are suggested; the test for sparse features is greyed
   because it compares two groups only.

The answers so far are listed along the top of the window; click one to
return to its question. *Back* returns to the previous question and *Start
over* to the first.

The recommendation
------------------

The last page names the recommended test (or, for a question without a
test, the plot), and gives:

* **Data used**: the data the analysis compares, each a drop-down box (or
  tick boxes) of the choices the loaded data allow: the two samples; the two
  groups and, for a paired test, the field that pairs them; the groups
  compared (at least three) and, for matched groups, the field that names
  the subjects; or the numeric field the features are correlated with.
  Each part of the page has a heading that folds it away, as the sections
  of the Statistics panel do.
  With an adjusted design, **Adjust for** chooses the fields the test is
  adjusted for. Changing it here sets the analysis up again at once, as
  **Set up this analysis** does.
  When a recommended plot shows a single feature (the bar, box, post-hoc
  and correlation scatter plots), **Feature** chooses it from every feature
  at the profile level; type in the search box at the top of its list to
  keep the features whose names contain what is typed, and press Enter to
  choose the first. The feature is selected in the Feature table too. Changing
  one changes the Statistics panel (or the selected feature) at once, and
  the recommendation follows it.
* **What will be set**: the test, the post-hoc test or diversity test, any
  transform, and the multiple test correction.
* **Why** this test suits the answers given, in a paragraph, and anything
  the analysis cannot show.
* **Plots to look at**, each with what it is for.
* **Alternatives**, and when to prefer them.
* **What to report** in a paper.

.. figure:: images/gui_wizard_result.png
   :width: 100%

   The recommendation for small groups: the Kruskal-Wallis H test with
   Dunn's test.

**Set up this analysis** chooses those settings in the Statistics panel,
runs the analysis and shows the first of the plots. The wizard stays open,
in front of the other windows, so that *Show* beside another plot can show
that plot; **Close** at its bottom closes it. **Assistant > Undo
assistant's last change** (or *Undo assistant's last change* in the status bar)
puts back the analysis and plot as they were before the wizard set them up,
including the profile level and data chosen in the wizard, as it does for an
AI assistant's changes. For a test of many
features the wizard always chooses the Benjamini-Hochberg FDR correction;
everything it sets can be changed afterwards in the Statistics panel. The
two samples, or the two groups, compared are those chosen there.

For independent multiple groups with "most data" or "a few features
dominate", the wizard chooses between ANOVA with Tukey-Kramer and Welch's
ANOVA with Games-Howell from the data. Before recommending, it runs the
Brown-Forsythe test of equal spread on every feature of the ticked groups
(on the centred log-ratios when it will apply that transform). It recommends
Welch's ANOVA if the groups differ twofold
or more in size, or if the spread of more than 10% of the features differs
(p < 0.05; about 5% would by chance), and the *Why* paragraph gives the
count and the reason either way, for example "Brown-Forsythe test: the
spread differs between the groups for 272 of 537 features (51%; p < 0.05,
5% expected by chance)." (see :ref:`equal-spread`).

The tests at a glance
---------------------

**At a glance**, at the top of the wizard, shows the same tests as one
table instead of as questions: a row for each test, under what it is for
(compare two samples, two groups, three or more groups, presence or
absence, find relationships, compare whole communities), with what it
tells you (*Use it when*: "You want to know which features differ in mean
abundance between two groups"), what it does and what it assumes of the
study and the data. The line above the table says how many samples are
loaded and, if some are switched off or left out by the sample filter, how
many take part: "Loaded: 158 samples (157 active)". The adjusted methods have rows of
their own (the linear model, the stratified rank tests and ordinal
regression, logistic regression, the partial correlation and the
multi-factor PERMANOVA), and the Mantel test is listed with the other
tests of whole communities. It suits those who already have a
test in mind and want to check that it fits, or to see what else there is.

.. figure:: images/gui_wizard_glance.png
   :width: 100%

   The start of the table for the enterotype example, with the adjusted
   methods listed after the tests they stand in for.

Each test has a small drawing of its own, put together from what the test
is for. Groups are columns of dots, two or four of them. Lines join the
samples of the same subject in a paired or matched test, and a green
outline marks the samples that differ in the other variable of an adjusted
test. Few dots with one far from the rest stand for small groups or extreme
values, and hollow dots for samples without the feature. The tests of
relationships and of whole communities show their plot in miniature.

As with the questions, a test that the loaded data cannot support is greyed
and says why. *Show* beside a test opens its recommendation, the same page
the questions lead to, from which the analysis can be set up. A test that
suits two groups or more (PERMANOVA, for example) is set up for multiple
groups if the group field has three or more groups, and otherwise for two.
**Step by step** returns to the questions.

Where each path leads
---------------------

.. list-table::
   :header-rows: 1
   :widths: 22 39 39

   * - Comparison
     - Answers
     - Recommendation
   * - Two samples
     - Which features differ?
     - G-test (w/ Yates') + Fisher's
   * -
     - What are the samples made of?
     - Composition bar plot, profile bar plot, rank-abundance, shared
       features, sequence histogram
   * -
     - Sequenced deeply enough?
     - Rarefaction curves
   * - Two groups
     - Different subjects; most data
     - Welch's t-test
   * -
     - Different subjects; small groups or extreme samples
     - Mann-Whitney U test
   * -
     - Different subjects; features absent from most samples
     - White's non-parametric t-test
   * -
     - Different subjects; found in more samples
     - Fisher's exact test (presence/absence)
   * -
     - The same subjects; most data
     - Paired t-test
   * -
     - The same subjects; small groups or extreme samples
     - Wilcoxon signed-rank test
   * -
     - The same subjects; found in more samples
     - McNemar's test (presence/absence)
   * -
     - Another variable differs; most data
     - Linear model
   * -
     - Another variable differs; small groups or extreme samples
     - Stratified Wilcoxon test (one categorical field) or ordinal
       regression
   * -
     - Another variable differs; found in more samples, or absent from most
     - Logistic regression (Firth)
   * - Multiple groups
     - Different subjects; most data
     - ANOVA with Tukey-Kramer; Welch's ANOVA with Games-Howell if the
       groups differ twofold in size, or the spread of over 10% of the
       features differs (Brown-Forsythe test)
   * -
     - Different subjects; small groups or extreme samples
     - Kruskal-Wallis H test with Dunn's test
   * -
     - Different subjects; found in more samples
     - Chi-square test (presence/absence)
   * -
     - The same subjects
     - Friedman test with Wilcoxon signed-rank (Holm)
   * -
     - Another variable differs
     - Linear model, stratified Kruskal-Wallis H test or ordinal regression,
       or logistic regression (Firth), as for two groups
   * - Two or multiple groups
     - A few features dominate
     - The test for "most data" (or the matched test), with the centred
       log-ratio transform; the ANCOM plot as confirmation (for independent
       groups)
   * -
     - Which features occur together?
     - Co-occurrence heatmap
   * -
     - Do the communities differ? Different subjects
     - Ordination plot (PCoA) with PERMANOVA, ANOSIM and PERMDISP (and
       pairwise PERMANOVA for multiple groups); distance box plot, sample
       dendrogram and distance heatmap. NMDS, db-RDA and CCA are given as
       alternatives
   * -
     - Do the communities differ? The same subjects
     - The same plots and tests, permuted within subjects (*Samples paired
       by* is set)
   * -
     - Do the communities differ? Another variable differs
     - Multi-factor PERMANOVA of the groups given the fields chosen
       (*Adjust for* is set), with the tests of the groups alone
   * -
     - Does diversity differ? Different subjects
     - Alpha diversity plot with a Mann-Whitney (two groups) or Kruskal-Wallis
       H test (more), the diversity test of the community tests, which it
       sets
   * -
     - Does diversity differ? The same subjects
     - Alpha diversity plot with the Wilcoxon signed-rank test (two groups)
       or the Friedman test (more)
   * -
     - Does diversity differ? Another variable differs
     - Alpha diversity plot with the stratified rank test or ordinal
       regression
   * -
     - What are the samples made of?
     - Composition bar plot, heatmaps, prevalence-abundance, shared
       features, rank-abundance, map
   * -
     - Sequenced deeply enough?
     - Rarefaction curves
   * - Measured variable
     - Which features rise or fall? No other variable
     - Spearman rank correlation
   * -
     - Which features rise or fall? Another variable varies with it
     - Partial correlation (Pearson)
   * -
     - Which features occur together?
     - Co-occurrence heatmap
   * -
     - Do the communities differ?
     - Mantel test plot; ordination plot colored by the variable
   * -
     - Does diversity differ?
     - Alpha diversity scatter plot
   * -
     - What are the samples made of?
     - Composition bar plot along the variable, heatmap, rank-abundance,
       map
   * -
     - Sequenced deeply enough?
     - Rarefaction curves

The reasons behind these choices are given in :doc:`choosing_a_test`, and
the tests themselves are explained in :doc:`statistics`.
