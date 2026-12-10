//! Plots of a single feature across the samples of two or more groups: the
//! bar plot and the box plot.

use stamp_core::{GroupProfile, MultiGroupProfile};

use crate::axes::{
    self, fonts, group_color, legend, x_axis, y_axis, Frame, LabelRotation, LegendPosition,
    AXES_COLOR, INCH, TITLE_SIZE,
};
use crate::axis::Ticks;
pub use crate::composition::Labels;
use crate::composition::{group_label_angle, name_height, slanted};
use crate::figure::{Color, Figure, Stroke};
use crate::p_values::PValueKind;
use crate::text;

/// What is plotted for each sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Field {
    Proportion,
    SequenceCount,
}

impl Field {
    pub fn label(self) -> &'static str {
        match self {
            Field::Proportion => "Proportions (%)",
            Field::SequenceCount => "Raw values",
        }
    }
}

/// One group of samples with a value per sample.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    pub color: Color,
    pub samples: Vec<String>,
    pub values: Vec<f64>,
}

/// A feature's values in the samples of each group.
#[derive(Debug, Clone, PartialEq)]
pub struct FeatureData {
    pub feature: String,
    pub field: Field,
    pub groups: Vec<Group>,
    /// Formatted p-value to show in the corner, if any.
    pub p_value: Option<String>,
    /// What the p-value is, which names it; `None` for the p-value of a
    /// single test, written as "p".
    pub p_value_kind: Option<PValueKind>,
    /// The statistic of the test and the effect size that goes with it,
    /// each as it is written ("H = 5.213"): they go before the p-value.
    /// Empty for a test that reports none. Set by the caller.
    pub statistics: Vec<String>,
    /// Label of the value axis, where it is not one of the fields of a
    /// profile.
    pub value_label: Option<String>,
    /// The two groups hold paired samples: sample `i` of the first group
    /// belongs with sample `i` of the second (as in the profile of a paired
    /// test). Set by the caller.
    pub paired: bool,
    /// p-values of pairs of the groups, which the box plot can draw as
    /// brackets above their boxes. Set by the caller.
    pub comparisons: Vec<PairComparison>,
}

/// The p-value of a comparison of two groups of a [`FeatureData`].
#[derive(Debug, Clone, PartialEq)]
pub struct PairComparison {
    /// Indices of the two groups.
    pub first: usize,
    pub second: usize,
    pub p_value: f64,
    /// The p-value as it is written.
    pub text: String,
}

impl FeatureData {
    pub(crate) fn axis_label(&self) -> &str {
        self.value_label.as_deref().unwrap_or(self.field.label())
    }

    /// The p-value as it is written above a plot, after the statistics of
    /// its test: on one line where that is no wider than `width` at `size`
    /// points, and otherwise with the statistics on a line of their own
    /// above it. Empty without a p-value.
    pub(crate) fn p_lines(&self, size: f64, width: f64) -> Vec<String> {
        let Some(p) = &self.p_value else {
            return Vec::new();
        };
        let p = crate::p_values::p_value_text(p, self.p_value_kind);
        if self.statistics.is_empty() {
            return vec![p];
        }
        let statistics = self.statistics.join(", ");
        let line = format!("{statistics}, {p}");
        if crate::text::width(&line, size) <= width {
            vec![line]
        } else {
            vec![statistics, p]
        }
    }
}

impl FeatureData {
    /// Values of a feature in a two-group profile.
    pub fn from_group_profile(
        profile: &GroupProfile,
        feature: &str,
        field: Field,
    ) -> Option<FeatureData> {
        let f = profile.profile.feature(feature)?;
        let (values1, values2) = match field {
            Field::Proportion => profile.percentages(f),
            Field::SequenceCount => {
                let (a, b) = profile.counts(f);
                (a.to_vec(), b.to_vec())
            }
        };
        let group = |name: &str, index: usize, samples: &[String], values: Vec<f64>| Group {
            name: name.to_string(),
            color: group_color(index),
            samples: samples.to_vec(),
            values,
        };
        Some(FeatureData {
            feature: feature.to_string(),
            field,
            groups: vec![
                group(
                    &profile.group_name1,
                    0,
                    profile.samples_in_group1(),
                    values1,
                ),
                group(
                    &profile.group_name2,
                    1,
                    profile.samples_in_group2(),
                    values2,
                ),
            ],
            p_value: None,
            p_value_kind: None,
            statistics: Vec::new(),
            value_label: None,
            paired: false,
            comparisons: Vec::new(),
        })
    }

    /// Values of a feature in a multiple-group profile.
    pub fn from_multi_group_profile(
        profile: &MultiGroupProfile,
        feature: &str,
        field: Field,
    ) -> Option<FeatureData> {
        let f = profile.profile.feature(feature)?;
        let values: Vec<Vec<f64>> = match field {
            Field::Proportion => profile.percentages(f),
            Field::SequenceCount => profile.counts(f),
        };
        let groups = profile
            .group_names
            .iter()
            .zip(profile.samples_in_groups())
            .zip(values)
            .enumerate()
            .map(|(index, ((name, samples), values))| Group {
                name: name.clone(),
                color: group_color(index),
                samples: samples.to_vec(),
                values,
            })
            .collect();
        Some(FeatureData {
            feature: feature.to_string(),
            field,
            groups,
            p_value: None,
            p_value_kind: None,
            statistics: Vec::new(),
            value_label: None,
            paired: false,
            comparisons: Vec::new(),
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.groups.is_empty() || self.groups.iter().any(|g| g.values.is_empty())
    }

    fn max_value(&self) -> f64 {
        self.groups
            .iter()
            .flat_map(|g| g.values.iter().copied())
            .fold(0.0, f64::max)
    }
}

/// Appearance of the bar plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BarOptions {
    /// Width given to each sample.
    pub column_width: f64,
    pub height: f64,
    /// Draw a line at the mean of each group.
    pub show_averages: bool,
    /// Write the title (the feature's name) above the plot.
    pub show_title: bool,
    /// Size of the p-value written above the plot, in points.
    pub p_value_font_size: f64,
    pub show_p_value: bool,
    pub legend: LegendPosition,
    /// Shorten the feature's name to this many characters.
    pub truncate_labels: Option<usize>,
    /// Shorten the group and sample names to this many characters.
    pub truncate_names: Option<usize>,
    /// Write the number of samples of each group after its name, as in
    /// "Greenland (7)".
    pub show_group_sizes: bool,
    /// Size of the title (the feature's name) and the p-value, in points.
    pub title_font_size: f64,
    /// Logarithmic (base 10) value axis; samples without the feature get no
    /// bar and the axis is labelled 0 below a break.
    pub log_scale: bool,
    /// What the names beneath the bars name: each sample, each group (once,
    /// beneath its bars) or nothing.
    pub labels: Labels,
    /// Width of each bar, as a percentage of the column given to its
    /// sample; the rest is the space between bars.
    pub bar_width_percent: f64,
    /// Limits of the value axis; `None` fits it to the values. Bars end
    /// at the limits.
    pub value_limits: Option<(f64, f64)>,
    /// Angle of the names beneath the bars, in degrees from level (0) to
    /// upright (90); `None` writes sample names upright and group names
    /// level where they fit.
    pub label_angle: Option<f64>,
    /// The order of the samples within each group.
    pub sample_order: BarOrder,
    /// The order of the groups ([`GroupOrder::Category`] keeps the order
    /// given: the bar plot has no categories).
    pub group_order: GroupOrder,
    /// The order the groups are listed in (the Groups list of the window),
    /// for [`GroupOrder::AsGiven`] where the data's groups are in another
    /// order: the two groups of a comparison are first and second
    /// whichever is listed first. Empty: the order of the data. Filled in
    /// when the plot is drawn, not a setting.
    #[serde(skip)]
    pub groups_list: Vec<String>,
}

/// The order of the bars of a group in the bar plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum BarOrder {
    /// As in the profile.
    #[default]
    AsGiven,
    /// The largest value first.
    Descending,
    /// The smallest value first.
    Ascending,
    /// By the name of the sample.
    Name,
}

impl BarOrder {
    pub const ALL: [BarOrder; 4] = [
        BarOrder::AsGiven,
        BarOrder::Descending,
        BarOrder::Ascending,
        BarOrder::Name,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BarOrder::AsGiven => "As in the profile",
            BarOrder::Descending => "Largest value first",
            BarOrder::Ascending => "Smallest value first",
            BarOrder::Name => "Sample name",
        }
    }
}

impl Default for BarOptions {
    fn default() -> Self {
        BarOptions {
            column_width: 0.2,
            height: 6.0,
            show_averages: true,
            show_title: true,
            p_value_font_size: TITLE_SIZE,
            show_p_value: true,
            legend: LegendPosition::None,
            truncate_labels: Some(50),
            truncate_names: Some(50),
            show_group_sizes: false,
            title_font_size: TITLE_SIZE,
            log_scale: false,
            labels: Labels::Samples,
            bar_width_percent: 45.0,
            value_limits: None,
            label_angle: None,
            sample_order: BarOrder::AsGiven,
            group_order: GroupOrder::AsGiven,
            groups_list: Vec::new(),
        }
    }
}

pub(crate) fn shorten(text_: &str, limit: Option<usize>) -> String {
    match limit {
        Some(length) => text::truncate(text_, length),
        None => text_.to_string(),
    }
}

pub(crate) const NOTHING: &str =
    "Nothing to plot: no feature passes the filters, or the values do not vary.";

/// Bar plot: one bar per sample, grouped and colored by group.
pub fn bar_plot(data: &FeatureData, options: &BarOptions) -> Figure {
    crate::axes::fitted(|| bar_plot_unfitted(data, options))
}

/// [`bar_plot`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn bar_plot_unfitted(data: &FeatureData, options: &BarOptions) -> Figure {
    if data.is_empty() {
        return Figure::message(NOTHING);
    }
    // The groups, and the samples of each, in the order asked for.
    let sorted;
    let data = if options.sample_order == BarOrder::AsGiven
        && options.group_order == GroupOrder::AsGiven
        && options.groups_list.is_empty()
    {
        data
    } else {
        let mut copy = data.clone();
        let order = crate::multi_box::group_order(
            std::slice::from_ref(data),
            None,
            options.group_order,
            &options.groups_list,
        );
        copy.groups = order.iter().map(|&g| data.groups[g].clone()).collect();
        for group in &mut copy.groups {
            let mut order: Vec<usize> = (0..group.values.len().min(group.samples.len())).collect();
            match options.sample_order {
                BarOrder::Descending => {
                    order.sort_by(|&a, &b| group.values[b].total_cmp(&group.values[a]))
                }
                BarOrder::Ascending => {
                    order.sort_by(|&a, &b| group.values[a].total_cmp(&group.values[b]))
                }
                BarOrder::Name => order.sort_by_key(|&i| group.samples[i].to_lowercase()),
                BarOrder::AsGiven => {}
            }
            group.samples = order.iter().map(|&i| group.samples[i].clone()).collect();
            group.values = order.iter().map(|&i| group.values[i]).collect();
        }
        sorted = copy;
        &sorted
    };
    let sample_labels: Vec<String> = data
        .groups
        .iter()
        .flat_map(|g| g.samples.iter().map(|s| shorten(s, options.truncate_names)))
        .collect();
    let num_samples = sample_labels.len() as f64;

    let limited = crate::axis::usable_limits(options.value_limits);
    let axis = if options.log_scale || limited.is_some() {
        crate::multi_box::ValueAxis::with_limits(
            data.groups.iter().flat_map(|g| g.values.iter().copied()),
            options.log_scale,
            limited,
        )
    } else {
        None
    };
    let axis = axis.unwrap_or_else(|| {
        let ticks = Ticks::covering(0.0, data.max_value().max(f64::MIN_POSITIVE));
        crate::multi_box::ValueAxis {
            min: ticks.min,
            max: ticks.max,
            log: false,
            zero: None,
            break_at: None,
            ticks: ticks
                .positions
                .iter()
                .copied()
                .zip(ticks.labels())
                .collect(),
        }
    });
    let padding = 0.25 * INCH;
    let column = options.column_width * INCH;
    // Each group's name, its width, and the middle of its bars from the
    // left of the plot. A name is written across beneath its bars where
    // every name fits there, otherwise slanted.
    let group_names: Vec<(String, f64, f64)> = {
        let mut first = 0usize;
        data.groups
            .iter()
            .map(|g| {
                let name = axes::group_label(
                    &g.name,
                    options.truncate_names,
                    options.show_group_sizes.then_some(g.values.len()),
                );
                let middle = column * (first as f64 + g.values.len() as f64 / 2.0);
                first += g.values.len();
                let width = text::width(&name, fonts().tick);
                (name, width, middle)
            })
            .collect()
    };
    let chosen_angle = options
        .label_angle
        .filter(|a| a.is_finite())
        .map(|a| a.clamp(0.0, 90.0));
    let group_angle = if let Some(angle) = chosen_angle {
        angle
    } else if data
        .groups
        .iter()
        .zip(&group_names)
        .all(|(g, (_, width, _))| width + 4.0 <= column * g.values.len() as f64)
    {
        0.0
    } else {
        // Slanted, steeply enough that neighbouring names keep clear.
        let anchors: Vec<(f64, f64)> = group_names
            .iter()
            .map(|(_, width, middle)| (*middle, *width))
            .collect();
        group_label_angle(&anchors, axes::line_height(fonts().tick))
    };
    // Sample names are upright unless an angle is chosen.
    let sample_angle = chosen_angle.filter(|&a| a < 90.0);
    let label_height = match options.labels {
        Labels::Samples => sample_labels
            .iter()
            .map(|l| match sample_angle {
                Some(angle) => name_height(l, angle, fonts().tick),
                None => text::width(l, fonts().tick),
            })
            .fold(0.0, f64::max),
        Labels::Groups => group_names
            .iter()
            .map(|(name, _, _)| name_height(name, group_angle, fonts().tick))
            .fold(0.0, f64::max),
        Labels::None => 0.0,
    };
    let mut left =
        padding + axes::TICK_PAD + axis.label_width() + 4.0 + axes::line_height(fonts().axis_label);
    // A slanted name would reach past the left edge: the plot moves over,
    // keeping its columns.
    let names: Vec<(f64, f64, f64)> = match (options.labels, sample_angle) {
        (Labels::Groups, _) if group_angle > 0.0 => group_names
            .iter()
            .map(|(_, width, middle)| (left + middle, axes::name_reach(*width, group_angle), 1.0))
            .collect(),
        (Labels::Samples, Some(angle)) => sample_labels
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let width = text::width(name, fonts().tick);
                (
                    left + column * (i as f64 + 0.5),
                    axes::name_reach(width, angle),
                    1.0,
                )
            })
            .collect(),
        _ => Vec::new(),
    };
    left += axes::room_for_names(padding, names);
    // The p-value goes on a line of its own under the title: the plot is
    // often too narrow for both side by side. The statistics of its test
    // go before it, or on a line above where the bars are too narrow.
    let p_value = if options.show_p_value {
        data.p_lines(options.p_value_font_size, column * num_samples)
    } else {
        Vec::new()
    };
    let p_step = 1.2 * options.p_value_font_size;
    let p_line = p_step * p_value.len() as f64;
    // The title's line, unless it is left out; with neither the plot
    // starts at the padding.
    let title_line = if options.show_title {
        options.title_font_size
    } else if !p_value.is_empty() {
        0.0
    } else {
        5.0
    };
    let height = axes::set_height(options.height);
    let frame = Frame {
        left,
        top: padding + title_line + p_line,
        right: left + column * num_samples,
        bottom: height - padding - label_height - axes::TICK_PAD,
    };
    if !crate::axes::room(f64::INFINITY, frame.height() - 0.5 * INCH) {
        return Figure::message("The plot is too short for its labels; increase the figure height");
    }
    let mut figure = Figure::new(frame.right + padding, height);

    let y = frame.y_scale(axis.min, axis.max);
    let bar_width = column * (options.bar_width_percent / 100.0).clamp(0.05, 1.0);
    let outline = Stroke::solid(Color::BLACK, 1.0);
    let mut x_ticks = Vec::new();
    let mut column_index = 0usize;
    for group in &data.groups {
        let group_left = frame.left + column * column_index as f64;
        if options.show_averages {
            let mean = group.values.iter().sum::<f64>() / group.values.len() as f64;
            let right = group_left + column * group.values.len() as f64;
            // A mean beyond chosen limits is not drawn.
            if axis.contains(mean) {
                let at = y.map(axis.coord(mean));
                figure.line(
                    &[(group_left, at), (right, at)],
                    Stroke::solid(group.color, 1.0),
                );
            }
        }
        for (sample, &value) in group.samples.iter().zip(&group.values) {
            let x = frame.left + column * column_index as f64 + (column - bar_width) / 2.0;
            // Where the bar ends (the bottom of the frame without one).
            let mut bar_top = frame.bottom;
            // On a logarithmic axis a sample without the feature is a stub
            // up to the zero line (and has no bar if the axis has none),
            // and other bars rise from the break.
            if !(axis.log && value <= 0.0 && axis.zero.is_none()) {
                let (base, top) = axis.bar_ends(value.max(0.0));
                let (base, top) = (y.map(base), y.map(top));
                bar_top = top.min(base);
                figure.rect(
                    x,
                    top,
                    bar_width,
                    base - top,
                    Some(group.color),
                    Some(outline),
                );
            }
            if options.labels == Labels::Samples {
                let centre = x + bar_width / 2.0;
                x_ticks.push((centre, sample_labels[column_index].clone()));
            }
            figure.sample_region(
                x,
                frame.top,
                bar_width,
                frame.height(),
                sample,
                format!(
                    "{sample}\n{}\n{}: {value:.3}",
                    group.name,
                    data.axis_label()
                ),
            );
            figure.dot_last(
                x + bar_width / 2.0,
                bar_top - crate::figure::HIGHLIGHT_DOT_GAP,
            );
            column_index += 1;
        }
    }

    match sample_angle {
        // Names at an angle are written here; the axis draws its line.
        Some(angle) => {
            x_axis(
                &mut figure,
                &frame,
                &[],
                None,
                LabelRotation::Vertical,
                AXES_COLOR,
            );
            for (centre, name) in &x_ticks {
                figure.text(
                    *centre,
                    frame.bottom + axes::TICK_PAD,
                    name.clone(),
                    slanted(angle),
                );
            }
        }
        None => {
            x_axis(
                &mut figure,
                &frame,
                &x_ticks,
                None,
                LabelRotation::Vertical,
                AXES_COLOR,
            );
        }
    }
    y_axis(
        &mut figure,
        &frame,
        &axis.scaled(&y),
        Some(&crate::axes::scale_label(
            data.axis_label(),
            options.log_scale,
        )),
        AXES_COLOR,
    );
    if options.labels == Labels::Groups {
        for (name, _, middle) in &group_names {
            figure.text(
                frame.left + middle,
                frame.bottom + axes::TICK_PAD,
                name.clone(),
                slanted(group_angle),
            );
        }
    }
    axis.draw_break(&mut figure, &frame, &y, false);
    let title_frame = Frame {
        top: frame.top - p_line,
        ..frame
    };
    // Data without a name of its own (the alpha diversity of the samples,
    // named on the value axis) has no title.
    if options.show_title && !data.feature.is_empty() {
        axes::title(
            &mut figure,
            &title_frame,
            &shorten(&data.feature, options.truncate_labels),
            options.title_font_size,
        );
    }
    for (i, line) in p_value.iter().rev().enumerate() {
        let line_frame = Frame {
            top: frame.top - p_step * i as f64,
            ..frame
        };
        axes::title(&mut figure, &line_frame, line, options.p_value_font_size);
    }
    let entries: Vec<(String, Color)> = data
        .groups
        .iter()
        .map(|g| {
            let name = axes::group_label(
                &g.name,
                options.truncate_names,
                options.show_group_sizes.then_some(g.values.len()),
            );
            (name, g.color)
        })
        .collect();
    legend(&mut figure, &frame, &entries, options.legend);
    figure
}

/// How a box plot of several features is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoxLayout {
    /// The features along the category axis, with a box per group side by
    /// side at each, colored by group.
    Grouped,
    /// One panel per feature (small multiples), with the groups along the
    /// category axis of each.
    Panels,
}

/// The order of the groups in a box plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GroupOrder {
    /// As given (the order of the analysis's groups).
    AsGiven,
    Alphabetical,
    /// Highest median of the first feature first (ties by mean, then name).
    Median,
    /// By the category of each group in another metadata field (the most
    /// common value among its samples), then by name.
    Category,
}

/// How the samples of a group are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum BoxStyle {
    /// A box from the first to the third quartile with a line at the
    /// median, whiskers, and the samples beyond them.
    #[default]
    Box,
    /// The distribution of the samples as a smoothed outline (a kernel
    /// density estimate, mirrored), with a narrow box and median inside.
    Violin,
    /// Every sample as a point, moved aside just enough that points do not
    /// overlap (a beeswarm), with a line at the median.
    Swarm,
}

impl BoxStyle {
    pub const ALL: [BoxStyle; 3] = [BoxStyle::Box, BoxStyle::Violin, BoxStyle::Swarm];

    pub fn name(self) -> &'static str {
        match self {
            BoxStyle::Box => "Box",
            BoxStyle::Violin => "Violin",
            BoxStyle::Swarm => "Swarm",
        }
    }
}

/// Appearance of the box plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BoxOptions {
    pub width: f64,
    pub height: f64,
    /// Boxes, violins or swarms of points.
    pub style: BoxStyle,
    /// Mark the mean of each group with a star.
    pub show_averages: bool,
    /// Write the title (the feature's name) above the plot.
    pub show_title: bool,
    /// Size of the p-value written above the plot, in points.
    pub p_value_font_size: f64,
    pub show_p_value: bool,
    /// Shorten the features' names to this many characters.
    pub truncate_labels: Option<usize>,
    /// Shorten the group names to this many characters.
    pub truncate_names: Option<usize>,
    /// Size of the title (the feature's name) and the p-value, in points.
    pub title_font_size: f64,
    /// Logarithmic (base 10) value axis. The quartiles and whiskers are
    /// those of the values themselves; zeros are drawn on a line labelled 0
    /// below a break in the axis.
    pub log_scale: bool,
    /// Draw every sample as a small, semi-transparent point spread across
    /// its box (which replaces the crosses of samples beyond the whiskers).
    pub show_points: bool,
    /// Area of those points, in square points, as of the markers of other
    /// plots.
    pub marker_size: f64,
    /// Write the number of samples of each group after its name, as in
    /// "Greenland (7)".
    #[serde(alias = "show_counts")]
    pub show_group_sizes: bool,
    /// Boxes lying along a horizontal value axis.
    pub horizontal: bool,
    /// Angle of the names beneath the boxes, in degrees from level (0) to
    /// upright (90); `None` writes them level where they fit and at 45
    /// degrees where they do not. Boxes on their sides have their names
    /// level beside them.
    pub label_angle: Option<f64>,
    /// Layout of several features.
    pub layout: BoxLayout,
    /// With one panel per feature, the same value axis in every panel.
    pub shared_axis: bool,
    pub group_order: GroupOrder,
    /// The order the groups are listed in (the Groups list of the window),
    /// for [`GroupOrder::AsGiven`] where the data's groups are in another
    /// order: the two groups of a comparison are first and second
    /// whichever is listed first. Empty: the order of the data. Filled in
    /// when the plot is drawn, not a setting.
    #[serde(skip)]
    pub groups_list: Vec<String>,
    /// For two groups of paired samples ([`FeatureData::paired`]): join the
    /// two samples of each pair with a line between the boxes, colored by
    /// the group in which the value is higher. Several features are then
    /// drawn one panel each.
    pub show_pairs: bool,
    /// Limits of the value axis; `None` fits it to the values. What lies
    /// beyond the limits is cut off at them, and samples there are not
    /// drawn.
    pub value_limits: Option<(f64, f64)>,
    /// Draw the samples beyond the whiskers of a box (as crosses).
    pub show_outliers: bool,
    /// Notch each box about its median ([`notch`]): roughly, two groups
    /// whose notches do not overlap have different medians.
    pub notches: bool,
    /// Draw brackets, each with its p-value, above pairs of groups whose
    /// p-value ([`FeatureData::comparisons`]) is at or below
    /// `bracket_level` (1 for every pair). Only where the groups lie along
    /// the category axis: one feature, or one panel per feature.
    pub show_brackets: bool,
    pub bracket_level: f64,
}

impl Default for BoxOptions {
    fn default() -> Self {
        BoxOptions {
            width: 7.0,
            height: 7.0,
            style: BoxStyle::Box,
            show_averages: true,
            show_title: true,
            p_value_font_size: TITLE_SIZE,
            show_p_value: true,
            truncate_labels: Some(50),
            truncate_names: Some(50),
            show_group_sizes: false,
            title_font_size: TITLE_SIZE,
            log_scale: false,
            show_points: false,
            marker_size: 14.0,

            horizontal: false,
            label_angle: None,
            layout: BoxLayout::Grouped,
            shared_axis: true,
            group_order: GroupOrder::AsGiven,
            groups_list: Vec::new(),
            show_pairs: false,
            value_limits: None,
            show_outliers: true,
            notches: false,
            show_brackets: false,
            bracket_level: 0.05,
        }
    }
}

/// The notch of a box: the median give or take 1.57 times the
/// interquartile range over the square root of the number of values
/// (McGill, Tukey and Larsen 1978, as Matplotlib and R draw it). `None`
/// without any finite value.
pub fn notch(values: &[f64]) -> Option<(f64, f64)> {
    let stats = box_stats(values)?;
    let n = values.iter().filter(|v| v.is_finite()).count() as f64;
    let half = 1.57 * (stats.q3 - stats.q1) / n.sqrt();
    Some((stats.median - half, stats.median + half))
}

/// Five-number summary of a group, with the points beyond the whiskers.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxStats {
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    /// Most extreme values within 1.5 interquartile ranges of the box.
    pub whisker_low: f64,
    pub whisker_high: f64,
    pub outliers: Vec<f64>,
}

/// Quantile by linear interpolation between order statistics.
fn quantile(sorted: &[f64], q: f64) -> f64 {
    let position = q * (sorted.len() - 1) as f64;
    let (low, high) = (position.floor() as usize, position.ceil() as usize);
    sorted[low] + (position - low as f64) * (sorted[high] - sorted[low])
}

pub fn box_stats(values: &[f64]) -> Option<BoxStats> {
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(f64::total_cmp);
    let (q1, median, q3) = (
        quantile(&sorted, 0.25),
        quantile(&sorted, 0.5),
        quantile(&sorted, 0.75),
    );
    let reach = 1.5 * (q3 - q1);
    let inside = |v: &&f64| **v >= q1 - reach && **v <= q3 + reach;
    let whisker_low = sorted.iter().find(inside).copied().unwrap_or(q1).min(q1);
    let whisker_high = sorted
        .iter()
        .rev()
        .find(inside)
        .copied()
        .unwrap_or(q3)
        .max(q3);
    let outliers = sorted
        .iter()
        .copied()
        .filter(|v| *v < whisker_low || *v > whisker_high)
        .collect();
    Some(BoxStats {
        q1,
        median,
        q3,
        whisker_low,
        whisker_high,
        outliers,
    })
}

/// A five-pointed star, for marking means.
pub(crate) fn star(figure: &mut Figure, x: f64, y: f64, radius: f64) {
    let points = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { radius } else { radius * 0.4 };
            let angle = std::f64::consts::PI * (i as f64 / 5.0) - std::f64::consts::FRAC_PI_2;
            (x + r * angle.cos(), y + r * angle.sin())
        })
        .collect();
    figure.shapes.push(crate::figure::Shape::Polygon {
        points,
        fill: Some(Color::WHITE),
        stroke: Some(Stroke::solid(Color::BLACK, 0.5)),
    });
}

/// Box plot: the distribution of a feature in each group. See
/// [`crate::multi_box::plot`] for several features.
pub fn box_plot(data: &FeatureData, options: &BoxOptions) -> Figure {
    crate::multi_box::plot(std::slice::from_ref(data), None, options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;

    fn data() -> FeatureData {
        FeatureData {
            feature: "Bacteroides".to_string(),
            field: Field::Proportion,
            groups: vec![
                Group {
                    name: "Lean".to_string(),
                    color: group_color(0),
                    samples: vec!["L1".into(), "L2".into(), "L3".into()],
                    values: vec![10.0, 12.0, 14.0],
                },
                Group {
                    name: "Obese".to_string(),
                    color: group_color(1),
                    samples: vec!["O1".into(), "O2".into()],
                    values: vec![30.0, 34.0],
                },
            ],
            p_value: Some("0.012".to_string()),
            p_value_kind: None,
            statistics: Vec::new(),
            value_label: None,
            paired: false,
            comparisons: Vec::new(),
        }
    }

    fn texts(figure: &Figure) -> Vec<String> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn rect_count(figure: &Figure, color: Color) -> usize {
        figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == color))
            .count()
    }

    #[test]
    fn long_slanted_names_stay_inside_the_figure() {
        let long = "Glacier-fed stream sediment of the far north";
        let padding = 0.25 * INCH;
        let group = |k: usize| Group {
            name: format!("G{k}"),
            color: group_color(k),
            samples: vec![format!("S{k}")],
            values: vec![1.0 + k as f64],
        };
        // The long name first, where it would reach furthest, or second,
        // where it still reaches past a short first name.
        for place in [0, 1] {
            let mut data = data();
            data.groups = (0..7).map(group).collect();
            data.groups[place].name = long.to_string();
            data.groups[place].samples[0] = long.to_string();
            for (labels, angle) in [
                (Labels::Groups, None),
                (Labels::Groups, Some(30.0)),
                (Labels::Samples, Some(30.0)),
                (Labels::Samples, Some(60.0)),
            ] {
                let options = BarOptions {
                    labels,
                    label_angle: angle,
                    ..BarOptions::default()
                };
                let figure = bar_plot(&data, &options);
                let left = axes::left_of_text(&figure, long);
                assert!(
                    left >= padding - 1e-6,
                    "{place} {labels:?} {angle:?}: {left}"
                );
            }
        }
    }

    #[test]
    fn bar_plot_has_a_bar_per_sample() {
        let figure = bar_plot(&data(), &BarOptions::default());
        assert_eq!(rect_count(&figure, group_color(0)), 3);
        assert_eq!(rect_count(&figure, group_color(1)), 2);
        assert_eq!(figure.regions.len(), 5);
        assert!(figure.regions[3].tooltip.contains("Obese"));
        // Each bar is its sample's.
        assert_eq!(
            (figure.regions[3].item.as_str(), figure.regions[3].kind),
            ("O1", crate::figure::ItemKind::Sample)
        );
        let texts = texts(&figure);
        for expected in [
            "Bacteroides",
            "p = 0.012",
            "Proportions (%)",
            "L1",
            "O2",
            "35",
        ] {
            assert!(
                texts.iter().any(|t| t == expected),
                "missing {expected} in {texts:?}"
            );
        }
        // A p-value of the analysis is named by its correction.
        let mut storey = data();
        storey.p_value_kind = Some(PValueKind::QValue);
        assert!(
            super::tests::texts(&bar_plot(&storey, &BarOptions::default()))
                .iter()
                .any(|t| t == "q-value = 0.012")
        );
        // Width grows with the number of samples.
        let mut more = data();
        more.groups[0].samples.push("L4".into());
        more.groups[0].values.push(11.0);
        assert!(bar_plot(&more, &BarOptions::default()).width > figure.width);
    }

    #[test]
    fn the_bar_plot_p_value_is_under_its_title() {
        let place = |figure: &Figure, wanted: &str| {
            figure
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { x, y, text, .. } if text == wanted => Some((*x, *y)),
                    _ => None,
                })
                .unwrap()
        };
        let figure = bar_plot(&data(), &BarOptions::default());
        let (title_x, title_y) = place(&figure, "Bacteroides");
        let (p_x, p_y) = place(&figure, "p = 0.012");
        assert_eq!(p_x, title_x);
        assert!(
            p_y - title_y > axes::line_height(TITLE_SIZE),
            "{title_y} {p_y}"
        );
        // Without the p-value the plot takes its line.
        let plain = bar_plot(
            &data(),
            &BarOptions {
                show_p_value: false,
                ..BarOptions::default()
            },
        );
        assert_eq!(place(&plain, "Bacteroides"), (title_x, title_y));
    }

    #[test]
    fn bar_plot_options() {
        let plain = BarOptions {
            show_averages: false,
            show_p_value: false,
            ..BarOptions::default()
        };
        let figure = bar_plot(&data(), &plain);
        assert!(!texts(&figure).iter().any(|t| t.starts_with("p = ")));
        let with_legend = bar_plot(
            &data(),
            &BarOptions {
                legend: LegendPosition::UpperLeft,
                ..plain.clone()
            },
        );
        assert_eq!(with_legend.shapes.len(), figure.shapes.len() + 4);
        assert_eq!(
            bar_plot(&data(), &BarOptions::default()).shapes.len(),
            figure.shapes.len() + 3
        );
    }

    #[test]
    fn bar_plot_groups_can_be_put_in_order() {
        // Groups listed Zeta (lower values), then Obese.
        let mut listed = data();
        listed.groups[0].name = "Zeta".to_string();
        let order = |group_order: GroupOrder, sample_order: BarOrder| -> Vec<String> {
            bar_plot(
                &listed,
                &BarOptions {
                    group_order,
                    sample_order,
                    ..BarOptions::default()
                },
            )
            .regions
            .iter()
            .map(|r| r.item.clone())
            .collect()
        };
        let given = order(GroupOrder::AsGiven, BarOrder::AsGiven);
        assert_eq!(given, ["L1", "L2", "L3", "O1", "O2"]);
        assert_eq!(
            order(GroupOrder::Alphabetical, BarOrder::AsGiven),
            ["O1", "O2", "L1", "L2", "L3"]
        );
        assert_eq!(
            order(GroupOrder::Median, BarOrder::AsGiven),
            ["O1", "O2", "L1", "L2", "L3"]
        );
        // With the samples of each group in order too, and keeping their
        // colors.
        assert_eq!(
            order(GroupOrder::Median, BarOrder::Descending),
            ["O2", "O1", "L3", "L2", "L1"]
        );
        let figure = bar_plot(
            &listed,
            &BarOptions {
                group_order: GroupOrder::Median,
                ..BarOptions::default()
            },
        );
        let first = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Rect {
                    x, fill: Some(c), ..
                } if *c == group_color(1) => Some(*x),
                _ => None,
            })
            .unwrap();
        let lean = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Rect {
                    x, fill: Some(c), ..
                } if *c == group_color(0) => Some(*x),
                _ => None,
            })
            .unwrap();
        assert!(first < lean);
    }

    #[test]
    fn bar_plot_order_limits_and_slanted_names() {
        let order = |sample_order: BarOrder| -> Vec<String> {
            bar_plot(
                &data(),
                &BarOptions {
                    sample_order,
                    ..BarOptions::default()
                },
            )
            .regions
            .iter()
            .map(|r| r.item.clone())
            .collect()
        };
        // Within each group; the groups stay where they are.
        assert_eq!(order(BarOrder::AsGiven), ["L1", "L2", "L3", "O1", "O2"]);
        assert_eq!(order(BarOrder::Descending), ["L3", "L2", "L1", "O2", "O1"]);
        assert_eq!(order(BarOrder::Ascending), ["L1", "L2", "L3", "O1", "O2"]);
        let mut unsorted = data();
        unsorted.groups[0].samples = vec!["c".into(), "a".into(), "b".into()];
        let named = bar_plot(
            &unsorted,
            &BarOptions {
                sample_order: BarOrder::Name,
                ..BarOptions::default()
            },
        );
        let names: Vec<&str> = named.regions.iter().map(|r| r.item.as_str()).collect();
        assert_eq!(names, ["a", "b", "c", "O1", "O2"]);
        // The values went with their samples.
        assert!(named.regions[0].tooltip.contains("12"));

        // Limits of the value axis: its ticks end there, and a bar that
        // would pass the top stops at it.
        let limited = bar_plot(
            &data(),
            &BarOptions {
                value_limits: Some((0.0, 20.0)),
                show_averages: false,
                ..BarOptions::default()
            },
        );
        let numbers: Vec<f64> = texts(&limited)
            .iter()
            .filter_map(|t| t.parse().ok())
            .collect();
        assert_eq!(numbers.iter().copied().fold(0.0, f64::max), 20.0);
        let tops = |figure: &Figure, color: Color| -> Vec<f64> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect {
                        y, fill: Some(c), ..
                    } if *c == color => Some(*y),
                    _ => None,
                })
                .collect()
        };
        let obese = tops(&limited, group_color(1));
        assert_eq!(obese.len(), 2);
        assert!(
            (obese[0] - obese[1]).abs() < 1e-9,
            "30 and 34 both end at 20"
        );
        let lean = tops(&limited, group_color(0));
        assert!(lean.iter().all(|&top| top > obese[0]));

        // Names at an angle.
        let rotations = |label_angle: Option<f64>| -> Vec<f64> {
            bar_plot(
                &data(),
                &BarOptions {
                    label_angle,
                    ..BarOptions::default()
                },
            )
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, style, .. } if ["L1", "O2"].contains(&text.as_str()) => {
                    Some(style.rotation)
                }
                _ => None,
            })
            .collect()
        };
        assert_eq!(rotations(Some(45.0)), [45.0; 2]);
        assert_eq!(rotations(Some(0.0)), [0.0; 2]);
    }

    #[test]
    fn bar_plot_names_the_samples_the_groups_or_nothing() {
        let with = |labels: Labels| {
            let figure = bar_plot(
                &data(),
                &BarOptions {
                    labels,
                    ..BarOptions::default()
                },
            );
            let names = |names: &[&str]| {
                names
                    .iter()
                    .filter(|n| texts(&figure).iter().any(|t| t == *n))
                    .count()
            };
            (
                names(&["L1", "L2", "L3", "O1", "O2"]),
                names(&["Lean", "Obese"]),
            )
        };
        assert_eq!(with(Labels::Samples), (5, 0));
        assert_eq!(with(Labels::Groups), (0, 2));
        assert_eq!(with(Labels::None), (0, 0));

        // A group's name is beneath the middle of its bars, across when it
        // fits there.
        let figure = bar_plot(
            &data(),
            &BarOptions {
                labels: Labels::Groups,
                ..BarOptions::default()
            },
        );
        let bars: Vec<(f64, f64)> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect {
                    x,
                    width,
                    fill: Some(c),
                    ..
                } if *c == group_color(0) => Some((*x, *width)),
                _ => None,
            })
            .collect();
        let middle = (bars[0].0 + bars[2].0 + bars[2].1) / 2.0;
        let (x, rotation) = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { x, text, style, .. } if text == "Lean" => Some((*x, style.rotation)),
                _ => None,
            })
            .unwrap();
        assert!((x - middle).abs() < 1e-9, "{x} {middle}");
        assert_eq!(rotation, 0.0);
        // Narrow columns slant the names, steeply enough that the two
        // names (2.5 columns apart) are a line apart across their lines.
        let narrow = bar_plot(
            &data(),
            &BarOptions {
                labels: Labels::Groups,
                column_width: 0.05,
                ..BarOptions::default()
            },
        );
        let angle = |name: &str| {
            narrow
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { text, style, .. } if text == name => Some(style.rotation),
                    _ => None,
                })
                .unwrap()
        };
        let rotation = angle("Lean");
        assert_eq!(rotation, angle("Obese"));
        assert!(
            rotation > crate::composition::GROUP_LABEL_ANGLE && rotation < 90.0,
            "{rotation}"
        );
        let apart = 2.5 * 0.05 * INCH;
        assert!(apart * rotation.to_radians().sin() >= axes::line_height(fonts().tick));
        // The least such angle, to the degree.
        assert!(apart * (rotation - 1.0).to_radians().sin() < axes::line_height(fonts().tick));
    }

    #[test]
    fn the_bars_can_be_made_wider() {
        let widths = |percent: f64| {
            let figure = bar_plot(
                &data(),
                &BarOptions {
                    bar_width_percent: percent,
                    ..BarOptions::default()
                },
            );
            let bars: Vec<(f64, f64)> = figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect {
                        x,
                        width,
                        fill: Some(c),
                        ..
                    } if *c == group_color(0) => Some((*x, *width)),
                    _ => None,
                })
                .collect();
            (bars[0].1, bars[1].0 - (bars[0].0 + bars[0].1), figure.width)
        };
        let column = BarOptions::default().column_width * INCH;
        let (width, space, figure_width) = widths(45.0);
        assert!((width - 0.45 * column).abs() < 1e-9);
        assert!((space - 0.55 * column).abs() < 1e-9);
        // Wider bars leave less space between them, in a figure of the
        // same width.
        let (width, space, wider_figure) = widths(90.0);
        assert!((width - 0.9 * column).abs() < 1e-9);
        assert!((space - 0.1 * column).abs() < 1e-9);
        assert_eq!(wider_figure, figure_width);
        let (_, space, _) = widths(100.0);
        assert!(space.abs() < 1e-9);
    }

    #[test]
    fn bar_plot_on_a_logarithmic_axis() {
        let mut data = data();
        data.groups[0].values = vec![0.0, 0.02, 3.0];
        let figure = bar_plot(
            &data,
            &BarOptions {
                log_scale: true,
                ..BarOptions::default()
            },
        );
        assert_eq!(rect_count(&figure, group_color(0)), 3);
        assert_eq!(figure.regions.len(), 5);
        let texts = texts(&figure);
        for expected in ["0", "0.01", "1", "100"] {
            assert!(
                texts.iter().any(|t| t == expected),
                "missing {expected} in {texts:?}"
            );
        }
        // The sample without the feature is a stub up to the zero line,
        // and the other bars rise from the break: none runs through it.
        let zero = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { y, text, .. } if text == "0" => Some(*y),
                _ => None,
            })
            .unwrap();
        let broken = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line { points, stroke } if stroke.dash.is_some() => Some(points[0].1),
                _ => None,
            })
            .unwrap();
        assert!(zero > broken);
        let bars: Vec<(f64, f64)> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect {
                    y,
                    height,
                    fill: Some(c),
                    ..
                } if *c == group_color(0) || *c == group_color(1) => Some((*y, y + height)),
                _ => None,
            })
            .collect();
        assert_eq!(bars.len(), 5);
        let is_stub = |top: f64| (top - zero).abs() < 1e-9;
        assert_eq!(bars.iter().filter(|b| is_stub(b.0)).count(), 1);
        for &(top, bottom) in &bars {
            if is_stub(top) {
                assert!(bottom > zero);
            } else {
                assert!(
                    (bottom - broken).abs() < 1e-9 && top < broken,
                    "{top} {bottom}"
                );
            }
        }
    }

    #[test]
    fn box_statistics() {
        let s = box_stats(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 100.0]).unwrap();
        assert_eq!((s.q1, s.median, s.q3), (3.25, 5.5, 7.75));
        assert_eq!((s.whisker_low, s.whisker_high), (1.0, 9.0));
        assert_eq!(s.outliers, [100.0]);
        let single = box_stats(&[4.0]).unwrap();
        assert_eq!((single.q1, single.whisker_high), (4.0, 4.0));
        assert!(box_stats(&[]).is_none());
        assert!(box_stats(&[f64::NAN]).is_none());
    }

    #[test]
    fn box_plot_has_a_box_per_group() {
        let figure = box_plot(&data(), &BoxOptions::default());
        assert_eq!(rect_count(&figure, group_color(0)), 1);
        assert_eq!(rect_count(&figure, group_color(1)), 1);
        assert_eq!(figure.regions.len(), 2);
        assert!(figure.regions[0].tooltip.contains("Median: 12.000"));
        let texts = texts(&figure);
        assert!(texts.contains(&"Lean".to_string()) && texts.contains(&"Obese".to_string()));
        assert!((figure.width - 504.0).abs() < 1e-9);
        // Stars mark the means.
        let stars = figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Polygon { points, .. } if points.len() == 10))
            .count();
        assert_eq!(stars, 2);
    }

    #[test]
    fn degenerate_data() {
        let mut empty = data();
        empty.groups[1].values.clear();
        assert_eq!(texts(&bar_plot(&empty, &BarOptions::default())), [NOTHING]);
        assert_eq!(texts(&box_plot(&empty, &BoxOptions::default())), [NOTHING]);
        let tiny = box_plot(
            &data(),
            &BoxOptions {
                width: 1.0,
                ..BoxOptions::default()
            },
        );
        assert!(texts(&tiny)[0].contains("too small"));
    }

    /// The title and the p-value of the bar and box plots are each left
    /// out when asked, alone or together, and nothing else changes.
    #[test]
    fn the_title_and_the_p_value_can_each_be_left_out() {
        const TITLE: &str = "Bacteroides";
        const P_VALUE: &str = "p = 0.012";
        let has = |figure: &Figure, wanted: &str| texts(figure).iter().any(|t| t == wanted);
        let others = |figure: &Figure| {
            let mut texts = texts(figure);
            texts.retain(|t| t != TITLE && t != P_VALUE);
            texts
        };
        // The top of the highest area drawn: bars or boxes.
        let top = |figure: &Figure| {
            figure
                .regions
                .iter()
                .map(|r| r.y)
                .fold(f64::INFINITY, f64::min)
        };
        for (show_title, show_p_value) in
            [(true, true), (true, false), (false, true), (false, false)]
        {
            let boxes = box_plot(
                &data(),
                &BoxOptions {
                    show_title,
                    show_p_value,
                    ..BoxOptions::default()
                },
            );
            let bars = bar_plot(
                &data(),
                &BarOptions {
                    show_title,
                    show_p_value,
                    ..BarOptions::default()
                },
            );
            let (all_boxes, all_bars) = (
                box_plot(&data(), &BoxOptions::default()),
                bar_plot(&data(), &BarOptions::default()),
            );
            for (figure, all) in [(&boxes, &all_boxes), (&bars, &all_bars)] {
                assert_eq!(has(figure, TITLE), show_title);
                assert_eq!(has(figure, P_VALUE), show_p_value);
                assert_eq!(others(figure), others(all));
                assert_eq!(figure.regions.len(), all.regions.len());
            }
            // The bars take the room of the lines left out.
            if !(show_title && show_p_value) {
                assert!(top(&bars) < top(&all_bars) - 1.0);
            }
        }
        // Several features, a panel each: no titles, the p-values stay.
        let two = [data(), data()];
        let panels = crate::multi_box::plot(
            &two,
            None,
            &BoxOptions {
                layout: BoxLayout::Panels,
                show_title: false,
                ..BoxOptions::default()
            },
        );
        assert!(!has(&panels, TITLE));
        assert_eq!(texts(&panels).iter().filter(|t| *t == P_VALUE).count(), 2);
    }

    #[test]
    fn titles_follow_their_option_and_axes_the_shared_fonts() {
        let size = |figure: &Figure, wanted: &str| {
            figure
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { text, style, .. } if text == wanted => Some(style.size),
                    _ => None,
                })
                .unwrap()
        };
        let options = BoxOptions {
            title_font_size: 13.0,
            ..BoxOptions::default()
        };
        let figure = box_plot(&data(), &options);
        assert_eq!(size(&figure, "Bacteroides"), 13.0);
        // The p-value has a size of its own.
        assert_eq!(
            size(&figure, "p = 0.012"),
            BoxOptions::default().p_value_font_size
        );
        let options = BoxOptions {
            title_font_size: 13.0,
            p_value_font_size: 7.0,
            ..BoxOptions::default()
        };
        let figure = box_plot(&data(), &options);
        assert_eq!(size(&figure, "Bacteroides"), 13.0);
        assert_eq!(size(&figure, "p = 0.012"), 7.0);
        let bars = BarOptions {
            title_font_size: 13.0,
            p_value_font_size: 7.0,
            ..BarOptions::default()
        };
        let figure = bar_plot(&data(), &bars);
        assert_eq!(size(&figure, "Bacteroides"), 13.0);
        assert_eq!(size(&figure, "p = 0.012"), 7.0);
        let shared = crate::axes::Fonts {
            tick: 10.0,
            axis_label: 12.0,
            legend: 9.0,
            ..crate::axes::Fonts::default()
        };
        let figure = crate::axes::with_fonts(shared, || box_plot(&data(), &BoxOptions::default()));
        assert_eq!(size(&figure, "Bacteroides"), crate::axes::TITLE_SIZE);
        assert_eq!(size(&figure, data().axis_label()), 12.0);
        assert_eq!(size(&figure, &data().groups[0].name), 10.0);
    }

    #[test]
    fn the_bar_plot_can_give_the_sizes_of_its_groups() {
        let written = |show_group_sizes, (labels, legend)| {
            texts(&bar_plot(
                &data(),
                &BarOptions {
                    show_group_sizes,
                    labels,
                    legend,
                    ..BarOptions::default()
                },
            ))
        };
        // The groups are named beneath their bars, or in the legend.
        for named in [
            (Labels::Groups, LegendPosition::None),
            (Labels::Samples, LegendPosition::Right),
        ] {
            let plain = written(false, named);
            assert!(plain.contains(&"Lean".to_string()), "{plain:?}");
            assert!(!plain.contains(&"Lean (3)".to_string()), "{plain:?}");
            let sized = written(true, named);
            assert!(sized.contains(&"Lean (3)".to_string()), "{sized:?}");
            assert!(sized.contains(&"Obese (2)".to_string()), "{sized:?}");
        }
    }
}
