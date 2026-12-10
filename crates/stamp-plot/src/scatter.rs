//! Scatter plot of every feature's abundance in one sample or group against
//! the other, with optional spread bars and marginal histograms.

use stamp_core::stats::wilson::wilson_interval;
use stamp_core::{GroupProfile, SampleProfile};

use crate::axes::{
    clip_segment, group_color, point_labels_avoiding, tick_style, x_axis, y_axis, Frame,
    LabelRotation, PointLabel, AXES_COLOR, HIGHLIGHT_LABEL_COLOR, INCH, NOTE_SIZE,
    POINT_LABEL_COLOR, TICK_PAD,
};
use crate::axis::{LinearScale, Ticks};
use crate::figure::TextStyle;
use crate::figure::{Color, Figure, HAlign, Stroke, VAlign};
use crate::merge::Dot;
use crate::multi_box::ValueAxis;
use crate::p_values::{tooltip_lines, PValueKind};

/// One feature.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub feature: String,
    pub x: f64,
    pub y: f64,
    /// Range drawn around the point in each direction, if any.
    pub x_spread: Option<(f64, f64)>,
    pub y_spread: Option<(f64, f64)>,
    /// What is shown when the point is pointed at; a short summary is used
    /// if this is empty.
    pub tooltip: String,
}

/// The last lines of a tooltip: the difference and ratio of two values.
fn comparison(x: f64, y: f64, what: &str) -> String {
    let ratio = if y != 0.0 {
        format!("{:.3}", x / y)
    } else {
        "undefined".to_string()
    };
    format!(
        "Difference in {what} (%): {:.3}\nRatio of {what}: {ratio}",
        x - y
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub points: Vec<Point>,
    pub x_label: String,
    pub y_label: String,
    /// The two labels with the number of samples of each group after its
    /// name, "Greenland (7) (%)"; `None` for two samples.
    pub sized_labels: Option<(String, String)>,
    /// Colors of the x and y sample or group.
    pub x_color: Color,
    pub y_color: Color,
}

/// How the spread of a feature within a group is summarised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Spread {
    None,
    StandardDeviation,
    TwoStandardDeviations,
    /// The 25th and 75th percentiles.
    Quartiles,
    /// The 9th and 91st percentiles.
    Percentiles9And91,
    /// The 2nd and 98th percentiles.
    Percentiles2And98,
    MinimumAndMaximum,
}

/// Quantile as computed by SciPy's `mquantiles` with its default parameters.
fn mquantile(sorted: &[f64], probability: f64) -> f64 {
    let n = sorted.len() as f64;
    let position = n * probability + 0.4 + 0.2 * probability;
    let k = position.floor().clamp(1.0, (n - 1.0).max(1.0));
    let gamma = (position - k).clamp(0.0, 1.0);
    let low = sorted[(k as usize - 1).min(sorted.len() - 1)];
    let high = sorted[(k as usize).min(sorted.len() - 1)];
    (1.0 - gamma) * low + gamma * high
}

fn spread_of(values: &[f64], method: Spread) -> Option<(f64, f64)> {
    if values.is_empty() {
        return None;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let sd =
        (values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / values.len() as f64).sqrt();
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let percentiles = |low: f64, high: f64| (mquantile(&sorted, low), mquantile(&sorted, high));
    let (low, high) = match method {
        Spread::None => return None,
        Spread::StandardDeviation => (mean - sd, mean + sd),
        Spread::TwoStandardDeviations => (mean - 2.0 * sd, mean + 2.0 * sd),
        Spread::Quartiles => percentiles(0.25, 0.75),
        Spread::Percentiles9And91 => percentiles(0.09, 0.91),
        Spread::Percentiles2And98 => percentiles(0.02, 0.98),
        Spread::MinimumAndMaximum => (sorted[0], sorted[sorted.len() - 1]),
    };
    Some((low.max(0.0), high.min(100.0)))
}

impl Data {
    /// Proportions (%) of every feature in two samples, with 95% Wilson
    /// confidence intervals.
    pub fn from_sample_profile(profile: &SampleProfile) -> Data {
        let interval = |seq: f64, parent: f64| {
            let (low, high, _) = wilson_interval(seq, parent, 1.96);
            Some(((low * 100.0).max(0.0), (high * 100.0).min(100.0)))
        };
        let points = profile
            .profile
            .features()
            .iter()
            .map(|feature| {
                let c = profile.counts(feature);
                let (x, y) = c.percentages();
                let [s1, s2] = [
                    &profile.profile.sample_names[0],
                    &profile.profile.sample_names[1],
                ];
                // As in STAMP v2: counts, percentages, then how they compare.
                let tooltip = format!(
                    "{}\n\nSequences in {s1}: {}\nSequences in {s2}: {}\n\n\
                     {s1} percentage: {x:.3}\n{s2} percentage: {y:.3}\n\n{}",
                    feature.name,
                    c.seq1,
                    c.seq2,
                    comparison(x, y, "proportions")
                );
                Point {
                    feature: feature.name.clone(),
                    x,
                    y,
                    x_spread: interval(c.seq1, c.parent_seq1),
                    y_spread: interval(c.seq2, c.parent_seq2),
                    tooltip,
                }
            })
            .collect();
        Data {
            points,
            x_label: format!("{} (%)", profile.profile.sample_names[0]),
            y_label: format!("{} (%)", profile.profile.sample_names[1]),
            sized_labels: None,
            x_color: group_color(0),
            y_color: group_color(1),
        }
    }

    /// Mean proportions (%) of every feature in two groups, with the spread
    /// of each group's samples.
    pub fn from_group_profile(profile: &GroupProfile, spread: Spread) -> Data {
        let mean = |v: &[f64]| {
            if v.is_empty() {
                0.0
            } else {
                v.iter().sum::<f64>() / v.len() as f64
            }
        };
        let points = profile
            .profile
            .features()
            .iter()
            .map(|feature| {
                let (g1, g2) = profile.percentages(feature);
                let (x, y) = (mean(&g1), mean(&g2));
                let tooltip = format!(
                    "{}\n\n{} mean proportion: {x:.3}\n{} mean proportion: {y:.3}\n\n{}",
                    feature.name,
                    profile.group_name1,
                    profile.group_name2,
                    comparison(x, y, "mean proportions")
                );
                Point {
                    feature: feature.name.clone(),
                    x,
                    y,
                    x_spread: spread_of(&g1, spread),
                    y_spread: spread_of(&g2, spread),
                    tooltip,
                }
            })
            .collect();
        Data {
            points,
            x_label: format!("{} (%)", profile.group_name1),
            y_label: format!("{} (%)", profile.group_name2),
            sized_labels: Some((
                format!("{} ({}) (%)", profile.group_name1, profile.size1()),
                format!(
                    "{} ({}) (%)",
                    profile.group_name2,
                    profile.profile.sample_names.len() - profile.size1()
                ),
            )),
            x_color: group_color(0),
            y_color: group_color(1),
        }
    }
}

impl Data {
    /// Add each feature's p-value, and its corrected p-value if a
    /// correction was applied, to its tooltip. `p_values` gives the two,
    /// already formatted, for a feature that was tested; `corrected_kind`
    /// names the corrected values.
    pub fn add_p_values(
        &mut self,
        corrected_kind: PValueKind,
        p_values: impl Fn(&str) -> Option<(String, String)>,
    ) {
        for point in &mut self.points {
            if let Some((p, corrected)) = p_values(&point.feature) {
                point.tooltip.push_str("\n\n");
                point
                    .tooltip
                    .push_str(&tooltip_lines(&p, &corrected, corrected_kind));
            }
        }
    }
}

/// Appearance of the scatter plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    /// Draw the spread (confidence interval) of each point.
    pub show_spread: bool,
    /// Draw histograms of the two axes along the top and right.
    pub show_histograms: bool,
    pub bins: usize,
    /// Size of the histograms.
    pub histogram_size: f64,
    /// Area of the markers, in square points.
    pub marker_size: f64,
    /// Show the squared correlation coefficient.
    pub show_r2: bool,
    /// Size of the R-squared note, in points.
    pub note_font_size: f64,
    /// Features outlined in red.
    pub highlighted: Vec<String>,
    /// Opacity of the markers, from 0 to 1.
    pub opacity: f64,
    /// Write the number of samples of each group after its name in the
    /// titles of the axes, as in "Greenland (7) (%)".
    pub show_group_sizes: bool,
    /// Both axes on a logarithmic scale.
    pub log_scale: bool,
    /// Limits of both axes; `None` fits them to the features. Features
    /// outside the limits are not drawn.
    pub limits: Option<(f64, f64)>,
    /// Dashed lines where one side is this many times the other.
    pub fold_lines: Option<f64>,
    /// Name highlighted features beside their points.
    pub label_highlighted: bool,
    /// Name this many of the features that differ most between the sides.
    pub label_top: usize,
    /// Size of the names, in points, and the length they are shortened to.
    pub label_font_size: f64,
    pub truncate_labels: Option<usize>,
    /// Write names beside the points at all: cleared, neither the
    /// highlighted features nor the top ones are named.
    pub show_labels: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 7.0,
            show_spread: true,
            show_histograms: true,
            bins: 30,
            histogram_size: 0.5,
            marker_size: 20.0,
            show_r2: true,
            note_font_size: NOTE_SIZE,
            highlighted: Vec::new(),
            opacity: 1.0,
            show_group_sizes: false,
            log_scale: false,
            limits: None,
            fold_lines: None,
            label_highlighted: true,
            label_top: 0,
            label_font_size: NOTE_SIZE,
            show_labels: true,
            truncate_labels: Some(40),
        }
    }
}

/// Squared Pearson correlation of the points; `None` if undefined.
pub fn r_squared(points: &[Point]) -> Option<f64> {
    let n = points.len() as f64;
    if points.len() < 2 {
        return None;
    }
    let (mx, my) = (
        points.iter().map(|p| p.x).sum::<f64>() / n,
        points.iter().map(|p| p.y).sum::<f64>() / n,
    );
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for p in points {
        sxy += (p.x - mx) * (p.y - my);
        sxx += (p.x - mx) * (p.x - mx);
        syy += (p.y - my) * (p.y - my);
    }
    (sxx > 0.0 && syy > 0.0).then(|| sxy * sxy / (sxx * syy))
}

/// Counts of values in `bins` equal bins spanning `min` to `max`; values
/// outside are not counted.
fn bin_counts(values: impl Iterator<Item = f64>, min: f64, max: f64, bins: usize) -> Vec<usize> {
    let mut counts = vec![0usize; bins];
    for value in values {
        if value.is_finite() && value >= min && value <= max && max > min {
            let index = (((value - min) / (max - min) * bins as f64) as usize).min(bins - 1);
            counts[index] += 1;
        }
    }
    counts
}

pub fn plot(data: &Data, options: &Options) -> Figure {
    crate::axes::fitted(|| plot_unfitted(data, options))
}

/// [`plot`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn plot_unfitted(data: &Data, options: &Options) -> Figure {
    let largest = data
        .points
        .iter()
        .flat_map(|p| [p.x, p.y])
        .filter(|v| v.is_finite())
        .fold(0.0, f64::max);
    if data.points.is_empty() || largest <= 0.0 {
        return Figure::message(
            "Nothing to plot: no feature passes the filters, or the values do not vary.",
        );
    }
    // Both axes are the same: linear from zero to just beyond the largest
    // value, unless limits or a logarithmic scale are chosen.
    let values = || data.points.iter().flat_map(|p| [p.x, p.y]);
    let axis = if options.log_scale {
        ValueAxis::with_limits(values(), true, options.limits)
    } else {
        match crate::axis::usable_limits(options.limits) {
            Some(limits) => ValueAxis::with_limits(values(), false, Some(limits)),
            None => Some(ValueAxis::from_ticks(&Ticks::inside(0.0, largest * 1.05))),
        }
    };
    let Some(axis) = axis else {
        return Figure::message(
            "Nothing to plot: no feature passes the filters, or the values do not vary.",
        );
    };

    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.25 * INCH;
    let histogram = if options.show_histograms {
        options.histogram_size * INCH
    } else {
        0.0
    };
    let label_room = TICK_PAD
        + axis.label_width()
        + 4.0
        + crate::axes::line_height(crate::axes::fonts().axis_label);
    let frame = Frame {
        left: padding + label_room,
        top: padding + histogram,
        right: figure.width - padding - histogram,
        // Room for the x axis, more for large fonts.
        bottom: figure.height - padding - (crate::axes::x_axis_height(true) + 2.0).max(0.35 * INCH),
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for a scatter plot");
    }
    let axis = axis.fitted(frame.width());
    let (x, y) = (
        frame.x_scale(axis.min, axis.max),
        frame.y_scale(axis.min, axis.max),
    );
    let grey = Stroke::solid(AXES_COLOR, 1.0);

    // Line of equal abundance.
    figure.line(
        &[
            (x.map(axis.min), y.map(axis.min)),
            (x.map(axis.max), y.map(axis.max)),
        ],
        Stroke::dashed(AXES_COLOR, 1.0, 5.0, 4.0),
    );
    // Lines where one side is `fold` times the other: through the origin
    // on linear axes, parallel to the line of equal abundance on
    // logarithmic ones.
    if let Some(fold) = options.fold_lines.filter(|f| f.is_finite() && *f > 1.0) {
        let faint = Stroke::dashed(AXES_COLOR, 0.75, 2.0, 3.0);
        // Where the line starts and ends, in axis units, leaving out the
        // zeros of a logarithmic axis.
        let (from, to) = (if axis.log { axis.ticks_min() } else { axis.min }, axis.max);
        // Nor do they cross the break into the zeros.
        let beyond_break = match axis.break_at {
            Some(at) => Frame {
                left: x.map(at),
                bottom: y.map(at),
                ..frame
            },
            None => frame,
        };
        for factor in [fold, 1.0 / fold] {
            let along = |u: f64| {
                if axis.log {
                    u + factor.log10()
                } else {
                    u * factor
                }
            };
            let ends = clip_segment(
                (x.map(from), y.map(along(from))),
                (x.map(to), y.map(along(to))),
                &beyond_break,
            );
            if let Some(ends) = ends {
                figure.line(&ends, faint);
            }
        }
    }

    let drawn = |p: &Point| axis.contains(p.x) && axis.contains(p.y);
    if options.show_spread {
        let mut segments = Vec::new();
        for p in data.points.iter().filter(|p| drawn(p)) {
            if let Some((low, high)) = p.x_spread {
                segments.push((
                    (x.map(axis.clamped(low)), y.map(axis.coord(p.y))),
                    (x.map(axis.clamped(high)), y.map(axis.coord(p.y))),
                ));
            }
            if let Some((low, high)) = p.y_spread {
                segments.push((
                    (x.map(axis.coord(p.x)), y.map(axis.clamped(low))),
                    (x.map(axis.coord(p.x)), y.map(axis.clamped(high))),
                ));
            }
        }
        // Spreads drawn on top of one another are drawn once.
        for index in crate::merge::distinct_segments(&segments) {
            let (start, end) = segments[index];
            figure.line(&[start, end], grey);
        }
    }

    // The features that differ most, which are named.
    let mut top: Vec<&Point> = data.points.iter().filter(|p| drawn(p)).collect();
    top.sort_by(|a, b| (b.x - b.y).abs().total_cmp(&(a.x - a.y).abs()));
    top.truncate(if options.show_labels {
        options.label_top
    } else {
        0
    });
    let mut labels: Vec<PointLabel> = Vec::new();
    let mut markers: Vec<Dot> = Vec::new();
    let radius = options.marker_size.max(0.0).sqrt() / 2.0;
    for p in &data.points {
        if !drawn(p) {
            continue;
        }
        let color = if p.y > p.x {
            data.y_color
        } else {
            data.x_color
        };
        let (cx, cy) = (x.map(axis.coord(p.x)), y.map(axis.coord(p.y)));
        let highlighted = options.highlighted.contains(&p.feature);
        let (fill, edge) = if highlighted {
            (color, Stroke::solid(Color::RED, 2.0))
        } else {
            (
                color.with_opacity(options.opacity),
                Stroke::solid(Color::BLACK.with_opacity(options.opacity), 0.75),
            )
        };
        let named_as_highlighted = highlighted && options.label_highlighted && options.show_labels;
        if named_as_highlighted || top.iter().any(|t| std::ptr::eq(*t, p)) {
            labels.push(PointLabel {
                x: cx,
                y: cy,
                radius,
                text: crate::feature_plots::shorten(&p.feature, options.truncate_labels),
                color: if named_as_highlighted {
                    HIGHLIGHT_LABEL_COLOR
                } else {
                    POINT_LABEL_COLOR
                },
                // The features that differ most first.
                priority: -(p.x - p.y).abs(),
            });
        }
        markers.push(Dot {
            x: cx,
            y: cy,
            radius,
            fill: Some(fill),
            edge: Some(edge),
            item: p.feature.clone(),
            tooltip: if p.tooltip.is_empty() {
                format!(
                    "{}\n{}: {:.3}\n{}: {:.3}\nDifference: {:.3}",
                    p.feature,
                    data.x_label,
                    p.x,
                    data.y_label,
                    p.y,
                    p.x - p.y
                )
            } else {
                p.tooltip.clone()
            },
            mergeable: !highlighted,
            margin: 1.0,
        });
    }
    // Markers on top of one another are drawn as one.
    let marks = crate::merge::draw(&mut figure, &markers, "features");
    point_labels_avoiding(
        &mut figure,
        &frame,
        &labels,
        &marks,
        options.label_font_size,
    );

    // The titles of the axes, with the sizes of the groups where asked.
    let (x_title, y_title) = match &data.sized_labels {
        Some((x, y)) if options.show_group_sizes => (x.as_str(), y.as_str()),
        _ => (data.x_label.as_str(), data.y_label.as_str()),
    };
    x_axis(
        &mut figure,
        &frame,
        &axis.scaled(&x),
        Some(&crate::axes::scale_label(x_title, axis.log)),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &axis.scaled(&y),
        Some(&crate::axes::scale_label(y_title, axis.log)),
        AXES_COLOR,
    );
    axis.draw_break(&mut figure, &frame, &x, true);
    axis.draw_break(&mut figure, &frame, &y, false);

    if options.show_r2 {
        if let Some(r2) = r_squared(&data.points) {
            figure.text(
                frame.left + 8.0,
                frame.top + 8.0,
                format!("R\u{00b2} = {r2:.3}"),
                TextStyle::new(options.note_font_size).align(HAlign::Left, VAlign::Top),
            );
        }
    }

    if options.show_histograms && options.bins > 0 {
        let outline = Stroke::solid(Color::BLACK, 0.5);
        // The histograms' counts are labelled like ticks.
        let style = tick_style();
        // Top: distribution of the x values.
        let counts = bin_counts(
            data.points
                .iter()
                .filter(|p| drawn(p))
                .map(|p| axis.coord(p.x)),
            axis.min,
            axis.max,
            options.bins,
        );
        let most = counts.iter().copied().max().unwrap_or(0).max(1) as f64;
        let top = Frame {
            left: frame.left,
            top: padding,
            right: frame.right,
            bottom: frame.top - 6.0,
        };
        let height = LinearScale::new(0.0, most * 1.05, top.bottom, top.top);
        let bin_width = top.width() / options.bins as f64;
        for (i, &count) in counts.iter().enumerate() {
            if count > 0 {
                let bar_top = height.map(count as f64);
                figure.rect(
                    top.left + bin_width * i as f64,
                    bar_top,
                    bin_width,
                    top.bottom - bar_top,
                    Some(data.x_color),
                    Some(outline),
                );
            }
        }
        figure.line(&[(top.left, top.bottom), (top.right, top.bottom)], grey);
        figure.text(
            top.left - 4.0,
            top.bottom,
            "0",
            style.align(HAlign::Right, VAlign::Baseline),
        );
        figure.text(
            top.left - 4.0,
            height.map(most),
            format!("{most}"),
            style.align(HAlign::Right, VAlign::Middle),
        );

        // Right: distribution of the y values.
        let counts = bin_counts(
            data.points
                .iter()
                .filter(|p| drawn(p))
                .map(|p| axis.coord(p.y)),
            axis.min,
            axis.max,
            options.bins,
        );
        let most = counts.iter().copied().max().unwrap_or(0).max(1) as f64;
        let right = Frame {
            left: frame.right + 6.0,
            top: frame.top,
            right: figure.width - padding,
            bottom: frame.bottom,
        };
        let length = LinearScale::new(0.0, most * 1.05, right.left, right.right);
        let bin_height = right.height() / options.bins as f64;
        for (i, &count) in counts.iter().enumerate() {
            if count > 0 {
                let bar_bottom = right.bottom - bin_height * i as f64;
                figure.rect(
                    right.left,
                    bar_bottom - bin_height,
                    length.map(count as f64) - right.left,
                    bin_height,
                    Some(data.y_color),
                    Some(outline),
                );
            }
        }
        figure.line(&[(right.left, right.top), (right.left, right.bottom)], grey);
        figure.text(
            right.left,
            right.bottom + 4.0,
            "0",
            style.align(HAlign::Center, VAlign::Top),
        );
        figure.text(
            length.map(most),
            right.bottom + 4.0,
            format!("{most}"),
            style.align(HAlign::Center, VAlign::Top),
        );
    }
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;

    fn point(name: &str, x: f64, y: f64) -> Point {
        Point {
            feature: name.to_string(),
            x,
            y,
            x_spread: Some((x * 0.9, x * 1.1)),
            y_spread: Some((y * 0.9, y * 1.1)),
            tooltip: String::new(),
        }
    }

    fn data() -> Data {
        Data {
            points: vec![
                point("a", 1.0, 2.0),
                point("b", 3.0, 2.5),
                point("c", 0.5, 0.4),
                point("d", 4.0, 4.4),
            ],
            x_label: "Australia (%)".to_string(),
            y_label: "USA (%)".to_string(),
            sized_labels: Some(("Australia (4) (%)".to_string(), "USA (6) (%)".to_string())),
            x_color: group_color(0),
            y_color: group_color(1),
        }
    }

    fn circles(figure: &Figure) -> Vec<Color> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { fill, .. } => *fill,
                _ => None,
            })
            .collect()
    }

    #[test]
    fn points_take_the_color_of_the_more_abundant_side() {
        let figure = plot(&data(), &Options::default());
        assert_eq!(
            circles(&figure),
            [
                group_color(1),
                group_color(0),
                group_color(0),
                group_color(1)
            ]
        );
        assert_eq!(figure.regions.len(), 4);
        assert!(figure
            .region_at(figure.regions[1].x + 2.0, figure.regions[1].y + 2.0)
            .unwrap()
            .tooltip
            .starts_with("b\n"));
        let has_text = |needle: &str| {
            figure
                .shapes
                .iter()
                .any(|s| matches!(s, Shape::Text { text, .. } if text.contains(needle)))
        };
        assert!(has_text("R\u{00b2} = ") && has_text("Australia (%)") && has_text("USA (%)"));
    }

    #[test]
    fn optional_parts_change_what_is_drawn() {
        let full = plot(&data(), &Options::default()).shapes.len();
        let bare = Options {
            show_spread: false,
            show_histograms: false,
            show_r2: false,
            ..Options::default()
        };
        let bare_count = plot(&data(), &bare).shapes.len();
        assert!(bare_count < full);
        assert_eq!(
            plot(
                &data(),
                &Options {
                    show_spread: true,
                    ..bare.clone()
                }
            )
            .shapes
            .len(),
            bare_count + 8
        );
        let highlighted = plot(
            &data(),
            &Options {
                highlighted: vec!["a".to_string()],
                ..bare
            },
        );
        assert!(highlighted.shapes.iter().any(
            |s| matches!(s, Shape::Circle { stroke: Some(st), .. } if st.color == Color::RED)
        ));
    }

    #[test]
    fn correlation_and_spread() {
        let line: Vec<Point> = (1..=5)
            .map(|i| point("p", i as f64, 2.0 * i as f64 + 1.0))
            .collect();
        assert!((r_squared(&line).unwrap() - 1.0).abs() < 1e-12);
        assert!(r_squared(&line[..1]).is_none());
        assert!(r_squared(&[point("a", 1.0, 1.0), point("b", 1.0, 2.0)]).is_none());

        let values = [10.0, 20.0, 30.0, 40.0, 50.0];
        assert_eq!(
            spread_of(&values, Spread::MinimumAndMaximum),
            Some((10.0, 50.0))
        );
        assert_eq!(spread_of(&values, Spread::None), None);
        let (low, high) = spread_of(&values, Spread::StandardDeviation).unwrap();
        assert!(
            (low - (30.0 - 200f64.sqrt())).abs() < 1e-12
                && (high - (30.0 + 200f64.sqrt())).abs() < 1e-12
        );
        // Reference values from scipy.stats.mstats.mquantiles.
        let close = |actual: Option<(f64, f64)>, expected: (f64, f64)| {
            let (low, high) = actual.unwrap();
            assert!(
                (low - expected.0).abs() < 1e-9 && (high - expected.1).abs() < 1e-9,
                "{low} {high}"
            );
        };
        close(spread_of(&values, Spread::Quartiles), (17.0, 43.0));
        close(spread_of(&values, Spread::Percentiles2And98), (10.0, 50.0));
        close(
            spread_of(&[3.0, 1.0], Spread::Percentiles9And91),
            (1.0, 3.0),
        );
        assert_eq!(
            spread_of(&[150.0, 160.0], Spread::MinimumAndMaximum),
            Some((150.0, 100.0))
        );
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

    fn bare() -> Options {
        Options {
            show_spread: false,
            show_histograms: false,
            show_r2: false,
            ..Options::default()
        }
    }

    #[test]
    fn logarithmic_axes_and_limits() {
        let mut with_zero = data();
        with_zero.points.push(point("zero", 0.0, 0.05));
        let log = Options {
            log_scale: true,
            ..bare()
        };
        let figure = plot(&with_zero, &log);
        let all = texts(&figure);
        // Powers of ten, a zero line, and axes named as logarithmic.
        for expected in ["0", "0.01", "0.1", "1", "10", "Australia (%) (log scale)"] {
            assert!(all.iter().any(|t| t == expected), "missing {expected}");
        }
        // Every feature is drawn, the one at zero included; equal ratios
        // are equal distances apart.
        assert_eq!(figure.regions.len(), 5);
        let centre = |name: &str| {
            let r = figure.regions.iter().find(|r| r.item == name).unwrap();
            (r.x + r.width / 2.0, r.y + r.height / 2.0)
        };
        // "a" is at x = 1 and "d" at x = 4; "c" at 0.5: 1 to 4 is twice
        // as far as 0.5 to 1.
        let (a, c, d) = (centre("a").0, centre("c").0, centre("d").0);
        assert!(((d - a) - 2.0 * (a - c)).abs() < 1e-6);

        // Limits leave out what is beyond them.
        let limited = Options {
            limits: Some((0.0, 3.5)),
            ..bare()
        };
        let figure = plot(&data(), &limited);
        let drawn: Vec<&str> = figure.regions.iter().map(|r| r.item.as_str()).collect();
        assert_eq!(drawn, ["a", "b", "c"]);
        assert!(texts(&figure).iter().any(|t| t == "3.5"));
        // On a logarithmic scale they are widened to powers of ten.
        let limited_log = Options {
            limits: Some((0.3, 3.5)),
            log_scale: true,
            ..bare()
        };
        let all = texts(&plot(&data(), &limited_log));
        assert!(all.iter().any(|t| t == "0.1") && all.iter().any(|t| t == "10"));
    }

    #[test]
    fn fold_lines_names_and_opacity() {
        let dashed = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Line { stroke, .. } if stroke.dash.is_some()))
                .count()
        };
        assert_eq!(dashed(&plot(&data(), &bare())), 1);
        let fold = Options {
            fold_lines: Some(2.0),
            ..bare()
        };
        let figure = plot(&data(), &fold);
        assert_eq!(dashed(&figure), 3);
        // On linear axes the lines leave the origin and end on the frame:
        // y = 2x reaches the top half-way along.
        let lines: Vec<&Vec<(f64, f64)>> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { points, stroke } if stroke.dash == Some((2.0, 3.0)) => Some(points),
                _ => None,
            })
            .collect();
        let diagonal = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line { points, stroke } if stroke.dash == Some((5.0, 4.0)) => Some(points),
                _ => None,
            })
            .unwrap();
        let (left, right) = (diagonal[0].0, diagonal[1].0);
        assert!((lines[0][0].0 - left).abs() < 1e-6);
        assert!((lines[0][1].0 - (left + right) / 2.0).abs() < 1e-6);
        assert!((lines[1][1].0 - right).abs() < 1e-6);
        // They are parallel to the diagonal on logarithmic axes.
        let figure = plot(
            &data(),
            &Options {
                log_scale: true,
                ..fold.clone()
            },
        );
        assert_eq!(dashed(&figure), 3);
        // A factor of one or less draws nothing.
        let none = Options {
            fold_lines: Some(1.0),
            ..bare()
        };
        assert_eq!(dashed(&plot(&data(), &none)), 1);

        // The features that differ most are named: "a" (1.0) then "b" (0.5).
        let named = |options: &Options| -> Vec<String> {
            let all = texts(&plot(&data(), options));
            ["a", "b", "c", "d"]
                .into_iter()
                .filter(|name| all.iter().any(|t| t == name))
                .map(str::to_string)
                .collect()
        };
        assert!(named(&bare()).is_empty());
        let top = Options {
            label_top: 2,
            ..bare()
        };
        assert_eq!(named(&top), ["a", "b"]);
        let highlighted = Options {
            highlighted: vec!["c".to_string()],
            ..bare()
        };
        assert_eq!(named(&highlighted), ["c"]);
        let unnamed = Options {
            label_highlighted: false,
            ..highlighted.clone()
        };
        assert!(named(&unnamed).is_empty());

        // See-through markers; a highlighted one stays solid.
        let faint = Options {
            opacity: 0.25,
            ..highlighted
        };
        let alphas: Vec<u8> = circles(&plot(&data(), &faint))
            .iter()
            .map(|c| c.a)
            .collect();
        assert_eq!(alphas, [64, 64, 255, 64]);
    }

    #[test]
    fn fold_lines_stop_at_the_break_before_the_zeros() {
        let mut with_zero = data();
        with_zero.points.push(point("zero", 0.0, 0.05));
        let figure = plot(
            &with_zero,
            &Options {
                log_scale: true,
                fold_lines: Some(10.0),
                ..bare()
            },
        );
        let lines = |dash: (f64, f64)| -> Vec<Vec<(f64, f64)>> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Line { points, stroke } if stroke.dash == Some(dash) => {
                        Some(points.clone())
                    }
                    _ => None,
                })
                .collect()
        };
        // The breaks: a vertical line across the frame for the x axis, a
        // horizontal one for the y axis.
        let breaks = lines((2.0, 2.0));
        let break_x = breaks.iter().find(|l| l[0].0 == l[1].0).unwrap()[0].0;
        let break_y = breaks.iter().find(|l| l[0].1 == l[1].1).unwrap()[0].1;
        let folds = lines((2.0, 3.0));
        assert_eq!(folds.len(), 2);
        for point in folds.iter().flatten() {
            assert!(
                point.0 >= break_x - 1e-9 && point.1 <= break_y + 1e-9,
                "{point:?}"
            );
        }
    }

    #[test]
    fn the_x_axis_has_room_for_large_fonts() {
        let large = crate::axes::Fonts {
            tick: 16.0,
            axis_label: 20.0,
            ..crate::axes::Fonts::default()
        };
        let figure = crate::axes::with_fonts(large, || plot(&data(), &bare()));
        let bottom = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { y, text, .. } if text == "Australia (%)" => Some(*y),
                _ => None,
            })
            .unwrap()
            + crate::axes::line_height(20.0);
        assert!(bottom <= figure.height, "{bottom} {}", figure.height);
        // At the usual sizes the margin is as before.
        let usual = plot(&data(), &bare());
        let axis_line = usual
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { points, .. } if points.len() == 2 && points[0].1 == points[1].1 => {
                    Some(points[0].1)
                }
                _ => None,
            })
            .fold(0.0, f64::max);
        assert!(
            (usual.height - 0.6 * INCH - axis_line).abs() < 1e-9,
            "{axis_line}"
        );
    }

    #[test]
    fn degenerate_data() {
        let mut empty = data();
        empty.points.clear();
        assert_eq!(plot(&empty, &Options::default()).shapes.len(), 1);
        let zeros = Data {
            points: vec![point("a", 0.0, 0.0)],
            ..data()
        };
        assert_eq!(plot(&zeros, &Options::default()).shapes.len(), 1);
        assert_eq!(
            plot(
                &data(),
                &Options {
                    width: 1.0,
                    ..Options::default()
                }
            )
            .shapes
            .len(),
            1
        );
    }

    #[test]
    fn the_axes_can_give_the_sizes_of_the_groups() {
        let written = |show_group_sizes, data: &Data| {
            texts(&plot(
                data,
                &Options {
                    show_group_sizes,
                    ..bare()
                },
            ))
        };
        let plain = written(false, &data());
        assert!(plain.contains(&"Australia (%)".to_string()), "{plain:?}");
        let sized = written(true, &data());
        assert!(
            sized.contains(&"Australia (4) (%)".to_string()),
            "{sized:?}"
        );
        assert!(sized.contains(&"USA (6) (%)".to_string()), "{sized:?}");
        // Two samples have no sizes to give.
        let samples = Data {
            sized_labels: None,
            ..data()
        };
        assert_eq!(written(true, &samples), plain);
    }
}

/// The percentiles and standard deviation of the spread drawn around each
/// point, against SciPy and NumPy. The reference values are in
/// `tests/reference/values/python_plot.json` (written by
/// `tests/reference/cases_python.py`, which names the versions); the test
/// is here because `mquantile` and `spread_of` are not public.
#[cfg(test)]
mod reference_tests {
    use super::{mquantile, spread_of, Spread};
    use crate::multi_box::reference_support::{Suite, Tol};

    const EXACT: Tol = Tol::new(1e-12, 1e-12);

    #[test]
    fn percentiles_are_scipys_mquantiles() {
        let mut suite = Suite::load("python_plot.json");
        suite.each("mquantile", |suite, case| {
            let values = case.input_vec("values");
            if values.is_empty() {
                // (SciPy's mquantiles gives 0.2 * prob for no values.)
                suite.holds(
                    case,
                    "no values: no spread",
                    spread_of(&values, Spread::Quartiles).is_none(),
                );
                return;
            }
            let mut sorted = values.clone();
            sorted.sort_by(f64::total_cmp);
            let expected = case.expected_vec("quantiles");
            for (i, probability) in case.input_vec("probabilities").into_iter().enumerate() {
                suite.close(
                    case,
                    &format!("quantile at {probability}"),
                    mquantile(&sorted, probability),
                    expected[i],
                    EXACT,
                );
            }
            // The spreads drawn: the percentiles above and the standard
            // deviation of the values as a whole population (numpy.std),
            // kept within 0 to 100%.
            let within = |(low, high): (f64, f64)| (low.max(0.0), high.min(100.0));
            let mut spread = |method: Spread, name: &str, wanted: (f64, f64)| {
                let (low, high) = spread_of(&values, method).expect("values");
                let wanted = within(wanted);
                suite.close(case, &format!("{name}: lower"), low, wanted.0, EXACT);
                suite.close(case, &format!("{name}: upper"), high, wanted.1, EXACT);
            };
            let (mean, sd) = (case.expected("mean"), case.expected("sd_population"));
            spread(
                Spread::StandardDeviation,
                "one standard deviation",
                (mean - sd, mean + sd),
            );
            spread(
                Spread::TwoStandardDeviations,
                "two standard deviations",
                (mean - 2.0 * sd, mean + 2.0 * sd),
            );
            spread(Spread::Quartiles, "quartiles", (expected[2], expected[4]));
            spread(
                Spread::Percentiles9And91,
                "9th and 91st percentiles",
                (expected[1], expected[5]),
            );
            spread(
                Spread::Percentiles2And98,
                "2nd and 98th percentiles",
                (expected[0], expected[6]),
            );
        });
        suite.finish();
    }
}
