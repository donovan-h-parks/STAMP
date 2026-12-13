The main window
===============

.. figure:: images/gui_main_window.png
   :width: 100%

   The STAMP window: the Data, Statistics and Plot tabs (left), the plot
   (centre), the Features panel (right) and the Results panel (bottom).

The plot is always in the middle. The other parts of the window are panels
that can be moved around it (see `Arranging the window`_); the sections
below describe them where STAMP first puts them.

Drop-down lists of names from the data (metadata fields and their values,
groups, samples and features) are in alphabetical order, without regard to
case and with numbers in numeric order (*S2* before *S10*), whatever their
order in the files. Lists of choices (tests, corrections, orders, the
levels of the hierarchy) keep their own order.

A drop-down list of more than ten choices opens with a **Search** box at
its top, which takes what is typed from the moment the list opens. Typing
keeps the choices whose names contain the text, whatever its case, with
those that start with it first; Enter chooses the first of them, and Esc
closes the list with nothing changed. Such a list opens at the choice made
now, and keeps its height as the choices listed change. This holds for
every list of the window: the panels (*Sample 1*, *Group field*), the bars
above the tables (the field and the value of the Metadata table's filter),
the Highlight boxes, the *Plot* panel and the Assistant. In a list of
boxes to tick (*Adjust for*), Enter ticks the first field listed, or
unticks it, and the list stays open for the next.

Data (left)
-----------

The *Data*, *Statistics* and *Plot* panels share the left of the window as
tabs: click a tab to bring it to the front.

* **Parent level**, **Profile level** and **Unclassified** choose what is
  analysed; see :doc:`input_files`. **Profile table** below them opens the
  table of the profile itself (see `Tables`_ below) and brings it to the
  front.
* **Group field** chooses the metadata field whose values form the groups.
  Each group is listed beneath it, in the **group list**, with its number
  of samples switched on. Untick a
  group to switch all its samples off: they leave every analysis and plot
  (the two-sample and correlation analyses too) and are unticked in the
  metadata table, where they stay off, whatever the group field, until the
  group is ticked again or they are ticked there. A group is ticked while any
  of its samples is switched on. A group with a single sample is ticked, but
  the multiple-group tests cannot use it: they leave it out and say so in
  the Statistics panel (how many such groups there are, with the names of
  up to three; point at the note for more of them). Unticking *Group 1* or *Group 2* of the two-group
  analysis keeps it chosen: the analysis says the group has no samples
  switched on, and ticking it again brings the comparison back. Click a
  group's color to change it; the color is
  used in every plot, and **Palette** then shows *Custom*. The groups are listed alphabetically; to put them in
  another order (*low*, *medium*, *high*, say), drag a group by the handle
  of six dots at the left of its row and let it go where the line shows.
  Tables, legends and plots then list the groups in that order. A group
  has the color and the marker shape of its place in the list (the first
  group listed the first color of the palette and a circle, the second the
  second color and a square, and so on), so a group that is moved takes
  those of its new place, and so do the groups it passes. A color you
  chose for a group by clicking its swatch stays with that group. Nothing
  is computed again: no test depends on the
  order of the groups, and the community tests and ordinations take the
  samples with the groups in alphabetical order whatever order they are
  listed in, so their results (and the samples' places in a PCoA or
  NMDS) stay as they are. **Edit > Undo** puts the order back, and choosing
  another group field starts alphabetically again. **Metadata table**,
  beneath the groups, opens the table of every sample with its metadata
  and brings it to the front.
* **Palette**, beneath the group field, chooses the colors of the groups:
  *Standard*, STAMP's twenty group colors, or one of the lists of colors
  the composition bar plot offers for features (*Classic*, *Classic muted*,
  *Paired*, *Pastel*, *Vivid*, *Color-blind safe*; see
  :ref:`composition bar plot <composition-palettes>`), each listed with its
  number of colors. The groups take the colors in the order they are listed in,
  and start again from the first after
  the last. Once a group's color has been chosen by hand the palette shows
  *Custom*, which cannot be chosen from the list; choosing a palette again
  colors every group from it and sets aside the colors chosen. The
  palette is kept when another group field is chosen.
* **Sample filter** chooses the samples of every analysis by a metadata
  field: pick a field, then untick the values whose samples should be left
  out (each value is listed with its number of samples; *All* and *None*
  tick or untick them all). Samples left out take no part in any analysis
  or plot, including group statistics, distances and ordinations, and are
  not offered in the two-sample lists; groups left without samples
  disappear from the list of groups. The number of samples kept is shown
  beneath the values. Choose *None* as the field to keep every sample again.
  Loading other metadata or another profile clears the filter. The command
  line does the same with ``--where`` (see :ref:`cli-sample-filter`).

Plot (centre)
-------------

Beneath the plot are:

* the **plot selector**, listing the plots available for the current kind of
  analysis under five headings, by the analysis whose results they show:
  the tests of the features (the selected feature, all features, and the
  other methods, ANCOM and co-occurrence), the community tests, and
  exploratory plots that describe the samples without a test; within a
  heading the plots are in alphabetical order (see :doc:`plots`);
* **Zoom**, which enlarges the plot on screen without changing its size when
  saved. The percentage beside the slider is the zoom; click it to type
  one (50% to 400%). Tick **Fit** to shrink or enlarge the plot on screen
  until it fills the plot area with the whole of it showing (up to 400%):
  a large heatmap is shrunk, a small ordination plot enlarged; the zoom then
  follows as the window, the panels or the plot change size, and the slider
  shows it greyed. Fit, like the zoom, changes neither the plot's size nor
  the saved images, and STAMP remembers it. STAMP starts at 100%, and
  **Reset** returns to it and unticks Fit;
* **Highlight**, three boxes that draw chosen features or samples in red.
  The first says what is highlighted. In the plots of features that can
  (the extended error bar, two-sample bar, profile bar, scatter, volcano,
  ANCOM, prevalence-abundance, heatmap of groups and co-occurrence heatmap
  plots) it says *Feature* and cannot be changed: choose a level and a
  name, and every feature under that name is highlighted. Its name is
  drawn in red in the extended error bar and two-sample bar plots, its
  point in red in the scatter, volcano, ANCOM and prevalence-abundance
  plots, a red dot above its bars in the profile bar plot, and a red outline
  round its row in the heatmap of groups (its row and its column in the
  co-occurrence heatmap). In the plots that draw samples (the bar and box plots of a
  feature in a group analysis, the correlation scatter, composition, alpha
  diversity, ordination and heatmap plots, the sample dendrogram and the
  distance heatmap) it is
  *Group* or *Metadata*.
  The map, the rank-abundance curves, the rarefaction curves and the
  composition plot of two samples highlight nothing, and the boxes are
  switched off for them. With *Group*, choose a
  group of the group field and then one of its samples, or *All samples*;
  with *Metadata*, choose a categorical metadata field (fields of numbers
  are not offered) and then one of its values, and every sample with that
  value is highlighted. Highlighted samples are
  ringed in red; in the bar and composition plots a red dot is drawn above
  each one's bar, and in a heatmap its column is outlined. *None* in the
  second box highlights nothing. Highlighting is drawn in the figure, and so
  in the saved images too. (A box or alpha diversity plot shows
  highlighted samples only while it draws the samples as points.)

  What is highlighted is also selected in the tables: the samples in the
  metadata table while the plot highlights samples, the features in the
  feature, profile, results and ANCOM tables while it highlights features.
  These rows stay selected however the table is clicked: more rows can be
  selected beside them, but they are deselected only by changing the
  Highlight boxes. Untick the box beside **Highlight:** to highlight
  nothing, in the plots or the tables; the boxes keep their choices for
  when it is ticked again.

The options of the current plot are in the **Plot** panel, a
third tab on the left beside *Data* and *Statistics* (**View >
Plot** brings it to the front, or back after it has been closed): the
plot's size, what it shows, its legend and the font sizes of its own text.
Changes apply at once; **Restore defaults** returns this plot's options to
STAMP's, and the × of its tab closes the panel.

Point at any part of a plot to see what it stands for: a sample, a feature,
a group. Clicking a feature selects it. Clicking a sample (a point of an
ordination, correlation or map plot, a sample's bar in the bar plot, a point
of a box plot, a sample's curve, or the name or color strip of a sample in
the composition plot and heatmap) selects it and shows it in the metadata
table: the table comes to the front, scrolls to the sample's row and
highlights it. A marker of the map stands for every sample at its place,
those of the markers beneath it too: clicking it selects them all, or
deselects them if they are all selected. The pointer becomes a hand over a sample that can be
clicked; without metadata there is no table to show it in, and only its
tooltip is shown.

Several samples or features can be selected at once, in the tables and in
the plots, as in most programs:

* a **click** selects one row (or one point) alone; a click on a row or
  point that is selected deselects it;
* **Ctrl+click** (**Cmd+click** on a Mac) adds a row or point to those
  selected, or removes it if it is selected;
* **Shift+click** in a table selects every row from the one last clicked
  to the one clicked (with Ctrl, or Cmd, too, it adds them).

The metadata table selects samples; the feature, profile, results and
ANCOM tables select features, and share their selection. A plot draws what
is selected exactly as it draws what **Highlight** chooses (above), in the
figure and so in the saved images: features in the plots that highlight
features (named, too, in the volcano, scatter, ANCOM and
prevalence-abundance plots where they name highlighted features; in the
prevalence-abundance plot only while its *Highlight selected feature* is
ticked), samples in the plots that highlight samples. The map, the
rank-abundance curves, the rarefaction curves and the composition plot of
two samples mark nothing selected.
Plots that draw samples but cannot highlight features mark a selected
feature on screen only, with a red outline: its row of the heatmap, its
box in a box plot of several features. The composition plots mark samples
only, never features. The plots of a single feature show the feature clicked last.
What is selected stays so until something else is clicked or other data
are loaded.

Pointing at a group in a plot's legend says how many samples it has;
clicking it selects all of them in the metadata table, which comes to the front and goes to them; Ctrl+click
(Cmd+click) adds another group's samples, and clicking a group whose samples
are all selected deselects them. The rank-abundance curves, which mark no
sample, draw the curves of the selected samples above the others instead,
so a click on a group brings its curves to the front. In an ordination colored or
shaped by a metadata field, clicking an entry of its legend selects the
samples drawn in that color or shape, in the same way.

.. figure:: images/gui_plot_selector.png
   :width: 70%

   The plot selector, with the plots of a multiple-group analysis by group.

Features (right)
----------------

The *Features* panel is the feature table: it lists every feature with its effect size and p-value.
Tick *Only active features* to hide those removed by the filters.
Type in *Find features* to show only the features with that text in their
name, whatever its case; the × beside the box shows every feature again.
Click a feature to show it in the plots of a single feature (bar, box,
post-hoc and correlation scatter plots) and to highlight it in the
prevalence-abundance plot;
Ctrl+click (Cmd+click on a Mac) and Shift+click select several, which the
other plots mark (see above). While the box plot is shown, Ctrl+click also
adds the feature to the box plot's list of features, or removes it, and the
plot then shows the list (see :ref:`box plots of several features
<plot-box-features>`).
Click a heading to sort by that column; click again to reverse the order.
Once a row has been clicked, the **Up** and **Down** arrow keys move to the
row above or below, until you click elsewhere; the results table works the
same way.

The Feature table, the Results table, the ANCOM table and the Profile table
go together: a feature clicked in any of them is selected in all of them,
and the others scroll to its row. A table hidden behind another tab goes to
the feature when it is next shown.

Statistics (left, a tab)
------------------------

The tabs at the top choose the kind of analysis: **Multiple groups**, **Two
groups**, **Two samples** or **Correlation** (see :doc:`analyses`). A
profile opens in *Two samples*; once metadata are loaded (and for the
example data) the window turns to *Multiple groups*. Loading a profile or
metadata file also brings the *Data* panel to the front. Each analysis
first shows its own plot: the extended error bar plot for two samples, the
composition bar plot for groups, the correlation scatter plot for a
correlation. Below
them, from top to bottom:

* **Design**: what is compared, and how the samples belong together. The
  tests of the features and the community tests both follow it. First what
  is compared: **Sample 1** and **Sample 2**; **Group 1** and **Group 2**;
  for multiple groups, a reminder that the groups are those ticked in
  the *Data* panel; or the **Numeric field** of a correlation. Then,
  for groups, **Samples paired by** names the field that says which
  samples came from the same subject, which makes every test a paired
  one; and **Adjust for** names other fields the tests should take into
  account (see :ref:`design`).
* **Feature statistics**: the statistical test of each feature, the
  confidence interval method and coverage, and the multiple-test correction.
  *Correction info* summarises the correction (for example, the estimated
  proportion of true null hypotheses for Storey's FDR). **Results table**
  shows the table of every feature with its statistics, in front of the
  tabs it shares its place with, as **Community table** does for the
  community tests. Its **Filters** part, which folds away, says which
  features are *active*: by p-value, number of sequences and effect size,
  or chosen by hand with *Select specific features*.
* **Community statistics** (not for two samples): the tests of whole communities
  (PERMANOVA, ANOSIM, PERMDISP, the Mantel test, alpha diversity), their
  distance, treatment of the samples, permutations and diversity test, and
  their main results;
  **Community table** lists them all (see :ref:`community-analysis`).

**Restore defaults**, below the sections, puts the settings of the analysis
shown back as STAMP first has them: the test and its options, the post-hoc
test of multiple groups, the filters (including features chosen by hand)
and the community statistics. What is compared (the samples, groups or
numeric field, *Samples paired by* and *Adjust for*) stays as it is, and so
do the other kinds of analysis, except that the analyses of groups and the
correlation share the settings of the community statistics, which go back
for all of them. Edit > Undo takes it back.

ANCOM has no section here: its four settings (the test of log-ratios,
significance level, detection threshold and minimum prevalence) are in the
ANCOM table and in the *Plot* panel for the ANCOM plot (see
:ref:`ancom-analysis`).

Progress and cancelling
-----------------------

Work that can take more than a moment is done in the background, so the
window keeps answering while it runs. Its progress is shown in the status
bar at the bottom of the window, with a **Cancel** button:

* **Analyses.** While the test of every feature runs, the status bar shows
  *Running test...* with a progress bar. **Cancel** stops it and clears
  the earlier results, which were made with other settings; change a
  setting to run the test again.
* **Community tests.** Once the analysis has results, its community tests
  run (see :ref:`community-analysis`), whatever plot is shown. The status
  bar shows *Community:* with what is being done and a progress bar (for
  example *PERMANOVA 412/999*), and a **Cancel** button; once cancelled,
  they run again when a setting changes, or with **Run again** in the
  Community statistics section. Meanwhile the ordination plot says *Community tests:
  running...* above the samples.
* **ANCOM.** While its plot is shown or its table is the tab in front,
  ANCOM runs after the analysis has results. The status bar shows *ANCOM:*
  with a progress bar and a **Cancel** button; once cancelled, **Run
  again** beside its settings starts it again.
* **Plots.** Every plot is drawn in the background, so a plot that takes
  a while (a heatmap or rarefaction curves of tens of thousands of
  features, say) never holds up the window. The ordination plot (PCoA,
  NMDS, and db-RDA and CCA with their tests), the distance box plot, the
  sample dendrogram and the distance heatmap compute distances, ordinations and permutation tests that take several
  seconds for hundreds of samples (NMDS, which makes 21 starts, takes a
  minute or more for 1,300 samples). If a plot is still being drawn after
  a moment, the plot shown before is greyed out and a box in the middle of
  the plot area says what is being done (*Drawing the plot...*, or for
  the ordinations what is being computed, with a progress bar where the
  work can be counted, for example *NMDS starts 3/21* or *Permutation
  test of the model 412/999*; steps that cannot be counted, such as
  finding the principal coordinates, show a moving bar). **Cancel** stops
  it; the plot area then offers **Compute again**. Everything else in the
  window can be used meanwhile. A plot changed while it is computed (its
  colors, say) goes on with the calculation already under way rather than
  starting again, and once computed a plot is kept, so changing its
  colors, shapes or sizes redraws it at once.
* **Large profiles.** Reading a large profile, or many Sandpiper files
  together, shows *Reading ...* in the status bar and the plot area.
* **Tables.** The results table and the Feature table are made only
  when shown (a table closed, or behind another tab, costs nothing), and
  write only the rows on screen, so they open at once however many
  features and samples they have.

.. figure:: images/gui_plot_progress.png
   :width: 100%

   An NMDS of the large example data set (600 samples) being computed: the
   plot before is greyed out, and the box says what is being done and how
   far it has got (the starts made of the 21 it makes).

Tables
------

* **View > Results** (shown the first time STAMP starts, then shown
  or hidden as you left it, like the other tables; also the **Results
  table** button of the Feature statistics section) shows the results along the
  bottom of the window: every feature with its hierarchy and statistics.
  *Only active features* hides those removed by the filters. *Show
  sample specific results* adds the columns of each sample (its sequences,
  those of its parent and its proportion)—and, in a multiple-group analysis,
  the per-group means, standard deviations and the Brown-Forsythe p-value
  column—all of which are left out of the table to begin with. **Download**
  saves the table as **File > Save results table** does, with all columns
  included whether or not they are shown.
* **View > Metadata** (also the **Metadata table** button of
  the *Data* panel) shows the metadata along the bottom of the
  window. Untick a sample to leave it out of every analysis, or use the
  rule beside *Select all* and *Remove all* to tick or untick all samples
  matching a condition (for example, *Remove all samples where Nationality
  = american*), or, with *Highlight* in its first box, to select them:
  **Apply** then selects their rows, as clicking them would, and the plots
  mark them. The list of fields starts with *Sample*, the names of the
  samples themselves, so that one sample among many is found by typing part
  of its name in the list of values (*Remove all samples where Sample =
  DA-AD-1*). A field of numbers
  (some of them perhaps missing: empty, *NA*, *N/A*, *NaN*, *null* or
  *None*) is compared as numbers, so that *Age > 30* takes 100 and not 4,
  and its values are listed in numeric order, the missing ones last; a
  sample with a missing value matches no comparison, and choosing the
  missing value itself with *=* (*Age = NA*) picks out the samples marked
  with it. Other fields are compared as text. Samples left out by
  the *Sample filter* are greyed out here. Click a row (anywhere but its
  tick box) to select the sample, as a row of the Feature table selects a
  feature, and Ctrl+click (Cmd+click on a Mac) or Shift+click to select
  several: their rows are highlighted and the plots mark the samples in red
  (see above). A sample clicked in a plot is selected in the same way, and
  the table scrolls to it.
* **View > Profile** (also the **Profile table** button of the *Data*
  panel) shows the profile itself along the bottom of
  the window: a row for every feature at the *Profile level* and a column
  for every sample, so the numbers behind a result can be read. It follows
  the *Profile level*, *Parent level* and *Unclassified* settings of
  the *Data* panel, and so shows what the tests and plots are given.

  * **Show** chooses what the cells hold: *Proportions (%)*, the feature as
    a percentage of its parent level in the sample (the values the tests of
    groups compare), or *Raw values*, the counts or coverage of the
    profile file summed over the rows that belong to the feature.
  * *Only active samples* leaves out the samples switched off in the
    metadata table or by the *Sample filter*.
  * *Show higher levels* adds a column for each level of the hierarchy
    above the features.
  * Type in *Find features* to show only the features with that text in
    their name, at any level of the hierarchy.
  * Click a column heading to sort by it (a sample's column sorts by
    value), and a row to select its feature, as in the feature table.
  * The feature names (and the higher levels, when shown) stay in place
    while the samples' columns scroll sideways under them, so a row can be
    read across many samples; the two halves scroll down together.
  * **Copy** puts the rows shown on the clipboard as tab-separated text,
    with every level of the hierarchy and the values in full, ready to
    paste into a spreadsheet.
* **View > Community** shows the community tests along the bottom of
  the window: every test of the groups and of each pair of groups, the
  Mantel test, the multi-factor PERMANOVA and the test of each diversity
  measure, with **Download** to save it (see :ref:`community-analysis`).
* **View > ANCOM** shows the result of ANCOM for every feature along
  the bottom of the window (its W, whether it is called different, and its
  effect size), and runs ANCOM if it has not been run (see
  :ref:`ancom-analysis`).
* Each assistant (OpenCode, Claude Code, Google Antigravity) has a panel of
  its own on the right of the window, opened from the **Assistant** menu;
  see :doc:`assistant`. **Assistant > Chat
  activity** lists every request an assistant has made of STAMP.

The tables along the bottom share the room as tabs: click a tab to bring
its table to the front.

.. figure:: images/gui_metadata_table.png
   :width: 100%

   The metadata table along the bottom of the window.

.. figure:: images/gui_profile_table.png
   :width: 100%

   The profile table: the proportion of each phylum in each sample.

.. _arranging-the-window:

Arranging the window
--------------------

Twelve parts of the window are panels you can move: *Data*, *Statistics*
and *Plot* (the settings of the plot shown); the tables, each named for
what it holds, *Features*, *Metadata*, *Profile*, *Results*, *Community*
and *ANCOM*; and the panels of the three assistants (*OpenCode*, *Claude
Code* and *Google Antigravity*).
Each has a tab with its name. STAMP starts with *Data*,
*Statistics* and *Plot* as tabs on the left, *Features* on the right, and
*Results* along the bottom, where *Metadata*, *Profile*, *Community* and
*ANCOM* join it as tabs when opened from the View menu; the panel of an
assistant appears on the right when you open it, as a tab beside those of
the other assistants open.

* **Move a panel** by dragging its tab. While you drag, STAMP shows where
  the panel would go: drop it at the left, right, top or bottom edge of the
  plot or of another panel to put it beside that one, or on another panel's
  tabs to share its place as a tab. At an edge, the band STAMP shows is the
  room the panel takes: a third of the row or column it joins.
* **Resize** panels by dragging the gap between them.
* **Close a panel** with the × on its tab; the View menu brings it back in the
  same place (the Assistant menu, for the panel of an assistant, which goes
  on running while its panel is closed). The room of a closed panel
  goes to the plot. Choosing a panel in the View menu while it is behind
  another tab brings it to the front.
* **Settings > Preferences > Restore window position defaults** puts every
  panel back where STAMP first put it, and floating windows (such as
  Preferences and Chat activity) back where they first open.

STAMP remembers the arrangement from one run to the next.

.. figure:: images/gui_frames.png
   :width: 100%

   The Plot panel in front on the left, and the results table along
   the bottom.

Saving and loading a session
----------------------------

**File > Save session** writes everything about what you are doing to one
file, a *STAMP session* (``.stm``): the profile and the metadata themselves,
and the state of the window. **File > Load session** opens such a file and
puts STAMP back as it was when the session was saved:

* the data, with the samples switched off, the sample filter and the
  treatment of unclassified features;
* the kind of analysis, its groups or samples, the design (pairing,
  *Adjust for*), the tests and their settings, the filters, and the
  community and ANCOM settings;
* the plot shown for each kind of analysis and every option of the *Plot*
  panel; the selected feature; the group palette, group colors and the
  order of the groups;
* the arrangement of the panels, which are shown and which tab is in front;
  the color scheme, the zoom and the other preferences; how each table is
  sorted and searched.

A session file does not depend on the files the data came from, so it can
be moved to another computer or sent to a colleague. The results are not
stored: STAMP runs the analyses again when the session is loaded, and they
give the same values, because the seed of the random numbers is part of
the session. Loading a session replaces whatever is loaded, and starts
with nothing to undo.

Not kept: plots sent to windows of their own, plots drawn by the assistant
and the assistant's conversation, and the size and place of STAMP's window
on the screen.

A session file can also be opened from the command line: ``stamp
my_analysis.stm``. It is gzip-compressed JSON. A session saved by a later
version of STAMP than the one reading it is refused with a message.

Saving plots
------------

**File > Save plot as** saves the current plot:

* **PNG**, a picture, at a resolution you choose (300 dots per inch suits
  most journals). Tick *Transparent background* to leave the page clear
  instead of white, for a slide or poster with a background of its own:
  the image is then transparent wherever nothing is drawn. STAMP remembers
  the choice;
* **SVG** or **PDF**, drawings whose text and shapes stay editable in
  programs such as Inkscape or Adobe Illustrator. The text of a PDF is real
  text in the plot's font, which is embedded, so it can be searched and
  copied (as are the characters drawn in the fallback font, below).

The file name offered is made from the profile file and the plot, for
example ``Enterotypes.profile_extended_error_bar_plot.png``.

**Edit > Copy image** puts the current plot on the clipboard as a picture,
to paste into a document, a presentation or a chat.

Plots in windows of their own
-----------------------------

**View > Send plot to window** opens the current plot in a window of its own,
so that several plots can be compared side by side. It is a window of
the system, which can be moved anywhere, outside STAMP's window or onto
another screen. Its **Save as PNG**, **Save as SVG** and **Save as PDF**
buttons save that plot as **File > Save plot as** saves the plot of the main
window (PNG asks for the resolution first), offering a name made from the
profile file and that plot. A new plot window opens over the top left of
STAMP's window, each a little lower and to the right of the one before.

The Edit menu
-------------

* **Undo** (Ctrl+Z) puts the analysis and the plot back as they were
  before the last change to them: the kind of analysis, the profile level
  and the treatment of unclassified features, the samples or groups
  compared, the test and its settings, the filters and the features
  selected by hand, the Sample filter, the settings of ANCOM, the plot and
  its options, the group palette and colors, and samples switched off. **Redo**
  (Ctrl+Shift+Z or Ctrl+Y) makes the change again. Up to 50 changes are
  kept; changes made within a moment of each other (a number being typed
  or dragged) are undone together. Selecting a feature and moving panels
  are not changes, and loading a profile or metadata file starts afresh.
  While a text box is being typed in, the keys undo the typing instead.
* **Copy image** copies the plot, as above.
* **Copy feature name** puts the name of the selected feature on the
  clipboard, for example to search for it elsewhere.
* **Copy feature statistics** puts the selected feature's row of the
  results table there, with its headings, as tab-separated text that
  pastes into a spreadsheet as two rows. The columns of each sample are
  left out.

The Help menu
-------------

* **Documentation** opens this guide in your web browser.
* **Forum** opens the STAMP users' group
  (https://groups.google.com/g/stamp_help), the place to ask a question or
  report a problem.
* **About STAMP** shows the version and the authors.

Preferences
-----------

**Settings > Preferences** holds settings that apply everywhere:

* the **color scheme** of the window: **Classic light** (the default;
  the colors of STAMP 2: grey panels, white boxes and a white plot
  area), **Dark**, **Light**, one of the four `Catppuccin <https://catppuccin.com>`_ schemes, **Latte**
  (light), **Frappé**, **Macchiato** and **Mocha** (dark), or `Solarized
  <https://ethanschoonover.com/solarized/>`_ **Light** or **Dark**. Plots
  keep their own colors, on a white page, whatever the scheme;
* the **random seed** of every resampling method, the community tests
  included, and the number of **replicates** of the resampling methods of
  the feature tests (bootstrap, permutation, White's test;
  the community tests have their own number of permutations, in the
  Community statistics section). The same seed gives the same results every time;
* the **pseudocount** added where a ratio would otherwise be undefined
  (a feature absent from a sample), from 0.01 (as in STAMP 2) to 10;
* the number of **threads** the analyses share their work among, one per
  core to begin with. Fewer leave more of the computer free for other
  programs; the results are the same with any number, so changing it
  computes nothing again;
* the **smallest p-value reported**: smaller ones are shown as a bound, such
  as "< 1e-15";
* the colors of the two samples, of "All other samples", of axes and of
  "Unclassified" in the composition bar plot;
* **Show figure border**, unticked to begin with: show a border one point
  wide (one pixel on screen at 100% zoom) along the edges of every figure,
  in the color of axes. It shows where the figure ends, which its white
  background otherwise hides, and it is shown on screen only: a plot that
  is saved (PNG, SVG or PDF) or copied to the clipboard does not have it;
* the **plot font** (Arial, Times New Roman, Courier New or DejaVu Sans) and
  the font sizes of axis labels, tick labels and legends. Characters the
  plot font lacks, such as Chinese, Japanese and Korean in feature or sample
  names, are drawn in Droid Sans Fallback, a font that comes with STAMP;
  the tables and the rest of the window use it for them too.

**Restore defaults** returns these settings to STAMP's. **Restore window
position defaults** puts the panels and floating windows back where STAMP
first opens them (see `Arranging the window`_).

Settings are remembered between sessions.

Keyboard shortcuts
------------------

On a Mac, Cmd takes the place of Ctrl. Each shortcut is shown beside its
menu item.

================  ==========================================
Ctrl+O            Load profile file
Ctrl+T            Load metadata
Ctrl+L            Load session
Ctrl+S            Save session
Ctrl+Q            Exit
Ctrl+Z            Undo
Ctrl+Shift+Z      Redo (also Ctrl+Y)
Ctrl+Shift+G      Show or hide the Data panel
Ctrl+Shift+S      Show or hide the Statistics panel
Ctrl+Shift+E      Show or hide the Plot panel
Ctrl+Shift+F      Show or hide the Features panel
Ctrl+Shift+M      Show or hide the Metadata panel
Ctrl+Shift+P      Show or hide the Profile panel
Ctrl+Shift+R      Show or hide the Results panel
Ctrl+Shift+C      Show or hide the Community panel
Ctrl+Shift+A      Show or hide the ANCOM panel
Ctrl+Shift+W      Send the plot to a window of its own
Ctrl+P            Preferences
Ctrl+G            Analysis wizard
Ctrl+D            Documentation
Ctrl+F            Forum
================  ==========================================

The keys go to the assistant instead while its panel is being typed in.
Ctrl+M and Ctrl+W are not used: with Cmd on a Mac they minimise and close
the window.
