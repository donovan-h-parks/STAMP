Plots explained
===============

The plot selector beneath the plot lists the plots available for the
current analysis under five headings, by the analysis whose results they
show:

* `Feature tests: one feature`_: the results of the test of the features
  (the Feature statistics section) for the feature selected in the feature
  table. What does it look like in every sample?
* `Feature tests: all features`_: the same results for every feature. Which
  features differ, and by how much?
* `Feature tests: other methods`_: tests of features by methods of their
  own, ANCOM and the correlations between features.
* `Community tests`_: the results of the community tests (the Community
  statistics section). Do the groups differ in diversity or composition, or
  do these follow the numeric field?
* `Exploratory plots`_: the samples as they are, with no test. What
  are they made of, how deeply were they sequenced, where are they from?

Within a heading the plots are in alphabetical order, as they are on this
page.

Plots that an AI assistant drew for you are listed last, by name, under
**Drawn by the assistant** (see :ref:`custom-plots`).

Every plot can be changed with the **Plot** panel and saved with **File >
Save plot as**. Point at any part of a plot to see what it stands for.

Plots of every feature (volcano, ANCOM, scatter, prevalence-abundance and
multiple comparison plots) and the Mantel test plot draw points that lie on
top of one another as one: points drawn in the same color whose centres
are within half a point (1/144 inch) of each other. The plot looks the
same, but is quicker to draw and makes smaller files, on screen and when
saved. Pointing at such a point says how many features (or pairs of
samples) it stands for, for example *29,146 features at this point*, gives
the values of the first of them and names a few others; clicking it
selects that first feature. Highlighted features always keep a point of
their own.

.. _p-value-labels:

.. note::

   Plots name the p-values they show by the multiple test correction:

   * **Uncorrected p-value** when no correction is chosen, or when the plot
     is set to show the values before correction;
   * **Corrected p-value** after Bonferroni, Holm-Bonferroni or Sidak;
   * **q-value** after Benjamini-Hochberg or Storey's FDR.

   The p-values of a post-hoc plot allow for the number of pairs of groups
   (they are *Corrected p-values*), except those of *Welch's
   (uncorrected)*. A plot of a single test, such as the test of the alpha
   diversity plot or the community tests, writes its p-value as
   *p*.

Groups are colored in order from a palette of twenty colors: the ten of
STAMP 2 and then ten stronger ones, so that up to twenty groups can be told
apart (STAMP 2 drew every group after the tenth black). Beyond twenty the
colors repeat; plots with markers then also tell groups apart by shape, and
the command line warns. Any group's color can be changed by clicking its
swatch in the groups section of the window.

Plots that draw a marker for each sample (the ordination plots and the
scatter plots of a correlation, of alpha diversity and of two features) also
give each group a shape when *Assign unique shapes* is ticked. Eleven shapes
are used in turn: circle, square, triangle, diamond, hexagon, inverted
triangle, star, cross, plus, and triangles pointing left and right (STAMP 2
had the first six, then a plus and a star). All are filled, so the group's
color shows in every one. Like its color, a group's shape goes by its
place in the Groups list among all the groups of the group field, ticked or
not: the first group listed has the first color and a circle. A group
keeps both when other groups are unticked, and takes those of its new place
when the groups are put in another order. Eleven shapes and a palette of 20, 18, 12, 9 or 8 colors
meet in the same pair only after every pair has been used, so more groups
than colors can still be told apart; the *Pastel* palette has eleven
colors, and with it the twelfth group looks like the first. *All other samples*, and
samples without a group, take the next shape after the last group's.

.. note::

   The figures on this page were made from the example data: the iron mine
   samples of Edwards et al. (two samples, *Red* and *Black*), the
   enterotypes (two and multiple groups) and the coal seam gas samples
   (communities). :doc:`example_glacier_streams` shows the paired box plot,
   heatmap of groups, map and co-occurrence on a larger data set of 158
   samples.

.. _plot-common-settings:

Settings the plots share
------------------------

The *Plot* panel lists the settings of every plot under the same headings
in the same order: *Figure size*; *Values* (what is plotted); *Sorting*
(or *Sort rows* and *Sort columns*), with any groups of the plot's own;
*Figure elements* (what is drawn besides the data, such as fitted lines,
confidence intervals and p-values); *Markers* or *Boxes*; *Feature names*;
*Significance*; *Axes* (log axes and custom limits); *Colors*; *Legend
position*; *Font sizes*; and last *Styling* (names, label angles,
truncation, line widths and grid lines). A plot shows only the headings it
needs. A setting has the same name, and means the same, on every plot that
has it:

* **Figure size**: the size of the whole figure. Every plot leaves the
  same white space around what it draws, a tenth of an inch at each edge
  (ten pixels in a PNG of 100 dots per inch), and the plot fills the rest,
  so a figure set to 7 inches wide is 7 inches wide with the plot reaching
  to a tenth of an inch from each side. Sizes that follow what is drawn (a
  *Row height* or *Column width* times the number of rows or columns) have
  the same margin added.

  The boxes show the size the figure has. A plot with a shape of its own
  cannot be given both a width and a height, so one of the two follows
  from the other and its box shows what it came to:

  - the **map** and an **ordination with a fixed scale** are sized by
    their *Width*; *Height* is greyed out and shows the height of the
    figure at that width;
  - the **distance heatmap**, and the **co-occurrence heatmap** when it is
    not fitted to its cells, are squares of cells. Set the *Width* and the
    plot is drawn that wide, with *Height* updated to the height the
    figure then has; set the *Height* and it is the other way about. The
    length set last is the one that decides. (Until either is set the
    plot is as large as fits in both, and the box of the one it does not
    reach shows the smaller size the figure has.)

  Any other plot is exactly the size set. Where it cannot take up all of
  the room (its layout changes in steps, as when a note wraps onto another
  line), it is drawn in the middle with a little more white space at the
  two sides.

  A figure is never larger than the *Width* and *Height* set, whatever
  else is changed: everything drawn counts, the titles of the axes, the
  names of features and samples, notes above the plot and a legend placed
  outside it. Move the legend to the right of a plot, turn the names
  beneath an axis, or enlarge a font, and the plot itself is given less
  room so that the figure stays the size set. A plot that cannot be drawn
  in that size (the room left for the data would be under about an inch,
  or a title or legend alone is larger than the figure) is not drawn;
  in its place a message names the least size that holds it::

     The plot does not fit in the figure size set.
     It needs a width of at least 5.35 in.

  The message names the width, the height or both, to the next twentieth
  of an inch; set the size to that, or take away what is using the room
  (move the legend into the plot, shorten or truncate names, reduce a
  font).
* **Fit to window**, beside each length under *Figure size*, sets that
  length so the plot just fits the plot area at the current zoom, with a
  margin of 2% of the area at each side: across for *Width*, *Column
  width* and *Cell width*, down for *Height*, *Row height* and *Cell
  height*, and whichever way is tighter for the square cells of *Cell
  size*, for the *Width* of the map, and for the ordination plot's *Width*
  while *Fixed scale (recommended)* is ticked (their heights follow
  from their widths, so the whole plot is fitted; the ordination plot's
  *Height* is then greyed out and shows the height the plot has). Where the figure does not grow in proportion to the setting (a
  row height, or a plot with labels of a fixed size), the setting is
  adjusted again over the next few redraws until the plot fits. Resize the
  window or change the zoom, and press it again to fit the new area. While
  the zoom's **Fit** is ticked, the length is fitted at 100%. Beside
  either length of a distance heatmap or a co-occurrence heatmap it fits
  the whole square, across and down, and that length becomes the one that
  decides the size. A length that the figure does not follow is left as
  it was.
  (The zoom's
  Fit is different: it shrinks or enlarges the plot on screen without
  changing its size; see :doc:`main_window`.) A
  length can be too small or too large to fit: two columns of a heatmap of
  groups, for example, may not reach across even at the widest cells.
* **Show horizontal grid lines** and **Show vertical grid lines**, under
  Styling, both on by default in the window: pale lines across the
  plot at the numbered ticks of its vertical axis, and up it at those of
  its horizontal axis, behind everything else. A plot with names along
  one axis has only the other: the extended error bar, post-hoc and
  two-sample bar plots vertical lines (in both panels), the bar plot of a
  feature and the profile bar plot horizontal ones. The sample dendrogram
  has one switch, **Show grid lines**, for lines across its axis of
  distances: upright with the samples down the right side, level with them
  along the bottom; so has the shared features plot, for the lines across
  the bars of its UpSet form. Each plot keeps its own. The heatmaps and the
  map, which have no axes of numbers, and the composition bar plot, whose
  stacked bars they would cross, have none.
  On the command line both are drawn only with ``--plot-grid``.
* **Marker size**: the area of a marker in square points, on every plot
  that draws markers (a round marker of size 30 is about 6 points across).
* **Opacity**: from nearly clear to solid (1). Lower it where markers lie
  on top of one another.
* **Custom axis limits**: tick it to set the two ends of an axis yourself.
  What lies beyond them is not drawn.
* **Log10 axis** (or *Log10 x-axis*, *Log10 y-axis*), under Axes: zeros, which have no logarithm, are drawn
  on a line labelled 0 below a break in the axis, or left out, as each plot
  says.
* **Label angle**, under *Styling* on every plot that has it: tick it to
  write the names beneath bars, boxes or columns at an angle of your
  choosing, from 0 (level) to 90 degrees (upright). Plots whose bars or boxes lie on their sides write the names
  level beside them.
* **Only active features**: leave out the features that fail the
  filters.
* **Name highlighted features** and a number of features to name (volcano,
  scatter and ANCOM plots): write the names of features beside their
  points, at the size of *Feature names* under Font sizes. A name goes to
  the right of its point, or to the left, where it covers no other name or
  point; otherwise it moves to the nearest free place, up or down and
  further right or left, joined to its point by a thin line. Names stay
  inside the plot, and the most significant features (the most different,
  in the scatter plot) are placed first, nearest their points. Where
  there is no free place left, a name goes where it covers least.
* **Legend position**, wherever a plot has a legend, the same choices in
  every plot. Outside the plot:

  - **Above plot** and **Below plot**: centred on the plot, in as few rows
    as keep it within the figure's width (so a row may be wider than the
    plot, and the plot is never made narrower for it);
  - **Left of plot** and **Right of plot**: a column from the top of the
    plot, beside whatever is drawn on that side (names, p-values).

  A legend outside the plot sits a few points from the nearest thing
  drawn on that side (the axis's label, a title), in the margin the plot
  leaves, and the figure grows only by what the legend needs beyond that.
  Legends are compact, so that figures of the sizes journals print (3.5
  or 7 inches wide) keep their room for the plot: little space between
  entries and between a mark and its name. In the plot:

  - **Best place in plot**: the first corner or side whose legend would
    cover nothing drawn, names and other text included; above the plot
    when every one would cover something (right of it for the tall lists
    of the composition bar plot, the map and the ordination's colors and
    shapes; below it for the distance heatmap);
  - **Upper right in plot**, **Centre right in plot**, **Lower right in
    plot**, **Upper left in plot**, **Centre left in plot** and **Lower
    left in plot**.

  **None** draws no legend. Where a legend in the plot would lie over
  filled areas (the bars of the composition bar plot, a map), it is drawn
  on a white box.
* **Color scale range**, on plots that color cells by a number (the
  distance heatmap, the heatmap, the heatmap of groups and the
  co-occurrence heatmap), where the color bar starts and ends
  (``--color-range``):

  - the **full range** (the default): for the distance heatmap, from 0 to
    the largest distance the measure can take (1 for Bray-Curtis, Jaccard
    and Sørensen, √2 for Euclidean distances between proportions; Aitchison
    distances have no upper bound, so the scale runs to a round number
    above the largest distance); for the heatmaps, from zero (*From
    zero*; centred on zero for z-scores); for the co-occurrence heatmap,
    from −1 to 1;
  - **Smallest to largest**: from the smallest to the largest value drawn,
    so that small differences among similar values get distinct colors.
    Compare plots of different data only on the full range, where a color
    means the same value in each.

  On a logarithmic color scale the bar always runs from the smallest to
  the largest value. **Custom color limits** (``--color-limits MIN,MAX``)
  set both ends by hand, also on a logarithmic scale and for the
  continuous colors of the ordination plot and the map; values beyond
  them take the color of the nearer end.
* **Truncate feature names to** and **Truncate group/sample names to**:
  shorten long names to a number of characters (a name is cut only if it
  is more than three characters longer, and ends in "..."). Plots that
  show both kinds of name have both settings; tooltips keep whole names.
* **Show samples in group**, under *Styling* in every plot that names
  groups of samples (``--group-sizes`` on the command line): write the
  number of samples of each group in parentheses after its name, as in
  *Greenland (7)*, wherever the plot names the group: in its legend, along
  an axis, above a panel, beside a run of bars, or beside the rows and
  beneath the columns of a distance heatmap of groups. The number is that of
  the samples the plot draws, so samples that are switched off or filtered
  out are not counted, and it follows a shortened name whole. It is off to
  begin with, except in the `Map of sample locations`_, the
  `Prevalence-abundance plot`_ and the :ref:`heatmap of groups
  <plot-group-heatmap>`, which give
  the numbers unless it is cleared (``--no-group-sizes``). Plots of two
  samples have no groups to count, and the `Shared features plot`_ writes
  the number of features after each group instead. In an ordination plot
  or a map colored or shaped by another metadata field, the setting
  gives the number of samples with each value of that field.

* **Font sizes**: every setting under this heading is a tick box beside a
  size. The size is that of one kind of text on the plot (its title, its
  p-values, the names of its features, a note above it); clear the box and
  that text is not written, and where it took room of its own the plot
  takes that room. Nothing else decides whether the text is shown: plots
  that had a separate *Show p-value*, *Show names* or *Show values in the
  cells* box no longer do. The title and the p-value of the bar plot, the
  box plot and the distance box plot have a size and a box each (**Title**
  and **p-value**), as have the names, the p-values and the titles of the
  extended error bar and post-hoc plots. In the volcano, scatter and ANCOM
  plots, clearing **Feature names** leaves every point unnamed, whatever
  *Name highlighted features* and the number of features to name say; in
  the heatmaps it leaves out the names beside the rows and beneath the
  columns together. The sizes of the axis titles, tick labels and legends
  are shared by all plots and set in the preferences.

*Restore defaults* returns the plot being shown to how it started,
its grid lines included.

Plots write the names of metadata fields with spaces for underscores: a
field *Mountain_range* is labelled "Mountain range".

Feature tests: one feature
--------------------------

These plots show the feature selected in the feature table. Click another
feature to change it. The box plot can also show several features at once.

Bar plot
^^^^^^^^

*Two groups, multiple groups:* the feature's proportion in **every
sample**, colored by group, with a line at each group's mean.

.. figure:: images/tg_bar.png
   :width: 70%

   *Prevotella* in every sample of Enterotypes 1 and 3.

**What to look for.** Whether a difference is shared by most samples of a
group or carried by a few. Here the mean of Enterotype 3 is pulled up by two
samples with 7 to 8% *Prevotella*; in the others it is as rare as in
Enterotype 1. This is why the difference is not significant (p = 0.17).

*Log10 axis* in the *Plot* panel (``--bar-log``) draws the bars on a
log10 axis, as for the box plot below: zeros are drawn on a line labelled 0
below a break in the axis, a sample without the feature as a short bar up to
that line, and the other bars rise from the break.

*Labels for* (``--bar-labels``) chooses the names beneath the bars:
**Each sample** (the default), **Each group**, written once beneath the
middle of its bars (across where every name fits beneath its bars,
otherwise slanted at 30°, or more steeply where neighbouring names would
overlap), or **None**. With many samples, naming the groups keeps the
plot readable. *Bar width* (``--bar-width``) is the share of each
sample's column taken by its bar, 45% by default; 100% leaves no space
between the bars. *Column width* sets the width of the columns themselves,
and so of the whole plot.

*Two samples:* a bar for each feature of a chosen statistic: sequences,
parent sequences, proportions, p-values (corrected or not) or effect
sizes. It shows every feature that passes the filters, so for two samples
the plot selector lists it under *Feature tests: all features*. Untick
*Only active features* in the *Plot* panel to show every feature instead.
*Maximum features* draws at most that many: the first in the plot's
order when *Sort values* (beside it, under Values) is ticked, and
otherwise those with the smallest p-values, in their usual order.

.. figure:: images/ts_bar.png
   :width: 60%

   The proportion of each significant subsystem in the two iron mine
   samples.

For groups, *Order* under Groups (``--bar-group-order``) arranges the
groups: **As in Groups list** (the default; the order of the Groups list
of the Data panel), **Alphabetical**, or **Highest median
first**. With two groups compared, the one listed first is drawn first,
whichever of them is *Group 1* of the test. That holds for every plot that
names the two groups along an axis, above its panels or in a legend. Only
the plots that set the first group against the second (the extended error
bar plot, the scatter plot and the volcano plot) go by *Group 1* and
*Group 2*. *Order* under Samples orders the samples within each group: as in
the profile, largest or smallest value first, or by name. *Custom axis
limits* sets the ends of the value axis (bars end at the limits) and *Label
angle* the angle of the names beneath the bars.

Box plot
^^^^^^^^

*Two groups, multiple groups.* The distribution of the feature's
proportion in each group. The p-value of the test is written at the top
right, beside the feature's name, or under the name when the figure is too
narrow for both on one line (as is the PERMDISP p-value of the distance box
plot). The Kruskal-Wallis H test is written with its H statistic and
eta-squared (H), the effect size of the feature table for that test, before
the p-value (*H = 26.050, η²(H) = 0.668, Uncorrected p-value = 3.09e-5*),
here and on the bar plot; where the plot is too narrow for the line, they go on a line of their
own above the p-value. With several features they are above each feature's
p-value.

.. figure:: images/tg_box.png
   :width: 70%

   *Prevotella* in Enterotypes 1 and 3.

How to read a box plot:

* the **box** spans the middle half of the samples (the 25th to 75th
  percentiles), and the **line** inside it is the median;
* the **whiskers** reach the most extreme samples within 1.5 box-lengths of
  the box;
* **crosses** are samples beyond the whiskers;
* the **star** is the mean.

**What to look for.** Overlap of the boxes; a mean (star) far from the
median, a sign that a few extreme samples dominate, as in Enterotype 3
here; and groups of very different spread, a reason to prefer Welch's test
or Games-Howell.

.. _plot-box-features:

**Several features, and a logarithmic axis.** The *Plot* panel chooses which
features to show: the selected one, the most significant that pass the
filters (any number), or a list typed one per line. While the box plot is
shown, **Ctrl+click** (Cmd+click on a Mac) in the feature table adds a
feature to the list or removes it, and switches the plot to the list. Several features are drawn either

* **grouped by feature**, a box per group side by side at each feature,
  colored by group with a legend, or
* **one panel per feature** (small multiples), the groups along the axis of
  each, with the same value axis in every panel or each its own.

Styling: **Plot style** (*Box*, *Violin* or *Swarm*, as described under
`Alpha diversity plot`_); horizontal boxes; the *Label angle* of the names
beneath the boxes (under *Styling*; unticked, they are level where they fit
and at 45 degrees where they do not); every sample drawn as a small,
semi-transparent point spread across its box (very useful when a group of
two samples stands beside one of a thousand; the points replace the crosses
for samples beyond the whiskers); the number of samples after each group's
name (*Show samples in group*); and the order of the groups: as in the Groups list, alphabetical,
highest median (of the first feature) first, or by a coarser metadata field
(each group taking the value most common among its samples, host order for
host groups, say), with dashed lines between its categories.

After a **paired test** (the paired t-test, the Wilcoxon signed-rank test or
McNemar's test of two groups), *Join paired samples* draws a line between
the two boxes for every pair, from the pair's sample in the first group to
its sample in the second, with a point at each end. A line has the color of
the group in which the value is higher (grey if the two are equal), so the
plot shows how many pairs go each way and by how much, which the two boxes
alone cannot: they show the two distributions, not which sample belongs
with which. Pointing between the boxes gives the number of pairs each way.
With this option several features are drawn one panel each.

.. figure:: images/mg_box_features.png
   :width: 90%

   Four genera in the four coal seam gas sample types on a logarithmic
   axis, with every sample as a point, the groups ordered by *Core vs.
   Water*.

The **logarithmic axis** (log10, labelled 0.001, 0.01, 0.1, 1, 10 %; powers
beyond a millionth or a million are written 1e−7, 1e9) shows
features whose proportions span several orders of magnitude, where a linear
axis squeezes most groups against zero. Zeros have no logarithm: they are
drawn on a line labelled **0** below a break in the axis (two slanted
strokes and a dashed line across the plot), so samples without the feature
stay visible and counted. The box itself does not depend on the axis: the
quartiles, the median and the whiskers (the most extreme samples within 1.5
interquartile ranges of the box, Tukey's rule) are computed on the
proportions themselves, zeros included, and then placed on the log axis. A
lower whisker that reaches the 0 line therefore means that the lower fence
of the linear rule falls below zero, as it does for a skewed group; on a log
axis the whiskers can look asymmetric for the same reason. A quartile
between a zero and a small value can lie below the smallest proportion seen.
The mean (star) of a group made mostly of zeros can be orders of magnitude
below every sample; when it falls below the lowest power of ten on the axis
it is not drawn, and its tooltip still gives it.

**What to look for**, on top of the above. Features confined to some
groups: in the figure *Methanobacterium* is in 11 of the 15 produced water
samples (median about 0.6%), but on the 0 line for every deep cutting and all but
one shallow cutting, while *Thauera* is abundant (about 10%) in every
shallow cutting and rare or absent elsewhere. The points show how many
samples carry a feature at all and whether a group's box rests on a few
samples; a box of a group of two or three samples is little more than its
points.

*Show brackets between groups* draws a bracket, with its p-value, above
each pair of groups that differ: for two groups the corrected p-value of
the test, and for several groups the p-values of the post-hoc test chosen
for the analysis. *Significance level* says which pairs get one
(0.05 by default; 1 gives every pair a bracket). Brackets are drawn where
the groups lie side by side along the axis: for one feature, or with one
panel per feature. Brackets take at most about half the height of the plot;
those that do not fit are left out, and a note above the brackets says how
many. Make the figure taller to show them.

*Notched boxes* narrows each box about its median, from the median less
1.57 × IQR / √n to the median plus as much (IQR: the length of the box;
n: the number of samples). As a rough guide, two groups whose notches do
not overlap have different medians. Untick *Show outliers* to leave out the
crosses beyond the whiskers. *Custom axis limits* sets the ends of the value
axis.

Correlation scatter plot
^^^^^^^^^^^^^^^^^^^^^^^^

*Correlation.* One point per sample: the number from the metadata along the
bottom, the feature's proportion up the side, with the least-squares line
and the correlation, its p-value and the number of samples. Points are
colored by the groups of the group field. The line is drawn on top of the
points, so that a dense cloud does not hide it (as in the Mantel and
co-occurrence scatter plots, which draw it the same way).

**What to look for.** Whether the trend is carried by all samples or by one
or two at the end of the range; whether the relationship is a line or a
curve (use Spearman's correlation for curves); and whether the groups
form separate clouds, which can create a correlation across groups that
does not exist within any of them.

*Show confidence band* shades the 95% confidence band of the fitted line:
where the line itself lies with that confidence, which is narrowest at the
mean of the field and widens towards the ends. It is not the range of the
samples. *Band coverage* changes the 95%. Either axis can be logarithmic
and given limits of your choosing (*Axes*).

Under *Font sizes*, **Title** (the feature's name) and **Correlation and
p-value** (the line above the plot) each have a tick box beside their size:
clear it and that line is not written, and the plot takes its room. The
same two boxes are on the other plots of one value against another: the
`Alpha diversity scatter plot`_, the `Mantel test plot`_ (where the second
is **Mantel test**) and the scatter plot of two features of the
co-occurrence plot.

Post-hoc plot
^^^^^^^^^^^^^

*Multiple groups.* Every pair of groups compared for the selected feature,
as an extended error bar plot: mean proportions on the left, the difference
with its confidence interval in the middle, the p-value on the right. See
:ref:`post-hoc-tests` for an example.

As in STAMP 2, the plot starts by showing only the pairs of groups that
differ: *Only pairs that differ (p ≤ 0.05)* in the *Plot*
panel. The level is one minus the *Post-hoc coverage* of the Statistics
panel (0.05 for the default 95% intervals), and the p-values are those of
the post-hoc test, which allow for the number of pairs (except Welch's).
This filter is separate from the filters of the Statistics panel, which
choose features by their test across all groups: here the rows are pairs of
groups for the one feature shown. Untick it to see every pair; the command
line always shows every pair.

*Order* under Sorting puts the pairs in order of their p-values (the
default), their effect sizes or their names, or **As in Groups list**:
the pairs of the first group first, each with the groups after it, in the
order of the Groups list (``--plot-sort-by given``).

Feature tests: all features
---------------------------

These plots show the results of the test of the features, chosen in the
Feature statistics section, for every feature, or for those that pass the
filters.

.. _plot-extended-error-bar:

Extended error bar plot
^^^^^^^^^^^^^^^^^^^^^^^

*Two samples, two groups.* The main result plot of STAMP, and the first
shown for two samples.

.. figure:: images/tg_extended_error_bar.png
   :width: 100%

   Genera that differ between Enterotype 1 and Enterotype 3 (p < 0.05).

Each row is a feature that passed the filters.

* **Left**: the proportion of the feature in each sample, or its mean
  proportion in each group.
* **Middle**: the difference between them (the effect size), with its
  confidence interval. The marker takes the color of the sample or group
  in which the feature is more abundant. The dashed line marks zero: no
  difference. A ratio (two samples, *Ratio of proportions* or *Odds
  ratio*) is drawn as the larger proportion over the smaller, so that every
  marker points right; the axis says *(larger / smaller)*, and the tooltip
  gives the ratio itself as well.
* **Right**: the p-value, labelled by the multiple test correction (see
  :ref:`how plots name p-values <p-value-labels>`).

**What to look for.**

* Rows whose interval is far from zero and narrow: large, well-supported
  differences. Here *Bacteroides* (about 26 points higher in Enterotype
  1).
* Rows whose marker sits on zero with a tiny interval, such as *Slackia*
  here: significant, but too small to matter. An effect size filter removes
  them.
* Long intervals: differences whose size is uncertain.

Rows can be sorted by p-value, effect size or name in the *Plot* panel.

.. figure:: images/ts_extended_error_bar.png
   :width: 100%

   Subsystems that differ between the *Red* and *Black* iron mine samples,
   with Benjamini-Hochberg q-values.

*p-values to show* chooses the corrected or the uncorrected p-values for
the column on the right. *Maximum features*, under Sorting,
keeps a long plot short: it draws the features of largest effect when the
plot is sorted by effect size, and otherwise those of smallest p-value.
Sorted by effect size, features whose effect is not a finite number (a
ratio of zero, whose logarithm is infinite, or no ratio at all) come last. With *Show standard deviations*, a line that would run past the end of the
proportion axis stops there, without a cap at that end.

Multiple comparison plots
^^^^^^^^^^^^^^^^^^^^^^^^^

*Two samples.* Three views of the chosen multiple test correction: a
histogram of corrected p-values; corrected against uncorrected p-values;
and the number of features that would be significant at each threshold.

.. figure:: images/ts_multiple_comparison.png
   :width: 100%

   The Benjamini-Hochberg correction of the iron mine subsystems.

**What to look for.** The right-hand panel helps choose a threshold: here
about 50 features are significant at a q-value of 0.02, and few more are
added until about 0.06. The middle panel shows how much the correction
raised the p-values.

.. _plot-p-value-histogram:

p-value histogram
^^^^^^^^^^^^^^^^^

*Every analysis.* The number of features with p-values in each range, with
an enlarged view of the p-values below 0.05 (the inset, set in from the
top-right corner by a twentieth of the plot's height and width). When no p-value is
that small, as is common for corrected p-values, the inset is empty and
says so.

.. figure:: images/ts_p_value_histogram.png
   :width: 70%

   Uncorrected p-values of the iron mine subsystems.

**What to look for.** If no feature truly differed, p-values would be spread
evenly from 0 to 1, giving a flat histogram. A **peak at the left** means
that some features truly differ; the higher the peak above the flat part,
the more of them. Here the peak is large, so many subsystems differ between
the two samples. A spike at exactly 1 is common with exact tests: rare
features with similar counts in both samples get a p-value of 1.

.. tip::

   A flat histogram with a few small p-values suggests that those p-values
   are mostly chance findings, however small they look. Choose whether to
   show corrected or uncorrected p-values in the *Plot* panel; the
   uncorrected ones show this pattern best.

*Show null expectation* adds a dashed line at the height every bar would
have if the p-values were spread evenly between 0 and 1, as they are when
no feature differs. Bars that rise above it near
zero are the features that do differ.

Scatter plot
^^^^^^^^^^^^

*Two samples, two groups.* Each feature as a point: its proportion in the
first sample or group along the bottom, in the second up the side. Features
on the dashed diagonal are equally abundant in both; points are colored by
the sample or group in which they are more abundant. Bars show 95%
confidence intervals for two samples, and the spread within each group for
two groups (standard deviation, percentiles and others, chosen in
the *Plot* panel). Histograms along the edges show how the proportions are
distributed.

.. figure:: images/ts_scatter.png
   :width: 70%

   Subsystems of the two iron mine samples.

**What to look for.** Points far from the diagonal. R² measures how well
the diagonal describes the points: near 1 means the two profiles are much
alike.

.. figure:: images/tg_scatter.png
   :width: 70%

   Genera of Enterotypes 1 and 3, with the standard deviation of each
   group.

*Log10 axes* spreads out the rare features that crowd the corner of the
plot (zeros are drawn on a line labelled 0 below a break in each axis,
unless excluded by custom limits), and *Custom axis limits* sets the ends of
both axes. *Fold-change lines at* draws
dashed lines where one side is that many times the other (twice, unless
changed). *Most different features to name* writes beside their points the
names of the features furthest from the diagonal; highlighted features are
named too.

Volcano plot
^^^^^^^^^^^^

*All analyses.* Every feature as a point: the effect size along the bottom
(for multiple groups, the measure that goes with the test, which the axis
names: eta-squared, eta-squared (H), Kendall's W or Cramér's V),
and the significance (−log\ :sub:`10` of the p-value) up the side, so that
the more significant a feature, the higher it sits. The y axis reaches only
as high as the most significant feature. The horizontal dashed line marks
the significance threshold (on the command line, the one given with
``--significance``, or 0.05) where it is within the axis; when no feature
reaches it, the line is above the plot and every point is grey. *Y-axis
scale* in the *Plot* panel (``--volcano-y-scale`` on the command line)
draws the p-values themselves on a linear axis instead, from the largest at
the bottom to 0 at the top, which shows how far from the threshold the
features are rather than spreading out the smallest p-values. A ratio (two samples, *Ratio of
proportions* or *Odds ratio*) is plotted as its log\ :sub:`2`, so that
twice and half as abundant lie equally far either side of no effect; the
tooltip gives the ratio itself as well.

.. figure:: images/tg_volcano.png
   :width: 80%

   Volcano plot of the genera of Enterotype 1 against Enterotype 3, with
   Benjamini-Hochberg q-values.

**What to look for.** The interesting features are in the **upper
corners**: large and significant. Points high up but near the middle are
significant but small; points far out to the side but low down are large
but uncertain (often rare, variable features). Here only two genera clear
the line after correction, one in each direction, and both have large
effects.

*Most significant features to name* (``--volcano-label-top``) writes
beside their points the names of the significant features of smallest
p-value; highlighted features are named too. *Only active features*
leaves out the features that fail the filters, and *Custom x-axis limits*
and *Custom y-axis limits* set the ends of the axes.

.. figure:: images/tg_volcano_names.png
   :width: 70%

   The volcano plot with grid lines and the names of the most significant
   genera of Enterotypes 1 and 3.

Feature tests: other methods
----------------------------

Two analyses with a test of their own, independent of the test of the
Feature statistics section and of the community tests.

ANCOM plot
^^^^^^^^^^

*Two groups, multiple groups.* Each feature's W (how many of its log-ratios
with other features differ between groups) against its effect size on the
CLR scale. Features called different are colored and sit above the dashed
cut-off. See :ref:`the statistics page <ancom>` for how to read
it, with an example.

ANCOM is an analysis of its own: its test of the log-ratios, their
significance level and the detection threshold on W (70% of the other
features by default, as in ANCOM 2.1) are in the *Log-ratio tests* group
of the *Plot* panel, after the figure size (and at the top of the ANCOM table, which
always shows the same), and the test, correction and filters of the
Feature statistics section do not apply to it. Choosing the plot runs it (the
status bar shows its progress, with **Cancel**); the **ANCOM table** lists
its result for every feature (see :ref:`ancom-analysis`).

*Features of highest W to name* writes the names of that many features
beside their points; highlighted features are named too. Untick *Show the
line at the W threshold* to leave the dashed line out.

.. _plot-co-occurrence:

Co-occurrence heatmap
^^^^^^^^^^^^^^^^^^^^^

*Two groups, multiple groups, correlation.* The correlation of every pair of
the chosen features across the samples of the analysis (or of one of its
groups): which features rise and fall together. Red cells are positive
correlations, blue negative; features are clustered so that those that
co-vary sit together, in the same order along both axes. An asterisk marks
correlations whose Benjamini-Hochberg q-value (over all the pairs shown) is
below 0.05, optionally only those at least a chosen distance from zero.

The features are the 30 of highest mean proportion (or prevalence), plus any
you name; features present in too few samples can be left out first.
Correlations are Spearman's (default) or Pearson's, of proportions or of
**centred log-ratios** (CLR, recommended; see the caveat below).

.. figure:: images/co_occurrence.png
   :width: 100%

   Spearman correlations of the centred log-ratios of the 25 most abundant
   genera in the 44 coal seam gas samples.

**What to look for.** Red blocks along the diagonal are groups of features
that occur together: here the methanogens of the produced water
(*Methanobacterium*, *Methanocalculus*, *Methanocella*) with *Sporomusa*;
*Pseudomonas*, *Acinetobacter* and *Thauera* with their relatives; and
*Marinobacter* with the Oceanospirillaceae and *Propionigenium*. Blue
between two blocks (here between the last two) means the groups replace
each other, often because they belong to different kinds of sample: a
co-occurrence across a mixture of
environments mostly reflects the environments. Correlate within one group
(*Samples* in the *Plot* panel, ``--group`` on the command line) to see
associations within an environment.

With *Show: Selected feature against all others*, the plot shows the
strongest correlations of the feature selected in the feature table with
every other feature, as bars:

.. figure:: images/co_occurrence_partners.png
   :width: 90%

   The 20 genera most strongly correlated with *Methanobacterium* (CLR,
   genera present in at least 10% of the samples).

With *Show: Selected feature against one other (scatter plot)*, the
plot shows the two features themselves: one point per sample, the selected
feature's proportion along the bottom and the other's up the side, colored
by group, with the least-squares line, the correlation, its p-value and the
number of samples. The other feature is the one chosen under *Against* in
the *Plot* panel, a list of every feature with a box to search it by name.
Its first choice, *Most strongly correlated*, draws the feature most
strongly correlated with the selected one (by size, positive or negative,
among the features the plot correlates); the box then shows that
feature's name. The axes always show proportions, also when centred
log-ratios are correlated.

The *Plot* panel follows the view. *Figure size* sets the cells of the
heatmap, the row height of the bars (with *Fit the figure to its rows*;
*Width* applies either way), or the width and height of the scatter plot.
The scatter plot has settings of its own, those of the `Correlation
scatter plot`_ (the fitted line and its band, markers, log axes and axis
limits, the legend and font sizes), in place of the heatmap's sorting,
significance marks, values in the cells and colors; changing them leaves
the correlation scatter plot as it is.

**What to look for.** A coefficient is one number for a whole cloud of
points; the scatter plot shows what it stands for. A strong correlation
that rests on two or three samples, or on samples in which one of the
features is absent, is weaker evidence than the coefficient suggests, and
groups that form separate clouds can create a correlation that exists
within none of them.

.. warning::

   **Correlations of proportions are biased.** Proportions add up to 100%,
   so when one feature rises the others must fall: two features that do not
   interact at all can appear negatively correlated, and with few dominant
   features the bias is strong. Correlate **centred log-ratios** to remove
   the constraint, prefer features present in most samples (many zeros
   make any correlation unreliable), and treat a correlation as a
   hypothesis, not as an interaction: two features can co-vary because they
   both respond to something else. With many samples even weak
   correlations are significant; set a minimum correlation for the marks.
   See :ref:`co-occurrence` in the statistics guide.

*Only active features* correlates only the features that pass the
filters of the analysis; the features typed under *Always include* are
kept all the same.

Community tests
---------------

These plots show the results of the :ref:`community tests
<community-analysis>`, which compare whole communities rather than single
features: the diversity of each sample, and how alike the samples are in
composition. They use the distance, treatment of the samples and number of
permutations of the Community statistics section of the Statistics panel, and are
drawn again when those change.

The plots of composition place samples so that similar samples are close
together. *Ordination* is the general name for this: a map of many
dimensions (one per feature) squeezed into two that keep as much of the
picture as possible.

.. _plot-alpha-diversity:

Alpha diversity plot
^^^^^^^^^^^^^^^^^^^^

*Two groups, multiple groups.* The diversity of each sample, by group, with
a test of whether the groups differ, named after the p-value: the
**diversity test** of the community tests, chosen in the Community statistics section
of the Statistics panel (``--diversity-test`` on the command line). It is
the Mann-Whitney U test (two groups) or the Kruskal-Wallis H test by
default, since diversity is often skewed, Chao1 and observed features
especially; the t-test or ANOVA, or Welch's tests, can be chosen instead.
The test of the features plays no part. With fields chosen in *Adjust for*,
the test is adjusted for them (a stratified test or ordinal regression in
place of the rank test, the linear model in place of the others), and the
plot names it so. When the samples are paired (*Samples paired by*, in the
Design section; ``--pair-field``), diversity is compared within the
subjects: the Wilcoxon signed-rank test or the paired t-test for two
groups, the Friedman test for more (see :ref:`paired-community-tests`).
The Kruskal-Wallis H test is written with its H statistic and its effect
size, eta-squared (H), before the p-value: *H = 10.633, η²(H) = 0.201, p =
0.031 (Kruskal-Wallis H test)* (see :doc:`statistics`). The same numbers are in the Community statistics section of the
Statistics panel, on the line of the measure the plot draws (the Shannon
index until another is chosen), and
the Community table lists the test of every measure. The
measure (observed features, Shannon, Simpson, Chao1) is chosen in
the *Plot* panel; see :doc:`statistics` for what each means. Whether the
samples are rarefied is chosen in the Community statistics section (``--rarefy``). The
value axis names the measure and the profile level it is of, for example
*Shannon index (Genus)*. The p-value and its test, and the note that the
samples were rarefied, are the notes above the plot: **Notes above the
plot**, under *Font sizes* in the *Plot* panel, sets their size or,
unticked, hides them, as on the ordination plot.

.. figure:: images/mg_alpha_diversity.png
   :width: 80%

   Shannon diversity of the genera of the coal seam gas samples.

**Plot style** in the *Plot* panel (``--box-style`` on the command line)
chooses how the samples of each group are shown; the
:ref:`box plot of features <plot-box-features>` has the same choice.

* **Box**: a box from the first to the third quartile with a line at the
  median, whiskers to the most extreme samples within 1.5 interquartile
  ranges of the box, and crosses for the samples beyond them.
* **Violin**: the distribution of the samples as a smoothed outline, wide
  where samples are many (a kernel density estimate with a Gaussian kernel
  and Silverman's bandwidth, mirrored about the centre). The outline ends
  at the lowest and highest sample, so it never reaches values that no
  sample has. Inside it are a narrow box for the quartiles, a line at the
  median and whiskers as for the box. It shows shapes a box hides, two
  clusters of samples for example, but needs enough samples to mean much:
  with fewer than about ten in a group, prefer the swarm.
* **Swarm**: every sample as a point at its value, moved sideways just far
  enough that points do not overlap (a beeswarm), with a line at the
  median. Nothing is summarised, which suits small groups. If a group has
  more samples than there is room for, its points are squeezed together
  and overlap.

*Show every sample as a point* adds the samples to a box or a violin (a
swarm is nothing but the samples); *Show average of each group* marks the
mean with a star in any style. For two paired groups, *Join paired
samples* (``--box-pairs``) draws a line for every pair from its sample
in the first group to its sample in the second, colored by the group in
which the diversity is higher, as in the :ref:`box plot of features
<plot-box-features>`.

.. figure:: images/mg_alpha_violin.png
   :width: 80%

   The same as violins.

.. figure:: images/mg_alpha_swarm.png
   :width: 80%

   The same as swarms of points.

**Example.** The medians differ a little, but the groups overlap broadly and
the Kruskal-Wallis p-value (the test chosen for these figures) is 0.27: no
evidence that the sample types differ
in diversity. They may still differ in *which* organisms they contain (see
the PCoA of the same samples in :doc:`statistics`).

Under *Groups*, *Order* arranges the groups as in the Groups list,
alphabetically or by their medians. Under *Boxes*, *Horizontal boxes* lays
the boxes on their sides, and boxes can be notched and drawn without their
outliers, as for the `Box plot`_. Under *Styling*, *Label angle* sets the
angle of the names beneath upright boxes and *Show samples in group*
writes the size of each group after its name.

Under *Significance*, *Show brackets between groups* draws a bracket, with
its p-value, above each pair of groups that differ, as on the `Box plot`_.
For two groups the bracket carries the p-value of the diversity test (paired
or adjusted as it was run). For more, the pairs are compared by the post-hoc
test that goes with the diversity test: Dunn's test (Bonferroni) after the
Kruskal-Wallis H test, Tukey-Kramer after ANOVA, Games-Howell after Welch's
ANOVA, and for matched groups (tested by the Friedman test) the Wilcoxon
signed-rank test of each pair, corrected by Holm's method (see
:ref:`post-hoc-tests`). The Community statistics section names the one in
use, on the line *Post-hoc test:* beneath the diversity tests. As on the
box plot of features, these post-hoc
tests are not adjusted for the fields in *Adjust for*. *Significance level*
says which pairs get a bracket (0.05 by default; 1 gives every pair one).

Alpha diversity scatter plot
^^^^^^^^^^^^^^^^^^^^^^^^^^^^

*Correlation.* The diversity of each sample against the numeric field: one
point per sample, colored by the groups of the group field, with the
least-squares line and the correlation (Spearman's or Pearson's, the
method chosen for the analysis in the Feature statistics section; ``--method`` on
the command line), its p-value and the number of samples. With fields chosen in
*Adjust for*, the correlation is the partial correlation, adjusted for
them. The measure is chosen in the *Plot* panel, and whether the samples
are rarefied in the Community statistics section.

**What to look for.** Whether diversity rises or falls along the variable,
and whether the trend is carried by all the samples or by a few at one end
of the range. Observed features and Chao1 rise with the number of sequences
read, so rarefy the samples unless they were sequenced to similar depths.

The confidence band of the fitted line, logarithmic axes and custom limits
are set as for the `Correlation scatter plot`_.

.. _plot-distance-box:

Distance box plot
^^^^^^^^^^^^^^^^^

*Two groups, multiple groups.* The distances between every pair of samples
of each group, and between samples of different groups (the last box),
by the distance of the community tests, with the p-value of PERMDISP from
the community tests in the corner.

.. figure:: images/mg_distance_box.png
   :width: 80%

   Bray-Curtis distances within each coal seam gas sample type, and between
   types.

**What to look for.** Groups whose distances are smaller than those between
groups are distinct communities. A group whose distances are small (here
the shallow cuttings, median about 0.2) is uniform; one whose distances are
large (produced water, about 0.9) is variable, almost as different within
itself as from the other groups. Differences in these boxes are what
PERMDISP tests.

*Show*, under *Distances*, chooses the boxes: the distances **within each
group and between groups** (the default), only those **within each group**,
or only those **between groups**. The groups can be ordered and counted,
and their samples drawn as boxes, violins or swarms, with every distance as
a point and the names beneath the boxes at a chosen *Label angle* (under
*Styling*), as for
the `Alpha diversity plot`_. Untick *p-value*, under *Font sizes*, to
leave out the p-value of PERMDISP, and *Title* to leave out the title.

Mantel test plot
^^^^^^^^^^^^^^^^

*Correlation.* One point per **pair** of samples: the difference in the
metadata number between the two samples along the bottom, the distance
between their communities up the side. Above the plot is the Mantel test of
whether the two are correlated, from the community tests (the distance and
permutations of the Community statistics section, and the correlation chosen for the
analysis in the Feature statistics section).

**What to look for.** A rising cloud of points and a significant Mantel
test: samples that differ more in the number differ more in composition. A
flat cloud, as is common, means composition does not follow the number.
There are many points (one per pair), so the plot can look like a strong
pattern even when the correlation is weak; trust the test, not the eye.

.. _plot-ordination:

Ordination plot
^^^^^^^^^^^^^^^

*Two groups, multiple groups, correlation.* **Method**, in the Plot panel
(``--ordination`` on the command line), chooses how the samples are placed:

* **PCoA** (the default): principal coordinates of a distance;
* **NMDS**: non-metric multidimensional scaling of a distance;
* **db-RDA** (distance-based redundancy analysis) and **CCA** (canonical
  correspondence analysis): *constrained* ordinations, which relate the
  samples to several metadata fields at once (see :ref:`plot-constrained`).

PCoA and NMDS draw the differences between the samples, whatever causes
them, with the community tests above the plot; db-RDA and CCA draw the part
of them that the chosen fields account for, and test how much each field
explains. The distance and the treatment of the samples are those of the
community tests, chosen in the Community statistics section of the Statistics panel
(``--distance`` and ``--rarefy`` on the command line). Colors, shapes, the
legend and the figure size are set in the Plot panel the same way for every
method (see :ref:`ordination-colors`).

Point at a sample, in any of the panels, to see its name, group and the
values that color, shape and size it; click it to show it in the metadata
table, which comes to the front with the sample's row highlighted (see
:doc:`main_window`).

For a **correlation** the samples are colored by the numeric field, on a
color scale, unless another coloring is chosen, and shaped by the groups
of the group field if there is one. PCoA and NMDS then write the Mantel
test of the distances against the field above the plot in place of the
tests of groups, and db-RDA and CCA start with the numeric field as their
explanatory variable (:doc:`example_glacier_streams` has an example).

PCoA
""""

Principal coordinates analysis places the samples so that the distances
between them on the plot match, as well as two or three axes can, a chosen
distance between their communities. PCo1 is the direction in which the
samples differ most, PCo2 the next, at right angles to it, and so on; each
axis gives the share of all variation it captures. Three panels show PCo1
against PCo2, PCo3 against PCo2 and PCo1 against PCo3.

The distance, chosen in the Community statistics section of the Statistics panel
(``--distance`` on the command line), decides what "similar" means:

* **Bray-Curtis** (the default): the share of the abundance two samples do
  not have in common; driven by the abundant features.
* **Jaccard**: the share of features found in only one of the two; who is
  there, not how many.
* **Sørensen**: as Jaccard, with a shared feature counted twice (Bray-Curtis
  of presence and absence); see :doc:`statistics`.
* **Aitchison**: Euclidean distance between centred log-ratios; respects the
  compositional nature of the data, so that rare features count too.
* **Euclidean**: Euclidean distance between proportions. A PCoA of it is
  exactly a principal component analysis (PCA) of the proportions, so this
  is the choice for a PCA. Like Bray-Curtis it is dominated by the most
  abundant features.

Above the plot are the results of PERMANOVA, ANOSIM and PERMDISP, which
test whether the groups differ as a whole: the community tests, which run
whatever plot is shown and are listed in full in the Community table (see
:ref:`community-analysis`); the plot shows them, and *Show community tests*
in the Plot panel hides them. See :ref:`the community tests
<community-tests>` for how to read them. While the tests run, the plot says
so above the samples. With fields chosen in *Adjust for*, the multi-factor
PERMANOVA follows them.

With all three panels shown, the legend of the groups is drawn in the empty
space at the bottom right, below the PCo3 against PCo2 panel, so that it
never covers a sample; *Legend position* in the Plot panel then places it
within that space (upper left, lower right and so on), and a position
outside the plot puts it above, below, left or right of all the panels. If
one of the two smaller panels is switched off there is no such space, and
the legend is placed within the main panel. Each group is shown in the legend by its
marker, its shape as well as its color (by a color bar if *Assign unique
shapes* is unticked and every group is drawn with circles).

.. figure:: images/mg_pcoa_enterotypes.png
   :width: 90%

   PCoA (Bray-Curtis) of the genera of the three enterotypes.

With three or more groups, **pairwise PERMANOVA** follows the three tests:
PERMANOVA between every two groups, on their samples alone, with p-values
corrected for the number of pairs by Holm's method. Up to six pairs are
listed above the plot; with more, the plot says how many of the pairs
differ, and the Community table and the command line list them all (the
table with pairwise ANOSIM and PERMDISP too).

**What to look for.** Whether groups form separate clouds. Here
Enterotype 1 lies to the left along PCo1, which captures 30% of the
variation, Enterotype 2 to the lower right, and Enterotype 3 above them;
PERMANOVA and ANOSIM agree that the groups differ (p = 0.001). If the first
two axes together capture little of the variation, the plot shows only a
small part of the picture.

.. tip::

   Try more than one distance. Groups that separate with Bray-Curtis but not
   with Jaccard differ in the abundance of common features rather than in
   which features they have.

NMDS
""""

Non-metric multidimensional scaling: places
the samples in two dimensions so that the *order* of the distances between
them is kept as well as possible. It makes no assumption about the shape of
the data, and often separates groups more clearly than PCoA. The axes have
no units, and only the relative positions of samples mean anything.

.. figure:: images/mg_nmds.png
   :width: 80%

   NMDS of the coal seam gas samples (Bray-Curtis distance).

Above the plot are the **stress** and, as for PCoA, the community tests.

**Number of starts**, in the *Method* group of the *Plot* panel (active for
NMDS), is how many random layouts are tried besides the one from the PCoA;
the layout of lowest stress is drawn. The default is 20, as vegan's
``metaMDS``; 0 uses the PCoA layout alone, which is quicker on large data
(see :ref:`nmds-stress`).

**What to look for.** First the stress (here 0.16, fair): see
:ref:`nmds-stress`. Then the groups: here the shallow
cuttings form a tight cluster, core samples sit beside them, and deep
cuttings and produced water spread widely.

.. _plot-constrained:

db-RDA and CCA
""""""""""""""

A constrained ordination asks how much of the differences between the
samples some **explanatory variables** account for: water temperature, pH
and glacier coverage, say, or a treatment and a site. It fits the
variables to the samples (a multivariate regression) and places the
samples along the directions the variables explain best, the
**constrained axes**; with fewer such directions than three, the remaining
axes are the main directions of what the variables leave unexplained
(*unconstrained*). Tick the variables under **Explanatory variables** in
the Plot panel (``--constrain`` on the command line, separated by commas);
with none ticked, the field that defines the groups is used (in a
correlation, the field correlated with, which is then shown ticked).

* **db-RDA** (Legendre and Anderson 1999) works on the distance of the
  community tests, as PCoA does: with Bray-Curtis it answers "how much of the
  Bray-Curtis variation do these fields explain?". With the Euclidean
  distance it is an ordinary redundancy analysis (RDA) of the proportions,
  and with the Aitchison distance an RDA of the centred log-ratios. Axes
  are named dbRDA1, dbRDA2 and so on, and the unconstrained ones MDS1, MDS2.
* **CCA** (ter Braak 1986) works on the abundances themselves, compared by
  their chi-square distances, and weighs each sample by its total; the
  distance setting does not apply. Rare features weigh heavily in it. Axes
  are named CCA1, CCA2, and the unconstrained ones CA1, CA2.

A field holding numbers (as for the colors: at least three numbers, making
up 90% of its values) is drawn as an **arrow** from the centre: it points
the way the variable increases, and its length along an axis shows how
strongly it is correlated with that axis (the arrows are stretched together
to fit each panel, so only their lengths relative to each other count).
Pointing at an arrow shows its correlation with each constrained axis. Any
other field is drawn as a cross, labelled, at the **centroid** of the
samples of each of its values. *Explanatory variables (arrows and
centroids)* under Plots to show switches them off. Samples without a value
for every chosen field are left out, and the plot says how many.

Above the plot are what the variables explain together (R², with the
adjusted R² for db-RDA, which allows for the number of variables) and,
unless *Show permutation tests* is unticked, permutation tests (see
:ref:`constrained-tests`): of the whole model, and, with more than one
variable, of each variable given the others. When the variables account
for all the variation among the samples, nothing is left to test them
against: the ordination is drawn, and in place of the tests the plot says
why they cannot be run. These tests are the
ordination's own, of the variables chosen for it, and are not among the
community tests; they use the community tests' number of permutations.

.. figure:: images/glacier_db_rda.png
   :width: 100%

   db-RDA (Bray-Curtis) of the families of the glacier-fed streams on water
   temperature, pH, conductivity and glacier coverage, colored by mountain
   range. Made with ``--plot-type ordination --ordination db-rda --constrain
   Water_temp_C,pH,Conductivity_uS_cm,Glacier_coverage``.

**What to look for.** First how much the variables explain: in the figure,
the four together account for 13.4% of the variation (adjusted R² 0.11),
which is typical of field data, where much of the variation is unexplained.
Then which variables matter given the others (here pH explains most on its
own, 4.5%), and which way their arrows point: samples lying in the
direction of an arrow have high values of that variable. Variables whose
arrows point the same way are correlated, and their effects cannot be told
apart.

*Around each group* outlines the samples of each group in the group's
color (``--group-outline``):

* **Ellipses**: the ellipse of the group's covariance about its centroid,
  drawn to hold 95% of a normal distribution with that covariance (*Ellipse
  coverage* changes the 95%). It is the ellipse of vegan's
  ``ordiellipse(kind = "sd", conf = 0.95)``. A group needs three samples
  that do not lie on one line.
* **Convex hulls**: the smallest outline without dents that holds every
  sample of the group.

An ellipse describes where the samples of a group tend to lie, and is
little moved by one unusual sample; a hull shows the full extent of a
group, unusual samples included. Neither is a test: the community tests
say whether groups differ.

.. figure:: images/mg_pcoa_ellipses.png
   :width: 70%

   The coal seam gas samples with the 95% ellipse of each sample type.

Under *Font sizes*, the labels of three sizes are tick boxes that show or
hide the text they size: *Notes above the plot* (the distance, stress and
tests above the plot), *Explanatory variables* (the names beside the arrows
and centroids of db-RDA and CCA) and *Sample names*, which writes each
sample's name beside its marker (*Truncate sample names to*, under
*Styling*, shortens long ones). The shared features plot has the same tick
box for its note above the plot.

.. _ordination-colors:

Coloring and shaping the samples
""""""""""""""""""""""""""""""""

The ordination plot colors samples by group unless asked
otherwise. **Colors and shapes** in the Plot panel (``--color-by`` and
``--shape-by`` on the command line) offers instead:

* **another metadata field**, for example the host order when the groups
  are host species. A field whose values are text gets a color for each
  value (from the same twenty-color palette, repeating beyond twenty, with
  a note). Fields holding numbers are marked *(numeric)* in the list;
* **a numeric field**, for example latitude or sequencing depth, drawn on a
  continuous color scale (viridis by default; plasma, magma, cividis and
  the heatmap color maps are offered too) with a color bar beside the
  plot. A field counts as numeric when at least three of its values are
  numbers and numbers make up at least 90% of the values given; tick
  *Treat the numbers as categories* to give each number its own color
  instead (a year, say). A **logarithmic** scale suits skewed values such
  as abundances; zeros are then drawn at half the smallest positive value,
  at the foot of the bar labelled 0, and the legend says how many;
* **the abundance of a feature**: its percentage of each sample at the
  profile level, as the bar and box plots show it. Choose *Selected feature*
  to follow the selection in the feature table, or *Feature by name*.

Samples with no value (an empty cell, ``NA``, ``N/A``, ``NaN``, ``null`` or
``None``; for a numeric field also the odd word among numbers) are drawn as
small grey hollow markers, and counted in the legend as *No value*.

**Shape by** gives each value of a second categorical field its own marker:
circle, square, triangle, diamond, hexagon, inverted triangle, star, cross,
plus, triangles pointing left and right, and pentagon. A field with more than
twelve values keeps its own shapes for its eleven commonest values and draws the rest with one shape, listed as
*Other* with a note. Without a shape field, samples colored by anything but
their group keep a shape per group (if *Assign unique shapes* is ticked), so
both can be read from the plot: the shapes the groups have when they are
colored by group, unless two groups would share one (more than eleven groups),
when the groups are given shapes as the values of a field are.

When the samples are colored or shaped by anything but the groups, the
legend has a section for colors and one for shapes, each listing the
values (with the number of samples that have each, as in the figure below,
when *Show samples in group* is ticked under *Styling*; samples without a
value are always counted). *Right of plot* keeps it within the
width of the figure; elsewhere it goes where *Legend position* says, on a
white box in the main panel. Pointing at
a sample shows its name, its group and its values of both fields.

**Drawing order** decides which samples lie on top when they overlap: by
default the highest values are drawn last, so that a few samples with a high
value are not hidden under hundreds with a low one. *Marker size* and
*Opacity* (from 0.02 to 1) under Markers also help with many samples.

.. figure:: images/mg_pcoa_colored.png
   :width: 90%

   PCoA of the coal seam gas samples (Bray-Curtis distance, groups by
   environment) colored by the abundance of *Methanobacterium* on a
   logarithmic scale and shaped by company. Made with ``--color-by
   feature:g__Methanobacterium --color-scale log10 --shape-by Company
   --group-sizes``.

.. important::

   PERMANOVA, ANOSIM and PERMDISP above the PCoA and NMDS always compare the
   **groups of the analysis** (the group field), never the colors or
   shapes; the plot says so when it is colored by something else. To test
   another field, make it the group field, or choose db-RDA with it as an
   explanatory variable.

**What to look for.** Whether the color changes smoothly across the cloud
(the number follows the main axes of variation in composition) or is
scattered (it does not). Here *Methanobacterium* is abundant in the samples
at the top of the PCoA and absent from the cluster on the right.

.. _plot-dendrogram:

Sample dendrogram
^^^^^^^^^^^^^^^^^

*Two groups, multiple groups, correlation.* The samples clustered by the
distance between their communities, as a tree: two samples, or clusters
of samples, are joined where the tree branches, at the distance (along the
axis) at which they were joined. The distance and the treatment of the
samples (rarefied or not) are those of the community tests, chosen in the
Community statistics section of the Statistics panel (``--distance`` and
``--rarefy`` on the command line); the plot uses the distances the distance
box plot computes, so switching between the two computes them once.

A strip beside the leaves gives each sample's group color, and a branch
whose samples are all of one group is drawn in its color; branches that
join samples of different groups are black. In the correlation analysis the
samples are colored by the groups of the group field, if one is chosen.

.. figure:: images/mg_dendrogram.png
   :width: 80%

   The coal seam gas samples clustered by Bray-Curtis distance (average
   linkage, genera), colored by sample type. Made with ``--plot-type
   dendrogram``.

**What to look for.** Groups whose samples sit together in one branch are
distinct communities; here the shallow cuttings form one branch, while the
produced water samples are scattered across the tree, joined to the rest
high up (at distances near 1, sharing almost nothing with them). A sample
joined to the others at the very top differs from all of them, and may be
worth checking. Where a group's samples join, rather than which side of a
branch they are drawn on, is what the tree says: the two halves of any
branch can be swapped without changing it.

.. _ladderized-trees:

Every tree STAMP draws, or uses to order samples, features or groups (the
sample dendrogram, the heatmaps, the distance heatmap, the co-occurrence
heatmap and the composition bar plot's clustered order), is **ladderized**:
at each branch the half with fewer leaves comes first (at the top, or on
the left with the leaves along the bottom), and of two halves with as many
the one joined first. The tree then steps down from its smallest branches
to its largest, and the same data always give the same picture. This is
SciPy's ``dendrogram(..., count_sort="ascending")``.

**Linkage**, under *Clustering* in the Plot panel (``--dendrogram-linkage``),
chooses how the distance between two clusters is measured: **Average
neighbour (UPGMA)** (the default; the mean distance between their samples),
**Nearest neighbour** (single linkage: the closest pair, which tends to
chain samples one after another), **Furthest neighbour** (complete linkage:
the furthest pair, which gives compact clusters), **Centroid** and **Ward**.
Centroid and Ward linkage are defined for Euclidean distances; for
Bray-Curtis, Jaccard and Sørensen distances they are computed by the same formulas,
as SciPy and R's ``hclust`` compute them, and can then join clusters below
an earlier join. The linkage is written above the tree; *Notes above the
plot*, under *Font sizes*, sets the size of that note or, unticked, hides
it (the tree then starts higher), as on the ordination plot.

**Samples** puts the samples **down the right side** (the default, with
their names beside them) or **along the bottom** (``--dendrogram-vertical``),
the tree growing upwards. The names are left out when the leaves are too
close together for names of at least 3 points (the note above the tree says
so; make the figure taller, or wider for samples along the bottom, to bring
them back). The strip of colors stays, so the tree of hundreds of samples
still shows how the groups fall. Under *Figure elements*, *Show sample
names* and *Color branches of one group* can be unticked, and with the
samples along the bottom *Label angle*, under *Styling*, writes their names
at an angle (unticked, they are upright); pointing at a leaf shows its sample and
group.

.. _plot-distance-heatmap:

Distance heatmap
^^^^^^^^^^^^^^^^

*Two groups, multiple groups, correlation.* The distance between every pair
of samples, as a square of colored cells: the same distances as the
`Sample dendrogram`_ and the distance box plot (the community tests'
distance and rarefying, computed once for the three). The samples are
clustered, in rows and columns alike, so that samples with similar
communities sit together, and the tree of the clustering is drawn above and
to the left. Strips beside the trees give each sample's group color, and
the names are written beside the rows and beneath the columns when there is
room for them (at least 3 points). Pointing at a cell shows its two samples
and their distance.

Where the names go, and what they are, is set under *Styling*:

* **Row label position**: tick it to name the rows, **Right** of the cells
  (the default) or **Left** of them, where the names are between the tree
  and the cells. Unticking it, or choosing **None** from the list, leaves
  the rows unnamed, and the cells take the room.
* **Column label position**: the same for the columns, **Bottom** (the
  default), **Top** (between the tree and the cells) or **None**.
* **Column label angle**: tick it to write the columns' names at an angle
  (unticked, they are upright). Names beneath the columns end at their
  column; names above them start there.

*Names*, under *Font sizes*, sets the size of the names and switches those
of the rows and the columns off together.

The cells are square, so the figure's width and height go together: under
*Figure size*, set either and the other is updated to the size the figure
then has (see *Figure size* under :ref:`plot-common-settings`).

.. figure:: images/mg_distance_heatmap.png
   :width: 90%

   Bray-Curtis distances between the coal seam gas samples (genera), clustered
   by average linkage. Made with ``--plot-type distance-heatmap``.

**What to look for.** Dark blocks along the diagonal are sets of samples
with similar communities; when a block's strip is of one color, a group is
a distinct community. Here most shallow cuttings form one dark block, and
so do some of the deep cuttings, while the produced water samples are far
from everything, even from each other (pale rows and columns). The heatmap
shows what the dendrogram leaves out: how close each sample is to every
other, not only where it joins the tree, so a sample that sits between two
clusters is easy to spot.

**Cells** (``--distance-heatmap-groups``) can instead be **Every pair of
groups (mean)**: a cell for each pair of groups, the mean distance between
their samples, and on the diagonal the mean distance between the samples
within each group (a dash for a group of one sample). It answers whether
groups are more alike within than between: a group whose diagonal cell is
darker than the rest of its row is a coherent community.

.. figure:: images/mg_distance_heatmap_groups.png
   :width: 70%

   The same distances by sample type: shallow cuttings are the most alike
   among themselves (0.45), produced water samples hardly more alike than
   samples of different types (0.88). Made with ``--plot-type
   distance-heatmap --distance-heatmap-groups``.

**Order**, under *Sorting*, clusters the samples (or groups) with any of the
linkages of the `Sample dendrogram`_ (``--dendrogram-linkage``), or puts
them **by group, as in the Groups list** (``--distance-heatmap-by-group``),
which leaves out the trees. *Show dendrograms* and their size can be set
when clustered. The values
are written in the cells when they fit (*Values in the cells* under *Font
sizes*, with the number of *Digits*), and the color map can be chosen and
reversed.
**Color bar position** puts the color bar *Above plot* or *Below plot*
(the default), across, or *Left of plot* or *Right of plot*, upright,
with its label running up beside it; the cells shrink to make room for
it. **Notes above the plot**, under *Font sizes*, shows or hides the note
naming the distance and the order, and sets its size.

**Legend position** places the legend naming the groups' colors, for the
heatmap of samples and that of groups alike: outside the plot, next to the trees, names
and color bar on that side, the figure growing only when it has no room
left there; or in the plot, which here is the trees and the cells. The
corner between the two trees, upper left, is empty, and *Best place in
plot* (the default) puts the legend there when it fits, and below the plot
when it does not or there are no trees. In the other places in the plot
the legend lies over a tree or the cells, on a white box. *Show group
colors*, under *Figure elements*, takes away the strips of group colors
at the leaves of the trees (beside the rows and above the columns), and
the legend with them; the cells take the room.

The heatmap of samples draws at most 1000 samples;
above 200, pointing at a cell no longer shows its samples, to keep the
figure light.

Exploratory plots
-----------------

These plots show the samples as they are. No test lies behind them, so the
choice of test, the correction and the community settings do not change
them (some can be limited to the features that pass the filters).

.. _composition-palettes:

Composition bar plot
^^^^^^^^^^^^^^^^^^^^

*All analyses; the first plot shown for two groups and multiple groups.*
Each sample (or each group's mean) as a stacked
bar of its most abundant features; the rest are added up as *Other*, and
the sequences that are unclassified at the profile level are drawn as
*Unclassified* at the top of the bar. The bars are percentages of the whole
sample, also when a parent level is set, so that each adds up to 100%.

*Unclassified* holds both the unclassified sequences that are counted in
the totals but set aside (the default *Unclassified* setting, "Use only for
calculating feature proportions") and features named unclassified, when
they are kept as features or pooled. With "Remove unclassified features"
there is nothing unclassified to draw. *Other* is mid grey and
*Unclassified* light grey; the color of *Unclassified* can be changed in
**Settings > Preferences**.

.. figure:: images/mg_composition.png
   :width: 100%

   Genus composition of the enterotype samples, grouped by enterotype. The
   colored strip beneath the bars shows each sample's group, and each group
   is named beneath its bars. Much of each sample is unclassified at the
   genus level (light grey, at the top).

**What to look for.** Features that dominate some groups: here *Prevotella*
(red) is abundant in most samples of Enterotype 2 (orange strip) and rare
elsewhere, and *Bacteroides* (the blue segments) makes up more of the
Enterotype 1 samples.

For a **correlation** the samples form one row in the order of the
numeric field, smallest first, so that a change in composition along the
field can be seen; **Order** set to **Metadata field**, with a field
chosen, orders them by that field instead.

The *Plot* panel sets:

* **Number of features**: how many of the most abundant features have a
  color of their own; the rest are added up as *Other*.
* **Show Other** and **Show Unclassified** (both ticked by default): untick
  one to leave that part off the bars. The axis then reaches only as high
  as the tallest bar drawn (40%, say, rather than 100%), so the features
  shown fill the plot.
* **Group order**, under Bars (``--composition-group-order``): **As in
  Groups list** (the default; the order of the Groups list of the Data
  panel), **Alphabetical**, **Composition** (groups whose mean
  profiles are alike side by side, by an average-linkage clustering of the
  means) or **Dominant feature** (the highest mean proportion of the most
  abundant feature first). With a bar for each group it orders the bars;
  with a bar for each sample, the groups' runs of bars.
* **Show samples in group**, under Styling: write each group's number of
  samples after its name, *Core (8)*, beside a group's bar or where the
  bars of its samples are named by group.
* **Sample order**, under Bars, within each group:
  **Composition** (the default), so that samples with similar profiles
  stand side by side (the leaf order of an average-linkage clustering of
  their proportions); **Sample name**, alphabetically; **Dominant feature**,
  by the proportion of the most abundant feature, the lowest in the stacks,
  from highest to lowest; **Metadata field**, by the value of the field
  chosen beneath it (as numbers, smallest first, when every value is a
  number, and otherwise alphabetically; samples without a value last); or
  the **Order in the profile file**.
* **Space between groups**, in points, to set the groups' bars apart.
* **Labels for**: **Each group** (the default) names each group once,
  beneath the middle of its bars, tilted at 30 degrees (more steeply where
  neighbouring names would overlap); **Each sample**
  names every bar, across where the names fit and upright where they do
  not; **None**.
* **Label angle**: tick it to write the names at an angle of your choosing,
  from 0 (across) to 90 degrees (upright).
* **Field to plot**: proportions (%), or **Raw values**, the counts
  themselves, so that the height of a bar is the number of sequences of the
  sample (for groups, the mean count).
* **Horizontal bars**: lay the bars on their sides, with the names to their
  left; useful for many samples with long names. The stacks then run from
  left to right, so the list of features starts with the most abundant and
  ends with *Other* and *Unclassified*, the reverse of upright bars, whose
  list follows the stacks from the top down.
* **Palette**: the colors of the features, each palette listed with its
  number of colors. A palette starts again from its first color when
  more features are drawn than it has colors.

  - **Standard** (18): matplotlib's "tab20" without its greys, nine strong
    colors and then a pale shade of each.
  - **Classic** (18): Tableau's classic "Tableau 20" without its greys,
    each strong color followed by its pale shade.
  - **Classic muted** (18): Tableau's softer "Tableau 20" of version 10,
    without its greys.
  - **Paired** (12): ColorBrewer's 12-class "Paired", six pairs of a pale
    and a strong shade.
  - **Pastel** (11): ColorBrewer's "Set3" without its grey.
  - **Vivid** (8): ColorBrewer's "Set1" without its grey.
  - **Color-blind safe** (9): Paul Tol's "muted" scheme.
  - **Viridis**: steps along Viridis, one color per feature, darkest for
    the most abundant.
  - **Spectral**: steps along ColorBrewer's "Spectral", one color per
    feature, from red for the most abundant through pale yellow to blue.
* **Legend position**: the list of features *Right of plot* (the
  default) or *Left of plot*, within the width of the figure, *Above plot*
  or *Below plot* (centred, in as few rows as fit the width, each column
  as wide as its longest name), in a place
  in the plot, on a white box over the bars, or *None*; see
  :ref:`plot-common-settings`.

.. _plot-heatmap:

Heatmap
^^^^^^^

*Two groups, multiple groups, correlation.* Proportions of features (rows)
as colors, in a column for each sample or for each group. **Columns**, at
the top of the Values settings in the Plot panel, chooses which:
**Samples** (the default) or **Groups (a summary of each)**
(``--heatmap-columns`` on the command line). The analyses of correlation have
only samples. Each choice keeps its own settings, so switching back and forth
loses nothing.

A column for each sample
""""""""""""""""""""""""

Samples and features are clustered so that similar
ones sit together, with the tree of the clustering (dendrogram) along the
edges, ladderized (see :ref:`ladderized trees <ladderized-trees>`). The colored strip above the samples shows their groups.

.. figure:: images/mg_heatmap.png
   :width: 90%

   Genera of the enterotype samples, clustered by average linkage.

**What to look for.** Whether samples of a group cluster together (here
most of the Enterotype 2 samples, rich in *Prevotella*, form one
branch), and blocks of
color marking features typical of a group. By default the 25 most abundant
features are shown; the *Plot* panel can show all features or limit it to
the active features, change the clustering method and the colors.
*Labels for* (``--heatmap-labels``) names each sample beneath its column
(the default), each group, or nothing. Group names are written once beneath
each run of neighbouring samples of the group, so with clustered samples a
group can be named several times.
For a correlation, the strip shows the groups of the group field, and with
the clustering of the samples switched off the samples stand in the order
of the numeric field, smallest first.
It draws at most 1000 samples and 1000 features; for more samples,
:ref:`a column for each group <plot-group-heatmap>` summarises each group.

The *Plot* panel also sets:

* **Fit the figure to its cells**: give the width and height of a cell
  instead of the size of the figure, which then grows with the numbers of
  samples and features.
* **Most abundant features**: draw only that many features, those of
  highest mean value (25 by default; untick it for all). On the command
  line every feature that passes the filters is drawn.
* **Standardise each feature (z-scores)**: color each feature by how far
  each sample lies from the feature's own mean, in standard deviations.
  Rare and common features are then equally easy to read, and the
  clustering groups features that rise and fall together whatever their
  abundance.
* **Color scale**: linear, or logarithmic (log10), which shows differences
  among rare features that a linear scale leaves the same pale color.
  Values below *Smallest value shown* are drawn in its color; the samples
  and features are then clustered by the logged values.
* **Show zeros in grey**: tell features that are absent apart from those
  that are merely rare.
* **Values in the cells**: write each value in its cell.
* **Second color bar**, under Sort columns: a second strip above the
  samples, beneath that of the groups, colored by a metadata field of your
  choosing. A field of names gets a color for each name; a field of
  numbers with more than six different values is colored along a scale.
* **Label angle**: the angle of the names beneath the columns.

.. _plot-group-heatmap:

A column for each group
"""""""""""""""""""""""

*Two groups, multiple groups.* With **Columns: Groups (a summary of each)**
(``--heatmap-columns groups``), one column per **group** instead of per
sample, so it stays readable however many samples there are (the heatmap of
samples stops at 1000). Each cell summarises the feature in the group's
samples, chosen in the *Plot* panel:

* **Mean**, **median** or **maximum** proportion (%), or
* **Prevalence**: the percentage of the group's samples in which the feature
  is present (above zero, or at least a minimum proportion that you set).

Only the samples of the analysis count: samples switched off, left out by
the sample filter or outside the chosen groups are in neither the values
nor the number of samples shown after each group's name. With a parent
level, proportions are taken within the parent (species within their
genus, say); a sample without the parent counts as 0 for its children, so
the mean and median are over all the group's samples and prevalence is the
share of all its samples, not only of those that have the parent. Cells that are exactly zero are grey, apart from the color
scale; on a logarithmic scale, values below the smallest value shown take
its color. The rows are the features of highest mean proportion (50 by
default; *Only active features* restricts them to those that pass the
filters). Rows and columns can be clustered, the groups ordered and
labelled by a coarser metadata field (*Label groups by field*),
alphabetically or as in the Groups list, and the values can be written in
the cells.

.. figure:: images/mg_group_heatmap.png
   :width: 60%

   Mean proportions of the 30 most abundant genera in the four coal seam
   gas sample types, on a logarithmic scale, the groups ordered by *Core vs.
   Water*.

**What to look for.** Features confined to some groups: here the
methanogens (*Methanobacterium*, *Methanoculleus*, *Methanocalculus*) are
abundant in produced water and absent (grey) from some or all of the three
kinds of core sample, while *Pseudomonas* and *Acinetobacter* are most
abundant in the cores and cuttings. The mean
is pulled up by a few samples with a bloom; compare it with the
**median** (the typical sample) and **prevalence** (how many samples have
the feature at all): a high mean with a low prevalence marks a feature that
is abundant in a few samples only. The same summaries, cell by cell, can be
written to a table from the command line (``--heatmap-table``).

*Label angle* writes the group names beneath the columns at an angle of
your choosing instead of upright.

.. _plot-map:

Map of sample locations
^^^^^^^^^^^^^^^^^^^^^^^

*Two groups, multiple groups, correlation.* Each sample placed on a map of
the world or a region by its latitude and longitude, two metadata fields in
decimal degrees (``-1.95`` or ``1.95S``; south and west are negative; a
value whose letter contradicts its sign, such as ``-1.95N``, is left out). The
fields are found by name (``Latitude``/``Lat`` and
``Longitude``/``Lon``/``Long``/``Lng``, in any case) or chosen in **Sample
locations** (``--map-lat-field`` and ``--map-lon-field``). Samples without
both are left out and counted above the map, as are samples outside the area
shown. The map does not depend on the test, and follows the sample filter.

.. figure:: images/mg_map.png
   :width: 95%

   The enterotype samples, one marker per site, sized by the number of
   samples and colored by the mean proportion of *Bacteroides* there. Made
   with ``--plot-type map --color-by feature:Bacteroides``. The example data
   has no coordinates; ``Enterotypes.metadata.locations.tsv`` places each
   study's cohort at a city of its country, for illustration only.

**Sites.** Many samples are often taken at one place (a farm, a zoo, an
island). By default (*One marker per site*) samples whose coordinates fall in
the same cell of a grid are drawn as one marker: the cell is chosen so that
samples less than about 3 points apart on the page are merged (2° for a world
map 7 inches wide, 0.5° for a continent), or set by hand in degrees (*Site
size*, ``--map-site-precision``). Samples of different colors (or shapes)
at a site get a marker each, drawn largest first so that all stay visible.
Pointing at a marker lists the number of samples, where they are, their
groups and values, and the first few names. Without aggregation each
sample has a marker of its own; *Spread the samples of a site*
(``--map-jitter``) then arranges the samples at one place in a small spiral
around it instead of piling them up.

**Colors and shapes** are chosen as for the ordination plots (see
:ref:`ordination-colors`): the groups, a metadata field, a number on a
color scale (linear or logarithmic), or a feature's proportion;
**Shape by** a categorical field. A site colored by a number takes the
mean (or maximum, *Value of a site*) of its samples' values.

**Sizes.** Markers are sized by the number of samples at the site (the
default), a numeric field or a feature's abundance (the mean at the site),
or all the same. The area of a marker grows in proportion to the number,
from the smallest size to the largest (``--marker-size`` and
``--map-max-marker-size``, in square points), or with its logarithm
(*Logarithmic sizes*). The legend of sizes, headed *Samples* for the number
of samples, shows the smallest, middle and largest values.

**Styling.** The legend of colors and shapes gives, after the name of
each group (or each value of the field the markers are colored or shaped
by), the number of its samples that have a place on the map; clear *Show
samples in group* (``--no-group-sizes``) to leave the numbers out. *Truncate
group names to* shortens long names in that legend (50 characters to begin
with).

**The map.** *Area*: around the samples (the default: their spread with a
margin, rounded to whole degrees; the whole world when they are spread over
much of it), the world, a continent (Europe, Africa, Asia, North America,
South America, Oceania), or a box of longitudes and latitudes
(``--map-extent -10,30,35,60`` for west, east, south, north). *Projection*:

* **Equal Earth** (the default): areas are true everywhere, so regions far
  from the equator are not enlarged;
* **Robinson**: a familiar compromise for world maps;
* **Equirectangular**: longitude and latitude as x and y;
* **Mercator**: shapes are true locally but areas grow towards the poles;
  cut at 85°.

The width of the figure is set and its height follows from the shape of the
area. The world is drawn inside the outline of the projection; smaller
areas in a rectangle with lines of longitude and latitude labelled along the
bottom and left. Coastlines, countries and large lakes come from `Natural
Earth <https://www.naturalearthdata.com/>`_ (public domain): the 1:110
million outlines for maps wider than 90° of longitude and the more detailed
1:50 million ones for smaller areas (*Detail*, ``--map-resolution``). The
sea color, the outlines and the lines of longitude and latitude can be
switched off.

.. note::

   Natural Earth draws borders as they are administered (*de facto*), for
   example in Kashmir, Crimea and Western Sahara; they are shown for
   orientation only and imply no position on any dispute. The outlines are
   simplified, so a sample on a small island or right on a coast may appear
   just off the land at 1:110m.

**What to look for.** Whether the groups or the values follow geography:
samples of a group clustered in one region, or a feature abundant at some
sites and absent from others. Keep in mind how many samples each site stands
for (the marker size): a striking color at a site with one sample says
little. Sites close together can hide each other on a world map; choose a
region or set a smaller site size to separate them.

The map has two legends: one of the colors and shapes of the markers and
one of their sizes. Under *Legend position*, **Colors and shapes** and
**Sizes** put each right of the map (the default), left of it, above or
beneath it (centred), in a place in the map, on a white box, or nowhere.
Put in the same place the two are one legend, the sizes under the colors
and shapes; otherwise each goes where it is asked to, so the groups can be
listed beneath the map with the sizes in a corner of it, or one shown
without the other. The names of the groups, or of the values of the field
that colors the markers, are listed without a heading; a color scale
keeps its label, and the shapes the name of their field. Above or beneath
the map the sections of a legend go side by side across the figure where
they fit, and a long section's entries in several columns, to keep the
legend short; the ordination plot's legend of colors and shapes does the
same.

**Notes above the map**, under *Font sizes*, sets the size of the notes
above the map (the samples and sites, and the samples left out) or,
unticked, hides them, and the map moves up into their room.

.. _plot-prevalence-abundance:

Prevalence-abundance plot
^^^^^^^^^^^^^^^^^^^^^^^^^

*Two groups, multiple groups.* One point per feature: across, its **mean
proportion** on a logarithmic axis; up, its **prevalence**, the
percentage of samples in which it is present (above zero, or at least the
minimum proportion set in the *Plot* panel). This is an occupancy-abundance
plot. The mean is over all of a group's samples, counting a sample without
the feature as zero, or (*Mean proportion over*) only over the samples where
it is present. Features absent from a group are not drawn for it. Only the
samples of the analysis count, as for the heatmap of groups, and the features
are those of the profile level, with unclassified sequences treated as
chosen; *Only active features* restricts them to those that pass the
filters.

Three views:

* **One panel per group** (the default), on the same axes, so that a feature
  can be followed from group to group;
* **All groups in one panel**, colored by group, or one chosen group;
* **Specificity**: each feature once, at the group where it is most
  prevalent. Its *specificity* is its prevalence there minus its highest
  prevalence in any other group, in percentage points: 0 for a feature found
  as often elsewhere, 100 for one in every sample of one group and none of
  any other. Features at or above a threshold (50 by default) take the
  color of their group; the rest, shared between groups, are grey.

In the first view, *Panel order* (``--prevalence-group-order``) arranges
the panels: **As in Groups list** (the default), **Alphabetical**, or
**Most features first** (the group with the most features present first).

The selected feature, features typed in the *Plot* panel and those of the
highlight control are drawn in red and named; pointing at any point gives
its numbers. A name stays inside its panel, beside its point where there
is room, and otherwise at the nearest place clear of the other names, the
points and the legend, joined to its point by a thin line.

.. figure:: images/mg_prevalence_abundance.png
   :width: 80%

   Genera of the coal seam gas samples, one panel per sample type, with
   three genera highlighted.

.. figure:: images/mg_prevalence_specificity.png
   :width: 70%

   The same genera in the specificity view.

**What to look for.** The upper right holds the core community of a
group: features in most of its samples and abundant. A feature high in one
panel and low or missing in the others is a specialist of that group; one
in the upper right of every panel is shared by all. Here *Pseudomonas* is
in every core and cutting and nearly every produced water sample, while
*Methanobacterium* is in 73% of the produced water samples, half of the
cores, one shallow cutting and no deep cutting. Prevalence and abundance usually rise together; a feature far to the
right of the cloud at a given prevalence is abundant where present (a
bloom), and one far to the left is widespread but rare. Beware small groups:
in a group of two samples every feature has a prevalence of 0, 50 or 100%,
so many features look like perfect specialists of it in the specificity
view by chance. ``--prevalence-table`` on the command line writes the
numbers behind the plot.

Profile bar plot
^^^^^^^^^^^^^^^^

*Two samples.* The proportion of the most abundant features in both
samples, side by side, with 95% confidence intervals; a star marks
features that differ significantly.

.. figure:: images/ts_profile_bar.png
   :width: 100%

   The most abundant subsystems of the two iron mine samples.

*Order* orders the features by their abundance in the first
sample (the default) or the second, by the difference between the samples,
by p-value or by name. *Log10 axis* draws the bars on a log10 axis (a
feature absent from a sample is a short bar up to the line labelled 0 below
the axis's break, with its confidence interval), and *Label angle* sets the
angle of the feature names.

Rank-abundance curves
^^^^^^^^^^^^^^^^^^^^^

*All analyses.* Each sample's (or group's) features ordered from
the most abundant to the least, against their proportion on a logarithmic
scale. A correlation has no groups, so by default it draws a curve for each
sample.

*Curves for* chooses what a curve stands for (``--rank-curves`` on the
command line; two samples have no groups, so no choice):

* **Each sample** (``samples``, as the plot starts): the proportions of the
  features found in the sample.
* **Each group (mean)** (``groups``): the mean proportion of each feature
  over every sample of the group, a sample without the feature counting as
  zero. A feature found in any sample of the group is on its curve, so the
  curve is as long as the group has features, and a feature found in one
  sample of seven is drawn at a seventh of its proportion there.
* **Each group (median)** (``group-medians``): the median proportion of
  each feature over every sample of the group, the samples without the
  feature again counting as zeros. A feature that fewer than half of the
  group's samples have has a median of zero and is left off the curve,
  which therefore shows the features typical of the group and is not
  lengthened or pulled about by what a single sample holds. A group none of
  whose features is in half of its samples has no curve. The medians of a
  group need not add up to 100%.

Neither group curve is the average of the curves of the group's samples:
rank 5 is the feature that is fifth by its mean (or median) in the group,
which may be a different feature in each sample. Hovering over the start
of a curve gives the number of features on it and the largest proportion.

Each axis has a scale of its own, *X-axis scale* and *Y-axis scale* under
*Axes* (``--rank-x-scale`` and ``--rank-y-scale`` on the command line):
**Linear**, **Log2** or **Log10**. The plot starts with the ranks on a
linear scale and the proportions on a log10 scale. A logarithmic scale of
the ranks spreads out the few most abundant features and draws the long
tail of rare ones together, which suits profiles of hundreds or thousands
of features; with both axes logarithmic, a community whose abundances
follow a power law is a straight line. Log2 and log10 give curves of the
same shape and differ in their ticks, at powers of two or of ten (a log10
scale of the ranks also has ticks at 2 and 5 times each power, and ends at
the first of them beyond the last rank). The axis title names the scale. A
linear scale of the proportions starts at zero; a logarithmic one has no
zero and starts below the smallest proportion drawn.

.. figure:: images/mg_rank_abundance.png
   :width: 80%

   Rank-abundance curves of the phyla in each coal seam gas sample type.

Curves drawn later cover those drawn earlier, and with many samples the
curves of one group can hide those of another. Clicking a group in the
legend selects its samples (as in every plot) and draws their curves last,
**above the others**; clicking it again puts the curves back in their
order. The same goes for any samples selected: by clicking the end of a
curve, or their rows in the Metadata table. With a curve for each group
(of means or of medians), the curve of a group is raised when any of its
samples is selected.

**What to look for.** A **steep** curve is a community dominated by a few
features; a **flat**, long curve is an even community with many features.
Here produced water has the longest, flattest tail: more phyla, more
evenly represented.

.. _plot-rarefaction:

Rarefaction curves
^^^^^^^^^^^^^^^^^^

*All analyses; needs counts, except the curves by number of samples.* The
number of features expected if fewer sequences had been read. Each curve rises steeply at first, as common
features are found, and flattens as only rare ones remain to be found.

.. figure:: images/mg_rarefaction.png
   :width: 90%

   Rarefaction curve of every coal seam gas sample.

**What to look for.** A curve that has **levelled off** belongs to a sample
sequenced deeply enough to find most of its features. A curve still rising
steeply means more sequencing would find more features, and its count of
features is an underestimate. Compare samples at the same number of
sequences (a vertical line), not at their ends: samples that were sequenced
more deeply always end higher.

The *Plot* panel draws a curve for each sample, for each group's pooled
sequences, or for each group **by number of samples**: how many features
would be found with fewer samples.

.. figure:: images/mg_rarefaction_accumulated.png
   :width: 80%

   Features found against number of samples, for each sample type.

Here no curve has levelled off: more samples of any type would find more
features.

The axis of features names the profile level, for example *Expected
features (Genus)*. Curves by number of samples only ask which features each
sample has, so they are also drawn for a profile without counts of
sequences (proportions, coverages); the curves against sequences are not,
since a sample cannot be rarefied without them.

**Truncate to the smallest sample** ends every curve against sequences at
the number of sequences of the smallest sample (or pooled group), where the
curves can be compared. Curves by number of samples have no such end: there
the setting rarefies every sample to the number of sequences of the
smallest before its features are counted, so that a deeply sequenced sample
does not add more features than a shallow one. A feature then counts in a
sample by the chance that it is still found at that depth, and the curves
are lower. Either use needs counts of sequences: for a profile of
fractional values the samples have no number of sequences to be brought
to, so the setting is greyed and the curves by number of samples are drawn
from the samples as they are.

For curves against the number of sequences, the *Plot* panel also offers:

* **Log10 x-axis**, which spreads out the steep start of the curves;
* **Show standard error band**: a band of one standard error either side
  of each curve. The standard error is that of the number of features in a
  random subsample of the sequences (Heck, van Belle and Simberloff 1975),
  as vegan's ``rarefy(se = TRUE)`` gives it. It is zero at the full depth
  of a sample, where nothing is left to chance;
* **Mark a number of sequences**: a vertical line at a depth of your
  choosing, such as the depth the samples are rarefied to, at which to
  compare the curves.

*Line width* sets the width of the curves.

Sequence histogram
^^^^^^^^^^^^^^^^^^

*Two samples.* How many features have each number of sequences, in each
sample.

.. figure:: images/ts_sequence_histogram.png
   :width: 60%

**What to look for.** If most features have only a few sequences, as in the
*Black* sample here, many will be too rare to test reliably; consider the
sequence filter, or a test suited to small counts such as Fisher's.

Shared features plot
^^^^^^^^^^^^^^^^^^^^

*All except correlation.* Which features each group has, and which they have
in common. Two filters in the *Plot* panel decide when a feature counts as
present in a group and when as absent from it:

* **Presence filter** (on by default): present if found in at least a
  chosen share of the group's samples (50% by default). Without it, present
  if found in any of them.
* **Absence filter** (off by default, and only with the presence filter):
  absent if found in less than a chosen share of the group's samples (50%
  to begin with). A feature that is neither present in a group nor absent
  from it is left out, and the note above the plot says how many were.
  Without it, a feature is absent wherever it is not present.

With the presence filter at 80% and the absence filter at 10%, for
example, a feature counted for one group alone is in at least 80% of that
group's samples and less than 10% of every other group's, which picks out
features both common to some groups and rare in the rest.

The **UpSet plot** works for any number of groups. Each column is one
combination of groups, marked by the dots beneath it; its bar is the number
of features present in exactly that combination, on an axis titled with
the profile level the features are of (*Genus*, say). Without the absence
filter, a feature counted for one group alone is common in that group and
below the presence share in the others, not necessarily missing from them;
the tooltip of each bar says so ("Common to Tien Shan: in >=50% of its
samples and <50% of samples from other groups") and lists the features.

.. figure:: images/mg_shared_upset.png
   :width: 90%

   Genera of the four coal seam gas sample types. The number beside each
   group is how many genera it has.

**Example.** 21 genera are common (in at least half the samples) only in
deep cuttings and 19 only in core; 5 are common to core and deep cuttings
only; just one is common to all four sample types (the last column).

For two or three groups, a **Venn diagram** can be drawn instead. Each
circle is filled with its group's color, half see-through, so the areas
the groups share show as a mix of their colors.

*Group order* (``--shared-group-order``) arranges the groups, the rows of
the UpSet plot and the circles of the Venn diagram: **As in Groups list**
(the default), **Alphabetical**, or **Most features first**.

Three tick boxes, all ticked to begin with, choose the numbers that are
written and whether the bars stand on grid lines. The first is under *Font
sizes*, beside the size of the numbers; the others are under *Styling*:

* **Counts above the bars** and **Counts in the Venn diagram**
  (``--no-shared-counts`` leaves them out): the number of features of each
  combination of groups, above its column of the UpSet plot (the bars then
  take the room of the numbers) or in its area of the Venn diagram.
  Pointing at a column or an area still gives the number and lists the
  features.
* **Show number of group features** (``--no-shared-group-counts``): the
  number of features present in each group, in parentheses after the
  group's name.
* **Show grid lines** (``--plot-grid`` on the command line): pale
  horizontal lines across the bar plot of the UpSet form at the ticks of
  its axis of features, behind the bars. Ticked to begin with, as in the
  other plots; a Venn diagram has no axis, so the box is greyed for it.

.. figure:: images/tg_shared_venn.png
   :width: 70%

   Genera of core and produced water samples.
