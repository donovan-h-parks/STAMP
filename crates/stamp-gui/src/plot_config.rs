//! The Plot panel (v2's "Configure plot" window): the settings of the plot
//! being shown.
//!
//! Changes apply as they are made, so their effect can be seen at once.

use eframe::egui;
use stamp_core::stats::cluster::Linkage;
use stamp_core::stats::co_occurrence::FeatureRanking;
use stamp_core::stats::correlation::CorrelationMethod;
use stamp_core::stats::diversity::AlphaMetric;
use stamp_core::stats::group_summary::GroupStatistic;
use stamp_core::stats::prevalence::MeanOver;
use stamp_plot::axes::{ColorRange, LegendPosition};
use stamp_plot::co_occurrence_plot::View;
use stamp_plot::community_plots::{DistanceBoxes, OrdinationMethod};
use stamp_plot::composition;
use stamp_plot::correlation_plot;
use stamp_plot::extended_error_bar::{self, SortBy};
use stamp_plot::feature_plots::{
    BarOrder, BoxLayout, BoxOptions, BoxStyle, Field, GroupOrder as BoxGroupOrder,
};
use stamp_plot::group_heatmap::{ColumnOrder as GroupOrder, NumberFormat, Scale};
use stamp_plot::heatmap::{ColorMap, Order};
use stamp_plot::histogram::Inset;
use stamp_plot::ordination_plot;
use stamp_plot::prevalence_plot::View as PrevalenceView;
use stamp_plot::rank_abundance;
use stamp_plot::rarefaction;
use stamp_plot::sample_plots::{BarField, ProfileOrder};
use stamp_plot::scatter::Spread;
use stamp_plot::shared_features;
use stamp_plot::volcano;

use crate::app::choose;
use crate::drop_down;
use crate::plots::{BoxFeatures, Grid, HeatmapColumns, PlotKind, PlotSettings};
use crate::session::Mode;

/// The ways a box plot shows the samples of a group.
const BOX_STYLES: [(BoxStyle, &str); 3] = [
    (BoxStyle::Box, "Box"),
    (BoxStyle::Violin, "Violin"),
    (BoxStyle::Swarm, "Swarm"),
];

/// The choices of "Labels for:": what the names beneath bars or columns
/// name.
fn label_choices() -> Vec<(composition::Labels, &'static str)> {
    composition::Labels::ALL
        .iter()
        .map(|&labels| (labels, labels.name()))
        .collect()
}

/// The choice of the co-occurrence scatter plot's second feature that
/// leaves it to the correlations.
const MOST_CORRELATED: &str = "Most strongly correlated";
/// The first choice of what names the columns of the distance heatmap: the
/// samples themselves, not a metadata field.
pub const SAMPLE_NAMES: &str = "Sample names";

/// The rows of a settings grid. Each method adds one labelled row and
/// records whether its value changed.
struct Rows<'a> {
    ui: &'a mut egui::Ui,
    changed: bool,
    /// Tells apart controls with the same label in different groups.
    salt: &'a str,
    /// The plot whose settings these are, which tells apart the state of
    /// "Fit to window" of the plots.
    plot: egui::Id,
    /// Controls added while this is set are switched off.
    disabled: bool,
    /// The plot area and the figure shown, for "Fit to window".
    fit: Option<Fit>,
}

impl Rows<'_> {
    fn number(
        &mut self,
        label: &str,
        value: &mut f64,
        speed: f64,
        range: std::ops::RangeInclusive<f64>,
    ) {
        self.text(label);
        let drag = egui::DragValue::new(value).speed(speed).range(range);
        self.changed |= self.put(drag);
        self.ui.end_row();
    }

    /// A number with its unit written in the box after it, such as
    /// "50 %": `unit` includes any space before it.
    fn measure(
        &mut self,
        label: &str,
        value: &mut f64,
        speed: f64,
        range: std::ops::RangeInclusive<f64>,
        unit: &str,
    ) {
        self.text(label);
        let drag = egui::DragValue::new(value)
            .speed(speed)
            .range(range)
            .suffix(unit);
        self.changed |= self.put(drag);
        self.ui.end_row();
    }

    fn measure_if(
        &mut self,
        enabled: bool,
        label: &str,
        value: &mut f64,
        speed: f64,
        range: std::ops::RangeInclusive<f64>,
        unit: &str,
    ) {
        self.when(enabled, |rows| {
            rows.measure(label, value, speed, range, unit)
        });
    }

    /// A length in inches.
    fn inches(&mut self, label: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>) {
        self.text(label);
        let drag = egui::DragValue::new(value)
            .speed(0.05)
            .range(range)
            .suffix(" in");
        self.changed |= self.put(drag);
        self.ui.end_row();
    }

    /// A font size in points.
    fn font(&mut self, label: &str, value: &mut f64) {
        self.text(label);
        let drag = egui::DragValue::new(value)
            .speed(0.25)
            .range(4.0..=36.0)
            .suffix(" pt");
        self.changed |= self.put(drag);
        self.ui.end_row();
    }

    /// A font size whose label is a tick box that shows or hides the text
    /// it sizes ("Sample names"); the size is greyed out while it is off.
    fn font_check(&mut self, label: &str, shown: &mut bool, value: &mut f64) {
        self.changed |= self.label_check(shown, label);
        let on = *shown;
        self.when(on, |rows| {
            let drag = egui::DragValue::new(value)
                .speed(0.25)
                .range(4.0..=36.0)
                .suffix(" pt");
            rows.changed |= rows.put(drag);
        });
        self.ui.end_row();
    }

    fn font_check_if(&mut self, enabled: bool, label: &str, shown: &mut bool, value: &mut f64) {
        self.when(enabled, |rows| rows.font_check(label, shown, value));
    }

    /// The width and height of a figure, each with "Fit to window".
    fn size(&mut self, width: &mut f64, height: &mut f64) {
        self.fitted("Width:", width, 2.0..=40.0, FitAxis::Across);
        self.fitted("Height:", height, 2.0..=40.0, FitAxis::Down);
    }

    /// The width and height of a plot whose shape is fixed (a square of
    /// cells), which cannot both be met. Each box shows the size the
    /// figure has. The one set last decides how large the plot is drawn
    /// (`sized_by`); the other follows from it and shows what it came to,
    /// and setting it makes it the one that decides. "Fit to window"
    /// beside either fits the whole plot, across and down.
    fn shaped_size(
        &mut self,
        width: &mut f64,
        height: &mut f64,
        sized_by: &mut stamp_plot::axes::SizedBy,
    ) {
        use stamp_plot::axes::SizedBy;
        let drawn = self.fit.map(|fit| {
            let inches = |points: f64| (points / 72.0 * 100.0).round() / 100.0;
            (inches(fit.figure.0), inches(fit.figure.1))
        });
        for across in [true, false] {
            let (label, value, decides) = if across {
                ("Width:", &mut *width, SizedBy::Width)
            } else {
                ("Height:", &mut *height, SizedBy::Height)
            };
            // What follows shows the figure's size, whatever that is.
            // (So does a length that is switched off: the figure is
            // then sized some other way.)
            let followed = drawn.filter(|_| self.disabled || *sized_by != decides);
            let (shown, range) = match followed {
                Some(drawn) => (if across { drawn.0 } else { drawn.1 }, 0.0..=1000.0),
                None => (*value, 2.0..=40.0),
            };
            let mut length = shown;
            self.fitted(label, &mut length, range, FitAxis::Both);
            if length != shown {
                *value = length.clamp(2.0, 40.0);
                *sized_by = decides;
            }
        }
    }

    /// A length in inches that decides the size of the figure, with a "Fit
    /// to window" button beside it: pressed, it sets the length so the plot
    /// just fits the plot area along `axis`, with a margin of
    /// [`FIT_MARGIN`] at each side. The first step assumes the figure
    /// scales in proportion; later steps, one per redraw, correct for parts
    /// of the figure that do not (labels, legends, a row height times the
    /// number of rows).
    fn fitted(
        &mut self,
        label: &str,
        value: &mut f64,
        range: std::ops::RangeInclusive<f64>,
        axis: FitAxis,
    ) {
        self.text(label);
        let enabled = !self.disabled;
        let fit = self.fit;
        let id = egui::Id::unique(("fit-to-window", self.plot, self.salt, label));
        let mut changed = false;
        self.ui.horizontal(|ui| {
            let drag = egui::DragValue::new(value)
                .speed(if *range.end() > 2.0 { 0.05 } else { 0.005 })
                .range(range.clone())
                .suffix(" in");
            // Every length box as wide as the widest value any can show, so
            // that the boxes are the same size and the buttons beside them
            // line up.
            let font = egui::TextStyle::Button.resolve(ui.style());
            let widest = ui
                .painter()
                .layout_no_wrap(WIDEST_LENGTH.to_string(), font, egui::Color32::PLACEHOLDER)
                .size()
                .x;
            let size = egui::vec2(
                widest + 2.0 * ui.spacing().button_padding.x,
                ui.spacing().interact_size.y,
            );
            changed |= ui
                .add_enabled_ui(enabled, |ui| ui.add_sized(size, drag))
                .inner
                .changed();
            let excess = fit.and_then(|f| f.excess(axis));
            let direction = match axis {
                FitAxis::Across => "across",
                FitAxis::Down => "down",
                FitAxis::Both => "across and down",
            };
            let button = ui
                .add_enabled(
                    enabled && excess.is_some(),
                    egui::Button::new("Fit to window"),
                )
                .on_hover_text(format!(
                    "Make the plot just fit the plot area {direction}, with a small margin"
                ))
                .on_disabled_hover_text("Shown once the plot is drawn");
            let step = |ui: &egui::Ui,
                        value: &mut f64,
                        next: f64,
                        (start, from): (f64, (f64, f64)),
                        generation,
                        steps| {
                let next = round_length(next, &range);
                if next == *value {
                    ui.data_mut(|d| d.remove::<FitInProgress>(id));
                    return false;
                }
                let progress = FitInProgress {
                    start,
                    before: from,
                    set: next,
                    generation,
                    steps,
                };
                ui.data_mut(|d| d.insert_temp(id, progress));
                // The next step is taken once the plot is drawn at this
                // length, in a frame that nothing else may ask for.
                ui.ctx().request_repaint();
                *value = next;
                true
            };
            if let (true, Some(excess), Some(fit)) = (button.clicked(), excess, fit) {
                changed |= step(
                    ui,
                    value,
                    *value / excess,
                    (*value, (*value, excess)),
                    fit.generation,
                    1,
                );
            } else if let Some(progress) = ui.data(|d| d.get_temp::<FitInProgress>(id)) {
                // A later step, once the figure is drawn from the last one.
                let redrawn = fit.filter(|f| f.generation > progress.generation);
                if !enabled || *value != progress.set || progress.steps >= FIT_STEPS || changed {
                    ui.data_mut(|d| d.remove::<FitInProgress>(id));
                } else if let (Some(fit), Some(excess)) = (redrawn, excess) {
                    if (excess - 1.0).abs() < 0.002 {
                        ui.data_mut(|d| d.remove::<FitInProgress>(id));
                    } else if (excess - progress.before.1).abs() < 1e-6 {
                        // The figure is the size it was: this length does
                        // not decide it (a plot whose shape is fixed is
                        // as large as its other length allows). The
                        // setting goes back to what it was.
                        ui.data_mut(|d| d.remove::<FitInProgress>(id));
                        *value = progress.start;
                        changed = true;
                    } else {
                        let next = next_length(progress.before, (*value, excess));
                        let from = (progress.start, (*value, excess));
                        changed |= step(ui, value, next, from, fit.generation, progress.steps + 1);
                    }
                }
            }
        });
        self.changed |= changed;
        self.ui.end_row();
    }

    fn fitted_if(
        &mut self,
        enabled: bool,
        label: &str,
        value: &mut f64,
        range: std::ops::RangeInclusive<f64>,
        axis: FitAxis,
    ) {
        self.when(enabled, |rows| rows.fitted(label, value, range, axis));
    }

    fn count(&mut self, label: &str, value: &mut usize, range: std::ops::RangeInclusive<usize>) {
        self.text(label);
        self.changed |= self.put(egui::DragValue::new(value).range(range));
        self.ui.end_row();
    }

    /// A label, faded if the controls are switched off. Labels are
    /// right-aligned in the first column, so that each ends beside its
    /// control.
    fn text(&mut self, label: &str) {
        let enabled = !self.disabled;
        self.label_cell(|ui| ui.add_enabled(enabled, egui::Label::new(label)));
    }

    /// The first column of a row, its contents right-aligned. A grid cell
    /// is as wide as its column was when last drawn, so the contents end
    /// at the column's right edge.
    fn label_cell<R>(&mut self, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        self.ui
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), add)
            .inner
    }

    /// A tick box that serves as the label of the control beside it, such
    /// as "Custom axis limits" with its limits. Returns true if it changed.
    fn label_check(&mut self, value: &mut bool, label: &str) -> bool {
        let enabled = !self.disabled;
        self.label_cell(|ui| {
            ui.add_enabled(enabled, egui::Checkbox::new(value, label))
                .changed()
        })
    }

    /// A control, switched off if the controls are. Returns true if its
    /// value changed.
    fn put(&mut self, widget: impl egui::Widget) -> bool {
        self.ui.add_enabled(!self.disabled, widget).changed()
    }

    /// Run `add` with the controls it adds switched off unless `enabled`.
    /// An option that depends on another stays in view this way.
    fn when(&mut self, enabled: bool, add: impl FnOnce(&mut Rows)) {
        let before = self.disabled;
        self.disabled |= !enabled;
        add(self);
        self.disabled = before;
    }

    fn number_if(
        &mut self,
        enabled: bool,
        label: &str,
        value: &mut f64,
        speed: f64,
        range: std::ops::RangeInclusive<f64>,
    ) {
        self.when(enabled, |rows| rows.number(label, value, speed, range));
    }

    fn inches_if(
        &mut self,
        enabled: bool,
        label: &str,
        value: &mut f64,
        range: std::ops::RangeInclusive<f64>,
    ) {
        self.when(enabled, |rows| rows.inches(label, value, range));
    }

    fn count_if(
        &mut self,
        enabled: bool,
        label: &str,
        value: &mut usize,
        range: std::ops::RangeInclusive<usize>,
    ) {
        self.when(enabled, |rows| rows.count(label, value, range));
    }

    fn font_if(&mut self, enabled: bool, label: &str, value: &mut f64) {
        self.when(enabled, |rows| rows.font(label, value));
    }

    fn check_if(&mut self, enabled: bool, label: &str, value: &mut bool) {
        self.when(enabled, |rows| rows.check(label, value));
    }

    fn choice_if<T: PartialEq + Clone>(
        &mut self,
        enabled: bool,
        label: &str,
        value: &mut T,
        options: &[(T, &str)],
    ) {
        self.when(enabled, |rows| rows.choice(label, value, options));
    }

    /// A line of text, such as a name.
    fn line(&mut self, label: &str, value: &mut String) {
        self.text(label);
        // Named, so that rows shown or hidden above it as the text changes
        // do not take its focus away.
        let edit = egui::TextEdit::singleline(value)
            .id_salt((self.salt, label))
            .desired_width(170.0);
        self.changed |= self.put(edit);
        self.ui.end_row();
    }

    /// Lines of text, such as names one per line.
    fn lines(&mut self, label: &str, value: &mut String) {
        self.lines_hint(label, value, "");
    }

    /// [`Rows::lines`] with `hint` written faintly in the box while it is
    /// empty, saying how else to fill it.
    fn lines_hint(&mut self, label: &str, value: &mut String, hint: &str) {
        self.text(label);
        let edit = egui::TextEdit::multiline(value)
            .id_salt((self.salt, label))
            .hint_text(hint)
            .desired_rows(3)
            .desired_width(170.0);
        self.changed |= self.put(edit);
        self.ui.end_row();
    }

    /// A tick box of its own: its label in the first column, right-aligned
    /// like every other label, and the box alone in the column of the
    /// controls, lined up with them. Clicking the label ticks the box too.
    fn check(&mut self, label: &str, value: &mut bool) {
        self.check_hint(label, value, None);
    }

    /// [`Rows::check`] with a tooltip that says more than the label.
    fn check_hint(&mut self, label: &str, value: &mut bool, hint: Option<&str>) {
        let enabled = !self.disabled;
        let text = format!("{label}:");
        let clicked = self.label_cell(|ui| {
            let label = egui::Label::new(text).sense(egui::Sense::click());
            let response = ui.add_enabled(enabled, label);
            match hint {
                Some(hint) => response.on_hover_text(hint).on_disabled_hover_text(hint),
                None => response,
            }
            .clicked()
        });
        if clicked {
            *value = !*value;
            self.changed = true;
        }
        let response = self
            .ui
            .add_enabled(enabled, egui::Checkbox::without_text(value));
        self.changed |= match hint {
            Some(hint) => response.on_hover_text(hint).on_disabled_hover_text(hint),
            None => response,
        }
        .changed();
        self.ui.end_row();
    }

    fn choice<T: PartialEq + Clone>(&mut self, label: &str, value: &mut T, options: &[(T, &str)]) {
        self.text(label);
        let options: Vec<(T, String)> = options
            .iter()
            .map(|(option, name)| (option.clone(), name.to_string()))
            .collect();
        let id = format!("config-{}-{label}", self.salt);
        let mut changed = false;
        self.ui.add_enabled_ui(!self.disabled, |ui| {
            changed = choose(ui, &id, value, &options);
        });
        self.changed |= changed;
        self.ui.end_row();
    }

    /// A value that is either chosen automatically or set by hand.
    fn optional(
        &mut self,
        label: &str,
        value: &mut Option<f64>,
        default: f64,
        speed: f64,
        range: std::ops::RangeInclusive<f64>,
    ) {
        self.optional_or(label, value, default, speed, range, "automatic");
    }

    /// A value that is set by hand or left out, `off` saying what is done
    /// without it.
    fn optional_or(
        &mut self,
        label: &str,
        value: &mut Option<f64>,
        default: f64,
        speed: f64,
        range: std::ops::RangeInclusive<f64>,
        off: &str,
    ) {
        self.optional_unit(label, value, default, speed, range, off, "");
    }

    /// [`Rows::optional_or`] with a unit written in the box after the
    /// value (see [`Rows::measure`]).
    #[allow(clippy::too_many_arguments)]
    fn optional_unit(
        &mut self,
        label: &str,
        value: &mut Option<f64>,
        default: f64,
        speed: f64,
        range: std::ops::RangeInclusive<f64>,
        off: &str,
        unit: &str,
    ) {
        let mut set = value.is_some();
        if self.label_check(&mut set, label) {
            *value = set.then_some(default);
            self.changed = true;
        }
        match value {
            Some(number) => {
                let drag = egui::DragValue::new(number)
                    .speed(speed)
                    .range(range)
                    .suffix(unit);
                self.changed |= self.put(drag);
            }
            None => {
                self.ui.weak(off);
            }
        }
        self.ui.end_row();
    }

    /// A whole number that is set by hand or left out, `off` saying what
    /// is done without it.
    fn optional_count(
        &mut self,
        label: &str,
        value: &mut Option<usize>,
        default: usize,
        range: std::ops::RangeInclusive<usize>,
        off: &str,
    ) {
        let mut set = value.is_some();
        if self.label_check(&mut set, label) {
            *value = set.then_some(default);
            self.changed = true;
        }
        match value {
            Some(number) => {
                self.changed |= self.put(egui::DragValue::new(number).range(range));
            }
            None => {
                self.ui.weak(off);
            }
        }
        self.ui.end_row();
    }

    /// The angle of names beneath bars or columns, in degrees from level,
    /// or `off` (how they are written without one). A row of the Styling
    /// group in every plot, which the tests that draw every plot's
    /// settings hold to.
    fn angle(&mut self, value: &mut Option<f64>, off: &str) {
        self.angle_of("Label angle:", value, off);
    }

    /// [`Rows::angle`] under a label that says which names are turned,
    /// where a plot has names of more than one kind.
    fn angle_of(&mut self, label: &str, value: &mut Option<f64>, off: &str) {
        #[cfg(test)]
        assert_eq!(self.salt, STYLING, "Label angle belongs in Styling");
        self.optional_unit(label, value, 45.0, 1.0, 0.0..=90.0, off, "\u{b0}");
    }

    /// Where names are written, or that they are left out: a tick box
    /// that writes them or not and, beside it, the side they are on.
    /// `none` is the choice that leaves them out: choosing it unticks the
    /// box, which then greys the list; ticking the box writes the names at
    /// `default`.
    fn label_position<T: PartialEq + Copy>(
        &mut self,
        label: &str,
        value: &mut T,
        options: &[(T, &str)],
        none: T,
        default: T,
    ) {
        let mut written = *value != none;
        if self.label_check(&mut written, label) {
            *value = if written { default } else { none };
            self.changed = true;
        }
        let options: Vec<(T, String)> = options
            .iter()
            .map(|(option, name)| (*option, name.to_string()))
            .collect();
        let id = format!("config-{}-{label}", self.salt);
        let enabled = !self.disabled && *value != none;
        let mut changed = false;
        self.ui.add_enabled_ui(enabled, |ui| {
            changed = choose(ui, &id, value, &options);
        });
        self.changed |= changed;
        self.ui.end_row();
    }

    /// The opacity of markers, from nearly clear to solid.
    fn opacity(&mut self, value: &mut f64) {
        self.number("Opacity:", value, 0.01, 0.02..=1.0);
    }

    /// The area of markers, in square points.
    fn marker_size(&mut self, value: &mut f64) {
        self.number("Marker size:", value, 1.0, 1.0..=500.0);
    }

    /// Naming of the features that matter most: the highlighted ones, and
    /// the first few by `top` (what puts them first).
    fn feature_names(&mut self, highlighted: &mut bool, top: &mut usize, top_label: &str) {
        self.check("Name highlighted features", highlighted);
        self.count(top_label, top, 0..=100);
    }

    /// The angle of the names beneath the boxes of a box-style plot, a row
    /// of its Styling group. Names beside boxes on their sides are always
    /// level.
    fn box_angle(&mut self, o: &mut BoxOptions) {
        self.when(!o.horizontal, |rows| {
            rows.angle(&mut o.label_angle, "automatic")
        });
    }

    /// The Boxes group of the box-style plots: how the samples of each
    /// group are drawn. `pairs` is whether the samples of two groups can
    /// be joined (`None`: the plot has no pairs to join).
    fn boxes(&mut self, o: &mut BoxOptions, pairs: Option<bool>) {
        self.choice("Plot style:", &mut o.style, &BOX_STYLES);
        self.check("Horizontal boxes", &mut o.horizontal);
        // A swarm is every sample as a point already.
        self.check_if(
            o.style != BoxStyle::Swarm,
            "Show every sample as a point",
            &mut o.show_points,
        );
        if let Some(paired) = pairs {
            // Two paired groups ("Samples paired by", under Design).
            self.check_if(paired, "Join paired samples", &mut o.show_pairs);
        }
        let boxes = o.style == BoxStyle::Box;
        self.check_if(
            boxes && !o.show_points,
            "Show outliers",
            &mut o.show_outliers,
        );
        self.check_if(boxes, "Notched boxes", &mut o.notches);
        let markers = o.show_points || o.show_pairs || o.style == BoxStyle::Swarm;
        self.when(markers, |rows| rows.marker_size(&mut o.marker_size));
        self.check("Show average of each group", &mut o.show_averages);
    }

    /// The order of the groups of a box plot that has no metadata field to
    /// order them by.
    fn box_groups(&mut self, o: &mut BoxOptions) {
        self.choice(
            "Order:",
            &mut o.group_order,
            &[
                (BoxGroupOrder::AsGiven, "As in Groups list"),
                (BoxGroupOrder::Alphabetical, "Alphabetical"),
                (BoxGroupOrder::Median, "Highest median first"),
            ],
        );
    }

    /// The fitted line of a plot of one value against another; `band` says
    /// whether the line can be given its confidence band. (Whether the
    /// correlation is written is with its font size: [`Rows::scatter_fonts`].)
    fn fitted_line(&mut self, o: &mut correlation_plot::Options, band: bool) {
        self.check("Show fitted line (least squares)", &mut o.show_line);
        if band {
            self.check_if(o.show_line, "Show confidence band", &mut o.show_band);
            let mut percent = o.band_coverage * 100.0;
            self.measure_if(
                o.show_line && o.show_band,
                "Band coverage:",
                &mut percent,
                0.5,
                50.0..=99.9,
                " %",
            );
            // Only when it was changed, so that going to a percentage
            // and back never alters the value by a rounding error.
            if (percent - o.band_coverage * 100.0).abs() > 1e-9 {
                o.band_coverage = percent / 100.0;
            }
        }
    }

    /// The title and the p-value above a box plot, each a tick box that
    /// shows or hides it, with its own font size.
    fn title_and_p_value(&mut self, o: &mut BoxOptions, title: &str, p_value: &str) {
        self.font_check(title, &mut o.show_title, &mut o.title_font_size);
        self.font_check(p_value, &mut o.show_p_value, &mut o.p_value_font_size);
    }

    /// The title and the line of statistics above a plot of one value
    /// against another, named `statistics`: each a tick box that shows or
    /// hides it, with its font size.
    fn scatter_fonts(&mut self, o: &mut correlation_plot::Options, statistics: &str) {
        self.font_check("Title", &mut o.show_title, &mut o.title_font_size);
        self.font_check(statistics, &mut o.show_statistics, &mut o.note_font_size);
    }

    /// The axes of a plot of one value against another.
    fn value_axes(&mut self, o: &mut correlation_plot::Options) {
        self.check("Log10 x-axis", &mut o.log_x);
        self.check("Log10 y-axis", &mut o.log_y);
        self.limits("Custom x-axis limits:", &mut o.x_limits, (0.0, 100.0));
        self.limits("Custom y-axis limits:", &mut o.y_limits, (0.0, 100.0));
    }

    /// A choice of a metadata field, or none.
    fn metadata_field(&mut self, label: &str, value: &mut Option<String>, context: &Context) {
        let mut fields: Vec<(Option<String>, &str)> = vec![(None, "None")];
        fields.extend(context.fields.iter().map(|f| (Some(f.clone()), f.as_str())));
        self.choice(label, value, &fields);
    }

    /// Lower and upper limits of an axis, or automatic limits.
    fn limits(&mut self, label: &str, value: &mut Option<(f64, f64)>, default: (f64, f64)) {
        let mut set = value.is_some();
        if self.label_check(&mut set, label) {
            *value = set.then_some(default);
            self.changed = true;
        }
        match value {
            Some((low, high)) => {
                let mut changed = false;
                // Finite limits only: an infinite one (typed as "inf")
                // would ask for endless ticks.
                let range = -crate::plots::AXIS_LIMIT..=crate::plots::AXIS_LIMIT;
                self.ui.horizontal(|ui| {
                    changed |= ui
                        .add(egui::DragValue::new(low).speed(0.1).range(range.clone()))
                        .changed();
                    ui.label("to");
                    changed |= ui
                        .add(egui::DragValue::new(high).speed(0.1).range(range))
                        .changed();
                });
                *value = crate::plots::finite_limits(*value, default);
                self.changed |= changed;
            }
            None => {
                self.ui.weak("automatic");
            }
        }
        self.ui.end_row();
    }

    /// How far a continuous color scale reaches: its full range (`full`
    /// names it for the plot) or the range of the values drawn (`data`),
    /// unless limits are set by hand (starting from `default`). `choose`
    /// is false where the two would be the same.
    fn color_range(
        &mut self,
        choose: bool,
        (range, limits): (&mut ColorRange, &mut Option<(f64, f64)>),
        full: &str,
        data: &str,
        default: (f64, f64),
    ) {
        self.choice_if(
            choose && limits.is_none(),
            "Color scale range:",
            range,
            &[(ColorRange::Full, full), (ColorRange::Data, data)],
        );
        self.limits("Custom color limits:", limits, default);
    }

    /// Shortening of long feature names.
    fn truncate(&mut self, value: &mut Option<usize>) {
        self.truncate_as("Truncate feature names to:", value);
    }

    /// One feature chosen from `features`, with a box to search them by
    /// name; the empty name is the first choice, "Most strongly
    /// correlated", and shows as `found`, the feature that was, if known.
    fn feature_choice(
        &mut self,
        label: &str,
        value: &mut String,
        features: &[String],
        found: Option<&str>,
    ) {
        self.text(label);
        let id = self
            .ui
            .make_persistent_id(("feature-choice", self.salt, label));
        let (shown, hover) = match (value.is_empty(), found) {
            (false, _) => (value.clone(), value.clone()),
            (true, Some(found)) => (
                found.to_string(),
                format!("{found}: the feature most strongly correlated with the selected one"),
            ),
            (true, None) => (MOST_CORRELATED.to_string(), MOST_CORRELATED.to_string()),
        };
        let enabled = !self.disabled;
        let combo = egui::ComboBox::from_id_salt(id)
            .selected_text(shown.clone())
            .width(crate::app::COMBO_WIDTH)
            .truncate();
        // The first choice, before the features, is the empty name.
        let names: Vec<&str> = std::iter::once(MOST_CORRELATED)
            .chain(features.iter().map(String::as_str))
            .collect();
        let place = match value.is_empty() {
            true => Some(0),
            false => features.iter().position(|f| f == value).map(|at| at + 1),
        };
        let choices = drop_down::Choices::new(&names, place);
        let mut chosen = None;
        let combo = self.ui.add_enabled_ui(enabled, |ui| {
            drop_down::show(combo, ui, id, &choices, |ui, at| {
                let response = ui.selectable_label(place == Some(at), names[at]);
                if response.clicked() {
                    chosen = Some(at);
                }
                response
            })
        });
        if let Some(at) = chosen.or(combo.inner.entered) {
            let name = if at == 0 { "" } else { names[at] };
            if *value != name {
                *value = name.to_string();
                self.changed = true;
            }
        }
        combo.inner.response.on_hover_text(hover);
        self.ui.end_row();
    }

    /// Shortening of long group or sample names.
    /// Whether the number of samples of each group is written after its
    /// name, wherever the plot names its groups.
    fn group_sizes(&mut self, value: &mut bool) {
        self.check_hint(
            "Show samples in group",
            value,
            Some("Write the number of samples of each group after its name, as in Greenland (7)"),
        );
    }

    fn truncate_names(&mut self, value: &mut Option<usize>) {
        self.truncate_as("Truncate group/sample names to:", value);
    }

    /// Shortening of long names, under a label that says which.
    fn truncate_as(&mut self, label: &str, value: &mut Option<usize>) {
        let mut set = value.is_some();
        if self.label_check(&mut set, label) {
            *value = set.then_some(50);
            self.changed = true;
        }
        match value {
            Some(length) => {
                let drag = egui::DragValue::new(length)
                    .range(5..=500)
                    .suffix(" characters");
                self.changed |= self.put(drag);
            }
            None => {
                self.ui.weak("not truncated");
            }
        }
        self.ui.end_row();
    }

    fn legend(&mut self, value: &mut LegendPosition) {
        let positions: Vec<(LegendPosition, &str)> = LegendPosition::ALL
            .iter()
            .map(|&position| (position, position.name()))
            .collect();
        self.choice("Position:", value, &positions);
    }

    fn field(&mut self, value: &mut Field) {
        self.choice(
            "Field to plot:",
            value,
            &[
                (Field::Proportion, "Proportions (%)"),
                (Field::SequenceCount, "Raw values"),
            ],
        );
    }

    /// The choice of the heatmap's columns, in the analyses with groups:
    /// the heatmap of samples and that of groups are one plot.
    fn heatmap_columns(&mut self, mode: Mode, columns: &mut HeatmapColumns) {
        if HeatmapColumns::has_groups(mode) {
            self.choice(
                "Columns:",
                columns,
                &[
                    (HeatmapColumns::Samples, "Samples"),
                    (HeatmapColumns::Groups, "Groups (a summary of each)"),
                ],
            );
        }
    }

    fn order(&mut self, label: &str, value: &mut Order) {
        self.choice(
            label,
            value,
            &[
                (Order::Cluster(Linkage::Average), "Cluster: average (UPGMA)"),
                (
                    Order::Cluster(Linkage::Nearest),
                    "Cluster: nearest neighbour",
                ),
                (
                    Order::Cluster(Linkage::Furthest),
                    "Cluster: furthest neighbour",
                ),
                (Order::Cluster(Linkage::Centroid), "Cluster: centroid"),
                (Order::Cluster(Linkage::Ward), "Cluster: Ward"),
                (Order::Alphabetical, "Alphabetical"),
                (Order::MeanAbundance, "Mean proportion"),
                (Order::Original, "As in the profile"),
            ],
        );
    }
}

/// The settings window of one plot: rows of options, some gathered in
/// titled frames as STAMP v2 groups them.
struct Dialog<'a> {
    ui: &'a mut egui::Ui,
    changed: bool,
    /// The directions of grid lines the plot can have, each with whether
    /// it is drawn with them: rows of the Styling group.
    grid_lines: Vec<(Grid, bool)>,
    /// The switch for grid lines is labelled without a direction
    /// ([`PlotSettings::plain_grid_label`]).
    one_grid: bool,
    /// False greys the switches for grid lines: the plot as it is set has
    /// no axis for them (a Venn diagram).
    grids_apply: bool,
    /// The titles of the groups shown, in order.
    titles: Vec<String>,
    /// The plot area and the figure shown, for "Fit to window".
    fit: Option<Fit>,
    /// The plot whose settings are shown (see [`Rows::plot`]).
    plot: egui::Id,
}

impl Dialog<'_> {
    fn grid(&mut self, ui_id: &str, framed: bool, add: impl FnOnce(&mut Rows)) {
        let changed = &mut self.changed;
        let contents = |ui: &mut egui::Ui| {
            egui::Grid::new(format!("plot-config-{ui_id}"))
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    let mut rows = Rows {
                        ui,
                        changed: false,
                        salt: ui_id,
                        plot: self.plot,
                        disabled: false,
                        fit: self.fit,
                    };
                    add(&mut rows);
                    *changed |= rows.changed;
                });
        };
        if framed {
            titled_group(self.ui, ui_id, contents);
        } else {
            contents(self.ui);
        }
    }

    /// Related options in a frame with a title. The Styling group
    /// also holds the switches for grid lines.
    fn group(&mut self, title: &str, add: impl FnOnce(&mut Rows)) {
        self.titles.push(title.to_string());
        let mut grid_lines = if title == STYLING {
            std::mem::take(&mut self.grid_lines)
        } else {
            Vec::new()
        };
        let (one_grid, grids_apply) = (self.one_grid, self.grids_apply);
        self.grid(title, true, |rows| {
            add(rows);
            for (grid, on) in grid_lines.iter_mut() {
                let label = match grid {
                    _ if one_grid => "Show grid lines",
                    Grid::Horizontal => "Show horizontal grid lines",
                    Grid::Vertical => "Show vertical grid lines",
                };
                rows.check_if(grids_apply, label, on);
            }
        });
        if !grid_lines.is_empty() {
            self.grid_lines = grid_lines;
        }
    }

    fn legend(&mut self, value: &mut LegendPosition) {
        self.group("Legend position", |rows| rows.legend(value));
    }

    /// The group of settings the caller draws ([`show_with`]), if it gave
    /// any. Changes to them are the caller's to act on.
    fn own_group(&mut self, title: &str, own: Option<&mut dyn FnMut(&mut egui::Ui)>) {
        if let Some(own) = own {
            self.titles.push(title.to_string());
            self.grid(title, true, |rows| own(rows.ui));
        }
    }

    /// The settings of a plot of samples on the axes of an ordination by
    /// `method`. `method_groups` adds the groups that choose the method,
    /// after the figure size; `tests` is the label and setting of the
    /// switch for the tests written above the plot.
    fn ordination(
        &mut self,
        o: &mut ordination_plot::Options,
        method: OrdinationMethod,
        context: &Context,
        method_groups: impl FnOnce(&mut Dialog),
        tests: (&str, &mut bool),
    ) {
        // NMDS has two axes; the axes of db-RDA and CCA are named by what
        // they are (constrained or not), so only by number here.
        let axis = match method {
            OrdinationMethod::Pcoa => "PCo",
            OrdinationMethod::Nmds => "NMDS",
            OrdinationMethod::DbRda | OrdinationMethod::Cca => "Axis ",
        };
        let panels = method != OrdinationMethod::Nmds;
        let constrained = method.constrained().is_some();
        let (width, height) = (&mut o.width, &mut o.height);
        let fixed_scale = &mut o.fixed_scale;
        self.group("Figure size", |rows| {
            rows.check_hint(
                "Fixed scale (recommended)",
                fixed_scale,
                Some("Fixed pixels per unit distance: one unit is as long on every axis"),
            );
            // While the scale is fixed the height follows from the width, so
            // fitting the width fits the whole plot, across and down.
            let fixed = *fixed_scale;
            let axis = if fixed {
                FitAxis::Both
            } else {
                FitAxis::Across
            };
            rows.fitted("Width:", width, 2.0..=40.0, axis);
            if fixed {
                // The height the plot has at this width, shown but not
                // kept: the setting is used again once the scale is free.
                let mut drawn = match rows.fit {
                    Some(fit) => (fit.figure.1 / 72.0 * 100.0).round() / 100.0,
                    None => *height,
                };
                rows.fitted_if(false, "Height:", &mut drawn, 0.0..=1000.0, FitAxis::Down);
            } else {
                rows.fitted("Height:", height, 2.0..=40.0, FitAxis::Down);
            }
        });
        method_groups(self);
        self.group("Plots to show", |rows| {
            // The main panel is always drawn.
            rows.check_if(false, &format!("{axis}1 vs. {axis}2"), &mut true);
            rows.check_if(
                panels,
                &format!("{axis}3 vs. {axis}2"),
                &mut o.show_pc3_vs_pc2,
            );
            rows.check_if(
                panels,
                &format!("{axis}1 vs. {axis}3"),
                &mut o.show_pc1_vs_pc3,
            );
            rows.check_if(
                constrained,
                "Explanatory variables (arrows and centroids)",
                &mut o.show_variables,
            );
        });
        self.group(FIGURE_ELEMENTS, |rows| {
            // The tests are among the notes above the plot.
            rows.check_if(o.show_notes, tests.0, tests.1);
            let outlines: Vec<(ordination_plot::GroupOutline, &str)> =
                ordination_plot::GroupOutline::ALL
                    .iter()
                    .map(|&outline| (outline, outline.name()))
                    .collect();
            rows.choice("Around each group:", &mut o.group_outline, &outlines);
            rows.number_if(
                o.group_outline == ordination_plot::GroupOutline::Ellipse,
                "Ellipse coverage:",
                &mut o.ellipse_coverage,
                0.01,
                0.5..=0.99,
            );
        });
        self.group(MARKERS, |rows| {
            rows.marker_size(&mut o.marker_size);
            rows.opacity(&mut o.opacity);
            rows.check("Assign unique shapes", &mut o.unique_shapes);
        });
        self.colors_and_shapes(o, context);
        self.legend(&mut o.legend);
        self.group(FONT_SIZES, |rows| {
            rows.font_check(
                "Notes above the plot",
                &mut o.show_notes,
                &mut o.note_font_size,
            );
            rows.font_check_if(
                constrained && o.show_variables,
                "Explanatory variables",
                &mut o.label_variables,
                &mut o.variable_font_size,
            );
            rows.font_check("Sample names", &mut o.label_samples, &mut o.label_font_size);
        });
        self.group(STYLING, |rows| {
            rows.when(o.label_samples, |rows| {
                rows.truncate_as("Truncate sample names to:", &mut o.truncate_labels)
            });
            rows.check_if(
                panels && o.show_pc3_vs_pc2,
                &format!("Rotate {axis}3 labels"),
                &mut o.rotate_pc3_labels,
            );
            rows.group_sizes(&mut o.show_group_sizes);
        });
    }

    /// The explanatory variables of db-RDA and CCA: a tick box for each
    /// metadata field. None ticked stands for the field of the analysis:
    /// the one that defines the groups, or the numeric field of a
    /// correlation.
    fn explanatory_variables(&mut self, chosen: &mut Vec<String>, context: &Context, mode: Mode) {
        let changed = &mut self.changed;
        titled_group(self.ui, "Explanatory variables", |ui| {
            if context.fields.is_empty() {
                ui.weak("Load metadata to choose its fields.");
                return;
            }
            let default = context.ordination_default(mode);
            for field in &context.fields {
                let mut on = if chosen.is_empty() {
                    Some(field.as_str()) == default
                } else {
                    chosen.contains(field)
                };
                let numeric = context.numeric_fields.contains(field);
                let label = if numeric {
                    format!("{field} (number)")
                } else {
                    field.clone()
                };
                if ui.checkbox(&mut on, label).changed() {
                    // Ticking or clearing one field starts from what is
                    // shown, the group field included.
                    if chosen.is_empty() {
                        chosen.extend(default.map(str::to_string));
                    }
                    if on {
                        if !chosen.contains(field) {
                            chosen.push(field.clone());
                        }
                    } else {
                        chosen.retain(|f| f != field);
                    }
                    // Kept in the order of the metadata.
                    chosen.sort_by_key(|f| context.fields.iter().position(|g| g == f));
                    *changed = true;
                }
            }
            if chosen.is_empty() {
                ui.weak(if mode == Mode::Correlation {
                    "None ticked: the field of the correlation."
                } else {
                    "None ticked: the field that defines the groups."
                });
            }
        });
    }

    /// What colors and shapes the samples of an ordination plot: the
    /// groups, a metadata field (numeric fields marked), or the abundance
    /// of a feature; and a field for the shapes.
    fn colors_and_shapes(&mut self, o: &mut ordination_plot::Options, context: &Context) {
        self.styles(
            Styles {
                color_by: &mut o.color_by,
                shape_by: &mut o.shape_by,
                color_map: &mut o.color_map,
                color_scale: &mut o.color_scale,
                color_limits: &mut o.color_limits,
                draw_order: &mut o.draw_order,
            },
            "Groups",
            context,
            |_, _| {},
        );
    }

    /// The "Colors and shapes" group of the ordination plots and the map.
    /// `no_shape` names the shapes without a field; `extra` adds rows
    /// after the color scale, told whether the colors are a scale.
    fn styles(
        &mut self,
        o: Styles,
        no_shape: &str,
        context: &Context,
        extra: impl FnOnce(&mut Rows, bool),
    ) {
        use stamp_plot::ordination_style::{ColorScale, ColorSource, DrawOrder};
        self.group("Colors and shapes", |rows| {
            let numeric = |field: &str| context.numeric_fields.iter().any(|f| f == field);
            let typed = match &*o.color_by {
                ColorSource::Feature(name) => name.clone(),
                _ => String::new(),
            };
            // A field drawn by category is chosen as the field, with the
            // box below ticked.
            let mut as_categories = matches!(*o.color_by, ColorSource::Category(_));
            let mut shown = match &*o.color_by {
                ColorSource::Category(field) => ColorSource::Field(field.clone()),
                other => other.clone(),
            };
            let mut options: Vec<(ColorSource, String)> = vec![
                (ColorSource::Group, "Groups".to_string()),
                (ColorSource::SelectedFeature, "Selected feature".to_string()),
                (
                    ColorSource::Feature(typed.clone()),
                    "Feature by name".to_string(),
                ),
            ];
            for field in &context.fields {
                let name = if numeric(field) {
                    format!("{field} (numeric)")
                } else {
                    field.clone()
                };
                options.push((ColorSource::Field(field.clone()), name));
            }
            let named: Vec<(ColorSource, &str)> = options
                .iter()
                .map(|(source, name)| (source.clone(), name.as_str()))
                .collect();
            rows.choice("Color by:", &mut shown, &named);
            let mut name = typed;
            let by_name = matches!(shown, ColorSource::Feature(_));
            rows.when(by_name, |rows| rows.line("Feature:", &mut name));
            if by_name {
                shown = ColorSource::Feature(name);
            }
            let numeric_field = matches!(&shown, ColorSource::Field(f) if numeric(f));
            rows.check_if(
                numeric_field,
                "Treat the numbers as categories",
                &mut as_categories,
            );
            *o.color_by = match shown {
                ColorSource::Field(field) if numeric_field && as_categories => {
                    ColorSource::Category(field)
                }
                other => other,
            };
            let scale = matches!(
                *o.color_by,
                ColorSource::Feature(_) | ColorSource::SelectedFeature
            ) || (numeric_field && !as_categories);
            let maps: Vec<(ColorMap, &str)> =
                ColorMap::ALL.iter().map(|&m| (m, m.name())).collect();
            rows.choice_if(scale, "Color map:", o.color_map, &maps);
            let scales: Vec<(ColorScale, &str)> =
                ColorScale::ALL.iter().map(|&s| (s, s.name())).collect();
            rows.choice_if(scale, "Color scale:", o.color_scale, &scales);
            rows.when(scale, |rows| {
                rows.limits("Custom color limits:", o.color_limits, (0.0, 1.0))
            });
            let orders: Vec<(DrawOrder, &str)> =
                DrawOrder::ALL.iter().map(|&d| (d, d.name())).collect();
            rows.choice_if(scale, "Drawing order:", o.draw_order, &orders);
            extra(rows, scale);

            let mut shapes: Vec<(Option<String>, &str)> = vec![(None, no_shape)];
            shapes.extend(context.fields.iter().map(|f| (Some(f.clone()), f.as_str())));
            rows.choice("Shape by:", o.shape_by, &shapes);
        });
    }

    /// The map of sample locations.
    fn map(&mut self, settings: &mut PlotSettings, context: &Context) {
        use stamp_plot::geo::{Projection, Resolution};
        use stamp_plot::map_plot::{Extent, Region, SiteValue, SizeSource};
        let o = &mut settings.map;
        self.group("Figure size", |rows| {
            // The height follows from the width (the map keeps its shape),
            // so fitting the width fits the whole map, across and down.
            rows.fitted("Width:", &mut o.width, 2.0..=40.0, FitAxis::Both);
            // The height the map has at this width, shown but not set.
            if let Some(fit) = rows.fit {
                let mut drawn = (fit.figure.1 / 72.0 * 100.0).round() / 100.0;
                rows.fitted_if(false, "Height:", &mut drawn, 0.0..=1000.0, FitAxis::Both);
            }
        });
        let (lat_field, lon_field) = (&mut settings.map_lat_field, &mut settings.map_lon_field);
        self.group("Sample locations", |rows| {
            for (label, value, found) in [
                ("Latitude field:", lat_field, &context.lat_field),
                ("Longitude field:", lon_field, &context.lon_field),
            ] {
                let automatic = match found {
                    Some(field) if value.is_none() => format!("Automatic ({field})"),
                    _ => "Automatic".to_string(),
                };
                let mut fields: Vec<(Option<String>, &str)> = vec![(None, automatic.as_str())];
                fields.extend(context.fields.iter().map(|f| (Some(f.clone()), f.as_str())));
                rows.choice(label, value, &fields);
            }
        });
        self.group("Map", |rows| {
            let projections: Vec<(Projection, &str)> =
                Projection::ALL.iter().map(|&p| (p, p.name())).collect();
            rows.choice("Projection:", &mut o.projection, &projections);
            // A custom area keeps its numbers while another is chosen (for
            // as long as STAMP runs).
            let kept = egui::Id::unique("plot-config-custom-area");
            let custom = match o.extent {
                Extent::Custom { .. } => o.extent,
                _ => rows
                    .ui
                    .data(|d| d.get_temp::<Extent>(kept))
                    .unwrap_or(Extent::Custom {
                        west: -30.0,
                        east: 60.0,
                        south: -40.0,
                        north: 40.0,
                    }),
            };
            let mut areas: Vec<(Extent, &str)> = vec![
                (Extent::Auto, Extent::Auto.name()),
                (Extent::World, Extent::World.name()),
            ];
            areas.extend(Region::ALL.iter().map(|&r| (Extent::Region(r), r.name())));
            areas.push((custom, custom.name()));
            rows.choice("Area:", &mut o.extent, &areas);
            if let Extent::Custom {
                west,
                east,
                south,
                north,
            } = &mut o.extent
            {
                rows.text("Longitudes:");
                let mut changed = false;
                rows.ui.horizontal(|ui| {
                    changed |= ui
                        .add(egui::DragValue::new(west).speed(0.5).range(-180.0..=179.0))
                        .changed();
                    ui.label("to");
                    changed |= ui
                        .add(egui::DragValue::new(east).speed(0.5).range(-179.0..=180.0))
                        .changed();
                });
                rows.ui.end_row();
                rows.text("Latitudes:");
                rows.ui.horizontal(|ui| {
                    changed |= ui
                        .add(egui::DragValue::new(south).speed(0.5).range(-90.0..=89.0))
                        .changed();
                    ui.label("to");
                    changed |= ui
                        .add(egui::DragValue::new(north).speed(0.5).range(-89.0..=90.0))
                        .changed();
                });
                rows.ui.end_row();
                if *east <= *west {
                    *east = (*west + 1.0).min(180.0);
                }
                if *north <= *south {
                    *north = (*south + 1.0).min(90.0);
                }
                rows.changed |= changed;
                let area = o.extent;
                rows.ui.data_mut(|d| d.insert_temp(kept, area));
            }
            let details: Vec<(Resolution, &str)> =
                Resolution::ALL.iter().map(|&r| (r, r.name())).collect();
            rows.choice("Detail:", &mut o.resolution, &details);
            rows.check("Color the sea", &mut o.ocean);
            rows.check("Outline countries and coasts", &mut o.borders);
            rows.check("Lines of longitude and latitude", &mut o.graticule);
        });
        self.group("Markers", |rows| {
            rows.check("One marker per site", &mut o.aggregate);
            let mut precision = (o.site_precision > 0.0).then_some(o.site_precision);
            rows.when(o.aggregate || o.jitter, |rows| {
                rows.optional_unit(
                    "Site size:",
                    &mut precision,
                    0.1,
                    0.01,
                    0.001..=10.0,
                    "automatic",
                    "\u{b0}",
                );
            });
            o.site_precision = precision.unwrap_or(0.0);
            rows.check_if(!o.aggregate, "Spread the samples of a site", &mut o.jitter);
            let typed = match &o.size_by {
                SizeSource::Feature(name) => name.clone(),
                _ => String::new(),
            };
            let mut sizes: Vec<(SizeSource, String)> = vec![
                (SizeSource::Count, "Number of samples".to_string()),
                (SizeSource::Fixed, "Same size".to_string()),
                (SizeSource::SelectedFeature, "Selected feature".to_string()),
                (
                    SizeSource::Feature(typed.clone()),
                    "Feature by name".to_string(),
                ),
            ];
            sizes.extend(
                context
                    .numeric_fields
                    .iter()
                    .map(|f| (SizeSource::Field(f.clone()), f.clone())),
            );
            let named: Vec<(SizeSource, &str)> =
                sizes.iter().map(|(s, n)| (s.clone(), n.as_str())).collect();
            rows.choice("Size by:", &mut o.size_by, &named);
            let mut name = typed;
            let by_name = matches!(o.size_by, SizeSource::Feature(_));
            rows.when(by_name, |rows| rows.line("Feature:", &mut name));
            if by_name {
                o.size_by = SizeSource::Feature(name);
            }
            let sized = o.size_by != SizeSource::Fixed;
            rows.number(
                if sized {
                    "Smallest marker:"
                } else {
                    "Marker size:"
                },
                &mut o.marker_size,
                1.0,
                1.0..=2000.0,
            );
            rows.number_if(
                sized,
                "Largest marker:",
                &mut o.max_marker_size,
                1.0,
                1.0..=5000.0,
            );
            rows.check_if(sized, "Logarithmic sizes", &mut o.size_log);
            rows.opacity(&mut o.opacity);
        });
        let site_value = &mut o.site_value;
        self.styles(
            Styles {
                color_by: &mut o.color_by,
                shape_by: &mut o.shape_by,
                color_map: &mut o.color_map,
                color_scale: &mut o.color_scale,
                color_limits: &mut o.color_limits,
                draw_order: &mut o.draw_order,
            },
            "None (circles)",
            context,
            |rows, scale| {
                let values: Vec<(SiteValue, &str)> =
                    SiteValue::ALL.iter().map(|&v| (v, v.name())).collect();
                rows.choice_if(scale, "Value of a site:", site_value, &values);
            },
        );
        // Two legends, each put where it is asked to go; in the same
        // place they are one, the sizes under the colors and shapes.
        let sized = o.size_by != SizeSource::Fixed;
        let (markers, sizes) = (&mut o.legend_position, &mut o.size_legend_position);
        self.group("Legend position", |rows| {
            let positions: Vec<(LegendPosition, &str)> = LegendPosition::ALL
                .iter()
                .map(|&position| (position, position.name()))
                .collect();
            rows.choice("Colors and shapes:", markers, &positions);
            rows.choice_if(sized, "Sizes:", sizes, &positions);
        });
        self.group(FONT_SIZES, |rows| {
            rows.font_check(
                "Notes above the map",
                &mut o.show_notes,
                &mut o.note_font_size,
            );
        });
        // The names in the legend of the colors and shapes: groups, or
        // the values of a field.
        self.group(STYLING, |rows| {
            rows.group_sizes(&mut o.show_group_sizes);
            rows.truncate_as("Truncate group names to:", &mut o.truncate_names);
        });
    }

    /// The extended error bar plot and, with `only_significant` (its
    /// setting, and the coverage of the post-hoc intervals if known), the
    /// post-hoc plot, which lays its pairs of groups out the same way.
    fn error_bar(
        &mut self,
        options: &mut extended_error_bar::Options,
        mode: Mode,
        sequence_counts: Option<&mut bool>,
        only_significant: Option<(&mut bool, Option<f64>)>,
    ) {
        let groups = mode != Mode::TwoSamples;
        let post_hoc = only_significant.is_some();
        self.group("Figure size", |rows| {
            rows.fitted("Width:", &mut options.width, 2.0..=40.0, FitAxis::Across);
            let row_height = &mut options.row_height;
            rows.fitted("Row height:", row_height, 0.05..=2.0, FitAxis::Down);
        });
        self.group(VALUES, |rows| {
            match only_significant {
                Some((only_significant, coverage)) => {
                    let level = coverage.map_or("1 - coverage".to_string(), |coverage| {
                        stamp_plot::post_hoc::level_text(coverage)
                    });
                    rows.check_hint(
                        &format!("Only pairs that differ (p \u{2264} {level})"),
                        only_significant,
                        Some("Only the pairs of groups whose post-hoc p-value is at most 1 minus the coverage of the post-hoc intervals"),
                    );
                }
                None => rows.choice(
                    "p-values to show:",
                    &mut options.show_corrected_p_values,
                    &[(false, "p-values"), (true, "p-values (corrected)")],
                ),
            }
        });
        self.group(SORTING, |rows| {
            let labels = if post_hoc {
                "Group labels"
            } else {
                "Feature labels"
            };
            let mut orders = vec![
                (SortBy::PValues, "p-values"),
                (SortBy::EffectSizes, "Effect sizes"),
                (SortBy::FeatureLabels, labels),
            ];
            // The pairs of groups as the Groups list orders them.
            if post_hoc {
                orders.push((SortBy::AsGiven, "As in Groups list"));
            }
            rows.choice("Order:", &mut options.sort_by, &orders);
            if !post_hoc {
                // Those with the largest effects when sorted by effect
                // size, and otherwise those with the smallest p-values.
                rows.optional_count(
                    "Maximum features:",
                    &mut options.max_features,
                    25,
                    1..=10_000,
                    "all features",
                );
            }
        });
        self.group(FIGURE_ELEMENTS, |rows| {
            rows.check("Show bar subplot", &mut options.show_bars);
            if let Some(counts) = sequence_counts {
                rows.choice(
                    "Bar subplot shows:",
                    counts,
                    &[(false, "Proportions (%)"), (true, "Raw values")],
                );
            }
            if groups {
                rows.check("Show standard deviations", &mut options.show_std_dev);
                rows.number_if(
                    options.show_std_dev,
                    "End cap size:",
                    &mut options.end_cap_size,
                    0.1,
                    0.0..=20.0,
                );
            }
        });
        self.group(MARKERS, |rows| rows.marker_size(&mut options.marker_size));
        self.group(AXES, |rows| {
            rows.limits(
                "Custom error bar limits:",
                &mut options.effect_limits,
                (-10.0, 10.0),
            );
        });
        if !post_hoc {
            self.legend(&mut options.legend);
        }
        self.group(FONT_SIZES, |rows| {
            let names = if post_hoc {
                "Group labels"
            } else {
                "Feature names"
            };
            rows.font_check(
                names,
                &mut options.show_labels,
                &mut options.label_font_size,
            );
            rows.font_check(
                "p-values",
                &mut options.show_p_values,
                &mut options.p_value_font_size,
            );
            rows.font_check(
                "Titles",
                &mut options.show_titles,
                &mut options.title_font_size,
            );
        });
        self.group(STYLING, |rows| {
            rows.truncate(&mut options.truncate_labels);
            rows.truncate_names(&mut options.truncate_names);
            if groups {
                rows.group_sizes(&mut options.show_group_sizes);
            }
        });
    }
}

/// The order of the groups of every plot: the figure size; what is
/// plotted (the values, the features, the method); how it is arranged
/// (sorting, layout); what is drawn (elements, markers, limits); the
/// colors; the legend; the font sizes; and last Styling (with
/// grid lines, for every plot that can have them).
///
/// Title of the frame, after the figure size, for which values are plotted.
const VALUES: &str = "Values";
/// Title of the frame of a single order (of features, samples or rows).
const SORTING: &str = "Sorting";
/// Title of the frame of the switches for parts of a plot (p-values,
/// averages, fitted lines, bands, threshold lines).
const FIGURE_ELEMENTS: &str = "Figure elements";
/// Title of the frame of the size, opacity and shapes of markers.
const MARKERS: &str = "Markers";
/// Title of the frame of how the box-style plots draw each group.
const BOXES: &str = "Boxes";
/// Title of the frame of which features are named in a plot.
const FEATURE_NAMES: &str = "Feature names";
/// Title of the frame of significance levels and what marks significance.
const SIGNIFICANCE: &str = "Significance";
/// Title of the frame of logarithmic scales and custom axis limits.
const AXES: &str = "Axes";
/// The order of the groups shared by several plots; a plot's own groups
/// (its method, features, view) come between Values and Figure elements.
/// The order is checked by a test.
#[cfg(test)]
const SHARED_ORDER: [&[&str]; 11] = [
    &["Figure size"],
    &[VALUES],
    &[SORTING, "Sort rows", "Sort columns"],
    &[FIGURE_ELEMENTS],
    &[MARKERS, BOXES],
    &[FEATURE_NAMES],
    &[SIGNIFICANCE],
    &[AXES],
    &["Colors", "Colors and shapes"],
    &["Legend position"],
    &[FONT_SIZES],
];
/// Title of the frame, always the last, for the options that belong to no
/// other group.
const STYLING: &str = "Styling";
/// Title of the frame of the font sizes particular to a plot. Those of tick
/// labels, axis labels and legends are in the preferences.
const FONT_SIZES: &str = "Font sizes";

/// Width of the frames around groups of options, so that they line up.
const GROUP_WIDTH: f32 = 350.0;

/// A frame around related options with its title on the top line, near
/// the left corner, as the group boxes of STAMP v2 have it.
fn titled_group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = ui.visuals().strong_text_color();
    let galley = ui.painter().layout_no_wrap(title.to_string(), font, color);
    let half = galley.size().y / 2.0;
    // Room for the half of the title that is above the line, and inside
    // the frame for the half below it.
    ui.add_space(half);
    let mut frame = egui::Frame::group(ui.style());
    frame.inner_margin.top = (half + 3.0).round() as i8;
    let line = frame.stroke.width;
    let rect = frame
        .show(ui, |ui| {
            ui.set_width(GROUP_WIDTH);
            add(ui);
        })
        .response
        .rect;
    // The title covers the piece of the line it is written over.
    let at = egui::pos2(rect.left() + 8.0, rect.top() + line / 2.0 - half);
    let behind = egui::Rect::from_min_size(at, galley.size()).expand2(egui::vec2(3.0, 0.0));
    ui.painter()
        .rect_filled(behind, 0.0, ui.visuals().panel_fill);
    ui.painter().galley(at, galley, color);
}

/// What the settings of some plots offer to choose from: the fields of the
/// metadata (and which of them hold numbers) and the groups of the
/// analysis.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub fields: Vec<String>,
    pub groups: Vec<String>,
    pub numeric_fields: Vec<String>,
    /// The field that defines the groups of the analysis, if any.
    pub group_field: Option<String>,
    /// The numeric field of the correlation, if one is chosen.
    pub correlation_field: Option<String>,
    /// The coverage of the post-hoc confidence intervals, whose complement
    /// is the significance level of the post-hoc plot.
    pub post_hoc_coverage: Option<f64>,
    /// The fields that look like a latitude and a longitude.
    pub lat_field: Option<String>,
    pub lon_field: Option<String>,
    /// The features of the profile analysed, for choosing one by name.
    pub features: Vec<String>,
    /// The feature the co-occurrence scatter plot drew against the
    /// selected one, the most strongly correlated, when none is chosen.
    pub pair_partner: Option<String>,
    /// The room for the plot and the size of the plot shown, for the "Fit
    /// to window" buttons; None if no plot is shown.
    pub fit: Option<Fit>,
    /// The profile holds fractional values, not counts of sequences:
    /// settings that rarefy the samples are greyed.
    pub fractional: bool,
}

impl Context {
    /// The explanatory variable of the constrained ordinations when none
    /// is ticked, as `plots::ordination_fields` uses it: the numeric field
    /// of a correlation, otherwise the field that defines the groups.
    pub fn ordination_default(&self, mode: Mode) -> Option<&str> {
        match mode {
            Mode::Correlation => self.correlation_field.as_deref(),
            _ => self.group_field.as_deref(),
        }
    }
}

/// The room for the plot in the window and the size of the figure shown,
/// both in figure points (the zoom taken out), from which "Fit to window"
/// works out a length that makes the plot just fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// Width and height of the plot area, divided by the zoom.
    pub room: (f64, f64),
    /// Width and height of the figure shown.
    pub figure: (f64, f64),
    /// Counts the figures built, so that a fit still being refined knows
    /// when the figure has been redrawn from its last setting.
    pub generation: usize,
}

/// The share of the plot area left empty at each side by "Fit to window".
pub const FIT_MARGIN: f64 = 0.02;

/// Which way a "Fit to window" button fits the plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FitAxis {
    Across,
    Down,
    /// Whichever way is the tighter (for a square cell size).
    Both,
}

impl Fit {
    /// How many times too large the figure is for the plot area, less the
    /// margins, along `axis`: 1 when it just fits.
    pub fn excess(&self, axis: FitAxis) -> Option<f64> {
        let share = 1.0 - 2.0 * FIT_MARGIN;
        let across = self.figure.0 / (self.room.0 * share);
        let down = self.figure.1 / (self.room.1 * share);
        let excess = match axis {
            FitAxis::Across => across,
            FitAxis::Down => down,
            FitAxis::Both => across.max(down),
        };
        (excess.is_finite() && excess > 0.0).then_some(excess)
    }
}

/// A fit that is refined over the next redraws: for settings (row
/// heights, cell sizes, sizes of plots with fixed margins) that the
/// figure's size does not follow in proportion.
#[derive(Debug, Clone, Copy)]
struct FitInProgress {
    /// The setting when the button was pressed: put back if the figure
    /// turns out not to follow the setting.
    start: f64,
    /// The setting before the last step, and the excess it gave.
    before: (f64, f64),
    /// The setting the last step made; any other value means the user has
    /// changed it since, and the fit stops.
    set: f64,
    /// The figures built when the last step was made.
    generation: usize,
    steps: u32,
}

/// A length as wide as the widest a Figure size box shows: a figure's size
/// to a hundredth of an inch, or a row or cell to a thousandth.
const WIDEST_LENGTH: &str = "00.000 in";

/// The most redraws a fit is refined over.
const FIT_STEPS: u32 = 6;

/// The next setting to try: from the last two settings and their excess
/// by the secant method, or in proportion if those are no use.
fn next_length(before: (f64, f64), now: (f64, f64)) -> f64 {
    let ((v0, e0), (v1, e1)) = (before, now);
    let slope = (e1 - e0) / (v1 - v0);
    if slope.is_finite() && slope > 0.0 {
        v1 + (1.0 - e1) / slope
    } else {
        v1 / e1
    }
}

/// A length rounded as finely as its control shows it: to a hundredth of
/// an inch for a figure's size, a thousandth for a row or cell.
fn round_length(value: f64, range: &std::ops::RangeInclusive<f64>) -> f64 {
    let step = if *range.end() > 2.0 { 100.0 } else { 1000.0 };
    ((value * step).round() / step).clamp(*range.start(), *range.end())
}

/// The settings of colors and shapes shared by the ordination plots and
/// the map.
struct Styles<'a> {
    color_by: &'a mut stamp_plot::ordination_style::ColorSource,
    shape_by: &'a mut Option<String>,
    color_map: &'a mut ColorMap,
    color_scale: &'a mut stamp_plot::ordination_style::ColorScale,
    color_limits: &'a mut Option<(f64, f64)>,
    draw_order: &'a mut stamp_plot::ordination_style::DrawOrder,
}

/// The controls for the settings of one plot. Returns true if a setting
/// changed.
pub fn show(
    ui: &mut egui::Ui,
    mode: Mode,
    kind: PlotKind,
    settings: &mut PlotSettings,
    context: &Context,
) -> bool {
    show_groups(ui, mode, kind, settings, context, None).0
}

/// [`show`], with settings of the analysis behind the plot, drawn by `own`
/// in a group of their own after the figure size: ANCOM's log-ratio tests.
pub fn show_with(
    ui: &mut egui::Ui,
    mode: Mode,
    kind: PlotKind,
    settings: &mut PlotSettings,
    context: &Context,
    own: &mut dyn FnMut(&mut egui::Ui),
) -> bool {
    show_groups(ui, mode, kind, settings, context, Some(own)).0
}

/// [`show`], also returning the titles of the groups shown, in order.
fn show_groups(
    ui: &mut egui::Ui,
    mode: Mode,
    kind: PlotKind,
    settings: &mut PlotSettings,
    context: &Context,
    own: Option<&mut dyn FnMut(&mut egui::Ui)>,
) -> (bool, Vec<String>) {
    let grid_lines: Vec<(Grid, bool)> = [Grid::Horizontal, Grid::Vertical]
        .into_iter()
        .filter(|&grid| PlotSettings::has_grid(mode, kind, grid))
        .map(|grid| (grid, settings.grid_lines(mode, kind, grid)))
        .collect();
    let mut dialog = Dialog {
        ui,
        changed: false,
        grid_lines,
        one_grid: PlotSettings::plain_grid_label(kind),
        grids_apply: true,
        titles: Vec::new(),
        fit: context.fit,
        plot: egui::Id::unique(format!("{mode:?}/{kind:?}")),
    };
    // Whether the samples are in groups, which the plots then name: two
    // samples are groups of one sample each.
    let grouped = mode != Mode::TwoSamples;
    match kind {
        PlotKind::ExtendedErrorBar => dialog.error_bar(
            &mut settings.error_bar,
            mode,
            (mode == Mode::TwoSamples).then_some(&mut settings.error_bar_sequence_counts),
            None,
        ),
        PlotKind::PostHoc => dialog.error_bar(
            &mut settings.post_hoc,
            mode,
            None,
            Some((
                &mut settings.post_hoc_only_significant,
                context.post_hoc_coverage,
            )),
        ),
        PlotKind::Bar if mode == Mode::TwoSamples => {
            let o = &mut settings.stat_bar;
            let only_active = &mut settings.stat_bar_only_active;
            dialog.group("Figure size", |rows| {
                rows.fitted("Width:", &mut o.width, 2.0..=40.0, FitAxis::Across);
                rows.fitted("Row height:", &mut o.row_height, 0.05..=2.0, FitAxis::Down);
            });
            dialog.group(VALUES, |rows| {
                rows.choice(
                    "Field to plot:",
                    &mut o.field,
                    &[
                        (BarField::Proportions, "Proportions (%)"),
                        (BarField::Sequences, "Raw values"),
                        (BarField::ParentSequences, "Number of parent sequences"),
                        (BarField::PValues, "p-values"),
                        (BarField::CorrectedPValues, "p-values (corrected)"),
                        (BarField::EffectSize, "Effect size"),
                    ],
                );
                rows.check("Only active features", only_active);
                rows.check("Sort values", &mut o.sort);
                // The first in the plot's order when sorted; otherwise
                // those with the smallest p-values.
                rows.optional_count(
                    "Maximum features:",
                    &mut o.max_features,
                    25,
                    1..=10_000,
                    "all features",
                );
            });
            dialog.legend(&mut o.legend);
            dialog.group(STYLING, |rows| {
                rows.truncate(&mut o.truncate_labels);
                rows.truncate_names(&mut o.truncate_names);
            });
        }
        PlotKind::Bar => {
            let o = &mut settings.bar;
            let field = &mut settings.feature_field;
            dialog.group("Figure size", |rows| {
                rows.fitted("Height:", &mut o.height, 2.0..=40.0, FitAxis::Down);
                let column_width = &mut o.column_width;
                rows.fitted("Column width:", column_width, 0.05..=2.0, FitAxis::Across);
                rows.measure(
                    "Bar width:",
                    &mut o.bar_width_percent,
                    1.0,
                    5.0..=100.0,
                    " %",
                );
            });
            dialog.group(VALUES, |rows| rows.field(field));
            dialog.group("Groups", |rows| {
                rows.choice(
                    "Order:",
                    &mut o.group_order,
                    &[
                        (BoxGroupOrder::AsGiven, "As in Groups list"),
                        (BoxGroupOrder::Alphabetical, "Alphabetical"),
                        (BoxGroupOrder::Median, "Highest median first"),
                    ],
                );
            });
            dialog.group("Samples", |rows| {
                let orders: Vec<(BarOrder, &str)> = BarOrder::ALL
                    .iter()
                    .map(|&order| (order, order.name()))
                    .collect();
                rows.choice("Order:", &mut o.sample_order, &orders);
            });
            dialog.group(FIGURE_ELEMENTS, |rows| {
                rows.check("Show average of each group", &mut o.show_averages);
            });
            dialog.group(AXES, |rows| {
                rows.check("Log10 axis", &mut o.log_scale);
                rows.limits("Custom axis limits:", &mut o.value_limits, (0.0, 100.0));
            });
            dialog.legend(&mut o.legend);
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check("Title", &mut o.show_title, &mut o.title_font_size);
                rows.font_check("p-value", &mut o.show_p_value, &mut o.p_value_font_size);
            });
            dialog.group(STYLING, |rows| {
                rows.choice("Labels for:", &mut o.labels, &label_choices());
                rows.when(o.labels != composition::Labels::None, |rows| {
                    rows.angle(&mut o.label_angle, "automatic");
                });
                rows.truncate(&mut o.truncate_labels);
                rows.truncate_names(&mut o.truncate_names);
                rows.group_sizes(&mut o.show_group_sizes);
            });
        }
        PlotKind::Box => {
            let o = &mut settings.box_plot;
            let field = &mut settings.feature_field;
            let which = &mut settings.box_features;
            let count = &mut settings.box_feature_count;
            let list = &mut settings.box_feature_list;
            let order_field = &mut settings.box_category_field;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group(VALUES, |rows| rows.field(field));
            dialog.group("Features", |rows| {
                rows.choice(
                    "Show:",
                    which,
                    &[
                        (BoxFeatures::Selected, "Selected feature"),
                        (BoxFeatures::MostSignificant, "Most significant features"),
                        (BoxFeatures::Listed, "Features listed below"),
                    ],
                );
                let listed = *which == BoxFeatures::Listed;
                rows.count_if(
                    *which == BoxFeatures::MostSignificant,
                    "Number of features:",
                    count,
                    1..=50,
                );
                rows.when(listed, |rows| {
                    rows.lines_hint(
                        "Features (one per line):",
                        list,
                        "Ctrl+click features in the feature table to add or remove them.",
                    );
                });
            });
            dialog.group("Layout", |rows| {
                rows.choice(
                    "Several features:",
                    &mut o.layout,
                    &[
                        (BoxLayout::Grouped, "Grouped by feature"),
                        (BoxLayout::Panels, "One panel per feature"),
                    ],
                );
                rows.check_if(
                    o.layout == BoxLayout::Panels,
                    "Same value axis in every panel",
                    &mut o.shared_axis,
                );
            });
            dialog.group("Groups", |rows| {
                rows.choice(
                    "Order:",
                    &mut o.group_order,
                    &[
                        (BoxGroupOrder::AsGiven, "As in Groups list"),
                        (BoxGroupOrder::Alphabetical, "Alphabetical"),
                        (BoxGroupOrder::Median, "Highest median first"),
                        (BoxGroupOrder::Category, "By a metadata field"),
                    ],
                );
                let mut fields: Vec<(Option<String>, &str)> = vec![(None, "None")];
                fields.extend(context.fields.iter().map(|f| (Some(f.clone()), f.as_str())));
                rows.choice_if(
                    o.group_order == BoxGroupOrder::Category,
                    "Field:",
                    order_field,
                    &fields,
                );
            });
            dialog.group(BOXES, |rows| {
                rows.boxes(o, Some(mode == Mode::TwoGroups));
            });
            dialog.group(SIGNIFICANCE, |rows| {
                // Between pairs of groups: the test of two groups, the
                // post-hoc test of several.
                rows.check("Show brackets between groups", &mut o.show_brackets);
                rows.number_if(
                    o.show_brackets,
                    "Significance level:",
                    &mut o.bracket_level,
                    0.005,
                    0.0..=1.0,
                );
            });
            dialog.group(AXES, |rows| {
                rows.check("Log10 axis", &mut o.log_scale);
                rows.limits("Custom axis limits:", &mut o.value_limits, (0.0, 100.0));
            });
            dialog.group(FONT_SIZES, |rows| {
                rows.title_and_p_value(o, "Titles", "p-values");
            });
            dialog.group(STYLING, |rows| {
                rows.box_angle(o);
                rows.truncate(&mut o.truncate_labels);
                rows.truncate_names(&mut o.truncate_names);
                rows.group_sizes(&mut o.show_group_sizes);
            });
        }
        PlotKind::PrevalenceAbundance => {
            let o = &mut settings.prevalence;
            let min_abundance = &mut settings.prevalence_min_abundance;
            let only_active = &mut settings.prevalence_only_active;
            let selected = &mut settings.prevalence_highlight_selected;
            let listed = &mut settings.prevalence_highlight;
            dialog.group("Figure size", |rows| {
                rows.size(&mut o.width, &mut o.height);
            });
            dialog.group(VALUES, |rows| {
                rows.measure(
                    "Present at or above:",
                    min_abundance,
                    0.001,
                    0.0..=100.0,
                    " %",
                );
                rows.choice(
                    "Mean proportion over:",
                    &mut o.mean_over,
                    &[
                        (MeanOver::AllSamples, "All samples of the group"),
                        (MeanOver::PresentSamples, "Samples where present"),
                    ],
                );
                rows.check("Only active features", only_active);
            });
            dialog.group("View", |rows| {
                let views: Vec<(PrevalenceView, &str)> =
                    PrevalenceView::ALL.iter().map(|&v| (v, v.name())).collect();
                rows.choice("Show:", &mut o.view, &views);
                let orders: Vec<(shared_features::GroupOrder, &str)> =
                    shared_features::GroupOrder::ALL
                        .iter()
                        .map(|&order| (order, order.name()))
                        .collect();
                rows.choice_if(
                    o.view == PrevalenceView::Panels,
                    "Panel order:",
                    &mut o.group_order,
                    &orders,
                );
                let mut groups: Vec<(Option<String>, &str)> = vec![(None, "Every group")];
                groups.extend(context.groups.iter().map(|g| (Some(g.clone()), g.as_str())));
                rows.choice_if(
                    o.view == PrevalenceView::Combined,
                    "Group:",
                    &mut o.group,
                    &groups,
                );
                rows.measure_if(
                    o.view == PrevalenceView::Specificity,
                    "Specific at:",
                    &mut o.specificity,
                    0.5,
                    0.0..=100.0,
                    " pp",
                );
            });
            dialog.group("Highlighted features", |rows| {
                rows.check("Highlight selected feature", selected);
                rows.lines("Also highlight:", listed);
            });
            dialog.group(MARKERS, |rows| {
                rows.marker_size(&mut o.marker_size);
                rows.opacity(&mut o.opacity);
            });
            dialog.legend(&mut o.legend);
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check("Panel titles", &mut o.show_titles, &mut o.title_font_size);
                // The names of the highlighted features, the only ones
                // written.
                rows.font_check(
                    "Feature names",
                    &mut o.label_highlighted,
                    &mut o.label_font_size,
                );
            });
            dialog.group(STYLING, |rows| {
                rows.truncate(&mut o.truncate_labels);
                rows.truncate_names(&mut o.truncate_names);
                rows.group_sizes(&mut o.show_group_sizes);
            });
        }
        PlotKind::ProfileBar => {
            let o = &mut settings.profile_bar;
            let only_active = &mut settings.profile_bar_only_active;
            dialog.group("Figure size", |rows| {
                rows.fitted("Height:", &mut o.height, 2.0..=40.0, FitAxis::Down);
                let column_width = &mut o.column_width;
                rows.fitted("Column width:", column_width, 0.05..=2.0, FitAxis::Across);
                rows.measure(
                    "Bar width:",
                    &mut o.bar_width_percent,
                    1.0,
                    10.0..=100.0,
                    " %",
                );
            });
            dialog.group(VALUES, |rows| {
                rows.choice(
                    "Field to plot:",
                    &mut o.sequence_counts,
                    &[(false, "Proportions (%)"), (true, "Raw values")],
                );
                rows.count("Maximum features:", &mut o.features_to_show, 1..=1000);
                rows.check("Only active features", only_active);
            });
            dialog.group(SORTING, |rows| {
                let orders: Vec<(ProfileOrder, &str)> = ProfileOrder::ALL
                    .iter()
                    .map(|&order| (order, order.name()))
                    .collect();
                rows.choice("Order:", &mut o.order, &orders);
            });
            dialog.group(FIGURE_ELEMENTS, |rows| {
                rows.check("Show confidence intervals", &mut o.show_cis);
                rows.number_if(
                    o.show_cis,
                    "End cap size:",
                    &mut o.end_cap_size,
                    0.1,
                    0.0..=20.0,
                );
            });
            dialog.group(SIGNIFICANCE, |rows| {
                rows.check("Mark significant features", &mut o.show_p_values);
                rows.number_if(
                    o.show_p_values,
                    "Significance level:",
                    &mut o.p_value_threshold,
                    0.001,
                    0.0..=1.0,
                );
            });
            dialog.group(AXES, |rows| rows.check("Log10 axis", &mut o.log_scale));
            dialog.legend(&mut o.legend);
            dialog.group(STYLING, |rows| {
                rows.angle(&mut o.label_angle, "upright");
                rows.truncate(&mut o.truncate_labels);
                rows.truncate_names(&mut o.truncate_names);
            });
        }
        PlotKind::Scatter => {
            let o = &mut settings.scatter;
            let spread = &mut settings.group_spread;
            let only_active = &mut settings.scatter_only_active;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group(VALUES, |rows| {
                rows.check("Only active features", only_active)
            });
            dialog.group(FIGURE_ELEMENTS, |rows| {
                if mode == Mode::TwoSamples {
                    rows.check("Show confidence intervals", &mut o.show_spread);
                } else {
                    rows.check("Show group spread", &mut o.show_spread);
                    rows.choice_if(
                        o.show_spread,
                        "Spread:",
                        spread,
                        &[
                            (Spread::StandardDeviation, "1 standard deviation"),
                            (Spread::TwoStandardDeviations, "2 standard deviations"),
                            (Spread::Quartiles, "25th and 75th percentiles"),
                            (Spread::Percentiles9And91, "9th and 91st percentiles"),
                            (Spread::Percentiles2And98, "2nd and 98th percentiles"),
                            (Spread::MinimumAndMaximum, "Minimum and maximum"),
                        ],
                    );
                }
                rows.optional_or(
                    "Fold-change lines at:",
                    &mut o.fold_lines,
                    2.0,
                    0.1,
                    1.01..=1000.0,
                    "none",
                );
            });
            dialog.group("Histogram", |rows| {
                rows.check("Show histograms", &mut o.show_histograms);
                rows.count_if(o.show_histograms, "Bins:", &mut o.bins, 2..=500);
                rows.inches_if(
                    o.show_histograms,
                    "Height:",
                    &mut o.histogram_size,
                    0.1..=5.0,
                );
            });
            dialog.group(MARKERS, |rows| {
                rows.marker_size(&mut o.marker_size);
                rows.opacity(&mut o.opacity);
            });
            dialog.group(FEATURE_NAMES, |rows| {
                rows.feature_names(
                    &mut o.label_highlighted,
                    &mut o.label_top,
                    "Most different features to name:",
                );
            });
            dialog.group(AXES, |rows| {
                rows.check("Log10 axes", &mut o.log_scale);
                rows.limits("Custom axis limits:", &mut o.limits, (0.0, 100.0));
            });
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check("R\u{b2} value", &mut o.show_r2, &mut o.note_font_size);
                rows.font_check("Feature names", &mut o.show_labels, &mut o.label_font_size);
            });
            dialog.group(STYLING, |rows| {
                rows.truncate(&mut o.truncate_labels);
                // In the titles of the axes, which name the two groups.
                if grouped {
                    rows.group_sizes(&mut o.show_group_sizes);
                }
            });
        }
        PlotKind::SequenceHistogram => {
            let o = &mut settings.sequence_histogram;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group("Histogram", |rows| {
                rows.optional("Custom bin width:", &mut o.bin_width, 10.0, 1.0, 1.0..=1e9);
            });
            dialog.group(AXES, |rows| {
                rows.check("Log10 y-axis", &mut o.log_scale);
                rows.limits("Custom x-axis limits:", &mut o.x_limits, (0.0, 1000.0));
            });
            dialog.legend(&mut o.legend);
        }
        PlotKind::PValueHistogram => {
            let o = &mut settings.p_value_histogram;
            let corrected = &mut settings.p_value_histogram_corrected;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group(VALUES, |rows| {
                rows.choice(
                    "Field to plot:",
                    corrected,
                    &[(false, "p-values"), (true, "p-values (corrected)")],
                );
            });
            dialog.group("Histogram", |rows| {
                rows.number("Bin width:", &mut o.bin_width, 0.001, 0.001..=0.5);
                rows.check_hint(
                    "Show null expectation",
                    &mut o.show_uniform,
                    Some("A dashed line at the count expected in each bin if no feature differed"),
                );
            });
            // The inset keeps its settings while it is switched off (for as
            // long as STAMP runs).
            let kept = egui::Id::unique("plot-config-hidden-inset");
            let mut shown = o.inset.is_some();
            let defaults = || {
                PlotSettings::default()
                    .p_value_histogram
                    .inset
                    .unwrap_or(Inset {
                        width_percent: 60.0,
                        height_percent: 60.0,
                        bin_width: 0.002,
                        x_limit: 0.05,
                        log_scale: false,
                    })
            };
            let mut inset = o
                .inset
                .clone()
                .or_else(|| dialog.ui.data(|d| d.get_temp::<Inset>(kept)))
                .unwrap_or_else(defaults);
            dialog.group("Inset", |rows| {
                rows.check("Show inset", &mut shown);
                rows.measure_if(
                    shown,
                    "Width:",
                    &mut inset.width_percent,
                    1.0,
                    10.0..=90.0,
                    " %",
                );
                rows.measure_if(
                    shown,
                    "Height:",
                    &mut inset.height_percent,
                    1.0,
                    10.0..=90.0,
                    " %",
                );
                rows.number_if(
                    shown,
                    "Bin width:",
                    &mut inset.bin_width,
                    0.0005,
                    0.0001..=0.5,
                );
                rows.number_if(
                    shown,
                    "X-axis limit:",
                    &mut inset.x_limit,
                    0.005,
                    0.001..=1.0,
                );
                rows.check_if(shown, "Log10 y-axis", &mut inset.log_scale);
            });
            if !shown {
                let hidden = inset.clone();
                dialog.ui.data_mut(|d| d.insert_temp(kept, hidden));
            }
            o.inset = shown.then_some(inset);
            dialog.group(AXES, |rows| rows.check("Log10 y-axis", &mut o.log_scale));
        }
        PlotKind::MultipleComparison => {
            let o = &mut settings.multiple_comparison;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group("Histogram", |rows| {
                rows.number("Bin width:", &mut o.bin_width, 0.001, 0.001..=0.5);
                rows.number("X-axis limit:", &mut o.histogram_limit, 0.01, 0.01..=1.0);
                rows.check("Log10 y-axis", &mut o.log_scale);
            });
            dialog.group("Correction plot", |rows| {
                rows.number("X-axis limit:", &mut o.correction_limit, 0.01, 0.01..=1.0);
            });
            dialog.group("Significant features plot", |rows| {
                rows.number("X-axis limit:", &mut o.significant_limit, 0.01, 0.01..=1.0);
            });
        }
        PlotKind::Volcano => {
            let o = &mut settings.volcano;
            let only_active = &mut settings.volcano_only_active;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group(VALUES, |rows| {
                rows.choice(
                    "Field to plot:",
                    &mut o.corrected,
                    &[(false, "p-values"), (true, "p-values (corrected)")],
                );
                rows.check("Only active features", only_active);
            });
            dialog.group(MARKERS, |rows| {
                rows.marker_size(&mut o.marker_size);
                rows.opacity(&mut o.opacity);
            });
            dialog.group(FEATURE_NAMES, |rows| {
                rows.feature_names(
                    &mut o.label_highlighted,
                    &mut o.label_top,
                    "Most significant features to name:",
                );
            });
            dialog.group(SIGNIFICANCE, |rows| {
                rows.optional(
                    "Significance level:",
                    &mut o.significance,
                    0.05,
                    0.001,
                    0.0..=1.0,
                );
                rows.optional(
                    "Minimum effect size:",
                    &mut o.min_effect,
                    1.0,
                    0.05,
                    0.0..=f64::MAX,
                );
            });
            dialog.group(AXES, |rows| {
                let scales: Vec<(volcano::YScale, &str)> = volcano::YScale::ALL
                    .iter()
                    .map(|scale| (*scale, scale.name()))
                    .collect();
                rows.choice("Y-axis scale:", &mut o.y_scale, &scales);
                rows.limits("Custom x-axis limits:", &mut o.x_limits, (-10.0, 10.0));
                rows.limits("Custom y-axis limits:", &mut o.y_limits, (0.0, 10.0));
            });
            // Several groups have no two sides to name.
            if mode != Mode::MultipleGroups {
                dialog.legend(&mut o.legend);
            }
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check("Feature names", &mut o.show_labels, &mut o.label_font_size);
            });
            dialog.group(STYLING, |rows| {
                rows.truncate(&mut o.truncate_labels);
                rows.truncate_names(&mut o.truncate_names);
                // Two groups are named in the legend; samples and several
                // groups are not.
                if mode == Mode::TwoGroups {
                    rows.group_sizes(&mut o.show_group_sizes);
                }
            });
        }
        PlotKind::CorrelationScatter => {
            let o = &mut settings.correlation;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group(FIGURE_ELEMENTS, |rows| {
                rows.fitted_line(o, true);
            });
            dialog.group(MARKERS, |rows| {
                rows.marker_size(&mut o.marker_size);
                rows.opacity(&mut o.opacity);
                rows.check("Assign unique shapes", &mut o.unique_shapes);
            });
            dialog.group(AXES, |rows| rows.value_axes(o));
            dialog.legend(&mut o.legend);
            dialog.group(FONT_SIZES, |rows| {
                rows.scatter_fonts(o, "Correlation and p-value");
            });
            dialog.group(STYLING, |rows| {
                rows.truncate(&mut o.truncate_labels);
                rows.truncate_names(&mut o.truncate_names);
                rows.group_sizes(&mut o.show_group_sizes);
            });
        }
        PlotKind::AlphaScatter => {
            let o = &mut settings.correlation;
            let metric = &mut settings.alpha_metric;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group("Diversity", |rows| {
                let metrics: Vec<(AlphaMetric, &str)> =
                    AlphaMetric::ALL.iter().map(|&m| (m, m.name())).collect();
                rows.choice("Measure:", metric, &metrics);
            });
            dialog.group(FIGURE_ELEMENTS, |rows| {
                rows.fitted_line(o, true);
            });
            dialog.group(MARKERS, |rows| {
                rows.marker_size(&mut o.marker_size);
                rows.opacity(&mut o.opacity);
                rows.check("Assign unique shapes", &mut o.unique_shapes);
            });
            dialog.group(AXES, |rows| rows.value_axes(o));
            dialog.legend(&mut o.legend);
            dialog.group(FONT_SIZES, |rows| {
                rows.scatter_fonts(o, "Correlation and p-value");
            });
            dialog.group(STYLING, |rows| {
                rows.truncate_names(&mut o.truncate_names);
                rows.group_sizes(&mut o.show_group_sizes);
            });
        }
        PlotKind::Composition => {
            let o = &mut settings.composition;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group(VALUES, |rows| {
                rows.choice(
                    "Field to plot:",
                    &mut o.raw_values,
                    &[(false, "Proportions (%)"), (true, "Raw values")],
                );
                rows.count("Number of features:", &mut o.features_to_show, 1..=50);
                rows.check("Show Other", &mut o.show_other);
                rows.check("Show Unclassified", &mut o.show_unclassified);
            });
            dialog.group("Bars", |rows| {
                // Two samples have no groups to average over, and a
                // correlation has its samples as one group.
                let groups = !matches!(mode, Mode::TwoSamples | Mode::Correlation);
                if groups {
                    rows.choice(
                        "Bars for:",
                        &mut o.bars,
                        &[
                            (composition::Bars::Samples, "Each sample"),
                            (composition::Bars::Groups, "Each group (mean)"),
                        ],
                    );
                    let orders: Vec<(composition::GroupOrder, &str)> = composition::GroupOrder::ALL
                        .iter()
                        .map(|&order| (order, order.name()))
                        .collect();
                    rows.choice("Group order:", &mut o.group_order, &orders);
                }
                // How the bars of each sample are arranged within their
                // groups (two samples are each their own group). A
                // correlation orders its samples by its numeric field unless
                // a metadata field is chosen.
                let each_sample = o.bars == composition::Bars::Samples || !groups;
                if mode == Mode::Correlation {
                    let mut by_field = o.sample_order == composition::SampleOrder::MetadataField;
                    let before = by_field;
                    rows.choice(
                        "Order:",
                        &mut by_field,
                        &[(false, "The numeric field"), (true, "Metadata field")],
                    );
                    if by_field != before {
                        o.sample_order = if by_field {
                            composition::SampleOrder::MetadataField
                        } else {
                            composition::Options::default().sample_order
                        };
                    }
                } else if mode != Mode::TwoSamples {
                    let orders: Vec<(composition::SampleOrder, &str)> =
                        composition::SampleOrder::ALL
                            .iter()
                            .map(|&order| (order, order.name()))
                            .collect();
                    rows.choice_if(each_sample, "Sample order:", &mut o.sample_order, &orders);
                }
                if mode != Mode::TwoSamples
                    && o.sample_order == composition::SampleOrder::MetadataField
                {
                    let mut fields: Vec<(Option<String>, &str)> = vec![(None, "(choose a field)")];
                    fields.extend(context.fields.iter().map(|f| (Some(f.clone()), f.as_str())));
                    rows.choice_if(each_sample, "Metadata field:", &mut o.sort_field, &fields);
                }
                if groups {
                    rows.measure_if(
                        each_sample,
                        "Space between groups:",
                        &mut o.group_space,
                        0.5,
                        0.0..=72.0,
                        " pt",
                    );
                }
                rows.check("Horizontal bars", &mut o.horizontal);
            });
            dialog.group("Colors", |rows| {
                let labels: Vec<(composition::Palette, String)> = composition::Palette::ALL
                    .iter()
                    .map(|&palette| (palette, palette.label()))
                    .collect();
                let palettes: Vec<(composition::Palette, &str)> = labels
                    .iter()
                    .map(|(palette, label)| (*palette, label.as_str()))
                    .collect();
                rows.choice("Palette:", &mut o.palette, &palettes);
            });
            dialog.legend(&mut o.legend);
            dialog.group(STYLING, |rows| {
                rows.choice("Labels for:", &mut o.labels, &label_choices());
                // Names beside bars on their sides are always level.
                rows.when(
                    o.labels != composition::Labels::None && !o.horizontal,
                    |rows| rows.angle(&mut o.label_angle, "automatic"),
                );
                rows.truncate(&mut o.truncate_labels);
                rows.truncate_names(&mut o.truncate_names);
                // After each group's name: beside a group's bar, or
                // where the bars of its samples are named by group.
                if grouped {
                    rows.group_sizes(&mut o.show_group_sizes);
                }
            });
        }
        PlotKind::Rarefaction => {
            let o = &mut settings.rarefaction;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group("Curves", |rows| {
                // Two samples have no groups to pool or to count samples in.
                if mode != Mode::TwoSamples {
                    let kinds: Vec<(rarefaction::Curves, &str)> = rarefaction::Curves::ALL
                        .iter()
                        .map(|&kind| (kind, kind.name()))
                        .collect();
                    rows.choice("Curves for:", &mut o.curves, &kinds);
                }
                let by_samples =
                    mode != Mode::TwoSamples && o.curves == rarefaction::Curves::GroupsAccumulated;
                rows.count_if(!by_samples, "Sampling points:", &mut o.points, 2..=1000);
                // Against sequences the curves end there; by number of
                // samples there is nothing to end, and the samples are
                // rarefied to it instead. Either takes counts of sequences:
                // without them the box is greyed and shown unticked, and
                // the choice made is kept for a profile that has them.
                let label = "Truncate to the smallest sample";
                if context.fractional {
                    let mut off = false;
                    rows.when(false, |rows| {
                        rows.check_hint(
                            label,
                            &mut off,
                            Some(
                                "Needs counts of sequences, and this profile holds fractional \
                                 values: the samples have no number of sequences to be \
                                 brought to",
                            ),
                        );
                    });
                } else {
                    rows.check_hint(
                        label,
                        &mut o.truncate_to_smallest,
                        Some(if by_samples {
                            "Before its features are counted, rarefy every sample to the \
                             number of sequences of the sample with the fewest, so that \
                             deeply sequenced samples do not count for more"
                        } else {
                            "End every curve at the number of sequences of the smallest \
                             sample (or group), where the curves can be compared"
                        }),
                    );
                }
            });
            let by_samples =
                mode != Mode::TwoSamples && o.curves == rarefaction::Curves::GroupsAccumulated;
            dialog.group(FIGURE_ELEMENTS, |rows| {
                rows.check("Show Chao estimates", &mut o.show_chao1);
                // Of curves against the number of sequences drawn.
                rows.check_if(!by_samples, "Show standard error band", &mut o.show_band);
                rows.when(!by_samples, |rows| {
                    rows.optional_or(
                        "Mark a number of sequences:",
                        &mut o.depth_line,
                        1000.0,
                        10.0,
                        1.0..=1e12,
                        "none",
                    );
                });
            });
            dialog.group(AXES, |rows| {
                rows.check_if(!by_samples, "Log10 x-axis", &mut o.log_depth);
            });
            dialog.legend(&mut o.legend);
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check(
                    "Names at the curve ends",
                    &mut o.label_samples,
                    &mut o.label_font_size,
                );
            });
            dialog.group(STYLING, |rows| {
                rows.number("Line width:", &mut o.line_width, 0.1, 0.25..=10.0);
                if grouped {
                    rows.group_sizes(&mut o.show_group_sizes);
                }
            });
        }
        PlotKind::Map => dialog.map(settings, context),
        PlotKind::Custom => {
            dialog.ui.label(
                "The assistant drew this plot. Ask it to change the plot; the font sizes \
                 below apply to it as to every plot.",
            );
        }
        PlotKind::Ordination => {
            let method = settings.ordination_method;
            let methods: Vec<(OrdinationMethod, &str)> = OrdinationMethod::ALL
                .iter()
                .map(|&m| (m, m.long_name()))
                .collect();
            let variables = &mut settings.ordination_variables;
            let chosen = &mut settings.ordination_method;
            let starts = &mut settings.ordination_nmds_starts;
            let show_tests = &mut settings.ordination_show_tests;
            let tests = match method {
                OrdinationMethod::Pcoa | OrdinationMethod::Nmds => "Show community tests",
                _ => "Show permutation tests",
            };
            dialog.ordination(
                &mut settings.ordination,
                method,
                context,
                |dialog| {
                    dialog.group("Method", |rows| {
                        rows.choice("Method:", chosen, &methods);
                        // Random starts besides the one from the PCoA
                        // layout; the layout of lowest stress is kept.
                        rows.count_if(
                            method == OrdinationMethod::Nmds,
                            "Number of starts:",
                            starts,
                            0..=crate::plots::NMDS_STARTS_MAX,
                        );
                    });
                    if method.constrained().is_some() {
                        dialog.explanatory_variables(variables, context, mode);
                    }
                },
                (tests, show_tests),
            );
        }
        PlotKind::Mantel => {
            let o = &mut settings.mantel;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group(FIGURE_ELEMENTS, |rows| {
                rows.fitted_line(o, false);
            });
            dialog.group(MARKERS, |rows| {
                rows.marker_size(&mut o.marker_size);
                rows.opacity(&mut o.opacity);
            });
            dialog.group(FONT_SIZES, |rows| {
                rows.scatter_fonts(o, "Mantel test");
            });
        }
        PlotKind::Ancom => {
            let o = &mut settings.ancom;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            // ANCOM's own settings, which its table has too.
            dialog.own_group("Log-ratio tests", own);
            dialog.group(FIGURE_ELEMENTS, |rows| {
                rows.check("Show the line at the W threshold", &mut o.show_cutoff);
            });
            dialog.group(MARKERS, |rows| {
                rows.marker_size(&mut o.marker_size);
                rows.opacity(&mut o.opacity);
            });
            dialog.group(FEATURE_NAMES, |rows| {
                rows.feature_names(
                    &mut o.label_highlighted,
                    &mut o.label_top,
                    "Features of highest W to name:",
                );
            });
            dialog.legend(&mut o.legend);
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check("Summary", &mut o.show_notes, &mut o.note_font_size);
                rows.font_check("Feature names", &mut o.show_labels, &mut o.label_font_size);
            });
            dialog.group(STYLING, |rows| rows.truncate(&mut o.truncate_labels));
        }
        PlotKind::SharedFeatures => {
            let o = &mut settings.shared;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group("Shared features", |rows| {
                rows.choice(
                    "Style:",
                    &mut o.style,
                    &[
                        (shared_features::Style::UpSet, "UpSet"),
                        (shared_features::Style::Venn, "Venn (two or three groups)"),
                    ],
                );
                let orders: Vec<(shared_features::GroupOrder, &str)> =
                    shared_features::GroupOrder::ALL
                        .iter()
                        .map(|&order| (order, order.name()))
                        .collect();
                rows.choice("Group order:", &mut o.group_order, &orders);
                // Two samples are groups of one sample each.
                let groups = mode != Mode::TwoSamples;
                rows.check_if(groups, "Presence filter", &mut o.presence_filter);
                rows.measure_if(
                    groups && o.presence_filter,
                    "Present in at least:",
                    &mut o.min_prevalence,
                    1.0,
                    0.0..=100.0,
                    " % of samples",
                );
                rows.check_if(
                    groups && o.presence_filter,
                    "Absence filter",
                    &mut o.absence_filter,
                );
                rows.measure_if(
                    groups && o.presence_filter && o.absence_filter,
                    "Absent in less than:",
                    &mut o.absence_threshold,
                    1.0,
                    0.0..=100.0,
                    " % of samples",
                );
                rows.count_if(
                    o.style == shared_features::Style::UpSet,
                    "Combinations shown:",
                    &mut o.max_intersections,
                    1..=200,
                );
            });
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check(
                    "Group names",
                    &mut o.show_group_names,
                    &mut o.label_font_size,
                );
                // The number of features of each combination of groups,
                // which each style writes at a size of its own.
                rows.font_check_if(
                    o.style == shared_features::Style::UpSet,
                    "Counts above the bars",
                    &mut o.show_shared_counts,
                    &mut o.bar_count_font_size,
                );
                rows.font_check_if(
                    o.style == shared_features::Style::Venn,
                    "Counts in the Venn diagram",
                    &mut o.show_shared_counts,
                    &mut o.count_font_size,
                );
                rows.font_check(
                    "Notes above the plot",
                    &mut o.show_notes,
                    &mut o.note_font_size,
                );
            });
            // Grid lines run behind the bars of an UpSet plot; a Venn
            // diagram has no axis for them.
            dialog.grids_apply = o.style == shared_features::Style::UpSet;
            dialog.group(STYLING, |rows| {
                rows.check_hint(
                    "Show number of group features",
                    &mut o.show_group_counts,
                    Some("Write the number of features present in each group in parentheses after its name"),
                );
            });
        }
        PlotKind::RankAbundance => {
            let o = &mut settings.rank_abundance;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            // Two samples have no groups to average.
            if mode != Mode::TwoSamples {
                dialog.group("Curves", |rows| {
                    rows.choice(
                        "Curves for:",
                        &mut o.curves,
                        &[
                            (rank_abundance::Curves::Samples, "Each sample"),
                            (rank_abundance::Curves::Groups, "Each group (mean)"),
                            (rank_abundance::Curves::GroupMedians, "Each group (median)"),
                        ],
                    );
                });
            }
            dialog.group(AXES, |rows| {
                let scales: Vec<(rank_abundance::AxisScale, &str)> = rank_abundance::AxisScale::ALL
                    .iter()
                    .map(|&s| (s, s.name()))
                    .collect();
                rows.choice("X-axis scale:", &mut o.x_scale, &scales);
                rows.choice("Y-axis scale:", &mut o.y_scale, &scales);
            });
            dialog.legend(&mut o.legend);
            dialog.group(STYLING, |rows| {
                rows.number("Line width:", &mut o.line_width, 0.1, 0.25..=10.0);
                if grouped {
                    rows.group_sizes(&mut o.show_group_sizes);
                }
            });
        }
        PlotKind::AlphaDiversity => {
            let o = &mut settings.alpha_box;
            let metric = &mut settings.alpha_metric;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group("Diversity", |rows| {
                let metrics: Vec<(AlphaMetric, &str)> =
                    AlphaMetric::ALL.iter().map(|&m| (m, m.name())).collect();
                rows.choice("Measure:", metric, &metrics);
            });
            dialog.group("Groups", |rows| rows.box_groups(o));
            dialog.group(BOXES, |rows| rows.boxes(o, Some(mode == Mode::TwoGroups)));
            dialog.group(SIGNIFICANCE, |rows| {
                // Between pairs of groups: the diversity test of two
                // groups, the post-hoc test that goes with it for more.
                rows.check("Show brackets between groups", &mut o.show_brackets);
                rows.number_if(
                    o.show_brackets,
                    "Significance level:",
                    &mut o.bracket_level,
                    0.005,
                    0.0..=1.0,
                );
            });
            // The p-value of the test and the note that the samples were
            // rarefied: one switch and one size, as on the ordination plot.
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check(
                    "Notes above the plot",
                    &mut o.show_p_value,
                    &mut o.title_font_size,
                );
            });
            dialog.group(STYLING, |rows| {
                rows.box_angle(o);
                rows.group_sizes(&mut o.show_group_sizes);
            });
        }
        PlotKind::DistanceBox => {
            let o = &mut settings.distance_box;
            let show = &mut settings.distance_box_show;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group("Distances", |rows| {
                let which: Vec<(DistanceBoxes, &str)> = DistanceBoxes::ALL
                    .iter()
                    .map(|&boxes| (boxes, boxes.name()))
                    .collect();
                rows.choice("Show:", show, &which);
            });
            dialog.group("Groups", |rows| rows.box_groups(o));
            dialog.group(BOXES, |rows| rows.boxes(o, None));
            dialog.group(FONT_SIZES, |rows| {
                rows.title_and_p_value(o, "Title", "p-value");
            });
            dialog.group(STYLING, |rows| {
                rows.box_angle(o);
                rows.group_sizes(&mut o.show_group_sizes);
            });
        }
        PlotKind::Dendrogram => {
            let o = &mut settings.dendrogram;
            dialog.group("Figure size", |rows| rows.size(&mut o.width, &mut o.height));
            dialog.group("Clustering", |rows| {
                let linkages: Vec<(Linkage, &str)> =
                    Linkage::ALL.iter().map(|&l| (l, l.name())).collect();
                rows.choice("Linkage:", &mut o.linkage, &linkages);
                rows.choice(
                    "Samples:",
                    &mut o.horizontal,
                    &[(true, "Down the right side"), (false, "Along the bottom")],
                );
            });
            dialog.group(FIGURE_ELEMENTS, |rows| {
                rows.check("Color branches of one group", &mut o.color_branches);
            });
            dialog.legend(&mut o.legend);
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check(
                    "Notes above the plot",
                    &mut o.show_notes,
                    &mut o.note_font_size,
                );
                rows.font_check("Sample names", &mut o.show_labels, &mut o.label_size);
            });
            dialog.group(STYLING, |rows| {
                // Names down the right side are always level.
                rows.when(o.show_labels && !o.horizontal, |rows| {
                    rows.angle(&mut o.label_angle, "upright")
                });
                rows.number("Line width:", &mut o.line_width, 0.05, 0.1..=10.0);
                if grouped {
                    rows.group_sizes(&mut o.show_group_sizes);
                }
            });
        }
        PlotKind::DistanceHeatmap => {
            use stamp_plot::distance_heatmap::{
                Cells, ColumnLabels, Order as DistanceOrder, RowLabels, ScalePosition,
            };
            let o = &mut settings.distance_heatmap;
            let column_field = &mut settings.distance_heatmap_column_field;
            dialog.group("Figure size", |rows| {
                // The cells are square, so the width and the height go
                // together.
                rows.shaped_size(&mut o.width, &mut o.height, &mut o.sized_by)
            });
            dialog.group(VALUES, |rows| {
                rows.choice(
                    "Cells:",
                    &mut o.cells,
                    &[
                        (Cells::Samples, "Every pair of samples"),
                        (Cells::Groups, "Every pair of groups (mean)"),
                    ],
                );
            });
            dialog.group(SORTING, |rows| {
                let mut orders: Vec<(DistanceOrder, String)> = Linkage::ALL
                    .iter()
                    .map(|&l| (DistanceOrder::Cluster(l), format!("Cluster: {}", l.name())))
                    .collect();
                orders.push((
                    DistanceOrder::Groups,
                    "By group, as in Groups list".to_string(),
                ));
                let orders: Vec<(DistanceOrder, &str)> =
                    orders.iter().map(|(o, n)| (*o, n.as_str())).collect();
                rows.choice("Order:", &mut o.order, &orders);
                let clustered = matches!(o.order, DistanceOrder::Cluster(_));
                rows.check_if(clustered, "Show dendrograms", &mut o.show_dendrogram);
                rows.inches_if(
                    clustered && o.show_dendrogram,
                    "Dendrogram size:",
                    &mut o.dendrogram_size,
                    0.1..=5.0,
                );
            });
            dialog.group(FIGURE_ELEMENTS, |rows| {
                rows.count_if(o.show_values, "Digits:", &mut o.digits, 0..=6);
                rows.check("Show group colors", &mut o.show_group_colors);
            });
            dialog.group("Colors", |rows| {
                let maps: Vec<(ColorMap, &str)> =
                    ColorMap::ALL.iter().map(|&m| (m, m.name())).collect();
                rows.choice("Color map:", &mut o.color_map, &maps);
                rows.check("Reverse the colors", &mut o.reverse_colors);
                rows.color_range(
                    true,
                    (&mut o.color_range, &mut o.color_limits),
                    "Full range of the distance",
                    "Smallest to largest distance",
                    (0.0, 1.0),
                );
                rows.check("Show color bar", &mut o.show_color_scale);
                let places: Vec<(ScalePosition, &str)> =
                    ScalePosition::ALL.iter().map(|&p| (p, p.name())).collect();
                rows.choice_if(
                    o.show_color_scale,
                    "Color bar position:",
                    &mut o.color_scale_position,
                    &places,
                );
            });
            dialog.legend(&mut o.legend);
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check(
                    "Notes above the plot",
                    &mut o.show_notes,
                    &mut o.note_font_size,
                );
                rows.font_check("Names", &mut o.show_labels, &mut o.label_size);
                rows.font_check(
                    "Values in the cells",
                    &mut o.show_values,
                    &mut o.value_font_size,
                );
            });
            dialog.group(STYLING, |rows| {
                // Which side the names are on, each of the two on its own.
                rows.when(o.show_labels, |rows| {
                    let sides: Vec<(RowLabels, &str)> =
                        RowLabels::ALL.iter().map(|&p| (p, p.name())).collect();
                    rows.label_position(
                        "Row label position:",
                        &mut o.row_labels,
                        &sides,
                        RowLabels::None,
                        RowLabels::Right,
                    );
                    let sides: Vec<(ColumnLabels, &str)> =
                        ColumnLabels::ALL.iter().map(|&p| (p, p.name())).collect();
                    rows.label_position(
                        "Column label position:",
                        &mut o.column_labels,
                        &sides,
                        ColumnLabels::None,
                        ColumnLabels::Bottom,
                    );
                });
                let columns = o.show_labels && o.column_labels != ColumnLabels::None;
                // What the columns of samples are named by: the samples,
                // as the rows are, or their values in a metadata field.
                // Columns of groups are named by the groups.
                let mut fields: Vec<(Option<String>, &str)> = vec![(None, SAMPLE_NAMES)];
                fields.extend(context.fields.iter().map(|f| (Some(f.clone()), f.as_str())));
                rows.choice_if(
                    columns && o.cells == Cells::Samples,
                    "Column labels:",
                    column_field,
                    &fields,
                );
                rows.when(columns, |rows| {
                    rows.angle_of("Column label angle:", &mut o.label_angle, "upright")
                });
                // In the legend of the groups' colors, and beside the
                // rows and columns that are groups.
                if grouped {
                    rows.when(o.cells == Cells::Groups || o.show_group_colors, |rows| {
                        rows.group_sizes(&mut o.show_group_sizes)
                    });
                }
            });
        }
        PlotKind::GroupHeatmap => {
            let o = &mut settings.group_heatmap;
            let summary = &mut settings.group_heatmap_summary;
            let only_active = &mut settings.group_heatmap_only_active;
            let field = &mut settings.group_heatmap_category_field;
            let columns = &mut settings.heatmap_columns;
            dialog.group("Figure size", |rows| {
                rows.check("Fit the figure to its cells", &mut o.fit_to_cells);
                let cells = o.fit_to_cells;
                rows.fitted_if(
                    cells,
                    "Cell width:",
                    &mut o.cell_width,
                    0.02..=2.0,
                    FitAxis::Across,
                );
                rows.fitted_if(
                    cells,
                    "Cell height:",
                    &mut o.cell_height,
                    0.02..=2.0,
                    FitAxis::Down,
                );
                rows.fitted_if(!cells, "Width:", &mut o.width, 2.0..=40.0, FitAxis::Across);
                rows.fitted_if(!cells, "Height:", &mut o.height, 2.0..=40.0, FitAxis::Down);
            });
            dialog.group(VALUES, |rows| {
                rows.heatmap_columns(mode, columns);
                let statistics: Vec<(GroupStatistic, &str)> = vec![
                    (GroupStatistic::Mean, "Mean proportion (%)"),
                    (GroupStatistic::Median, "Median proportion (%)"),
                    (GroupStatistic::Maximum, "Maximum proportion (%)"),
                    (GroupStatistic::Prevalence, "Prevalence (% of samples)"),
                ];
                rows.choice("Statistic:", &mut summary.statistic, &statistics);
                rows.measure_if(
                    summary.statistic == GroupStatistic::Prevalence,
                    "Present at or above:",
                    &mut summary.min_abundance,
                    0.01,
                    0.0..=100.0,
                    " %",
                );
                rows.check("Only active features", only_active);
                let mut capped = summary.max_features.is_some();
                if rows.label_check(&mut capped, "Most abundant features:") {
                    summary.max_features = capped.then_some(50);
                    rows.changed = true;
                }
                match &mut summary.max_features {
                    Some(n) => {
                        rows.changed |= rows
                            .ui
                            .add(egui::DragValue::new(n).range(1..=5000))
                            .changed();
                    }
                    None => {
                        rows.ui.weak("all");
                    }
                }
                rows.ui.end_row();
            });
            dialog.group("Sort rows", |rows| {
                rows.order("Order:", &mut o.row_order);
                let clustered = matches!(o.row_order, Order::Cluster(_));
                rows.check_if(clustered, "Show dendrogram", &mut o.show_row_dendrogram);
            });
            dialog.group("Sort columns", |rows| {
                let mut fields: Vec<(Option<String>, &str)> = vec![(None, "None")];
                fields.extend(context.fields.iter().map(|f| (Some(f.clone()), f.as_str())));
                rows.choice("Label groups by field:", field, &fields);
                rows.choice(
                    "Order:",
                    &mut o.column_order,
                    &[
                        (
                            GroupOrder::Cluster(Linkage::Average),
                            "Cluster: average (UPGMA)",
                        ),
                        (
                            GroupOrder::Cluster(Linkage::Nearest),
                            "Cluster: nearest neighbour",
                        ),
                        (
                            GroupOrder::Cluster(Linkage::Furthest),
                            "Cluster: furthest neighbour",
                        ),
                        (GroupOrder::Cluster(Linkage::Centroid), "Cluster: centroid"),
                        (GroupOrder::Cluster(Linkage::Ward), "Cluster: Ward"),
                        (GroupOrder::Category, "By the field above"),
                        (GroupOrder::Alphabetical, "Alphabetical"),
                        (GroupOrder::Original, "As in Groups list"),
                    ],
                );
                let clustered = matches!(o.column_order, GroupOrder::Cluster(_));
                rows.check_if(clustered, "Show dendrogram", &mut o.show_column_dendrogram);
                rows.inches_if(
                    o.show_row_dendrogram || o.show_column_dendrogram,
                    "Dendrogram size:",
                    &mut o.dendrogram_size,
                    0.1..=5.0,
                );
            });
            dialog.group("Values in the cells", |rows| {
                rows.check("Show values", &mut o.show_values);
                rows.choice_if(
                    o.show_values,
                    "Format:",
                    &mut o.number_format,
                    &[
                        (NumberFormat::Decimals, "Decimal places"),
                        (NumberFormat::Significant, "Significant digits"),
                    ],
                );
                rows.count_if(o.show_values, "Digits:", &mut o.digits, 0..=6);
                rows.font_if(o.show_values, "Font size:", &mut o.value_font_size);
            });
            dialog.group("Colors", |rows| {
                rows.choice(
                    "Color scale:",
                    &mut o.scale,
                    &[(Scale::Linear, "Linear"), (Scale::Log10, "Log10")],
                );
                rows.number_if(
                    o.scale == Scale::Log10,
                    "Smallest value shown:",
                    &mut o.log_floor,
                    0.0001,
                    0.000001..=10.0,
                );
                let maps: Vec<(ColorMap, &str)> =
                    ColorMap::ALL.iter().map(|&m| (m, m.name())).collect();
                rows.choice("Color map:", &mut o.color_map, &maps);
                rows.color_range(
                    o.scale == Scale::Linear,
                    (&mut o.color_range, &mut o.color_limits),
                    "From zero",
                    "Smallest to largest value",
                    (0.0, 100.0),
                );
                rows.check("Show zeros in grey", &mut o.grey_zeros);
                rows.check("Show color bar", &mut o.show_color_scale);
            });
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check(
                    "Feature and group names",
                    &mut o.show_labels,
                    &mut o.label_font_size,
                );
            });
            dialog.group(STYLING, |rows| {
                rows.angle(&mut o.label_angle, "upright");
                rows.truncate(&mut o.truncate_labels);
                rows.truncate_names(&mut o.truncate_names);
                rows.group_sizes(&mut o.show_group_sizes);
            });
        }
        PlotKind::CoOccurrence => {
            let co = &mut settings.co_occurrence;
            let o = &mut settings.co_occurrence_options;
            let features = &mut settings.co_occurrence_features;
            let group = &mut settings.co_occurrence_group;
            let pair = &mut settings.co_occurrence_pair;
            let only_active = &mut settings.co_occurrence_only_active;
            let scatter = &mut settings.co_occurrence_pair_options;
            let pair_view = co.view == View::Pair;
            // Each view has its own size: the matrix fitted to its cells,
            // the bars to their rows (their width is used either way), and
            // the scatter plot its own size.
            dialog.group("Figure size", |rows| match co.view {
                View::Pair => rows.size(&mut scatter.width, &mut scatter.height),
                View::Matrix | View::OneFeature => {
                    let bars = co.view == View::OneFeature;
                    rows.check(
                        if bars {
                            "Fit the figure to its rows"
                        } else {
                            "Fit the figure to its cells"
                        },
                        &mut o.fit_to_cells,
                    );
                    let cells = o.fit_to_cells;
                    rows.fitted_if(
                        cells,
                        if bars { "Row height:" } else { "Cell size:" },
                        &mut o.cell_size,
                        0.02..=2.0,
                        if bars { FitAxis::Down } else { FitAxis::Both },
                    );
                    if bars {
                        rows.fitted("Width:", &mut o.width, 2.0..=40.0, FitAxis::Across);
                        rows.fitted_if(!cells, "Height:", &mut o.height, 2.0..=40.0, FitAxis::Down);
                    } else {
                        // The cells are square, so the width and the
                        // height go together; fitted to its cells, the
                        // figure's size is shown.
                        rows.when(!cells, |rows| {
                            rows.shaped_size(&mut o.width, &mut o.height, &mut o.sized_by)
                        });
                    }
                }
            });
            dialog.group("Correlation", |rows| {
                rows.choice(
                    "Show:",
                    &mut co.view,
                    &[
                        (View::Matrix, "Every pair of features"),
                        (View::OneFeature, "Selected feature against all others"),
                        (
                            View::Pair,
                            "Selected feature against one other (scatter plot)",
                        ),
                    ],
                );
                rows.choice(
                    "Measure:",
                    &mut co.method,
                    &[
                        (CorrelationMethod::Spearman, "Spearman rank correlation"),
                        (CorrelationMethod::Pearson, "Pearson correlation"),
                    ],
                );
                rows.choice(
                    "Field to plot:",
                    &mut co.clr,
                    &[(true, "Centred log-ratios"), (false, "Proportions (%)")],
                );
                if mode != Mode::Correlation {
                    let mut groups: Vec<(Option<String>, &str)> =
                        vec![(None, "All samples of the analysis")];
                    groups.extend(context.groups.iter().map(|g| (Some(g.clone()), g.as_str())));
                    rows.choice("Samples:", group, &groups);
                }
            });
            dialog.group("Features", |rows| {
                let matrix = co.view == View::Matrix;
                rows.choice_if(
                    matrix,
                    "Rank features by:",
                    &mut co.ranking,
                    &[
                        (FeatureRanking::MeanAbundance, "Mean proportion"),
                        (FeatureRanking::Prevalence, "Prevalence"),
                    ],
                );
                rows.count_if(matrix, "Number of features:", &mut co.top, 0..=500);
                rows.when(matrix, |rows| {
                    rows.lines("Always include (one per line):", features)
                });
                rows.when(co.view == View::Pair, |rows| {
                    rows.feature_choice(
                        "Against:",
                        pair,
                        &context.features,
                        context.pair_partner.as_deref(),
                    );
                });
                rows.count_if(
                    co.view == View::OneFeature,
                    "Correlations shown:",
                    &mut co.partner_count,
                    1..=500,
                );
                rows.measure(
                    "Present in at least:",
                    &mut co.min_prevalence,
                    0.5,
                    0.0..=100.0,
                    " % of samples",
                );
                rows.check("Only active features", only_active);
            });
            if pair_view {
                // The scatter plot of two features has the settings of the
                // correlation scatter plot, kept apart from it.
                dialog.group(FIGURE_ELEMENTS, |rows| {
                    rows.fitted_line(scatter, true);
                });
                dialog.group(MARKERS, |rows| {
                    rows.marker_size(&mut scatter.marker_size);
                    rows.opacity(&mut scatter.opacity);
                    rows.check("Assign unique shapes", &mut scatter.unique_shapes);
                });
                dialog.group(AXES, |rows| rows.value_axes(scatter));
                dialog.legend(&mut scatter.legend);
                dialog.group(FONT_SIZES, |rows| {
                    rows.scatter_fonts(scatter, "Correlation and p-value");
                });
                dialog.group(STYLING, |rows| {
                    rows.truncate(&mut scatter.truncate_labels);
                    rows.truncate_names(&mut scatter.truncate_names);
                    rows.group_sizes(&mut scatter.show_group_sizes);
                });
            } else {
                dialog.group("Sorting", |rows| {
                    let matrix = co.view == View::Matrix;
                    rows.choice_if(
                        matrix,
                        "Order:",
                        &mut o.order,
                        &[
                            (Order::Cluster(Linkage::Average), "Cluster: average (UPGMA)"),
                            (
                                Order::Cluster(Linkage::Furthest),
                                "Cluster: furthest neighbour",
                            ),
                            (Order::Cluster(Linkage::Ward), "Cluster: Ward"),
                            (Order::Original, "As chosen"),
                        ],
                    );
                    rows.check_if(
                        matrix && matches!(o.order, Order::Cluster(_)),
                        "Show dendrogram",
                        &mut o.show_dendrogram,
                    );
                });
                dialog.group("Significance", |rows| {
                    rows.check(
                        "Mark significant correlations (*)",
                        &mut co.mark_significant,
                    );
                    rows.number_if(
                        co.mark_significant,
                        "Significance level (q-value):",
                        &mut co.q_threshold,
                        0.005,
                        0.0001..=1.0,
                    );
                    rows.number_if(
                        co.mark_significant,
                        "Correlation at least (|r|):",
                        &mut co.mark_min_coefficient,
                        0.01,
                        0.0..=1.0,
                    );
                });
                dialog.group("Values in the cells", |rows| {
                    let matrix = co.view == View::Matrix;
                    rows.check_if(matrix, "Show values", &mut o.show_values);
                    rows.font_if(
                        matrix && o.show_values,
                        "Font size:",
                        &mut o.value_font_size,
                    );
                });
                dialog.group("Colors", |rows| {
                    let maps: Vec<(ColorMap, &str)> =
                        ColorMap::ALL.iter().map(|&m| (m, m.name())).collect();
                    rows.choice("Color map:", &mut o.color_map, &maps);
                    rows.check("Reverse colors (red for positive)", &mut o.reverse_colors);
                    rows.when(co.view == View::Matrix, |rows| {
                        rows.color_range(
                            true,
                            (&mut o.color_range, &mut o.color_limits),
                            "-1 to 1",
                            "Smallest to largest coefficient",
                            (-1.0, 1.0),
                        )
                    });
                    rows.check_if(
                        co.view == View::Matrix,
                        "Show color bar",
                        &mut o.show_color_scale,
                    );
                });
                dialog.group(FONT_SIZES, |rows| {
                    rows.font_check("Feature names", &mut o.show_labels, &mut o.label_font_size);
                });
                dialog.group(STYLING, |rows| {
                    rows.truncate(&mut o.truncate_labels);
                });
            }
        }
        PlotKind::Heatmap => {
            let o = &mut settings.heatmap;
            let counts = &mut settings.heatmap_sequence_counts;
            let only_active = &mut settings.heatmap_only_active;
            let annotation = &mut settings.heatmap_annotation_field;
            let columns = &mut settings.heatmap_columns;
            dialog.group("Figure size", |rows| {
                rows.check("Fit the figure to its cells", &mut o.fit_to_cells);
                let cells = o.fit_to_cells;
                rows.fitted_if(
                    cells,
                    "Cell width:",
                    &mut o.cell_width,
                    0.02..=2.0,
                    FitAxis::Across,
                );
                rows.fitted_if(
                    cells,
                    "Cell height:",
                    &mut o.cell_height,
                    0.02..=2.0,
                    FitAxis::Down,
                );
                rows.fitted_if(!cells, "Width:", &mut o.width, 2.0..=40.0, FitAxis::Across);
                rows.fitted_if(!cells, "Height:", &mut o.height, 2.0..=40.0, FitAxis::Down);
            });
            dialog.group(VALUES, |rows| {
                rows.heatmap_columns(mode, columns);
                rows.choice(
                    "Field to plot:",
                    counts,
                    &[(false, "Proportions (%)"), (true, "Raw values")],
                );
                rows.check("Only active features", only_active);
                rows.optional_count(
                    "Most abundant features:",
                    &mut o.max_features,
                    25,
                    1..=5000,
                    "all",
                );
                rows.check("Standardise each feature (z-scores)", &mut o.standardise);
            });
            dialog.group("Sort rows", |rows| {
                rows.order("Order:", &mut o.row_order);
                let clustered = matches!(o.row_order, Order::Cluster(_));
                rows.check_if(clustered, "Show dendrogram", &mut o.show_row_dendrogram);
                let tree = clustered && o.show_row_dendrogram;
                rows.inches_if(
                    tree,
                    "Dendrogram width:",
                    &mut o.row_dendrogram_width,
                    0.1..=10.0,
                );
                rows.check_if(tree, "Color clusters", &mut o.show_row_clusters);
                rows.number_if(
                    tree && o.show_row_clusters,
                    "Dendrogram clustering threshold:",
                    &mut o.row_cluster_threshold,
                    0.01,
                    0.0..=1.0,
                );
            });
            dialog.group("Sort columns", |rows| {
                rows.order("Order:", &mut o.column_order);
                let clustered = matches!(o.column_order, Order::Cluster(_));
                rows.check_if(clustered, "Show dendrogram", &mut o.show_column_dendrogram);
                rows.inches_if(
                    clustered && o.show_column_dendrogram,
                    "Dendrogram height:",
                    &mut o.column_dendrogram_height,
                    0.1..=10.0,
                );
                // A second strip above the columns, beneath that of the
                // groups.
                rows.metadata_field("Second color bar:", annotation, context);
            });
            dialog.group("Values in the cells", |rows| {
                rows.check("Show values", &mut o.show_values);
                rows.choice_if(
                    o.show_values,
                    "Format:",
                    &mut o.number_format,
                    &[
                        (NumberFormat::Decimals, "Decimal places"),
                        (NumberFormat::Significant, "Significant digits"),
                    ],
                );
                rows.count_if(o.show_values, "Digits:", &mut o.digits, 0..=6);
                rows.font_if(o.show_values, "Font size:", &mut o.value_font_size);
            });
            dialog.group("Colors", |rows| {
                // Standardised values are neither logged nor zero.
                let plain = !o.standardise;
                rows.choice_if(
                    plain,
                    "Color scale:",
                    &mut o.scale,
                    &[(Scale::Linear, "Linear"), (Scale::Log10, "Log10")],
                );
                rows.number_if(
                    plain && o.scale == Scale::Log10,
                    "Smallest value shown:",
                    &mut o.log_floor,
                    0.0001,
                    0.000001..=10.0,
                );
                let maps: Vec<(ColorMap, &str)> =
                    ColorMap::ALL.iter().map(|&m| (m, m.name())).collect();
                rows.choice("Color map:", &mut o.color_map, &maps);
                let log = plain && o.scale == Scale::Log10;
                rows.color_range(
                    !log,
                    (&mut o.color_range, &mut o.color_limits),
                    if plain {
                        "From zero"
                    } else {
                        "Centred on zero"
                    },
                    "Smallest to largest value",
                    if plain { (0.0, 100.0) } else { (-3.0, 3.0) },
                );
                rows.check_if(plain, "Show zeros in grey", &mut o.grey_zeros);
                rows.check("Show color bar", &mut o.show_color_scale);
            });
            dialog.legend(&mut o.legend);
            dialog.group(FONT_SIZES, |rows| {
                rows.font_check(
                    "Feature and sample names",
                    &mut o.show_labels,
                    &mut o.label_font_size,
                );
            });
            dialog.group(STYLING, |rows| {
                rows.choice("Labels for:", &mut o.labels, &label_choices());
                rows.when(o.labels != composition::Labels::None, |rows| {
                    rows.angle(&mut o.label_angle, "upright");
                });
                rows.truncate(&mut o.truncate_labels);
                rows.truncate_names(&mut o.truncate_names);
                if grouped {
                    rows.group_sizes(&mut o.show_group_sizes);
                }
            });
        }
    }
    // A plot without other styling options still has its grid lines there.
    if !dialog.grid_lines.is_empty() && !dialog.titles.iter().any(|t| t == STYLING) {
        dialog.group(STYLING, |_| {});
    }
    for (grid, on) in std::mem::take(&mut dialog.grid_lines) {
        if on != settings.grid_lines(mode, kind, grid) {
            settings.set_grid_lines(kind, grid, on);
            dialog.changed = true;
        }
    }
    (dialog.changed, dialog.titles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_lines_go_only_where_an_axis_has_numbers() {
        let has = |mode, kind, grid| PlotSettings::has_grid(mode, kind, grid);
        for kind in [PlotKind::ExtendedErrorBar, PlotKind::PostHoc] {
            assert!(has(Mode::MultipleGroups, kind, Grid::Vertical));
            assert!(!has(Mode::MultipleGroups, kind, Grid::Horizontal));
        }
        assert!(has(Mode::TwoSamples, PlotKind::Bar, Grid::Vertical));
        assert!(!has(Mode::TwoSamples, PlotKind::Bar, Grid::Horizontal));
        assert!(has(Mode::TwoGroups, PlotKind::Bar, Grid::Horizontal));
        assert!(!has(Mode::TwoGroups, PlotKind::Bar, Grid::Vertical));
        assert!(!has(Mode::TwoSamples, PlotKind::ProfileBar, Grid::Vertical));
        for grid in [Grid::Horizontal, Grid::Vertical] {
            assert!(has(Mode::TwoGroups, PlotKind::Volcano, grid));
            assert!(!has(Mode::TwoGroups, PlotKind::Composition, grid));
            // Its only numbers are those of the color scale.
            assert!(!has(Mode::MultipleGroups, PlotKind::DistanceHeatmap, grid));
        }
        // The bars of an UpSet plot stand on names: lines across only,
        // under a switch that names no direction.
        assert!(has(
            Mode::MultipleGroups,
            PlotKind::SharedFeatures,
            Grid::Horizontal
        ));
        assert!(!has(
            Mode::MultipleGroups,
            PlotKind::SharedFeatures,
            Grid::Vertical
        ));
        assert!(PlotSettings::plain_grid_label(PlotKind::SharedFeatures));
        assert!(!PlotSettings::one_grid_switch(PlotKind::SharedFeatures));
        assert!(PlotSettings::plain_grid_label(PlotKind::Dendrogram));
        assert!(!PlotSettings::plain_grid_label(PlotKind::Bar));
        // The dendrogram has an axis of distances, across or up the plot
        // with the tree's orientation: one switch, for both directions.
        assert!(PlotSettings::one_grid_switch(PlotKind::Dendrogram));
        assert!(has(
            Mode::MultipleGroups,
            PlotKind::Dendrogram,
            Grid::Vertical
        ));
        assert!(!has(
            Mode::MultipleGroups,
            PlotKind::Dendrogram,
            Grid::Horizontal
        ));
        let mut settings = PlotSettings::default();
        assert_eq!(
            settings.grids(Mode::MultipleGroups, PlotKind::Dendrogram),
            (true, true)
        );
        settings.set_grid_lines(PlotKind::Dendrogram, Grid::Vertical, false);
        assert_eq!(
            settings.grids(Mode::MultipleGroups, PlotKind::Dendrogram),
            (false, false)
        );
        assert!(!PlotSettings::one_grid_switch(PlotKind::Volcano));
        // Both on by default, and set apart.
        let mut settings = PlotSettings::default();
        assert!(settings.grid_lines(Mode::TwoGroups, PlotKind::Volcano, Grid::Vertical));
        settings.set_grid_lines(PlotKind::Volcano, Grid::Vertical, false);
        assert!(!settings.grid_lines(Mode::TwoGroups, PlotKind::Volcano, Grid::Vertical));
        assert!(settings.grid_lines(Mode::TwoGroups, PlotKind::Volcano, Grid::Horizontal));
    }

    #[test]
    fn ancom_settings_follow_the_figure_size() {
        let ctx = egui::Context::default();
        let mut titles = Vec::new();
        let mut drawn = false;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut settings = PlotSettings::default();
            let mut own = |ui: &mut egui::Ui| {
                drawn = true;
                ui.label("Test of log-ratios:");
            };
            titles = show_groups(
                ui,
                Mode::MultipleGroups,
                PlotKind::Ancom,
                &mut settings,
                &Context::default(),
                Some(&mut own),
            )
            .1;
        });
        assert!(drawn);
        assert_eq!(titles[..2], ["Figure size", "Log-ratio tests"]);
    }

    #[test]
    fn co_occurrence_views_show_their_own_settings() {
        let ctx = egui::Context::default();
        let titles = |view| {
            let mut titles = Vec::new();
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                let mut settings = PlotSettings::default();
                settings.co_occurrence.view = view;
                titles = show_groups(
                    ui,
                    Mode::TwoGroups,
                    PlotKind::CoOccurrence,
                    &mut settings,
                    &Context::default(),
                    None,
                )
                .1;
            });
            titles
        };
        let heatmap = ["Sorting", "Significance", "Values in the cells", "Colors"];
        let scatter = [FIGURE_ELEMENTS, MARKERS, AXES, "Legend position"];
        let matrix = titles(View::Matrix);
        let pair = titles(View::Pair);
        for title in heatmap {
            assert!(matrix.iter().any(|t| t == title), "{matrix:?}");
            assert!(!pair.iter().any(|t| t == title), "{pair:?}");
        }
        for title in scatter {
            assert!(pair.iter().any(|t| t == title), "{pair:?}");
            assert!(!matrix.iter().any(|t| t == title), "{matrix:?}");
        }
    }

    #[test]
    fn every_plot_has_settings_and_can_be_reset() {
        let ctx = egui::Context::default();
        for mode in Mode::ALL {
            // The heatmap of groups too, which the heatmap's columns choose.
            let group_heatmap = HeatmapColumns::has_groups(mode).then_some(PlotKind::GroupHeatmap);
            for kind in PlotKind::available(mode)
                .iter()
                .copied()
                .chain(group_heatmap)
            {
                let mut settings = PlotSettings::default();
                let mut drawn = false;
                let mut titles = Vec::new();
                let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let before = ui.min_rect();
                    let (changed, shown) =
                        show_groups(ui, mode, kind, &mut settings, &Context::default(), None);
                    assert!(!changed);
                    titles = shown;
                    drawn = ui.min_rect().height() > before.height() + 40.0;
                });
                assert!(drawn, "{mode:?} {kind:?} has no settings");
                // The figure size comes first.
                assert_eq!(
                    titles.first().map(String::as_str),
                    Some("Figure size"),
                    "{mode:?} {kind:?}: {titles:?}"
                );
                // Styling, where there is any, comes last, once; every
                // plot that can have grid lines has them there.
                let others = titles.iter().filter(|t| *t == STYLING).count();
                assert!(others <= 1, "{mode:?} {kind:?}: {titles:?}");
                if others == 1 {
                    assert_eq!(
                        titles.last().map(String::as_str),
                        Some(STYLING),
                        "{mode:?} {kind:?}: {titles:?}"
                    );
                }
                if PlotSettings::has_grid(mode, kind, Grid::Horizontal)
                    || PlotSettings::has_grid(mode, kind, Grid::Vertical)
                {
                    assert_eq!(others, 1, "{mode:?} {kind:?}: {titles:?}");
                }
                // The groups every plot can have come in one order, with
                // a plot's own groups among them, and none twice.
                let ranks: Vec<usize> = titles
                    .iter()
                    .filter_map(|t| {
                        SHARED_ORDER
                            .iter()
                            .position(|names| names.contains(&t.as_str()))
                    })
                    .collect();
                assert!(
                    ranks.windows(2).all(|pair| pair[0] <= pair[1]),
                    "{mode:?} {kind:?}: {titles:?}"
                );
                for (i, title) in titles.iter().enumerate() {
                    assert!(
                        !titles[..i].contains(title),
                        "{mode:?} {kind:?}: {titles:?}"
                    );
                }
                // Nothing changes without the user doing something.
                assert_eq!(settings, PlotSettings::default());

                settings.error_bar.width = 12.0;
                settings.post_hoc.width = 12.0;
                settings.reset(mode, kind);
                match kind {
                    PlotKind::ExtendedErrorBar => assert_eq!(settings.error_bar.width, 7.0),
                    PlotKind::PostHoc => assert_eq!(settings.post_hoc.width, 7.0),
                    _ => assert_eq!(settings.error_bar.width, 12.0),
                }
            }
        }
    }
}
