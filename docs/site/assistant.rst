Asking an AI assistant
======================

STAMP can share what you are looking at with an AI assistant, so that you
can ask about your data in plain language: *what does this plot show?*,
*which genera differ most between these groups?*, *is this difference
large enough to matter?* There are four ways to do it, all in the
**Assistant** menu:

- **OpenCode** (desktop application): ask an assistant, in a panel of
  STAMP's window, with a **ChatGPT** plan, **GitHub Copilot** or other
  providers. It sees your session and can change the analysis and plots for
  you.
- **Claude Code** (desktop application): the same, with Claude in a
  panel of its own.
- **Google Antigravity** (desktop application): the same, with Google's
  Antigravity CLI in a panel of its own, for a **Google account**, free or with a
  **Google AI Pro or Ultra** plan.
- **Copy and paste**: copy a description of the
  session into any chat assistant. It cannot change anything in STAMP.

OpenCode, Claude Code and Google Antigravity can be open at once, each in
its own panel.

.. _what-is-shared:

What is shared
--------------

Opening OpenCode, Claude Code or Google Antigravity from the Assistant menu
starts sharing your STAMP session with it straight away. While STAMP shares,
the assistant can:

- **read** the loaded profile and metadata: the file names, the samples, the
  levels of the hierarchy, the metadata fields and groups, and each sample's
  metadata values and total count;
- **read** the settings of the analysis and its results table (means or
  proportions, p-values, effect sizes and confidence intervals of each
  feature);
- **read** the plot shown: its text, the values in its tooltips and its
  options, and an image of it when it asks for one;
- **change** the analysis and the plots in STAMP's window, as you can with
  the controls (each change can be undone; see :ref:`undoing-a-change`);
- **open** another profile or metadata file from your computer in STAMP, in
  place of the data loaded, when you ask it to.

What the assistant reads is sent to the service that runs its model, to
answer your questions:

- **Claude Code**: Anthropic, under your Claude account and its terms;
- **OpenCode**: OpenCode's own servers while you use its free models, or
  the provider you signed in to in OpenCode (OpenAI, GitHub and so on),
  under your account with it;
- **Google Antigravity**: Google, under your Google account and its terms.

Do not use an assistant with data you are not allowed to share with a third
party. Only a model on your own computer, set up in OpenCode (see
:ref:`local-model`), keeps everything on your computer.

The assistant is a program of its own, with your permissions on your
computer. Besides STAMP's tools, it can read the files in the folder it runs
in (STAMP's assistant folder, described below), and it asks before it runs
commands, changes files or fetches web pages. Anything it reads that way is
sent to the same service.

Sharing stops when you choose **Assistant > Stop sharing** (see
:ref:`stop-sharing`) or close STAMP. STAMP listens for the assistant only on
your own computer (address 127.0.0.1), and only answers requests that carry a
password made afresh each time sharing starts; requests from web pages are
refused. The password is written to the assistant's settings in STAMP's
assistant folder, readable only by you. **Assistant > Chat activity** lists
every request the assistant has made.

Claude Code
-----------

**Assistant > Open Claude Code** connects `Claude Code
<https://claude.com/claude-code>`_, Anthropic's assistant for the terminal,
to your STAMP session. It runs in the **Claude Code** panel on the right of STAMP's
window (a panel you can move elsewhere; see :ref:`arranging-the-window`),
and you type your questions there. Claude
Code needs a Claude **Pro, Max, Team or Enterprise** plan; you sign in with
your own Claude account the first time it starts, and STAMP never sees your
sign-in. If Claude Code is not installed, STAMP installs it when you open it, with
Anthropic's installer (``claude.ai/install.sh``, or ``claude.ai/install.ps1``
on Windows), in the same panel, and then starts it.

The first time, Claude Code also asks whether you trust the folder it runs in
(STAMP's assistant folder, below): choose **Yes, I trust this folder** with
the arrow keys and Enter.

.. _assistant-panel:

The assistant panels
~~~~~~~~~~~~~~~~~~~~

Each assistant has a panel of its own, named for it (**OpenCode**, **Claude
Code**, **Google Antigravity**) and hidden until you open that assistant.
The panels start as tabs in one place on the right of the window, so several
assistants can run at once: click a tab to show that one, or drag a tab to
put its panel somewhere else, beside another assistant for instance (see
:ref:`arranging-the-window`). Opening an assistant that is already running
brings its panel to the front. All of them reach the same STAMP session.

A panel is the assistant's terminal with two buttons beneath it, at the
right, **Separate terminal** and **Restart**.

- Click in the panel to type into Claude Code. While it has the keyboard,
  every key goes to Claude Code, including STAMP's own shortcuts; click
  elsewhere in the window to use those again.
- **Ctrl+C** copies selected text (drag over it with the mouse); with nothing
  selected it interrupts Claude Code, as in any terminal. **Ctrl+V** pastes.
  **Right-click** for a menu of **Copy** and **Paste**. Claude Code redraws
  its lower lines while it works, which can clear the highlight of a
  selection there; the text selected when you let go of the mouse button
  is kept, and Ctrl+C or Copy still copies it, until you click, select
  again or type. **Shift+Enter** starts a new line without sending.
- Scroll with the mouse wheel to see earlier output, or drag the scroll bar
  on the right. When Claude Code uses its full-screen view it scrolls its
  own conversation with the wheel (and *Ctrl+End* returns to the bottom);
  the scroll bar then has nothing to show.
- **Restart** ends the assistant of the panel and starts it again.
  **Separate terminal** opens it in your computer's own terminal instead,
  and closes the panel.
- The **x** on a panel's tab hides the panel and leaves its assistant
  running; **Assistant > Open Claude Code** shows it again. To end Claude
  Code, quit it as usual (type ``/exit``); the panel then says *Claude Code
  has ended* beside the buttons, and **Restart** starts it again. STAMP goes
  on sharing until you choose **Assistant > Stop sharing** (see
  :ref:`stop-sharing`).
- The panel is always dark, whatever STAMP's theme, because Claude Code's
  colors are made for a dark background.

The same goes for OpenCode and Google Antigravity in their panels.

Claude Code is started in a folder STAMP prepares in its data folder (on Linux
``~/.local/share/stamp/assistant``, on macOS ``~/Library/Application
Support/STAMP/assistant``, on Windows ``%APPDATA%\STAMP\data\assistant``),
holding:

- ``stamp-mcp.json``: STAMP's address and the password for this session,
  readable only by you;
- ``stamp-settings.json``: lets Claude Code use STAMP's tools without asking
  each time (anything else it wants to do, such as reading or changing your
  files, still asks first);
- ``CLAUDE.md``: tells Claude Code what STAMP is and that its users are
  mostly biologists;
- a script that starts Claude Code with the first two, for **Separate
  terminal**.

If no terminal program is found on Linux for Separate terminal, run the script
in that folder yourself.

OpenCode
--------

**Assistant > Open OpenCode** connects `OpenCode <https://opencode.ai>`_, an
open-source assistant for the terminal that works with many AI providers, in
the same way, in a panel named **OpenCode** (see :ref:`assistant-panel`). Use it if you
have a **ChatGPT Plus or Pro** plan, **GitHub Copilot**, OpenCode's own plans,
or an API key from a provider such as OpenAI or Google, rather than a Claude
plan.

OpenCode starts with one of its own free models, which needs no sign-in. The
free models run on OpenCode's servers, not on your computer, so what OpenCode
reads from STAMP is sent there (see OpenCode's site for what is done with
it). To use your own account instead, type ``/connect`` and choose how to
sign in: for a ChatGPT plan, **OpenAI** and then **Sign in with ChatGPT**; for
GitHub Copilot, **GitHub Copilot**, which shows a code to enter on GitHub's
site. Then type ``/models`` to choose a model, and ask your questions.
OpenCode remembers the sign-in. STAMP never sees it.

When OpenCode wants to do something other than use STAMP's tools, such as run
a command, it shows *Permission required* with **Allow once**, **Always
allow** and **Reject**.

If OpenCode is not installed, STAMP installs it when you open it, in the panel, and
then starts it: with OpenCode's installer (``opencode.ai/v2/install``) on
Linux and macOS, and from OpenCode's release on GitHub on Windows. Both put it
in ``.opencode/bin`` in your home folder. STAMP works with OpenCode 1 too.

OpenCode runs in the same assistant folder as Claude Code, where STAMP writes:

- ``opencode.json``: STAMP's address and the password for this session,
  readable only by you, and rules that make OpenCode ask before it runs
  commands, changes files or fetches web pages (it uses STAMP's tools
  without asking);
- ``AGENTS.md``: the same guidance as ``CLAUDE.md``;
- a script that starts OpenCode, for **Separate terminal**.

OpenCode reads ``opencode.json`` as the settings of that folder, on top of your
own OpenCode settings.

.. _local-model:

Using a model on your own computer
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

Every model above runs on someone else's servers. OpenCode can also use a
model run on your own computer by a program such as `Ollama
<https://ollama.com>`_ or `LM Studio <https://lmstudio.ai>`_, so that nothing
leaves your computer. STAMP does not set this up: add the program as a
provider in your own OpenCode settings (see OpenCode's `providers
<https://opencode.ai/docs/providers/>`_ page), then type ``/models`` in the
panel and choose its model. Because STAMP's settings are added on top of
yours, the model is offered in the panel too.

The model must be good at using tools. Small models that run on an ordinary
computer often use STAMP's tools wrongly or not at all; models that use them
well need a powerful graphics card or a lot of memory.

Google Antigravity
------------------

**Assistant > Open Google Antigravity** connects Google's `Antigravity CLI
<https://antigravity.google/docs/getting-started?tab=cli>`_ (``agy``), in the
same way, in a panel named **Google Antigravity** (see
:ref:`assistant-panel`). It answers with
Google's Gemini models. Any Google account can use it, with a weekly limit;
a **Google AI Pro** plan gives more, and **Google AI Ultra** the most. (It
replaces the Gemini CLI, which Google stopped offering to these accounts in
June 2026.)

The first time, sign in with your Google account (Antigravity opens your
browser for it). Then, with the arrow keys and Enter, choose a color
scheme, accept Google's terms (sharing usage statistics is yours to tick or
not), and confirm that you trust the folder it runs in (STAMP's assistant
folder): choose **Yes, I trust this folder**. Antigravity keeps the sign-in
in your computer's password store; STAMP never sees it. On Linux that needs
a password store (such as GNOME Keyring) to be running.

Antigravity uses STAMP's tools without asking, and asks before it runs
commands or changes files. If it answers without them (it starts reading
files or writing a program instead), type ``/mcp`` in the panel: ``stamp``
should be listed with a tick and its tools. If it is not, choose **Restart**
beneath the terminal.

If Antigravity is not installed, STAMP installs it when you open it, with Google's
installer (``antigravity.google/cli/install.sh``, or ``install.ps1`` on
Windows), in the panel, and then starts it. The installer puts ``agy`` in
``.local/bin`` in your home folder (in ``%LOCALAPPDATA%\agy\bin`` on
Windows).

Antigravity runs in the same assistant folder, where STAMP writes:

- ``.agents/mcp_config.json``: STAMP's address and the password for this
  session, readable only by you, which Antigravity reads as the MCP servers
  of that folder;
- ``stamp-antigravity-settings.json``: lets Antigravity use STAMP's tools
  without asking, given to it for that run only (it is not saved in your
  own Antigravity settings);
- ``AGENTS.md``: the same guidance as ``CLAUDE.md``;
- a script that starts Antigravity with those settings, for **Separate
  terminal**.

What the assistant can do
-------------------------

With Claude Code, OpenCode or Google Antigravity, the assistant uses these tools
of STAMP's (OpenCode names them ``stamp_get_session`` and so on):

.. list-table::
   :header-rows: 1
   :widths: 25 75

   * - Tool
     - What it does
   * - ``get_session``
     - The loaded data and the settings of the analysis.
   * - ``get_results``
     - The results table, or the row of one feature; or, asked for them,
       the table of the community tests or the ANCOM table (which runs
       ANCOM if it has not been run).
   * - ``get_samples``
     - Every sample with its metadata and whether it is switched on.
   * - ``get_current_plot``
     - A description of the plot on screen, and optionally an image of it or
       its SVG.
   * - ``list_plots``
     - The plots of the current analysis: what each shows and the forms it
       takes. Several things you might call a plot are a setting of another
       plot in STAMP (a violin plot is the box plot drawn with violins; a
       PCoA, NMDS, db-RDA or CCA is the ordination plot with that method; a
       Venn diagram is the shared features plot), and the list names each
       with the setting that gives it, so that the assistant finds them. It
       also names the plots of the other types of analysis.
   * - ``get_plot_options``
     - Every option of a plot (the settings of the **Plot** panel), with
       what each takes: the choices of an option that has a fixed list
       (the style of the boxes, the position of the legend, the color map),
       and which options may be left unset.
   * - ``get_distances``
     - The distance between every pair of samples of the analysis: *Give me
       the Bray-Curtis dissimilarity of every pair of samples*. They are the
       distances of the distance heatmap, the sample dendrogram, the
       distance box plot, the ordinations and the community tests, by the
       distance of the Community statistics section or another you name
       (Bray-Curtis, Jaccard, Sørensen, Aitchison, Euclidean), as a table of samples
       by samples or with a row for each pair and the groups of its two
       samples. It can be limited to the samples you name. More than 5,000
       pairs (100 samples) are returned only when the assistant asks for
       that many, since a long table takes up much of what it can read at
       once.
   * - ``show_plot``
     - Show a plot, change its options, or choose the feature shown by the
       single-feature plots. A plot can be asked for by the name of one of
       its forms: *Show a violin plot of Bacteroides*, *Show an NMDS*. A
       choice may be given as the Plot panel words it (*Upper right in
       plot*) and a color by name or as ``#rrggbb``; a value an option does
       not take is answered with the values it does take.
   * - ``set_analysis``
     - Change the analysis: its type, the parent and profile levels, the group
       or numeric field, the samples or groups compared, the design (the
       field that pairs the samples, or the fields to adjust for), the test,
       sidedness, transform, post-hoc test, confidence interval, correction
       and the p-value filter, and the settings of the community tests
       (distance, rarefying, permutations and the diversity test): *The
       samples are paired by Patient; do the two visits differ in
       composition?*
   * - ``switch_samples``
     - Switch samples off (leave them out of every analysis) or back on, by
       name or by a metadata value, as the metadata table does: *Remove the
       samples from the QS company*. A rule names a field, a relation
       (=, < or >) and a value, and nothing else; a field of numbers is
       compared as numbers, and a sample with no value matches no
       comparison.
   * - ``set_plot_fonts``
     - Change the size of the tick labels, axis labels and legends of every
       plot, and their font (Arial, Times New Roman, Courier New, DejaVu
       Sans). Text particular to one plot, such as its title or feature
       names, is changed with ``show_plot``.
   * - ``set_group_colors``
     - Change the color of any group (and of *All other samples*) in every
       plot, by name (*red*, *blue*, ...) or as ``#rrggbb``.
   * - ``show_custom_plot``
     - Draw a plot of its own when none of STAMP's shows what you ask for
       (see `Custom plots`_).
   * - ``load_data``
     - Open a profile, a metadata file or both from your computer, in place
       of the data loaded: *Load the profile in ~/data/gut.spf with the
       metadata gut_metadata.tsv beside it*. It takes the same formats as
       **File > Load profile file**: for a BIOM table it can name the observation
       metadata that gives the hierarchy, and for a mothur taxonomy file its
       groups and names files. If a file cannot be read, nothing changes.
       After a new profile or metadata file is loaded, earlier changes can no
       longer be undone.
   * - ``add_metadata_field``
     - Give the samples a new metadata field for this session: *Add a
       field Season: the samples whose names end in S were taken in summer,
       the others in winter*. The field can be used at
       once like any other (as the group field, the sample filter, for a
       correlation or for colors in plots), without a file; with no
       metadata loaded, STAMP makes metadata for the profile's samples and
       groups them by the field. The field is kept when you save the
       session (**File > Save session**), and undo takes it away.
   * - ``save_metadata_file``
     - Write the metadata, with the fields added, as a metadata file. After
       adding a field the assistant asks whether you want one; it writes
       the file only if you do, and replaces an existing file only with
       your agreement.
   * - ``undo``
     - Undo its last change.

The assistant waits for an analysis to finish and the plot to be drawn
before it is told the outcome of a change, so it describes what you see.

.. _custom-plots:

Custom plots
~~~~~~~~~~~~

When none of STAMP's plots shows what you want, ask the assistant to draw
one: *Plot the proportion of Bacteroidetes in each enterotype as a box
plot*, *Show the ten most abundant genera in every sample as stacked bars*,
*Plot the effect size of every feature against its p-value, colored by
phylum*. The plot appears in the middle of the window like any other, and
it is listed by name under **Drawn by the assistant** in the plot selector,
so you can go back to it after looking at other plots. Each new plot the
assistant draws is added to that list, so earlier plots are kept. STAMP
makes the assistant give every plot a short name of its own, saying what it
shows, and refuses a name another of its plots already has. When you ask it
to change a plot (*make the boxes narrower*), it changes that plot in place
instead of adding another; you can also ask it to rename a plot, or to show
one it drew earlier. Point at it to see the values behind each mark, and save it
with **File > Save plot as**. Your groups keep their colors, and the font
sizes and font chosen for every plot apply to it too.

.. figure:: images/gui_custom_plot.png
   :alt: A box plot drawn by the assistant in the middle of STAMP's window

   A box plot drawn by the assistant: the proportion of Bacteroidetes in
   each enterotype.

The assistant describes the plot in `Vega-Lite <https://vega.github.io/
vega-lite/>`_, a common way of describing charts, and STAMP draws it. It can
use STAMP's own data: the profile (every sample's count and proportion of
every feature at the current profile level, with the sample's group), the
samples with their metadata, and the Results table of the current analysis.
Bars (side by side or stacked), points, lines, areas, heatmaps, box plots,
error bars, reference lines and text are available, on linear, square-root
or logarithmic axes, and they can be combined in one plot. A plot is drawn in
one panel: STAMP does not draw pie charts or several small plots side by
side.

A custom plot shows the data as it was when the assistant drew it. After
changing the analysis or the profile level, ask the assistant to draw it
again. The **Plot** panel has nothing to change for a custom plot: ask the
assistant instead (*make the bars red*, *use a logarithmic axis*). Undoing
the change brings back the plot shown before.

.. _undoing-a-change:

Undoing a change
~~~~~~~~~~~~~~~~

Every change the assistant makes can be undone: click **Undo assistant's
last change** in the status bar, choose **Assistant > Undo assistant's last
change**, or ask the assistant to undo it. Each click undoes one change,
most recent first. Undoing puts back the analysis and plot settings as they
were before that change, including anything you changed yourself since. The
same command undoes an analysis set up by the :doc:`analysis wizard
<wizard>`.

Seeing what was shared
~~~~~~~~~~~~~~~~~~~~~~

The status bar says *Sharing with assistant* while STAMP is sharing, and
*Assistant connected* once the assistant has connected (click it to open
Chat activity). **Assistant > Chat activity** lists every request the
assistant has made and the first line of each answer, latest first. What
the assistant can read, and where it is sent, is described in
:ref:`what-is-shared`.

.. _stop-sharing:

Stop sharing
~~~~~~~~~~~~

**Assistant > Stop sharing** cuts the assistant off from STAMP: STAMP stops
listening, so the assistant can no longer read or change anything
in STAMP, but the program itself keeps running, in its panel or in a separate
terminal, and you can go on talking to it. Its requests to STAMP fail until
you open it again from the Assistant menu, which starts sharing afresh with a
new password.

Quitting the assistant (typing ``/exit``) ends the program and its
conversation, but STAMP goes on sharing (the status bar still says so) until
you choose Stop sharing or close STAMP.

How it works
~~~~~~~~~~~~

STAMP answers the assistant through the `Model Context Protocol
<https://modelcontextprotocol.io>`_, and Claude Code, OpenCode and
Antigravity connect to it directly.

Copy and paste, with any assistant
----------------------------------

**Assistant > Copy description for AI** puts a description of the session on
the clipboard:

- the loaded profile and metadata, the samples and groups;
- the analysis: its type, the samples or groups compared, the design
  (pairing and *Adjust for*), the statistical test, confidence interval,
  multiple test correction, filters and community tests;
- the plot on screen: its title, axis labels and legend, every item it draws
  with the values shown in its tooltip, and its options;
- the top 50 rows of the results table, smallest corrected p-value first.

Paste it into a chat with Claude, ChatGPT, Gemini or another assistant, and
ask your question below it. **Edit > Copy image** copies the plot
itself, for assistants that read images; paste it into the same message.

This works with any subscription. The assistant sees only what you paste,
and cannot change anything in STAMP.
