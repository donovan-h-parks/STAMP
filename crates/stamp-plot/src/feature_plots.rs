//! Plots of a single feature across the samples of two or more groups: the
//! bar plot and the box plot.

use stamp_core::{GroupProfile, MultiGroupProfile};

use crate::axes::{
    self, fonts, group_color, legend, x_axis, y_axis, Frame, LabelRotation, LegendPosition,
    AXES_COLOR, INCH, TITLE_SIZE,
};
use crate::axis::Ticks;
pub use crate::composition::Labels;
use crate::composition::{name_height, slanted, GROUP_LABEL_ANGLE};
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
    /// Label of the value axis, where it is not one of the fields of a
    /// profile.
    pub value_label: Option<String>,
    /// The two groups hold paired samples: sample `i` of the first group
    /// belongs with sample `i` of the second (as in the profile of a paired
    /// test). Set by the caller.
    pub paired: bool,
}

impl FeatureData {
    pub(crate) fn axis_label(&self) -> &str {
        self.value_label.as_deref().unwrap_or(self.field.label())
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
            value_label: None,
            paired: false,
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
            Field::SequenceCount => profile.counts(f).into_iter().map(<[f64]>::to_vec).collect(),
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
            value_label: None,
            paired: false,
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

/// What the error bar on the average of a group spans, either side of the
/// average.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum AverageError {
    /// No error bar.
    #[default]
    None,
    /// The standard deviation of the group's samples: how much they vary.
    StdDev,
    /// The standard error of the mean: how well the average is known.
    StdError,
    /// The 95% confidence interval of the mean (Student's t).
    Ci95,
}

impl AverageError {
    pub const ALL: [AverageError; 4] = [
        AverageError::None,
        AverageError::StdDev,
        AverageError::StdError,
        AverageError::Ci95,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AverageError::None => "None",
            AverageError::StdDev => "Standard deviation",
            AverageError::StdError => "Standard error of the mean",
            AverageError::Ci95 => "95% confidence interval",
        }
    }

    /// How far the bar reaches either side of the mean of `values`; none
    /// for fewer than two values, which have no spread.
    pub fn half_width(self, values: &[f64]) -> Option<f64> {
        let n = values.len() as f64;
        if self == AverageError::None || values.len() < 2 {
            return None;
        }
        let mean = values.iter().sum::<f64>() / n;
        let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
        let std_dev = variance.sqrt();
        let std_error = std_dev / n.sqrt();
        Some(match self {
            AverageError::None => return None,
            AverageError::StdDev => std_dev,
            AverageError::StdError => std_error,
            AverageError::Ci95 => stamp_core::stats::dist::t_isf(0.025, n - 1.0) * std_error,
        })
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
    /// The error bar drawn on each group's average, when averages are
    /// shown.
    pub average_error: AverageError,
    pub show_p_value: bool,
    pub legend: LegendPosition,
    pub truncate_labels: Option<usize>,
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
}

impl Default for BarOptions {
    fn default() -> Self {
        BarOptions {
            column_width: 0.2,
            height: 6.0,
            show_averages: true,
            average_error: AverageError::None,
            show_p_value: true,
            legend: LegendPosition::None,
            truncate_labels: Some(50),
            title_font_size: TITLE_SIZE,
            log_scale: false,
            labels: Labels::Samples,
            bar_width_percent: 45.0,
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

/// Bar plot: one bar per sample, grouped and coloured by group.
pub fn bar_plot(data: &FeatureData, options: &BarOptions) -> Figure {
    if data.is_empty() {
        return Figure::message(NOTHING);
    }
    let sample_labels: Vec<String> = data
        .groups
        .iter()
        .flat_map(|g| {
            g.samples
                .iter()
                .map(|s| shorten(s, options.truncate_labels))
        })
        .collect();
    let num_samples = sample_labels.len() as f64;

    // The mean of each group and how far its error bar reaches either
    // side, where one is drawn.
    let errors: Vec<Option<(f64, f64)>> = data
        .groups
        .iter()
        .map(|g| {
            let shown = options.show_averages && !g.values.is_empty();
            let half = options
                .average_error
                .half_width(&g.values)
                .filter(|_| shown)?;
            let mean = g.values.iter().sum::<f64>() / g.values.len() as f64;
            Some((mean, half))
        })
        .collect();
    // The axis reaches the top of the highest error bar.
    let error_tops = errors.iter().flatten().map(|(mean, half)| mean + half);
    let axis = if options.log_scale {
        crate::multi_box::ValueAxis::new(
            data.groups
                .iter()
                .flat_map(|g| g.values.iter().copied())
                .chain(error_tops.clone()),
            true,
        )
    } else {
        None
    };
    let axis = axis.unwrap_or_else(|| {
        let highest = error_tops.clone().fold(data.max_value(), f64::max);
        let ticks = Ticks::covering(0.0, highest.max(f64::MIN_POSITIVE));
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
                let name = shorten(&g.name, options.truncate_labels);
                let middle = column * (first as f64 + g.values.len() as f64 / 2.0);
                first += g.values.len();
                let width = text::width(&name, fonts().tick);
                (name, width, middle)
            })
            .collect()
    };
    let group_angle = if data
        .groups
        .iter()
        .zip(&group_names)
        .all(|(g, (_, width, _))| width + 4.0 <= column * g.values.len() as f64)
    {
        0.0
    } else {
        GROUP_LABEL_ANGLE
    };
    let label_height = match options.labels {
        Labels::Samples => sample_labels
            .iter()
            .map(|l| text::width(l, fonts().tick))
            .fold(0.0, f64::max),
        Labels::Groups => group_names
            .iter()
            .map(|(name, _, _)| name_height(name, group_angle, fonts().tick))
            .fold(0.0, f64::max),
        Labels::None => 0.0,
    };
    let mut left =
        padding + axes::TICK_PAD + axis.label_width() + 4.0 + axes::line_height(fonts().axis_label);
    // A slanted first group name would reach past the left edge.
    if let (Labels::Groups, Some((_, width, middle))) = (options.labels, group_names.first()) {
        let reach = width * group_angle.to_radians().cos();
        if group_angle > 0.0 {
            left += (padding - (left + middle - reach)).max(0.0);
        }
    }
    // The p-value goes on a line of its own under the title: the plot is
    // often too narrow for both side by side.
    let p_value = match (options.show_p_value, &data.p_value) {
        (true, Some(p)) => Some(crate::multi_box::p_text(p, data.p_value_kind)),
        _ => None,
    };
    let p_line = if p_value.is_some() {
        1.2 * options.title_font_size
    } else {
        0.0
    };
    let frame = Frame {
        left,
        top: padding + options.title_font_size + p_line,
        right: left + column * num_samples,
        bottom: options.height * INCH - padding - label_height - axes::TICK_PAD,
    };
    if frame.height() < 0.5 * INCH {
        return Figure::message("The plot is too short for its labels; increase the figure height");
    }
    let mut figure = Figure::new(frame.right + padding, options.height * INCH);

    let y = frame.y_scale(axis.min, axis.max);
    let bar_width = column * (options.bar_width_percent / 100.0).clamp(0.05, 1.0);
    let outline = Stroke::solid(Color::BLACK, 1.0);
    let mut x_ticks = Vec::new();
    let mut column_index = 0usize;
    // The error bars are drawn over the bars, once those are down.
    let mut error_bars: Vec<(f64, f64, f64)> = Vec::new();
    for (group, error) in data.groups.iter().zip(&errors) {
        let group_left = frame.left + column * column_index as f64;
        if let Some((mean, half)) = error {
            let middle = group_left + column * group.values.len() as f64 / 2.0;
            // A bar cannot go below zero, nor below a logarithmic axis.
            let low = mean - half;
            let bottom = if low <= 0.0 || (axis.log && low < axis.min) {
                frame.bottom
            } else {
                y.map(axis.coord(low))
            };
            error_bars.push((middle, y.map(axis.coord(mean + half)), bottom));
        }
        if options.show_averages {
            let mean = group.values.iter().sum::<f64>() / group.values.len() as f64;
            let right = group_left + column * group.values.len() as f64;
            let at = y.map(axis.coord(mean));
            figure.line(
                &[(group_left, at), (right, at)],
                Stroke::solid(group.color, 1.0),
            );
        }
        for (sample, &value) in group.samples.iter().zip(&group.values) {
            let x = frame.left + column * column_index as f64 + (column - bar_width) / 2.0;
            // On a logarithmic axis a sample without the feature has no bar.
            if !(axis.log && value <= 0.0) {
                let top = y.map(axis.coord(value.max(0.0)));
                figure.rect(
                    x,
                    top,
                    bar_width,
                    frame.bottom - top,
                    Some(group.color),
                    Some(outline),
                );
            }
            if options.labels == Labels::Samples {
                let centre = x + bar_width / 2.0;
                x_ticks.push((centre, sample_labels[column_index].clone()));
            }
            figure.region(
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
            column_index += 1;
        }
    }
    let cap = (bar_width / 2.0).clamp(2.0, 5.0);
    for (x, top, bottom) in error_bars {
        let stroke = Stroke::solid(Color::BLACK, 1.0);
        figure.line(&[(x, top), (x, bottom)], stroke);
        figure.line(&[(x - cap, top), (x + cap, top)], stroke);
        if bottom < frame.bottom {
            figure.line(&[(x - cap, bottom), (x + cap, bottom)], stroke);
        }
    }

    x_axis(
        &mut figure,
        &frame,
        &x_ticks,
        None,
        LabelRotation::Vertical,
        AXES_COLOR,
    );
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
    if !data.feature.is_empty() {
        axes::title(
            &mut figure,
            &title_frame,
            &shorten(&data.feature, options.truncate_labels),
            options.title_font_size,
        );
    }
    if let Some(p) = &p_value {
        axes::title(&mut figure, &frame, p, options.title_font_size);
    }
    let entries: Vec<(String, Color)> = data
        .groups
        .iter()
        .map(|g| (g.name.clone(), g.color))
        .collect();
    legend(&mut figure, &frame, &entries, options.legend);
    figure
}

/// How a box plot of several features is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoxLayout {
    /// The features along the category axis, with a box per group side by
    /// side at each, coloured by group.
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
    pub show_p_value: bool,
    pub truncate_labels: Option<usize>,
    /// Size of the title (the feature's name) and the p-value, in points.
    pub title_font_size: f64,
    /// Logarithmic (base 10) value axis. The quartiles and whiskers are
    /// those of the values themselves; zeros are drawn on a line labelled 0
    /// below a break in the axis.
    pub log_scale: bool,
    /// Draw every sample as a small, semi-transparent point spread across
    /// its box (which replaces the crosses of samples beyond the whiskers).
    pub show_points: bool,
    /// Diameter of those points, in points.
    pub point_size: f64,
    /// Write the number of samples of each group after its name.
    pub show_counts: bool,
    /// Boxes lying along a horizontal value axis.
    pub horizontal: bool,
    /// Layout of several features.
    pub layout: BoxLayout,
    /// With one panel per feature, the same value axis in every panel.
    pub shared_axis: bool,
    pub group_order: GroupOrder,
    /// For two groups of paired samples ([`FeatureData::paired`]): join the
    /// two samples of each pair with a line between the boxes, coloured by
    /// the group in which the value is higher. Several features are then
    /// drawn one panel each.
    pub show_pairs: bool,
}

impl Default for BoxOptions {
    fn default() -> Self {
        BoxOptions {
            width: 7.0,
            height: 7.0,
            style: BoxStyle::Box,
            show_averages: true,
            show_p_value: true,
            truncate_labels: Some(50),
            title_font_size: TITLE_SIZE,
            log_scale: false,
            show_points: false,
            point_size: 2.5,
            show_counts: false,
            horizontal: false,
            layout: BoxLayout::Grouped,
            shared_axis: true,
            group_order: GroupOrder::AsGiven,
            show_pairs: false,
        }
    }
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
            value_label: None,
            paired: false,
        }
    }

    /// The error bar on a group's average, against R: for 1, 2, 4, 7, 11,
    /// `sd(x)` is 4.062019, `sd(x)/sqrt(5)` 1.816590 and
    /// `qt(0.975, 4) * sd(x)/sqrt(5)` 5.043663.
    #[test]
    fn average_error_bars_have_the_standard_lengths() {
        let values = [1.0, 2.0, 4.0, 7.0, 11.0];
        let close = |error: AverageError, want: f64| {
            let got = error.half_width(&values).unwrap();
            assert!((got - want).abs() < 1e-6, "{error:?}: {got} for {want}");
        };
        close(AverageError::StdDev, 4.062019);
        close(AverageError::StdError, 1.816590);
        close(AverageError::Ci95, 5.043663);
        assert_eq!(AverageError::None.half_width(&values), None);
        // One sample has no spread.
        assert_eq!(AverageError::StdDev.half_width(&[3.0]), None);
    }

    #[test]
    fn bar_plot_draws_an_error_bar_on_each_average() {
        let lines = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Line { stroke, .. } if stroke.color == Color::BLACK && stroke.width == 1.0))
                .count()
        };
        let plain = bar_plot(&data(), &BarOptions::default());
        let options = BarOptions {
            average_error: AverageError::Ci95,
            ..BarOptions::default()
        };
        let with_bars = bar_plot(&data(), &options);
        // A stem and two caps for each of the two groups.
        assert_eq!(lines(&with_bars), lines(&plain) + 6);
        // No average, no error bar.
        let hidden = BarOptions {
            show_averages: false,
            ..options.clone()
        };
        assert_eq!(lines(&bar_plot(&data(), &hidden)), lines(&plain));
        // The axis grows to hold the highest bar: the Obese samples are 30
        // and 34, and the 95% interval of their mean reaches 57.4.
        assert!(
            texts(&with_bars).iter().any(|t| t == "60"),
            "{:?}",
            texts(&with_bars)
        );
        assert!(!texts(&plain).iter().any(|t| t == "60"));
        // A logarithmic axis takes them too; a bar that would pass below
        // the axis stops there, without its lower cap.
        let plain_log = BarOptions {
            log_scale: true,
            ..BarOptions::default()
        };
        let log = BarOptions {
            log_scale: true,
            ..options
        };
        let added = lines(&bar_plot(&data(), &log)) - lines(&bar_plot(&data(), &plain_log));
        assert!((4..=6).contains(&added), "{added}");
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
    fn bar_plot_has_a_bar_per_sample() {
        let figure = bar_plot(&data(), &BarOptions::default());
        assert_eq!(rect_count(&figure, group_color(0)), 3);
        assert_eq!(rect_count(&figure, group_color(1)), 2);
        assert_eq!(figure.regions.len(), 5);
        assert!(figure.regions[3].tooltip.contains("Obese"));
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
        // Narrow columns slant the names.
        let narrow = bar_plot(
            &data(),
            &BarOptions {
                labels: Labels::Groups,
                column_width: 0.05,
                ..BarOptions::default()
            },
        );
        assert!(narrow.shapes.iter().any(|s| matches!(s,
            Shape::Text { text, style, .. } if text == "Lean" && style.rotation == GROUP_LABEL_ANGLE)));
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
        // No bar for the sample without the feature.
        assert_eq!(rect_count(&figure, group_color(0)), 2);
        assert_eq!(figure.regions.len(), 5);
        let texts = texts(&figure);
        for expected in ["0", "0.01", "1", "100"] {
            assert!(
                texts.iter().any(|t| t == expected),
                "missing {expected} in {texts:?}"
            );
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
        assert_eq!(size(&figure, "p = 0.012"), 13.0);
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
}
