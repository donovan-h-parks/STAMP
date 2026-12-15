Example: glacier-fed streams
============================

This example works through a larger, real data set that comes with STAMP:
158 metagenomes of the sediment of glacier-fed streams in nine mountain
ranges, from the Vanishing Glaciers project (Michoud et al. 2025, *Nature
Microbiology* 10:217, doi:10.1038/s41564-024-01874-9; Ezzat et al. 2025,
*Nature*, doi:10.1038/s41586-024-08313-z). Each stream was sampled twice:
at an **upstream** reach as close as possible to the glacier snout, and at
a **downstream** reach near the moraine the glacier left at the end of the
Little Ice Age, a few hundred metres further on. The questions are where
the samples come from, whether the mountain ranges differ, which bacteria
change between the two reaches of a stream, and which follow the chemistry
of the water.

The data
--------

Each metagenome was randomly subsampled to 10 million read pairs, so that
sequencing depth is the same for every sample, and profiled by SingleM
against GlobDB R232, as described in :ref:`singlem-profiles`. The files are
in ``examples/GlacierFedStreams`` of
the source repository, with a ``README.md`` that says how they were made:

``glacier_streams.spf.gz``
   The whole community of each sample, Domain to Species (45 phyla, 537
   families and 1,475 genera with a name), gzip-compressed; STAMP reads it
   as it is.
``glacier_streams.metadata.tsv``
   One row per sample: ``Glacier`` (the same for the two reaches of a
   stream), ``Mountain_range`` (nine), ``Country``, ``Reach`` (Upstream or
   Downstream), ``Latitude`` and ``Longitude``, the size and cover of the
   glacier, the distance to its snout, and the measurements made at the
   reach (water temperature, pH, conductivity, turbidity, dissolved oxygen,
   nutrients, chlorophyll *a* of the sediment).

Ordinary data open at the top level of the hierarchy (here *Domain*) grouped
by the first metadata field (here ``Glacier``). To jump straight to a useful
view, **File > Open example data > Glacier-fed streams** starts instead at
the *Family* level, grouped by ``Mountain_range``, in the *Multiple groups*
analysis (as any data with metadata open), which compares the nine ranges,
with the *Ordination* plot showing how their communities differ.
The *Two groups* analysis uses the Mann-Whitney U test and the
Benjamini-Hochberg correction. Like any data, the example opens unpaired
(*Samples paired by: Not paired*) and unadjusted (*Adjust for: None*). For
the comparison of the reaches made below, choose ``Reach`` as the *Group
field* and pair the samples by ``Glacier``.

.. important::

   Three things to keep in mind with these data:

   * The values are **estimated genome coverage, not counts of reads**.
     Proportions, and the tests and plots of groups of samples, are fine;
     rarefaction, Chao1 and the count-based tests of two samples are not
     meaningful, and STAMP refuses the ones that need whole numbers.
   * **The two samples of a stream are a pair.** 73 of the 85 glaciers have
     a sample of both reaches. A test that ignores this compares the
     reaches across mountain ranges that differ far more than the reaches
     do.
   * **The mountain ranges are unequal**: 37 samples from the European
     Alps, 2 from the Rwenzori (one stream), 7 from Greenland.

The commands below are run from the top of the source repository. In the
window, the same plots are in the plot selector beneath the plot, with
their options in the **Plot** panel (a tab on the left beside *Data* and
*Statistics*), and ``--where`` is the **Sample filter** on the left.

Where the samples come from
---------------------------

The :ref:`map <plot-map>` places each sample by its ``Latitude`` and
``Longitude``, one marker per site sized by its number of samples and
colored by the group::

   stamp-cli multi-groups \
       --profile examples/GlacierFedStreams/glacier_streams.spf.gz \
       --metadata examples/GlacierFedStreams/glacier_streams.metadata.tsv \
       --field Mountain_range --profile-level Family \
       --plot map.png --plot-type map --map-extent world

.. figure:: images/glacier_map.png
   :width: 100%

   The 158 samples, colored by mountain range. Samples within two degrees
   of each other share a marker.

Do the mountain ranges differ?
------------------------------

The :ref:`ordination plot <plot-ordination>`, a PCoA of the families, with its community tests::

   stamp-cli multi-groups \
       --profile examples/GlacierFedStreams/glacier_streams.spf.gz \
       --metadata examples/GlacierFedStreams/glacier_streams.metadata.tsv \
       --field Mountain_range --profile-level Family \
       --test kruskal-wallis --correction benjamini-hochberg \
       --output ranges.tsv --plot ranges.png --plot-type ordination

.. figure:: images/glacier_pcoa.png
   :width: 90%

   Samples placed by the Bray-Curtis distances between their families.

They do (PERMANOVA pseudo-F = 6.6, R² = 0.26, p = 0.001), and their dispersions do not
(PERMDISP p = 0.62), so the ranges differ in where their communities lie,
not in how variable they are. ``stamp-cli community`` (or the Community
table in the window) lists these tests with every pair of ranges and the
diversity of each, without a plot; adjusted for water temperature and
reach (``--adjust-for Water_temp_C,Reach``), the ranges still account for
25% of the variation (multi-factor PERMANOVA, p = 0.001), and the families
differ in diversity between the ranges too (Kruskal-Wallis H test on the
Shannon index, p < 0.001). The table lists the test of each family
across the ranges; 294 of the 537 named families differ at q <= 0.05
(coverage that SingleM could not place in a family counts towards the
total of each sample but is not tested; see :doc:`input_files`).

The :ref:`heatmap of groups <plot-group-heatmap>` summarises each range in one
column; here the mean percentage of the twenty most abundant phyla among
those that differ between the ranges, on a log color scale::

   stamp-cli multi-groups \
       --profile examples/GlacierFedStreams/glacier_streams.spf.gz \
       --metadata examples/GlacierFedStreams/glacier_streams.metadata.tsv \
       --field Mountain_range --profile-level Phylum \
       --test kruskal-wallis --correction benjamini-hochberg --significance 0.05 \
       --plot phyla_by_range.png --plot-type heatmap --heatmap-columns groups \
       --heatmap-top 20 \
       --heatmap-scale log10 --heatmap-values \
       --heatmap-value-format significant --heatmap-value-digits 2

.. figure:: images/glacier_group_heatmap.png
   :width: 70%

   Mean percentage of each phylum in each mountain range.

Most phyla vary little between ranges. Vulcanimicrobiota stands out: a few
percent of the community in Greenland and the Ecuadorian Andes, absent from
every sample of the Himalaya and Tien Shan.

Which bacteria change between the reaches of a stream
-----------------------------------------------------

This is the comparison the two reaches were sampled for. Treated as two
unrelated groups of samples, the reaches hardly differ: the differences
between mountain ranges swamp them. The **Wilcoxon signed-rank test**
compares the two samples of each stream instead, so that each stream is its
own control; ``--pair-field`` names the field that says which samples
belong together::

   stamp-cli two-groups \
       --profile examples/GlacierFedStreams/glacier_streams.spf.gz \
       --metadata examples/GlacierFedStreams/glacier_streams.metadata.tsv \
       --profile-level Family --field Reach \
       --group1 Downstream --group2 Upstream \
       --pair-field Glacier --test wilcoxon \
       --correction benjamini-hochberg --significance 0.05 \
       --output reach.tsv --plot reach.png --plot-legend below

STAMP reports ``Paired by Glacier: 73 pairs; 12 samples without a partner
left out``. In the window, click the *Two groups* tab, choose ``Reach`` as
the **Group field** with *Downstream* and *Upstream* as the two groups, and
choose *Glacier* in **Samples paired by** (the Design section of the
Statistics panel): the Mann-Whitney U test the example is set up with
becomes the Wilcoxon signed-rank test, and the test list then offers the
paired tests.

.. figure:: images/glacier_reach_families.png
   :width: 100%

   The 19 families that differ between the reaches at q <= 0.05: mean
   proportion in each reach, and the difference with its 95% confidence
   interval.

Most of the 19 are more abundant downstream; five (Nanopelagicaceae,
Hymenobacteraceae and Gallionellaceae among them) are more abundant beside
the glacier. The differences
are small in absolute terms, a fraction of a percent of the community,
which is why they are invisible without the pairing.

The extended error bar plot shows means. To see the pairs themselves, the
:ref:`box plot <plot-box-features>` can join the two samples of each stream
with a line (**Join paired samples** in the *Plot* panel,
``--box-pairs``), colored by the reach in which the family is more
abundant (putting ``Upstream`` as ``--group1`` so the boxes run upstream to
downstream from left to right)::

   stamp-cli two-groups \
       --profile examples/GlacierFedStreams/glacier_streams.spf.gz \
       --metadata examples/GlacierFedStreams/glacier_streams.metadata.tsv \
       --profile-level Family --field Reach \
       --group1 Upstream --group2 Downstream \
       --pair-field Glacier --test wilcoxon --correction benjamini-hochberg \
       --plot pairs.png --plot-type box --box-pairs \
       --plot-feature JACQAP01 --plot-feature RBC074 \
       --plot-feature Nanopelagicaceae \
       --box-log --box-independent-axes --plot-width 9 --plot-height 4

.. figure:: images/glacier_reach_pairs.png
   :width: 100%

   Three families in the two reaches of each stream, on a log axis with
   zeros drawn below the break. Each line is one stream.

JACQAP01 rises in 57 of the 73 streams (point between the boxes in the
window to see the count). RBC074 is absent from many upstream samples and
present downstream, so much of its change is appearance, not increase.
Nanopelagicaceae goes the other way. Being more abundant downstream in
most streams of every mountain range is much stronger evidence than a
difference of means would be.

.. note::

   The same analysis with ``--transform clr`` (centred log-ratios) or
   ``--test paired-t`` is a useful check that a result does not depend on
   the test or on the proportions summing to one. JACQAP01, RBC074 and
   Hyphomicrobiaceae pass all of them; most of the 19 do not.

The pairing matters as much for the communities as a whole. The community
tests follow the design (see :ref:`paired-community-tests`)::

   stamp-cli community \
       --profile examples/GlacierFedStreams/glacier_streams.spf.gz \
       --metadata examples/GlacierFedStreams/glacier_streams.metadata.tsv \
       --profile-level Family --field Reach \
       --group1 Upstream --group2 Downstream --pair-field Glacier

Shuffled freely, the two reaches do not differ in composition (PERMANOVA
p = 0.25): two streams differ far more than the two reaches of one. Shuffled
only within each stream, they do (pseudo-F = 1.63, R² = 0.011, p = 0.002),
and the Shannon index differs between the reaches by the Wilcoxon
signed-rank test (p = 0.036) where the Mann-Whitney U test of unpaired
samples sees nothing (p = 0.34). The reach accounts for about 1% of the
variation among the samples, a small shift, but one that nearly every
stream shares. The paired PERMDISP (p = 0.019) says that the spread of the
communities differs a little between the reaches as well, so part of what
PERMANOVA sees may be spread rather than a shift.

Which families follow the water chemistry
-----------------------------------------

The :ref:`correlation analysis <correlation>` tests every family
against a numeric field of the metadata; here pH, which ranges from 4 to
10 across these streams::

   stamp-cli correlation \
       --profile examples/GlacierFedStreams/glacier_streams.spf.gz \
       --metadata examples/GlacierFedStreams/glacier_streams.metadata.tsv \
       --profile-level Family --field pH --method spearman \
       --correction benjamini-hochberg \
       --output ph.tsv --plot ph.png --plot-type correlation-scatter \
       --plot-feature Acidobacteriaceae

.. figure:: images/glacier_ph.png
   :width: 80%

   Acidobacteriaceae against the pH of the stream water.

The families most strongly tied to pH are known acidophiles
(Acidobacteriaceae, Beijerinckiaceae, Bryobacteraceae, Vulcanimicrobiaceae;
Spearman's rho about -0.5), abundant only in the acid streams; 126 families
follow pH at q <= 0.05. These correlations pool all
the mountain ranges, and pH differs between ranges with their bedrock
(volcanic rock lowers it in Ecuador), so they may describe the ranges as
much as the streams; ``--where "Mountain_range=European Alps"`` looks
within one.

The community tests of a correlation ask the same of the community as a
whole, and the ordination plot shows it: the same command with
``--plot-type ordination`` draws the PCoA of the streams colored by pH,
with the Mantel test above it.

.. figure:: images/glacier_ph_pcoa.png
   :width: 85%

   PCoA of the streams (families, Bray-Curtis distance), colored by the pH
   of the water.

Streams of similar pH have more similar communities (Mantel test, rho =
0.20, p = 0.001), and the acid streams, few as they are, sit apart at the
top of the first panel.

How much does the environment explain?
--------------------------------------

The correlations take one variable and one family at a time. A
:ref:`db-RDA <plot-constrained>` takes the whole community and several
variables together, and asks how much of the differences between the
streams the water and the glacier account for, each given the others::

   stamp-cli multi-groups \
       --profile examples/GlacierFedStreams/glacier_streams.spf.gz \
       --metadata examples/GlacierFedStreams/glacier_streams.metadata.tsv \
       --field Mountain_range --profile-level Family \
       --output ranges.tsv --plot db_rda.png --plot-type ordination \
       --ordination db-rda --constrain Water_temp_C,pH,Conductivity_uS_cm,Glacier_coverage

.. figure:: images/glacier_db_rda.png
   :width: 100%

   The streams placed along the directions that water temperature, pH,
   conductivity and glacier coverage explain, colored by mountain range.

Seven samples lack a measurement and are left out. Together the four
variables explain 13.4% of the Bray-Curtis variation (adjusted R² = 0.11,
p = 0.001), and each explains some of it beyond the others, pH the most
(4.5%). The arrows show the directions: pH and conductivity rise to the left,
glacier coverage to the right, where the Ecuadorian Andes, Greenland and
Scandinavian streams lie. The rest, 87%, is not explained by these
variables, which is usual for communities in the field. The mountain range
itself (``--constrain Mountain_range``) explains more, 24% (adjusted R² =
0.20), as it carries the geography and bedrock as well; with the range and
the four variables together (``--constrain
Mountain_range,Water_temp_C,pH,Conductivity_uS_cm,Glacier_coverage``) each
variable still explains a little beyond the range (1.4 to 2.3%, p <= 0.002),
so the water chemistry and the glacier matter within ranges too.

Which families are found together
---------------------------------

:ref:`Co-occurrence <cli-co-occurrence>` with ``--with`` correlates one
feature with every other feature of the profile and plots the strongest
correlations::

   stamp-cli co-occurrence \
       --profile examples/GlacierFedStreams/glacier_streams.spf.gz \
       --metadata examples/GlacierFedStreams/glacier_streams.metadata.tsv \
       --profile-level Family --with JACQAP01 --partners 15 \
       --min-feature-prevalence 50 \
       --plot partners.png --output partners.tsv

.. figure:: images/glacier_partners.png
   :width: 90%

   The 15 families whose proportions are most strongly correlated
   (Spearman) with those of JACQAP01 across the 158 samples.

Several of JACQAP01's closest partners (Hyphomicrobiaceae, CAVVIG01,
Nitrospiraceae) are themselves among the families that increase downstream,
and Hymenobacteraceae, which decreases, is among the few with a negative
rho: they rise and fall together. As above, the correlation is over
all mountain ranges, so look at the size of rho and at single ranges before
reading much into it (see :ref:`co-occurrence`).

Citing the data
---------------

Please cite Michoud et al. (2025) and Ezzat et al. (2025) for the samples
and their measurements, and SingleM (Woodcroft et al. 2025, *Nature Biotechnology*) and GlobDB
(Speth et al. 2025, *Bioinformatics Advances*,
doi:10.1093/bioadv/vbaf280) for the profiles.
