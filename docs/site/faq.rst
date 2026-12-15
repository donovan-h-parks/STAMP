Frequently asked questions
==========================

A question not answered here can be asked on the `STAMP forum
<https://groups.google.com/g/stamp_help>`_; bugs go to the `issue tracker
<https://github.com/donovan-h-parks/STAMP/issues>`_.

My profile will not load. What is wrong?
   The message says which line is at fault. The usual causes are: a file
   that is not tab-separated (save it from a spreadsheet as "tab-delimited
   text"); a value that is not a number, or is negative; and a hierarchy
   that is not strict, such as a genus listed under two families or a
   family under an *unclassified* order (see the next question). See
   :doc:`input_files`.

STAMP says my profile "does not form a strict hierarchy", or that a child "has an unclassified parent". How do I fix it?
   Every name in a profile must have one parent, and that parent must be
   classified. STAMP reports the first line that breaks either rule; fix it
   and load the profile again (``stamp-cli info --profile <file>`` is a
   quick check).

   *Child ... has multiple parents*: one name is used under two parents.
   Correct labelling errors, and give names that are reused, such as
   SILVA's "uncultured", the name of their parent (``uncultured
   (Lachnospiraceae)``). Write species with their genus, since one epithet
   can belong to several genera. A name that says nothing, such as
   "uncultured bacterium", can be changed to *unclassified*.

   *Child ... has an unclassified parent*: a rank left unclassified has a
   named rank below it, as in *Proteobacteria; Gammaproteobacteria;
   unclassified; Enterobacteriaceae*. Name the gap after the last named
   rank above it, as STAMP does for the profilers' outputs it reads:
   *Proteobacteria; Gammaproteobacteria; Gammaproteobacteria (no order);
   Enterobacteriaceae*. If the levels with gaps are mostly unclassified and
   not needed for the analysis, deleting those columns is simpler.

   Profiles read directly from the profilers STAMP supports are made strict
   as they are read (see :ref:`profiler-rules`), and names that mothur's
   files reuse under several parents are told apart; STAMP profiles made by
   hand or by other programs, and BIOM tables, keep their names as they
   are.

Can STAMP read the output of mothur, QIIME or a profiler?
   Yes: BIOM tables (QIIME and similar tools), mothur's taxonomy file from
   ``classify.seqs`` with its groups file (and optionally its names file),
   and the outputs of SingleM, Sandpiper, mOTUs, MetaPhlAn, Kraken, Bracken,
   HUMAnN, PICRUSt2 and IMG/M, loaded with **File > Load profile file** or
   converted with ``stamp-cli convert``. See :doc:`input_files`.

Some samples are missing from my analysis.
   Samples are left out if they are missing from the metadata (or the
   metadata names them differently: names must match exactly, including
   case), if they are unticked in the metadata table (unticking a group
   unticks all its samples there), if they are excluded by the **Sample
   filter** (or ``--where`` / ``--where-not``), or if their cell in the
   group field is empty. The multiple-group tests also leave out any group
   with a single sample. In a correlation, samples without a number in the
   field are left out; in a paired two-group test or matched multiple-group
   (Friedman) test, subjects without exactly one sample in every group;
   with *Adjust for*, samples missing a value for any chosen covariate; and
   in db-RDA or CCA, samples missing a value for any explanatory variable.

Why are no features significant after correcting for multiple tests?
   With many features and few samples, a correction may leave nothing
   significant even when real differences exist; the study may lack the
   power to show them. Look at the :ref:`p-value histogram
   <plot-p-value-histogram>`: a peak near zero means real differences are
   there. Report effect sizes and confidence intervals, consider a false
   discovery rate correction rather than Bonferroni, and treat uncorrected
   results as hypotheses. See :ref:`multiple-testing`.

A feature is significant but its difference is tiny. Is that real?
   It may be statistically real but biologically unimportant. Large
   samples make small differences significant. Use an effect size filter to
   hide differences too small to matter (see :doc:`analyses`).

A feature has a large difference but is not significant. Why?
   Usually because it varies a lot between the samples of a group, or the
   difference rests on one or two samples. Look at its bar plot or box
   plot.

Which test should I use?
   See :doc:`choosing_a_test`, or use the built-in :doc:`analysis wizard
   <wizard>` (**Assistant > Analysis wizard**, Ctrl+G). In short: the
   defaults are good choices; for two groups, check important results with
   a rank-based test.

Why do my results change slightly each time I change the seed?
   Bootstrap, permutation and White's tests, bootstrap confidence
   intervals, rarefying to the smallest sample and the community tests use
   random resampling (by default 1,000 replicates for feature tests and
   intervals, 999 permutations for community tests, and seed 1). A fixed
   seed (Settings > Preferences) makes results repeatable; differences
   between seeds show how much the results depend on chance. Increase
   *Replicates* (Settings > Preferences) or *Permutations* (Community
   statistics section) to reduce them.

The rarefaction curves or diversity plots are missing or give an error.
   Rarefaction curves against sequences, the Chao1 richness estimate and
   rarefying to the smallest sample need whole-number counts of sequences;
   a profile of proportions or normalised values cannot be rarefied.
   Observed features, Shannon and Simpson diversity work on proportions,
   and rarefaction curves by number of samples work without counts.

Are the results the same as STAMP 2?
   For almost every test, yes, to many decimal places; this is checked
   against the Python version for 108 reference cases. Where STAMP 3
   differs, it is because a bug was fixed or a method was brought into line
   with the standard one (for example, the Benjamini-Hochberg correction).
   See :doc:`changes`.

How do I make plots for a paper?
   Use **File > Save plot as** with SVG or PDF to keep text editable in a
   drawing program, or PNG at 300 dots per inch or more. Set the font and
   sizes in Settings > Preferences (Arial suits most journals), and the
   plot's own size and options in the *Plot* panel.

How long do the ordination plots take with many samples?
   PCoA, NMDS and db-RDA compare every pair of samples, so their
   time grows with the square of the number of samples. As a guide, for a
   profile of about 6,000 genera on a desktop computer: with 619 samples
   the PCoA with its three community tests (999 permutations) takes about
   1.5 seconds, and with 1,307 samples about 7 seconds. The NMDS makes 21
   starts and keeps the best (see :ref:`nmds-stress`), so it takes longer:
   for about 630 samples some 15 seconds, and for about 1,300 a minute or
   more. With *Number of starts* set to 0 in the *Plot* panel
   (``--nmds-starts 0`` on the command line), the NMDS makes only the PCoA
   start, which takes one or two seconds. The community tests run in the background beside the
   plot, with their progress in the status bar. While a plot is computed,
   the window stays usable and shows what is being done and how far it has
   got, with a button to cancel (see :doc:`main_window`). Once computed, a
   plot is kept: changing only how it looks (colors, shapes, marker size,
   opacity, legend, fonts) redraws it at once, while a change of samples,
   level, distance, rarefying or seed computes it again.

Can STAMP analyse profiles of coverage, such as SingleM's?
   Yes, for analyses that compare proportions: the group tests, the
   correlation, and most plots. Rarefaction, Chao1 and the count-based tests
   of two samples need counts of sequences, and STAMP refuses those that
   need whole numbers. The glacier-fed stream example data are SingleM
   coverage; :doc:`example_glacier_streams` works through them.

The heatmap says it is limited to 1,000 samples. What can I do?
   A heatmap of more samples than that cannot show them legibly. Set
   **Columns** to *Groups* in the Plot panel (``--heatmap-columns groups``),
   which shows each group of samples in one column, or
   keep fewer samples with the *Sample filter* (``--where`` on the command
   line).

How do I analyse many data sets in the same way?
   Use the command line program in a script; see :doc:`command_line`.

How do I report a bug or ask for a feature?
   Open an issue on `GitHub <https://github.com/donovan-h-parks/STAMP/issues>`_,
   with the files (or a small example) that show the problem.
