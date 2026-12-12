---
name: windows-gui-testing
description: Checklist for testing the STAMP desktop application (stamp.exe) by hand on Windows with computer use, the way a user would, and reporting what the automated Linux GUI tests cannot see (display scaling, file dialogs, clipboard, fonts, window management). Use when asked to test STAMP's GUI on Windows or to run the Windows GUI checklist.
---

# Windows GUI testing checklist

A checklist for a Claude session with computer use on a Windows machine,
testing the STAMP v3.0.0 desktop application (`stamp.exe`) the way a user
would. The aim is to find problems that the automated GUI tests on Linux
cannot see: display scaling, the Windows file dialogs and clipboard, fonts,
window management, and anything confusing or broken in real use.

The user guide (**Help > Documentation**) describes how everything is meant
to behave. When the application and the guide disagree, report it.

## Ground rules

- Test only STAMP. Do not sign in to anything, post on the forum, connect
  an AI assistant account, or send anything anywhere.
- Ask the user before changing a Windows setting (display scaling,
  resolution, dark mode). They may prefer to change it themselves.
- If Windows SmartScreen blocks `stamp.exe` ("Windows protected your PC"),
  stop and ask the user to allow it. Do not click through it yourself.
- Report what you see; do not guess at causes in the code. A screenshot of
  each problem is worth more than a description.
- Keep going after a problem unless the application has crashed or hung.
  If it crashes, note the last thing you did, restart it, and carry on.

## Setup

1. Unzip `stamp-3.0.0-windows-x86_64.zip` into a folder whose path has a
   space in it, for example `C:\Users\<you>\Desktop\STAMP test\`.
2. Make a second copy of `examples\` in a folder with non-English
   characters, for example `C:\Users\<you>\Desktop\Données d'essai\`.
3. Record: the Windows version, the screen resolution, the display scaling
   (Settings > System > Display > Scale), and the number of monitors.
4. Start `stamp.exe` by double-clicking it.

Run the whole list at the scaling the machine already uses. Then, if the
user agrees, repeat the sections marked **[scale]** at 150% (or 125% if
150% is already the default) and at 100%.

## How to report

One entry per problem, in a single file (`stamp_windows_findings.md`) with
screenshots beside it:

```
### W-<number>: <one-line summary>
Severity: crash | wrong result | broken | confusing | cosmetic
Area: <section of this checklist>
Scaling / window size: <e.g. 150%, maximised on 2560x1440>
Steps:
1. ...
Expected: ...
Actual: ...
Screenshot: W-<number>.png
```

End the file with a short list of what was tested without finding
anything, and anything that could not be tested and why.

## 1. Start-up

- [ ] The window opens within a few seconds, with no black console window
      opening beside it.
- [ ] The window title, menus and panel names are crisp, not blurry.
- [ ] **Help > About STAMP** shows version 3.0.0 and the authors.
- [ ] Close STAMP and start it again: it opens at the same size and place,
      with the panels arranged as they were.

## 2. Loading data

- [ ] **File > Open example data**: load each of *Enterotypes*, *Coal seam
      gas* and *Glacier-fed streams* in turn. Each loads without an error,
      and the groups and status bar update.
- [ ] **File > Load profile file...** (Ctrl+O) opens the Windows file
      dialog. Load `examples\IronMineEdwards\EdwardsIronMine.spf.gz` from the
      folder with a space in its path.
- [ ] **File > Load metadata...** (Ctrl+T): load
      `examples\EnterotypesArumugam\Enterotypes.profile.spf` as the profile,
      then `Enterotypes.metadata.tsv` as the metadata.
- [ ] Repeat a load from the folder with non-English characters.
- [ ] **File > Load profile directory...**: choose an examples folder.
- [ ] Cancel each file dialog: nothing changes and no error appears.
- [ ] Load something that is not a profile (a `.png` or `readme.txt`): a
      clear error message appears and STAMP keeps working.
- [ ] The file dialogs open on top of STAMP, not behind it, and remember
      the last folder used.

## 3. Window layout **[scale]**

- [ ] Drag each panel's tab to another edge or onto another panel's tabs.
      The drop preview shows where it will go, and it goes there.
- [ ] Resize panels by dragging the gaps between them.
- [ ] Close a panel with the × on its tab; reopen it from the **View** menu
      in the same place.
- [ ] **Settings > Preferences > Restore window position defaults** puts
      every panel back.
- [ ] Maximise, restore, and snap the window to half the screen (Win+Left).
      Nothing overlaps, and every panel stays usable.
- [ ] Make the window as small as Windows allows. Note anything cut off
      or unreachable.
- [ ] If there are two monitors: move the window between them (more
      interesting if their scaling differs). Text stays sharp and sized
      correctly on each.
- [ ] Each keyboard shortcut in the table under **Keyboard shortcuts** in
      the guide (Ctrl+Shift+G, S, E, F, M, P, R, C, A, W, and so on) does
      what it says.

## 4. Analyses

With *Enterotypes* loaded, then *Glacier-fed streams*:

- [ ] In **Statistics**, open each analysis tab: *Two samples*, *Two
      groups*, *Multiple groups*, *Correlation*. Each shows results in the
      feature table.
- [ ] Change the test, the multiple-test correction, the confidence
      interval method and the filters. The results update, and nothing
      stays greyed out that should not.
- [ ] Choose a slow method (a bootstrap or permutation test, the community
      tests, ANCOM). A progress indicator appears, and **Cancel** stops it
      promptly.
- [ ] While a slow analysis runs: switch plots, resize the window, drag a
      panel. STAMP stays responsive.
- [ ] Untick a group in **Profile and groups**: its samples are left out
      everywhere. Tick it again.
- [ ] Change the profile level (for example phylum to genus).
- [ ] **Analysis wizard** (Ctrl+G): go through the questions to a
      recommendation, and apply it.

## 5. Plots **[scale]**

For each analysis, go through every plot in the plot list beneath the
plot. For each plot:

- [ ] It draws, with no text overlapping, clipped at the edge, or too pale
      to read. The legend does not cover data.
- [ ] Hovering over bars, points or cells shows a tooltip, and the tooltip
      stays on screen.
- [ ] Clicking a feature in the feature table updates the plots of a
      single feature.
- [ ] In **Configure plot** (Ctrl+Shift+E), change at least one setting in
      every group. The plot updates. Dropdown lists open fully on screen
      and are readable; number boxes accept typing and dragging.
- [ ] **Fit to window** beside Width and Height sizes the plot to fill the
      plot area. Try it after resizing the window.
- [ ] **Restore defaults** puts the plot's settings back.
- [ ] The **Highlight** controls below the plot, where enabled, mark the
      feature in the plot.
- [ ] The zoom slider enlarges the plot on screen.
- [ ] **View > Send plot to window** (Ctrl+Shift+W) opens the plot in its
      own window. That window can be moved and resized, and its Save
      buttons work.

Look especially at the plots with many labels: the heatmaps, composition
bar plot, ordination plot, co-occurrence plot, shared features (UpSet and
Venn), rarefaction curves and the map.

## 6. Tables

- [ ] Show each table from the **View** menu: Feature, Metadata, Profile,
      Results, Community and ANCOM.
- [ ] Sort by clicking column headings; search; scroll long tables
      sideways and down. Columns line up with their headings.
- [ ] Selecting a row in the feature table selects that feature elsewhere.
- [ ] **File > Save results table...**: save it, then open the file in
      Excel or Notepad. The columns are intact and non-English characters
      in feature names survive.

## 7. Saving, exporting and the clipboard

- [ ] **File > Save plot as**: save as PNG (at 300 dpi, with and without
      *Transparent background*), SVG and PDF. Open each file: the PNG in
      Photos, the SVG in Edge or Chrome, the PDF in Edge or Acrobat. Each
      matches the plot on screen, and the text in the PDF can be selected.
- [ ] Save over an existing file: Windows asks before overwriting.
- [ ] Try to save into `C:\Program Files\`: a clear error appears.
- [ ] **Edit > Copy image**, then paste into Paint and into Word or
      PowerPoint.
- [ ] **Edit > Copy feature name** and **Copy feature statistics**, then
      paste into Notepad and into Excel (the statistics should paste as two
      rows of cells).
- [ ] **File > Save session...** (Ctrl+S), close STAMP, start it again,
      **File > Load session...** (Ctrl+L). Everything comes back: data,
      analysis, plot and its settings, selected feature, panel layout.
- [ ] Open a session from the command line:
      `stamp.exe "C:\path with spaces\my session.stm"`.

## 8. Undo and redo

- [ ] Make several changes (test, filter, plot settings, group color),
      then undo them one by one with Ctrl+Z and redo with Ctrl+Shift+Z and
      Ctrl+Y.
- [ ] While typing in a text box, Ctrl+Z undoes the typing, not the
      analysis.

## 9. Preferences **[scale]**

- [ ] **Settings > Preferences** (Ctrl+P): switch through every color
      scheme. In each, all text is readable, and selected items, disabled
      controls and tooltips can be told apart.
- [ ] Change the plot font and the font sizes; the plots follow.
- [ ] Change the random seed and the number of replicates; resampling
      results change accordingly.
- [ ] Close and restart STAMP: the preferences are kept.

## 10. Help

- [ ] **Help > Documentation** (Ctrl+D) opens the guide in the default
      browser.
- [ ] **Help > Forum** (Ctrl+F) opens the forum page. Only check that it
      opens; do not post.

## 11. General impressions

Finally, note anything that felt slow, surprising, hard to find or
inconsistent, even if it is not strictly a bug. For example: a label that
does not say what a control does, a setting in an unexpected place, or a
step that took more clicks than it should.
