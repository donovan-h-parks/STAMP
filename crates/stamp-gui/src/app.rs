//! The main window.
//!
//! The frames are those of STAMP v2: profile and group settings in one; the
//! kind of analysis with its statistical properties and filters in another
//! (Statistics, v2's Properties); the plot in the middle, with the table of
//! features beside it for plots of a single feature and the choice of plot
//! beneath it.

use crate::theme::ColorScheme;
use eframe::egui::{self, Color32, RichText};
use stamp_core::import::profiler::ProfilerFormat;
use stamp_core::stats::adjusted::{AdjustedMethod, Covariates};
use stamp_core::stats::ci::SampleCi;
use stamp_core::stats::community_analysis::{
    permutations_range_text, CommunityResults, CommunitySettings, DiversityTest, PERMUTATIONS,
};
use stamp_core::stats::correction::Correction;
use stamp_core::stats::correlation::CorrelationMethod;
use stamp_core::stats::diversity::{Distance, Normalisation};
use stamp_core::stats::effect_size::{GroupEffectSize, SampleEffectSize};
use stamp_core::stats::multi_group::MultiGroupTest;
use stamp_core::stats::post_hoc::PostHocTest;
use stamp_core::stats::results::Transform;
use stamp_core::stats::results::{
    format_fixed, format_p_value, FilterOperator, GroupCountFilter, SampleCountFilter,
};
use stamp_core::stats::table::{
    community_table, correlation_table, correlation_table_column, group_table, group_table_column,
    multi_group_table, multi_group_table_column, sample_table, Table,
};
use stamp_core::stats::two_group::GroupTest;
use stamp_core::stats::two_sample::SampleTest;
use stamp_core::stats::TestType;
use stamp_core::Unclassified;
use stamp_plot::figure::ItemKind;
use stamp_plot::Figure;
use std::sync::Arc;

use crate::assistant;
use crate::drop_down;
use crate::figure_painter;
use crate::icons;
use crate::jobs::Job;
use crate::layout::{self, Frame};
use crate::platform::{self, Auxiliary, Event, OpenedFile, Platform, ProfileDirectory, Request};
use crate::plot_config;
use crate::plots::{self, PlotKind, PlotSettings};
use crate::profile_table::{self, CellValues, ProfileTable};
use crate::row_selection;
use crate::select_features::{FeatureSelection, Outcome};
use crate::session::{Mode, Relation, Session};

const COVERAGES: [f64; 5] = [0.90, 0.95, 0.98, 0.99, 0.999];

/// Zoom of the plot when the application starts, and after a reset. A plot
/// of the default width fits beside the panels in a 1280-pixel window.
/// Number of plots kept, so that returning to one is instant.
const FIGURE_CACHE_SIZE: usize = 6;
/// Plots with more shapes than this (large heatmaps) are not kept.
const FIGURE_CACHE_SHAPES: usize = 200_000;
/// The zoom of the plot when STAMP first starts, and that Reset returns to.
const DEFAULT_ZOOM: f32 = 1.0;

/// The smallest and largest zoom that can be chosen (50% to 400%); Fit
/// enlarges a plot up to the largest.
const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 4.0;

/// The zoom that was the default before [`ZOOM_VERSION`] 1.
const OLD_DEFAULT_ZOOM: f32 = 1.15;

/// Identifies the default zoom. A remembered zoom that was the default of
/// an earlier version, saved under a smaller number, is replaced by the
/// current default.
///
/// 1: 100% (was 115%).
pub const ZOOM_VERSION: u32 = 1;
/// Seconds a slow plot computes before its progress is shown, so that
/// quick ones do not make the window flicker.
const PROGRESS_DELAY: f64 = 0.3;

/// How long a frame waits for a plot being built before showing the plot
/// before meanwhile (see `StampApp::plot_wait`).
const PLOT_WAIT: std::time::Duration = std::time::Duration::from_millis(25);

/// What the progress of a plot says while it is built, until a slow part
/// of it says what it is doing.
const DRAWING: &str = "Drawing the plot";

/// A plot being built on another thread, from a snapshot of the session.
struct PlotJob {
    /// The figure cache key of the plot.
    key: String,
    /// The figure, and the feature a co-occurrence scatter plot was drawn
    /// against when none was chosen.
    job: Job<(Figure, Option<String>)>,
    /// When it was first seen still running, in the time of the user
    /// interface.
    started: Option<f64>,
}
/// What the plot area says after the user cancelled the calculation of a plot.
const PLOT_CANCELLED: &str = plots::CANCELLED;

/// Example data built into the application: gut enterotypes from Arumugam et
/// al. (2011).
const ENTEROTYPES_PROFILE: &str =
    include_str!("../../../examples/EnterotypesArumugam/Enterotypes.profile.spf");
const ENTEROTYPES_METADATA: &str =
    include_str!("../../../examples/EnterotypesArumugam/Enterotypes.metadata.tsv");
/// Microbial communities of coal seams, from An et al. (2013); a profile of
/// sequence counts down to species, kept gzip-compressed.
const COAL_PROFILE_GZ: &[u8] = include_bytes!("../../../examples/CoalSeamGas/coal.spf.gz");
const COAL_METADATA: &str = include_str!("../../../examples/CoalSeamGas/coal.metadata.tsv");
/// Sediment metagenomes of glacier-fed streams in nine mountain ranges
/// (Michoud et al., 2025), an upstream and a downstream reach of each
/// stream, each randomly subsampled to 10 million read pairs and profiled
/// by SingleM against GlobDB R232: 158 samples, domain to species, with the
/// measurements made at each reach. The profile is kept gzip-compressed; the
/// metadata is compressed when the program is built.
const GLACIER_PROFILE_GZ: &[u8] =
    include_bytes!("../../../examples/GlacierFedStreams/glacier_streams.spf.gz");
const GLACIER_METADATA_GZ: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/glacier_streams.metadata.tsv.gz"));

/// The text of a gzip-compressed example.
fn unpack(data: &[u8]) -> Result<String, String> {
    use std::io::Read;
    let mut text = String::new();
    flate2::read::GzDecoder::new(data)
        .read_to_string(&mut text)
        .map_err(|error| format!("The example could not be read: {error}"))?;
    Ok(text)
}

/// The datasets built into the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Example {
    /// Proportions of phyla and genera in gut samples of three enterotypes.
    Enterotypes,
    /// Counts of sequences in coal-seam samples, with a full taxonomy.
    CoalSeamGas,
    /// SingleM coverage in 158 sediment metagenomes of glacier-fed streams.
    GlacierFedStreams,
}

impl Example {
    pub const ALL: [Example; 3] = [
        Example::Enterotypes,
        Example::CoalSeamGas,
        Example::GlacierFedStreams,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Example::Enterotypes => "Enterotypes",
            Example::CoalSeamGas => "Coal seam gas",
            Example::GlacierFedStreams => "Glacier-fed streams",
        }
    }

    /// What the dataset is, for a tooltip.
    pub fn description(self) -> &'static str {
        match self {
            Example::Enterotypes => {
                "Gut enterotypes (Arumugam et al., 2011): proportions of phyla and genera in 39 samples"
            }
            Example::CoalSeamGas => {
                "Coal seam microbial communities (An et al., 2013): sequence counts in 44 samples, \
                 domain to species"
            }
            Example::GlacierFedStreams => {
                "Sediment of glacier-fed streams in nine mountain ranges (Michoud et al., 2025): \
                 SingleM coverage against GlobDB, domain to species, in 158 metagenomes \
                 subsampled to 10 million read pairs, an upstream and a downstream reach of \
                 each stream, with the measurements made at each"
            }
        }
    }
}

/// The greatest width of the combo boxes in the side panels, in points.
pub(crate) const COMBO_WIDTH: f32 = 132.0;
/// The least: a box of very short choices is still easy to click.
const COMBO_MIN_WIDTH: f32 = 64.0;

/// The heading of the Metadata table's column of sample names, which is
/// also their name in the list of what a rule of the table is about.
const SAMPLE_COLUMN: &str = "Sample";

/// A combo box over a fixed list of choices. Returns true if the choice
/// changed.
/// The plot selector: the plots of a mode under a heading for each group,
/// with the checks on the tests last in theirs. Returns true if the user
/// chose another plot.
/// The choice of plot. `custom` names the plots the assistant drew, listed
/// last, and `shown` is the one of them shown when the custom plot is
/// chosen; `title` is what the box shows for the plot chosen now.
fn choose_plot(
    ui: &mut egui::Ui,
    mode: Mode,
    current: &mut PlotKind,
    custom: &[String],
    shown: &mut usize,
    title: &str,
) -> bool {
    let mut changed = false;
    let combo = egui::ComboBox::from_id_salt("plot-kind")
        .selected_text(title)
        .width(COMBO_WIDTH)
        .truncate()
        // Tall enough for every plot of a mode without scrolling, where the
        // window has room.
        .height(ui.ctx().content_rect().height())
        .show_ui(ui, |ui| {
            ui.set_min_width(200.0);
            // Rows close together, so that a mode's plots fit without
            // scrolling.
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().button_padding.y = 1.0;
            for (index, (group, kinds)) in PlotKind::grouped(mode).into_iter().enumerate() {
                if index > 0 {
                    ui.add_space(2.0);
                }
                // The size of the plot names beneath, in the strong (brighter)
                // text color: egui's interface font has no bold.
                let heading = egui::TextStyle::Button.resolve(ui.style()).size;
                ui.label(egui::RichText::new(group.name()).strong().size(heading));
                for kind in kinds {
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        if ui.selectable_label(*current == kind, kind.name()).clicked()
                            && *current != kind
                        {
                            *current = kind;
                            changed = true;
                        }
                    });
                }
            }
            if !custom.is_empty() {
                ui.add_space(2.0);
                let heading = egui::TextStyle::Button.resolve(ui.style()).size;
                ui.label(
                    egui::RichText::new(plots::PlotGroup::Custom.name())
                        .strong()
                        .size(heading),
                );
            }
            for (index, name) in custom.iter().enumerate() {
                let selected = *current == PlotKind::Custom && *shown == index;
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    if ui.selectable_label(selected, name).clicked() && !selected {
                        *current = PlotKind::Custom;
                        *shown = index;
                        changed = true;
                    }
                });
            }
        });
    combo.response.on_hover_text(title);
    changed
}

pub(crate) fn choose<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    id: &str,
    current: &mut T,
    options: &[(T, String)],
) -> bool {
    choose_grouped(ui, id, current, &[options])
}

/// As [`choose`], with the options in groups divided by lines.
pub(crate) fn choose_grouped<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    id: &str,
    current: &mut T,
    groups: &[&[(T, String)]],
) -> bool {
    let mut changed = false;
    let selected = groups
        .iter()
        .flat_map(|group| group.iter())
        .find(|(value, _)| value == current)
        .map(|(_, name)| name.clone())
        .unwrap_or_default();
    // As wide as its longest choice needs, so that a list of short names
    // is a small box, but no wider than `COMBO_WIDTH`, which keeps the side
    // panels narrow: longer choices are cut short in the box and shown in
    // full when pointed at.
    let font = egui::TextStyle::Button.resolve(ui.style());
    let longest = groups
        .iter()
        .flat_map(|group| group.iter())
        .map(|(_, name)| {
            ui.painter()
                .layout_no_wrap(name.clone(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0, f32::max);
    let spacing = ui.spacing();
    let needed =
        longest + 2.0 * spacing.button_padding.x + spacing.icon_width + spacing.icon_spacing + 2.0;
    let combo = egui::ComboBox::from_id_salt(id)
        .selected_text(selected.clone())
        .width(needed.clamp(COMBO_MIN_WIDTH, COMBO_WIDTH))
        .truncate();
    // The choices in one list, with a line above the first of each group
    // after the first.
    let options: Vec<&(T, String)> = groups.iter().flat_map(|group| group.iter()).collect();
    let names: Vec<&str> = options.iter().map(|(_, name)| name.as_str()).collect();
    let breaks: Vec<usize> = groups
        .iter()
        .scan(0, |before, group| {
            let place = *before;
            *before += group.len();
            Some(place)
        })
        .collect();
    let choices = drop_down::Choices {
        breaks: &breaks,
        ..drop_down::Choices::new(
            &names,
            options.iter().position(|(value, _)| value == current),
        )
    };
    let mut chosen = None;
    let shown = drop_down::show(
        combo,
        ui,
        ui.make_persistent_id(id),
        &choices,
        |ui, place| {
            let response = ui.selectable_label(*current == options[place].0, names[place]);
            if response.clicked() {
                chosen = Some(place);
            }
            response
        },
    );
    if let Some(place) = chosen.or(shown.entered) {
        if *current != options[place].0 {
            *current = options[place].0.clone();
            changed = true;
        }
    }
    shown.response.on_hover_text(selected);
    changed
}

/// As [`choose`], with the options `allowed` rejects shown greyed out,
/// with `why` as their hover text.
fn choose_allowed<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    id: &str,
    current: &mut T,
    options: &[(T, String)],
    allowed: impl Fn(&T) -> bool,
    why: &str,
) -> bool {
    let mut changed = false;
    let selected = options
        .iter()
        .find(|(value, _)| value == current)
        .map(|(_, name)| name.clone())
        .unwrap_or_default();
    let combo = egui::ComboBox::from_id_salt(id)
        .selected_text(selected.clone())
        .width(COMBO_WIDTH)
        .truncate();
    let names: Vec<&str> = options.iter().map(|(_, name)| name.as_str()).collect();
    let place = options.iter().position(|(value, _)| value == current);
    let choices = drop_down::Choices::new(&names, place);
    let mut chosen = None;
    let shown = drop_down::show(
        combo,
        ui,
        ui.make_persistent_id(id),
        &choices,
        |ui, place| {
            let (value, name) = &options[place];
            let response = ui.add_enabled(
                allowed(value),
                egui::Button::selectable(*current == *value, name.as_str()),
            );
            if response.clicked() {
                chosen = Some(place);
            }
            response.on_disabled_hover_text(why)
        },
    );
    // Enter takes the first choice listed only if it is one allowed.
    let entered = shown.entered.filter(|&place| allowed(&options[place].0));
    if let Some(place) = chosen.or(entered) {
        if *current != options[place].0 {
            *current = options[place].0.clone();
            changed = true;
        }
    }
    shown.response.on_hover_text(selected);
    changed
}

/// The tests offered in a test list. While the analysis is adjusted for
/// other fields only the tests that can be adjusted are offered, each
/// under the name of the method that then runs (`adjusted`), so that the
/// list says what is run; the current test is kept, under its own name, if
/// it has no adjusted form.
fn test_options<T: Copy + PartialEq>(
    all: &[T],
    current: T,
    adjusting: bool,
    name: impl Fn(T) -> &'static str,
    adjusted: impl Fn(T) -> Option<&'static str>,
) -> Vec<(T, String)> {
    all.iter()
        .filter_map(|&test| match (adjusting, adjusted(test)) {
            (false, _) => Some((test, name(test).to_string())),
            (true, Some(method)) => Some((test, method.to_string())),
            (true, None) if test == current => Some((test, name(test).to_string())),
            (true, None) => None,
        })
        .collect()
}

/// How many samples an adjusted analysis left out for want of a value
/// for a covariate, as a sentence; `None` if none were, or if the
/// analysis is not (or no longer) adjusted for `adjust_for`.
fn left_out_note(covariates: Option<&Covariates>, adjust_for: &[String]) -> Option<String> {
    let covariates = covariates.filter(|c| !c.is_empty() && c.names() == adjust_for)?;
    match covariates.left_out {
        0 => None,
        1 => Some("1 sample left out: no value for a covariate".to_string()),
        n => Some(format!("{n} samples left out: no value for a covariate")),
    }
}

/// What adjusting for other fields does, for the hover text of its control.
const ADJUST_HELP: &str = "Other metadata fields that may differ between the groups (or vary \
    with the field), such as age or sex. The test then asks whether the groups differ once these \
    fields are taken into account, and the test list names the method that runs: a linear model \
    in place of the t-test, ANOVA and Pearson correlation, logistic regression in place of the \
    presence/absence tests, and in place of the Mann-Whitney and Kruskal-Wallis H tests a \
    stratified rank test (for one categorical field) or ordinal regression. Tests with no \
    adjusted form leave the list. Samples with no value for a chosen field are left out.";

/// Hover text of a test that cannot be adjusted for other fields.
const NOT_ADJUSTABLE: &str = "This test cannot be adjusted for other fields: clear \"Adjust \
    for\" (under Design) to use it.";

/// Why a test that does not take samples in pairs is switched off while
/// the design is paired, and a paired one while it is not.
const NOT_PAIRED: &str = "The samples are paired (\"Samples paired by\", under Design), so only \
    the tests of paired samples apply.";
const NEEDS_PAIRS: &str = "This test compares samples in pairs: choose the field that pairs \
    them in \"Samples paired by\", under Design.";

/// What "Samples paired by" asks for.
const PAIR_HELP: &str = "The metadata field that says which samples belong together: the \
    subject, patient or site each came from, sampled once in every group. Choosing it makes \
    the design paired: the tests of features become their paired forms (the paired t-test, the \
    Wilcoxon signed-rank test, McNemar's test; the Friedman test for several groups), the \
    community tests permute samples only within each subject, and diversity is compared \
    within subjects. Samples without exactly one partner in every group are left out.";

/// The "Adjust for" control: a list of metadata fields to tick. `chosen`
/// keeps the order of `fields`.
pub(crate) fn adjust_for_control(
    ui: &mut egui::Ui,
    id: &str,
    fields: &[String],
    chosen: &mut Vec<String>,
) -> bool {
    let text = if chosen.is_empty() {
        "None".to_string()
    } else {
        chosen.join(", ")
    };
    let combo = egui::ComboBox::from_id_salt(id)
        .selected_text(text)
        .width(COMBO_WIDTH)
        .truncate()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    // Ticking a field leaves the list open, for the next.
    let choices = drop_down::Choices {
        closes: false,
        ..drop_down::Choices::new(fields, None)
    };
    // The field whose box was clicked, by place; and whether Clear was.
    let ticked = std::cell::Cell::new(None);
    let mut clear = false;
    let shown = drop_down::show_with(
        combo,
        ui,
        ui.make_persistent_id(id),
        &choices,
        |ui, place| {
            let mut on = chosen.contains(&fields[place]);
            let response = ui.checkbox(&mut on, fields[place].as_str());
            if response.changed() {
                ticked.set(Some(place));
            }
            response
        },
        |ui| {
            // Always there, so that the list is the same height before
            // and after the first field is ticked: an open list cannot
            // grow.
            ui.separator();
            let button = egui::Button::new("Clear");
            clear = ui.add_enabled(!chosen.is_empty(), button).clicked();
        },
    );
    // Enter in the search box ticks (or unticks) the first field listed.
    let changed = clear || ticked.get().or(shown.entered).is_some();
    if clear {
        chosen.clear();
    } else if let Some(place) = ticked.get().or(shown.entered) {
        let field = &fields[place];
        if chosen.contains(field) {
            chosen.retain(|f| f != field);
        } else {
            chosen.push(field.clone());
        }
        chosen.sort_by_key(|f| fields.iter().position(|g| g == f));
    }
    shown.response.on_hover_text(ADJUST_HELP);
    changed
}

fn named<T: Copy>(items: &[T], name: impl Fn(T) -> &'static str) -> Vec<(T, String)> {
    items
        .iter()
        .map(|&item| (item, name(item).to_string()))
        .collect()
}

/// The order of names in the drop-down lists (of metadata fields, their
/// values, groups, samples and features): alphabetical, ignoring case, with
/// the numbers in names in numeric order ("S2" before "S10"). Names that
/// differ only in case or in leading zeros keep a fixed order.
pub fn name_order(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn digits(chars: &mut std::iter::Peekable<std::str::Chars>) -> String {
        let mut run = String::new();
        while let Some(c) = chars.next_if(char::is_ascii_digit) {
            run.push(c);
        }
        run
    }
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let order = match (x.peek(), y.peek()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let (m, n) = (digits(&mut x), digits(&mut y));
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                m.len().cmp(&n.len()).then_with(|| m.cmp(n))
            }
            (Some(&c), Some(&d)) => {
                x.next();
                y.next();
                c.to_lowercase().cmp(d.to_lowercase())
            }
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

/// `names` in the order of the drop-down lists ([`name_order`]).
pub fn alphabetical<T: AsRef<str>>(names: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut names: Vec<T> = names.into_iter().collect();
    names.sort_by(|a, b| name_order(a.as_ref(), b.as_ref()));
    names
}

fn strings(items: impl IntoIterator<Item = impl AsRef<str>>) -> Vec<(String, String)> {
    items
        .into_iter()
        .map(|s| (s.as_ref().to_string(), s.as_ref().to_string()))
        .collect()
}

/// The margins inside a frame around its contents, across and down.
const FRAME_MARGIN: (i8, i8) = (6, 4);

/// The rows `locked` followed by those of `clicked` not among them: the
/// rows selected in a table, given those the Highlight controls hold
/// selected and those clicked.
fn with_locked(mut locked: Vec<String>, clicked: Vec<String>) -> Vec<String> {
    if locked.is_empty() {
        return clicked;
    }
    let held: std::collections::HashSet<String> = locked.iter().cloned().collect();
    locked.extend(clicked.into_iter().filter(|row| !held.contains(row)));
    locked
}

/// The rows of a table in the order shown, from `rows`, when the row
/// `clicked` was clicked with Shift held (for the range it selects); empty
/// otherwise, so that the list is made only when needed.
fn shift_order(
    clicked: &Option<(String, egui::Modifiers)>,
    rows: impl FnOnce() -> Vec<String>,
) -> Vec<String> {
    if clicked
        .as_ref()
        .is_some_and(|(_, modifiers)| modifiers.shift)
    {
        rows()
    } else {
        Vec::new()
    }
}

/// Text in a table cell. Unlike an ordinary label its text cannot be
/// selected, so the pointer keeps its arrow and a click anywhere in the cell
/// reaches the row.
fn plain_label(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    ui.add(egui::Label::new(text).selectable(false));
}

/// The width, in points, the Statistics frame needs for the buttons of the
/// four kinds of analysis at its top to sit in one row: their text, the
/// padding of each, the spaces between them and the frame's margins.
pub fn analysis_buttons_width(ctx: &egui::Context) -> f32 {
    let style = ctx.global_style();
    let font = egui::TextStyle::Button.resolve(&style);
    let text: f32 = Mode::ALL
        .iter()
        .map(|mode| {
            ctx.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(mode.name().to_string(), font.clone(), Color32::WHITE)
                    .size()
                    .x
            })
        })
        .sum();
    let buttons = Mode::ALL.len() as f32;
    text + buttons * 2.0 * style.spacing.button_padding.x
        + (buttons - 1.0) * style.spacing.item_spacing.x
        + 2.0 * f32::from(FRAME_MARGIN.0)
        // The frame's scroll bar, which takes room of its own.
        + style.spacing.scroll.allocated_width()
        // Rounding of the text widths and of the frame's place.
        + 4.0
}

/// The step of the arrow keys for a table of rows that has the keyboard: 1
/// for Down, -1 for Up. A table takes the keyboard when one of its rows is
/// clicked ([`table_focus`]), and keeps it until something else is clicked;
/// meanwhile Up and Down move its selection instead of egui's focus.
fn table_keys(ui: &egui::Ui, id: egui::Id) -> isize {
    if !ui.memory(|m| m.has_focus(id)) {
        return 0;
    }
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                vertical_arrows: true,
                ..Default::default()
            },
        )
    });
    ui.input_mut(|i| {
        let down = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
        let up = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
        isize::from(down) - isize::from(up)
    })
}

/// Give the table at `rect` the keyboard when one of its rows was clicked,
/// and take it away when something else is clicked.
fn table_focus(ui: &egui::Ui, id: egui::Id, rect: egui::Rect, row_clicked: bool) {
    let response = ui.interact(rect, id, egui::Sense::focusable_noninteractive());
    if row_clicked {
        response.request_focus();
    } else if response.has_focus()
        && ui.input(|i| {
            i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|p| rect.contains(p))
        })
    {
        response.surrender_focus();
    }
}

/// The row `step` rows from `current` (or the first or last row when there
/// is no current one), kept within `rows`.
fn step_row(current: Option<usize>, step: isize, rows: usize) -> Option<usize> {
    if step == 0 || rows == 0 {
        return None;
    }
    Some(match current {
        Some(row) => row.saturating_add_signed(step).min(rows - 1),
        None if step > 0 => 0,
        None => rows - 1,
    })
}

/// Order of two table cells: numbers by value (a p-value shown as a bound,
/// such as `< 1e-15`, by its bound), ahead of text, which is compared
/// without regard to case.
#[cfg(test)]
fn compare_cells(a: &str, b: &str) -> std::cmp::Ordering {
    CellKey::of(a).cmp(&CellKey::of(b))
}

/// A value worked out from the state of the window, kept with what it was
/// worked out from (the key) until that changes.
type Cached<K, V> = std::cell::RefCell<Option<(K, V)>>;

/// A row of the Feature table as kept between frames: which row of the
/// results it shows, and whether that feature passes the filters. Its
/// cells are written only when the row is on screen (or its column is
/// sorted), as tens of thousands of rows take a while to write.
struct FeatureEntry {
    /// Index into the rows of the results.
    row: usize,
    active: bool,
}

/// The rows of the Feature table as shown: indices, in the order shown,
/// into the rows of the table in alphabetical order.
struct FeatureView<'a> {
    app: &'a StampApp,
    entries: &'a [FeatureEntry],
    order: std::rc::Rc<Vec<usize>>,
}

impl<'a> FeatureView<'a> {
    fn len(&self) -> usize {
        self.order.len()
    }

    fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The feature of the row at `position`.
    fn name(&self, position: usize) -> &'a str {
        self.app
            .feature_name(self.entries[self.order[position]].row)
    }

    /// The row at `position`, written out.
    fn row(&self, position: usize) -> FeatureRow {
        self.app.feature_row(&self.entries[self.order[position]])
    }
}

/// A table cell as it is sorted: numbers by value (a p-value shown as a
/// bound, such as `< 1e-15`, by its bound), ahead of text, which is
/// compared without regard to case. An undefined value ("nan") comes last
/// in either direction.
enum CellKey {
    Number(f64),
    Text(String),
    Undefined,
}

impl CellKey {
    fn of(cell: &str) -> CellKey {
        match cell.trim().trim_start_matches('<').trim().parse::<f64>() {
            Ok(number) if number.is_nan() => CellKey::Undefined,
            Ok(number) => CellKey::Number(number),
            Err(_) => CellKey::Text(cell.to_lowercase()),
        }
    }

    fn cmp(&self, other: &CellKey) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        match (self, other) {
            (CellKey::Number(x), CellKey::Number(y)) => x.total_cmp(y),
            (CellKey::Number(_), CellKey::Text(_)) => Ordering::Less,
            (CellKey::Text(_), CellKey::Number(_)) => Ordering::Greater,
            (CellKey::Text(a), CellKey::Text(b)) => a.cmp(b),
            (CellKey::Undefined, CellKey::Undefined) => Ordering::Equal,
            (CellKey::Undefined, _) => Ordering::Greater,
            (_, CellKey::Undefined) => Ordering::Less,
        }
    }
}

/// The column a table is sorted by, chosen by clicking its heading.
/// Clicking the same heading again reverses the order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SortState {
    column: Option<usize>,
    descending: bool,
}

impl SortState {
    /// Sort by `column`, or reverse the order if it is already sorted by it.
    pub fn click(&mut self, column: usize) {
        if self.column == Some(column) {
            self.descending = !self.descending;
        } else {
            *self = SortState {
                column: Some(column),
                descending: false,
            };
        }
    }

    /// The column sorted by and whether the order is descending.
    pub fn sorted_by(&self) -> Option<(usize, bool)> {
        self.column.map(|column| (column, self.descending))
    }

    /// The order in which to show `count` rows, given the text of each
    /// row's cell in a column. Rows that compare equal keep their order.
    pub fn order<'a>(&self, count: usize, cell: impl Fn(usize, usize) -> &'a str) -> Vec<usize> {
        let mut order: Vec<usize> = (0..count).collect();
        if let Some(column) = self.column {
            // Each cell is read as a number (or lower-cased) once, rather
            // than at every comparison.
            let keys: Vec<CellKey> = (0..count)
                .map(|row| CellKey::of(cell(row, column)))
                .collect();
            order.sort_by(|&a, &b| {
                let ordering = keys[a].cmp(&keys[b]);
                let undefined = |k: &CellKey| matches!(k, CellKey::Undefined);
                if self.descending && !undefined(&keys[a]) && !undefined(&keys[b]) {
                    ordering.reverse()
                } else {
                    ordering
                }
            });
        }
        order
    }

    /// A column heading that sorts the table when clicked. An arrow marks
    /// the sorted column: pointing up for ascending order.
    fn heading(&mut self, ui: &mut egui::Ui, column: usize, text: &str) {
        let mut clicked = false;
        // Wrapped, so that a long heading does not widen its column.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if self.column == Some(column) {
                // Drawn rather than written: the fonts lack arrow glyphs.
                let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 12.0), egui::Sense::hover());
                let (centre, half) = (rect.center(), 3.5);
                let tip = if self.descending { half } else { -half };
                let points = vec![
                    egui::pos2(centre.x, centre.y + tip),
                    egui::pos2(centre.x + half, centre.y - tip),
                    egui::pos2(centre.x - half, centre.y - tip),
                ];
                let color = ui.visuals().strong_text_color();
                ui.painter().add(egui::Shape::convex_polygon(
                    points,
                    color,
                    egui::Stroke::NONE,
                ));
            }
            let label = egui::Label::new(RichText::new(text).strong())
                .selectable(false)
                .sense(egui::Sense::click());
            clicked = ui
                .add(label)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Click to sort by this column; click again to reverse the order")
                .clicked();
        });
        if clicked {
            self.click(column);
        }
    }
}

/// A labelled row of a settings grid.
/// Controls that are switched off together, or share a hover text, in a
/// cell of a grid: use this there in place of `ui.add_enabled_ui` and
/// `ui.scope`. Those take the whole height of the cell, which is the
/// height its row had in the last frame, and hand it back as their own, so
/// a row holding one never gets shorter: when a tall row above it goes (a
/// long note that no longer applies), the row that takes its place keeps
/// its height, and the controls below stay where the note pushed them.
/// This is as tall as what it holds, like `ui.horizontal`, which it is.
pub fn cell<R>(
    ui: &mut egui::Ui,
    enabled: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    ui.horizontal(|ui| {
        if !enabled {
            ui.disable();
        }
        add(ui)
    })
}

fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui) -> bool) -> bool {
    ui.label(label);
    let changed = add(ui);
    ui.end_row();
    changed
}

/// A section of a side panel that can be folded away, open to begin with.
fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(RichText::new(title).heading())
        .default_open(true)
        .show(ui, add);
    ui.add_space(4.0);
}

/// A part of a section that folds away, under a bold heading: the arrow
/// or the heading folds and unfolds it. Open to begin with.
fn sub_panel(ui: &mut egui::Ui, id: &str, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    use egui::collapsing_header::{paint_default_icon, CollapsingState};
    let id = ui.make_persistent_id(id);
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let header = ui.horizontal(|ui| {
        state.show_toggle_button(ui, paint_default_icon);
        // The interface font has no bold: the heading is drawn twice, a
        // fraction of a point apart, which thickens its strokes.
        let font = egui::TextStyle::Body.resolve(ui.style());
        let color = ui.visuals().strong_text_color();
        let galley = ui.painter().layout_no_wrap(title.to_string(), font, color);
        let (rect, heading) = ui.allocate_exact_size(galley.size(), egui::Sense::click());
        ui.painter().galley(rect.min, galley.clone(), color);
        ui.painter()
            .galley(rect.min + egui::vec2(0.6, 0.0), galley, color);
        heading.clicked()
    });
    // The arrow folds and unfolds by itself; so does the heading.
    if header.inner {
        state.toggle(ui);
    }
    state.show_body_indented(&header.response, ui, add);
}

/// A sequence-count filter as the user set it: whether it is on, its kind
/// (an index into the kinds offered) and its one or two thresholds.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct CountFilterUi {
    enabled: bool,
    kind: usize,
    first: f64,
    second: f64,
}

impl Default for CountFilterUi {
    fn default() -> Self {
        CountFilterUi::starting_at(1.0)
    }
}

impl CountFilterUi {
    /// A filter that is off, with both thresholds at `threshold`.
    fn starting_at(threshold: f64) -> CountFilterUi {
        CountFilterUi {
            enabled: false,
            kind: 0,
            first: threshold,
            second: threshold,
        }
    }
}

impl CountFilterUi {
    /// Rows of a filter grid: the kind with its on/off box, then the
    /// thresholds. `second_label` names the second sample or group.
    fn rows(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        label: &str,
        kinds: &[&str],
        second_label: &str,
    ) {
        // A kind read from a session file may be out of range.
        self.kind = self.kind.min(kinds.len().saturating_sub(1));
        let options: Vec<(usize, String)> = kinds
            .iter()
            .enumerate()
            .map(|(i, k)| (i, k.to_string()))
            .collect();
        ui.checkbox(&mut self.enabled, label);
        cell(ui, self.enabled, |ui| {
            choose(ui, id, &mut self.kind, &options)
        });
        ui.end_row();

        let independent = kinds[self.kind].starts_with("independent");
        let first_label = if independent {
            second_label.replace('2', "1")
        } else {
            // "Maximum (<):" or "Minimum (<):"
            let mut kind = kinds[self.kind].to_string();
            kind[..1].make_ascii_uppercase();
            format!("{kind} (<):")
        };
        ui.add_enabled(self.enabled, egui::Label::new(first_label));
        ui.add_enabled(
            self.enabled,
            egui::DragValue::new(&mut self.first)
                .speed(1.0)
                .range(0.0..=f64::MAX),
        );
        ui.end_row();
        if independent {
            ui.add_enabled(self.enabled, egui::Label::new(second_label));
            ui.add_enabled(
                self.enabled,
                egui::DragValue::new(&mut self.second)
                    .speed(1.0)
                    .range(0.0..=f64::MAX),
            );
            ui.end_row();
        }
    }

    fn sample(&self) -> Option<SampleCountFilter> {
        self.enabled.then_some(match self.kind {
            0 => SampleCountFilter::Maximum(self.first),
            1 => SampleCountFilter::Minimum(self.first),
            _ => SampleCountFilter::Independent(self.first, self.second),
        })
    }

    fn group(&self) -> Option<GroupCountFilter> {
        self.enabled.then_some(match self.kind {
            0 => GroupCountFilter::Maximum(self.first),
            1 => GroupCountFilter::Minimum(self.first),
            2 => GroupCountFilter::IndependentMaximum(self.first, self.second),
            _ => GroupCountFilter::IndependentMinimum(self.first, self.second),
        })
    }
}

/// The filters each analysis starts with, in the order of `Mode::ALL`. They
/// are those of STAMP v2: the multiple-group effect size (eta-squared, or
/// the measure that goes with another test) lies between zero and one, so
/// its filter starts at 0.8.
/// What the transform does, for the hover text of its control.
const TRANSFORM_HELP: &str = "Centred log-ratio: p-values are computed from the logarithm of \
    each feature relative to the geometric mean of its sample, which removes the constraint \
    that proportions sum to one. Effect sizes, confidence intervals and plots stay in \
    proportions, except the effect sizes computed from the statistic of the test \
    (eta-squared (H) and Kendall's W).";

/// What the effect size of the multiple-group analysis is, for the hover
/// text of its name.
const MULTI_EFFECT_SIZE_HELP: &str = "The effect size goes with the statistical test. ANOVA and \
    Welch's ANOVA: eta-squared, the share of the variation in a feature that lies between the \
    groups. Kruskal-Wallis H test: eta-squared (H), computed from the H statistic, the share \
    of the variation in the ranks. Friedman test: Kendall's W, how consistently the subjects \
    rank the groups. Chi-square test (presence/absence): Cram\u{e9}r's V, the strength of the \
    association between group and presence. Adjusted for covariates: partial eta-squared. \
    Each lies between 0 (no difference) and 1.";

fn starting_filters() -> [FilterUi; 4] {
    let mut filters = [
        FilterUi::default(),
        FilterUi::default(),
        FilterUi::default(),
        FilterUi::default(),
    ];
    filters[mode_slot(Mode::MultipleGroups)].effect1_minimum = 0.8;
    // A correlation coefficient also lies within one of zero.
    filters[mode_slot(Mode::Correlation)].effect1_minimum = 0.5;
    filters
}

/// The user's filter settings, kept even while a filter is switched off.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct FilterUi {
    p_enabled: bool,
    p_value: f64,
    sequences: CountFilterUi,
    parent_sequences: CountFilterUi,
    effect1_enabled: bool,
    effect1_measure: usize,
    effect1_minimum: f64,
    effect2_enabled: bool,
    effect2_measure: usize,
    effect2_minimum: f64,
    operator: FilterOperator,
}

impl Default for FilterUi {
    fn default() -> Self {
        FilterUi {
            p_enabled: true,
            p_value: 0.05,
            // The thresholds STAMP v2 starts with.
            sequences: CountFilterUi::starting_at(5.0),
            parent_sequences: CountFilterUi::starting_at(1.0),
            effect1_enabled: false,
            effect1_measure: 0,
            effect1_minimum: 1.0,
            effect2_enabled: false,
            effect2_measure: 1,
            effect2_minimum: 2.0,
            operator: FilterOperator::Or,
        }
    }
}

impl FilterUi {
    /// Controls for the filters, in the order of STAMP v2: the p-value
    /// filter, the sequence filters, the effect-size filters and the number
    /// of features left, each set apart by a line.
    ///
    /// `measures` names the effect-size measures and `count_kinds` the
    /// sequence-count filters; an empty `count_kinds` hides those filters.
    /// `second_label` is "Sample 2 (<):" or "Group 2 (<):".
    #[allow(clippy::too_many_arguments)]
    fn show(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        measures: &[&str],
        count_kinds: &[&str],
        second_label: &str,
        active_features: (usize, usize),
        q_values: bool,
    ) -> bool {
        let before = self.clone();
        // A false discovery rate gives q-values; the plots name them so too.
        let p_label = if q_values {
            "q-value filter (>):"
        } else {
            "p-value filter (>):"
        };

        egui::Grid::new(format!("{id}-p-filter"))
            .num_columns(2)
            .show(ui, |ui| {
                ui.checkbox(&mut self.p_enabled, p_label);
                ui.add_enabled(
                    self.p_enabled,
                    egui::DragValue::new(&mut self.p_value)
                        .speed(0.001)
                        .range(0.0..=1.0),
                );
                ui.end_row();
            });

        if !count_kinds.is_empty() {
            ui.separator();
            egui::Grid::new(format!("{id}-count-filters"))
                .num_columns(2)
                .show(ui, |ui| {
                    self.sequences.rows(
                        ui,
                        &format!("{id}-seq"),
                        "Sequence filter:",
                        count_kinds,
                        second_label,
                    );
                    self.parent_sequences.rows(
                        ui,
                        &format!("{id}-parent-seq"),
                        "Parent seq. filter:",
                        count_kinds,
                        second_label,
                    );
                });
        }

        ui.separator();
        let options: Vec<(usize, String)> = measures
            .iter()
            .enumerate()
            .map(|(i, m)| (i, m.to_string()))
            .collect();
        let two = measures.len() > 1;
        egui::Grid::new(format!("{id}-effect-filters"))
            .num_columns(2)
            .show(ui, |ui| {
                let label = if two {
                    "Effect size filter 1:"
                } else {
                    "Effect size filter (<):"
                };
                ui.checkbox(&mut self.effect1_enabled, label);
                if two {
                    cell(ui, self.effect1_enabled, |ui| {
                        choose(
                            ui,
                            &format!("{id}-effect1"),
                            &mut self.effect1_measure,
                            &options,
                        )
                    });
                    ui.end_row();
                    ui.add_enabled(self.effect1_enabled, egui::Label::new("Effect size (<):"));
                }
                ui.add_enabled(
                    self.effect1_enabled,
                    egui::DragValue::new(&mut self.effect1_minimum)
                        .speed(0.05)
                        .range(0.0..=f64::MAX),
                );
                ui.end_row();

                if two {
                    let both = self.effect1_enabled && self.effect2_enabled;
                    ui.add_enabled(both, egui::Label::new("Remove a feature failing"));
                    cell(ui, both, |ui| {
                        choose(
                            ui,
                            &format!("{id}-operator"),
                            &mut self.operator,
                            &[
                                (FilterOperator::Or, "either filter (OR)".to_string()),
                                (FilterOperator::And, "both filters (AND)".to_string()),
                            ],
                        )
                    });
                    ui.end_row();

                    ui.checkbox(&mut self.effect2_enabled, "Effect size filter 2:");
                    cell(ui, self.effect2_enabled, |ui| {
                        choose(
                            ui,
                            &format!("{id}-effect2"),
                            &mut self.effect2_measure,
                            &options,
                        )
                    });
                    ui.end_row();
                    ui.add_enabled(self.effect2_enabled, egui::Label::new("Effect size (<):"));
                    ui.add_enabled(
                        self.effect2_enabled,
                        egui::DragValue::new(&mut self.effect2_minimum)
                            .speed(0.05)
                            .range(0.0..=f64::MAX),
                    );
                    ui.end_row();
                }
            });

        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Number active features:");
            let (total, active) = active_features;
            ui.label(RichText::new(active.to_string()).strong())
                .on_hover_text(format!("{active} of {total} features pass the filters"));
        });
        *self != before
    }
}

const SAMPLE_COUNT_KINDS: [&str; 3] = ["maximum", "minimum", "independent"];
const GROUP_COUNT_KINDS: [&str; 4] = [
    "maximum",
    "minimum",
    "independent, maximum",
    "independent, minimum",
];

/// Keyboard shortcuts, as in STAMP v2.
/// The keyboard shortcuts. Each is Ctrl (Command on a Mac) with a letter;
/// those of the View menu add Shift. No two are the same
/// ([`shortcut::ALL`], checked by a test).
pub mod shortcut {
    use eframe::egui::{Key, KeyboardShortcut, Modifiers};

    const fn command(key: Key) -> KeyboardShortcut {
        KeyboardShortcut::new(Modifiers::COMMAND, key)
    }
    const fn command_shift(key: Key) -> KeyboardShortcut {
        KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), key)
    }
    // File
    pub const LOAD_PROFILE: KeyboardShortcut = command(Key::O);
    // Not M or W: on a Mac, Command with those minimises and closes the
    // window.
    pub const LOAD_METADATA: KeyboardShortcut = command(Key::T);
    pub const LOAD_SESSION: KeyboardShortcut = command(Key::L);
    pub const SAVE_SESSION: KeyboardShortcut = command(Key::S);
    pub const EXIT: KeyboardShortcut = command(Key::Q);
    // Edit
    pub const UNDO: KeyboardShortcut = command(Key::Z);
    pub const REDO: KeyboardShortcut = command_shift(Key::Z);
    pub const REDO_Y: KeyboardShortcut = command(Key::Y);
    // View
    pub const GROUPS: KeyboardShortcut = command_shift(Key::G);
    pub const STATISTICS: KeyboardShortcut = command_shift(Key::S);
    pub const CONFIGURE_PLOT: KeyboardShortcut = command_shift(Key::E);
    pub const FEATURES: KeyboardShortcut = command_shift(Key::F);
    pub const METADATA: KeyboardShortcut = command_shift(Key::M);
    pub const PROFILE_TABLE: KeyboardShortcut = command_shift(Key::P);
    pub const RESULTS: KeyboardShortcut = command_shift(Key::R);
    pub const COMMUNITY: KeyboardShortcut = command_shift(Key::C);
    pub const ANCOM: KeyboardShortcut = command_shift(Key::A);
    pub const PLOT_WINDOW: KeyboardShortcut = command_shift(Key::W);
    // Settings, Assistant, Help
    pub const PREFERENCES: KeyboardShortcut = command(Key::P);
    pub const WIZARD: KeyboardShortcut = command(Key::G);
    pub const DOCUMENTATION: KeyboardShortcut = command(Key::D);
    pub const FORUM: KeyboardShortcut = command(Key::F);

    /// Every shortcut with what it does. Those with Shift come first:
    /// they must be looked for first, since a shortcut without Shift is
    /// also taken as pressed while Shift is held.
    pub const ALL: [(KeyboardShortcut, &str); 22] = [
        (REDO, "Redo"),
        (GROUPS, "Show or hide the Data panel"),
        (STATISTICS, "Show or hide the Statistics panel"),
        (CONFIGURE_PLOT, "Show or hide the Plot panel"),
        (FEATURES, "Show or hide the Features panel"),
        (METADATA, "Show or hide the Metadata panel"),
        (PROFILE_TABLE, "Show or hide the Profile panel"),
        (RESULTS, "Show or hide the Results panel"),
        (COMMUNITY, "Show or hide the Community panel"),
        (ANCOM, "Show or hide the ANCOM panel"),
        (PLOT_WINDOW, "Send the plot to a window of its own"),
        (LOAD_PROFILE, "Load profile file"),
        (LOAD_METADATA, "Load metadata"),
        (LOAD_SESSION, "Load session"),
        (SAVE_SESSION, "Save session"),
        (EXIT, "Exit"),
        (UNDO, "Undo"),
        (REDO_Y, "Redo"),
        (PREFERENCES, "Preferences"),
        (WIZARD, "Analysis wizard"),
        (DOCUMENTATION, "Documentation"),
        (FORUM, "Forum"),
    ];
}

/// A profile format chosen by the user when automatic detection could not
/// determine the format of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManualFormat {
    StampProfile,
    Biom,
    Mothur,
    Profiler(ProfilerFormat),
}

impl ManualFormat {
    fn all() -> Vec<ManualFormat> {
        let mut formats = vec![
            ManualFormat::StampProfile,
            ManualFormat::Biom,
            ManualFormat::Mothur,
        ];
        formats.extend(ProfilerFormat::ALL.into_iter().map(ManualFormat::Profiler));
        formats
    }

    fn label(self) -> &'static str {
        match self {
            ManualFormat::StampProfile => "STAMP profile (.spf)",
            ManualFormat::Biom => "BIOM table (.biom)",
            ManualFormat::Mothur => "mothur taxonomy file",
            ManualFormat::Profiler(format) => format.name(),
        }
    }
}

/// A profile in another format that is being opened: the file, and what
/// still has to be chosen before a STAMP profile can be made from it.
enum PendingProfile {
    /// A BIOM table: which observation metadata gives the hierarchy.
    Biom {
        file: OpenedFile,
        fields: Vec<String>,
        chosen: Option<String>,
    },
    /// A mothur taxonomy file: its groups file and, optionally, names file.
    Mothur {
        taxonomy: OpenedFile,
        groups: Option<OpenedFile>,
        names: Option<OpenedFile>,
    },
    /// A directory holding profiles of several kinds (HUMAnN's three tables,
    /// or Kraken and Bracken reports): which kind to load, with the number
    /// of files of each.
    Directory {
        directory: ProfileDirectory,
        formats: Vec<(ProfilerFormat, usize)>,
        chosen: ProfilerFormat,
    },
    /// A file whose format could not be determined automatically: ask the user
    /// which format it is.
    UnknownFormat {
        file: OpenedFile,
        chosen: ManualFormat,
    },
}

/// A plot sent to a window of its own: a copy that stays as it was while
/// the main window moves on.
struct PlotWindow {
    id: u64,
    title: String,
    figure: Figure,
    /// The name its saved images are given to begin with, without the
    /// extension ([`StampApp::plot_file_name`] when it was opened).
    file_stem: String,
    /// Where the window is put when it opens, beside the main window;
    /// found in the first frame it is shown and kept, so that the window
    /// stays where the user moves it.
    position: Option<egui::Pos2>,
    /// The resolution being chosen for a PNG image of this plot, while
    /// that dialog is open.
    png_dpi: Option<f64>,
    /// Whether the window's title bar has been given the theme of the
    /// color scheme since the window came to the front.
    title_bar_themed: bool,
}

/// What is remembered from one run to the next: the layout of the window,
/// the preferences and the settings of the plots.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Saved {
    /// Whether the window was dark, as saved before there were color
    /// schemes; used only when `color_scheme` is missing.
    pub dark_mode: bool,
    /// The color scheme of the window; `None` in what was saved before
    /// there were color schemes.
    pub color_scheme: Option<ColorScheme>,
    /// The [`SCHEME_VERSION`] the color scheme was saved under; zero for
    /// one saved before there was one.
    pub scheme_version: u32,
    /// The [`ZOOM_VERSION`] the zoom was saved under; zero for one saved
    /// before there was one.
    pub zoom_version: u32,
    pub show_profile_panel: bool,
    pub show_properties_panel: bool,
    pub show_feature_table: bool,
    pub show_metadata_table: bool,
    pub show_profile_table: bool,
    /// Whether the Results table is shown; shown in what was saved before
    /// it was remembered.
    pub show_results_table: bool,
    /// Whether the Community table is shown.
    pub show_community_table: bool,
    /// Whether the ANCOM table is shown.
    pub show_ancom_table: bool,
    pub show_plot_config: bool,
    /// Whether PNG images are saved on a transparent background.
    pub png_transparent: bool,
    pub zoom: f32,
    /// Whether the plot is shrunk to fit the plot area ("Fit" beside the
    /// zoom) instead of shown at `zoom`; off in what was saved before
    /// there was the choice.
    pub zoom_fit: bool,
    pub seed: u64,
    pub replicates: usize,
    pub pseudocount: f64,
    /// The number of threads the analyses share their work among; 0 (and
    /// what settings saved before there was the choice give) for one per
    /// core.
    pub threads: usize,
    pub other_samples_color: stamp_plot::Color,
    /// The settings of the community analysis (Statistics > Community
    /// statistics).
    pub community: CommunitySettings,
    /// The settings of ANCOM (in its table and the options of its plot).
    pub ancom: crate::session::AncomSettings,
    pub plots: PlotSettings,
    /// The [`DEFAULTS_VERSION`] the plot settings were saved under; zero
    /// for settings saved before there was one.
    pub defaults_version: u32,
    /// The assistant program last opened (the name of a
    /// [`assistant::launch::Agent`]); empty for Claude Code.
    pub assistant_program: String,
    /// Where the frames of the window are, and the [`layout::LAYOUT_VERSION`]
    /// it was saved under (zero before there was one).
    pub layout: Option<egui_tiles::Tree<Frame>>,
    pub layout_version: u32,
}

/// Identifies the starting values of the plot settings. Remembered plot
/// settings are only restored if they were saved under the same number;
/// otherwise the plots start from the current defaults. **Increase it
/// whenever a default in `PlotSettings::default()` changes**, or people who
/// have run an earlier version will keep the old value without having
/// chosen it.
///
/// 1: legends placed by "Best" (were at fixed corners, or absent).
/// 2: feature names and p-values of the extended error bar and post-hoc
///    plots at 9 points (were 8).
/// 3: composition plot: samples sorted by composition (clustered) within
///    their groups, the groups named beneath their bars and set apart by 6
///    points.
/// 4: marker sizes are areas in square points on every plot (the box,
///    prevalence and diversity plots had "point sizes" in other units).
/// 5: grid lines drawn by default on every plot that has them.
/// 6: the heatmap of samples shows the 25 most abundant features (was all).
/// 7: larger, stronger markers: the prevalence-abundance plot's of area 20
///    (was 12) at opacity 0.7 (was 0.45), and the points of samples on the
///    box-style plots of area 14 (was 6).
pub const DEFAULTS_VERSION: u32 = 7;

/// Identifies the default color scheme. A remembered scheme that was the
/// default of an earlier version, saved under a smaller number, is replaced
/// by the current default; one chosen by hand is kept.
///
/// 1: Classic light (was Dark).
pub const SCHEME_VERSION: u32 = 1;

impl Saved {
    /// The same, with plot settings saved under other defaults replaced by
    /// the current ones. Everything else that is remembered is kept.
    pub fn up_to_date(mut self) -> Saved {
        if self.defaults_version != DEFAULTS_VERSION {
            // The Preferences kept with the plot settings are the user's
            // choices for every plot, not defaults of a plot: they stay.
            // (They used to be reset with the rest.)
            let old = std::mem::take(&mut self.plots);
            self.plots = PlotSettings {
                min_p_exponent: old.min_p_exponent,
                axes_color: old.axes_color,
                figure_border: old.figure_border,
                sample_colors: old.sample_colors,
                unclassified_color: old.unclassified_color,
                fonts: old.fonts,
                ..PlotSettings::default()
            };
            self.defaults_version = DEFAULTS_VERSION;
        }
        if self.scheme_version < 1 {
            // Dark was the default before; it cannot be told from Dark
            // chosen by hand, so it goes over to the new default.
            let dark = match self.color_scheme {
                Some(scheme) => scheme == ColorScheme::Dark,
                None => self.dark_mode,
            };
            if dark {
                self.color_scheme = Some(ColorScheme::default());
                self.dark_mode = ColorScheme::default().is_dark();
            }
        }
        self.scheme_version = SCHEME_VERSION;
        if self.zoom_version < 1 && self.zoom == OLD_DEFAULT_ZOOM {
            self.zoom = DEFAULT_ZOOM;
        }
        self.zoom_version = ZOOM_VERSION;
        self
    }
}

impl Default for Saved {
    fn default() -> Self {
        let session = Session::default();
        Saved {
            dark_mode: ColorScheme::default().is_dark(),
            color_scheme: None,
            scheme_version: 0,
            zoom_version: 0,
            show_profile_panel: true,
            show_properties_panel: true,
            show_feature_table: true,
            show_metadata_table: false,
            show_profile_table: false,
            show_results_table: true,
            show_community_table: false,
            show_ancom_table: false,
            show_plot_config: true,
            png_transparent: false,
            zoom: DEFAULT_ZOOM,
            zoom_fit: false,
            seed: session.seed,
            replicates: session.stats.replicates,
            pseudocount: session.stats.pseudocount,
            threads: 0,
            other_samples_color: session.other_samples_color,
            community: session.community,
            ancom: session.ancom,
            plots: PlotSettings::default(),
            // What settings read from an older store, lacking the field,
            // are taken to be.
            defaults_version: 0,
            assistant_program: String::new(),
            layout: None,
            layout_version: 0,
        }
    }
}

/// Key under which [`Saved`] is stored.
const STORAGE_KEY: &str = "stamp";

/// The features chosen by hand for one kind of analysis ("Select specific
/// features"). The choice is kept while it is switched off.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct SelectionUi {
    enabled: bool,
    /// `None` until features have been chosen: every feature is selected.
    chosen: Option<std::collections::HashSet<String>>,
}

/// The rule in the metadata table for switching samples on or off: add or
/// remove all samples whose `field` (or, with `sample`, whose name) stands
/// in `relation` to `value`, or, with `highlight`, select those samples
/// (their rows are highlighted and the plots mark them).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct MetadataFilterUi {
    add: bool,
    /// Select the samples rather than add or remove them (absent from
    /// sessions saved before there was the choice).
    #[serde(default)]
    highlight: bool,
    /// The rule is about the names of the samples, the table's first
    /// column, rather than `field` (absent from sessions saved before
    /// there was the choice).
    #[serde(default)]
    sample: bool,
    field: String,
    relation: Relation,
    value: String,
}

impl Default for MetadataFilterUi {
    fn default() -> Self {
        MetadataFilterUi {
            add: true,
            highlight: false,
            sample: false,
            field: String::new(),
            relation: Relation::Equal,
            value: String::new(),
        }
    }
}

/// One row of the table of features shown beside the plot.
#[derive(Debug, Clone, PartialEq)]
pub struct FeatureRow {
    pub feature: String,
    pub effect_size: String,
    pub p_value: String,
    pub p_value_corrected: String,
    pub note: String,
    /// Whether the feature passes the filters.
    pub active: bool,
}

impl FeatureRow {
    /// The cells of the row, in the order of the table's columns.
    fn cells(&self) -> [&str; 5] {
        [
            &self.feature,
            &self.effect_size,
            &self.p_value,
            &self.p_value_corrected,
            &self.note,
        ]
    }
}

/// The STAMP application: one analysis session and its window.
pub struct StampApp {
    pub session: Session,
    pub mode: Mode,
    plot_kinds: [PlotKind; 4],
    plot_settings: PlotSettings,
    zoom: f32,
    /// Whether the plot is shrunk to fit the plot area instead of shown at
    /// `zoom` (see [`StampApp::shown_zoom`]).
    zoom_fit: bool,
    /// Frames of the main window drawn since STAMP started, counted up to
    /// [`FOCUS_FRAME`], when the window is brought to the front if it is
    /// not.
    startup_frames: u32,
    filters: [FilterUi; 4],
    selections: [SelectionUi; 4],
    /// The "Select features" window, while it is open, and the analysis it
    /// belongs to.
    select_dialog: Option<(Mode, FeatureSelection)>,
    /// The current plot and tables, rebuilt when `view_dirty` is set.
    figure: Figure,
    /// Plots drawn recently, by a key describing everything they were drawn
    /// from, oldest first, each with the feature found most strongly
    /// correlated if it is the co-occurrence scatter plot drawn without one
    /// chosen.
    figure_cache: Vec<(String, Figure, Option<String>)>,
    /// That feature for the plot shown, which the Plot panel shows as the
    /// choice of the scatter plot's second feature.
    pair_partner: Option<String>,
    /// Number of plots drawn, as opposed to taken from the cache.
    figures_built: usize,
    /// Counts the figures shown, built or taken from the cache, so that
    /// "Fit to window" knows when the plot has been redrawn.
    figures_shown: usize,
    /// The current plot, while it is built on another thread.
    plot_job: Option<PlotJob>,
    /// How long building a plot may hold up the frame that asked for it
    /// before the plot shown before stays up while it is built: long
    /// enough for quick plots to appear at once.
    plot_wait: std::time::Duration,
    /// The plot shown before, shown (greyed out after a moment) while the
    /// current one is built.
    stale_figure: Option<Figure>,
    /// A profile being read (and converted) from files, with what is said
    /// meanwhile and when that started.
    loading: Option<Loading>,
    /// Metadata opened while a profile was still being read, for that
    /// profile once it is ready (its name and text).
    pending_metadata: Option<(String, String)>,
    table: ResultsTable,
    /// What the results table was last built from (see `refresh_view`).
    table_key: String,
    /// What the feature table's rows were last made from.
    features_key: String,
    /// How the plot shown is drawn, apart from the data (see
    /// `refresh_view`).
    figure_looks: String,
    /// Increases whenever the rows of the results table change, so that its
    /// order is worked out again only then (see `results_table_order`).
    table_version: u64,
    /// The last order of the results table, for its version and sorting.
    results_order: Cached<(u64, SortState), Vec<usize>>,
    /// The same for the feature table, which also depends on whether only
    /// active features are shown.
    feature_rows_version: u64,
    feature_order: Cached<(u64, bool, SortState, String), std::rc::Rc<Vec<usize>>>,
    /// How many features the analysis of a mode has and how many pass its
    /// filters, shown in every frame, by the results and filters they
    /// were counted for.
    feature_counts: Cached<(Mode, String), (usize, usize)>,
    /// The last highlighting choices, for the session generation, mode and
    /// level they were found for.
    highlight_cache: Cached<(u64, Mode, String), Vec<String>>,
    /// For saving the results table.
    table_context: Option<egui::Context>,
    /// Every feature of the current analysis, in alphabetical order, made
    /// the first time they are needed (the Feature table is shown) rather
    /// than whenever the results change.
    feature_rows: std::cell::OnceCell<Vec<FeatureEntry>>,
    /// Heading of the effect-size column of the feature table.
    effect_heading: &'static str,
    view_dirty: bool,
    seen_generation: u64,
    seen_community: u64,
    /// Whether the Community table is shown, and its sorting.
    show_community_table: bool,
    community_sort: SortState,
    /// Whether the ANCOM table is shown, and its sorting.
    show_ancom_table: bool,
    ancom_sort: SortState,
    /// Which parts of the window are shown (the View menu).
    show_profile_panel: bool,
    show_properties_panel: bool,
    show_feature_table: bool,
    show_only_active_features: bool,
    /// The sorting of the feature, results and metadata tables.
    feature_sort: SortState,
    table_sort: SortState,
    metadata_sort: SortState,
    show_metadata_table: bool,
    /// The Profile table: whether it is shown, what its cells hold, which
    /// samples and levels it shows, its sorting and its search box. The
    /// table itself is kept with a description of what it was made from,
    /// and made again when that changes.
    show_profile_table: bool,
    profile_table_values: CellValues,
    profile_table_only_active: bool,
    profile_table_levels: bool,
    profile_table_sort: SortState,
    profile_table_search: String,
    profile_table: Option<(u64, Result<Arc<ProfileTable>, String>)>,
    /// How far down the Profile table is scrolled: its two halves, the
    /// names and the values, are kept at the same place.
    profile_table_offset: f32,
    /// The height of the values half of the Profile table, less its
    /// sideways scroll bar, which the names half is given too so that the
    /// rows of both stay level to the end.
    profile_table_height: Option<f32>,
    /// The width of the names half of the Profile table, as drawn last;
    /// the half is kept to it, so that it does not take the scrolling of
    /// the values beside it.
    profile_table_names_width: Option<f32>,
    show_plot_config: bool,
    show_correction_info: bool,
    /// Show only the features that pass the filters in the results table.
    results_only_active: bool,
    /// The resolution being chosen for a PNG image, while that window is
    /// open.
    png_dpi: Option<f64>,
    /// Whether PNG images are saved on a transparent background.
    png_transparent: bool,
    /// The threads the analyses share their work among (Preferences >
    /// Threads); 0 for one per core.
    threads: usize,
    plot_windows: Vec<PlotWindow>,
    next_plot_window: u64,
    pending_profile: Option<PendingProfile>,
    /// The color scheme of the window, chosen in Preferences.
    color_scheme: ColorScheme,
    metadata_filter: MetadataFilterUi,
    /// The hierarchical level and the name at that level whose features are
    /// drawn in red.
    highlight_level: Option<String>,
    highlight_value: String,
    /// The samples highlighted in the plots that show samples.
    sample_highlight: SampleHighlight,
    /// Whether the Highlight controls' choices are in force (the tick
    /// box beside "Highlight:"); off, nothing is highlighted, and the
    /// choices are kept.
    highlight_enabled: bool,
    show_table: bool,
    /// Whether the frames have been laid out since STAMP started (or since
    /// remembered settings were restored).
    layout_started: bool,
    /// Whether the Metadata table comes to the front of its tabs when the
    /// frames are next laid out afresh: when STAMP starts, but not for a
    /// session, whose tabs come back as they were saved.
    metadata_to_front: bool,
    show_about: bool,
    /// STAMP's icon as drawn in the About window, made when first shown.
    about_icon: Option<egui::TextureHandle>,
    /// The analysis wizard: whether its window is open, the answers given,
    /// and what it last found out about the loaded data (with what that
    /// was found for).
    pub(crate) show_wizard: bool,
    pub wizard: crate::wizard::Wizard,
    wizard_facts: Option<(String, crate::wizard::Facts)>,
    show_preferences: bool,
    /// A message for the user, shown until dismissed.
    notice: Option<String>,
    platform: Platform,
    /// The plot item under the pointer in the last frame.
    pub hovered: Option<String>,
    /// The sample selected: clicked in the Metadata table or in a plot. Its
    /// row is highlighted in the table and the plots mark it with a red
    /// ring, until another is chosen or other data are loaded.
    shown_sample: Option<String>,
    /// Whether the Metadata table has still to scroll to that sample's row.
    scroll_to_sample: bool,
    /// The samples last selected, with Ctrl (Command on macOS) or Shift
    /// for several; they count while they hold `shown_sample`, the last
    /// clicked ([`row_selection::effective`]).
    sample_selection: Vec<String>,
    /// The sample a Shift+click in the Metadata table counts from.
    sample_anchor: Option<String>,
    /// The features last selected in the tables, as the samples are; they
    /// count while they hold the session's selected feature.
    feature_selection: Vec<String>,
    /// The feature a Shift+click in a table of features counts from.
    feature_anchor: Option<String>,
    /// Where the plot was drawn in the last frame, and the area it was
    /// centred in.
    pub plot_placement: Option<(egui::Rect, egui::Rect)>,
    /// The room for the plot in the last frame, for "Fit to window" and
    /// the zoom of "Fit": the whole plot area, scroll bars or not (the
    /// margins Fit to window leaves are wider than a scroll bar).
    plot_room: egui::Vec2,
    /// The assistant: its requests, log and (on the desktop) server.
    pub(crate) assistant: assistant::State,
    /// How things were before each change the assistant made, most recent
    /// last.
    assistant_undo: Vec<AssistantSnapshot>,
    /// How things were before the analysis wizard first changed the data
    /// it uses (profile level, samples, groups, numeric field), so that
    /// undoing the analysis it sets up undoes those choices too.
    wizard_before: Option<AssistantSnapshot>,
    /// The changes that Edit > Undo and Redo step through.
    history: History,
    /// What is typed in the search box of the Feature table.
    feature_search: String,
    /// Whether the Results table shows the columns of each sample.
    results_sample_columns: bool,
    /// Counts the profiles loaded. The tables are named with it, so that
    /// the widths of their columns start afresh with each profile rather
    /// than staying as wide as the last one needed.
    table_epoch: u64,
    /// A frame to bring to the front of its tabs when the frames are next
    /// drawn (the layout is out of reach while they are being drawn).
    front_wanted: Option<Frame>,
    /// Whether the Feature table, the Results table, the ANCOM table and
    /// the Profile table have still to scroll to the selected feature,
    /// chosen elsewhere (in another of them, the analysis wizard, the
    /// assistant).
    scroll_to_selected: std::cell::Cell<[bool; 4]>,
    /// Where the frames of the window are.
    layout: egui_tiles::Tree<Frame>,
    /// The layout is the default, not yet drawn: its left frame is then
    /// made as wide as the analysis buttons need.
    fit_layout: bool,
}

/// What the assistant's tools can change, as it was before a change, so
/// that the change can be undone.
#[derive(Clone)]
struct AssistantSnapshot {
    mode: Mode,
    plot_kinds: [PlotKind; 4],
    plot_settings: PlotSettings,
    selected_feature: Option<String>,
    filters: [FilterUi; 4],
    /// The features chosen by hand for each kind of analysis.
    selections: [SelectionUi; 4],
    analysis: AnalysisSettings,
    /// How unclassified features are treated (Profile panel).
    unclassified: stamp_core::Unclassified,
    /// The settings of ANCOM.
    ancom: crate::session::AncomSettings,
    /// The field and values of the Sample filter, if one is set.
    sample_filter: Option<(String, Vec<String>)>,
    group_colors: std::collections::HashMap<String, stamp_plot::Color>,
    group_palette: stamp_plot::axes::GroupPalette,
    group_order: Vec<String>,
    other_samples_color: stamp_plot::Color,
    switched_off: Vec<String>,
    custom_plots: Vec<std::sync::Arc<crate::plots::CustomPlot>>,
    shown_custom: usize,
    /// The metadata fields added in STAMP.
    added_fields: crate::session::AddedFields,
    /// The level and value highlighted. The features they pick out are
    /// left out of `plot_settings`, which are worked out from them.
    highlight_level: Option<String>,
    highlight_value: String,
    sample_highlight: SampleHighlight,
    highlight_enabled: bool,
}

impl AssistantSnapshot {
    /// Whether nothing that Undo steps through differs. The selected
    /// feature is put back by Undo, but selecting one is not a step.
    fn same_settings(&self, other: &AssistantSnapshot) -> bool {
        self.mode == other.mode
            && self.plot_kinds == other.plot_kinds
            && self.plot_settings == other.plot_settings
            && self.filters == other.filters
            && self.selections == other.selections
            && self.analysis == other.analysis
            && self.unclassified == other.unclassified
            && self.ancom == other.ancom
            && self.sample_filter == other.sample_filter
            && self.group_colors == other.group_colors
            && self.group_palette == other.group_palette
            && self.group_order == other.group_order
            && self.other_samples_color == other.other_samples_color
            && self.switched_off == other.switched_off
            && self.added_fields == other.added_fields
            && self.shown_custom == other.shown_custom
            && self.highlight_level == other.highlight_level
            && self.highlight_value == other.highlight_value
            && self.sample_highlight == other.sample_highlight
            && self.highlight_enabled == other.highlight_enabled
            && self.custom_plots.len() == other.custom_plots.len()
            && self
                .custom_plots
                .iter()
                .zip(&other.custom_plots)
                .all(|(a, b)| std::sync::Arc::ptr_eq(a, b))
    }

    /// Whether nothing at all that Undo puts back differs, the selected
    /// feature included (the assistant can select one).
    fn same_state(&self, other: &AssistantSnapshot) -> bool {
        self.same_settings(other) && self.selected_feature == other.selected_feature
    }
}

/// The changes to the analysis and the plot that Edit > Undo and Redo step
/// through. Changes are noticed by comparing how things are with how they
/// were when last looked at, so every control and the assistant are
/// covered without each having to say what it changed.
#[derive(Default)]
struct History {
    /// How things were before each step, most recent last.
    undo: Vec<AssistantSnapshot>,
    /// What was undone, most recent last.
    redo: Vec<AssistantSnapshot>,
    /// How things were when last looked at.
    tracked: Option<AssistantSnapshot>,
    /// Changes before this time (in seconds) belong to the step last
    /// begun: a number being typed or dragged is one step.
    merge_until: f64,
    /// The time when last looked at.
    now: f64,
}

/// The user guide, opened by Help > Documentation: published under `docs/`
/// of the repository's GitHub Pages site (see `docs/RELEASING.md`).
pub const DOCUMENTATION_URL: &str = "https://donovan-h-parks.github.io/STAMP/docs/";

/// The STAMP users' group, opened by Help > Forum.
pub const FORUM_URL: &str = "https://groups.google.com/g/stamp_help";

/// The name of the test a choice of diversity test runs for a design, as
/// the test list of the features names its tests. Paired samples are
/// compared within subjects (the paired forms, of which the two t-tests
/// share one and matched groups have one); adjusted for other fields, the
/// rank test becomes its stratified form or ordinal regression, and both
/// tests of means the linear model.
pub fn diversity_test_name(
    test: DiversityTest,
    groups: usize,
    paired: bool,
    adjusting: bool,
    stratified: bool,
) -> &'static str {
    if paired {
        test.paired_name(groups)
    } else if adjusting {
        match test {
            DiversityTest::Rank => AdjustedMethod::rank_based(stratified, groups == 2).name(),
            DiversityTest::Means | DiversityTest::Welch => AdjustedMethod::LinearModel.name(),
        }
    } else {
        test.name(groups)
    }
}

/// The diversity tests offered for a design, each under the name of the
/// test it runs; choices that run the same test are listed once.
pub fn diversity_choices(
    groups: usize,
    paired: bool,
    adjusting: bool,
    stratified: bool,
) -> Vec<(DiversityTest, String)> {
    let mut tests: Vec<(DiversityTest, String)> = Vec::new();
    for test in DiversityTest::ALL {
        let name = diversity_test_name(test, groups, paired, adjusting, stratified);
        if tests.iter().all(|(_, listed)| listed != name) {
            tests.push((test, name.to_string()));
        }
    }
    tests
}

/// What the Results and Feature tables say while the analysis runs.
pub const RUNNING_ANALYSIS: &str = "Running the analysis...";

/// What the Results table says when the analysis has results but no
/// feature passes the filters.
pub const NO_FEATURES_PASS: &str = "No features pass the filters.";

/// What the ANCOM table says when ANCOM has settled without an outcome
/// and the analysis gave no reason.
pub const ANCOM_NEEDS_RESULTS: &str = "ANCOM needs the results of the group comparison.";

/// The hover text of the diversity test of a multiple-group analysis that
/// compares two groups: the tests are then the two-group tests.
pub const TWO_GROUP_DIVERSITY_HELP: &str = "Only two groups take part, so the tests are \
    those of two groups: with two groups, ANOVA is the t-test (equal variance), Welch's ANOVA \
    is Welch's t-test, and Kruskal-Wallis is the Mann-Whitney U test.";

/// The tables of features, which go to the row of the selected feature
/// together: places in `StampApp::scroll_to_selected`.
pub const FEATURE_TABLE: usize = 0;
pub const RESULTS_TABLE: usize = 1;
pub const ANCOM_TABLE: usize = 2;
pub const PROFILE_TABLE: usize = 3;

/// The authors named in the About window.
pub const ABOUT_AUTHORS: &str = "Donovan Parks, Aaron Mussig and Pierre-Alain Chaumeil";

/// Changes less than this many seconds apart are one step of Undo.
const UNDO_MERGE_SECONDS: f64 = 0.75;

/// The settings of the analyses that the assistant can change.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct AnalysisSettings {
    profile_level: String,
    parent_level: Option<String>,
    group_field: Option<String>,
    samples: (String, String, stamp_core::stats::results::SampleAnalysis),
    groups: (
        String,
        Option<String>,
        Option<String>,
        stamp_core::stats::results::GroupAnalysis,
    ),
    multi: (
        Vec<String>,
        Option<String>,
        stamp_core::stats::results::MultiGroupAnalysis,
        PostHocTest,
        f64,
    ),
    correlation: (
        Option<String>,
        stamp_core::stats::results::CorrelationAnalysis,
    ),
    /// The fields each analysis of groups and the correlation are
    /// adjusted for.
    adjust_for: [Vec<String>; 3],
    /// The settings of the community analysis.
    community: CommunitySettings,
}

impl AnalysisSettings {
    fn of(session: &Session) -> AnalysisSettings {
        AnalysisSettings {
            profile_level: session.profile_level.clone(),
            parent_level: session.parent_level.clone(),
            group_field: session.group_field.clone(),
            samples: (
                session.samples.sample1.clone(),
                session.samples.sample2.clone(),
                session.samples.analysis,
            ),
            groups: (
                session.groups.group1.clone(),
                session.groups.group2.clone(),
                session.groups.pair_field.clone(),
                session.groups.analysis,
            ),
            multi: (
                session.multi.active_groups.clone(),
                session.multi.pair_field.clone(),
                session.multi.analysis,
                session.multi.post_hoc_test,
                session.multi.post_hoc_coverage,
            ),
            correlation: (
                session.correlation.field.clone(),
                session.correlation.analysis,
            ),
            adjust_for: [
                session.groups.adjust_for.clone(),
                session.multi.adjust_for.clone(),
                session.correlation.adjust_for.clone(),
            ],
            community: session.community,
        }
    }

    fn restore(self, session: &mut Session) {
        session.profile_level = self.profile_level;
        session.parent_level = self.parent_level;
        session.group_field = self.group_field;
        (
            session.samples.sample1,
            session.samples.sample2,
            session.samples.analysis,
        ) = self.samples;
        (
            session.groups.group1,
            session.groups.group2,
            session.groups.pair_field,
            session.groups.analysis,
        ) = self.groups;
        (
            session.multi.active_groups,
            session.multi.pair_field,
            session.multi.analysis,
            session.multi.post_hoc_test,
            session.multi.post_hoc_coverage,
        ) = self.multi;
        (session.correlation.field, session.correlation.analysis) = self.correlation;
        [
            session.groups.adjust_for,
            session.multi.adjust_for,
            session.correlation.adjust_for,
        ] = self.adjust_for;
        session.community = self.community;
    }
}

/// Whether the Highlight controls pick samples by group or by metadata,
/// in the plots that show samples.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HighlightBy {
    #[default]
    Group,
    Metadata,
}

/// The samples highlighted in the plots that show samples: those of a
/// group of the group field (all of them, or one), or those with a value
/// of a metadata field.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SampleHighlight {
    pub by: HighlightBy,
    /// The group, or the metadata field; `None` highlights nothing.
    pub key: Option<String>,
    /// The sample of the group (`None`: all of its samples), or the value
    /// of the field.
    pub value: Option<String>,
}

/// True, the default of a setting that is on unless switched off.
fn switched_on() -> bool {
    true
}

/// The state of the window kept in a session file
/// ([`crate::session_file`]), beside the data: everything needed to show
/// the window as it was.
#[derive(serde::Serialize, serde::Deserialize)]
struct SessionState {
    /// The arrangement of the window, the preferences and the settings of
    /// the plots.
    saved: Saved,
    mode: Mode,
    plot_kinds: [PlotKind; 4],
    selected_feature: Option<String>,
    filters: [FilterUi; 4],
    selections: [SelectionUi; 4],
    analysis: AnalysisSettings,
    unclassified: stamp_core::Unclassified,
    group_colors: std::collections::HashMap<String, stamp_plot::Color>,
    /// The palette of the group colors (absent from sessions saved before
    /// there was a choice).
    #[serde(default)]
    group_palette: stamp_plot::axes::GroupPalette,
    group_order: Vec<String>,
    switched_off: Vec<String>,
    sample_filter: Option<(String, Vec<String>)>,
    show_community_table: bool,
    show_ancom_table: bool,
    show_only_active_features: bool,
    results_only_active: bool,
    results_sample_columns: bool,
    feature_sort: SortState,
    table_sort: SortState,
    metadata_sort: SortState,
    community_sort: SortState,
    ancom_sort: SortState,
    feature_search: String,
    profile_table_values: CellValues,
    profile_table_only_active: bool,
    profile_table_levels: bool,
    profile_table_sort: SortState,
    profile_table_search: String,
    metadata_filter: MetadataFilterUi,
    highlight_level: Option<String>,
    highlight_value: String,
    /// The samples highlighted (absent from sessions saved before there
    /// was a choice of samples).
    #[serde(default)]
    sample_highlight: SampleHighlight,
    /// Whether highlighting is on (absent from sessions saved before it
    /// could be switched off).
    #[serde(default = "switched_on")]
    highlight_enabled: bool,
}

/// Most changes by the assistant that can be undone.
const MAX_ASSISTANT_UNDO: usize = 50;

fn mode_slot(mode: Mode) -> usize {
    Mode::ALL.iter().position(|m| *m == mode).unwrap_or(0)
}

impl StampApp {
    /// Create the application. Registers the plot font with `ctx`.
    pub fn new(ctx: &egui::Context) -> StampApp {
        figure_painter::install_plot_font(ctx);
        let color_scheme = ColorScheme::default();
        color_scheme.apply(ctx);
        StampApp {
            session: Session::default(),
            mode: Mode::TwoSamples,
            plot_kinds: [
                PlotKind::available(Mode::MultipleGroups)[0],
                PlotKind::available(Mode::TwoGroups)[0],
                PlotKind::available(Mode::TwoSamples)[0],
                PlotKind::available(Mode::Correlation)[0],
            ],
            plot_settings: PlotSettings::default(),
            zoom: DEFAULT_ZOOM,
            zoom_fit: false,
            startup_frames: 0,
            filters: starting_filters(),
            selections: Default::default(),
            select_dialog: None,
            figure: Figure::message("Load a profile to begin"),
            figure_cache: Vec::new(),
            pair_partner: None,
            figures_built: 0,
            figures_shown: 0,
            plot_job: None,
            plot_wait: PLOT_WAIT,
            stale_figure: None,
            loading: None,
            pending_metadata: None,
            table: ResultsTable::default(),
            table_key: String::new(),
            features_key: String::new(),
            figure_looks: String::new(),
            table_version: 0,
            results_order: Default::default(),
            feature_rows_version: 0,
            feature_order: Default::default(),
            feature_counts: Default::default(),
            highlight_cache: Default::default(),
            table_context: None,
            feature_rows: Default::default(),
            effect_heading: "Effect size",
            view_dirty: true,
            seen_generation: 0,
            seen_community: 0,
            show_community_table: false,
            community_sort: SortState::default(),
            show_ancom_table: false,
            ancom_sort: SortState::default(),
            show_profile_panel: true,
            show_properties_panel: true,
            show_feature_table: true,
            show_only_active_features: false,
            feature_sort: SortState::default(),
            table_sort: SortState::default(),
            metadata_sort: SortState::default(),
            show_metadata_table: false,
            show_profile_table: false,
            profile_table_values: CellValues::default(),
            profile_table_only_active: false,
            profile_table_levels: false,
            profile_table_sort: SortState::default(),
            profile_table_search: String::new(),
            profile_table_offset: 0.0,
            profile_table_height: None,
            profile_table_names_width: None,
            profile_table: None,
            show_plot_config: true,
            show_correction_info: false,
            results_only_active: false,
            png_dpi: None,
            png_transparent: false,
            threads: 0,
            plot_windows: Vec::new(),
            next_plot_window: 1,
            pending_profile: None,
            color_scheme,
            metadata_filter: MetadataFilterUi::default(),
            highlight_level: None,
            highlight_value: String::new(),
            sample_highlight: SampleHighlight::default(),
            highlight_enabled: true,
            show_table: true,
            layout_started: false,
            metadata_to_front: true,
            show_about: false,
            about_icon: None,
            show_wizard: false,
            wizard: crate::wizard::Wizard::default(),
            wizard_facts: None,
            show_preferences: false,
            notice: None,
            platform: Platform::default(),
            hovered: None,
            shown_sample: None,
            scroll_to_sample: false,
            sample_selection: Vec::new(),
            sample_anchor: None,
            feature_selection: Vec::new(),
            feature_anchor: None,
            plot_placement: None,
            plot_room: egui::Vec2::ZERO,
            assistant: assistant::State::default(),
            assistant_undo: Vec::new(),
            history: History::default(),
            feature_search: String::new(),
            results_sample_columns: false,
            table_epoch: 0,
            front_wanted: None,
            wizard_before: None,
            scroll_to_selected: std::cell::Cell::new([false; 4]),
            layout: layout::default_tree(),
            fit_layout: true,
        }
    }

    /// The plot shown for the current mode.
    pub fn plot_kind(&self) -> PlotKind {
        match self.plot_kinds[mode_slot(self.mode)] {
            // The custom plot is gone (undone): the first plot instead.
            PlotKind::Custom if self.session.custom_plot().is_none() => {
                PlotKind::available(self.mode)[0]
            }
            // Of the samples or of the groups, as its columns are chosen.
            PlotKind::Heatmap => self.plot_settings.heatmap_kind(self.mode),
            kind => kind,
        }
    }

    /// What the plot shown is called: the name of a custom plot, or the
    /// name of the kind of plot.
    pub fn plot_name(&self) -> String {
        match (self.plot_kind(), self.session.custom_plot()) {
            (PlotKind::Custom, Some(custom)) => custom.name.clone(),
            (kind, _) => kind.name().to_string(),
        }
    }

    /// Show a plot the assistant described, in place of the plot shown:
    /// added to the custom plots, or in place of the custom plot at
    /// `replace`.
    pub fn show_custom_plot(&mut self, plot: crate::plots::CustomPlot, replace: Option<usize>) {
        let plot = std::sync::Arc::new(plot);
        let plots = &mut self.session.custom_plots;
        match replace.filter(|&index| index < plots.len()) {
            Some(index) => {
                plots[index] = plot;
                self.session.shown_custom = index;
            }
            None => {
                plots.push(plot);
                self.session.shown_custom = plots.len() - 1;
            }
        }
        self.set_plot_kind(PlotKind::Custom);
    }

    /// Show the custom plot at `index`, as choosing it under "Drawn by the
    /// assistant" does.
    pub fn choose_custom_plot(&mut self, index: usize) {
        if index < self.session.custom_plots.len() {
            self.session.shown_custom = index;
            self.set_plot_kind(PlotKind::Custom);
        }
    }

    /// Open or close the analysis wizard (Assistant > Analysis wizard).
    pub fn show_wizard(&mut self, show: bool) {
        self.show_wizard = show;
        if !show {
            // Choices made in the wizard without setting up an analysis
            // are the user's own.
            self.wizard_before = None;
        }
    }

    /// Note that the analysis wizard is about to change the data an
    /// analysis uses, so that undoing what it sets up puts this back too.
    pub fn wizard_will_change(&mut self) {
        if self.wizard_before.is_none() {
            self.wizard_before = Some(self.snapshot());
        }
    }

    /// Whether the analysis wizard is open.
    pub fn wizard_shown(&self) -> bool {
        self.show_wizard
    }

    /// What the wizard knows about the loaded data, found again only when
    /// the data or the choices it depends on change.
    pub fn wizard_facts(&mut self) -> crate::wizard::Facts {
        let key = crate::wizard::Facts::key(&self.session, &self.plot_settings);
        match &self.wizard_facts {
            Some((found_for, facts)) if *found_for == key => facts.clone(),
            _ => {
                let facts = crate::wizard::Facts::of(&self.session, &self.plot_settings);
                self.wizard_facts = Some((key, facts.clone()));
                facts
            }
        }
    }

    /// The analysis whose "Adjust for" the wizard's own mirrors: that of
    /// the comparison chosen, while the design chosen is the adjusted one.
    fn wizard_adjusted_mode(&self) -> Option<Mode> {
        let adjusted = self.wizard.design == Some(crate::wizard::Design::Adjusted);
        let mode = self.wizard.comparison?.mode();
        (adjusted && mode != Mode::TwoSamples).then_some(mode)
    }

    /// Make the wizard's "Adjust for" show the fields the analysis is
    /// adjusted for in the Statistics panel. The two are one choice: the
    /// wizard opens with the fields already chosen there, and a change
    /// there while the wizard is open shows in it. Called before the
    /// wizard is drawn.
    pub fn sync_wizard_adjust_for(&mut self) {
        let Some(mode) = self.wizard_adjusted_mode() else {
            return;
        };
        let fields = self.session.adjust_for(mode).to_vec();
        if self.wizard.covariates != fields {
            self.wizard.covariates = fields;
        }
    }

    /// After "Adjust for" changed in the wizard: the analysis follows at
    /// once, so that the Statistics panel always shows the same fields. On
    /// the result page, with fields chosen, the recommendation is set up
    /// again, as *Set up this analysis* does; otherwise the fields (or
    /// none) are set in the Statistics panel as they are.
    pub fn wizard_adjust_for_changed(&mut self) {
        let Some(mode) = self.wizard_adjusted_mode() else {
            return;
        };
        let at_result = self.wizard.step() == crate::wizard::Step::Result;
        if at_result && !self.wizard.covariates.is_empty() {
            self.apply_wizard(None);
        } else {
            self.wizard_will_change();
            let fields = self.wizard.covariates.clone();
            self.session.set_adjust_for(mode, fields);
            self.view_dirty = true;
        }
    }

    /// Set up the analysis the wizard recommends: its settings in the
    /// Statistics panel, the analysis run again if they changed, and
    /// `plot` shown (the recommendation's first plot if `None`). The
    /// wizard stays open. Assistant > Undo assistant's last change puts
    /// back what was there before. Returns false if the wizard has no
    /// recommendation yet, or it is an adjusted test with no field chosen
    /// to adjust for and no unadjusted counterpart (a notice then asks for
    /// a field).
    pub fn apply_wizard(&mut self, plot: Option<PlotKind>) -> bool {
        let facts = self.wizard_facts();
        let Some(mut recommendation) = self.wizard.recommendation(&facts) else {
            return false;
        };
        // "Adjust for: None" is a choice like any other. For the community
        // tests it leaves them unadjusted. A test of the features has no
        // adjusted form without a field, so its unadjusted counterpart is
        // set up (see `Wizard::without_adjustment`), as the result page
        // says.
        if self.wizard.needs_covariates() && !recommendation.change.sets_design {
            match self.wizard.without_adjustment(&facts) {
                Some(plain) => recommendation = plain,
                None => {
                    self.show_notice(
                        "Choose a field to adjust for (Adjust for, on the wizard's result \
                         page): this test has no form without one.",
                    );
                    return false;
                }
            }
        }
        let before = self.wizard_before.take().unwrap_or_else(|| self.snapshot());
        self.push_undo(before);
        let change = &recommendation.change;
        let mode = recommendation.mode;
        let session = &mut self.session;
        if let Some(test) = change.sample_test {
            session.samples.analysis.test = test;
        }
        if let Some(test) = change.group_test {
            session.groups.analysis.test = test;
            if let Some((first, second)) = &change.two_groups {
                session.groups.group1 = first.clone();
                session.groups.group2 = Some(second.clone());
            }
            // The field that pairs the samples makes the design paired, so
            // an unpaired test leaves none.
            session.groups.pair_field = if test.is_paired() {
                change.subject_field.clone()
            } else {
                None
            };
            if let Some(transform) = change.transform {
                session.groups.analysis.transform = transform;
            }
            if let Some(fields) = &change.adjust_for {
                session.groups.adjust_for = fields.clone();
            }
        }
        if let Some((test, post_hoc)) = change.multi_test {
            session.multi.analysis.test = test;
            session.multi.post_hoc_test = post_hoc;
            session.multi.pair_field = if test.is_matched() {
                change.subject_field.clone()
            } else {
                None
            };
            if let Some(transform) = change.transform {
                session.multi.analysis.transform = transform;
            }
            if let Some(fields) = &change.adjust_for {
                session.multi.adjust_for = fields.clone();
            }
        }
        if let Some(method) = change.method {
            session.correlation.analysis.method = method;
            // A correlation that cannot be adjusted is not left with fields
            // to adjust for, which would refuse the analysis.
            if !method.can_be_adjusted() {
                session.correlation.adjust_for.clear();
            }
        }
        if let Some(test) = change.diversity_test {
            session.community.diversity_test = test;
        }
        // The design itself, for the recommendations that set no test of
        // the features (those of the community tests): pairing and the
        // fields adjusted for, which the test of the features then follows.
        if change.sets_design {
            let adjust_for = change.adjust_for.clone().unwrap_or_default();
            match mode {
                Mode::TwoGroups => {
                    if let Some((first, second)) = &change.two_groups {
                        session.groups.group1 = first.clone();
                        session.groups.group2 = Some(second.clone());
                    }
                    session.groups.pair_field = change.subject_field.clone();
                    session.groups.adjust_for = adjust_for;
                }
                Mode::MultipleGroups => {
                    session.multi.pair_field = change.subject_field.clone();
                    session.multi.adjust_for = adjust_for;
                }
                Mode::Correlation => session.correlation.adjust_for = adjust_for,
                Mode::TwoSamples => {}
            }
            session.fit_test_to_pairing(mode, true);
            session.fit_test_to_adjustment(mode);
        }
        if let Some(correction) = change.correction {
            match mode {
                Mode::TwoSamples => session.samples.analysis.correction = correction,
                Mode::TwoGroups => session.groups.analysis.correction = correction,
                Mode::MultipleGroups => session.multi.analysis.correction = correction,
                Mode::Correlation => session.correlation.analysis.correction = correction,
            }
        }
        if *change != crate::wizard::Change::default() {
            session.invalidate(mode);
        }
        self.set_mode(mode);
        let plot = plot.unwrap_or(recommendation.plots[0].0);
        self.set_plot_kind(plot);
        // What the recommended plots are described as showing.
        if change.show_pairs {
            self.plot_settings.box_plot.show_pairs = true;
        }
        match plot {
            PlotKind::Ordination => {
                self.plot_settings.ordination_method =
                    stamp_plot::community_plots::OrdinationMethod::Pcoa;
                self.plot_settings.ordination_show_tests = true;
            }
            PlotKind::CoOccurrence => {
                self.plot_settings.co_occurrence.view =
                    stamp_plot::co_occurrence_plot::View::Matrix;
            }
            _ => {}
        }
        // The wizard stays open, so that its other plots can be shown.
        true
    }

    /// Show the plot `kind`. The heatmap and the heatmap of groups are one
    /// plot whose columns are chosen ([`PlotSettings::heatmap_columns`]):
    /// asking for either chooses its columns.
    pub fn set_plot_kind(&mut self, kind: PlotKind) {
        use crate::plots::HeatmapColumns;
        let kind = match kind {
            PlotKind::GroupHeatmap => {
                self.plot_settings.heatmap_columns = HeatmapColumns::Groups;
                PlotKind::Heatmap
            }
            // The groups stay chosen for the analyses that have them.
            PlotKind::Heatmap if HeatmapColumns::has_groups(self.mode) => {
                self.plot_settings.heatmap_columns = HeatmapColumns::Samples;
                PlotKind::Heatmap
            }
            kind => kind,
        };
        self.plot_kinds[mode_slot(self.mode)] = kind;
        self.view_dirty = true;
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.view_dirty = true;
    }

    /// The Statistics panel's "Restore defaults": the settings of the
    /// analysis shown go back to those of a new session
    /// ([`Session::restore_defaults`]).
    pub fn restore_statistics_defaults(&mut self) {
        self.session.restore_defaults(self.mode);
        self.view_dirty = true;
    }

    pub fn show_results_table(&mut self, show: bool) {
        self.show_table = show;
    }

    /// Show or hide the side panels, as the View menu does: the profile and
    /// groups panel, and the Statistics panel (the analysis and filters).
    pub fn show_side_panels(&mut self, profile: bool, properties: bool) {
        self.show_profile_panel = profile;
        self.show_properties_panel = properties;
    }

    /// Show or hide the table of features beside the plot.
    pub fn show_feature_table(&mut self, show: bool) {
        self.show_feature_table = show;
    }

    /// Show or hide the metadata table along the bottom of the window.
    pub fn show_metadata_table(&mut self, show: bool) {
        self.show_metadata_table = show;
    }

    /// Show or hide the Profile table.
    pub fn show_profile_table(&mut self, show: bool) {
        self.show_profile_table = show;
    }

    /// What the cells of the Profile table show.
    pub fn set_profile_table_values(&mut self, values: CellValues) {
        self.profile_table_values = values;
    }

    /// Which columns the Profile table has: only the samples that are
    /// active, and a column for every level above the profile level. The
    /// sorting is dropped when the levels change, as the columns move.
    pub fn set_profile_table_columns(&mut self, only_active: bool, higher_levels: bool) {
        self.profile_table_only_active = only_active;
        if self.profile_table_levels != higher_levels {
            self.profile_table_levels = higher_levels;
            self.profile_table_sort = SortState::default();
        }
    }

    /// Show only the features with this text in one of their names.
    pub fn search_profile_table(&mut self, text: &str) {
        self.profile_table_search = text.to_string();
    }

    /// Sort the Profile table by a column, as clicking its heading does.
    pub fn sort_profile_table(&mut self, column: usize) {
        self.profile_table_sort.click(column);
    }

    /// The Profile table of the data loaded, at the profile level and with
    /// the parent level and treatment of unclassified features of the
    /// analyses; `None` without a profile. It is made again only when
    /// something it depends on has changed.
    pub fn profile_table(&mut self) -> Option<Result<Arc<ProfileTable>, String>> {
        use std::hash::{Hash, Hasher};
        let tree = self.session.tree.clone()?;
        let samples: Vec<&str> = match &self.session.metadata {
            Some(metadata) if self.profile_table_only_active => {
                let active = metadata.active_samples();
                tree.sample_names()
                    .iter()
                    .map(String::as_str)
                    .filter(|sample| active.contains(sample))
                    .collect()
            }
            _ => tree.sample_names().iter().map(String::as_str).collect(),
        };
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (Arc::as_ptr(&tree) as usize).hash(&mut hasher);
        samples.hash(&mut hasher);
        self.session.profile_level.hash(&mut hasher);
        self.session.parent_level.hash(&mut hasher);
        (self.session.unclassified as u8).hash(&mut hasher);
        self.profile_table_values.hash(&mut hasher);
        let made_from = hasher.finish();
        if !matches!(&self.profile_table, Some((key, _)) if *key == made_from) {
            let table = ProfileTable::build(
                &tree,
                &samples,
                self.session.parent_level.as_deref(),
                &self.session.profile_level,
                self.session.unclassified,
                self.profile_table_values,
            )
            .map(Arc::new);
            self.profile_table = Some((made_from, table));
        }
        self.profile_table.as_ref().map(|(_, table)| table.clone())
    }

    /// The rows of the Profile table in the order shown: searched and
    /// sorted.
    pub fn profile_table_order(&mut self) -> Vec<usize> {
        match self.profile_table() {
            Some(Ok(table)) => table.order(
                self.profile_table_sort.sorted_by(),
                self.profile_table_levels,
                &self.profile_table_search,
            ),
            _ => Vec::new(),
        }
    }

    /// Show the Plot panel (the settings of the plot shown) in front of
    /// the tabs it shares its place with (as View > Plot does), or hide it.
    pub fn show_plot_config(&mut self, show: bool) {
        self.show_plot_config = show;
        if show {
            layout::bring_to_front(&mut self.layout, Frame::ConfigurePlot);
        }
    }

    /// Number of plots drawn so far, not counting those reused unchanged.
    pub fn figures_built(&self) -> usize {
        self.figures_built
    }

    /// Number of slow parts of plots (ordination layouts, distances, ANCOM)
    /// computed so far, not counting those reused when only the look of the
    /// plot changed.
    pub fn ordinations_computed(&self) -> usize {
        self.session.ordinations.computed()
    }

    /// While the slow part of the current plot is computed: what it is
    /// doing, and the fraction done (`None` when that cannot be told).
    pub fn plot_progress(&self) -> Option<(String, Option<f32>)> {
        let progress = self.plot_job.as_ref()?.job.progress();
        let (_, total) = progress.counts();
        Some((progress.stage(), (total > 0).then(|| progress.fraction())))
    }

    /// True while a profile is read, or an analysis or the slow part of
    /// the plot is computed.
    pub fn is_busy(&self) -> bool {
        self.session.is_running(self.mode)
            || self.session.community_progress(self.mode).is_some()
            || self.session.ancom_progress(self.mode).is_some()
            || self.plot_job.is_some()
            || self.loading.is_some()
    }

    /// What is said while a profile is read from files.
    pub fn loading(&self) -> Option<&str> {
        self.loading.as_ref().map(|loading| loading.label.as_str())
    }

    /// Stop reading a profile, as the Cancel button beside its progress
    /// does: the profile loaded before stays.
    pub fn cancel_loading(&mut self) {
        self.loading = None;
        self.pending_metadata = None;
    }

    /// Read (and convert) files that make a profile without asking
    /// anything, in a job: large ones take a while. Files that first need
    /// choices (BIOM, mothur, or an unrecognised format) are opened at once.
    fn start_loading(&mut self, files: Vec<OpenedFile>) {
        use stamp_core::import::biom;
        let needs_choices = matches!(files.as_slice(), [file]
            if (biom::looks_like_biom(&file.bytes)
                    && !stamp_core::import::sandpiper::looks_like_sandpiper(&file.bytes))
                || file.is_mothur_taxonomy()
                || !file_format_known(file));
        if files.is_empty() || needs_choices {
            self.open_profile_files(files);
            return;
        }
        self.pending_profile = None;
        // Metadata opened for a profile still being read is not for this one.
        self.pending_metadata = None;
        let label = match files.as_slice() {
            [file] => format!("Reading {}", file.name),
            _ => format!("Reading {} files", files.len()),
        };
        self.loading = Some(Loading::start(label, move || {
            let (name, spf, hint) = profile_text(&files).ok_or("no profile")??;
            match stamp_core::ProfileTree::read(&spf) {
                Ok(tree) => Ok((name, tree)),
                Err(error) => {
                    let mut notice = Some(format!("Could not load {name}:\n{error}"));
                    add_hint(&mut notice, hint);
                    Err(notice.unwrap_or_default())
                }
            }
        }));
    }

    /// Use the profile once read.
    fn poll_loading(&mut self, ctx: &egui::Context) {
        let Some(loading) = &mut self.loading else {
            return;
        };
        match loading.job.poll() {
            Err(true) => {
                if loading.started.is_none() {
                    loading.started = Some(ctx.input(|i| i.time));
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            outcome => {
                let note = self.loading.take().and_then(|loading| loading.note);
                let metadata = self.pending_metadata.take();
                match outcome {
                    Ok(Ok((name, tree))) => {
                        self.notice = None;
                        self.use_profile(&name, Ok(tree));
                        if let Some(note) = note {
                            self.notice = Some(match self.notice.take() {
                                Some(notice) => format!("{notice}\n{note}"),
                                None => note,
                            });
                        }
                        if let Some((name, text)) = metadata {
                            self.load_metadata(&name, &text);
                        }
                    }
                    Ok(Err(notice)) => self.notice = Some(notice),
                    _ => {
                        self.notice = Some("Reading the profile stopped unexpectedly.".to_string())
                    }
                }
                ctx.request_repaint();
            }
        }
    }

    /// Stop computing the current plot, as its Cancel button does.
    pub fn cancel_plot(&mut self) {
        if let Some(running) = self.plot_job.take() {
            // What it was computing is not computed again until asked.
            self.session.ordinations.cancel(running.job.progress());
            self.figure = Figure::message(PLOT_CANCELLED);
            self.stale_figure = None;
        }
    }

    /// Compute a cancelled plot after all, as its Compute button does.
    pub fn compute_plot(&mut self) {
        self.session.ordinations.forget_cancelled();
        self.view_dirty = true;
    }

    /// Open or close the Preferences window, as Settings > Preferences does.
    pub fn show_preferences(&mut self, show: bool) {
        self.show_preferences = show;
    }

    /// Whether the Preferences window is open.
    pub fn preferences_shown(&self) -> bool {
        self.show_preferences
    }

    /// Limit the current analysis to features chosen by hand, as "Select
    /// specific features" does; `None` returns to every feature.
    pub fn set_selected_features(&mut self, features: Option<&[&str]>) {
        let selection = &mut self.selections[mode_slot(self.mode)];
        selection.enabled = features.is_some();
        selection.chosen = features.map(|names| names.iter().map(|n| n.to_string()).collect());
        self.apply_filters();
    }

    /// Open the "Select features" window for the current analysis.
    pub fn open_select_features(&mut self) {
        let chosen = self.selections[mode_slot(self.mode)].chosen.as_ref();
        if let Some(profile) = self.current_profile() {
            self.select_dialog = Some((self.mode, FeatureSelection::new(profile, chosen)));
        }
    }

    /// Open the files chosen with File > Load profile file: one profile in
    /// any format that is read, or several profiles written by one
    /// profiler, which are combined.
    pub fn open_profile_files(&mut self, mut files: Vec<OpenedFile>) {
        if files.len() == 1 {
            let file = files.pop().expect("one file");
            self.open_profile_file(file);
            return;
        }
        if files.is_empty() {
            return;
        }
        self.pending_profile = None;
        match profile_text(&files) {
            Some(Ok((name, spf, hint))) => {
                self.notice = None;
                self.load_profile(&name, &spf);
                add_hint(&mut self.notice, hint);
            }
            Some(Err(notice)) => self.notice = Some(notice),
            None => {}
        }
    }

    /// Load the profiles of a directory chosen with File > Load profile
    /// directory, in a job, as one profile. A directory holding profiles of
    /// several kinds first asks which kind to load. The files that are not
    /// loaded are named in a notice once it has loaded.
    pub fn open_profile_directory(&mut self, directory: ProfileDirectory) {
        use stamp_core::import::profiler::DETECTION_BYTES;
        self.pending_profile = None;
        self.pending_metadata = None;
        let mut counts = std::collections::BTreeMap::new();
        for file in &directory.files {
            let start = &file.bytes[..file.bytes.len().min(DETECTION_BYTES)];
            if let Some(format) = ProfilerFormat::detect(&String::from_utf8_lossy(start)) {
                *counts.entry(format).or_insert(0) += 1;
            }
        }
        let formats: Vec<(ProfilerFormat, usize)> = counts.into_iter().collect();
        if formats.len() > 1 {
            // The kind with the most files is offered first.
            let chosen = formats
                .iter()
                .max_by_key(|(format, n)| (*n, std::cmp::Reverse(*format)))
                .map(|(format, _)| *format)
                .expect("several formats");
            self.pending_profile = Some(PendingProfile::Directory {
                directory,
                formats,
                chosen,
            });
            return;
        }
        self.load_profile_directory(directory, None);
    }

    /// Load the profiles of a directory, of the kind `only` if it is given,
    /// in a job.
    fn load_profile_directory(
        &mut self,
        directory: ProfileDirectory,
        only: Option<ProfilerFormat>,
    ) {
        use stamp_core::import::profiler::{self, DETECTION_BYTES};
        use stamp_core::import::NamedText;
        let ProfileDirectory {
            name,
            mut files,
            mut skipped,
        } = directory;
        // Files of other kinds than the one chosen are skipped and named.
        if let Some(format) = only {
            files.retain(|file| {
                let start = &file.bytes[..file.bytes.len().min(DETECTION_BYTES)];
                let keep = ProfilerFormat::detect(&String::from_utf8_lossy(start)) == Some(format);
                if !keep {
                    skipped.push(file.name.clone());
                }
                keep
            });
            skipped.sort();
        }
        let label = format!("Reading {} files from {name}", files.len());
        let note = skipped_note(&skipped, only);
        let mut loading = Loading::start(label, move || {
            let texts: Vec<String> = files.iter().map(OpenedFile::text).collect();
            let named: Vec<NamedText<'_>> = files
                .iter()
                .zip(&texts)
                .map(|(file, text)| NamedText {
                    name: &file.name,
                    text,
                })
                .collect();
            let profile = profiler::directory_to_spf(&name, &named, only)
                .map_err(|error| format!("Could not load {name}:\n{error}"))?;
            let title = format!(
                "{name} ({} {} profiles)",
                profile.used,
                profile.format.name()
            );
            stamp_core::ProfileTree::read(&profile.spf)
                .map(|tree| (title, tree))
                .map_err(|error| format!("Could not load {name}:\n{error}"))
        });
        loading.note = note;
        self.loading = Some(loading);
    }

    /// Open a profile in any of the formats that are read: a STAMP profile,
    /// Open a profile in any of the formats that are read: a STAMP profile,
    /// a profiler's output (SingleM, mOTUs, MetaPhlAn, Kraken, HUMAnN, ...) is
    /// loaded at once;
    /// a BIOM table (JSON or HDF5) or a mothur taxonomy file first asks for
    /// what it needs; a file whose format cannot be determined asks the user
    /// what format it is.
    pub fn open_profile_file(&mut self, file: OpenedFile) {
        use stamp_core::import::biom;
        self.pending_profile = None;
        // Metadata waiting for another profile is not for this one.
        self.pending_metadata = None;
        if let Some(converted) = profile_text(std::slice::from_ref(&file)) {
            match converted {
                Ok((name, spf, hint)) => {
                    self.notice = None;
                    self.load_profile(&name, &spf);
                    add_hint(&mut self.notice, hint);
                }
                Err(notice) => self.notice = Some(notice),
            }
        } else if biom::looks_like_biom(&file.bytes) {
            self.open_biom_file(file);
        } else if file.is_mothur_taxonomy() {
            self.pending_profile = Some(PendingProfile::Mothur {
                taxonomy: file,
                groups: None,
                names: None,
            });
        } else {
            self.pending_profile = Some(PendingProfile::UnknownFormat {
                file,
                chosen: ManualFormat::StampProfile,
            });
        }
    }

    fn open_biom_file(&mut self, file: OpenedFile) {
        use stamp_core::import::biom;
        match biom::metadata_fields(&file.bytes) {
            // Without metadata there is nothing to choose.
            Ok(fields) if fields.is_empty() => {
                self.pending_profile = Some(PendingProfile::Biom {
                    file,
                    fields,
                    chosen: None,
                });
                self.accept_pending_profile();
            }
            Ok(fields) => {
                // The fields the usual pipelines write are offered first.
                let chosen = biom::COMMON_METADATA_FIELDS
                    .iter()
                    .map(|(field, _)| field.to_string())
                    .find(|field| fields.contains(field));
                self.pending_profile = Some(PendingProfile::Biom {
                    file,
                    fields,
                    chosen,
                });
            }
            Err(error) => {
                self.notice = Some(format!("Could not load {}:\n{error}", file.name));
            }
        }
    }

    /// The kind of profile waiting for a choice before it can be loaded:
    /// `"BIOM"`, `"mothur"`, `"directory"` or `"format"`.
    pub fn pending_profile(&self) -> Option<&'static str> {
        match self.pending_profile {
            Some(PendingProfile::Biom { .. }) => Some("BIOM"),
            Some(PendingProfile::Mothur { .. }) => Some("mothur"),
            Some(PendingProfile::Directory { .. }) => Some("directory"),
            Some(PendingProfile::UnknownFormat { .. }) => Some("format"),
            None => None,
        }
    }

    /// Choose the format of a file whose format could not be detected
    /// automatically.
    pub fn choose_manual_format(&mut self, format: ManualFormat) {
        if let Some(PendingProfile::UnknownFormat { chosen, .. }) = &mut self.pending_profile {
            *chosen = format;
        }
    }

    /// Choose the observation metadata that gives a BIOM table's hierarchy;
    /// `None` uses the observation ids alone.
    pub fn choose_biom_field(&mut self, field: Option<&str>) {
        if let Some(PendingProfile::Biom { chosen, .. }) = &mut self.pending_profile {
            *chosen = field.map(str::to_string);
        }
    }

    /// Choose the kind of profile to load from a directory that holds
    /// several kinds.
    pub fn choose_directory_format(&mut self, format: ProfilerFormat) {
        if let Some(PendingProfile::Directory { chosen, .. }) = &mut self.pending_profile {
            *chosen = format;
        }
    }

    /// Make a STAMP profile from the file being opened, with the choices
    /// made so far, and load it.
    pub fn accept_pending_profile(&mut self) {
        use stamp_core::import::{biom, mothur};
        let (name, converted) = match self.pending_profile.take() {
            Some(PendingProfile::Directory {
                directory, chosen, ..
            }) => {
                self.load_profile_directory(directory, Some(chosen));
                return;
            }
            Some(PendingProfile::UnknownFormat { file, chosen }) => match chosen {
                ManualFormat::StampProfile => {
                    let spf = file.text();
                    (file.name, Ok(spf))
                }
                ManualFormat::Biom => {
                    self.open_biom_file(file);
                    return;
                }
                ManualFormat::Mothur => {
                    self.pending_profile = Some(PendingProfile::Mothur {
                        taxonomy: file,
                        groups: None,
                        names: None,
                    });
                    return;
                }
                ManualFormat::Profiler(format) => {
                    let text = file.text();
                    let named = [stamp_core::import::NamedText {
                        name: &file.name,
                        text: &text,
                    }];
                    let spf = format.to_spf(&named);
                    (file.name, spf)
                }
            },
            Some(PendingProfile::Biom { file, chosen, .. }) => {
                let spf = biom::to_spf(&file.bytes, chosen.as_deref());
                (file.name, spf)
            }
            Some(PendingProfile::Mothur {
                taxonomy,
                groups: Some(groups),
                names,
            }) => {
                let names = names.map(|file| file.text());
                let spf = mothur::to_spf(&taxonomy.text(), &groups.text(), names.as_deref());
                (taxonomy.name, spf)
            }
            // A groups file is required.
            other => {
                self.pending_profile = other;
                return;
            }
        };
        // Metadata named on the command line with this profile waits for
        // it, and is not for any other.
        let metadata = self.pending_metadata.take();
        let epoch = self.table_epoch;
        match converted {
            Ok(spf) => self.load_profile(&name, &spf),
            Err(error) => self.notice = Some(format!("Could not load {name}:\n{error}")),
        }
        if let Some((name, text)) = metadata.filter(|_| self.table_epoch != epoch) {
            self.load_metadata(&name, &text);
        }
    }

    /// Give the mothur taxonomy file being opened its groups file and,
    /// optionally, its names file, as the buttons of its dialog do.
    pub fn choose_mothur_files(&mut self, groups: OpenedFile, names: Option<OpenedFile>) {
        if let Some(PendingProfile::Mothur {
            groups: chosen_groups,
            names: chosen_names,
            ..
        }) = &mut self.pending_profile
        {
            *chosen_groups = Some(groups);
            *chosen_names = names;
        }
    }

    /// Stop opening a file that waits for choices (BIOM, mothur), as its
    /// dialog's Cancel button does.
    pub fn cancel_pending_profile(&mut self) {
        self.pending_profile = None;
        self.pending_metadata = None;
    }

    /// Open the files named on the command line: a profile, opened as
    /// File > Load profile opens it (its format detected, the same
    /// choices asked for and the same errors), then its metadata. The
    /// metadata waits for a profile that needs choices first, and is left
    /// alone when the profile could not be loaded, whose error is then the
    /// one shown.
    pub fn open_files_at_start(&mut self, profile: OpenedFile, metadata: Option<OpenedFile>) {
        let epoch = self.table_epoch;
        self.open_profile_file(profile);
        let Some(metadata) = metadata else {
            return;
        };
        let text = metadata.text();
        if self.pending_profile.is_some() {
            self.pending_metadata = Some((metadata.name, text));
        } else if self.table_epoch != epoch || self.loading.is_some() {
            self.load_metadata(&metadata.name, &text);
        }
    }

    /// What would be remembered for the next run.
    pub fn saved(&self) -> Saved {
        Saved {
            dark_mode: self.color_scheme.is_dark(),
            color_scheme: Some(self.color_scheme),
            scheme_version: SCHEME_VERSION,
            zoom_version: ZOOM_VERSION,
            show_profile_panel: self.show_profile_panel,
            show_properties_panel: self.show_properties_panel,
            show_feature_table: self.show_feature_table,
            show_metadata_table: self.show_metadata_table,
            show_profile_table: self.show_profile_table,
            show_results_table: self.show_table,
            show_community_table: self.show_community_table,
            show_ancom_table: self.show_ancom_table,
            show_plot_config: self.show_plot_config,
            png_transparent: self.png_transparent,
            zoom: self.zoom,
            zoom_fit: self.zoom_fit,
            seed: self.session.seed,
            replicates: self.session.stats.replicates,
            pseudocount: self.session.stats.pseudocount,
            threads: self.threads,
            other_samples_color: self.session.other_samples_color,
            community: self.session.community,
            ancom: self.session.ancom,
            plots: self.plot_settings.clone(),
            defaults_version: DEFAULTS_VERSION,
            assistant_program: self.assistant_program().to_string(),
            layout: Some(self.layout.clone()),
            layout_version: layout::LAYOUT_VERSION,
        }
    }

    /// The name of the assistant program last opened (Claude Code if none
    /// has been).
    pub fn assistant_program(&self) -> &'static str {
        self.assistant.agent.name()
    }

    /// Say which field pairs the samples of the groups of `mode` (`None`:
    /// they are not paired), as "Samples paired by" in the Design section
    /// does.
    pub fn set_pair_field(&mut self, mode: Mode, field: Option<&str>) {
        self.session.set_pair_field(mode, field.map(str::to_string));
        self.apply_filters();
    }

    /// The color scheme of the window.
    pub fn color_scheme(&self) -> ColorScheme {
        self.color_scheme
    }

    /// Show the window in `scheme`, as Preferences > Color scheme does.
    pub fn set_color_scheme(&mut self, ctx: &egui::Context, scheme: ColorScheme) {
        self.color_scheme = scheme;
        scheme.apply(ctx);
    }

    /// Return to what was remembered from an earlier run.
    pub fn restore(&mut self, ctx: &egui::Context, saved: Saved) {
        let scheme = saved.color_scheme.unwrap_or(if saved.dark_mode {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        });
        self.set_color_scheme(ctx, scheme);
        self.show_profile_panel = saved.show_profile_panel;
        self.show_properties_panel = saved.show_properties_panel;
        self.show_feature_table = saved.show_feature_table;
        self.show_metadata_table = saved.show_metadata_table;
        self.show_profile_table = saved.show_profile_table;
        self.show_table = saved.show_results_table;
        self.show_community_table = saved.show_community_table;
        self.show_ancom_table = saved.show_ancom_table;
        self.show_plot_config = saved.show_plot_config;
        self.png_transparent = saved.png_transparent;
        self.set_zoom(saved.zoom);
        self.zoom_fit = saved.zoom_fit;
        self.session.seed = saved.seed;
        self.session.stats.replicates = saved.replicates.clamp(10, 1_000_000);
        self.session.stats.pseudocount = stamp_core::stats::clamp_pseudocount(saved.pseudocount);
        self.set_threads(saved.threads);
        self.session.other_samples_color = saved.other_samples_color;
        self.session.community = CommunitySettings {
            permutations: saved
                .community
                .permutations
                .clamp(*PERMUTATIONS.start(), *PERMUTATIONS.end()),
            ..saved.community
        };
        self.session.ancom = crate::session::AncomSettings {
            alpha: saved.ancom.alpha.clamp(0.0001, 0.5),
            min_prevalence: if saved.ancom.min_prevalence.is_finite() {
                saved.ancom.min_prevalence.clamp(0.0, 100.0)
            } else {
                crate::session::AncomSettings::default().min_prevalence
            },
            ..saved.ancom
        };
        self.plot_settings = saved.plots.with_finite_limits();
        if let Some(agent) = assistant::launch::Agent::ALL
            .into_iter()
            .find(|agent| agent.name() == saved.assistant_program)
        {
            self.assistant.agent = agent;
        }
        // A layout from another version of STAMP, or missing a frame, is
        // replaced by the default.
        match saved.layout.filter(|tree| {
            saved.layout_version == layout::LAYOUT_VERSION && layout::is_complete(tree)
        }) {
            Some(tree) => {
                self.layout = tree;
                self.fit_layout = false;
            }
            None => self.reset_layout(),
        }
        self.layout_started = false;
        self.session.invalidate_all();
        self.view_dirty = true;
    }

    /// Restore what the last run stored, if anything.
    pub fn restore_from(&mut self, ctx: &egui::Context, storage: Option<&dyn eframe::Storage>) {
        if let Some(saved) = storage.and_then(|s| eframe::get_value::<Saved>(s, STORAGE_KEY)) {
            self.restore(ctx, saved.up_to_date());
        }
    }

    /// Send a copy of the current plot to a window of its own.
    pub fn send_plot_to_window(&mut self) {
        if self.session.tree.is_none() {
            return;
        }
        let id = self.next_plot_window;
        self.next_plot_window += 1;
        self.plot_windows.push(PlotWindow {
            id,
            title: format!("{} ({id})", self.plot_name()),
            figure: self.figure.clone(),
            file_stem: self.plot_file_stem(),
            position: None,
            png_dpi: None,
            title_bar_themed: false,
        });
    }

    /// Open the user guide in the system's web browser, as Help >
    /// Documentation does.
    pub fn open_documentation(&self, ctx: &egui::Context) {
        ctx.open_url(egui::OpenUrl::new_tab(DOCUMENTATION_URL));
    }

    /// Open the users' group in the system's web browser, as Help > Forum
    /// does.
    pub fn open_forum(&self, ctx: &egui::Context) {
        ctx.open_url(egui::OpenUrl::new_tab(FORUM_URL));
    }

    /// The session as the bytes of a STAMP session file: the profile, the
    /// metadata and the state of the window.
    pub fn session_bytes(&self) -> Result<Vec<u8>, String> {
        let tree = self
            .session
            .tree
            .as_ref()
            .ok_or("Load a profile before saving a session.")?;
        let metadata = self
            .session
            .metadata
            .as_ref()
            .map(|m| (self.session.metadata_name.as_str(), m));
        let state = SessionState {
            saved: self.saved(),
            mode: self.mode,
            plot_kinds: self.plot_kinds,
            selected_feature: self.session.selected_feature.clone(),
            filters: self.filters.clone(),
            selections: self.selections.clone(),
            analysis: AnalysisSettings::of(&self.session),
            unclassified: self.session.unclassified,
            group_colors: self.session.chosen_group_colors(),
            group_palette: self.session.underlying_group_palette(),
            group_order: self.session.chosen_group_order(),
            switched_off: self.session.switched_off_samples(),
            sample_filter: self.session.sample_filter(),
            show_community_table: self.show_community_table,
            show_ancom_table: self.show_ancom_table,
            show_only_active_features: self.show_only_active_features,
            results_only_active: self.results_only_active,
            results_sample_columns: self.results_sample_columns,
            feature_sort: self.feature_sort,
            table_sort: self.table_sort,
            metadata_sort: self.metadata_sort,
            community_sort: self.community_sort,
            ancom_sort: self.ancom_sort,
            feature_search: self.feature_search.clone(),
            profile_table_values: self.profile_table_values,
            profile_table_only_active: self.profile_table_only_active,
            profile_table_levels: self.profile_table_levels,
            profile_table_sort: self.profile_table_sort,
            profile_table_search: self.profile_table_search.clone(),
            metadata_filter: self.metadata_filter.clone(),
            highlight_level: self.highlight_level.clone(),
            highlight_value: self.highlight_value.clone(),
            sample_highlight: self.sample_highlight.clone(),
            highlight_enabled: self.highlight_enabled,
        };
        let file = crate::session_file::SessionFile::new(
            (self.session.profile_name.as_str(), tree),
            metadata,
            state,
        );
        crate::session_file::encode(&file)
    }

    /// The name a session file is given to begin with: that of the profile,
    /// with the extension of a session.
    pub fn session_file_name(&self) -> String {
        let name = self.session.profile_name.as_str();
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        let stem = if stem.is_empty() { "session" } else { stem };
        format!("{stem}.{}", crate::session_file::EXTENSION)
    }

    /// Save the session through the save dialog, as File > Save session
    /// does.
    pub fn save_session(&mut self, ctx: &egui::Context) {
        match self.session_bytes() {
            Ok(bytes) => self.platform.request(
                Request::Save {
                    name: self.session_file_name(),
                    bytes,
                },
                ctx,
            ),
            Err(message) => self.notice = Some(message),
        }
    }

    /// Open a session file that has been chosen, or say why it cannot be.
    pub fn open_session_file(&mut self, ctx: &egui::Context, file: &OpenedFile) {
        if let Err(message) = self.load_session(ctx, &file.bytes) {
            self.notice = Some(format!("Could not load {}:\n{message}", file.name));
        }
    }

    /// Replace what is loaded by the session in `bytes` (a STAMP session
    /// file): its data, then the analysis, the plot and the window as they
    /// were when it was saved. Nothing changes if the file cannot be read.
    pub fn load_session(&mut self, ctx: &egui::Context, bytes: &[u8]) -> Result<(), String> {
        let file: crate::session_file::SessionFile<SessionState> =
            crate::session_file::decode(bytes)?;
        let tree = stamp_core::ProfileTree::read(&file.profile)
            .map_err(|e| format!("The profile of the session could not be read: {e}"))?;
        if let Some(text) = &file.metadata {
            // Checked before anything is replaced.
            stamp_core::Metadata::read(text, &tree)
                .map_err(|e| format!("The metadata of the session could not be read: {e}"))?;
        }
        self.loading = None;
        self.pending_metadata = None;
        self.use_profile(&file.profile_name, Ok(tree));
        if let Some(text) = &file.metadata {
            self.use_metadata(&file.metadata_name, text)?;
        }
        // What the metadata file had to say was said when it was loaded.
        self.notice = None;
        // A session is not a new data file: the panels stay as they are.
        self.front_wanted = None;

        let state = file.state;
        self.restore(ctx, state.saved);
        self.metadata_to_front = false;
        self.restore_snapshot(AssistantSnapshot {
            mode: state.mode,
            plot_kinds: state.plot_kinds,
            plot_settings: self.plot_settings.clone(),
            selected_feature: state.selected_feature,
            filters: state.filters,
            selections: state.selections,
            analysis: state.analysis,
            unclassified: state.unclassified,
            ancom: self.session.ancom,
            sample_filter: state.sample_filter,
            group_colors: state.group_colors,
            group_palette: state.group_palette,
            group_order: state.group_order,
            other_samples_color: self.session.other_samples_color,
            switched_off: state.switched_off,
            custom_plots: Vec::new(),
            shown_custom: 0,
            // Fields added before the session was saved are in its
            // metadata, like any other.
            added_fields: Default::default(),
            highlight_level: state.highlight_level,
            highlight_value: state.highlight_value,
            sample_highlight: state.sample_highlight,
            highlight_enabled: state.highlight_enabled,
        });
        self.show_community_table = state.show_community_table;
        self.show_ancom_table = state.show_ancom_table;
        self.show_only_active_features = state.show_only_active_features;
        self.results_only_active = state.results_only_active;
        self.results_sample_columns = state.results_sample_columns;
        self.feature_sort = state.feature_sort;
        self.table_sort = state.table_sort;
        self.metadata_sort = state.metadata_sort;
        self.community_sort = state.community_sort;
        self.ancom_sort = state.ancom_sort;
        self.feature_search = state.feature_search;
        self.profile_table_values = state.profile_table_values;
        self.profile_table_only_active = state.profile_table_only_active;
        self.profile_table_levels = state.profile_table_levels;
        self.profile_table_sort = state.profile_table_sort;
        self.profile_table_search = state.profile_table_search;
        self.metadata_filter = state.metadata_filter;
        // A session starts with nothing to undo.
        self.assistant_undo.clear();
        self.history = History::default();
        self.session.invalidate_all();
        self.apply_filters();
        self.view_dirty = true;
        Ok(())
    }

    /// Show the About window, as Help > About STAMP does.
    pub fn show_about_window(&mut self) {
        self.show_about = true;
    }

    /// The number of plots open in windows of their own.
    pub fn plot_window_count(&self) -> usize {
        self.plot_windows.len()
    }

    /// Act on the keyboard shortcuts pressed this frame.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // Keys typed into Claude Code are Claude Code's.
        if self.assistant_terminal_has_focus() {
            return;
        }
        let pressed =
            |shortcut: &egui::KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(shortcut));
        let loaded = self.session.tree.is_some();
        // The shortcuts with Shift first: one without it is also taken as
        // pressed while Shift is held.
        for (shortcut, frame) in [
            (&shortcut::GROUPS, Frame::Profile),
            (&shortcut::STATISTICS, Frame::Statistics),
            (&shortcut::CONFIGURE_PLOT, Frame::ConfigurePlot),
            (&shortcut::FEATURES, Frame::Features),
            (&shortcut::METADATA, Frame::Metadata),
            (&shortcut::PROFILE_TABLE, Frame::ProfileTable),
            (&shortcut::RESULTS, Frame::Results),
            (&shortcut::COMMUNITY, Frame::Community),
            (&shortcut::ANCOM, Frame::Ancom),
        ] {
            if pressed(shortcut) {
                self.toggle_frame(frame);
            }
        }
        if pressed(&shortcut::PLOT_WINDOW) {
            self.send_plot_to_window();
        }
        if pressed(&shortcut::LOAD_PROFILE) {
            self.platform.request(Request::OpenProfile, ctx);
        }
        if pressed(&shortcut::LOAD_METADATA) && loaded {
            self.platform.request(Request::OpenMetadata, ctx);
        }
        if pressed(&shortcut::LOAD_SESSION) {
            self.platform.request(Request::OpenSession, ctx);
        }
        if pressed(&shortcut::SAVE_SESSION) && loaded {
            self.save_session(ctx);
        }
        if pressed(&shortcut::PREFERENCES) {
            self.show_preferences = true;
        }
        if pressed(&shortcut::WIZARD) {
            self.show_wizard(true);
        }
        if pressed(&shortcut::DOCUMENTATION) {
            self.open_documentation(ctx);
        }
        if pressed(&shortcut::FORUM) {
            self.open_forum(ctx);
        }
        if pressed(&shortcut::EXIT) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // A text field that is being typed in has an undo of its own.
        if !ctx.egui_wants_keyboard_input() {
            // Redo first: its keys include those of Undo.
            if pressed(&shortcut::REDO) || pressed(&shortcut::REDO_Y) {
                self.redo();
            } else if pressed(&shortcut::UNDO) {
                self.undo();
            }
        }
    }

    /// Switch the p-value filter of every analysis on, at a level, or off.
    pub fn set_p_value_filter(&mut self, level: Option<f64>) {
        for filter in &mut self.filters {
            filter.p_enabled = level.is_some();
            if let Some(level) = level {
                filter.p_value = level;
            }
        }
        self.apply_filters();
    }

    /// Show every feature in the results table, or only those that pass the
    /// filters.
    pub fn set_results_only_active(&mut self, only_active: bool) {
        self.results_only_active = only_active;
        self.view_dirty = true;
    }

    /// Open or close the window of information on the multiple test
    /// correction.
    pub fn show_correction_info(&mut self, show: bool) {
        self.show_correction_info = show;
    }

    /// The lines of the correction information window: the method, its
    /// summary values and any caution.
    pub fn correction_info(&self) -> Vec<String> {
        let s = &self.session;
        let summary = match self.mode {
            Mode::TwoSamples => s.samples.output.as_ref().map(|(_, r)| &r.correction),
            Mode::TwoGroups => s.groups.output.as_ref().map(|(_, r)| &r.correction),
            Mode::MultipleGroups => s.multi.output.as_ref().map(|(_, r)| &r.correction),
            Mode::Correlation => s.correlation.output.as_ref().map(|(_, r)| &r.correction),
        };
        let Some(summary) = summary else {
            return vec!["Run a hypothesis test first.".to_string()];
        };
        let mut lines = vec![format!("Method: {}", summary.method.name())];
        for (label, value) in &summary.info {
            let value = if value.fract() == 0.0 {
                format!("{value:.0}")
            } else {
                format!("{value:.6}")
            };
            lines.push(format!("{label}: {value}"));
        }
        if let Some(warning) = summary.warning {
            lines.push(warning.to_string());
        }
        lines
    }

    /// The caution about the multiple test correction of the current
    /// results, if there is one (Storey's estimate of pi_0 too uncertain to
    /// use, for example). It is shown under the correction, not only in the
    /// correction information window.
    pub fn correction_warning(&self) -> Option<&'static str> {
        let s = &self.session;
        match self.mode {
            Mode::TwoSamples => s.samples.output.as_ref()?.1.correction.warning,
            Mode::TwoGroups => s.groups.output.as_ref()?.1.correction.warning,
            Mode::MultipleGroups => s.multi.output.as_ref()?.1.correction.warning,
            Mode::Correlation => s.correlation.output.as_ref()?.1.correction.warning,
        }
    }

    /// The Brown-Forsythe summary of the multiple-group results, shown under
    /// the statistics as a check of equal spread, with a caution when the
    /// spread differs clearly and ANOVA was used. `None` outside the
    /// multiple-group analysis, before results, and for tests to which the
    /// spread does not matter (presence, matched groups).
    pub fn spread_note(&self) -> Option<(String, Option<&'static str>)> {
        if self.mode != Mode::MultipleGroups {
            return None;
        }
        let (_, results) = self.session.multi.output.as_ref()?;
        let test = results.analysis.test;
        if test.is_presence() || test.is_matched() {
            return None;
        }
        let spread = results.spread();
        let caution = (spread.is_unequal() && test == MultiGroupTest::Anova).then_some(
            "ANOVA assumes the groups are equally spread out: consider Welch's ANOVA with the \
             Games-Howell post-hoc test.",
        );
        Some((spread.describe(), caution))
    }

    /// The summary of the profile shown in the status bar, as in STAMP v2:
    /// parent categories, features and the sequences being compared.
    pub fn status_summary(&self) -> String {
        let Some(tree) = &self.session.tree else {
            return "No profile loaded".to_string();
        };
        // Profiles of proportions have fractional totals; whole numbers read
        // better here.
        let total = |samples: &[String]| -> String {
            let sum: f64 = samples.iter().filter_map(|s| tree.sample_total(s)).sum();
            format!("{sum:.0}")
        };
        let s = &self.session;
        let (profile, sequences) = match self.mode {
            Mode::TwoSamples => (
                s.samples.output.as_ref().map(|(p, _)| &p.profile),
                s.samples.output.as_ref().map(|(p, _)| {
                    let names = &p.profile.sample_names;
                    format!(
                        ", Sequences in sample 1: {}, Sequences in sample 2: {}",
                        total(&names[..1]),
                        total(&names[1..2])
                    )
                }),
            ),
            Mode::TwoGroups => (
                s.groups.output.as_ref().map(|(p, _)| &p.profile),
                s.groups.output.as_ref().map(|(p, _)| {
                    format!(
                        ", Sequences in group 1: {}, Sequences in group 2: {}",
                        total(p.samples_in_group1()),
                        total(p.samples_in_group2())
                    )
                }),
            ),
            Mode::MultipleGroups => (s.multi.output.as_ref().map(|(p, _)| &p.profile), None),
            Mode::Correlation => (
                s.correlation.output.as_ref().map(|(p, _)| &p.profile),
                s.correlation.output.as_ref().map(|(p, _)| {
                    let left_out = match p.without_value {
                        0 => String::new(),
                        n => format!(" ({n} without a number left out)"),
                    };
                    format!(", Samples: {}{left_out}", p.values.len())
                }),
            ),
        };
        let Some(profile) = profile else {
            return String::new();
        };
        let (_, active) = self.feature_counts(self.mode);
        format!(
            "Parent categories: {}, Features: {}{}, Active features: {active}",
            profile.num_parent_categories(),
            profile.num_features(),
            sequences.unwrap_or_default()
        )
    }

    /// The settings of every plot.
    pub fn plot_settings(&self) -> &PlotSettings {
        &self.plot_settings
    }

    /// Replace the settings of the plots, as the Plot panel
    /// does.
    pub fn set_plot_settings(&mut self, settings: PlotSettings) {
        self.plot_settings = settings;
        self.view_dirty = true;
    }

    /// Draw the plot again, after a change to something it is drawn from.
    pub fn redraw_plot(&mut self) {
        self.view_dirty = true;
    }

    /// Choose the metadata fields the analysis in `mode` is adjusted for,
    /// as the "Adjust for" control does, and run it again.
    pub fn set_adjust_for(&mut self, mode: Mode, fields: &[&str]) {
        self.session
            .set_adjust_for(mode, fields.iter().map(|f| f.to_string()).collect());
        self.view_dirty = true;
    }

    /// The names the test list of `mode` offers, in order: while the
    /// analysis is adjusted for other fields, the adjusted methods that
    /// would run (such as "Ordinal regression").
    pub fn test_choices(&self, mode: Mode) -> Vec<String> {
        let session = &self.session;
        let adjusting = !session.adjust_for(mode).is_empty();
        let stratified = session.stratifies(mode);
        fn names<T>(options: Vec<(T, String)>) -> Vec<String> {
            options.into_iter().map(|(_, name)| name).collect()
        }
        match mode {
            Mode::TwoSamples => SampleTest::ALL
                .iter()
                .map(|t| t.label().to_string())
                .collect(),
            Mode::TwoGroups => names(test_options(
                &GroupTest::ALL,
                session.groups.analysis.test,
                adjusting,
                GroupTest::name,
                |t| t.adjusted_method_for(stratified).map(AdjustedMethod::name),
            )),
            Mode::MultipleGroups => names(test_options(
                &MultiGroupTest::ALL,
                session.multi.analysis.test,
                adjusting,
                MultiGroupTest::name,
                |t| t.adjusted_method_for(stratified).map(AdjustedMethod::name),
            )),
            Mode::Correlation => names(test_options(
                &CorrelationMethod::ALL,
                session.correlation.analysis.method,
                adjusting,
                CorrelationMethod::name,
                CorrelationMethod::adjusted_name,
            )),
        }
    }

    /// The metadata fields "Adjust for" offers in `mode`: every field but
    /// the one the samples are grouped (or correlated) by.
    fn covariate_fields(&self, mode: Mode) -> Vec<String> {
        let Some(metadata) = &self.session.metadata else {
            return Vec::new();
        };
        let own = match mode {
            Mode::Correlation => self.session.correlation.field.as_ref(),
            _ => self.session.group_field.as_ref(),
        };
        alphabetical(
            metadata
                .fields()
                .iter()
                .filter(|f| Some(*f) != own)
                .cloned(),
        )
    }

    /// Change the profile level and the parent level (`None` for the
    /// entire sample), as the Profile panel does.
    pub fn set_profile_level(&mut self, level: &str, parent: Option<&str>) {
        self.session.profile_level = level.to_string();
        self.session.parent_level = parent.map(str::to_string);
        // Features chosen by hand belong to one profile level.
        self.selections = Default::default();
        self.select_dialog = None;
        self.apply_filters();
        self.session.invalidate_all();
        self.view_dirty = true;
    }

    /// True when nothing is being computed and the plot and tables are up
    /// to date: what the assistant waits for before answering.
    pub fn is_settled(&self) -> bool {
        !self.is_busy() && !self.view_dirty
    }

    /// Add a metadata field to the session (see
    /// [`crate::session::Session::add_metadata_field`]).
    pub fn add_metadata_field(
        &mut self,
        name: &str,
        values: &std::collections::HashMap<String, String>,
        default: &str,
    ) -> Result<(), String> {
        self.session.add_metadata_field(name, values, default)?;
        self.apply_filters();
        self.view_dirty = true;
        Ok(())
    }

    /// Remember how things are, so that the change about to be made by
    /// the assistant, or set up by the analysis wizard, can be undone.
    pub fn remember_for_undo(&mut self, _what: &str) {
        let snapshot = self.snapshot();
        self.push_undo(snapshot);
    }

    fn push_undo(&mut self, snapshot: AssistantSnapshot) {
        self.assistant_undo.push(snapshot);
        if self.assistant_undo.len() > MAX_ASSISTANT_UNDO {
            self.assistant_undo.remove(0);
        }
    }

    /// How the analysis and plots are now.
    fn snapshot(&self) -> AssistantSnapshot {
        // The features highlighted follow from the level and value, and
        // are worked out again when the view is refreshed.
        let plot_settings = PlotSettings {
            highlighted: Vec::new(),
            highlighted_samples: Vec::new(),
            ..self.plot_settings.clone()
        };
        AssistantSnapshot {
            mode: self.mode,
            plot_kinds: self.plot_kinds,
            plot_settings,
            selected_feature: self.session.selected_feature.clone(),
            filters: self.filters.clone(),
            selections: self.selections.clone(),
            analysis: AnalysisSettings::of(&self.session),
            unclassified: self.session.unclassified,
            ancom: self.session.ancom,
            sample_filter: self.session.sample_filter(),
            group_colors: self.session.chosen_group_colors(),
            group_palette: self.session.underlying_group_palette(),
            group_order: self.session.chosen_group_order(),
            other_samples_color: self.session.other_samples_color,
            switched_off: self.session.switched_off_samples(),
            custom_plots: self.session.custom_plots.clone(),
            shown_custom: self.session.shown_custom,
            added_fields: self.session.added_fields.clone(),
            highlight_level: self.highlight_level.clone(),
            highlight_value: self.highlight_value.clone(),
            sample_highlight: self.sample_highlight.clone(),
            highlight_enabled: self.highlight_enabled,
        }
    }

    /// Whether there is a change by the assistant (or the analysis wizard)
    /// to undo.
    pub fn can_undo_assistant_change(&self) -> bool {
        if self.assistant_undo.is_empty() {
            return false;
        }
        let current = self.snapshot();
        self.assistant_undo.iter().any(|s| !s.same_state(&current))
    }

    /// Undo the last change the assistant made, or the last analysis the
    /// wizard set up. False if there was none. A request that changed
    /// nothing is passed over, so that Undo always changes something.
    pub fn undo_assistant_change(&mut self) -> bool {
        let current = self.snapshot();
        while let Some(snapshot) = self.assistant_undo.pop() {
            if !snapshot.same_state(&current) {
                self.restore_snapshot(snapshot);
                return true;
            }
        }
        false
    }

    /// Look for a change since the last frame, for Edit > Undo.
    fn track_changes(&mut self, ctx: &egui::Context) {
        if self.session.tree.is_none() {
            return;
        }
        self.history.now = ctx.input(|i| i.time);
        // A slider being dragged is one change, seen when it is let go.
        if !ctx.input(|i| i.pointer.any_down()) {
            self.note_change();
        }
    }

    /// Begin a step of Undo if the analysis or the plot is not as it was
    /// when last looked at.
    fn note_change(&mut self) {
        let current = self.snapshot();
        let changed = self
            .history
            .tracked
            .as_ref()
            .is_some_and(|tracked| !tracked.same_settings(&current));
        let before = self.history.tracked.replace(current);
        if !changed {
            return;
        }
        if self.history.now > self.history.merge_until {
            self.history.undo.extend(before);
            if self.history.undo.len() > MAX_ASSISTANT_UNDO {
                self.history.undo.remove(0);
            }
        }
        self.history.redo.clear();
        self.history.merge_until = self.history.now + UNDO_MERGE_SECONDS;
    }

    /// Whether there is a change to the analysis or the plot to undo.
    pub fn can_undo(&self) -> bool {
        let tracked = self.history.tracked.as_ref();
        self.history
            .undo
            .iter()
            .any(|s| tracked.is_none_or(|t| !s.same_settings(t)))
    }

    /// Whether a change has been undone and can be made again.
    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }

    /// Edit > Undo: put the analysis and the plot back as they were before
    /// the last change to them. False if there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        self.note_change();
        let current = self.snapshot();
        // A step whose changes were all taken back (a box ticked and
        // unticked at once) leaves nothing to undo.
        while let Some(before) = self.history.undo.pop() {
            if !before.same_settings(&current) {
                self.history.redo.push(current);
                self.step_to(before);
                return true;
            }
        }
        false
    }

    /// Edit > Redo: make the change last undone again. False if there is
    /// none.
    pub fn redo(&mut self) -> bool {
        self.note_change();
        let Some(after) = self.history.redo.pop() else {
            return false;
        };
        self.history.undo.push(self.snapshot());
        self.step_to(after);
        true
    }

    /// Go to a step of the history, without that counting as a change.
    fn step_to(&mut self, snapshot: AssistantSnapshot) {
        self.restore_snapshot(snapshot);
        self.history.tracked = Some(self.snapshot());
        self.history.merge_until = f64::NEG_INFINITY;
    }

    /// Put the analysis and the plots back as a snapshot has them.
    fn restore_snapshot(&mut self, snapshot: AssistantSnapshot) {
        self.mode = snapshot.mode;
        self.plot_kinds = snapshot.plot_kinds;
        self.plot_settings = snapshot.plot_settings;
        // Sessions saved before the heatmaps were one plot can name the
        // heatmap of groups.
        for kind in &mut self.plot_kinds {
            if *kind == PlotKind::GroupHeatmap {
                *kind = PlotKind::Heatmap;
                self.plot_settings.heatmap_columns = crate::plots::HeatmapColumns::Groups;
            }
        }
        self.session.selected_feature = snapshot.selected_feature;
        // The metadata fields first, since the settings below may name them.
        self.session.restore_added_fields(&snapshot.added_fields);
        // The samples first: keeping or switching off samples settles the
        // groups compared afresh, which the analysis settings then put
        // back as they were.
        if snapshot.sample_filter != self.session.sample_filter() {
            let filter = snapshot.sample_filter.as_ref();
            self.set_sample_filter(filter.map(|(f, v)| (f.as_str(), v.as_slice())));
        }
        self.session
            .set_switched_off_samples(&snapshot.switched_off);
        let unclassified_changed = snapshot.unclassified != self.session.unclassified;
        if unclassified_changed || snapshot.analysis != AnalysisSettings::of(&self.session) {
            self.session.unclassified = snapshot.unclassified;
            snapshot.analysis.restore(&mut self.session);
            self.session.invalidate_all();
        }
        self.session.ancom = snapshot.ancom;
        if snapshot.selections != self.selections {
            self.selections = snapshot.selections;
            self.select_dialog = None;
        }
        self.filters = snapshot.filters;
        self.session.restore_group_palette(snapshot.group_palette);
        self.session.set_chosen_group_colors(snapshot.group_colors);
        self.session.set_group_order(snapshot.group_order);
        self.session.other_samples_color = snapshot.other_samples_color;
        self.session.custom_plots = snapshot.custom_plots;
        self.session.shown_custom = snapshot.shown_custom;
        self.highlight_level = snapshot.highlight_level;
        self.highlight_value = snapshot.highlight_value;
        self.sample_highlight = snapshot.sample_highlight;
        self.highlight_enabled = snapshot.highlight_enabled;
        self.apply_filters();
        self.view_dirty = true;
    }

    /// Hand the window a request from the assistant, as the server does.
    pub fn assistant_request(&mut self, request: assistant::Request) {
        self.assistant.queue.push_back((request, None));
    }

    /// Whether the terminal of an assistant's panel has the keyboard.
    pub fn assistant_terminal_has_focus(&self) -> bool {
        self.assistant.panels.iter().any(|panel| {
            panel.shown
                && panel
                    .terminal
                    .as_ref()
                    .is_some_and(|terminal| terminal.has_focus())
        })
    }

    /// The text on the screen of the panel of the assistant last opened,
    /// if something runs (or ended) in it.
    pub fn assistant_terminal_text(&self) -> Option<String> {
        self.assistant
            .panel(self.assistant.agent)
            .terminal
            .as_ref()
            .map(|terminal| terminal.screen_text())
    }

    /// The assistant programs with something in their panels, in the
    /// order of the Assistant menu, each with what runs there (the
    /// program's name, or that it is being installed).
    pub fn assistant_panels(&self) -> Vec<(assistant::launch::Agent, String)> {
        assistant::launch::Agent::ALL
            .into_iter()
            .filter_map(|agent| {
                let terminal = self.assistant.panel(agent).terminal.as_ref()?;
                Some((agent, terminal.label.clone()))
            })
            .collect()
    }

    /// How many times a program has connected to the session being shared
    /// (zero when it is not shared).
    pub fn assistant_connections(&self) -> usize {
        self.assistant.server.as_ref().map_or(0, |s| s.clients())
    }

    /// Stop sharing the session, as Assistant > Stop sharing does.
    pub fn assistant_stop_sharing(&mut self) {
        self.assistant.server = None;
        // Requests already received are not carried out after all; those
        // still waiting for an answer are told so.
        for (request, _) in self.assistant.queue.drain(..) {
            let _ = request.reply.send(assistant::tools::Outcome::error(
                "STAMP stopped sharing the session; the request was not carried out.",
            ));
        }
    }

    /// The assistant's tool calls so far, oldest first.
    pub fn assistant_log(&self) -> &[assistant::LogEntry] {
        &self.assistant.log
    }

    /// Answer the assistant's requests that can be answered now. Called
    /// each frame, and while the window is hidden.
    pub fn serve_assistant(&mut self, ctx: &egui::Context) {
        assistant::serve(self, ctx);
    }

    /// The profile of the analysis being shown.
    fn current_profile(&self) -> Option<&stamp_core::profile::Profile> {
        let s = &self.session;
        match self.mode {
            Mode::TwoSamples => s.samples.output.as_ref().map(|(p, _)| &p.profile),
            Mode::TwoGroups => s.groups.output.as_ref().map(|(p, _)| &p.profile),
            Mode::MultipleGroups => s.multi.output.as_ref().map(|(p, _)| &p.profile),
            Mode::Correlation => s.correlation.output.as_ref().map(|(p, _)| &p.profile),
        }
    }

    /// The names found at a hierarchical level of the current profile, in
    /// alphabetical order: the choices for highlighting.
    pub fn highlight_choices(&self, level: &str) -> Vec<String> {
        // Asked for every frame while a level is chosen.
        let key = (self.session.generation, self.mode, level.to_string());
        if let Some((cached, choices)) = self.highlight_cache.borrow().as_ref() {
            if *cached == key {
                return choices.clone();
            }
        }
        let choices = self.find_highlight_choices(level);
        *self.highlight_cache.borrow_mut() = Some((key, choices.clone()));
        choices
    }

    fn find_highlight_choices(&self, level: &str) -> Vec<String> {
        let Some(profile) = self.current_profile() else {
            return Vec::new();
        };
        let Some(index) = profile.hierarchy_headings.iter().position(|h| h == level) else {
            return Vec::new();
        };
        let mut names: Vec<String> = profile
            .features()
            .iter()
            .filter_map(|f| f.hierarchy.get(index).cloned())
            .collect();
        names.sort_by(|a, b| name_order(a, b));
        names.dedup();
        names
    }

    /// Draw in red the features that fall under `value` at a hierarchical
    /// level, in the plots that support it. `None` highlights nothing.
    pub fn set_highlight(&mut self, level: Option<&str>, value: &str) {
        self.highlight_level = level.map(str::to_string);
        self.highlight_value = value.to_string();
        self.view_dirty = true;
    }

    /// The features currently highlighted.
    pub fn highlighted_features(&self) -> Vec<String> {
        if !self.highlight_enabled {
            return Vec::new();
        }
        let (Some(level), Some(profile)) = (&self.highlight_level, self.current_profile()) else {
            return Vec::new();
        };
        let Some(index) = profile.hierarchy_headings.iter().position(|h| h == level) else {
            return Vec::new();
        };
        profile
            .features()
            .iter()
            .filter(|f| f.hierarchy.get(index) == Some(&self.highlight_value))
            .map(|f| f.name.clone())
            .collect()
    }

    /// Whether the choices of the Highlight controls are in force (the tick
    /// box beside "Highlight:").
    pub fn highlight_enabled(&self) -> bool {
        self.highlight_enabled
    }

    /// Switch the highlighting of the Highlight controls on or off; the
    /// choices are kept.
    pub fn set_highlight_enabled(&mut self, enabled: bool) {
        if enabled != self.highlight_enabled {
            self.highlight_enabled = enabled;
            self.view_dirty = true;
        }
    }

    /// What is highlighted in the plots that show samples.
    pub fn sample_highlight(&self) -> &SampleHighlight {
        &self.sample_highlight
    }

    /// Highlight samples in the plots that show them: the samples of a
    /// group, one of them, or those with a value of a metadata field.
    pub fn set_sample_highlight(&mut self, highlight: SampleHighlight) {
        if highlight != self.sample_highlight {
            self.sample_highlight = highlight;
            self.view_dirty = true;
        }
    }

    /// The choices for the second Highlight box of a plot that shows
    /// samples: the groups of the group field, or the categorical metadata
    /// fields (those not of numbers), in alphabetical order.
    pub fn sample_highlight_keys(&self, by: HighlightBy) -> Vec<String> {
        match by {
            HighlightBy::Group => alphabetical(self.session.group_order()),
            HighlightBy::Metadata => self
                .session
                .metadata
                .as_ref()
                .map(|m| alphabetical(m.fields().iter().filter(|f| !m.is_numeric(f)).cloned()))
                .unwrap_or_default(),
        }
    }

    /// The choices for the third Highlight box: the samples of a group, or
    /// the values of a metadata field, in alphabetical order.
    pub fn sample_highlight_values(&self, by: HighlightBy, key: &str) -> Vec<String> {
        match by {
            HighlightBy::Group => alphabetical(self.session.group_members(key)),
            HighlightBy::Metadata => {
                let Some(metadata) = &self.session.metadata else {
                    return Vec::new();
                };
                let mut values: Vec<String> = metadata
                    .samples()
                    .iter()
                    .filter_map(|s| metadata.value(s, key))
                    .filter(|v| !v.trim().is_empty())
                    .map(str::to_string)
                    .collect();
                values.sort_by(|a, b| name_order(a, b));
                values.dedup();
                values
            }
        }
    }

    /// The samples highlighted in the plots that show samples.
    pub fn highlighted_samples(&self) -> Vec<String> {
        if !self.highlight_enabled {
            return Vec::new();
        }
        let highlight = &self.sample_highlight;
        let (Some(metadata), Some(key)) = (&self.session.metadata, &highlight.key) else {
            return Vec::new();
        };
        match highlight.by {
            HighlightBy::Group => {
                let members = self.session.group_members(key);
                match &highlight.value {
                    None => members,
                    Some(sample) => members.into_iter().filter(|s| s == sample).collect(),
                }
            }
            HighlightBy::Metadata => {
                let Some(value) = &highlight.value else {
                    return Vec::new();
                };
                metadata
                    .samples()
                    .iter()
                    .filter(|s| metadata.value(s, key) == Some(value.as_str()))
                    .cloned()
                    .collect()
            }
        }
    }

    /// The figure currently shown.
    pub fn figure(&self) -> &Figure {
        &self.figure
    }

    /// Show the columns of each sample in the Results table, as ticking
    /// "Show sample specific results" does, or hide them.
    pub fn set_results_sample_columns(&mut self, shown: bool) {
        self.results_sample_columns = shown;
    }

    /// The headings of the columns the Results table shows: without those
    /// of each sample unless they were asked for.
    pub fn results_table_headings(&mut self) -> Vec<String> {
        let columns = self.results_columns();
        self.table.headings[..columns].to_vec()
    }

    /// How many columns of the results table are of the features (up to
    /// the note); those after them are of each sample.
    fn feature_columns(&self) -> usize {
        let headings = &self.table.headings;
        headings
            .iter()
            .position(|heading| heading == "Note")
            .map_or(headings.len(), |note| note + 1)
    }

    /// How many columns of the results table are shown.
    fn results_columns(&self) -> usize {
        if self.results_sample_columns {
            self.table.headings.len()
        } else {
            self.feature_columns()
        }
    }

    /// The results table: the rows that pass the filters, with every
    /// column (the Results table hides those of each sample unless asked).
    /// Built whole only when asked for: the Results table formats the
    /// cells of the rows it draws (see [`ResultsTable`]).
    pub fn results_table(&mut self) -> &Table {
        if self.table.whole.is_none() {
            let whole = self.results_table_part(self.table_rows());
            self.table.whole = Some(whole);
        }
        self.table.whole.as_ref().expect("just built")
    }

    /// The cells of the row at `position` in the results table, formatted
    /// the first time the row is drawn.
    fn results_row_cells(&self, position: usize) -> std::rc::Rc<Vec<String>> {
        if let Some(cells) = self.table.cells.borrow().get(&position) {
            return cells.clone();
        }
        let Some(&index) = self.table_rows().get(position) else {
            return Default::default();
        };
        let cells = std::rc::Rc::new(
            self.results_table_part(&[index])
                .rows
                .pop()
                .unwrap_or_default(),
        );
        let mut cache = self.table.cells.borrow_mut();
        if cache.len() >= RESULTS_ROWS_KEPT {
            cache.clear();
        }
        cache.insert(position, cells.clone());
        cells
    }

    /// The cells in one column of the results table, for sorting by it,
    /// without formatting the other columns.
    fn results_table_column(&self, column: usize) -> Vec<String> {
        let s = &self.session;
        let shown = self.table_rows();
        macro_rules! column {
            ($output:expr, $column:path) => {
                match &$output {
                    Some((profile, results)) => $column(
                        profile,
                        shown.iter().filter_map(|&i| results.rows.get(i)),
                        column,
                    ),
                    None => Vec::new(),
                }
            };
        }
        match self.mode {
            // Two samples make a small table.
            Mode::TwoSamples => self
                .results_table_part(shown)
                .rows
                .into_iter()
                .map(|mut row| {
                    if column < row.len() {
                        row.swap_remove(column)
                    } else {
                        String::new()
                    }
                })
                .collect(),
            Mode::TwoGroups => column!(s.groups.output, group_table_column),
            Mode::MultipleGroups => column!(s.multi.output, multi_group_table_column),
            Mode::Correlation => column!(s.correlation.output, correlation_table_column),
        }
    }

    /// The results table as tab-separated text, written row by row rather
    /// than built whole first.
    fn results_tsv(&self) -> Vec<u8> {
        use stamp_core::stats::table::{
            write_correlation_table, write_group_table, write_multi_group_table,
        };
        let s = &self.session;
        let shown = self.table_rows();
        let mut out = Vec::new();
        macro_rules! write {
            ($output:expr, $write:path) => {
                if let Some((profile, results)) = &$output {
                    let rows: Vec<_> = shown.iter().filter_map(|&i| results.rows.get(i)).collect();
                    // Written to memory, which cannot fail.
                    let _ = $write(&mut out, profile, results, &rows, &mut |_, _| {});
                }
            };
        }
        match self.mode {
            Mode::TwoSamples => return self.results_table_part(shown).to_tsv().into_bytes(),
            Mode::TwoGroups => write!(s.groups.output, write_group_table),
            Mode::MultipleGroups => write!(s.multi.output, write_multi_group_table),
            Mode::Correlation => write!(s.correlation.output, write_correlation_table),
        }
        out
    }

    /// Every feature of the current analysis, as the Feature table shows
    /// them: in alphabetical order, as in STAMP v2, with those that pass
    /// the filters marked active.
    fn feature_rows(&self) -> &[FeatureEntry] {
        self.feature_rows.get_or_init(|| self.build_feature_rows())
    }

    fn build_feature_rows(&self) -> Vec<FeatureEntry> {
        let s = &self.session;
        macro_rules! rows {
            ($output:expr, $active:expr) => {
                match &$output {
                    Some((_, results)) => {
                        let active: std::collections::HashSet<&str> =
                            $active.iter().map(|r| r.feature.as_str()).collect();
                        let mut rows: Vec<FeatureEntry> = results
                            .rows
                            .iter()
                            .enumerate()
                            .map(|(row, r)| FeatureEntry {
                                row,
                                active: active.contains(r.feature.as_str()),
                            })
                            .collect();
                        rows.sort_by(|a, b| {
                            results.rows[a.row]
                                .feature
                                .cmp(&results.rows[b.row].feature)
                        });
                        rows
                    }
                    None => Vec::new(),
                }
            };
        }
        match self.mode {
            Mode::TwoSamples => rows!(s.samples.output, s.sample_rows()),
            Mode::TwoGroups => rows!(s.groups.output, s.group_rows()),
            Mode::MultipleGroups => rows!(s.multi.output, s.multi_rows()),
            Mode::Correlation => rows!(s.correlation.output, s.correlation_rows()),
        }
    }

    /// The feature, effect size, p-value, corrected p-value and note of row
    /// `index` of the results of the current analysis.
    fn feature_values(&self, index: usize) -> Option<(&str, f64, f64, f64, &str)> {
        let s = &self.session;
        macro_rules! values {
            ($output:expr, $effect:ident) => {
                $output.as_ref().and_then(|(_, results)| {
                    let r = results.rows.get(index)?;
                    Some((
                        r.feature.as_str(),
                        r.$effect,
                        r.p_value,
                        r.p_value_corrected,
                        r.note.as_str(),
                    ))
                })
            };
        }
        match self.mode {
            Mode::TwoSamples => values!(s.samples.output, effect_size),
            Mode::TwoGroups => values!(s.groups.output, effect_size),
            Mode::MultipleGroups => values!(s.multi.output, effect_size),
            Mode::Correlation => values!(s.correlation.output, coefficient),
        }
    }

    /// The feature of row `index` of the results of the current analysis.
    fn feature_name(&self, index: usize) -> &str {
        self.feature_values(index).map_or("", |values| values.0)
    }

    /// One cell of a row of the Feature table, as written there.
    fn feature_cell(&self, entry: &FeatureEntry, column: usize) -> std::borrow::Cow<'_, str> {
        let Some((feature, effect, p, corrected, note)) = self.feature_values(entry.row) else {
            return "".into();
        };
        let min_exponent = self.plot_settings.min_p_exponent;
        match column {
            0 => feature.into(),
            1 => format_fixed(effect, 3).into(),
            2 => format_p_value(p, min_exponent).into(),
            3 => format_p_value(corrected, min_exponent).into(),
            _ => note.into(),
        }
    }

    /// A row of the Feature table, written out.
    fn feature_row(&self, entry: &FeatureEntry) -> FeatureRow {
        let cell = |column| self.feature_cell(entry, column).into_owned();
        FeatureRow {
            feature: cell(0),
            effect_size: cell(1),
            p_value: cell(2),
            p_value_corrected: cell(3),
            note: cell(4),
            active: entry.active,
        }
    }

    /// The rows of the results table: indices into the rows of the
    /// results.
    fn table_rows(&self) -> &[usize] {
        &self.table_shown().0
    }

    /// The feature of each row of the results table.
    fn table_features(&self) -> &[String] {
        &self.table_shown().1
    }

    fn table_shown(&self) -> &(Vec<usize>, Vec<String>) {
        self.table.shown.get_or_init(|| {
            let rows = self.shown_rows();
            let s = &self.session;
            macro_rules! features {
                ($output:expr) => {
                    match &$output {
                        Some((_, results)) => rows
                            .iter()
                            .filter_map(|&i| results.rows.get(i))
                            .map(|row| row.feature.clone())
                            .collect(),
                        None => Vec::new(),
                    }
                };
            }
            let features = match self.mode {
                Mode::TwoSamples => features!(s.samples.output),
                Mode::TwoGroups => features!(s.groups.output),
                Mode::MultipleGroups => features!(s.multi.output),
                Mode::Correlation => features!(s.correlation.output),
            };
            (rows, features)
        })
    }

    /// The rows of the results table of the current analysis, as
    /// `refresh_view` chooses them: indices into the rows of its results.
    fn shown_rows(&self) -> Vec<usize> {
        let s = &self.session;
        macro_rules! shown {
            ($output:expr, $active:expr) => {
                match &$output {
                    Some((_, results)) if self.results_only_active => {
                        let index: std::collections::HashMap<&str, usize> = results
                            .rows
                            .iter()
                            .enumerate()
                            .map(|(i, r)| (r.feature.as_str(), i))
                            .collect();
                        $active
                            .iter()
                            .filter_map(|r| index.get(r.feature.as_str()).copied())
                            .collect()
                    }
                    Some((_, results)) => (0..results.rows.len()).collect(),
                    None => Vec::new(),
                }
            };
        }
        match self.mode {
            Mode::TwoSamples => shown!(s.samples.output, s.sample_rows()),
            Mode::TwoGroups => shown!(s.groups.output, s.group_rows()),
            Mode::MultipleGroups => shown!(s.multi.output, s.multi_rows()),
            Mode::Correlation => shown!(s.correlation.output, s.correlation_rows()),
        }
    }

    /// Some rows of the results table of the current analysis, given as
    /// indices into the rows of its results.
    fn results_table_part(&self, shown: &[usize]) -> Table {
        let s = &self.session;
        macro_rules! part {
            ($output:expr, $table:path) => {
                match &$output {
                    Some((profile, results)) => $table(
                        profile,
                        results,
                        shown.iter().filter_map(|&i| results.rows.get(i)),
                    ),
                    None => Table {
                        headings: Vec::new(),
                        rows: Vec::new(),
                    },
                }
            };
        }
        match self.mode {
            Mode::TwoSamples => part!(s.samples.output, sample_table),
            Mode::TwoGroups => part!(s.groups.output, group_table),
            Mode::MultipleGroups => part!(s.multi.output, multi_group_table),
            Mode::Correlation => part!(s.correlation.output, correlation_table),
        }
    }

    /// True if the current analysis has a feature of this name, whether or
    /// not the Feature table shows it (its search box and "only active
    /// features" hide some).
    pub fn has_feature(&self, name: &str) -> bool {
        let s = &self.session;
        match self.mode {
            Mode::TwoSamples => s
                .samples
                .output
                .as_ref()
                .is_some_and(|(_, r)| r.rows.iter().any(|row| row.feature == name)),
            Mode::TwoGroups => s
                .groups
                .output
                .as_ref()
                .is_some_and(|(_, r)| r.rows.iter().any(|row| row.feature == name)),
            Mode::MultipleGroups => s
                .multi
                .output
                .as_ref()
                .is_some_and(|(_, r)| r.rows.iter().any(|row| row.feature == name)),
            Mode::Correlation => s
                .correlation
                .output
                .as_ref()
                .is_some_and(|(_, r)| r.rows.iter().any(|row| row.feature == name)),
        }
    }

    /// Whether the rows of the results table and of the Feature table have
    /// been made since the results last changed: they are made only once
    /// shown (or asked for), as for large profiles that takes a while.
    pub fn tables_made(&self) -> (bool, bool) {
        (
            self.table.shown.get().is_some(),
            self.feature_rows.get().is_some(),
        )
    }

    /// How many features the analysis of `mode` has and how many pass its
    /// filters ([`Session::feature_counts`]), counted again only when the
    /// results or the filters change.
    fn feature_counts(&self, mode: Mode) -> (usize, usize) {
        let key = (mode, self.session.table_fingerprint(mode, true));
        let mut cache = self.feature_counts.borrow_mut();
        match &*cache {
            Some((cached, counts)) if *cached == key => *counts,
            _ => {
                let counts = self.session.feature_counts(mode);
                *cache = Some((key, counts));
                counts
            }
        }
    }

    /// The rows of the Feature table, honouring the "show only active
    /// features" choice, the search box and the sorting.
    pub fn feature_table(&self) -> Vec<FeatureRow> {
        let view = self.feature_view();
        (0..view.len()).map(|position| view.row(position)).collect()
    }

    /// The rows of the Feature table without copying them: they are
    /// filtered and sorted again only when something they depend on
    /// changes, not in every frame.
    fn feature_view(&self) -> FeatureView<'_> {
        let entries = self.feature_rows();
        let key = (
            self.feature_rows_version,
            self.show_only_active_features,
            self.feature_sort,
            self.feature_search.clone(),
        );
        let mut cache = self.feature_order.borrow_mut();
        if cache.as_ref().is_none_or(|(cached, _)| *cached != key) {
            let shown: Vec<usize> = (0..entries.len())
                .filter(|&i| entries[i].active || !self.show_only_active_features)
                .filter(|&i| {
                    matches_search(self.feature_name(entries[i].row), &self.feature_search)
                })
                .collect();
            // Only the sorted column is written out for every row.
            let texts: Vec<std::borrow::Cow<'_, str>> = match self.feature_sort.column {
                Some(column) => shown
                    .iter()
                    .map(|&i| self.feature_cell(&entries[i], column.min(4)))
                    .collect(),
                None => Vec::new(),
            };
            let order = self
                .feature_sort
                .order(shown.len(), |row, _| texts[row].as_ref());
            let order = order.into_iter().map(|row| shown[row]).collect();
            *cache = Some((key, std::rc::Rc::new(order)));
        }
        let (_, order) = cache.as_ref().expect("just filled");
        FeatureView {
            app: self,
            entries,
            order: std::rc::Rc::clone(order),
        }
    }

    /// The text in the Feature table's Find features box.
    pub fn feature_search(&self) -> &str {
        &self.feature_search
    }

    /// Show only the features whose name contains this text, whatever its
    /// case, in the Feature table, as typing in its search box does. Empty
    /// text shows every feature.
    pub fn set_feature_search(&mut self, text: &str) {
        self.feature_search = text.to_string();
    }

    /// Sort the feature table by a column, as clicking its heading does;
    /// a second time reverses the order.
    pub fn sort_feature_table(&mut self, column: usize) {
        self.feature_sort.click(column);
    }

    /// Sort the Metadata table by `column` (0 is the sample names), as a
    /// click on its heading does.
    pub fn sort_metadata_table(&mut self, column: usize) {
        self.metadata_sort.click(column);
    }

    /// The order in which the rows of the results table are shown.
    pub fn results_table_order(&self) -> Vec<usize> {
        let key = (self.table_version, self.table_sort);
        let mut cache = self.results_order.borrow_mut();
        if cache.as_ref().is_none_or(|(cached, _)| *cached != key) {
            let order = match self.table_sort.sorted_by() {
                Some((column, _)) => {
                    let cells = self.results_table_column(column);
                    self.table_sort
                        .order(cells.len(), |row, _| cells[row].as_str())
                }
                None => (0..self.table_rows().len()).collect(),
            };
            *cache = Some((key, order));
        }
        cache.as_ref().expect("just filled").1.clone()
    }

    /// Sort the results table by a column, as clicking its heading does.
    pub fn sort_results_table(&mut self, column: usize) {
        self.table_sort.click(column);
    }

    pub fn set_show_only_active_features(&mut self, only_active: bool) {
        self.show_only_active_features = only_active;
    }

    /// Add a feature to the features listed for the box plot, or remove it
    /// if listed, as Ctrl+click in the feature table does; the box plot
    /// then shows the listed features.
    pub fn toggle_box_feature(&mut self, feature: &str) {
        let mut listed = plots::typed_features(&self.plot_settings.box_feature_list);
        match listed.iter().position(|f| f == feature) {
            Some(index) => {
                listed.remove(index);
            }
            None => listed.push(feature.to_string()),
        }
        self.plot_settings.box_feature_list = listed.join("\n");
        self.plot_settings.box_features = plots::BoxFeatures::Listed;
        self.view_dirty = true;
    }

    /// Select the feature shown by the single-feature plots, alone, and
    /// bring its row of the Feature table, the Results table and the ANCOM
    /// table into view.
    pub fn select_feature(&mut self, feature: &str) {
        self.select_feature_alone(feature, None);
    }

    /// Select a feature alone (a click without Ctrl or Shift, or Up and
    /// Down in a table), from the table `table` if it was one.
    fn select_feature_alone(&mut self, feature: &str, table: Option<usize>) {
        self.feature_selection = vec![feature.to_string()];
        self.feature_anchor = Some(feature.to_string());
        self.select_feature_from(feature, table);
    }

    /// The features selected, in the order they were: the selected feature
    /// (the last clicked, which the single-feature plots show) with those
    /// added to it by Ctrl+click or Shift+click in the tables. The plots
    /// mark them on screen.
    pub fn selected_features(&self) -> Vec<String> {
        with_locked(self.locked_features(), self.clicked_features())
    }

    /// The features selected by clicking (in the tables, a plot, or by the
    /// assistant), without those the Highlight controls hold selected.
    fn clicked_features(&self) -> Vec<String> {
        row_selection::effective(
            self.session.selected_feature.as_deref(),
            &self.feature_selection,
        )
    }

    /// The features the Highlight controls hold selected in the tables of
    /// features, while the plot shown highlights features: those of the
    /// category chosen (none when highlighting is switched off). A click
    /// cannot deselect them; only the Highlight controls can.
    pub fn locked_features(&self) -> Vec<String> {
        if self.plot_kind().supports_highlight(self.mode) {
            self.highlighted_features()
        } else {
            Vec::new()
        }
    }

    /// The samples the Highlight controls hold selected in the Metadata
    /// table, while the plot shown highlights samples (none when
    /// highlighting is switched off). A click cannot deselect them.
    pub fn locked_samples(&self) -> Vec<String> {
        if self.plot_kind().highlights_samples(self.mode) {
            self.highlighted_samples()
        } else {
            Vec::new()
        }
    }

    /// The features the user selected (in a table, a plot, or by the
    /// assistant), drawn as highlighted features: those of
    /// [`StampApp::selected_features`], but none when the selected feature
    /// is the one STAMP chose itself for the single-feature plots (the
    /// first, when nothing was chosen or the one chosen went).
    pub fn chosen_features(&self) -> Vec<String> {
        match self.session.selected_feature.as_deref() {
            Some(current) if self.feature_selection.iter().any(|f| f == current) => {
                self.feature_selection.clone()
            }
            _ => Vec::new(),
        }
    }

    /// A click on the row of `feature` in a table of features (`table`, or
    /// None for the Profile table or a plot) with the keys `modifiers`
    /// held: alone it selects the feature alone, with Ctrl (Command on
    /// macOS) it adds or removes it, with Shift it selects the rows from
    /// the one last clicked, as `order` (the table's features in the order
    /// shown) has them; see [`row_selection::click_row`].
    pub fn click_feature_row(
        &mut self,
        feature: &str,
        table: Option<usize>,
        modifiers: egui::Modifiers,
        order: &[String],
    ) {
        let mut selection = self.clicked_features();
        let current = row_selection::click_row(
            &mut selection,
            &mut self.feature_anchor,
            feature,
            modifiers,
            order,
        );
        self.feature_selection = selection;
        match current {
            Some(current) => self.select_feature_from(&current, table),
            None => {
                self.session.selected_feature = None;
                self.view_dirty = true;
            }
        }
    }

    /// Show a sample in the Metadata table, as clicking it in a plot does
    /// when it is not selected: select it alone, bring the table to the
    /// front, go to the sample's row and highlight it. False, and nothing changes, if there is no
    /// metadata or the sample is not in it.
    pub fn show_sample_in_metadata(&mut self, sample: &str) -> bool {
        let known = self.in_metadata(sample);
        if known {
            self.select_samples(vec![sample.to_string()]);
            self.scroll_to_sample = true;
            self.open_frame(Frame::Metadata);
        }
        known
    }

    /// A click on a sample in a plot with the keys `modifiers` held, as a
    /// click on its row in the Metadata table: alone it selects the sample
    /// alone, or deselects it if it is selected; with Ctrl (Command on
    /// macOS) it adds or removes it. A sample selected by the click is
    /// shown in the Metadata table, which comes to the front and goes to
    /// it. A marker of the map stands for every sample at its place, and
    /// a click on it is one on all of them ([`StampApp::click_samples`]).
    /// False, and nothing changes, if there is no metadata or the sample is
    /// not in it.
    pub fn click_sample_in_plot(&mut self, sample: &str, modifiers: egui::Modifiers) -> bool {
        let known = self.in_metadata(sample);
        let members = self
            .figure()
            .regions
            .iter()
            .find(|r| r.kind == ItemKind::Sample && r.item == sample && !r.members.is_empty())
            .map(|r| r.members.clone());
        if let (true, Some(members)) = (known, members) {
            let members = members
                .into_iter()
                .filter(|s| self.in_metadata(s))
                .collect();
            self.click_samples(members, modifiers);
            return true;
        }
        if known {
            // No range of samples in a plot.
            let modifiers = egui::Modifiers {
                shift: false,
                ..modifiers
            };
            self.click_sample_row(sample, modifiers, &[]);
            if self.clicked_samples().iter().any(|s| s == sample) {
                self.scroll_to_sample = true;
                self.open_frame(Frame::Metadata);
            }
        }
        known
    }

    /// A click on the row of `sample` in the Metadata table, as
    /// [`StampApp::click_feature_row`] for features; `order` is the samples
    /// in the order shown.
    pub fn click_sample_row(&mut self, sample: &str, modifiers: egui::Modifiers, order: &[String]) {
        let mut selection = self.clicked_samples();
        self.shown_sample = row_selection::click_row(
            &mut selection,
            &mut self.sample_anchor,
            sample,
            modifiers,
            order,
        );
        self.sample_selection = selection;
        // The plots draw the samples selected.
        self.view_dirty = true;
    }

    /// Whether `name` is a group of the group field.
    fn is_group(&self, name: &str) -> bool {
        self.session.group_order().iter().any(|group| group == name)
    }

    /// A click on an entry of a plot's legend, with the keys `modifiers`
    /// held, on the samples it stands for (a group's, or those of a color
    /// or shape of an ordination), as [`StampApp::click_samples`]. False,
    /// and nothing changes, if the entry stands for no samples.
    pub fn click_group_in_legend(&mut self, group: &str, modifiers: egui::Modifiers) -> bool {
        let Some(members) = self.legend_entry_samples(group) else {
            return false;
        };
        self.click_samples(members, modifiers);
        true
    }

    /// A click that stands for several samples (an entry of a legend, the
    /// samples at a place on the map): they are selected in the Metadata
    /// table, which comes to the front and goes to them, and the plots mark
    /// them; with Ctrl (Command on macOS) they are added to the samples
    /// selected. If every one of them is selected already, they are
    /// deselected instead (those the Highlight controls hold stay).
    fn click_samples(&mut self, members: Vec<String>, modifiers: egui::Modifiers) {
        let selected = self.selected_samples();
        let all = !members.is_empty() && members.iter().all(|m| selected.contains(m));
        let samples = if all {
            self.clicked_samples()
                .into_iter()
                .filter(|s| !members.contains(s))
                .collect()
        } else if modifiers.command {
            let mut samples = self.clicked_samples();
            for member in members {
                if !samples.contains(&member) {
                    samples.push(member);
                }
            }
            samples
        } else {
            members
        };
        self.select_samples(samples);
        if !all {
            self.scroll_to_sample = self.shown_sample.is_some();
            self.open_frame(Frame::Metadata);
        }
    }

    /// The samples an entry of the plot's legend stands for: those the
    /// figure gives it (an ordination's color or shape), else those of the
    /// group it names. None for an entry of something else.
    fn legend_entry_samples(&self, entry: &str) -> Option<Vec<String>> {
        let given = self
            .figure()
            .legend
            .iter()
            .find(|r| r.item == entry && !r.members.is_empty());
        match given {
            Some(region) => Some(region.members.clone()),
            // A group, named with or without its size.
            None => stamp_plot::axes::group_of_label(entry, |name| self.is_group(name))
                .map(|group| self.session.group_members(group)),
        }
    }

    /// Select these samples, as clicking their rows in the Metadata table
    /// would (the first clicked first, so that Shift+click counts from it):
    /// their rows are highlighted and the plots mark them. None selects
    /// nothing.
    pub fn select_samples(&mut self, samples: Vec<String>) {
        self.sample_anchor = samples.first().cloned();
        self.shown_sample = samples.last().cloned();
        self.sample_selection = samples;
        self.view_dirty = true;
    }

    /// Highlight the samples matching a rule in the Metadata table, as
    /// choosing Highlight there and clicking Apply does: those whose
    /// `field` stands in `relation` to `value` are selected.
    pub fn highlight_matching_samples(&mut self, field: &str, relation: Relation, value: &str) {
        let matching = self.session.samples_matching(field, relation, value);
        self.select_samples(matching);
    }

    /// The samples selected, highlighted in the Metadata table: those the
    /// Highlight controls hold selected ([`StampApp::locked_samples`]),
    /// then those clicked, in the order they were.
    pub fn selected_samples(&self) -> Vec<String> {
        with_locked(self.locked_samples(), self.clicked_samples())
    }

    /// The samples selected by clicking (in the Metadata table, a plot, a
    /// legend, or by the Metadata table's rule), without those the
    /// Highlight controls hold selected.
    fn clicked_samples(&self) -> Vec<String> {
        row_selection::effective(self.shown_sample.as_deref(), &self.sample_selection)
    }

    /// The samples and features the plots mark on screen only: the
    /// features selected, in the plots that cannot highlight features (the
    /// heatmap, a box plot of listed features).
    /// Elsewhere what is selected is drawn in the figure as highlighted
    /// items are. The plots of the selected feature alone (the box plot,
    /// the bar plot of a feature, ...) do not mark it, being all about it.
    fn marked_items(&self) -> (Vec<String>, Vec<String>) {
        let kind = self.plot_kind();
        let listed =
            kind == PlotKind::Box && self.plot_settings.box_features == plots::BoxFeatures::Listed;
        // A plot that highlights features draws those selected as it draws
        // highlighted ones, in the figure; so does one that highlights
        // samples. Those that mark nothing (the map, the rank-abundance and
        // rarefaction curves, the composition plot of two samples) mark
        // neither, and a composition plot marks samples only.
        let features = if kind.supports_highlight(self.mode)
            || kind.marks_nothing(self.mode)
            || kind == PlotKind::Composition
            || (kind.uses_selected_feature(self.mode) && !listed)
        {
            Vec::new()
        } else {
            self.clicked_features()
        };
        (Vec::new(), features)
    }

    /// Whether the metadata loaded has a sample.
    fn in_metadata(&self, sample: &str) -> bool {
        self.session
            .metadata
            .as_ref()
            .is_some_and(|metadata| metadata.samples().iter().any(|s| s == sample))
    }

    /// The sample last selected, clicked in the Metadata table or a plot
    /// (the one the table goes to); [`StampApp::selected_samples`] has all
    /// those selected.
    pub fn shown_sample(&self) -> Option<&str> {
        self.shown_sample.as_deref()
    }

    /// Select a feature that was clicked in one of the tables of features
    /// (`table`: [`FEATURE_TABLE`], [`RESULTS_TABLE`], [`ANCOM_TABLE`] or
    /// [`PROFILE_TABLE`]). The other tables go to its row; the one clicked
    /// stays where it is.
    fn select_feature_from(&mut self, feature: &str, table: Option<usize>) {
        self.session.selected_feature = Some(feature.to_string());
        let mut scroll = [true; 4];
        if let Some(table) = table {
            scroll[table] = false;
        }
        self.scroll_to_selected.set(scroll);
        self.view_dirty = true;
    }

    /// Whether the table (`FEATURE_TABLE`, ...) is to go to the row of the
    /// selected feature, which is in it (`found`); it is asked to once.
    fn scroll_wanted(&self, table: usize, found: bool) -> bool {
        let mut scroll = self.scroll_to_selected.get();
        let wanted = scroll[table] && found;
        if wanted {
            scroll[table] = false;
            self.scroll_to_selected.set(scroll);
        }
        wanted
    }

    /// Whether each of the Feature, Results, ANCOM and Profile tables has
    /// still to go to the row of the selected feature (it does when next
    /// drawn with that feature in it).
    pub fn tables_to_scroll(&self) -> [bool; 4] {
        self.scroll_to_selected.get()
    }

    /// The zoom of the plot; 1 shows one figure point per screen point.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom_fit = false;
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    }

    /// The room for the plot in the last frame, in points: the whole plot
    /// area, as "Fit to window" fills it.
    pub fn plot_room(&self) -> egui::Vec2 {
        self.plot_room
    }

    /// Whether the plot is shrunk or enlarged to fill the plot area ("Fit"
    /// beside the zoom).
    pub fn zoom_fit(&self) -> bool {
        self.zoom_fit
    }

    /// Shrink or enlarge the plot to fill the plot area, or show it at the
    /// zoom chosen, as "Fit" beside the zoom does.
    pub fn set_zoom_fit(&mut self, fit: bool) {
        self.zoom_fit = fit;
    }

    /// The zoom the plot is drawn at: with "Fit", the largest up to 400% at
    /// which all of it is seen in the plot area (found again in every frame,
    /// as the area or the plot changes); otherwise the zoom chosen. Neither
    /// changes the plot's size or the images saved of it.
    pub fn shown_zoom(&self) -> f32 {
        if self.zoom_fit {
            fit_zoom(self.plot_room, &self.figure)
        } else {
            self.zoom
        }
    }

    /// Return the plot to the zoom it starts with.
    pub fn reset_zoom(&mut self) {
        self.zoom_fit = false;
        self.zoom = DEFAULT_ZOOM;
    }

    /// The message currently shown to the user, if any.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Show a message for the user, until dismissed.
    pub fn show_notice(&mut self, text: impl Into<String>) {
        self.notice = Some(text.into());
    }

    /// Load a profile from the text of a file.
    pub fn load_profile(&mut self, name: &str, text: &str) {
        // A profile still being read would replace this one when ready.
        self.loading = None;
        self.pending_metadata = None;
        let tree = stamp_core::ProfileTree::read(text).map_err(|e| e.to_string());
        self.use_profile(name, tree);
    }

    /// Use a profile read from a file, or say why it could not be read.
    fn use_profile(&mut self, name: &str, tree: Result<stamp_core::ProfileTree, String>) {
        match tree.map(|tree| self.session.load_tree(name, tree)) {
            Ok(()) => {
                // Changes to another dataset cannot be undone in this one.
                self.assistant_undo.clear();
                self.history = History::default();
                self.wizard_before = None;
                self.table_epoch += 1;
                self.filters = starting_filters();
                self.selections = Default::default();
                self.select_dialog = None;
                self.highlight_level = None;
                self.highlight_value.clear();
                self.sample_highlight = SampleHighlight::default();
                self.metadata_filter = MetadataFilterUi::default();
                self.metadata_sort = SortState::default();
                self.shown_sample = None;
                self.sample_selection.clear();
                self.feature_selection.clear();
                self.profile_table_sort = SortState::default();
                self.profile_table_search.clear();
                // Feature names belong to the old dataset (a session
                // restores its own after this).
                self.feature_search.clear();
                self.plot_settings.forget_dataset();
                self.mode = Mode::TwoSamples;
                self.apply_filters();
                self.bring_profile_panel_forward();
            }
            Err(message) => self.notice = Some(format!("Could not load {name}:\n{message}")),
        }
        self.view_dirty = true;
    }

    /// Load metadata from the text of a file. While a profile is still
    /// being read, the metadata waits for it.
    pub fn load_metadata(&mut self, name: &str, text: &str) {
        if self.loading.is_some() {
            self.pending_metadata = Some((name.to_string(), text.to_string()));
            return;
        }
        if let Err(message) = self.use_metadata(name, text) {
            self.notice = Some(format!("Could not load {name}:\n{message}"));
        }
    }

    /// Use metadata read from a file, or say why it cannot be used (the
    /// metadata loaded before then stays).
    pub fn use_metadata(&mut self, name: &str, text: &str) -> Result<(), String> {
        self.view_dirty = true;
        self.session.load_metadata(name, text)?;
        // The sort was by a column of the old metadata, and the sample
        // shown one of its samples.
        self.metadata_sort = SortState::default();
        self.shown_sample = None;
        self.sample_selection.clear();
        self.sample_highlight = SampleHighlight::default();
        // Changes made with other metadata cannot be undone with this.
        self.assistant_undo.clear();
        self.history = History::default();
        self.wizard_before = None;
        self.mode = Mode::MultipleGroups;
        self.bring_profile_panel_forward();
        if !self.session.warnings.is_empty() {
            self.notice = Some(self.session.warnings.join("\n\n"));
        }
        Ok(())
    }

    /// Load the example that ships inside the application.
    pub fn load_example(&mut self) {
        self.load_example_data(Example::Enterotypes);
    }

    /// Load one of the datasets that ship inside the application.
    pub fn load_example_data(&mut self, example: Example) {
        match example {
            Example::Enterotypes => {
                self.load_profile("Enterotypes.profile.spf", ENTEROTYPES_PROFILE);
                self.load_metadata("Enterotypes.metadata.tsv", ENTEROTYPES_METADATA);
            }
            Example::CoalSeamGas => match unpack(COAL_PROFILE_GZ) {
                Ok(spf) => {
                    self.load_profile("coal.spf", &spf);
                    self.load_metadata("coal.metadata.tsv", COAL_METADATA);
                }
                Err(message) => self.notice = Some(message),
            },
            Example::GlacierFedStreams => {
                let texts = unpack(GLACIER_PROFILE_GZ)
                    .and_then(|spf| unpack(GLACIER_METADATA_GZ).map(|metadata| (spf, metadata)));
                match texts {
                    Ok((spf, metadata)) => {
                        self.load_profile("glacier_streams.spf", &spf);
                        self.load_metadata("glacier_streams.metadata.tsv", &metadata);
                        if self.notice.is_none() {
                            self.glacier_settings();
                        }
                    }
                    Err(message) => self.notice = Some(message),
                }
            }
        }
    }

    /// Settings the glacier-fed stream example starts with. It opens in the
    /// Multiple groups analysis, as every example does, at the family level
    /// with the samples grouped by mountain range, the nine ranges compared,
    /// and the Ordination plot shown.
    /// The Two groups analysis compares the first two ranges, as for any
    /// data, with the Mann-Whitney U test and the Benjamini-Hochberg
    /// correction for the 537 named families. The comparison the two reaches
    /// of each stream were sampled for is made by grouping by *Reach* and
    /// pairing the samples by *Glacier*, which turns the test into the
    /// Wilcoxon signed-rank test. Correlations are with pH.
    fn glacier_settings(&mut self) {
        use stamp_core::stats::correction::Correction;
        use stamp_core::stats::two_group::GroupTest;
        let session = &mut self.session;
        session.profile_level = "Family".to_string();
        session.set_group_field("Mountain_range");
        session.groups.analysis.test = GroupTest::MannWhitney;
        session.groups.analysis.correction = Correction::BenjaminiHochberg;
        session.correlation.field = Some("pH".to_string());
        session.invalidate_all();
        self.apply_filters();
        self.mode = Mode::MultipleGroups;
        // The ordination shows at once how the ranges differ.
        self.set_plot_kind(PlotKind::Ordination);
        self.view_dirty = true;
    }

    /// Bring the Data panel to the front of its tabs, as
    /// loading a profile or metadata does, if it is shown.
    fn bring_profile_panel_forward(&mut self) {
        if self.frame_shown(Frame::Profile) {
            self.front_wanted = Some(Frame::Profile);
        }
    }

    /// Hand the application the outcome of a file request, as the file
    /// dialogs do.
    pub fn deliver(&self, event: Event) {
        self.platform.push(event);
    }

    /// Save the results table as it is shown, through the save dialog.
    pub fn download_table(&mut self, ctx: &egui::Context) {
        self.table_context = Some(ctx.clone());
        self.save_table();
    }

    fn save_table(&self) {
        let Some(ctx) = &self.table_context else {
            return;
        };
        let bytes = self.results_tsv();
        self.platform.request(
            Request::Save {
                name: "results.tsv".to_string(),
                bytes,
            },
            ctx,
        );
    }

    /// Save the plot as a PNG image of the given resolution, through the
    /// save dialog.
    pub fn save_png(&mut self, ctx: &egui::Context, dpi: f64) {
        self.platform.request(
            Request::SavePng {
                figure: Box::new(self.png_figure(&self.figure)),
                dpi,
                name: self.plot_file_name("png"),
            },
            ctx,
        );
    }

    /// The name a saved plot is given to begin with, with `extension`:
    /// that of the profile, without its extension, and the plot's, as
    /// "Enterotypes.profile_extended_error_bar_plot.png" (was "plot.png"
    /// whatever the data and plot).
    pub fn plot_file_name(&self, extension: &str) -> String {
        format!("{}.{extension}", self.plot_file_stem())
    }

    fn plot_file_stem(&self) -> String {
        plot_file_stem(&self.session.profile_name, &self.plot_name())
    }

    /// Keep the requests for files (dialogs to open and save them)
    /// instead of showing the system's dialogs, for tests; see
    /// [`StampApp::file_requests`].
    pub fn record_file_requests(&mut self) {
        self.platform = platform::Platform::recording();
    }

    /// The requests for files still waiting for their turn, and those that
    /// have had it (kept, after [`StampApp::record_file_requests`]), each
    /// as [`platform::Request::describe`] puts it.
    pub fn file_requests(&self) -> (Vec<String>, Vec<String>) {
        (self.platform.waiting(), self.platform.recorded())
    }

    /// `figure` as it is saved as a PNG image: on a white page, or on none
    /// if a transparent background was asked for.
    pub fn png_figure(&self, figure: &Figure) -> Figure {
        if self.png_transparent {
            figure.clone().without_background()
        } else {
            figure.clone()
        }
    }

    /// Save PNG images on a transparent background, as the box of the
    /// Save plot as PNG window does.
    pub fn set_png_transparent(&mut self, transparent: bool) {
        self.png_transparent = transparent;
    }

    /// Share the work of the analyses started from now on among `threads`
    /// threads (0: one per core), as Preferences > Threads does. The
    /// results do not change, so nothing is computed again. (It applies to
    /// the jobs started from the thread that calls it, the window's.)
    pub fn set_threads(&mut self, threads: usize) {
        self.threads = threads;
        crate::jobs::set_threads(threads);
    }

    /// The number of threads chosen in Preferences; 0 for one per core.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// Put an image of the plot on the clipboard, at twice the resolution
    /// of the screen.
    pub fn copy_plot_image(&mut self, ctx: &egui::Context) {
        self.platform.request(
            Request::PlotImage {
                figure: Box::new(self.figure.clone()),
                dpi: 144.0,
            },
            ctx,
        );
    }

    /// Put the name of the selected feature on the clipboard, and return
    /// it; `None`, and nothing copied, when no feature is selected.
    pub fn copy_feature_name(&self, ctx: &egui::Context) -> Option<String> {
        let name = self.session.selected_feature.clone()?;
        ctx.copy_text(name.clone());
        Some(name)
    }

    /// The statistics of the selected feature as two lines of tab-separated
    /// text, headings then values: the columns of the results table up to
    /// its note, without those of each sample. `None` when no feature is
    /// selected or the analysis has no result for it.
    pub fn feature_statistics(&self) -> Option<String> {
        let feature = self.session.selected_feature.as_deref()?;
        let s = &self.session;
        macro_rules! row {
            ($output:expr) => {
                $output
                    .as_ref()?
                    .1
                    .rows
                    .iter()
                    .position(|row| row.feature == feature)?
            };
        }
        let row = match self.mode {
            Mode::TwoSamples => row!(s.samples.output),
            Mode::TwoGroups => row!(s.groups.output),
            Mode::MultipleGroups => row!(s.multi.output),
            Mode::Correlation => row!(s.correlation.output),
        };
        let table = self.results_table_part(&[row]);
        let values = table.rows.first()?;
        let columns = table
            .headings
            .iter()
            .position(|heading| heading == "Note")
            .map_or(table.headings.len(), |note| note + 1);
        let line = |cells: &[String]| cells[..columns.min(cells.len())].join("\t");
        Some(format!("{}\n{}", line(&table.headings), line(values)))
    }

    /// Put [`Self::feature_statistics`] on the clipboard, and return it.
    pub fn copy_feature_statistics(&self, ctx: &egui::Context) -> Option<String> {
        let text = self.feature_statistics()?;
        ctx.copy_text(text.clone());
        Some(text)
    }

    /// Act on files that have been opened or converted since the last frame.
    fn handle_file_events(&mut self, ctx: &egui::Context) {
        for event in self.platform.poll() {
            match event {
                Event::Profile(files) => self.start_loading(files),
                Event::ProfileDirectory(directory) => self.open_profile_directory(directory),
                Event::Auxiliary(which, file) => {
                    if let Some(PendingProfile::Mothur { groups, names, .. }) =
                        &mut self.pending_profile
                    {
                        match which {
                            Auxiliary::MothurGroups => *groups = Some(file),
                            Auxiliary::MothurNames => *names = Some(file),
                        }
                    }
                }
                Event::Metadata(file) => self.load_metadata(&file.name, &file.text()),
                Event::Session(file) => self.open_session_file(ctx, &file),
                Event::PlotImage(image) => ctx.copy_image(image),
                Event::Failed(message) => self.notice = Some(message),
            }
        }
    }

    /// Copy the filter controls into the session's filters.
    fn apply_filters(&mut self) {
        let effect = |enabled: bool, minimum: f64| enabled.then_some(minimum);

        let selected = |mode: Mode| {
            let selection = &self.selections[mode_slot(mode)];
            selection.chosen.clone().filter(|_| selection.enabled)
        };
        self.session.samples.filter.selected_features = selected(Mode::TwoSamples);
        self.session.groups.filter.selected_features = selected(Mode::TwoGroups);
        self.session.multi.filter.selected_features = selected(Mode::MultipleGroups);
        self.session.correlation.filter.selected_features = selected(Mode::Correlation);

        let f = &self.filters[mode_slot(Mode::TwoSamples)];
        let filter = &mut self.session.samples.filter;
        filter.significance = f.p_enabled.then_some(f.p_value);
        // Measures read from a session file may be out of range.
        let measure =
            |index: usize| SampleEffectSize::ALL[index.min(SampleEffectSize::ALL.len() - 1)];
        filter.effect_size1 =
            effect(f.effect1_enabled, f.effect1_minimum).map(|m| (measure(f.effect1_measure), m));
        filter.effect_size2 =
            effect(f.effect2_enabled, f.effect2_minimum).map(|m| (measure(f.effect2_measure), m));
        filter.operator = f.operator;
        filter.sequences = f.sequences.sample();
        filter.parent_sequences = f.parent_sequences.sample();

        let f = &self.filters[mode_slot(Mode::TwoGroups)];
        let filter = &mut self.session.groups.filter;
        filter.significance = f.p_enabled.then_some(f.p_value);
        let measure = |index: usize| GroupEffectSize::ALL[index.min(1)];
        filter.effect_size1 =
            effect(f.effect1_enabled, f.effect1_minimum).map(|m| (measure(f.effect1_measure), m));
        filter.effect_size2 =
            effect(f.effect2_enabled, f.effect2_minimum).map(|m| (measure(f.effect2_measure), m));
        filter.operator = f.operator;
        filter.sequences = f.sequences.group();
        filter.parent_sequences = f.parent_sequences.group();

        let f = &self.filters[mode_slot(Mode::MultipleGroups)];
        let filter = &mut self.session.multi.filter;
        filter.significance = f.p_enabled.then_some(f.p_value);
        filter.min_effect_size = effect(f.effect1_enabled, f.effect1_minimum);

        let f = &self.filters[mode_slot(Mode::Correlation)];
        let filter = &mut self.session.correlation.filter;
        filter.significance = f.p_enabled.then_some(f.p_value);
        filter.min_coefficient = effect(f.effect1_enabled, f.effect1_minimum);
        self.view_dirty = true;
    }

    /// The metadata fields and the groups of the current analysis, offered
    /// by the settings of some plots.
    fn plot_config_context(&self) -> plot_config::Context {
        let groups = match self.mode {
            Mode::TwoGroups => self
                .session
                .groups
                .output
                .as_ref()
                .map(|(profile, _)| vec![profile.group_name1.clone(), profile.group_name2.clone()])
                .unwrap_or_default(),
            Mode::MultipleGroups => self
                .session
                .multi
                .output
                .as_ref()
                .map(|(profile, _)| profile.group_names.clone())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let metadata = self.session.metadata.as_ref();
        plot_config::Context {
            // Listed in alphabetical order in every drop-down list.
            fields: metadata
                .map(|m| alphabetical(m.fields().to_vec()))
                .unwrap_or_default(),
            numeric_fields: alphabetical(self.session.fields_holding_numbers().to_vec()),
            groups: alphabetical(groups),
            group_field: self.session.group_field.clone(),
            correlation_field: self.session.correlation.field.clone(),
            post_hoc_coverage: Some(self.session.multi.post_hoc_coverage),
            lat_field: metadata.and_then(|m| stamp_plot::map_plot::coordinate_fields(m).0),
            lon_field: metadata.and_then(|m| stamp_plot::map_plot::coordinate_fields(m).1),
            // Only the co-occurrence plot chooses a feature by name.
            features: if self.plot_kind() == PlotKind::CoOccurrence {
                alphabetical(self.session.analysed_features(self.mode))
            } else {
                Vec::new()
            },
            pair_partner: self.pair_partner.clone(),
            fit: self.plot_fit(),
            fractional: self.session.tree.is_some() && !self.session.holds_counts(),
        }
    }

    /// The room for the plot and the size of the plot shown, for "Fit to
    /// window"; None until a plot (not a message) has been drawn.
    fn plot_fit(&self) -> Option<plot_config::Fit> {
        // Under "Fit" the zoom follows the plot's size, so Fit to window
        // sizes the plot to fill the area at 100%.
        let zoom = f64::from(if self.zoom_fit { 1.0 } else { self.zoom });
        let room = self.plot_room;
        let figure = &self.figure;
        let drawn = room.x > 0.0 && room.y > 0.0 && self.plot_job.is_none();
        // A message in place of a plot is all text, and is the same size
        // whatever the settings.
        let message = figure
            .shapes
            .iter()
            .all(|s| matches!(s, stamp_plot::figure::Shape::Text { .. }));
        (drawn && !message).then(|| plot_config::Fit {
            room: (f64::from(room.x) / zoom, f64::from(room.y) / zoom),
            figure: (figure.width, figure.height),
            generation: self.figures_shown,
        })
    }

    /// The feature the co-occurrence scatter plot shown was drawn against
    /// when none is chosen (the most strongly correlated), which Configure
    /// plot shows as the choice.
    pub fn pair_partner(&self) -> Option<&str> {
        self.pair_partner.as_deref()
    }

    /// Build the plot `kind` of the current mode, whose figure cache key
    /// is `key`, on another thread from a snapshot of the session, so that
    /// the window stays responsive however long it takes. A quick plot is
    /// shown at once; meanwhile a slow one shows the plot before (greyed
    /// out, with the progress and a Cancel button, after a moment).
    fn build_plot(&mut self, key: String, kind: PlotKind) {
        if self
            .plot_job
            .as_ref()
            .is_some_and(|running| running.key == key)
        {
            return;
        }
        self.figures_built += 1;
        let session = self.session.snapshot();
        let (mode, settings) = (self.mode, self.plot_settings.clone());
        let job = Job::spawn_shared(move |progress| {
            progress.report_stage(DRAWING, 0, 0);
            plots::with_progress(progress, || {
                let figure = plots::build(&session, mode, kind, &settings);
                (figure, plots::take_pair_partner())
            })
        });
        // While another plot was being built, the plot before it is still
        // the one shown; a job building another plot is cancelled as it is
        // dropped.
        if self.plot_job.take().is_none() {
            let shown = std::mem::replace(&mut self.figure, Figure::message(plots::COMPUTING));
            self.stale_figure = (!is_placeholder(&shown)).then_some(shown);
        }
        match job.wait(self.plot_wait) {
            Ok(built) => self.show_built_plot(key, built),
            Err(true) => {
                self.plot_job = Some(PlotJob {
                    key,
                    job,
                    started: None,
                });
            }
            Err(false) => {
                self.stale_figure = None;
                self.figure = Figure::message("The calculation of the plot stopped unexpectedly");
            }
        }
    }

    /// Rebuild the plot and the tables from the session.
    fn refresh_view(&mut self) {
        // A plot already drawn from the same data and settings is reused:
        // some plots (ANCOM, ordinations, rarefaction) take a
        // while to compute, and the view is refreshed for many reasons.
        let kind = self.plot_kind();
        // The features of the category chosen under Highlight, and those
        // chosen in the tables (or clicked in a plot), which are drawn as
        // highlighted ones are: in red, and named where the plot names
        // highlighted features.
        let mut highlighted = self.highlighted_features();
        // The prevalence plot has its own choice of whether to highlight
        // the selected feature.
        let own_choice = kind == PlotKind::PrevalenceAbundance
            && !self.plot_settings.prevalence_highlight_selected;
        if kind.supports_highlight(self.mode) && !own_choice {
            for feature in self.chosen_features() {
                if !highlighted.contains(&feature) {
                    highlighted.push(feature);
                }
            }
        }
        self.plot_settings.highlighted = highlighted;
        // Likewise the samples of the Highlight controls and those selected
        // by clicking, drawn alike.
        self.plot_settings.highlighted_samples = if kind.highlights_samples(self.mode) {
            with_locked(self.highlighted_samples(), self.clicked_samples())
        } else {
            Vec::new()
        };
        // The rank-abundance curves mark no sample: those selected (by a
        // click on a curve, on a group in the legend, or in the Metadata
        // table) are drawn above the others.
        self.plot_settings.raised_samples = if kind == PlotKind::RankAbundance {
            self.clicked_samples()
        } else {
            Vec::new()
        };
        let feature = if kind.uses_selected_feature(self.mode)
            || kind == PlotKind::CorrelationScatter
            || kind == PlotKind::CoOccurrence
            || kind == PlotKind::PrevalenceAbundance
            || self.plot_settings.colors_by_selected_feature(kind)
        {
            self.session.selected_feature.clone()
        } else {
            None
        };
        // The plots that show the community tests are drawn again when
        // they finish; the others need not be.
        let community = match kind {
            PlotKind::Ordination | PlotKind::DistanceBox | PlotKind::Mantel | PlotKind::Ancom => {
                self.session.community_generation
            }
            _ => 0,
        };
        let key = format!(
            "{:?}|{:?}|{feature:?}|{}|{community}|{:?}",
            self.mode,
            kind,
            self.session.plot_fingerprint(),
            self.plot_settings
        );
        // While the analysis of this mode runs, a plot built now would be
        // built from results about to be replaced, and built again once
        // they are in; large plots take a while to build. It stays as it is
        // meanwhile, unless what changed is how it is drawn.
        let looks = format!(
            "{:?}|{:?}|{feature:?}|{community}|{:?}",
            self.mode, kind, self.plot_settings
        );
        let waiting = self.session.is_running(self.mode)
            && looks == self.figure_looks
            && !is_placeholder(&self.figure);
        self.figure_looks = looks;
        if !waiting {
            if let Some(index) = self.figure_cache.iter().position(|(k, _, _)| *k == key) {
                let (key, figure, partner) = self.figure_cache.remove(index);
                self.figures_shown += 1;
                self.figure = figure.clone();
                self.pair_partner = partner.clone();
                self.figure_cache.push((key, figure, partner));
                self.plot_job = None;
                self.stale_figure = None;
                self.session.ordinations.forget_cancelled();
            } else {
                self.build_plot(key, kind);
            }
        }
        let s = &self.session;
        let min_exponent = self.plot_settings.min_p_exponent;

        // The results table holds every value of every sample, which takes
        // a while for large profiles: it is built again only when the
        // results, their filters or the choice of rows change, not when
        // only the plot does, and then only once it is shown.
        let table_key = format!(
            "{:?}|{}|{}",
            self.mode,
            s.table_fingerprint(self.mode, self.results_only_active),
            self.results_only_active
        );
        let rebuild_table = table_key != self.table_key;
        // The rows of the feature table follow the results, their filters
        // and how p-values are written; tens of thousands of them take a
        // while to make, and a selection or a plot setting changes none of
        // that.
        let features_key = format!(
            "{:?}|{}|{min_exponent}",
            self.mode,
            s.table_fingerprint(self.mode, true)
        );
        if !rebuild_table && features_key == self.features_key {
            self.view_dirty = false;
            return;
        }
        self.features_key = features_key;
        let effect_heading = match self.mode {
            Mode::TwoSamples => None,
            Mode::TwoGroups => s.groups.output.as_ref().map(|(_, results)| {
                if results.effect_is_odds_ratio() {
                    "Odds ratio"
                } else {
                    "Diff. in means"
                }
            }),
            // Named for its measure, which goes with the test.
            Mode::MultipleGroups => s
                .multi
                .output
                .as_ref()
                .map(|(_, results)| results.effect_size_name()),
            Mode::Correlation => s.correlation.output.as_ref().map(|(_, results)| {
                if results.adjustment.is_some() {
                    "Partial correlation"
                } else {
                    "Correlation"
                }
            }),
        }
        .unwrap_or("Effect size");

        if rebuild_table {
            let headings = self.results_table_part(&[]).headings;
            // A different analysis has different columns.
            if headings != self.table.headings {
                self.table_sort = SortState::default();
            }
            self.table = ResultsTable {
                headings,
                ..Default::default()
            };
            self.table_key = table_key;
            self.table_version += 1;
        }
        self.feature_rows = Default::default();
        self.feature_rows_version += 1;
        self.effect_heading = effect_heading;
        self.view_dirty = false;
    }

    /// Draw the whole interface for one frame.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        // File dialogs asked for in an earlier frame, now that a frame
        // without the menu that asked for them has been drawn.
        self.platform.run_waiting(ui.ctx());
        self.handle_file_events(&ui.ctx().clone());
        self.track_changes(&ui.ctx().clone());
        self.handle_shortcuts(ui.ctx());
        self.serve_assistant(&ui.ctx().clone());
        if self.keep_choices_valid() {
            self.session.invalidate(self.mode);
        }
        if self.session.update(self.mode) {
            // The work is on another thread and is looked in on now and
            // then.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        }
        if self.session.update_community(self.mode) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.session.update_ancom(self.mode, self.ancom_wanted()) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.session.generation != self.seen_generation {
            self.seen_generation = self.session.generation;
            self.view_dirty = true;
        }
        if self.session.community_generation != self.seen_community {
            // Plots that show the community tests are drawn again.
            self.seen_community = self.session.community_generation;
            self.view_dirty = true;
        }
        self.poll_plot_job(ui.ctx());
        self.poll_loading(ui.ctx());

        egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        if self.view_dirty {
            self.refresh_view();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.frames(ui));
        self.windows(ui.ctx());
    }

    /// Whether a frame is shown, as the View menu (and the buttons that
    /// open frames) set it.
    pub fn frame_shown(&self, frame: Frame) -> bool {
        match frame {
            Frame::Plot => true,
            Frame::Profile => self.show_profile_panel,
            Frame::Statistics => self.show_properties_panel,
            Frame::Features => self.show_feature_table && self.session.tree.is_some(),
            Frame::Metadata => self.show_metadata_table,
            Frame::Results => self.show_table,
            Frame::ProfileTable => self.show_profile_table,
            Frame::Community => self.show_community_table,
            Frame::Ancom => self.show_ancom_table,
            Frame::ConfigurePlot => self.show_plot_config,
            Frame::OpenCode | Frame::ClaudeCode | Frame::Antigravity => {
                assistant::window::agent_of(frame)
                    .is_some_and(|agent| self.assistant.panel(agent).shown)
            }
        }
    }

    /// Show or hide a frame, as the View menu and a frame's tab do.
    pub fn show_frame(&mut self, frame: Frame, shown: bool) {
        match frame {
            Frame::Plot => {}
            Frame::Profile => self.show_profile_panel = shown,
            Frame::Statistics => self.show_properties_panel = shown,
            Frame::Features => self.show_feature_table = shown,
            Frame::Metadata => self.show_metadata_table = shown,
            Frame::Results => self.show_table = shown,
            Frame::ProfileTable => self.show_profile_table = shown,
            Frame::Community => self.show_community_table = shown,
            Frame::Ancom => self.show_ancom_table = shown,
            Frame::ConfigurePlot => self.show_plot_config = shown,
            Frame::OpenCode | Frame::ClaudeCode | Frame::Antigravity => {
                if let Some(agent) = assistant::window::agent_of(frame) {
                    self.assistant.panel_mut(agent).shown = shown;
                }
            }
        }
    }

    /// The View menu (and its shortcuts) for a frame: show it if it is
    /// hidden, bring it to the front if it is shown but behind another tab,
    /// and hide it if it is in view.
    pub fn toggle_frame(&mut self, frame: Frame) {
        // What the user asks for now wins over a frame waiting to be
        // brought forward (as loading a file asks for the Data panel).
        self.front_wanted = None;
        if !self.frame_shown(frame) {
            self.show_frame(frame, true);
        } else if layout::is_in_front(&self.layout, frame) {
            self.show_frame(frame, false);
        } else {
            layout::bring_to_front(&mut self.layout, frame);
        }
    }

    /// Show a frame and bring it to the front of the tabs it shares its
    /// place with, as the table buttons of the Statistics frame do.
    pub fn open_frame(&mut self, frame: Frame) {
        self.show_frame(frame, true);
        self.front_wanted = Some(frame);
    }

    /// The arrangement of the frames.
    pub fn layout(&self) -> &egui_tiles::Tree<Frame> {
        &self.layout
    }

    /// Change the arrangement of the frames, as dragging their tabs does.
    pub fn layout_mut(&mut self) -> &mut egui_tiles::Tree<Frame> {
        &mut self.layout
    }

    /// Put the frames back where STAMP starts with them, as View > Reset
    /// layout does. Which frames are shown does not change.
    pub fn reset_layout(&mut self) {
        self.layout = layout::default_tree();
        self.fit_layout = true;
    }

    /// Put every window back where STAMP first opens it, as Preferences >
    /// Restore window position defaults does: the frames around the plot
    /// (as Reset layout does) and the floating windows (Preferences,
    /// Chat activity and the like). Which frames are shown does not
    /// change.
    pub fn restore_window_positions(&mut self, ctx: &egui::Context) {
        self.reset_layout();
        ctx.memory_mut(|m| m.reset_areas());
    }

    /// The frames around the plot, where the user has put them.
    fn frames(&mut self, ui: &mut egui::Ui) {
        // The tree is taken out while it is drawn, so that the frames can
        // change the window.
        let mut tree = std::mem::replace(
            &mut self.layout,
            egui_tiles::Tree::empty(egui::Id::unique("stamp-layout")),
        );
        if !layout::is_complete(&tree) {
            tree = layout::default_tree();
            self.fit_layout = true;
        }
        // At start, frames shown by default are not brought to the front as
        // if just opened; the Metadata table is in front of its tabs.
        let started = std::mem::replace(&mut self.layout_started, true);
        layout::sync_visibility(&mut tree, started, |frame| self.frame_shown(frame));
        if !started
            && std::mem::replace(&mut self.metadata_to_front, true)
            && self.frame_shown(Frame::Metadata)
        {
            layout::bring_to_front(&mut tree, Frame::Metadata);
        }
        if let Some(frame) = self.front_wanted.take() {
            layout::bring_to_front(&mut tree, frame);
        }
        if std::mem::take(&mut self.fit_layout) {
            let width = analysis_buttons_width(ui.ctx());
            layout::set_frame_width(&mut tree, Frame::Statistics, width, ui.available_width());
        }
        let plot_tabs = layout::plot_tabs(&tree);
        // The frame being dragged by its tab, if one is: dropped at an edge,
        // it is given the room its preview showed.
        let dragged = tree.dragged_id(ui.ctx());
        if let Some(dragged) = dragged {
            layout::unsmooth_drop_preview(ui.ctx(), dragged);
        }
        // A terminal has the keyboard only if it is drawn and says so.
        self.assistant.forget_focus();
        let mut draw = |frame: Frame, ui: &mut egui::Ui| self.frame_ui(frame, ui);
        let mut behavior = layout::Behavior::new(&mut draw, plot_tabs);
        tree.ui(&mut behavior, ui);
        if let (Some(dragged), true) = (dragged, behavior.dropped) {
            if behavior.edge_preview.get() {
                layout::give_dropped_share(&mut tree, dragged);
            }
        }
        let closed = std::mem::take(&mut behavior.closed);
        self.layout = tree;
        for frame in closed {
            self.show_frame(frame, false);
        }
    }

    /// Draw one frame's contents.
    fn frame_ui(&mut self, frame: Frame, ui: &mut egui::Ui) {
        let padded = egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(FRAME_MARGIN.0, FRAME_MARGIN.1));
        match frame {
            Frame::Plot => self.plot_panel(ui),
            // Scrolled sideways too: in a narrow frame the controls were cut
            // off at its edge (W-7).
            Frame::Profile => {
                padded.show(ui, |ui| {
                    let room = ui.available_size();
                    crate::scroll_bars::show_both(ui, "profile", room, None, |ui| {
                        self.profile_panel(ui)
                    });
                });
            }
            Frame::Statistics => {
                padded.show(ui, |ui| {
                    // "Restore defaults" stays in view below the settings,
                    // as in the Plot panel.
                    let room = egui::vec2(
                        ui.available_width(),
                        (ui.available_height() - 40.0).max(80.0),
                    );
                    crate::scroll_bars::show_both(ui, "statistics", room, None, |ui| {
                        self.statistics_panel(ui)
                    });
                    self.statistics_restore_button(ui);
                });
            }
            Frame::Features => {
                padded.show(ui, |ui| self.feature_panel(ui));
            }
            Frame::Metadata => {
                padded.show(ui, |ui| self.metadata_panel(ui));
            }
            Frame::Results => {
                padded.show(ui, |ui| self.results_table_ui(ui));
            }
            Frame::ProfileTable => {
                padded.show(ui, |ui| self.profile_table_panel(ui));
            }
            Frame::Community => {
                padded.show(ui, |ui| self.community_table_panel(ui));
            }
            Frame::Ancom => {
                padded.show(ui, |ui| self.ancom_table_panel(ui));
            }
            Frame::ConfigurePlot => {
                padded.show(ui, |ui| self.plot_config_ui(ui));
            }
            Frame::OpenCode | Frame::ClaudeCode | Frame::Antigravity => {
                if let Some(agent) = assistant::window::agent_of(frame) {
                    assistant::window::panel(self, ui, agent);
                }
            }
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // A menu item with an icon and, where it has one, its shortcut.
        let item = |icon: &str, text: &str, shortcut: Option<&egui::KeyboardShortcut>| {
            let button = egui::Button::new(icons::label(icon, text));
            match shortcut {
                Some(shortcut) => button.shortcut_text(ctx.format_shortcut(shortcut)),
                None => button,
            }
        };
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                let loaded = self.session.tree.is_some();
                let load = item(
                    icons::FILE,
                    "Load profile file...",
                    Some(&shortcut::LOAD_PROFILE),
                );
                if ui.add(load).clicked() {
                    self.platform.request(Request::OpenProfile, &ctx);
                }
                let directory = item(icons::FOLDER_OPEN, "Load profile directory...", None);
                let directory = ui.add(directory).on_hover_text(
                    "Load a directory of profiles written by SingleM, Sandpiper, mOTUs, \
                     MetaPhlAn, Kraken, Bracken, HUMAnN or PICRUSt2, or function tables exported \
                     from IMG/M, such as one per sample. Other files in it are skipped.",
                );
                if directory.clicked() {
                    self.platform.request(Request::OpenProfileDirectory, &ctx);
                }
                let metadata = item(
                    icons::TAG,
                    "Load metadata...",
                    Some(&shortcut::LOAD_METADATA),
                );
                if ui.add_enabled(loaded, metadata).clicked() {
                    self.platform.request(Request::OpenMetadata, &ctx);
                }
                ui.menu_button(icons::label(icons::FLASK, "Open example data"), |ui| {
                    for example in Example::ALL {
                        let entry = ui
                            .button(example.name())
                            .on_hover_text(example.description());
                        if entry.clicked() {
                            self.load_example_data(example);
                        }
                    }
                });
                ui.separator();
                let load_session = item(
                    icons::FOLDER_OPEN,
                    "Load session...",
                    Some(&shortcut::LOAD_SESSION),
                );
                let load_session = ui.add(load_session).on_hover_text(
                    "Open a STAMP session file (.stm): its data, with the analysis, the \
                     plot and the window as they were when it was saved",
                );
                if load_session.clicked() {
                    self.platform.request(Request::OpenSession, &ctx);
                }
                let save_session = item(
                    icons::FLOPPY_DISK,
                    "Save session...",
                    Some(&shortcut::SAVE_SESSION),
                );
                let save_session = ui.add_enabled(loaded, save_session).on_hover_text(
                    "Save the data, the analysis, the plot and the arrangement of the \
                         window in one STAMP session file (.stm)",
                );
                if save_session.clicked() {
                    self.save_session(&ctx);
                }
                ui.separator();
                ui.add_enabled_ui(loaded, |ui| {
                    ui.menu_button(icons::label(icons::FLOPPY_DISK, "Save plot as"), |ui| {
                        let png = item(icons::FILE_PNG, "PNG image", None);
                        if ui.add(png).clicked() {
                            // The resolution is asked for first.
                            self.png_dpi = Some(platform::DEFAULT_DPI);
                        }
                        for (icon, label, extension) in [
                            (icons::FILE_SVG, "SVG image", "svg"),
                            (icons::FILE_PDF, "PDF document", "pdf"),
                        ] {
                            if !ui.add(item(icon, label, None)).clicked() {
                                continue;
                            }
                            let name = self.plot_file_name(extension);
                            if let Err(message) =
                                save_vector_plot(&self.platform, &self.figure, &name, &ctx)
                            {
                                self.notice = Some(message);
                            }
                        }
                    });
                });
                let save_table = item(icons::DOWNLOAD, "Save results table...", None);
                if ui
                    .add_enabled(!self.table_rows().is_empty(), save_table)
                    .clicked()
                {
                    self.download_table(&ctx);
                }
                ui.separator();
                let exit = item(icons::SIGN_OUT, "Exit", Some(&shortcut::EXIT));
                if ui.add(exit).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edit", |ui| {
                let undo = item(
                    icons::ARROW_COUNTER_CLOCKWISE,
                    "Undo",
                    Some(&shortcut::UNDO),
                );
                if ui
                    .add_enabled(self.can_undo(), undo)
                    .on_hover_text(
                        "Put the analysis and the plot back as they were before the last change",
                    )
                    .clicked()
                {
                    self.undo();
                }
                let redo = item(icons::ARROW_CLOCKWISE, "Redo", Some(&shortcut::REDO));
                if ui
                    .add_enabled(self.can_redo(), redo)
                    .on_hover_text("Make the change last undone again")
                    .clicked()
                {
                    self.redo();
                }
                ui.separator();
                let image = ui
                    .add_enabled(
                        self.session.tree.is_some(),
                        egui::Button::new(icons::label(icons::IMAGE, "Copy image")),
                    )
                    .on_hover_text("Copy the plot as an image")
                    .on_disabled_hover_text("Load a profile first");
                if image.clicked() {
                    self.copy_plot_image(&ctx);
                }
                let name = ui
                    .add_enabled(
                        self.session.selected_feature.is_some(),
                        egui::Button::new(icons::label(icons::TAG, "Copy feature name")),
                    )
                    .on_hover_text("Copy the name of the selected feature")
                    .on_disabled_hover_text("Select a feature first");
                if name.clicked() {
                    self.copy_feature_name(&ctx);
                }
                let statistics = ui
                    .add_enabled(
                        self.feature_statistics().is_some(),
                        egui::Button::new(icons::label(icons::COPY, "Copy feature statistics")),
                    )
                    .on_hover_text(
                        "Copy the row of the results table for the selected feature, without \
                         the columns of each sample, to paste into a spreadsheet or a document",
                    )
                    .on_disabled_hover_text("Select a feature that has results first");
                if statistics.clicked() {
                    self.copy_feature_statistics(&ctx);
                }
            });
            ui.menu_button("View", |ui| {
                // A frame that is shown has its item drawn as selected.
                let mut toggle =
                    |ui: &mut egui::Ui,
                     frame: Frame,
                     icon: &str,
                     shortcut: Option<&egui::KeyboardShortcut>| {
                        let shown = self.frame_shown(frame);
                        if ui
                            .add(item(icon, frame.title(), shortcut).selected(shown))
                            .clicked()
                        {
                            self.toggle_frame(frame);
                        }
                    };
                toggle(ui, Frame::Profile, icons::SIDEBAR, Some(&shortcut::GROUPS));
                toggle(
                    ui,
                    Frame::Statistics,
                    icons::SLIDERS,
                    Some(&shortcut::STATISTICS),
                );
                toggle(
                    ui,
                    Frame::ConfigurePlot,
                    icons::PAINT_BRUSH,
                    Some(&shortcut::CONFIGURE_PLOT),
                );
                // The frames of settings above, those of data below.
                ui.separator();
                toggle(ui, Frame::Features, icons::LIST, Some(&shortcut::FEATURES));
                toggle(ui, Frame::Metadata, icons::ROWS, Some(&shortcut::METADATA));
                toggle(
                    ui,
                    Frame::ProfileTable,
                    icons::GRID_FOUR,
                    Some(&shortcut::PROFILE_TABLE),
                );
                // The tables of results, together and with one icon.
                toggle(ui, Frame::Results, icons::TABLE, Some(&shortcut::RESULTS));
                toggle(
                    ui,
                    Frame::Community,
                    icons::TABLE,
                    Some(&shortcut::COMMUNITY),
                );
                toggle(ui, Frame::Ancom, icons::TABLE, Some(&shortcut::ANCOM));
                ui.separator();
                let window = item(
                    icons::WINDOW_OUT,
                    "Send plot to window",
                    Some(&shortcut::PLOT_WINDOW),
                );
                if ui
                    .add_enabled(self.session.tree.is_some(), window)
                    .clicked()
                {
                    self.send_plot_to_window();
                }
            });
            ui.menu_button("Settings", |ui| {
                let preferences = item(icons::GEAR, "Preferences...", Some(&shortcut::PREFERENCES));
                if ui.add(preferences).clicked() {
                    self.show_preferences = true;
                }
            });
            ui.menu_button("Assistant", |ui| assistant::window::menu(self, ui));
            ui.menu_button("Help", |ui| {
                let documentation = ui
                    .add(item(
                        icons::BOOK_OPEN,
                        "Documentation",
                        Some(&shortcut::DOCUMENTATION),
                    ))
                    .on_hover_text(DOCUMENTATION_URL);
                if documentation.clicked() {
                    self.open_documentation(&ctx);
                }
                let forum = ui
                    .add(item(icons::CHATS, "Forum", Some(&shortcut::FORUM)))
                    .on_hover_text(FORUM_URL);
                if forum.clicked() {
                    self.open_forum(&ctx);
                }
                ui.separator();
                if ui.add(item(icons::INFO, "About STAMP", None)).clicked() {
                    self.show_about = true;
                }
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            assistant::window::status(self, ui);
            if let Some(label) = self.loading().map(str::to_string) {
                ui.add(egui::Spinner::new());
                ui.label(format!("{label}..."));
                if ui.small_button("Cancel").clicked() {
                    self.cancel_loading();
                }
                ui.separator();
            }
            if self.session.tree.is_none() {
                ui.label("No profile loaded");
                return;
            }
            ui.label(self.status_summary());
            if let Some(progress) = self.session.progress(self.mode) {
                ui.separator();
                ui.add(
                    egui::ProgressBar::new(progress)
                        .desired_width(160.0)
                        .text("Running test..."),
                );
                if ui.small_button("Cancel").clicked() {
                    self.session.cancel(self.mode);
                }
            }
            if let Some((stage, counts)) = self.session.ancom_progress(self.mode) {
                ui.separator();
                let text = format!("ANCOM: {}", progress_text(&stage, counts));
                let bar = match counts {
                    (done, total) if total > 0 => {
                        egui::ProgressBar::new(done.min(total) as f32 / total as f32)
                    }
                    _ => egui::ProgressBar::new(0.0).animate(true),
                };
                ui.add(bar.desired_width(260.0).text(text));
                if ui.small_button("Cancel").clicked() {
                    self.session.cancel_ancom(self.mode);
                }
            }
            if let Some((stage, counts)) = self.session.community_progress(self.mode) {
                ui.separator();
                let text = format!("Community: {}", progress_text(&stage, counts));
                let bar = match counts {
                    (done, total) if total > 0 => {
                        egui::ProgressBar::new(done.min(total) as f32 / total as f32)
                    }
                    _ => egui::ProgressBar::new(0.0).animate(true),
                };
                ui.add(bar.desired_width(260.0).text(text));
                if ui.small_button("Cancel").clicked() {
                    self.session.cancel_community(self.mode);
                }
            }
            let shown = self.plot_progress_shown(ui.input(|i| i.time));
            if let Some((stage, fraction)) = self.plot_progress().filter(|_| shown) {
                ui.separator();
                let text = format!("Plot: {}", progress_text(&stage, self.plot_job_counts()));
                let bar = match fraction {
                    Some(fraction) => egui::ProgressBar::new(fraction),
                    None => egui::ProgressBar::new(0.0).animate(true),
                };
                ui.add(bar.desired_width(260.0).text(text));
                if ui.small_button("Cancel").clicked() {
                    self.cancel_plot();
                }
            }
            if let Some(error) = self.session.error(self.mode) {
                ui.separator();
                ui.colored_label(Color32::from_rgb(170, 0, 0), error);
            }
        });
    }

    fn profile_panel(&mut self, ui: &mut egui::Ui) {
        section(ui, "Profile", |ui| {
            self.profile_section(ui);
            if self.session.tree.is_some() {
                ui.add_space(2.0);
                if ui
                    .button(icons::label(icons::GRID_FOUR, "Profile table"))
                    .on_hover_text("Every feature with its count or proportion in each sample")
                    .clicked()
                {
                    self.open_frame(Frame::ProfileTable);
                }
            }
        });
        section(ui, "Groups", |ui| {
            self.groups_section(ui);
            if self.session.metadata.is_some() {
                ui.add_space(2.0);
                if ui
                    .button(icons::label(icons::ROWS, "Metadata table"))
                    .on_hover_text("Every sample with its metadata; switch samples on or off there")
                    .clicked()
                {
                    self.open_frame(Frame::Metadata);
                }
            }
        });
    }

    fn profile_section(&mut self, ui: &mut egui::Ui) {
        let Some(tree) = self.session.tree.clone() else {
            ui.label("Use File > Load profile file or Load profile directory to open a profile.");
            return;
        };
        ui.label(format!(
            "{} samples, {} levels",
            tree.num_samples(),
            tree.hierarchy_headings().len()
        ));
        ui.add_space(6.0);

        let headings = tree.hierarchy_headings();
        let mut changed = false;
        egui::Grid::new("profile-grid")
            .num_columns(2)
            .show(ui, |ui| {
                let depth = headings
                    .iter()
                    .position(|h| *h == self.session.profile_level)
                    .unwrap_or(0);
                let mut parents: Vec<(Option<String>, String)> =
                    vec![(None, "Entire sample".to_string())];
                parents.extend(
                    headings[..depth]
                        .iter()
                        .map(|h| (Some(h.clone()), h.clone())),
                );
                // The parent must stay above the profile level.
                if !parents
                    .iter()
                    .any(|(value, _)| *value == self.session.parent_level)
                {
                    self.session.parent_level = None;
                    changed = true;
                }
                changed |= row(ui, "Parent level:", |ui| {
                    choose(ui, "parent-level", &mut self.session.parent_level, &parents)
                });
                changed |= row(ui, "Profile level:", |ui| {
                    choose(
                        ui,
                        "profile-level",
                        &mut self.session.profile_level,
                        &strings(headings),
                    )
                });
                changed |= row(ui, "Unclassified:", |ui| {
                    choose(
                        ui,
                        "unclassified",
                        &mut self.session.unclassified,
                        &named(&Unclassified::ALL, Unclassified::name),
                    )
                });
            });
        if changed {
            // Features chosen by hand belong to one profile level.
            self.selections = Default::default();
            self.select_dialog = None;
            self.apply_filters();
            self.session.invalidate_all();
        }
    }

    /// The palette the groups take their colors from. Once a group's
    /// color is chosen by hand it shows Custom, which cannot be chosen
    /// from the list itself.
    fn group_palette_row(&mut self, ui: &mut egui::Ui) {
        use stamp_plot::axes::GroupPalette;
        let mut options: Vec<(Option<GroupPalette>, String)> = GroupPalette::ALL
            .iter()
            .map(|p| (Some(*p), p.label()))
            .collect();
        options.push((None, "Custom".to_string()));
        let mut current = self.session.group_palette();
        let custom = current.is_none();
        ui.horizontal(|ui| {
            ui.label("Palette:");
            if choose_allowed(
                ui,
                "group-palette",
                &mut current,
                &options,
                |p| p.is_some() || custom,
                "Click the color of a group to choose it",
            ) {
                if let Some(palette) = current {
                    self.session.set_group_palette(palette);
                }
            }
        });
    }

    fn groups_section(&mut self, ui: &mut egui::Ui) {
        let Some(metadata) = &self.session.metadata else {
            ui.label("Use File > Load metadata to define groups of samples.");
            return;
        };
        let fields = strings(alphabetical(metadata.fields()));
        let mut field = self.session.group_field.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label("Group field:");
            if choose(ui, "group-field", &mut field, &fields) {
                self.session.set_group_field(&field);
            }
        });
        if self.session.group_field.is_some() {
            self.group_palette_row(ui);
        }
        self.sample_filter_section(ui);
        let Some(groups) = self.session.grouping() else {
            return;
        };
        let names: Vec<String> = groups.names().map(str::to_string).collect();
        // The rows of the list, and the row whose handle is being dragged
        // (and whether it was let go this frame).
        let mut rows: Vec<egui::Rect> = Vec::with_capacity(names.len());
        let mut dragged: Option<usize> = None;
        let mut dropped = false;
        for (index, name) in names.iter().enumerate() {
            let size = groups.samples(name).map_or(0, <[String]>::len);
            let position = self
                .session
                .multi
                .active_groups
                .iter()
                .position(|g| g == name);
            let row = ui.horizontal(|ui| {
                // A handle to drag the group to another place in the list.
                if names.len() > 1 {
                    let grip = RichText::new(icons::DOTS_SIX_VERTICAL).weak();
                    let handle = ui
                        .add(
                            egui::Label::new(grip)
                                .selectable(false)
                                .sense(egui::Sense::drag()),
                        )
                        .on_hover_cursor(egui::CursorIcon::Grab)
                        .on_hover_text(
                            "Drag to change the order of the groups. A group has the color and \
                             the marker shape of its place in the list.",
                        );
                    if handle.dragged() || handle.drag_stopped() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        dragged = Some(index);
                        dropped = handle.drag_stopped();
                    }
                }
                // The swatch opens a color picker for the group. A group
                // has the palette's color for its place in the list,
                // unless one has been chosen for it.
                let color = self.session.group_color_at(name, index);
                let mut rgb = [color.r, color.g, color.b];
                let picker = ui
                    .color_edit_button_srgb(&mut rgb)
                    .on_hover_text("Change the color of this group");
                if picker.changed() {
                    self.session
                        .set_group_color(name, stamp_plot::Color::rgb(rgb[0], rgb[1], rgb[2]));
                }
                // Ticked while any of its samples is switched on; unticking
                // switches them all off, as the metadata table would.
                let mut active = position.is_some();
                let checkbox = egui::Checkbox::new(&mut active, format!("{name} ({size})"));
                let response = ui
                    .add(checkbox)
                    // The list of members is only made when it is shown.
                    .on_hover_ui(|ui| {
                        let members = self.session.group_members(name);
                        ui.label(members.join("\n"));
                    });
                if response.changed() {
                    self.session.set_group_ticked(name, active);
                }
            });
            rows.push(row.response.rect);
        }
        // While a group is dragged, a line shows where it would go: before
        // the first row whose middle is below the pointer.
        let pointer = ui.ctx().pointer_interact_pos();
        if let (Some(from), Some(pointer)) = (dragged, pointer) {
            let slot = rows.iter().filter(|r| r.center().y < pointer.y).count();
            let y = match slot {
                0 => rows[0].top(),
                s if s == rows.len() => rows[s - 1].bottom(),
                s => (rows[s - 1].bottom() + rows[s].top()) / 2.0,
            };
            let left = rows[from].left();
            let right = rows.iter().map(|r| r.right()).fold(left + 120.0, f32::max);
            let visuals = ui.visuals();
            ui.painter().rect_filled(
                rows[from],
                2.0,
                visuals.selection.bg_fill.gamma_multiply(0.35),
            );
            ui.painter().hline(
                left..=right,
                y,
                egui::Stroke::new(2.0, visuals.selection.stroke.color),
            );
            if dropped {
                // The place it takes once it has left its own.
                let to = if slot > from { slot - 1 } else { slot };
                if to != from {
                    self.session.move_group(&names[from], to);
                }
            }
        }
    }

    /// Move a group to `position` (from zero) in the list of groups, as
    /// dragging its handle there does.
    pub fn move_group(&mut self, group: &str, position: usize) {
        self.session.move_group(group, position);
    }

    /// The Sample filter: a metadata field and the values whose samples
    /// every analysis and plot uses.
    fn sample_filter_section(&mut self, ui: &mut egui::Ui) {
        let Some(metadata) = &self.session.metadata else {
            return;
        };
        let current = self.session.sample_filter();
        let mut options = vec![(None, "None".to_string())];
        options.extend(
            alphabetical(metadata.fields())
                .into_iter()
                .map(|f| (Some(f.clone()), f.clone())),
        );
        // Each value of the chosen field with its number of samples.
        let values: Vec<(String, usize)> = current
            .as_ref()
            .map(|(field, _)| {
                metadata
                    .unique_values(field)
                    .into_iter()
                    .map(|value| {
                        let count = metadata
                            .samples()
                            .iter()
                            .filter(|s| metadata.value(s, field) == Some(value))
                            .count();
                        (value.to_string(), count)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let (kept, total) = (metadata.num_selected(), metadata.samples().len());

        let mut field = current.as_ref().map(|(f, _)| f.clone());
        let mut change: Option<Option<(String, Vec<String>)>> = None;
        ui.horizontal(|ui| {
            ui.label("Sample filter:").on_hover_text(
                "Use only the samples with the values ticked below in every analysis and plot",
            );
            if choose(ui, "sample-filter-field", &mut field, &options) {
                // A new field starts with every value ticked.
                change = Some(field.clone().map(|f| {
                    let all = self.session.metadata.as_ref().map_or(Vec::new(), |m| {
                        m.unique_values(&f)
                            .into_iter()
                            .map(str::to_string)
                            .collect()
                    });
                    (f, all)
                }));
            }
        });
        if let Some((field, chosen)) = &current {
            ui.indent("sample-filter-values", |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("sample-filter-values")
                    .max_height(140.0)
                    .show(ui, |ui| {
                        for (value, count) in &values {
                            let mut on = chosen.contains(value);
                            let label = if value.trim().is_empty() {
                                "(empty)"
                            } else {
                                value.as_str()
                            };
                            if ui.checkbox(&mut on, format!("{label} ({count})")).changed() {
                                let mut next: Vec<String> = values
                                    .iter()
                                    .map(|(v, _)| v)
                                    .filter(|v| if *v == value { on } else { chosen.contains(v) })
                                    .cloned()
                                    .collect();
                                next.dedup();
                                change = Some(Some((field.clone(), next)));
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.small_button("All").clicked() {
                        let all = values.iter().map(|(v, _)| v.clone()).collect();
                        change = Some(Some((field.clone(), all)));
                    }
                    if ui.small_button("None").clicked() {
                        change = Some(Some((field.clone(), Vec::new())));
                    }
                    ui.label(format!("{kept} of {total} samples kept"));
                });
            });
            ui.separator();
        }
        if let Some(filter) = change {
            self.set_sample_filter(filter.as_ref().map(|(f, v)| (f.as_str(), v.as_slice())));
        }
    }

    /// Keep only the samples whose value of a metadata field is one of
    /// `values`, as the Sample filter does; `None` keeps every sample.
    pub fn set_sample_filter(&mut self, filter: Option<(&str, &[String])>) {
        if let Err(message) = self.session.set_sample_filter(filter) {
            self.notice = Some(message);
        }
        self.view_dirty = true;
    }

    fn statistics_panel(&mut self, ui: &mut egui::Ui) {
        // The kind of analysis decides what the sections below contain.
        ui.horizontal_wrapped(|ui| {
            for mode in Mode::ALL {
                let tab = ui.selectable_label(self.mode == mode, mode.name());
                if tab.clicked() && self.mode != mode {
                    self.set_mode(mode);
                }
            }
        });
        ui.separator();
        // What is compared, and how the samples relate: shared by the tests
        // of the features and the community tests below.
        let has_design = match self.mode {
            Mode::TwoSamples => self.session.tree.is_some(),
            _ => self.session.metadata.is_some(),
        };
        if has_design {
            section(ui, "Design", |ui| self.design_section(ui));
        }
        section(ui, "Feature statistics", |ui| {
            self.statistics_section(ui);
            // Which features are kept, in a part of its own that folds
            // away: the filters act on the results of the tests above.
            ui.add_space(4.0);
            sub_panel(ui, "feature-filters", "Filters", |ui| {
                self.filtering_section(ui)
            });
            if self.session.tree.is_some() {
                ui.add_space(2.0);
                if ui
                    .button(icons::label(icons::TABLE, "Results table"))
                    .on_hover_text("Every feature with its statistics")
                    .clicked()
                {
                    self.open_frame(Frame::Results);
                }
            }
        });
        // Two samples are not groups of communities: nothing to test.
        if self.mode != Mode::TwoSamples {
            section(ui, "Community statistics", |ui| self.community_section(ui));
        }
    }

    /// The Statistics frame's "Restore defaults", below its scrolled
    /// settings: the settings of the analysis shown go back to those STAMP
    /// starts with.
    fn statistics_restore_button(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let shared = if self.mode == Mode::TwoSamples {
            ""
        } else {
            ". The settings of the community statistics are shared by the analyses of \
             groups and the correlation, so they go back for those too"
        };
        if ui
            .button("Restore defaults")
            .on_hover_text(format!(
                "Put the test, its options and the filters of the {} analysis back as \
                 STAMP first has them; what is compared (the {}) stays as it is{shared}",
                self.mode.name().to_lowercase(),
                if self.mode == Mode::TwoSamples {
                    "two samples"
                } else {
                    "groups or field, pairing and fields adjusted for"
                },
            ))
            .clicked()
        {
            self.restore_statistics_defaults();
        }
    }

    /// Whether ANCOM is to be kept up to date for the current analysis: its
    /// plot is the plot shown, or its table is the tab in front. It tests
    /// the log ratio of every pair of features, which takes a while for
    /// thousands of features, so it is not run for results nobody is
    /// looking at.
    fn ancom_wanted(&self) -> bool {
        matches!(self.mode, Mode::TwoGroups | Mode::MultipleGroups)
            && (self.plot_kind() == PlotKind::Ancom
                || (self.show_ancom_table && layout::is_in_front(&self.layout, Frame::Ancom)))
    }

    /// Have ANCOM run for the current analysis, by showing its table in
    /// front: it runs while its table or its plot is shown.
    pub fn request_ancom(&mut self) {
        self.open_frame(Frame::Ancom);
    }

    /// The two settings of ANCOM, which is a test of every feature of its
    /// own (the test, correction, filters, pairing and "Adjust for" of the
    /// Statistics frame do not apply to it): the test of the log ratios
    /// and its significance level. They are beside its results, in the
    /// ANCOM table and in the options of the ANCOM plot; `place` tells the
    /// two apart. A change runs ANCOM again; the level is taken when its
    /// box is let go, not at every step of a drag.
    fn ancom_settings(&mut self, ui: &mut egui::Ui, place: &str, grid: bool) {
        let mode = self.mode;
        let mut settings = self.session.ancom;
        // Only the tests that suit a log ratio are offered; a test kept
        // from an earlier version that is not among them gives way.
        if !stamp_core::stats::ancom::TESTS.contains(&settings.test) {
            settings.test = MultiGroupTest::Anova;
        }
        // In a grid (the Plot panel), labels are right-aligned in their
        // column, as in the plot's own groups.
        let label = |ui: &mut egui::Ui, text: &str, hover: &str| {
            if grid {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(text).on_hover_text(hover);
                });
            } else {
                ui.label(text).on_hover_text(hover);
            }
        };
        label(
            ui,
            "Test of log-ratios:",
            "The test applied to the log-ratio of every pair of features. ANCOM gives no \
             p-value of its own: W counts the ratios of a feature that differ",
        );
        let tests = named(&stamp_core::stats::ancom::TESTS, MultiGroupTest::name);
        choose(
            ui,
            &format!("ancom-test-{place}"),
            &mut settings.test,
            &tests,
        );
        if grid {
            ui.end_row();
        }
        label(
            ui,
            "Test features in at least:",
            "Only the features present (not zero) in at least this percentage of the \
             samples are tested, as ANCOMBC's prv_cut (10% by default) leaves out the rest. \
             ANCOM tests every pair of features, so rare features make it slow and add \
             little; 0% tests every feature",
        );
        let pending = egui::Id::unique(("ancom-present", place));
        let mut present = ui
            .data(|d| d.get_temp::<f64>(pending))
            .unwrap_or(settings.min_prevalence);
        let response = ui.add(
            egui::DragValue::new(&mut present)
                .speed(0.5)
                .range(0.0..=100.0)
                .suffix("% of samples"),
        );
        if response.dragged() || response.has_focus() {
            ui.data_mut(|d| d.insert_temp(pending, present));
        } else {
            ui.data_mut(|d| d.remove::<f64>(pending));
            settings.min_prevalence = present;
        }
        if grid {
            ui.end_row();
        }
        label(
            ui,
            "Significance level:",
            "The level of each of those tests, after the Holm-Bonferroni correction of each \
             feature's tests",
        );
        // One for each place the settings are shown: the other copy, not
        // being dragged, would otherwise take the value at every step.
        let pending = egui::Id::unique(("ancom-level", place));
        let mut level = ui
            .data(|d| d.get_temp::<f64>(pending))
            .unwrap_or(settings.alpha);
        let response = ui.add(
            egui::DragValue::new(&mut level)
                .speed(0.001)
                .range(0.0001..=0.5),
        );
        if response.dragged() || response.has_focus() {
            ui.data_mut(|d| d.insert_temp(pending, level));
        } else {
            ui.data_mut(|d| d.remove::<f64>(pending));
            settings.alpha = level;
        }
        if grid {
            ui.end_row();
        }
        label(
            ui,
            "Different when W is above:",
            "A feature is called different when its W, the number of other features whose \
             log-ratio with it differs, is above this share of the other features, as in \
             ANCOM 2.1 and the ANCOMBC package (whose usual choice is 70%). The empirical \
             cut-off is scikit-bio's, which QIIME 2 uses. Changing it does not test the \
             log-ratios again",
        );
        let detections = named(
            &stamp_core::stats::ancom::Detection::ALL,
            stamp_core::stats::ancom::Detection::name,
        );
        choose(
            ui,
            &format!("ancom-detection-{place}"),
            &mut settings.detection,
            &detections,
        );
        if grid {
            ui.end_row();
        }
        if settings != self.session.ancom {
            self.session.ancom = settings;
            self.view_dirty = true;
        }
        if self.session.ancom_outcome(mode).is_some_and(|o| {
            o.as_ref()
                .is_err_and(|m| m == crate::session::ANCOM_CANCELLED)
        }) {
            // In a grid the button goes in the column of the controls.
            if grid {
                ui.label("");
            }
            if ui.button("Run again").clicked() {
                self.session.rerun_ancom(mode);
            }
            if grid {
                ui.end_row();
            }
        }
    }

    /// The ANCOM table of the current analysis, if ANCOM has results: every
    /// feature with its W, whether it is called different, and its effect.
    pub fn ancom_table(&self) -> Option<Table> {
        let result = self.session.ancom_outcome(self.mode)?.as_ref().ok()?;
        let (profile, groups) = match self.mode {
            Mode::TwoGroups => (&self.session.groups.output.as_ref()?.0.profile, 2),
            Mode::MultipleGroups => {
                let (profile, _) = self.session.multi.output.as_ref()?;
                (&profile.profile, profile.group_names.len())
            }
            _ => return None,
        };
        (profile.features().len() == result.features)
            .then(|| stamp_core::stats::table::ancom_table(profile, result, groups))
    }

    /// What the ANCOM table says while it has no table: running only while
    /// ANCOM runs; otherwise why it has no outcome.
    pub fn ancom_status(&self) -> String {
        let mode = self.mode;
        if self.session.ancom_progress(mode).is_some() {
            return plots::COMPUTING_ANCOM.to_string();
        }
        if let Some(Err(message)) = self.session.ancom_outcome(mode) {
            return message.clone();
        }
        if let Some(message) = self.empty_table_message() {
            return message;
        }
        if self.session.ancom_settled(mode) {
            ANCOM_NEEDS_RESULTS.to_string()
        } else {
            // About to start, with the results of the analysis.
            plots::COMPUTING_ANCOM.to_string()
        }
    }

    /// The ANCOM table: every feature, most different first.
    fn ancom_table_panel(&mut self, ui: &mut egui::Ui) {
        use egui_extras::{Column, TableBuilder};
        ui.add_space(2.0);
        let mode = self.mode;
        if !matches!(mode, Mode::TwoGroups | Mode::MultipleGroups) {
            ui.label("ANCOM compares groups of samples: choose Two groups or Multiple groups.");
            return;
        }
        let Some(table) = self.ancom_table() else {
            // The settings are offered while it runs, and after it was
            // cancelled, when "Run again" is beside them.
            let status = self.ancom_status();
            ui.horizontal_wrapped(|ui| self.ancom_settings(ui, "table", false));
            ui.label(status);
            return;
        };
        let summary = self
            .session
            .ancom_outcome(mode)
            .and_then(|outcome| outcome.as_ref().ok())
            .map(|result| ancom_summary_line(result))
            .unwrap_or_default();
        // The settings, then the result on a line of its own.
        ui.horizontal_wrapped(|ui| self.ancom_settings(ui, "table", false));
        ui.horizontal_wrapped(|ui| {
            ui.label(summary);
            ui.separator();
            if ui
                .button(icons::label(icons::DOWNLOAD, "Download"))
                .on_hover_text("Save the table as tab-separated text")
                .clicked()
            {
                self.platform.request(
                    Request::Save {
                        name: "ancom.tsv".to_string(),
                        bytes: table.to_tsv().into_bytes(),
                    },
                    ui.ctx(),
                );
            }
        });
        ui.separator();
        let mut sort = self.ancom_sort;
        let order = sort.order(table.rows.len(), |row, column| {
            table.rows[row].get(column).map_or("", String::as_str)
        });
        let selected = self.session.selected_feature.clone();
        let chosen: std::collections::HashSet<String> =
            self.selected_features().into_iter().collect();
        let feature_column = table.headings.len().saturating_sub(4);
        let mut select: Option<(String, egui::Modifiers)> = None;
        // A feature selected elsewhere is brought into view once.
        let current = selected.as_deref().and_then(|feature| {
            order.iter().position(|&row| {
                table.rows[row].get(feature_column).map(String::as_str) == Some(feature)
            })
        });
        let shown = current.filter(|_| self.scroll_wanted(ANCOM_TABLE, current.is_some()));
        crate::wide_table::show(ui, "ancom-table", |ui, offset| {
            let mut builder = TableBuilder::new(ui)
                .id_salt(("ancom-table", self.table_epoch))
                .striped(true)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            if let Some(offset) = offset {
                builder = builder.vertical_scroll_offset(offset);
            }
            if let Some(row) = shown {
                builder = builder.scroll_to_row(row, Some(egui::Align::Center));
            }
            let body = builder
                .sense(egui::Sense::click())
                .columns(
                    Column::auto().at_least(90.0).clip(true).resizable(true),
                    table.headings.len(),
                )
                .header(20.0, |mut header| {
                    for (column, heading) in table.headings.iter().enumerate() {
                        header.col(|ui| sort.heading(ui, column, heading));
                    }
                })
                .body(|body| {
                    body.rows(18.0, order.len(), |mut table_row| {
                        let row = &table.rows[order[table_row.index()]];
                        let feature = row.get(feature_column).cloned().unwrap_or_default();
                        table_row.set_selected(chosen.contains(&feature));
                        for cell in row {
                            table_row.col(|ui| {
                                plain_label(ui, shorten_number(cell));
                            });
                        }
                        let response = table_row
                            .response()
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if response.clicked() {
                            let modifiers = response.ctx.input(|i| i.modifiers);
                            select = Some((feature, modifiers));
                        }
                    });
                });
            ((), body)
        });
        self.ancom_sort = sort;
        let rows = shift_order(&select, || {
            order
                .iter()
                .filter_map(|&row| table.rows[row].get(feature_column).cloned())
                .collect()
        });
        if let Some((feature, modifiers)) = select {
            self.click_feature_row(&feature, Some(ANCOM_TABLE), modifiers, &rows);
        }
    }

    /// The design of the comparison, which the tests of features and the
    /// community tests both follow: which samples belong together (paired
    /// or matched groups), and the other fields the tests are adjusted for.
    /// The two exclude each other: a paired test has no adjusted form.
    fn design_section(&mut self, ui: &mut egui::Ui) {
        let mode = self.mode;
        let covariate_fields = self.covariate_fields(mode);
        let mut pair_field = self.session.pair_field(mode).map(str::to_string);
        let pairing = match mode {
            Mode::TwoGroups => self.session.groups.pairing.clone(),
            Mode::MultipleGroups => self.session.multi.pairing.clone(),
            _ => None,
        };
        let mut adjust_for = self.session.adjust_for(mode).to_vec();
        let left_out = left_out_note(
            match mode {
                Mode::TwoGroups => self
                    .session
                    .groups
                    .output
                    .as_ref()
                    .map(|(p, _)| &p.covariates),
                Mode::MultipleGroups => self
                    .session
                    .multi
                    .output
                    .as_ref()
                    .map(|(p, _)| &p.covariates),
                Mode::Correlation => self
                    .session
                    .correlation
                    .output
                    .as_ref()
                    .map(|(p, _)| &p.covariates),
                Mode::TwoSamples => None,
            },
            &adjust_for,
        );
        let (paired, adjusting) = (pair_field.is_some(), !adjust_for.is_empty());
        let (mut pair_changed, mut adjust_changed) = (false, false);
        let mut compared_changed = false;
        egui::Grid::new("design").num_columns(2).show(ui, |ui| {
            compared_changed = self.compared_rows(ui);
            // Two samples are neither paired nor adjusted.
            if mode == Mode::TwoSamples {
                return;
            }
            if mode != Mode::Correlation {
                // Any field but the group field can say which samples belong
                // together.
                let mut fields: Vec<(Option<String>, String)> =
                    vec![(None, "Not paired".to_string())];
                fields.extend(
                    covariate_fields
                        .iter()
                        .map(|f| (Some(f.clone()), f.clone())),
                );
                ui.label("Samples paired by:").on_hover_text(PAIR_HELP);
                cell(ui, !adjusting, |ui| {
                    pair_changed = choose(ui, "design-pair-field", &mut pair_field, &fields);
                })
                .response
                .on_disabled_hover_text(
                    "A paired design cannot also be adjusted for other fields: clear \
                     \"Adjust for\" first.",
                );
                ui.end_row();
                if let Some(pairing) = pairing.filter(|_| paired) {
                    ui.label("");
                    ui.weak(pairing);
                    ui.end_row();
                }
            }
            ui.label("Adjust for:").on_hover_text(ADJUST_HELP);
            cell(ui, !paired, |ui| {
                adjust_changed =
                    adjust_for_control(ui, "design-adjust-for", &covariate_fields, &mut adjust_for);
            })
            .response
            .on_disabled_hover_text(
                "A paired design cannot also be adjusted for other fields: choose \"Not \
                 paired\" first.",
            );
            ui.end_row();
            if let Some(note) = left_out {
                ui.label("");
                ui.weak(note);
                ui.end_row();
            }
        });
        if compared_changed {
            self.session.invalidate(mode);
        }
        if pair_changed {
            self.session.set_pair_field(mode, pair_field);
            self.apply_filters();
        }
        if adjust_changed {
            self.session.set_adjust_for(mode, adjust_for);
            self.session.fit_test_to_adjustment(mode);
            self.session.invalidate(mode);
            self.apply_filters();
        }
    }

    /// The rows of the Design section that say what is compared: the two
    /// samples, the two groups, the groups ticked, or the numeric field.
    /// The tests of the features and the community tests both take these.
    /// Returns true if a choice changed.
    fn compared_rows(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        match self.mode {
            Mode::TwoSamples => {
                // Samples switched off in the metadata table are not offered.
                let metadata = self.session.metadata.as_ref();
                let mut names: Vec<String> = self
                    .session
                    .tree
                    .as_ref()
                    .map(|t| t.sample_names().to_vec())
                    .unwrap_or_default();
                // In alphabetical order, as in STAMP v2 (whose order put capitals first).
                names.sort_by(|a, b| name_order(a, b));
                let names: Vec<String> = names
                    .into_iter()
                    .filter(|name| metadata.is_none_or(|m| !m.contains(name) || m.is_active(name)))
                    .collect();
                let samples = strings(&names);
                let state = &mut self.session.samples;
                changed |= row(ui, "Sample 1:", |ui| {
                    choose(ui, "sample1", &mut state.sample1, &samples)
                });
                changed |= row(ui, "Sample 2:", |ui| {
                    choose(ui, "sample2", &mut state.sample2, &samples)
                });
            }
            Mode::TwoGroups => {
                let Some(groups) = self.session.grouping() else {
                    return false;
                };
                // Groups unticked in the group list are not offered.
                let active = &self.session.multi.active_groups;
                let names: Vec<String> = alphabetical(
                    groups
                        .names()
                        .filter(|name| active.iter().any(|a| a == name))
                        .map(str::to_string),
                );
                if names.is_empty() {
                    ui.label("Groups:");
                    ui.weak("Tick at least one group in the group list.");
                    ui.end_row();
                    return false;
                }
                let mut seconds: Vec<(Option<String>, String)> =
                    names.iter().map(|n| (Some(n.clone()), n.clone())).collect();
                seconds.push((None, stamp_core::ALL_OTHER_SAMPLES.to_string()));
                let state = &mut self.session.groups;
                changed |= row(ui, "Group 1:", |ui| {
                    choose(ui, "group1", &mut state.group1, &strings(&names))
                });
                changed |= row(ui, "Group 2:", |ui| {
                    choose(ui, "group2", &mut state.group2, &seconds)
                });
            }
            Mode::MultipleGroups => {
                // The groups are those ticked in the group list.
                let ticked = self.session.multi.active_groups.len();
                ui.label("Groups:");
                ui.weak(format!("{ticked} groups")).on_hover_text(format!(
                    "The groups ticked in the group list:\n{}",
                    self.session.multi.active_groups.join("\n")
                ));
                ui.end_row();
            }
            Mode::Correlation => {
                let fields = self.session.numeric_fields();
                if fields.is_empty() {
                    return false;
                }
                let fields: Vec<(Option<String>, String)> = alphabetical(fields)
                    .into_iter()
                    .map(|f| (Some(f.clone()), f))
                    .collect();
                let mut field = self.session.correlation.field.clone();
                let picked = row(ui, "Numeric field:", |ui| {
                    choose(ui, "correlation-field", &mut field, &fields)
                });
                if picked {
                    // Not also a field the correlation is adjusted for.
                    self.session.set_correlation_field(field);
                }
                changed |= picked;
            }
        }
        changed
    }

    /// The community analysis: its settings and the outcome of its main
    /// tests, which the Community table lists in full.
    fn community_section(&mut self, ui: &mut egui::Ui) {
        if self.session.tree.is_none() {
            ui.label("Load a profile to test whole communities.");
            return;
        }
        let mode = self.mode;
        let mut settings = self.session.community;
        let paired = self.session.pair_field(mode).is_some();
        let adjusting = !self.session.adjust_for(mode).is_empty();
        let stratified = self.session.stratifies(mode);
        // The number of groups taking part, so that the diversity tests
        // are named as the test that runs: with two groups, ANOVA is the
        // t-test.
        let groups = match mode {
            Mode::TwoGroups => 2,
            _ => self
                .session
                .community_results(mode)
                .map_or(self.session.multi.active_groups.len(), |r| r.groups.len())
                .max(2),
        };
        egui::Grid::new("community-settings")
            .num_columns(2)
            .show(ui, |ui| {
                row(ui, "Distance:", |ui| {
                    let distances = named(&Distance::ALL, Distance::name);
                    choose(ui, "community-distance", &mut settings.distance, &distances)
                });
                row(ui, "Samples:", |ui| {
                    let choices = named(&Normalisation::ALL, Normalisation::name);
                    choose(
                        ui,
                        "community-normalisation",
                        &mut settings.normalisation,
                        &choices,
                    )
                });
                row(ui, "Permutations:", |ui| {
                    ui.add(egui::DragValue::new(&mut settings.permutations).range(PERMUTATIONS))
                        .on_hover_text(format!(
                            "Permutations of each permutation test: {}",
                            permutations_range_text()
                        ))
                        .changed()
                });
                if mode == Mode::Correlation {
                    // One choice of correlation, for the features and the
                    // communities alike.
                    row(ui, "Correlation:", |ui| {
                        ui.label(self.session.correlation.analysis.method.name())
                            .on_hover_text(
                                "The Mantel test and the correlations of diversity use the \
                             correlation chosen in Feature statistics",
                            );
                        false
                    });
                } else {
                    row(ui, "Diversity test:", |ui| {
                        let tests = diversity_choices(groups, paired, adjusting, stratified);
                        if let [(_, only)] = tests.as_slice() {
                            ui.label(only.as_str())
                                .on_hover_text("The one test of this design");
                            return false;
                        }
                        // The choice that runs the same test as the one set.
                        let set = diversity_test_name(
                            settings.diversity_test,
                            groups,
                            paired,
                            adjusting,
                            stratified,
                        );
                        let mut shown = tests
                            .iter()
                            .find(|(_, listed)| listed == set)
                            .map_or(DiversityTest::Rank, |(test, _)| *test);
                        let combo = cell(ui, true, |ui| {
                            choose(ui, "community-diversity", &mut shown, &tests)
                        });
                        if mode == Mode::MultipleGroups && groups == 2 && !paired && !adjusting {
                            combo.response.on_hover_text(TWO_GROUP_DIVERSITY_HELP);
                        }
                        let changed = combo.inner;
                        if changed {
                            settings.diversity_test = shown;
                        }
                        changed
                    });
                }
            });
        if settings != self.session.community {
            self.session.community = settings;
        }
        ui.add_space(4.0);
        // The main results, in a part of their own that folds away: with
        // several fields adjusted for they run to many lines. The
        // Community table lists every test in full.
        sub_panel(ui, "community-results", "Results", |ui| {
            match self.session.community_outcome(mode) {
                None if self.session.community_progress(mode).is_some() => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new());
                        ui.label("Running the community tests...");
                    });
                }
                None => {
                    ui.label("The community tests run once the analysis has results.");
                }
                Some(Err(message)) => {
                    let message = message.clone();
                    ui.label(&message);
                    if message == crate::session::COMMUNITY_CANCELLED
                        && ui.button("Run again").clicked()
                    {
                        self.session.rerun_community(mode);
                    }
                }
                Some(Ok(results)) => {
                    let results = Arc::clone(results);
                    // Tests refused for the data say why, as errors.
                    let refusals = results.refusals();
                    for line in community_summary_lines(&results) {
                        if refusals.contains(&line) {
                            ui.colored_label(ui.visuals().error_fg_color, line);
                        } else if line.ends_with(':') {
                            // The name of the diversity test, set apart
                            // from the tests of composition above it.
                            ui.add_space(6.0);
                            ui.label(line);
                        } else if line.starts_with('\u{2022}') {
                            // Indented beneath the name of its test.
                            ui.label(format!("   {line}"));
                        } else {
                            ui.label(line);
                        }
                    }
                }
            }
        });
        ui.add_space(2.0);
        if ui
            .button(icons::label(icons::TABLE, "Community table"))
            .on_hover_text("Every community test, with every pair of groups")
            .clicked()
        {
            self.open_frame(Frame::Community);
        }
    }

    /// The Community table: every test of the community analysis.
    fn community_table_panel(&mut self, ui: &mut egui::Ui) {
        use egui_extras::{Column, TableBuilder};
        ui.add_space(2.0);
        let mode = self.mode;
        if mode == Mode::TwoSamples {
            ui.label(crate::session::NO_COMMUNITY_FOR_SAMPLES);
            return;
        }
        let results = match self.session.community_outcome(mode) {
            None => {
                ui.label(if self.session.community_progress(mode).is_some() {
                    "Running the community tests..."
                } else {
                    "The community tests run once the analysis has results."
                });
                return;
            }
            Some(Err(message)) => {
                ui.label(message.as_str());
                return;
            }
            Some(Ok(results)) => Arc::clone(results),
        };
        let table = community_table(&results);
        ui.horizontal_wrapped(|ui| {
            ui.strong("Community tests");
            ui.separator();
            let summary = match &results.groups[..] {
                [] => format!("{} samples, against {}", results.samples, results.field),
                groups => format!("{} samples in {} groups", results.samples, groups.len()),
            };
            ui.label(format!(
                "{summary}; {}",
                community_summary(&results.settings)
            ));
            if !results.adjusted_for.is_empty() {
                ui.separator();
                ui.label(format!("Adjusted for {}", results.adjusted_for.join(", ")));
            }
            ui.separator();
            if ui
                .button(icons::label(icons::DOWNLOAD, "Download"))
                .on_hover_text("Save the table as tab-separated text")
                .clicked()
            {
                self.platform.request(
                    Request::Save {
                        name: "community.tsv".to_string(),
                        bytes: table.to_tsv().into_bytes(),
                    },
                    ui.ctx(),
                );
            }
        });
        ui.separator();
        let mut sort = self.community_sort;
        let order = sort.order(table.rows.len(), |row, column| {
            table.rows[row].get(column).map_or("", String::as_str)
        });
        crate::wide_table::show(ui, "community-table", |ui, offset| {
            let mut builder = TableBuilder::new(ui)
                .id_salt(("community-table", self.table_epoch))
                .striped(true)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            if let Some(offset) = offset {
                builder = builder.vertical_scroll_offset(offset);
            }
            let body = builder
                .columns(
                    Column::auto().at_least(70.0).clip(true).resizable(true),
                    table.headings.len(),
                )
                .header(20.0, |mut header| {
                    for (column, heading) in table.headings.iter().enumerate() {
                        header.col(|ui| sort.heading(ui, column, heading));
                    }
                })
                .body(|body| {
                    body.rows(18.0, order.len(), |mut table_row| {
                        let row = &table.rows[order[table_row.index()]];
                        for cell in row {
                            table_row.col(|ui| {
                                plain_label(ui, shorten_number(cell));
                            });
                        }
                    });
                });
            ((), body)
        });
        self.community_sort = sort;
    }

    /// Keep what the current analysis compares among what can be chosen:
    /// samples switched off and groups unticked are replaced, a test
    /// without a one-sided p-value is two-sided, and a correlation uses a
    /// numeric field. Done every frame, whether or not the Statistics frame
    /// is shown (it can be a tab behind another). Returns whether anything
    /// changed, which needs the analysis run again.
    fn keep_choices_valid(&mut self) -> bool {
        // A field that pairs the samples makes the design paired, however
        // it was set: the test of the features takes its paired form.
        let mut changed = self.session.fit_test_to_pairing(self.mode, false);
        match self.mode {
            Mode::TwoSamples => {
                let Some(tree) = self.session.tree.as_ref() else {
                    return false;
                };
                // Samples switched off in the metadata table are not
                // offered.
                let metadata = self.session.metadata.as_ref();
                let offered = |name: &String| {
                    tree.sample_names().contains(name)
                        && metadata.is_none_or(|m| !m.contains(name) || m.is_active(name))
                };
                let state = &mut self.session.samples;
                if !(offered(&state.sample1) && offered(&state.sample2)) {
                    // In alphabetical order, as in STAMP v2.
                    let mut names: Vec<String> = tree
                        .sample_names()
                        .iter()
                        .filter(|name| offered(name))
                        .cloned()
                        .collect();
                    names.sort();
                    if names.len() >= 2 {
                        if !names.contains(&state.sample1) {
                            let other = state.sample2.clone();
                            state.sample1 = names
                                .iter()
                                .find(|n| **n != other)
                                .cloned()
                                .unwrap_or_default();
                            changed = true;
                        }
                        if !names.contains(&state.sample2) {
                            let other = state.sample1.clone();
                            state.sample2 = names
                                .iter()
                                .find(|n| **n != other)
                                .cloned()
                                .unwrap_or_default();
                            changed = true;
                        }
                    }
                }
                // Tests without a one-sided p-value are always two-sided.
                if !state.analysis.test.has_one_sided()
                    && state.analysis.test_type == TestType::OneSided
                {
                    state.analysis.test_type = TestType::TwoSided;
                    changed = true;
                }
            }
            Mode::TwoGroups => {
                let Some(groups) = self.session.grouping() else {
                    return false;
                };
                // Groups unticked in the group list are not offered.
                let active = &self.session.multi.active_groups;
                let names: Vec<String> = groups
                    .names()
                    .filter(|name| active.iter().any(|a| a == name))
                    .map(str::to_string)
                    .collect();
                if names.is_empty() {
                    return false;
                }
                // A chosen group unticked in the group list (every sample
                // switched off) stays chosen while the sample filter keeps
                // samples of it: the analysis says it has none switched on,
                // and ticking it brings it back.
                let kept = |name: &String| {
                    names.contains(name)
                        || (groups.samples(name).is_none_or(|s| s.is_empty())
                            && !self.session.group_members(name).is_empty())
                };
                let keep1 = kept(&self.session.groups.group1);
                let keep2 = self.session.groups.group2.as_ref().is_none_or(kept);
                let state = &mut self.session.groups;
                if !keep1 {
                    let other = state.group2.clone();
                    state.group1 = names
                        .iter()
                        .find(|n| Some(*n) != other.as_ref())
                        .unwrap_or(&names[0])
                        .clone();
                    changed = true;
                }
                if !keep2 || state.group2.as_ref() == Some(&state.group1) {
                    // "All other samples" if no other group is left.
                    state.group2 = names.iter().find(|n| **n != state.group1).cloned();
                    changed = true;
                }
            }
            Mode::Correlation => {
                if self.session.metadata.is_none() {
                    return false;
                }
                let fields = self.session.numeric_fields();
                let state = &mut self.session.correlation;
                if !fields.is_empty() && !fields.iter().any(|f| Some(f) == state.field.as_ref()) {
                    state.field = fields.first().cloned();
                    changed = true;
                }
            }
            Mode::MultipleGroups => {
                // Matched groups have their own post-hoc test, which the
                // other tests cannot use.
                let state = &mut self.session.multi;
                if state.analysis.test.is_matched() != state.post_hoc_test.is_matched() {
                    state.post_hoc_test = if state.analysis.test.is_matched() {
                        PostHocTest::WilcoxonHolm
                    } else {
                        PostHocTest::TukeyKramer
                    };
                    changed = true;
                }
                // Welch's ANOVA is chosen for groups that are not equally
                // spread out, which Tukey-Kramer assumes they are: its
                // post-hoc test is Games-Howell.
                if state.analysis.test == MultiGroupTest::WelchAnova
                    && state.post_hoc_test == PostHocTest::TukeyKramer
                {
                    state.post_hoc_test = PostHocTest::GamesHowell;
                    changed = true;
                }
            }
        }
        changed
    }

    fn statistics_section(&mut self, ui: &mut egui::Ui) {
        if self.session.tree.is_none() {
            ui.label("Load a profile to choose a statistical test.");
            return;
        }
        let corrections = named(&Correction::ALL, Correction::name);
        let test_types = named(&TestType::ALL, TestType::name);
        let coverages: Vec<(f64, String)> =
            COVERAGES.iter().map(|&c| (c, format!("{c}"))).collect();
        let mode = self.mode;
        let mut rerun = false;
        let mut correction = None;
        let mut show_info = false;

        match mode {
            Mode::TwoSamples => {
                let state = &mut self.session.samples;
                egui::Grid::new("sample-stats")
                    .num_columns(2)
                    .show(ui, |ui| {
                        rerun |= row(ui, "Statistical test:", |ui| {
                            // The preferred tests first; below the line, those
                            // kept for compatibility with STAMP v2.
                            let preferred = named(&SampleTest::PREFERRED, SampleTest::label);
                            let others = named(&SampleTest::OTHERS, SampleTest::label);
                            choose_grouped(
                                ui,
                                "sample-test",
                                &mut state.analysis.test,
                                &[&preferred, &others],
                            )
                        });
                        ui.label("Type:");
                        cell(ui, state.analysis.test.has_one_sided(), |ui| {
                            rerun |= choose(
                                ui,
                                "sample-type",
                                &mut state.analysis.test_type,
                                &test_types,
                            );
                        });
                        ui.end_row();
                        rerun |= row(ui, "Confidence interval:", |ui| {
                            let methods = named(&SampleCi::ALL, SampleCi::name);
                            choose(ui, "sample-ci", &mut state.analysis.ci_method, &methods)
                        });
                        rerun |= row(ui, "Coverage:", |ui| {
                            choose(
                                ui,
                                "sample-coverage",
                                &mut state.analysis.coverage,
                                &coverages,
                            )
                        });
                        let mut chosen = state.analysis.correction;
                        if row(ui, "Multiple test correction:", |ui| {
                            choose(ui, "sample-correction", &mut chosen, &corrections)
                        }) {
                            correction = Some(chosen);
                        }
                        ui.label("");
                        show_info |= ui
                            .button("Correction info")
                            .on_hover_text("Summary of the multiple test correction")
                            .clicked();
                        ui.end_row();
                    });
            }
            Mode::TwoGroups => {
                if self.session.grouping().is_none() {
                    ui.label("Load a metadata file to compare groups.");
                    return;
                }
                let transforms = named(&Transform::ALL, Transform::name);
                let stratified = self.session.stratifies(Mode::TwoGroups);
                let state = &mut self.session.groups;
                egui::Grid::new("group-stats")
                    .num_columns(2)
                    .show(ui, |ui| {
                        // The design (the section above) decides which
                        // tests apply.
                        let adjusting = !state.adjust_for.is_empty();
                        let paired = state.pair_field.is_some();
                        rerun |= row(ui, "Statistical test:", |ui| {
                            let tests = test_options(
                                &GroupTest::ALL,
                                state.analysis.test,
                                adjusting,
                                GroupTest::name,
                                |t| t.adjusted_method_for(stratified).map(AdjustedMethod::name),
                            );
                            choose_allowed(
                                ui,
                                "group-test",
                                &mut state.analysis.test,
                                &tests,
                                |t| {
                                    if adjusting {
                                        t.can_be_adjusted()
                                    } else {
                                        t.is_paired() == paired
                                    }
                                },
                                if adjusting {
                                    NOT_ADJUSTABLE
                                } else if paired {
                                    NOT_PAIRED
                                } else {
                                    NEEDS_PAIRS
                                },
                            )
                        });
                        rerun |= row(ui, "Type:", |ui| {
                            choose(ui, "group-type", &mut state.analysis.test_type, &test_types)
                        });
                        // White's test works on counts; it is not transformed.
                        ui.label("Transform:").on_hover_text(TRANSFORM_HELP);
                        let transformable = state.analysis.test != GroupTest::White
                            && !state.analysis.test.is_presence();
                        cell(ui, transformable, |ui| {
                            rerun |= choose(
                                ui,
                                "group-transform",
                                &mut state.analysis.transform,
                                &transforms,
                            );
                        });
                        ui.end_row();
                        row(ui, "Confidence interval:", |ui| {
                            let adjusted = state
                                .analysis
                                .test
                                .adjusted_method(&Covariates::none())
                                .filter(|_| adjusting);
                            ui.label(match adjusted {
                                Some(method) => method.ci_method(),
                                None => state.analysis.test.ci_method(),
                            });
                            false
                        });
                        rerun |= row(ui, "Coverage:", |ui| {
                            choose(
                                ui,
                                "group-coverage",
                                &mut state.analysis.coverage,
                                &coverages,
                            )
                        });
                        let mut chosen = state.analysis.correction;
                        if row(ui, "Multiple test correction:", |ui| {
                            choose(ui, "group-correction", &mut chosen, &corrections)
                        }) {
                            correction = Some(chosen);
                        }
                        ui.label("");
                        show_info |= ui
                            .button("Correction info")
                            .on_hover_text("Summary of the multiple test correction")
                            .clicked();
                        ui.end_row();
                    });
            }
            Mode::MultipleGroups => {
                if self.session.metadata.is_none() {
                    ui.label("Load a metadata file to compare groups.");
                    return;
                }
                let stratified = self.session.stratifies(Mode::MultipleGroups);
                let state = &mut self.session.multi;
                let mut post_hoc_changed = false;
                egui::Grid::new("multi-stats")
                    .num_columns(2)
                    .show(ui, |ui| {
                        let adjusting = !state.adjust_for.is_empty();
                        let paired = state.pair_field.is_some();
                        rerun |= row(ui, "Statistical test:", |ui| {
                            let tests = test_options(
                                &MultiGroupTest::ALL,
                                state.analysis.test,
                                adjusting,
                                MultiGroupTest::name,
                                |t| t.adjusted_method_for(stratified).map(AdjustedMethod::name),
                            );
                            choose_allowed(
                                ui,
                                "multi-test",
                                &mut state.analysis.test,
                                &tests,
                                |t| {
                                    if adjusting {
                                        t.can_be_adjusted()
                                    } else {
                                        t.is_matched() == paired
                                    }
                                },
                                if adjusting {
                                    NOT_ADJUSTABLE
                                } else if paired {
                                    NOT_PAIRED
                                } else {
                                    NEEDS_PAIRS
                                },
                            )
                        });
                        // Ticked groups the test cannot use.
                        if let Some(note) = state.too_small_note() {
                            ui.label("");
                            let shown = ui.add(egui::Label::new(RichText::new(note).weak()).wrap());
                            if let Some(list) = state.too_small_list() {
                                shown.on_hover_text(list);
                            }
                            ui.end_row();
                        }
                        ui.label("Transform:").on_hover_text(TRANSFORM_HELP);
                        let transforms = named(&Transform::ALL, Transform::name);
                        // Presence is read from the counts, untransformed.
                        cell(ui, !state.analysis.test.is_presence(), |ui| {
                            rerun |= choose(
                                ui,
                                "multi-transform",
                                &mut state.analysis.transform,
                                &transforms,
                            );
                        });
                        ui.end_row();
                        post_hoc_changed |= row(ui, "Post-hoc test:", |ui| {
                            // Matched groups have one post-hoc test, and
                            // the other tests cannot use it.
                            let matched = state.analysis.test.is_matched();
                            let offered: Vec<PostHocTest> = PostHocTest::ALL
                                .into_iter()
                                .filter(|t| t.is_matched() == matched)
                                .collect();
                            let tests = named(&offered, PostHocTest::name);
                            choose(ui, "post-hoc-test", &mut state.post_hoc_test, &tests)
                        });
                        post_hoc_changed |= row(ui, "Post-hoc coverage:", |ui| {
                            choose(
                                ui,
                                "post-hoc-coverage",
                                &mut state.post_hoc_coverage,
                                &coverages,
                            )
                        });
                        row(ui, "Effect size:", |ui| {
                            // The measure that goes with the test. Adjusted
                            // for covariates, it is the share of what they
                            // leave that the groups explain.
                            ui.label(if state.adjust_for.is_empty() {
                                state.analysis.effect_size().name()
                            } else {
                                stamp_core::stats::results::PARTIAL_ETA_SQUARED
                            })
                            .on_hover_text(MULTI_EFFECT_SIZE_HELP);
                            false
                        });
                        let mut chosen = state.analysis.correction;
                        if row(ui, "Multiple test correction:", |ui| {
                            choose(ui, "multi-correction", &mut chosen, &corrections)
                        }) {
                            correction = Some(chosen);
                        }
                        ui.label("");
                        show_info |= ui
                            .button("Correction info")
                            .on_hover_text("Summary of the multiple test correction")
                            .clicked();
                        ui.end_row();
                    });
                self.view_dirty |= post_hoc_changed;
            }
            Mode::Correlation => {
                if self.session.metadata.is_none() {
                    ui.label("Load a metadata file to correlate features with a field.");
                    return;
                }
                let fields = self.session.numeric_fields();
                if fields.is_empty() {
                    ui.label("No metadata field holds a number for at least three samples.");
                    return;
                }
                let state = &mut self.session.correlation;
                egui::Grid::new("correlation-stats")
                    .num_columns(2)
                    .show(ui, |ui| {
                        let adjusting = !state.adjust_for.is_empty();
                        rerun |= row(ui, "Correlation:", |ui| {
                            let methods = test_options(
                                &CorrelationMethod::ALL,
                                state.analysis.method,
                                adjusting,
                                CorrelationMethod::name,
                                CorrelationMethod::adjusted_name,
                            );
                            choose_allowed(
                                ui,
                                "correlation-method",
                                &mut state.analysis.method,
                                &methods,
                                |m| !adjusting || m.can_be_adjusted(),
                                NOT_ADJUSTABLE,
                            )
                        });
                        let mut chosen = state.analysis.correction;
                        if row(ui, "Multiple test correction:", |ui| {
                            choose(ui, "correlation-correction", &mut chosen, &corrections)
                        }) {
                            correction = Some(chosen);
                        }
                        ui.label("");
                        show_info |= ui
                            .button("Correction info")
                            .on_hover_text("Summary of the multiple test correction")
                            .clicked();
                        ui.end_row();
                    });
            }
        }
        if let Some(warning) = self.correction_warning() {
            ui.add(
                egui::Label::new(egui::RichText::new(warning).color(ui.visuals().warn_fg_color))
                    .wrap(),
            );
        }
        if let Some((summary, caution)) = self.spread_note() {
            ui.add(egui::Label::new(egui::RichText::new(summary).weak()).wrap())
                .on_hover_text(
                    "Equal spread: the Brown-Forsythe test of each feature, a check of \
                     ANOVA's assumption. Each feature's p-value is in the results table.",
                );
            if let Some(caution) = caution {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(caution).color(ui.visuals().warn_fg_color),
                    )
                    .wrap(),
                );
            }
        }
        if rerun {
            self.session.invalidate(mode);
        }
        self.show_correction_info |= show_info;
        if let Some(correction) = correction {
            self.session.set_correction(mode, correction);
        }
    }

    fn filtering_section(&mut self, ui: &mut egui::Ui) {
        let mode = self.mode;
        let available = match mode {
            Mode::TwoSamples => self.session.tree.is_some(),
            _ => self.session.metadata.is_some(),
        };
        if !available {
            ui.label("Filters apply once an analysis has been run.");
            return;
        }
        let counts = self.feature_counts(mode);
        let q_values = match mode {
            Mode::TwoSamples => self.session.samples.analysis.correction,
            Mode::TwoGroups => self.session.groups.analysis.correction,
            Mode::MultipleGroups => self.session.multi.analysis.correction,
            Mode::Correlation => self.session.correlation.analysis.correction,
        }
        .is_false_discovery_rate();
        let selection = &mut self.selections[mode_slot(mode)];
        let mut open_dialog = false;
        let mut selection_changed = false;
        ui.horizontal(|ui| {
            selection_changed = ui
                .checkbox(&mut selection.enabled, "Select specific features")
                .changed();
            let button = egui::Button::new("Select features");
            open_dialog = ui.add_enabled(selection.enabled, button).clicked();
        });
        ui.separator();
        if open_dialog {
            self.open_select_features();
        }
        let multi_effect = self.session.multi_effect_size_name();
        let filter = &mut self.filters[mode_slot(mode)];
        let changed = selection_changed
            | match mode {
                Mode::TwoSamples => {
                    let measures: Vec<&str> =
                        SampleEffectSize::ALL.iter().map(|m| m.label()).collect();
                    filter.show(
                        ui,
                        "samples",
                        &measures,
                        &SAMPLE_COUNT_KINDS,
                        "Sample 2 (<):",
                        counts,
                        q_values,
                    )
                }
                Mode::TwoGroups => {
                    let measures: Vec<&str> =
                        GroupEffectSize::ALL.iter().map(|m| m.label()).collect();
                    filter.show(
                        ui,
                        "groups",
                        &measures,
                        &GROUP_COUNT_KINDS,
                        "Group 2 (<):",
                        counts,
                        q_values,
                    )
                }
                Mode::MultipleGroups => {
                    filter.show(ui, "multi", &[multi_effect], &[], "", counts, q_values)
                }
                Mode::Correlation => filter.show(
                    ui,
                    "correlation",
                    &["Correlation (absolute)"],
                    &[],
                    "",
                    counts,
                    q_values,
                ),
            };
        if changed {
            self.apply_filters();
        }
    }

    /// Show the plot once built.
    fn poll_plot_job(&mut self, ctx: &egui::Context) {
        let Some(running) = &mut self.plot_job else {
            return;
        };
        match running.job.poll() {
            Err(true) => {
                if running.started.is_none() {
                    running.started = Some(ctx.input(|i| i.time));
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            Ok(built) => {
                let key = running.key.clone();
                self.show_built_plot(key, built);
                ctx.request_repaint();
            }
            Err(false) => {
                self.plot_job = None;
                self.stale_figure = None;
                self.figure = Figure::message("The calculation of the plot stopped unexpectedly");
            }
        }
    }

    /// Show a plot just built, and keep it for when the same plot is
    /// shown again.
    fn show_built_plot(&mut self, key: String, (figure, partner): (Figure, Option<String>)) {
        self.plot_job = None;
        self.stale_figure = None;
        self.figures_shown += 1;
        self.figure = figure;
        self.pair_partner = partner;
        // A plot whose calculation was cancelled is built again once asked
        // for; showing another forgets the cancelling. Very large figures
        // (big heatmaps) are not kept, to bound the memory used.
        if is_placeholder(&self.figure) {
            return;
        }
        self.session.ordinations.forget_cancelled();
        if self.figure.shapes.len() <= FIGURE_CACHE_SHAPES {
            if self.figure_cache.len() >= FIGURE_CACHE_SIZE {
                self.figure_cache.remove(0);
            }
            self.figure_cache
                .push((key, self.figure.clone(), self.pair_partner.clone()));
        }
    }

    /// Whether the plot has been building long enough (at `now`) for its
    /// progress to be shown, which quick plots never are, so that they do
    /// not flicker.
    fn plot_progress_shown(&self, now: f64) -> bool {
        self.plot_job
            .as_ref()
            .and_then(|running| running.started)
            .is_some_and(|started| now - started >= PROGRESS_DELAY)
    }

    /// How long building a plot may hold up the frame that asked for it
    /// before the plot before is shown while it is built. Tests make it
    /// long, to look at plots as soon as they are asked for.
    pub fn set_plot_wait(&mut self, wait: std::time::Duration) {
        self.plot_wait = wait;
    }

    /// Over the plot area while the plot is computed (after a moment, so
    /// that quick plots do not flicker): the plot before greyed out, and in
    /// the middle what is being done, how far it has got, and a button to
    /// cancel it; or, once cancelled, a button to compute it after all.
    fn plot_overlay(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let now = ui.input(|i| i.time);
        if let Some(Loading {
            label,
            started: Some(started),
            ..
        }) = &self.loading
        {
            if now - started >= PROGRESS_DELAY {
                let label = label.clone();
                let mut cancel = false;
                egui::Area::new(egui::Id::unique("loading-progress"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(rect.center())
                    .pivot(egui::Align2::CENTER_CENTER)
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new());
                                ui.label(format!("{label}..."));
                                cancel = ui.button("Cancel").clicked();
                            });
                        });
                    });
                if cancel {
                    self.cancel_loading();
                }
                return;
            }
        }
        let computing = self.plot_progress_shown(now);
        let cancelled = self.plot_job.is_none() && is_cancelled(&self.figure);
        if !computing && !cancelled {
            return;
        }
        if computing {
            let veil = ui.visuals().panel_fill.gamma_multiply(0.75);
            ui.painter().rect_filled(rect, 0.0, veil);
        }
        let mut cancel = false;
        let mut compute = false;
        egui::Area::new(egui::Id::unique("plot-progress"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.center())
            .pivot(egui::Align2::CENTER_CENTER)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(300.0);
                    ui.vertical_centered(|ui| {
                        if let Some((stage, fraction)) = self.plot_progress() {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new());
                                ui.label(progress_text(&stage, self.plot_job_counts()));
                            });
                            let bar = match fraction {
                                Some(fraction) => {
                                    egui::ProgressBar::new(fraction).show_percentage()
                                }
                                None => egui::ProgressBar::new(0.0).animate(true),
                            };
                            ui.add(bar.desired_width(280.0));
                            cancel = ui.button("Cancel").clicked();
                        } else {
                            ui.label(PLOT_CANCELLED);
                            compute = ui.button("Compute again").clicked();
                        }
                    });
                });
            });
        if cancel {
            self.cancel_plot();
        }
        if compute {
            self.compute_plot();
        }
    }

    /// `(done, total)` of what the plot's job is doing.
    fn plot_job_counts(&self) -> (usize, usize) {
        self.plot_job
            .as_ref()
            .map_or((0, 0), |running| running.job.progress().counts())
    }

    /// The middle of the window: the plot, the choice of plot beneath it,
    /// and the table of features beside it for plots of a single feature.
    fn plot_panel(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("plot-bar").show(ui, |ui| self.plot_bar(ui));

        // White around the plot in the Classic light scheme, as in STAMP v2.
        let fill = crate::theme::ColorScheme::plot_area(ui.ctx(), ui.visuals());
        let frame = egui::Frame::central_panel(ui.style()).fill(fill);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            // The plot is centred in the room left for it.
            let space = ui.available_size();
            self.plot_room = space;
            let rect = ui.max_rect();
            // While the plot is computed, the one shown before.
            let figure = match (&self.plot_job, &self.stale_figure) {
                (Some(_), Some(stale)) => stale,
                _ => &self.figure,
            };
            let zoom = if self.zoom_fit {
                fit_zoom(space, figure)
            } else {
                self.zoom
            };
            // Centred in what the scroll bars leave, which take room of their
            // own while they are shown.
            let (samples, features) = self.marked_items();
            let marked = figure_painter::Marked {
                samples: &samples,
                features: &features,
            };
            let size = egui::vec2(figure.width as f32, figure.height as f32) * zoom;
            let response = crate::scroll_bars::show_both(ui, "plot", space, Some(size), |ui| {
                let viewport = ui.available_size();
                figure_painter::show(ui, figure, zoom, viewport, &marked)
            });
            // A sample can be clicked to show it in the Metadata table, and
            // a group in a legend to select its samples there.
            let clickable = response
                .hovered
                .as_deref()
                .is_some_and(|item| match response.kind {
                    ItemKind::Sample => self.in_metadata(item),
                    ItemKind::Legend => self.legend_entry_samples(item).is_some(),
                    ItemKind::Feature => false,
                });
            if clickable {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            self.hovered = response.hovered;
            self.plot_placement = response.placement;
            if let Some(item) = response.clicked {
                // Ctrl+click (Command+click on macOS) adds the item to
                // those selected, or removes it.
                let modifiers = ui.input(|i| egui::Modifiers {
                    shift: false,
                    ..i.modifiers
                });
                match response.kind {
                    ItemKind::Sample => {
                        self.click_sample_in_plot(&item, modifiers);
                    }
                    ItemKind::Legend => {
                        self.click_group_in_legend(&item, modifiers);
                    }
                    // Clicking a feature selects it for the single-feature
                    // plots.
                    // A click on a selected one deselects it, as in the
                    // tables.
                    ItemKind::Feature => {
                        if self.has_feature(&item) {
                            self.click_feature_row(&item, None, modifiers, &[]);
                        }
                    }
                }
            }
            self.plot_overlay(ui, rect);
        });
    }

    /// The controls beneath the plot, in one row where there is room: the
    /// choice of plot with its settings, the zoom, and the features to
    /// highlight.
    fn plot_bar(&mut self, ui: &mut egui::Ui) {
        let headings: Vec<String> = self
            .current_profile()
            .map(|p| p.hierarchy_headings.clone())
            .unwrap_or_default();
        let supported = self.plot_kind().supports_highlight(self.mode) && !headings.is_empty();

        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            // A group of controls stays together: it starts a new row when
            // the window is too narrow for it, and otherwise follows a
            // dividing line. The room a group needs is the width it took
            // when last drawn (its size depends on the font, the zoom of the
            // interface and the plot), with a guess for the first frame.
            let divide = |ui: &mut egui::Ui, group: &str, guess: f32| {
                let width = ui
                    .ctx()
                    .data(|d| d.get_temp::<f32>(group_width_id(group)))
                    .unwrap_or(guess);
                // The dividing line and the spacing either side of it.
                let line = 2.0 * ui.spacing().item_spacing.x + 1.0;
                if ui.max_rect().right() - ui.cursor().left() < width + line {
                    ui.end_row();
                } else {
                    ui.separator();
                }
            };

            // The heatmap of groups is listed as the heatmap.
            let mut kind = self.plot_kind().listed();
            let custom: Vec<String> = self
                .session
                .custom_plots
                .iter()
                .map(|c| c.name.clone())
                .collect();
            let mut shown = self.session.shown_custom;
            let title = self.plot_name();
            if choose_plot(ui, self.mode, &mut kind, &custom, &mut shown, &title) {
                self.session.shown_custom = shown;
                // The heatmap with the columns chosen last.
                if kind == PlotKind::Heatmap {
                    kind = self.plot_settings.heatmap_kind(self.mode);
                }
                self.set_plot_kind(kind);
            }
            divide(ui, "zoom", 240.0);
            let start = ui.cursor();
            ui.label("Zoom:");
            // The zoom as a percentage beside the slider; clicking it lets
            // a value be typed. Under Fit the slider shows the zoom Fit
            // chose, and is switched off.
            let percent = |zoom: f64, _| format!("{:.0}%", zoom * 100.0);
            if self.zoom_fit {
                let mut shown = self.shown_zoom();
                ui.add_enabled(
                    false,
                    egui::Slider::new(&mut shown, MIN_ZOOM..=MAX_ZOOM)
                        .clamping(egui::SliderClamping::Never)
                        .custom_formatter(percent),
                )
                .on_disabled_hover_text(
                    "The zoom at which the plot fits; untick Fit to choose one",
                );
            } else {
                ui.add(
                    egui::Slider::new(&mut self.zoom, MIN_ZOOM..=MAX_ZOOM)
                        .custom_formatter(percent)
                        .custom_parser(parse_zoom),
                )
                .on_hover_text("Zoom of the plot; click the percentage to type one");
            }
            ui.checkbox(&mut self.zoom_fit, "Fit").on_hover_text(
                "Shrink or enlarge the plot to fill the plot area (up to 400%), whatever its \
                 size; its size and the images saved of it do not change",
            );
            let reset = ui.add_enabled(
                self.zoom != DEFAULT_ZOOM || self.zoom_fit,
                egui::Button::new("Reset"),
            );
            if reset.on_hover_text("Return to the default zoom").clicked() {
                self.reset_zoom();
            }
            remember_width(ui, "zoom", start);

            divide(ui, "highlight", 330.0);
            let start = ui.cursor();
            self.highlight_controls(ui, &headings, supported);
            remember_width(ui, "highlight", start);
        });
        ui.add_space(2.0);
    }

    /// The Highlight checkbox and boxes beneath the plot.
    fn highlight_controls(&mut self, ui: &mut egui::Ui, headings: &[String], supported: bool) {
        let mut enabled = self.highlight_enabled;
        ui.checkbox(&mut enabled, "Highlight:").on_hover_text(
            "Draw in red the features of one category, or ring in red samples of a \
             group or with a value of a metadata field, and select them in the tables; \
             untick to highlight nothing (the choices are kept)",
        );
        self.set_highlight_enabled(enabled);
        // The boxes are switched off while highlighting is.
        if !enabled {
            ui.disable();
        }
        if self.plot_kind().highlights_samples(self.mode) && self.session.metadata.is_some() {
            self.sample_highlight_controls(ui);
            return;
        }
        // Everything from here on is switched off for plots that cannot
        // highlight features.
        if !supported {
            ui.disable();
        }
        // The plot highlights features: the first box says so, and
        // cannot be changed.
        ui.add_enabled_ui(false, |ui| {
            choose(
                ui,
                "highlight-target",
                &mut 0,
                &[(0, "Feature".to_string())],
            )
        });
        let mut levels: Vec<(Option<String>, String)> = vec![(None, "None".to_string())];
        levels.extend(headings.iter().map(|h| (Some(h.clone()), h.clone())));
        // A level above the profile level may have gone.
        let mut level = self
            .highlight_level
            .clone()
            .filter(|level| headings.contains(level));
        let level_changed = choose(ui, "highlight-level", &mut level, &levels);
        let Some(level) = level else {
            if self.highlight_level.is_some() {
                self.set_highlight(None, "");
            }
            // The last box is shown, empty, until a level is chosen.
            ui.add_enabled_ui(false, |ui| {
                choose(ui, "highlight-feature", &mut String::new(), &[])
            });
            return;
        };
        let choices = self.highlight_choices(&level);
        let mut value = self.highlight_value.clone();
        if level_changed || !choices.contains(&value) {
            value = choices.first().cloned().unwrap_or_default();
        }
        choose(ui, "highlight-feature", &mut value, &strings(&choices));
        if self.highlight_level.as_deref() != Some(level.as_str()) || self.highlight_value != value
        {
            self.set_highlight(Some(&level), &value);
        }
    }

    /// The Highlight boxes of a plot that shows samples: whether samples
    /// are picked by group or by metadata; the group or the field (or
    /// None); and the sample of the group (or all of its samples) or the
    /// value of the field.
    fn sample_highlight_controls(&mut self, ui: &mut egui::Ui) {
        let mut highlight = self.sample_highlight.clone();
        let by_options = [
            (HighlightBy::Group, "Group".to_string()),
            (HighlightBy::Metadata, "Metadata".to_string()),
        ];
        if choose(ui, "highlight-target", &mut highlight.by, &by_options) {
            highlight.key = None;
            highlight.value = None;
        }
        let keys = self.sample_highlight_keys(highlight.by);
        // A group or field that has gone highlights nothing.
        if highlight
            .key
            .as_ref()
            .is_some_and(|key| !keys.contains(key))
        {
            highlight.key = None;
            highlight.value = None;
        }
        let mut key_options: Vec<(Option<String>, String)> = vec![(None, "None".to_string())];
        key_options.extend(keys.iter().map(|k| (Some(k.clone()), k.clone())));
        if choose(ui, "highlight-level", &mut highlight.key, &key_options) {
            highlight.value = None;
        }
        match highlight.key.clone() {
            None => {
                ui.add_enabled_ui(false, |ui| {
                    choose(ui, "highlight-feature", &mut String::new(), &[])
                });
            }
            Some(key) => {
                let values = self.sample_highlight_values(highlight.by, &key);
                match highlight.by {
                    HighlightBy::Group => {
                        if highlight
                            .value
                            .as_ref()
                            .is_some_and(|v| !values.contains(v))
                        {
                            highlight.value = None;
                        }
                        let mut options: Vec<(Option<String>, String)> =
                            vec![(None, "All samples".to_string())];
                        options.extend(values.iter().map(|v| (Some(v.clone()), v.clone())));
                        choose(ui, "highlight-feature", &mut highlight.value, &options);
                    }
                    HighlightBy::Metadata => {
                        if !highlight.value.as_ref().is_some_and(|v| values.contains(v)) {
                            highlight.value = values.first().cloned();
                        }
                        let mut value = highlight.value.clone().unwrap_or_default();
                        choose(ui, "highlight-feature", &mut value, &strings(&values));
                        highlight.value = (!values.is_empty()).then_some(value);
                    }
                }
            }
        }
        self.set_sample_highlight(highlight);
    }

    /// The table of sample metadata. Unticking a sample leaves it out of the
    /// group analyses; the filter ticks or unticks samples by their metadata.
    fn metadata_panel(&mut self, ui: &mut egui::Ui) {
        use egui_extras::{Column, TableBuilder};

        let selected: std::collections::HashSet<String> =
            self.selected_samples().into_iter().collect();
        let StampApp {
            session,
            metadata_filter: filter,
            metadata_sort: sort,
            shown_sample,
            scroll_to_sample,
            ..
        } = self;
        ui.add_space(2.0);
        let Some(metadata) = &session.metadata else {
            ui.label("Use File > Load metadata to see the metadata of the samples.");
            return;
        };
        let fields = metadata.fields();
        let samples = metadata.samples();
        if !fields.contains(&filter.field) {
            filter.field = fields.first().cloned().unwrap_or_default();
        }
        // Metadata of sample names alone has only them to choose by.
        filter.sample |= fields.is_empty();
        let mut values: Vec<String> = if filter.sample {
            samples.to_vec()
        } else {
            metadata
                .unique_values(&filter.field)
                .into_iter()
                .map(str::to_string)
                .collect()
        };
        if !filter.sample && metadata.is_numeric(&filter.field) {
            // In numeric order, with the missing values ("NA" and the like)
            // after the numbers.
            use stamp_core::metadata::number;
            values.sort_by(|a, b| match (number(a), number(b)) {
                (Some(a), Some(b)) => a.total_cmp(&b),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => name_order(a, b),
            });
        } else {
            values.sort_by(|a, b| name_order(a, b));
        }
        if !values.contains(&filter.value) {
            filter.value = values.first().cloned().unwrap_or_default();
        }

        // Changes are collected here and made once the table is drawn.
        let mut switch: Option<(Vec<String>, bool)> = None;
        let mut highlight: Option<Vec<String>> = None;
        let mut select: Option<(String, egui::Modifiers)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Metadata");
            ui.separator();
            let all = ui
                .button("Select all")
                .on_hover_text("Set all samples as active");
            if all.clicked() {
                switch = Some((samples.to_vec(), true));
            }
            let none = ui
                .button("Remove all")
                .on_hover_text("Remove all samples from the active set");
            if none.clicked() {
                switch = Some((samples.to_vec(), false));
            }
            ui.separator();
            // Add, Remove or Highlight: the first two kept as `add`, as
            // sessions save it.
            let mut action = match (filter.highlight, filter.add) {
                (true, _) => 2,
                (false, true) => 0,
                (false, false) => 1,
            };
            let actions = [
                (0, "Add".to_string()),
                (1, "Remove".to_string()),
                (2, "Highlight".to_string()),
            ];
            if choose(ui, "metadata-add", &mut action, &actions) {
                filter.highlight = action == 2;
                if action != 2 {
                    filter.add = action == 0;
                }
            }
            ui.label("all samples where");
            // The names of the samples, under the heading of their column
            // of the table, then the fields.
            let mut by = (!filter.sample).then(|| filter.field.clone());
            let columns: Vec<(Option<String>, String)> =
                std::iter::once((None, SAMPLE_COLUMN.to_string()))
                    .chain(
                        alphabetical(fields)
                            .into_iter()
                            .map(|field| (Some(field.clone()), field.clone())),
                    )
                    .collect();
            if choose(ui, "metadata-field", &mut by, &columns) {
                filter.sample = by.is_none();
                if let Some(field) = by {
                    filter.field = field;
                }
            }
            let relations = named(&Relation::ALL, Relation::name);
            choose(ui, "metadata-relation", &mut filter.relation, &relations);
            choose(ui, "metadata-value", &mut filter.value, &strings(&values));
            let apply = ui
                .button("Apply")
                .on_hover_text("Apply the filtering criteria");
            if apply.clicked() {
                let matching = if filter.sample {
                    session.samples_named(filter.relation, &filter.value)
                } else {
                    session.samples_matching(&filter.field, filter.relation, &filter.value)
                };
                if filter.highlight {
                    highlight = Some(matching);
                } else {
                    switch = Some((matching, filter.add));
                }
            }
            ui.separator();
            ui.label(format!(
                "{} of {} samples active",
                metadata.active_samples().len(),
                samples.len()
            ));
            if !metadata.selection().is_empty() {
                ui.label(format!(
                    "(Sample filter: {})",
                    metadata.selection().describe()
                ));
            }
        });
        ui.separator();

        let order = sort.order(samples.len(), |row, column| match column {
            0 => samples[row].as_str(),
            // A column remembered from other metadata (or a session) may
            // not be there: metadata of sample names alone has no fields.
            _ => fields
                .get(column - 1)
                .and_then(|field| metadata.value(&samples[row], field))
                .unwrap_or_default(),
        });
        // The sample clicked in a plot is brought into view once.
        let shown_row = shown_sample
            .as_deref()
            .and_then(|shown| order.iter().position(|&row| samples[row] == shown));
        let scroll = shown_row.filter(|_| std::mem::take(scroll_to_sample));
        crate::wide_table::show(ui, "metadata-table", |ui, offset| {
            let mut builder = TableBuilder::new(ui)
                .id_salt(("metadata-table", self.table_epoch))
                .striped(true)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            if let Some(offset) = offset {
                builder = builder.vertical_scroll_offset(offset);
            }
            if let Some(row) = scroll {
                builder = builder.scroll_to_row(row, Some(egui::Align::Center));
            }
            // No taller than the frame, which may be short, so that the last
            // rows can be scrolled to.
            // A row is clicked to select its sample (with Ctrl, Command on
            // macOS, or Shift for several); the tick box beside the name
            // switches the sample on or off.
            let body = builder
                .sense(egui::Sense::click())
                .min_scrolled_height(0.0)
                .column(Column::auto().at_least(150.0).resizable(true))
                .columns(
                    Column::auto().at_least(80.0).clip(true).resizable(true),
                    fields.len(),
                )
                .header(20.0, |mut header| {
                    header.col(|ui| sort.heading(ui, 0, SAMPLE_COLUMN));
                    for (column, field) in fields.iter().enumerate() {
                        header.col(|ui| sort.heading(ui, column + 1, field));
                    }
                })
                .body(|body| {
                    body.rows(20.0, samples.len(), |mut table_row| {
                        let sample = &samples[order[table_row.index()]];
                        table_row.set_selected(selected.contains(sample));
                        table_row.col(|ui| {
                            ui.horizontal(|ui| {
                                let mut active = metadata.is_active(sample);
                                let checkbox = egui::Checkbox::without_text(&mut active);
                                let response = ui
                                    .add_enabled(metadata.is_selected(sample), checkbox)
                                    .on_hover_text("Include the sample in the analyses")
                                    .on_disabled_hover_text("Left out by the Sample filter");
                                if response.changed() {
                                    switch = Some((vec![sample.clone()], active));
                                }
                                plain_label(ui, sample);
                            });
                        });
                        for field in fields {
                            table_row.col(|ui| {
                                plain_label(ui, metadata.value(sample, field).unwrap_or_default());
                            });
                        }
                        let response = table_row.response();
                        if response.clicked() {
                            let modifiers = response.ctx.input(|i| i.modifiers);
                            select = Some((sample.clone(), modifiers));
                        }
                    });
                });
            ((), body)
        });
        // The samples in the order shown, for Shift+click.
        let clicked = select.map(|(sample, modifiers)| {
            let order: Vec<String> = if modifiers.shift {
                order.iter().map(|&row| samples[row].clone()).collect()
            } else {
                Vec::new()
            };
            (sample, modifiers, order)
        });
        if let Some((samples, active)) = switch {
            session.set_samples_active(&samples, active);
        }
        if let Some(samples) = highlight {
            self.select_samples(samples);
        }
        // The row clicked stays where it is.
        if let Some((sample, modifiers, order)) = clicked {
            self.click_sample_row(&sample, modifiers, &order);
        }
    }

    /// The Profile table: the value of every feature at the profile level
    /// in every sample. Clicking a row selects its feature, as in the
    /// Feature table.
    fn profile_table_panel(&mut self, ui: &mut egui::Ui) {
        use egui_extras::{Column, TableBuilder};

        ui.add_space(2.0);
        let table = match self.profile_table() {
            None => {
                ui.label("Use File > Load profile file to see the profiles of the samples.");
                return;
            }
            Some(Err(message)) => {
                ui.label(message);
                return;
            }
            Some(Ok(table)) => table,
        };
        let order = self.profile_table_order();
        let has_metadata = self.session.metadata.is_some();
        let mut levels = self.profile_table_levels;
        let mut only_active = self.profile_table_only_active;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Profiles");
            ui.separator();
            ui.label("Show:");
            let values = named(&CellValues::ALL, CellValues::name);
            choose(
                ui,
                "profile-table-values",
                &mut self.profile_table_values,
                &values,
            );
            ui.add_enabled(
                has_metadata,
                egui::Checkbox::new(&mut only_active, "Only active samples"),
            )
            .on_hover_text("Leave out the samples that are switched off in the Metadata panel")
            .on_disabled_hover_text("Every sample is active until metadata is loaded");
            ui.checkbox(&mut levels, "Show higher levels")
                .on_hover_text("A column for each level of the hierarchy above the features");
            ui.separator();
            ui.add(
                egui::TextEdit::singleline(&mut self.profile_table_search)
                    .id_salt("profile-table-search")
                    .hint_text("Find features")
                    .desired_width(140.0),
            )
            .on_hover_text("Show the features with this text in their name, at any level");
            let copy = ui
                .button(icons::label(icons::CLIPBOARD_TEXT, "Copy"))
                .on_hover_text(
                    "Copy the rows shown, as tab-separated text with every level and full values",
                );
            if copy.clicked() {
                ui.ctx().copy_text(table.to_tsv(&order));
            }
            ui.separator();
            let parent = self.session.parent_level.as_deref();
            let of = match table.values {
                CellValues::Percent => format!(
                    " as a percentage of {}",
                    parent.unwrap_or("the entire sample")
                ),
                CellValues::Loaded => String::new(),
            };
            ui.label(format!(
                "{} of {} features in {} samples; {}{of}",
                order.len(),
                table.rows.len(),
                table.samples.len(),
                self.session.profile_level,
            ));
        });
        self.set_profile_table_columns(only_active, levels);
        ui.separator();

        let levels = self.profile_table_levels;
        let headings = table.headings(levels);
        let names = table.name_columns(levels);
        let mut sort = self.profile_table_sort;
        let chosen: std::collections::HashSet<String> =
            self.selected_features().into_iter().collect();
        let mut select: Option<(String, egui::Modifiers)> = None;
        // Two tables side by side, scrolled down together: the names, which
        // stay in place, and the values of the samples, which scroll
        // sideways beneath their headings. (One table scrolled sideways
        // took the names out of view with the first samples.)
        let full = ui.available_rect_before_wrap();
        let height = self
            .profile_table_height
            .map_or(full.height(), |height| height.min(full.height()));
        // A feature selected elsewhere (the Feature table, a plot) is
        // brought to the middle of the rows shown, once.
        let position = self
            .session
            .selected_feature
            .as_deref()
            .and_then(|selected| {
                order
                    .iter()
                    .position(|&index| table.rows[index].feature() == selected)
            });
        if self.scroll_wanted(PROFILE_TABLE, position.is_some()) {
            if let Some(position) = position {
                let row = 18.0 + ui.spacing().item_spacing.y;
                let body = height - (20.0 + ui.spacing().item_spacing.y);
                self.profile_table_offset = (position as f32 * row - (body - row) / 2.0).max(0.0);
            }
        }
        let offset = self.profile_table_offset;
        let half = |ui: &mut egui::Ui, rect: egui::Rect, salt: &str| {
            ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(salt)
                    .max_rect(rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            )
        };
        let names_width = self
            .profile_table_names_width
            .map_or(full.width(), |width| width.min(full.width()));
        let mut left = half(
            ui,
            egui::Rect::from_min_size(full.min, egui::vec2(names_width, height)),
            "profile-table-names",
        );
        let names_scroll = TableBuilder::new(&mut left)
            .id_salt(("profile-table-names", levels, self.table_epoch))
            .striped(true)
            .sense(egui::Sense::click())
            .vertical_scroll_offset(offset)
            .min_scrolled_height(0.0)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .columns(
                Column::auto().at_least(110.0).clip(true).resizable(true),
                names,
            )
            .header(20.0, |mut header| {
                for (column, heading) in headings.iter().enumerate().take(names) {
                    header.col(|ui| sort.heading(ui, column, heading));
                }
            })
            .body(|body| {
                body.rows(18.0, order.len(), |mut table_row| {
                    let index = order[table_row.index()];
                    let row = &table.rows[index];
                    table_row.set_selected(chosen.contains(row.feature()));
                    for column in 0..names {
                        table_row.col(|ui| {
                            plain_label(ui, table.name(index, column, levels));
                        });
                    }
                    let response = table_row.response();
                    if response.clicked() {
                        let modifiers = response.ctx.input(|i| i.modifiers);
                        select = Some((row.feature().to_string(), modifiers));
                    }
                });
            });
        let drawn_width = left.min_rect().width();
        let values_left = left.min_rect().right() + ui.spacing().item_spacing.x;
        // The scroll bar down stays at the frame's right edge, in view
        // however far across the values are scrolled.
        let bar = crate::wide_table::bar_room(ui);
        let mut right = half(
            ui,
            egui::Rect::from_min_max(
                egui::pos2(values_left, full.top()),
                egui::pos2((full.right() - bar).max(values_left), full.bottom()),
            ),
            "profile-table-values",
        );
        let across = egui::ScrollArea::horizontal()
            .id_salt("profile-table-across")
            .show(&mut right, |ui| {
                TableBuilder::new(ui)
                    .id_salt(("profile-table", levels, self.table_epoch))
                    .striped(true)
                    .sense(egui::Sense::click())
                    .vertical_scroll_offset(offset)
                    .min_scrolled_height(0.0)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .columns(
                        Column::auto().at_least(70.0).clip(true).resizable(true),
                        table.samples.len(),
                    )
                    // Only cells in view are drawn: with a column for each
                    // of hundreds of samples, laying out the text of every
                    // one in every row slows every frame.
                    .header(20.0, |mut header| {
                        for (column, heading) in headings.iter().enumerate().skip(names) {
                            header.col(|ui| {
                                if ui.is_rect_visible(ui.max_rect()) {
                                    sort.heading(ui, column, heading);
                                }
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(18.0, order.len(), |mut table_row| {
                            let index = order[table_row.index()];
                            let row = &table.rows[index];
                            table_row.set_selected(chosen.contains(row.feature()));
                            for value in &row.values {
                                table_row.col(|ui| {
                                    if ui.is_rect_visible(ui.max_rect()) {
                                        plain_label(ui, profile_table::cell_text(*value));
                                    }
                                });
                            }
                            let response = table_row.response();
                            if response.clicked() {
                                let modifiers = response.ctx.input(|i| i.modifiers);
                                select = Some((row.feature().to_string(), modifiers));
                            }
                        });
                    })
            });
        ui.advance_cursor_after_rect(full);
        // Whichever half was scrolled down, the other follows in the next
        // frame; so do both when the scroll bar is dragged.
        let (names_offset, values_offset) = (
            names_scroll.state.clamped_offset().y,
            across.inner.state.clamped_offset().y,
        );
        let view = across.inner.inner_rect;
        let dragged = crate::wide_table::vertical_bar(
            ui,
            ui.make_persistent_id("profile-table-bar"),
            egui::Rect::from_x_y_ranges((full.right() - bar)..=full.right(), view.y_range()),
            values_offset,
            across.inner.content_size.y,
            view.height(),
        );
        let moved = if let Some(dragged) = dragged {
            dragged
        } else if (values_offset - offset).abs() > 0.5 {
            values_offset
        } else {
            names_offset
        };
        let height = across.inner_rect.height();
        if moved != offset
            || self.profile_table_height != Some(height)
            || self.profile_table_names_width != Some(drawn_width)
        {
            self.profile_table_offset = moved;
            self.profile_table_height = Some(height);
            self.profile_table_names_width = Some(drawn_width);
            ui.ctx().request_repaint();
        }
        self.profile_table_sort = sort;
        let rows = shift_order(&select, || {
            order
                .iter()
                .map(|&index| table.rows[index].feature().to_string())
                .collect()
        });
        if let Some((feature, modifiers)) = select {
            self.click_feature_row(&feature, Some(PROFILE_TABLE), modifiers, &rows);
        }
    }

    /// Why the Results and Feature tables of the current analysis have no
    /// rows, when it is not that no feature passes the filters: no profile,
    /// no metadata to compare groups with, the analysis still running, or
    /// the analysis failed.
    pub fn empty_table_message(&self) -> Option<String> {
        let mode = self.mode;
        if self.session.tree.is_none() {
            return Some("Load a profile to begin.".to_string());
        }
        if mode != Mode::TwoSamples && self.session.metadata.is_none() {
            let message = match mode {
                Mode::Correlation => "Load a metadata file to correlate features with a field.",
                _ => "Load a metadata file to compare groups of samples.",
            };
            return Some(message.to_string());
        }
        if self.session.is_running(mode) {
            return Some(RUNNING_ANALYSIS.to_string());
        }
        self.session.error(mode).map(str::to_string)
    }

    /// The table of features beside a single-feature plot. Clicking a row
    /// shows that feature in the plot.
    fn feature_panel(&mut self, ui: &mut egui::Ui) {
        use egui_extras::{Column, TableBuilder};

        ui.add_space(2.0);
        ui.checkbox(&mut self.show_only_active_features, "Only active features");
        let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        let across = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_ui_with_layout(row, across, |ui| {
            // Always there, and of an ordinary size: shown only with text in
            // the box, it moved the box (whose focus followed its place)
            // after the first letter typed, and a small one was easily
            // missed (W-24, W-26).
            let clear = ui
                .add_enabled(!self.feature_search.is_empty(), egui::Button::new("\u{d7}"))
                .on_hover_text("Show every feature")
                .clicked();
            if clear {
                self.feature_search.clear();
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.feature_search)
                    .id_salt("feature-search")
                    .hint_text(icons::label(icons::MAGNIFYING_GLASS, "Find features"))
                    .desired_width(f32::INFINITY),
            )
            .on_hover_text("Show only the features whose name contains this text");
        });
        ui.separator();
        let mut sort = self.feature_sort;
        let rows = self.feature_view();
        if rows.is_empty() {
            ui.label(if let Some(message) = self.empty_table_message() {
                message
            } else if self.feature_search.is_empty() {
                "No features to show.".to_string()
            } else {
                format!(
                    "No feature contains \u{201c}{}\u{201d}.",
                    self.feature_search
                )
            });
            return;
        }
        let selected = self.session.selected_feature.clone();
        let chosen: std::collections::HashSet<String> =
            self.selected_features().into_iter().collect();
        // With the box plot showing listed features, those are marked too,
        // and Ctrl+click adds or removes one.
        let is_box = self.plot_kind() == PlotKind::Box;
        let listing = is_box && self.plot_settings.box_features == plots::BoxFeatures::Listed;
        let listed = if listing {
            plots::typed_features(&self.plot_settings.box_feature_list)
        } else {
            Vec::new()
        };
        let mut toggle = None;
        let mut click: Option<(String, egui::Modifiers)> = None;
        let headings = [
            "Feature",
            self.effect_heading,
            "p-value",
            "Corrected p-value",
            "Note",
        ];
        let mut select = None;
        // Up and Down move the selection once a row has been clicked.
        let keys = egui::Id::unique("feature-table-keys");
        let current = selected
            .as_deref()
            .and_then(|f| (0..rows.len()).position(|row| rows.name(row) == f));
        let moved = step_row(current, table_keys(ui, keys), rows.len());
        if let Some(row) = moved {
            select = Some(rows.name(row).to_string());
        }
        // A feature selected elsewhere is brought into view once.
        let shown = if self.scroll_wanted(FEATURE_TABLE, current.is_some()) {
            current.map(|row| (row, Some(egui::Align::Center)))
        } else {
            moved.map(|row| (row, None))
        };
        let mut clicked = false;
        let table = crate::wide_table::show(ui, "feature-table", |ui, offset| {
            let mut builder = TableBuilder::new(ui)
                .id_salt(("feature-table", self.table_epoch))
                .striped(true)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            if let Some(offset) = offset {
                builder = builder.vertical_scroll_offset(offset);
            }
            if let Some((row, align)) = shown {
                builder = builder.scroll_to_row(row, align);
            }
            let body = builder
                .sense(egui::Sense::click())
                .column(Column::auto().at_least(110.0).clip(true).resizable(true))
                .columns(Column::auto().at_least(60.0).resizable(true), 3)
                .column(Column::remainder().at_least(60.0).clip(true))
                .header(20.0, |mut header| {
                    for (column, heading) in headings.into_iter().enumerate() {
                        header.col(|ui| sort.heading(ui, column, heading));
                    }
                })
                .body(|body| {
                    body.rows(18.0, rows.len(), |mut table_row| {
                        let feature = rows.row(table_row.index());
                        table_row.set_selected(
                            chosen.contains(&feature.feature) || listed.contains(&feature.feature),
                        );
                        for cell in feature.cells() {
                            table_row.col(|ui| {
                                plain_label(ui, cell);
                            });
                        }
                        let response = table_row
                            .response()
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if response.clicked() {
                            clicked = true;
                            let modifiers = response.ctx.input(|i| i.modifiers);
                            if is_box && modifiers.command {
                                toggle = Some(feature.feature.clone());
                            }
                            click = Some((feature.feature.clone(), modifiers));
                        }
                    });
                });
            ((), body)
        });
        table_focus(ui, keys, table.1, clicked);
        let order = shift_order(&click, || {
            (0..rows.len())
                .map(|row| rows.name(row).to_string())
                .collect()
        });
        self.feature_sort = sort;
        if let Some(feature) = select {
            self.select_feature_alone(&feature, Some(FEATURE_TABLE));
        }
        if let Some((feature, modifiers)) = click {
            self.click_feature_row(&feature, Some(FEATURE_TABLE), modifiers, &order);
        }
        if let Some(feature) = toggle {
            self.toggle_box_feature(&feature);
        }
    }

    /// The window that asks what a BIOM table or mothur taxonomy file needs
    /// before it becomes a profile.
    fn pending_profile_window(&mut self, ctx: &egui::Context) {
        let (mut accept, mut cancel) = (false, false);
        let mut ask = None;
        match &mut self.pending_profile {
            None => return,
            Some(PendingProfile::Biom {
                file,
                fields,
                chosen,
            }) => {
                egui::Window::new("BIOM table")
                    .collapsible(false)
                    .resizable(false)
                    .default_pos([400.0, 180.0])
                    .show(ctx, |ui| {
                        ui.label(RichText::new(&file.name).strong());
                        ui.horizontal(|ui| {
                            ui.label("Hierarchy from:");
                            let mut options: Vec<(Option<String>, String)> =
                                vec![(None, "Observation ids only".to_string())];
                            options.extend(
                                alphabetical(fields.iter())
                                    .into_iter()
                                    .map(|f| (Some(f.clone()), f.clone())),
                            );
                            choose(ui, "biom-field", chosen, &options);
                        });
                        ui.horizontal(|ui| {
                            accept = ui.button("OK").clicked();
                            cancel = ui.button("Cancel").clicked();
                        });
                    });
            }
            Some(PendingProfile::Directory {
                directory,
                formats,
                chosen,
            }) => {
                egui::Window::new("Profile directory")
                    .collapsible(false)
                    .resizable(false)
                    .default_pos([400.0, 180.0])
                    .show(ctx, |ui| {
                        ui.label(format!(
                            "{} holds profiles of several kinds.",
                            directory.name
                        ));
                        ui.horizontal(|ui| {
                            ui.label("Load:");
                            let options: Vec<(ProfilerFormat, String)> = formats
                                .iter()
                                .map(|(format, n)| {
                                    let files = if *n == 1 { "file" } else { "files" };
                                    (*format, format!("{} ({n} {files})", format.name()))
                                })
                                .collect();
                            choose(ui, "directory-format", chosen, &options);
                        });
                        ui.horizontal(|ui| {
                            accept = ui.button("OK").clicked();
                            cancel = ui.button("Cancel").clicked();
                        });
                    });
            }
            Some(PendingProfile::Mothur {
                taxonomy,
                groups,
                names,
            }) => {
                egui::Window::new("mothur files")
                    .collapsible(false)
                    .resizable(false)
                    .default_pos([400.0, 180.0])
                    .show(ctx, |ui| {
                        let name = |file: &Option<OpenedFile>, missing: &str| match file {
                            Some(file) => file.name.clone(),
                            None => missing.to_string(),
                        };
                        egui::Grid::new("mothur-files")
                            .num_columns(3)
                            .show(ui, |ui| {
                                ui.label("Taxonomy file:");
                                ui.label(RichText::new(&taxonomy.name).strong());
                                ui.end_row();
                                ui.label("Groups file:");
                                ui.label(name(groups, "not chosen"));
                                if ui.button("Choose...").clicked() {
                                    ask = Some(Auxiliary::MothurGroups);
                                }
                                ui.end_row();
                                ui.label("Names file (optional):");
                                ui.label(name(names, "none"));
                                if ui.button("Choose...").clicked() {
                                    ask = Some(Auxiliary::MothurNames);
                                }
                                ui.end_row();
                            });
                        ui.horizontal(|ui| {
                            let create = egui::Button::new("Create profile");
                            accept = ui.add_enabled(groups.is_some(), create).clicked();
                            cancel = ui.button("Cancel").clicked();
                        });
                    });
            }
            Some(PendingProfile::UnknownFormat { file, chosen }) => {
                egui::Window::new("Unknown file format")
                    .collapsible(false)
                    .resizable(false)
                    .default_pos([400.0, 180.0])
                    .show(ctx, |ui| {
                        ui.label(RichText::new(&file.name).strong());
                        ui.label(
                            "STAMP could not determine the format of this file automatically.",
                        );
                        ui.horizontal(|ui| {
                            ui.label("Format:");
                            let options: Vec<(ManualFormat, String)> = ManualFormat::all()
                                .into_iter()
                                .map(|format| (format, format.label().to_string()))
                                .collect();
                            choose(ui, "manual-format", chosen, &options);
                        });
                        ui.horizontal(|ui| {
                            accept = ui.button("Open").clicked();
                            cancel = ui.button("Cancel").clicked();
                        });
                    });
            }
        }
        if let Some(which) = ask {
            self.platform.request(Request::OpenAuxiliary(which), ctx);
        }
        if cancel {
            self.pending_profile = None;
        } else if accept {
            self.accept_pending_profile();
        }
    }

    /// The Results table frame: the rows that pass the filters, with
    /// Download and "Only active features".
    fn results_table_ui(&mut self, ui: &mut egui::Ui) {
        let mut select = None;
        let mut click: Option<(String, egui::Modifiers)> = None;
        let chosen: std::collections::HashSet<String> =
            self.selected_features().into_iter().collect();
        let mut download = false;
        let mut sort = self.table_sort;
        let order = self.results_table_order();
        let mut only_active_changed = false;
        let has_sample_columns = self.feature_columns() < self.table.headings.len();
        let columns = self.results_columns();
        egui::Frame::NONE.show(ui, |ui| {
            ui.horizontal(|ui| {
                download = ui
                    .add_enabled(!self.table_rows().is_empty(), egui::Button::new("Download"))
                    .on_hover_text(
                        "Save this table as a tab-separated file, with the columns of each \
                         sample whether or not they are shown",
                    )
                    .clicked();
                only_active_changed = ui
                    .checkbox(&mut self.results_only_active, "Only active features")
                    .changed();
                ui.add_enabled(
                    has_sample_columns,
                    egui::Checkbox::new(
                        &mut self.results_sample_columns,
                        "Show sample specific results",
                    ),
                )
                .on_hover_text(
                    "Add the columns of each sample: its sequences, those of its parent and \
                     its proportion",
                );
                ui.label(format!("{} features", self.table_rows().len()));
            });
            if self.table_rows().is_empty() {
                ui.label(
                    self.empty_table_message()
                        .unwrap_or_else(|| NO_FEATURES_PASS.to_string()),
                );
                return;
            }
            ui.separator();
            use egui_extras::{Column, TableBuilder};
            let selected = self.session.selected_feature.as_deref();
            // Up and Down move the selection once a row has been clicked.
            let keys = egui::Id::unique("results-table-keys");
            let current = order.iter().position(|&index| {
                selected.is_some()
                    && selected == self.table_features().get(index).map(String::as_str)
            });
            let moved = step_row(current, table_keys(ui, keys), order.len());
            if let Some(row) = moved {
                select = self.table_features().get(order[row]).cloned();
            }
            // A feature selected elsewhere is brought into view once.
            let shown = if self.scroll_wanted(RESULTS_TABLE, current.is_some()) {
                current.map(|row| (row, Some(egui::Align::Center)))
            } else {
                moved.map(|row| (row, None))
            };
            let mut clicked = false;
            let table = crate::wide_table::show(ui, "results-table", |ui, offset| {
                let mut builder = TableBuilder::new(ui)
                    .id_salt(("results-table", self.table_epoch))
                    .striped(true)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                if let Some(offset) = offset {
                    builder = builder.vertical_scroll_offset(offset);
                }
                if let Some((row, align)) = shown {
                    builder = builder.scroll_to_row(row, align);
                }
                let body = builder
                    .sense(egui::Sense::click())
                    .columns(
                        Column::auto().at_least(70.0).clip(true).resizable(true),
                        columns,
                    )
                    // Only cells in view are drawn: a table of a thousand
                    // samples has thousands of columns, and laying out
                    // the text of all of them in every row slows every
                    // frame.
                    .header(20.0, |mut header| {
                        for (column, heading) in
                            self.table.headings.iter().take(columns).enumerate()
                        {
                            header.col(|ui| {
                                if ui.is_rect_visible(ui.max_rect()) {
                                    sort.heading(ui, column, heading);
                                }
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(18.0, self.table_rows().len(), |mut row| {
                            let index = order[row.index()];
                            row.set_selected(
                                self.table_features()
                                    .get(index)
                                    .is_some_and(|feature| chosen.contains(feature)),
                            );
                            let cells = self.results_row_cells(index);
                            for column in 0..columns {
                                row.col(|ui| {
                                    if ui.is_rect_visible(ui.max_rect()) {
                                        let cell = cells.get(column).map_or("", String::as_str);
                                        plain_label(ui, shorten_number(cell));
                                    }
                                });
                            }
                            let response = row
                                .response()
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if response.clicked() {
                                clicked = true;
                                let modifiers = response.ctx.input(|i| i.modifiers);
                                click = self
                                    .table_features()
                                    .get(index)
                                    .cloned()
                                    .map(|feature| (feature, modifiers));
                            }
                        });
                    });
                ((), body)
            });
            table_focus(ui, keys, table.1, clicked);
        });
        let rows = shift_order(&click, || {
            order
                .iter()
                .filter_map(|&index| self.table_features().get(index).cloned())
                .collect()
        });
        if let Some(feature) = select {
            self.select_feature_alone(&feature, Some(RESULTS_TABLE));
        }
        if let Some((feature, modifiers)) = click {
            self.click_feature_row(&feature, Some(RESULTS_TABLE), modifiers, &rows);
        }
        self.table_sort = sort;
        self.view_dirty |= only_active_changed;
        if download {
            let ctx = ui.ctx().clone();
            self.download_table(&ctx);
        }
    }

    /// The Plot panel: the options of the plot shown.
    fn plot_config_ui(&mut self, ui: &mut egui::Ui) {
        let (mode, kind) = (self.mode, self.plot_kind());
        let context = self.plot_config_context();
        let (mut changed, mut reset) = (false, false);
        ui.strong(kind.name());
        ui.separator();
        let room = (ui.available_height() - 40.0).max(80.0);
        egui::ScrollArea::vertical()
            .max_height(room)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if kind == PlotKind::Ancom {
                    // ANCOM's own settings, after the figure size. The
                    // plot settings are set aside while they are drawn,
                    // which needs the rest of the app.
                    let mut settings = std::mem::take(&mut self.plot_settings);
                    changed = plot_config::show_with(
                        ui,
                        mode,
                        kind,
                        &mut settings,
                        &context,
                        &mut |ui| self.ancom_settings(ui, "plot", true),
                    );
                    self.plot_settings = settings;
                } else {
                    changed = plot_config::show(ui, mode, kind, &mut self.plot_settings, &context);
                }
            });
        ui.separator();
        if ui.button("Restore defaults").clicked() {
            reset = true;
            self.plot_settings.reset(mode, kind);
        }
        self.view_dirty |= changed || reset;
    }

    fn windows(&mut self, ctx: &egui::Context) {
        let mut outcome = Outcome::Open;
        if let Some((_, selection)) = &mut self.select_dialog {
            let mut open = true;
            egui::Window::new("Select features")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_pos([330.0, 110.0])
                .show(ctx, |ui| outcome = selection.show(ui));
            if !open {
                outcome = Outcome::Cancelled;
            }
        }
        if outcome != Outcome::Open {
            if let (Outcome::Accepted, Some((mode, selection))) =
                (outcome, self.select_dialog.take())
            {
                self.selections[mode_slot(mode)].chosen = Some(selection.selected().clone());
                self.apply_filters();
            }
            self.select_dialog = None;
        }

        self.pending_profile_window(ctx);

        let lines = self.correction_info();
        egui::Window::new("Multiple test correction")
            .open(&mut self.show_correction_info)
            .resizable(false)
            .default_pos([420.0, 160.0])
            .show(ctx, |ui| {
                for line in &lines {
                    ui.label(line);
                }
            });

        if let Some(dpi) = &mut self.png_dpi {
            let (save, cancel) = png_resolution_dialog(ctx, dpi, &mut self.png_transparent);
            let dpi = *dpi;
            if save {
                self.save_png(ctx, dpi);
            }
            if save || cancel {
                self.png_dpi = None;
            }
        }

        let mut changed = false;
        let (mut redraw, mut restore_defaults, mut restore_positions) = (false, false, false);
        let mut threads_chosen = None;
        egui::Window::new("Preferences")
            .open(&mut self.show_preferences)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("preferences-appearance")
                    .num_columns(2)
                    .show(ui, |ui| {
                        let mut scheme = self.color_scheme;
                        let schemes = named(&ColorScheme::ALL, ColorScheme::name);
                        if row(ui, "Color scheme:", |ui| {
                            choose(ui, "color-scheme", &mut scheme, &schemes)
                        }) {
                            self.color_scheme = scheme;
                            scheme.apply(ui.ctx());
                        }
                    });
                ui.separator();
                egui::Grid::new("preferences")
                    .num_columns(2)
                    .show(ui, |ui| {
                        changed |= row(ui, "Random seed:", |ui| {
                            ui.add(egui::DragValue::new(&mut self.session.seed))
                                .changed()
                        });
                        changed |= row(ui, "Replicates:", |ui| {
                            let replicates =
                                egui::DragValue::new(&mut self.session.stats.replicates)
                                    .range(10..=1_000_000);
                            ui.add(replicates).changed()
                        });
                        changed |= row(ui, "Pseudocount:", |ui| {
                            let pseudocount =
                                egui::DragValue::new(&mut self.session.stats.pseudocount)
                                    .speed(0.05)
                                    .range(stamp_core::stats::PSEUDOCOUNT_RANGE);
                            ui.add(pseudocount).changed()
                        });
                        // Shown as a number of threads; every core is 0, so
                        // that it follows the computer the settings are on.
                        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
                        let mut shown = match self.threads {
                            0 => cores,
                            threads => threads.min(cores),
                        };
                        row(ui, "Threads:", |ui| {
                            let threads = egui::DragValue::new(&mut shown).range(1..=cores);
                            let hint = format!(
                                "The analyses share their work among this many threads (this \
                                 computer has {cores} cores). Fewer leave more of the computer \
                                 free; the results are the same with any number."
                            );
                            if ui.add(threads).on_hover_text(hint).changed() {
                                threads_chosen = Some(if shown == cores { 0 } else { shown });
                            }
                            false
                        });
                    });
                ui.label("The seed makes bootstrap and permutation results repeatable.");
                ui.separator();
                egui::Grid::new("preferences-display")
                    .num_columns(2)
                    .show(ui, |ui| {
                        redraw |= row(ui, "Smallest p-value reported:", |ui| {
                            let exponent =
                                egui::DragValue::new(&mut self.plot_settings.min_p_exponent)
                                    .range(-300..=-3)
                                    .prefix("1e");
                            ui.add(exponent).changed()
                        });
                        let color = |ui: &mut egui::Ui, color: &mut stamp_plot::Color| {
                            let mut rgb = [color.r, color.g, color.b];
                            let changed = ui.color_edit_button_srgb(&mut rgb).changed();
                            if changed {
                                *color = stamp_plot::Color::rgb(rgb[0], rgb[1], rgb[2]);
                            }
                            changed
                        };
                        let [sample1, sample2] = &mut self.plot_settings.sample_colors;
                        redraw |= row(ui, "Color of sample 1:", |ui| color(ui, sample1));
                        redraw |= row(ui, "Color of sample 2:", |ui| color(ui, sample2));
                        redraw |= row(ui, "Color of \"All other samples\":", |ui| {
                            color(ui, &mut self.session.other_samples_color)
                        });
                        redraw |= row(ui, "Color of axes:", |ui| {
                            color(ui, &mut self.plot_settings.axes_color)
                        });
                        redraw |= row(ui, "Show figure border:", |ui| {
                            ui.checkbox(&mut self.plot_settings.figure_border, "")
                                .on_hover_text(
                                    "Show a border, in the color of axes, along the edges \
                                     of every figure. It is shown on screen only: saved \
                                     and copied images of a plot do not have it",
                                )
                                .changed()
                        });
                        redraw |= row(ui, "Color of Unclassified:", |ui| {
                            color(ui, &mut self.plot_settings.unclassified_color)
                        });
                        let font = |ui: &mut egui::Ui, size: &mut f64| {
                            let drag = egui::DragValue::new(size)
                                .speed(0.25)
                                .range(4.0..=36.0)
                                .suffix(" pt");
                            ui.add(drag).changed()
                        };
                        let fonts = &mut self.plot_settings.fonts;
                        redraw |= row(ui, "Plot font:", |ui| {
                            let families = named(
                                &stamp_plot::text::PlotFont::ALL,
                                stamp_plot::text::PlotFont::name,
                            );
                            choose(ui, "plot-font", &mut fonts.family, &families)
                        });
                        redraw |= row(ui, "Axis label font size:", |ui| {
                            font(ui, &mut fonts.axis_label)
                        });
                        redraw |= row(ui, "Tick font size:", |ui| font(ui, &mut fonts.tick));
                        redraw |= row(ui, "Legend font size:", |ui| font(ui, &mut fonts.legend));
                    });
                ui.label("Font sizes particular to a plot are set in the Plot panel.");
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Restore defaults").clicked() {
                        restore_defaults = true;
                    }
                    restore_positions = ui
                        .button("Restore window position defaults")
                        .on_hover_text(
                            "Put the panels around the plot and the floating windows back \
                             where STAMP first opens them",
                        )
                        .clicked();
                });
            });
        if restore_positions {
            self.restore_window_positions(ctx);
        }
        if let Some(threads) = threads_chosen {
            self.set_threads(threads);
        }
        if restore_defaults {
            let defaults = Saved::default();
            self.set_threads(defaults.threads);
            self.set_color_scheme(ctx, ColorScheme::default());
            self.session.seed = defaults.seed;
            self.session.stats.replicates = defaults.replicates;
            self.session.stats.pseudocount = defaults.pseudocount;
            self.session.other_samples_color = defaults.other_samples_color;
            self.plot_settings.min_p_exponent = defaults.plots.min_p_exponent;
            self.plot_settings.sample_colors = defaults.plots.sample_colors;
            self.plot_settings.axes_color = defaults.plots.axes_color;
            self.plot_settings.figure_border = defaults.plots.figure_border;
            self.plot_settings.unclassified_color = defaults.plots.unclassified_color;
            self.plot_settings.fonts = defaults.plots.fonts;
            changed = true;
        }
        self.view_dirty |= redraw || restore_defaults;
        if changed {
            self.session.invalidate_all();
        }

        // Plots in windows of their own.
        let mut closed = Vec::new();
        let mut notice = None;
        let main_window = ctx.input(|i| i.viewport().outer_rect);
        let (samples, features) = self.marked_items();
        for (index, window) in self.plot_windows.iter_mut().enumerate() {
            let [min_width, min_height] = crate::MIN_PLOT_WINDOW_SIZE;
            let size = [
                (window.figure.width as f32 + 24.0).clamp(min_width, 1400.0),
                (window.figure.height as f32 + 60.0).clamp(min_height, 1000.0),
            ];
            // Over the main window, a step further down and across for each
            // window open before it: given no place, a window could open on
            // another monitor (W-9).
            if window.position.is_none() {
                window.position = plot_window_position(main_window, index);
            }
            let mut builder = egui::ViewportBuilder::default()
                .with_title(format!("STAMP - {}", window.title))
                .with_inner_size(size)
                .with_min_inner_size(crate::MIN_PLOT_WINDOW_SIZE);
            if let Some(position) = window.position {
                builder = builder.with_position(position);
            }
            let id = egui::ViewportId::from_hash_of(("plot-window", window.id));
            let platform = &self.platform;
            let marked = figure_painter::Marked {
                samples: &samples,
                features: &features,
            };
            let png_transparent = &mut self.png_transparent;
            ctx.show_viewport_immediate(id, builder, |ui, class| {
                let embedded = class == egui::ViewportClass::EmbeddedWindow;
                let viewport = ui.ctx().clone();
                let mut contents = |ui: &mut egui::Ui| {
                    // Saved as File > Save plot as saves the plot of the
                    // main window.
                    ui.horizontal(|ui| {
                        let png = icons::label(icons::FILE_PNG, "Save as PNG");
                        if ui.button(png).clicked() {
                            window.png_dpi = Some(platform::DEFAULT_DPI);
                        }
                        for (icon, label, extension) in [
                            (icons::FILE_SVG, "Save as SVG", "svg"),
                            (icons::FILE_PDF, "Save as PDF", "pdf"),
                        ] {
                            if ui.button(icons::label(icon, label)).clicked() {
                                let name = format!("{}.{extension}", window.file_stem);
                                if let Err(message) =
                                    save_vector_plot(platform, &window.figure, &name, &viewport)
                                {
                                    notice = Some(message);
                                }
                            }
                        }
                    });
                    let size = egui::vec2(window.figure.width as f32, window.figure.height as f32);
                    let room = ui.available_size();
                    crate::scroll_bars::show_both(ui, "plot-window", room, Some(size), |ui| {
                        let space = ui.available_size();
                        figure_painter::show(ui, &window.figure, 1.0, space, &marked);
                    });
                };
                if embedded {
                    contents(ui);
                } else {
                    egui::CentralPanel::default().show(ui, contents);
                }
                // The resolution is asked for in the plot's own window.
                if let Some(dpi) = &mut window.png_dpi {
                    let (save, cancel) = png_resolution_dialog(&viewport, dpi, png_transparent);
                    if save {
                        let figure = window.figure.clone();
                        platform.request(
                            Request::SavePng {
                                figure: Box::new(if *png_transparent {
                                    figure.without_background()
                                } else {
                                    figure
                                }),
                                dpi: *dpi,
                                name: format!("{}.png", window.file_stem),
                            },
                            &viewport,
                        );
                    }
                    if save || cancel {
                        window.png_dpi = None;
                    }
                }
                // The system draws the title bar, dark or light. A new
                // window is made with the system's own setting, and on
                // Windows the theme egui then asks for was not drawn until
                // the window lost and regained the focus (a near-black
                // title bar over a light window). Asking again once the
                // window is in front makes the system redraw it.
                if !embedded
                    && !window.title_bar_themed
                    && viewport.input(|i| i.viewport().focused) == Some(true)
                {
                    window.title_bar_themed = true;
                    let theme = match viewport.theme() {
                        egui::Theme::Dark => egui::SystemTheme::Dark,
                        egui::Theme::Light => egui::SystemTheme::Light,
                    };
                    viewport.send_viewport_cmd(egui::ViewportCommand::SetTheme(theme));
                }
                if ui.ctx().input(|i| i.viewport().close_requested()) {
                    closed.push(window.id);
                }
            });
        }
        if notice.is_some() {
            self.notice = notice;
        }
        self.plot_windows
            .retain(|window| !closed.contains(&window.id));

        assistant::window::windows(self, ctx);

        crate::wizard_ui::show(self, ctx);

        if self.show_about && self.about_icon.is_none() {
            let icon = crate::icon();
            if icon.width > 0 {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                self.about_icon =
                    Some(ctx.load_texture("stamp-icon", image, egui::TextureOptions::LINEAR));
            }
        }
        let about_icon = self.about_icon.clone();
        egui::Window::new("About STAMP")
            .open(&mut self.show_about)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.heading("STAMP");
                        ui.label(format!("Version {}", stamp_core::VERSION));
                        ui.label("");
                        ui.label(ABOUT_AUTHORS);
                        ui.label("");
                        ui.label("Released under the GNU General Public License v3.");
                        ui.label("Maps made with Natural Earth (public domain).");
                    });
                    if let Some(icon) = &about_icon {
                        ui.add(egui::Image::new(icon).fit_to_exact_size(egui::vec2(48.0, 48.0)));
                    }
                });
            });

        // A notice is modal: the window beneath is dimmed and takes no
        // clicks or hovers (whose tooltips would otherwise be drawn over
        // it) until the notice is dismissed.
        let mut dismiss = false;
        if let Some(notice) = &self.notice {
            let modal = egui::Modal::new(egui::Id::unique("stamp-notice")).show(ctx, |ui| {
                ui.set_max_width(460.0);
                ui.strong("STAMP");
                ui.add_space(4.0);
                ui.label(notice);
                ui.add_space(4.0);
                ui.button("OK").clicked()
            });
            dismiss = modal.inner || modal.should_close();
        }
        if dismiss {
            self.notice = None;
        }
    }
}

/// How many features ANCOM calls different, with the cut-off on W. The
/// rule it comes from is shown beside it, in the settings.
pub(crate) fn ancom_summary_line(result: &stamp_core::stats::ancom::AncomResult) -> String {
    let features = result.rows.len();
    let mut line = match result.cutoff {
        // The empirical cut-off need not be a whole number.
        Some(cutoff) => format!(
            "{} of {features} features differ (W of at least {})",
            result.rejected(),
            cutoff.ceil()
        ),
        None => format!("None of the {features} features differs"),
    };
    if result.left_out() > 0 {
        line.push_str(&format!(
            "; {} in fewer than {}% of samples not tested",
            result.left_out(),
            (result.min_prevalence * 1e8).round() / 1e6
        ));
    }
    line
}

/// [`ancom_summary_line`] with the rule the cut-off comes from, for text
/// read without the settings beside it.
pub(crate) fn ancom_summary_with_rule(result: &stamp_core::stats::ancom::AncomResult) -> String {
    let rule = match result.detection.share() {
        Some(share) => format!(
            "W above {:.0}% of the other features, as in ANCOM 2.1",
            share * 100.0
        ),
        None => "scikit-bio's empirical cut-off on W".to_string(),
    };
    format!("{} ({rule})", ancom_summary_line(result))
}

/// Whether a feature's name contains the text of a search box, whatever
/// the case of either. Spaces around the text do not count.
fn matches_search(feature: &str, search: &str) -> bool {
    let search = search.trim();
    search.is_empty() || feature.to_lowercase().contains(&search.to_lowercase())
}

/// The distance and treatment of the samples of the community analysis:
/// "Bray-Curtis distance, proportions, 999 permutations".
pub(crate) fn community_summary(settings: &CommunitySettings) -> String {
    let samples = match settings.normalisation {
        Normalisation::Proportions => "proportions",
        Normalisation::Rarefy => "rarefied to the smallest sample",
    };
    format!(
        "{} distance, {samples}, {} permutations",
        settings.distance.name(),
        settings.permutations
    )
}

/// The outcome of the main community tests, a line each, for the
/// Statistics panel: the tests of all the groups (or the Mantel test), how
/// many pairs of groups differ, the multi-factor PERMANOVA, and the test of
/// each diversity measure.
pub(crate) fn community_summary_lines(results: &CommunityResults) -> Vec<String> {
    use stamp_plot::community_plots;
    let mut lines: Vec<String> = Vec::new();
    if let Some(subjects) = results.subjects {
        lines.push(format!(
            "Paired: permuted and compared within the {subjects} subjects"
        ));
    }
    // Samples with no sequences cannot be rarefied, and are left empty.
    if let (Some(depth), empty @ 1..) = (results.depth, results.empty_samples) {
        lines.push(community_plots::rarefied_note(depth, empty));
    }
    // The number of permutations is in the control above these lines.
    lines.extend(
        results
            .tests
            .iter()
            .map(community_plots::groups_test_summary),
    );
    let pairs = community_plots::pairwise_permanova(results);
    if !pairs.is_empty() {
        let differ = pairs.iter().filter(|p| p.p_value_corrected <= 0.05).count();
        lines.push(format!(
            "Pairwise PERMANOVA: {differ} of {} pairs of groups differ (Holm p \u{2264} 0.05)",
            pairs.len()
        ));
    }
    if let Some(mantel) = &results.mantel {
        lines.push(if mantel.statistic.is_nan() {
            "Mantel test: undefined, the distances do not vary".to_string()
        } else {
            format!(
                "Mantel test: {} = {}, p = {}",
                results.settings.correlation.coefficient_name(),
                format_fixed(mantel.statistic, 3),
                format_p_value(mantel.p_value, -15)
            )
        });
    }
    match &results.model {
        // Refused for the data: why, where its results would be.
        Some(Err(refusal)) => lines.push(refusal.clone()),
        Some(Ok(model)) => {
            for term in &model.terms {
                let label = stamp_core::stats::community_analysis::marginal_label(term);
                lines.push(if term.statistic.is_nan() {
                    format!("PERMANOVA of {label}: adds nothing")
                } else {
                    format!(
                        "PERMANOVA of {label}: R\u{b2} = {}, p = {}",
                        format_fixed(term.r2, 3),
                        format_p_value(term.p_value, -15)
                    )
                });
            }
        }
        None => {}
    }
    // The measures of diversity under the name of the test that compared
    // them (a line ending in a colon), each as an item beneath it.
    let mut heading: Option<&str> = None;
    for test in &results.diversity {
        if !test.p_value.is_nan() {
            if heading != Some(test.test.as_str()) {
                heading = Some(test.test.as_str());
                lines.push(format!("{}:", test.test));
            }
            // The Kruskal-Wallis H test with its H and the eta-squared of
            // the groups, as above the alpha diversity plot.
            let statistics: String = test
                .statistics()
                .iter()
                .map(|part| format!("{part}, "))
                .collect();
            lines.push(format!(
                "\u{2022} {}: {statistics}{}",
                test.metric.name(),
                stamp_plot::p_values::p_value_text(&format_p_value(test.p_value, -15), None)
            ));
        }
    }
    // The test between each pair of more than two groups, which the alpha
    // diversity plot draws as brackets (and which is not adjusted for the
    // covariates).
    if let Some(post_hoc) = results.post_hoc().filter(|_| heading.is_some()) {
        lines.push(format!(
            "Post-hoc test: {}{}",
            post_hoc.name(),
            if results.adjusted_for.is_empty() {
                ""
            } else {
                " (not adjusted for the covariates)"
            }
        ));
    }
    lines
}

/// Numbers in the table are shown with six significant digits; the saved
/// table keeps full precision.
fn shorten_number(cell: &str) -> String {
    match cell.parse::<f64>() {
        Ok(value) if cell.len() > 9 && value.is_finite() => {
            let magnitude = value.abs();
            if magnitude != 0.0 && !(1e-4..1e7).contains(&magnitude) {
                format!("{value:.3e}")
            } else {
                let text = format!("{value:.6}");
                text.trim_end_matches('0').trim_end_matches('.').to_string()
            }
        }
        _ => cell.to_string(),
    }
}

/// The dialog that asks for the resolution of a PNG image of a plot, in
/// the window of `ctx`: whether Save or Cancel was clicked.
fn png_resolution_dialog(
    ctx: &egui::Context,
    dpi: &mut f64,
    transparent: &mut bool,
) -> (bool, bool) {
    let (mut save, mut cancel) = (false, false);
    egui::Window::new("Save plot as PNG")
        .collapsible(false)
        .resizable(false)
        .default_pos([420.0, 200.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Resolution of the image:");
                ui.add(
                    egui::DragValue::new(dpi)
                        .speed(5.0)
                        .range(50.0..=1200.0)
                        .suffix(" dpi"),
                );
            });
            ui.checkbox(transparent, "Transparent background")
                .on_hover_text(
                    "Leave the page clear instead of white, for a slide or poster with a \
                     background of its own",
                );
            ui.horizontal(|ui| {
                save = ui.button("Save").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
    (save, cancel)
}

/// The name of a saved plot without its extension: the profile's file name
/// without its extension (and ".gz"), an underscore, and the name of the
/// plot in lower case with underscores for spaces. Characters that a file
/// name cannot hold on Windows become underscores too.
pub fn plot_file_stem(profile_name: &str, plot_name: &str) -> String {
    let profile = profile_name.strip_suffix(".gz").unwrap_or(profile_name);
    let profile = profile.rsplit_once('.').map_or(profile, |(stem, _)| stem);
    let plot = plot_name.to_lowercase().replace(' ', "_");
    let joined = if profile.is_empty() {
        plot
    } else {
        format!("{profile}_{plot}")
    };
    let safe: String = joined
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    // Windows drops dots and spaces at the end of a name.
    let safe = safe.trim_end_matches(['.', ' ']);
    if safe.is_empty() {
        "plot".to_string()
    } else {
        safe.to_string()
    }
}

/// Where a window of its own holding a plot opens, in points on the
/// screen: over the main window (whose outer rectangle is `main_window`),
/// near its top-left corner and 30 points further on for each of `cascade`
/// windows opened before it. `None` when the main window's place is not
/// known, leaving the choice to the system.
pub fn plot_window_position(main_window: Option<egui::Rect>, cascade: usize) -> Option<egui::Pos2> {
    let main = main_window?;
    let step = 30.0 * (cascade % 8) as f32;
    Some(main.min + egui::vec2(60.0 + step, 80.0 + step))
}

/// Save `figure` as an SVG image or a PDF document, chosen by the ending of
/// `name`, through the save dialog.
fn save_vector_plot(
    platform: &platform::Platform,
    figure: &Figure,
    name: &str,
    ctx: &egui::Context,
) -> Result<(), String> {
    let bytes = platform::encode_plot(figure, name, platform::DEFAULT_DPI)?;
    platform.request(
        Request::Save {
            name: name.to_string(),
            bytes,
        },
        ctx,
    );
    Ok(())
}

impl eframe::App for StampApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Also called while the window is hidden, so that the assistant's
        // questions are still answered.
        self.serve_assistant(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.startup_frames <= FOCUS_FRAME {
            self.startup_frames += 1;
            let focused = ui.ctx().input(|i| i.viewport().focused);
            if asks_for_focus(self.startup_frames, focused) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        self.draw(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let saved = self.saved();
        eframe::set_value(storage, STORAGE_KEY, &saved);
    }
}

/// The frame of the main window after which STAMP asks once to be brought
/// to the front, if it is not: eframe shows the window after its first
/// frame, and Windows can leave a window started from Explorer behind it,
/// inactive, so that the first click and keystroke go elsewhere (W-3).
/// Windows may still refuse; it decides which window is in front.
const FOCUS_FRAME: u32 = 2;

/// Whether the main window, drawing its `frame`th frame since start-up and
/// `focused` or not as far as the system says, asks to be brought to the
/// front.
fn asks_for_focus(frame: u32, focused: Option<bool>) -> bool {
    frame == FOCUS_FRAME && focused == Some(false)
}

/// Whether a figure is what is drawn in place of a plot whose
/// calculation was cancelled.
fn is_cancelled(figure: &Figure) -> bool {
    figure.regions.is_empty()
        && figure.shapes.len() == 1
        && matches!(&figure.shapes[0], stamp_plot::Shape::Text { text, .. }
            if text == PLOT_CANCELLED)
}

/// Whether a figure is the placeholder drawn while a plot is computed or
/// after its calculation was cancelled.
fn is_placeholder(figure: &Figure) -> bool {
    figure.regions.is_empty()
        && figure.shapes.len() == 1
        && matches!(&figure.shapes[0], stamp_plot::Shape::Text { text, .. }
            if text == plots::COMPUTING || text == PLOT_CANCELLED)
}

/// What a job is doing, with its count when it has one:
/// "PERMANOVA 412/999".
fn progress_text(stage: &str, (done, total): (usize, usize)) -> String {
    let stage = if stage.is_empty() { "Computing" } else { stage };
    if total > 0 {
        format!("{stage} {}/{total}", done.min(total))
    } else {
        format!("{stage}...")
    }
}

/// A STAMP profile from files that can be loaded at once (a STAMP profile,
/// or one or more profiles written by one profiler): its name,
/// its text, and a hint to add should loading it fail. `None` for a single
/// file that first needs choices (BIOM, mothur); `Err` holds the message
/// for the user.
type ProfileText = Result<(String, String, Option<&'static str>), String>;

/// A notice naming the files of a directory that were skipped, the first
/// few by name: files that are not profiles, or not of the format `only`.
fn skipped_note(skipped: &[String], only: Option<ProfilerFormat>) -> Option<String> {
    const SHOWN: usize = 5;
    let (one, several) = match only {
        Some(format) => (
            format!("{} profile", format.name()),
            format!("{} profiles", format.name()),
        ),
        None => ("profile".to_string(), "profiles".to_string()),
    };
    let (first, rest) = skipped.split_at(skipped.len().min(SHOWN));
    let names = first.join(", ");
    match (first.len(), rest.len()) {
        (0, _) => None,
        (1, 0) => Some(format!("Skipped 1 file that is not a {one}: {names}.")),
        (n, 0) => Some(format!(
            "Skipped {n} files that are not {several}: {names}."
        )),
        (n, more) => Some(format!(
            "Skipped {} files that are not {several}: {names} and {more} more.",
            n + more
        )),
    }
}

/// What is said when a profiler's file opened on its own holds a single
/// sample, should loading it fail.
const ONE_SAMPLE_HINT: &str = "This file holds one sample: choose the files of all samples \
     together, or use File > Load profile directory.";

/// The text of the profile in files chosen together: one file in a format
/// read without choices, or profiles written by one profiler, which are
/// combined. `None` for a BIOM table or mothur file, which need choices
/// first.
fn profile_text(files: &[OpenedFile]) -> Option<ProfileText> {
    use stamp_core::import::{biom, profiler, NamedText};
    let texts: Vec<String> = files.iter().map(OpenedFile::text).collect();
    let named: Vec<NamedText<'_>> = files
        .iter()
        .zip(&texts)
        .map(|(file, text)| NamedText {
            name: &file.name,
            text,
        })
        .collect();
    let single = match files {
        [file] => Some(file),
        _ => None,
    };
    match profiler::combine(&named) {
        Ok(Some((format, spf))) => {
            let name = match single {
                Some(file) => file.name.clone(),
                None => format!("{} {} profiles", files.len(), format.name()),
            };
            // The values that end the first row, one per sample.
            let samples = spf.lines().nth(1).map_or(0, |row| {
                row.split('\t')
                    .rev()
                    .take_while(|cell| cell.parse::<f64>().is_ok())
                    .count()
            });
            let hint = (single.is_some() && samples == 1).then_some(ONE_SAMPLE_HINT);
            return Some(Ok((name, spf, hint)));
        }
        Err(error) => {
            let name = single.map_or("the files", |file| file.name.as_str());
            return Some(Err(format!("Could not load {name}:\n{error}")));
        }
        Ok(None) => {}
    }
    match single {
        Some(file) if biom::looks_like_biom(&file.bytes) || file.is_mothur_taxonomy() => None,
        Some(file) if stamp_core::profile_tree::is_binary(&texts[0]) => Some(Err(format!(
            "Could not load {}:\n{}",
            file.name,
            stamp_core::profile_tree::NOT_TEXT
        ))),
        Some(file) if !looks_like_spf(&texts[0]) && !has_spf_extension(&file.name) => None,
        Some(file) => Some(Ok((file.name.clone(), texts[0].clone(), None))),
        None => Some(Err(format!(
            "Several files can be loaded together only if they are profiles written by {}, or \
             function tables exported from IMG/M. Choose a single file for other formats.",
            stamp_core::import::PROFILERS
        ))),
    }
}

/// True if `name` ends with `.spf` (optionally followed by `.gz`).
fn has_spf_extension(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let base = lower.strip_suffix(".gz").unwrap_or(&lower);
    base.ends_with(".spf")
}

/// True if a text looks like a STAMP profile (`.spf`): a tab-separated header
/// and first data row with the same number of columns (at least two) and at
/// least one numeric sample column after the first column.
fn looks_like_spf(text: &str) -> bool {
    let mut lines = stamp_core::text::lines(text)
        .into_iter()
        .filter(|line| !stamp_core::text::strip(line).is_empty());
    let (Some(header), Some(first)) = (lines.next(), lines.next()) else {
        return false;
    };
    let h_cells = stamp_core::text::cells(header);
    let f_cells = stamp_core::text::cells(first);
    if h_cells.len() < 2 || f_cells.len() != h_cells.len() {
        return false;
    }
    f_cells[1..]
        .iter()
        .any(|cell| stamp_core::text::parse_float(cell).is_some())
}

/// True if a single file's format is recognised as a profiler output or a
/// STAMP profile (`.spf`), or is binary non-BIOM data that cannot be a text
/// profile, without needing user input.
fn file_format_known(file: &OpenedFile) -> bool {
    let end = file
        .bytes
        .len()
        .min(stamp_core::import::profiler::DETECTION_BYTES);
    let start = stamp_core::text::decode(&file.bytes[..end]);
    ProfilerFormat::detect(&start).is_some()
        || looks_like_spf(&start)
        || has_spf_extension(&file.name)
        || stamp_core::profile_tree::is_binary(&start)
}

fn add_hint(notice: &mut Option<String>, hint: Option<&str>) {
    if let (Some(notice), Some(hint)) = (notice, hint) {
        notice.push('\n');
        notice.push_str(hint);
    }
}

/// A profile being read from files in a job.
struct Loading {
    label: String,
    job: Job<Result<(String, stamp_core::ProfileTree), String>>,
    /// When the job started, in the time of the user interface, once known.
    started: Option<f64>,
    /// Shown once the profile has loaded, such as the files that were
    /// skipped.
    note: Option<String>,
}

impl Loading {
    /// Do `read` in a job, saying `label` meanwhile.
    fn start(
        label: String,
        read: impl FnOnce() -> Result<(String, stamp_core::ProfileTree), String> + Send + 'static,
    ) -> Loading {
        let mut read = Some(read);
        let mut announced = false;
        let job = Job::spawn_steps(move |_, _| {
            if !std::mem::replace(&mut announced, true) {
                return None;
            }
            read.take().map(|read| read())
        });
        Loading {
            label,
            job,
            started: None,
            note: None,
        }
    }
}

/// The results table: which rows of the current analysis's results it
/// shows, and its headings. With a column for every sample it runs to
/// millions of cells for large profiles, which took seconds to format and
/// a lot of memory to keep, while a few dozen rows are in view: cells are
/// formatted as rows are drawn, sorted by or saved.
#[derive(Default)]
struct ResultsTable {
    headings: Vec<String>,
    /// Indices into the rows of the results, in the order found, and the
    /// feature of each, found the first time they are needed (the table
    /// is shown, sorted or saved) rather than whenever the results change.
    shown: std::cell::OnceCell<(Vec<usize>, Vec<String>)>,
    /// The cells of rows drawn, by position in `rows`.
    cells: std::cell::RefCell<std::collections::HashMap<usize, std::rc::Rc<Vec<String>>>>,
    /// The whole table, once asked for ([`StampApp::results_table`]).
    whole: Option<Table>,
}

/// How many rows of the results table keep their formatted cells.
const RESULTS_ROWS_KEPT: usize = 2000;

/// The zoom of "Fit": the largest, up to the largest zoom that can be
/// chosen (400%), at which `figure` fits in `room` (points); 1 until the
/// room is known. Never below 0.05, so that a plot in a tiny area is still
/// drawn.
fn fit_zoom(room: egui::Vec2, figure: &Figure) -> f32 {
    let (width, height) = (figure.width as f32, figure.height as f32);
    if room.x <= 0.0 || room.y <= 0.0 || width <= 0.0 || height <= 0.0 {
        return 1.0;
    }
    // A little under the exact share, so that rounding to whole pixels does
    // not make the plot a pixel too large and bring up the scroll bars.
    let zoom = (room.x / width).min(room.y / height) * 0.999;
    zoom.clamp(0.05, MAX_ZOOM)
}

/// A zoom typed as a percentage, with or without the % sign.
fn parse_zoom(text: &str) -> Option<f64> {
    let number = text.trim().trim_end_matches('%').trim();
    number
        .parse::<f64>()
        .ok()
        .filter(|percent| percent.is_finite())
        .map(|percent| percent / 100.0)
}

/// Where the width of a group of controls beneath the plot is kept between
/// frames.
fn group_width_id(group: &str) -> egui::Id {
    egui::Id::unique(("plot-bar-group-width", group))
}

/// Keeps the width a group of controls beneath the plot took, drawn from
/// `start` (the cursor before it) to the cursor now, so that the next frame
/// knows how much room it needs. A group that was itself split across rows
/// says nothing about its width and is not kept.
fn remember_width(ui: &egui::Ui, group: &str, start: egui::Rect) {
    let end = ui.cursor();
    if end.top() != start.top() {
        return;
    }
    let width = end.left() - start.left();
    let id = group_width_id(group);
    let old = ui.ctx().data(|d| d.get_temp::<f32>(id));
    if old.is_none_or(|old| (old - width).abs() > 0.5) {
        ui.ctx().data_mut(|d| d.insert_temp(id, width));
        // The row may now fit, or no longer fit, in a different way.
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_window_asks_once_for_the_focus_it_lacks() {
        use super::{asks_for_focus, FOCUS_FRAME};
        assert!(asks_for_focus(FOCUS_FRAME, Some(false)));
        assert!(!asks_for_focus(FOCUS_FRAME, Some(true)));
        assert!(!asks_for_focus(FOCUS_FRAME, None));
        assert!(!asks_for_focus(FOCUS_FRAME + 1, Some(false)));
        assert!(!asks_for_focus(1, Some(false)));
    }

    /// Saved plots are named after the data and the plot, in a form any
    /// system takes as a file name.
    #[test]
    fn saved_plots_are_named_after_the_data_and_the_plot() {
        use super::plot_file_stem;
        assert_eq!(
            plot_file_stem("Enterotypes.profile.spf", "Extended error bar plot"),
            "Enterotypes.profile_extended_error_bar_plot"
        );
        assert_eq!(
            plot_file_stem("glacier.biom.gz", "PCA plot"),
            "glacier_pca_plot"
        );
        assert_eq!(plot_file_stem("", "Box plot"), "box_plot");
        assert_eq!(
            plot_file_stem("a.tsv", "Ratio: A/B <log>?"),
            "a_ratio__a_b__log__"
        );
        assert_eq!(plot_file_stem("", "..."), "plot");
    }

    /// A window of its own holding a plot opens over the main window, each
    /// a step further on than the one before.
    #[test]
    fn plot_windows_open_over_the_main_window() {
        use super::plot_window_position;
        use eframe::egui::{pos2, Rect};
        assert_eq!(plot_window_position(None, 0), None);
        // The main window on a second monitor, to the right of the first.
        let main = Rect::from_min_size(pos2(2560.0, 0.0), eframe::egui::vec2(1280.0, 800.0));
        let first = plot_window_position(Some(main), 0).unwrap();
        let second = plot_window_position(Some(main), 1).unwrap();
        assert!(main.contains(first) && main.contains(second));
        assert!(second.x > first.x && second.y > first.y);
    }

    #[test]
    fn a_zoom_is_typed_as_a_percentage() {
        assert_eq!(super::parse_zoom("150"), Some(1.5));
        assert_eq!(super::parse_zoom(" 80 % "), Some(0.8));
        assert_eq!(super::parse_zoom("115%"), Some(1.15));
        assert_eq!(super::parse_zoom("big"), None);
        assert_eq!(super::parse_zoom("inf"), None);
    }

    use super::*;

    #[test]
    fn tables_sort_by_a_clicked_column() {
        let rows = [
            ["beta", "0.5", "x"],
            ["Alpha", "< 1e-15", "x"],
            ["gamma", "0.03", "x"],
            ["delta", "nan", "x"],
        ];
        let cell = |row: usize, column: usize| rows[row][column];
        let mut sort = SortState::default();
        assert_eq!(sort.order(4, cell), [0, 1, 2, 3]);

        // Text ignores case; a second click reverses the order.
        sort.click(0);
        assert_eq!(sort.order(4, cell), [1, 0, 3, 2]);
        sort.click(0);
        assert_eq!(sort.order(4, cell), [2, 3, 0, 1]);

        // Numbers sort by value, a bound by its bound, and nan (an
        // undefined value, such as an eta-squared) last either way.
        sort.click(1);
        assert_eq!(sort.order(4, cell), [1, 2, 0, 3]);
        sort.click(1);
        assert_eq!(sort.order(4, cell), [0, 2, 1, 3]);

        // Equal cells keep their order.
        sort.click(2);
        assert_eq!(sort.order(4, cell), [0, 1, 2, 3]);
        assert_eq!(
            compare_cells("10", "9"),
            std::cmp::Ordering::Greater,
            "numbers are not compared as text"
        );
    }

    #[test]
    fn table_numbers_are_shortened_for_display() {
        assert_eq!(shorten_number("0.123456789012"), "0.123457");
        assert_eq!(shorten_number("1.1420258496325005e-18"), "1.142e-18");
        assert_eq!(shorten_number("12345.678901234"), "12345.678901");
        assert_eq!(shorten_number("5"), "5");
        assert_eq!(shorten_number("Bacteroides"), "Bacteroides");
        assert_eq!(shorten_number("0.5"), "0.5");
    }

    #[test]
    fn count_filters_translate_to_the_core_filters() {
        let mut filter = CountFilterUi::default();
        assert_eq!(filter.sample(), None);
        assert_eq!(filter.group(), None);
        filter.enabled = true;
        filter.first = 5.0;
        filter.second = 7.0;
        assert_eq!(filter.sample(), Some(SampleCountFilter::Maximum(5.0)));
        filter.kind = 2;
        assert_eq!(
            filter.sample(),
            Some(SampleCountFilter::Independent(5.0, 7.0))
        );
        // The kinds are listed in STAMP v2's order.
        assert_eq!(GROUP_COUNT_KINDS[2], "independent, maximum");
        assert_eq!(
            filter.group(),
            Some(GroupCountFilter::IndependentMaximum(5.0, 7.0))
        );
        filter.kind = 3;
        assert_eq!(
            filter.group(),
            Some(GroupCountFilter::IndependentMinimum(5.0, 7.0))
        );
    }

    #[test]
    fn filters_start_as_in_stamp_v2() {
        let filters = starting_filters();
        for filter in &filters {
            assert!(filter.p_enabled && filter.p_value == 0.05);
            assert!(!filter.sequences.enabled && !filter.effect1_enabled);
            assert_eq!(
                (filter.sequences.first, filter.sequences.second),
                (5.0, 5.0)
            );
            assert_eq!(filter.parent_sequences.first, 1.0);
            assert_eq!(filter.effect2_minimum, 2.0);
            assert_eq!(filter.operator, FilterOperator::Or);
        }
        assert_eq!(
            filters[mode_slot(Mode::MultipleGroups)].effect1_minimum,
            0.8
        );
        assert_eq!(filters[mode_slot(Mode::TwoGroups)].effect1_minimum, 1.0);
        assert_eq!(filters[mode_slot(Mode::TwoSamples)].effect1_minimum, 1.0);
    }

    #[test]
    fn filter_controls_reach_the_session() {
        let mut app = StampApp::new(&egui::Context::default());
        app.load_example();

        let groups = &mut app.filters[mode_slot(Mode::TwoGroups)];
        groups.p_enabled = true;
        groups.p_value = 0.01;
        groups.parent_sequences = CountFilterUi {
            enabled: true,
            kind: 1,
            first: 500.0,
            second: 0.0,
        };
        groups.sequences = CountFilterUi {
            enabled: true,
            kind: 3,
            first: 10.0,
            second: 20.0,
        };
        let samples = &mut app.filters[mode_slot(Mode::TwoSamples)];
        samples.parent_sequences = CountFilterUi {
            enabled: true,
            kind: 2,
            first: 3.0,
            second: 4.0,
        };
        app.apply_filters();

        let filter = &app.session.groups.filter;
        assert_eq!(filter.significance, Some(0.01));
        assert_eq!(
            filter.parent_sequences,
            Some(GroupCountFilter::Minimum(500.0))
        );
        assert_eq!(
            filter.sequences,
            Some(GroupCountFilter::IndependentMinimum(10.0, 20.0))
        );
        assert_eq!(
            app.session.samples.filter.parent_sequences,
            Some(SampleCountFilter::Independent(3.0, 4.0))
        );
        assert_eq!(app.session.samples.filter.sequences, None);
    }
}
