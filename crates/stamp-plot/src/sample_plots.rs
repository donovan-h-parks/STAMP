//! Plots of two-sample results: the profile bar plot, the bar plot of a
//! chosen statistic, and the multiple-comparison plots.

use stamp_core::profile::percent;
use stamp_core::stats::results::{format_p_value, SampleResults, SampleRow};
use stamp_core::stats::wilson::wilson_interval;
use stamp_core::SampleProfile;

use crate::axes::{
    self, fonts, group_color, legend, scaled_ticks, tick_style, x_axis, y_axis, Frame,
    LabelRotation, LegendPosition, AXES_COLOR, INCH,
};
use crate::axis::Ticks;
use crate::figure::{Color, Figure, HAlign, Stroke, VAlign};
use crate::merge::Dot;
use crate::multi_box::ValueAxis;
use crate::p_values::{tooltip_lines, PValueKind};
use crate::text;

const NOTHING: &str = "Nothing to plot: no feature passes the filters, or the values do not vary.";

fn shorten(name: &str, limit: Option<usize>) -> String {
    match limit {
        Some(length) => text::truncate(name, length),
        None => name.to_string(),
    }
}

// ------------------------------------------------------------ profile bar

/// Appearance of the profile bar plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ProfileBarOptions {
    /// Width given to each feature.
    pub column_width: f64,
    pub height: f64,
    /// Plot sequence counts instead of proportions.
    pub sequence_counts: bool,
    /// Draw 95% Wilson confidence intervals.
    pub show_cis: bool,
    /// Size of the caps on the confidence intervals, in points.
    pub end_cap_size: f64,
    /// Number of features shown, most abundant first.
    pub features_to_show: usize,
    /// Width of each pair of bars as a percentage of the column.
    pub bar_width_percent: f64,
    /// Mark features whose corrected p-value is at or below the threshold.
    pub show_p_values: bool,
    pub p_value_threshold: f64,
    pub legend: LegendPosition,
    /// Shorten the features' names to this many characters.
    pub truncate_labels: Option<usize>,
    /// Shorten the samples' names (in the legend) to this many characters.
    pub truncate_names: Option<usize>,
    pub highlighted: Vec<String>,
    /// Logarithmic (base 10) value axis; a feature absent from a sample
    /// gets no bar there.
    pub log_scale: bool,
    /// Angle of the feature names, in degrees from level (0) to upright
    /// (90); `None` writes them upright.
    pub label_angle: Option<f64>,
    /// The order of the features, the first `features_to_show` of which
    /// are drawn.
    pub order: ProfileOrder,
}

/// The order of the features of the profile bar plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ProfileOrder {
    /// Most abundant in the first sample first.
    #[default]
    FirstSample,
    /// Most abundant in the second sample first.
    SecondSample,
    /// Largest difference between the proportions of the two samples
    /// first.
    Difference,
    /// Smallest corrected p-value first.
    PValue,
    /// By name.
    Name,
}

impl ProfileOrder {
    pub const ALL: [ProfileOrder; 5] = [
        ProfileOrder::FirstSample,
        ProfileOrder::SecondSample,
        ProfileOrder::Difference,
        ProfileOrder::PValue,
        ProfileOrder::Name,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ProfileOrder::FirstSample => "Abundance in the first sample",
            ProfileOrder::SecondSample => "Abundance in the second sample",
            ProfileOrder::Difference => "Difference between the samples",
            ProfileOrder::PValue => "p-values",
            ProfileOrder::Name => "Feature labels",
        }
    }
}

impl Default for ProfileBarOptions {
    fn default() -> Self {
        ProfileBarOptions {
            column_width: 0.25,
            height: 6.0,
            sequence_counts: false,
            show_cis: true,
            end_cap_size: 0.0,
            features_to_show: 50,
            bar_width_percent: 80.0,
            show_p_values: true,
            p_value_threshold: 0.05,
            legend: LegendPosition::UpperRight,
            truncate_labels: Some(50),
            truncate_names: Some(50),
            highlighted: Vec::new(),
            log_scale: false,
            label_angle: None,
            order: ProfileOrder::FirstSample,
        }
    }
}

/// A bar of the profile bar plot: the value shown and the limits of its
/// confidence interval, in the same units.
#[derive(Clone, Copy)]
struct Bar {
    shown: f64,
    low: f64,
    high: f64,
}

/// Profile bar plot: the abundance of the most abundant features in both
/// samples. `rows` selects the features considered, typically the filtered
/// results; `corrected_kind` names their corrected p-values.
pub fn profile_bar<'a>(
    profile: &SampleProfile,
    corrected_kind: PValueKind,
    rows: impl IntoIterator<Item = &'a SampleRow>,
    options: &ProfileBarOptions,
) -> Figure {
    let rows: Vec<&SampleRow> = rows.into_iter().collect();
    crate::axes::fitted(|| {
        profile_bar_unfitted(profile, corrected_kind, rows.iter().copied(), options)
    })
}

/// [`profile_bar`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn profile_bar_unfitted<'a>(
    profile: &SampleProfile,
    corrected_kind: PValueKind,
    rows: impl IntoIterator<Item = &'a SampleRow>,
    options: &ProfileBarOptions,
) -> Figure {
    let mut rows: Vec<&SampleRow> = rows.into_iter().collect();
    let proportion = |seq: f64, parent: f64| percent(seq, parent);
    let difference = |r: &SampleRow| {
        (proportion(r.seq1, r.parent_seq1) - proportion(r.seq2, r.parent_seq2)).abs()
    };
    rows.sort_by(|a, b| {
        match options.order {
            ProfileOrder::FirstSample => b.seq1.total_cmp(&a.seq1),
            ProfileOrder::SecondSample => b.seq2.total_cmp(&a.seq2),
            ProfileOrder::Difference => difference(b).total_cmp(&difference(a)),
            ProfileOrder::PValue => a.p_value_corrected.total_cmp(&b.p_value_corrected),
            ProfileOrder::Name => std::cmp::Ordering::Equal,
        }
        .then_with(|| a.feature.cmp(&b.feature))
    });
    rows.truncate(options.features_to_show);
    if rows.is_empty() {
        return Figure::message(NOTHING);
    }

    // Value and the limits of its confidence interval. The Wilson interval
    // is not symmetric about the value: it reaches above a value of zero
    // and stops at 100%. (STAMP v2 drew the lower half on both sides, so a
    // feature absent from a sample had no interval and one near 100% went
    // past it.)
    let value = |seq: f64, parent: f64| -> Bar {
        let (low, high, _) = wilson_interval(seq, parent, 1.96);
        let scale = if options.sequence_counts {
            parent
        } else {
            100.0
        };
        let shown = if options.sequence_counts {
            seq
        } else {
            percent(seq, parent)
        };
        Bar {
            shown,
            low: (low * scale).min(shown),
            high: (high * scale).max(shown),
        }
    };
    let bars: Vec<[Bar; 2]> = rows
        .iter()
        .map(|r| [value(r.seq1, r.parent_seq1), value(r.seq2, r.parent_seq2)])
        .collect();
    let bar_top = |bar: &Bar| {
        if options.show_cis {
            bar.high
        } else {
            bar.shown
        }
    };
    let top_value = bars.iter().flatten().map(bar_top).fold(0.0, f64::max);
    // A logarithmic axis covers the bars and the ends of their intervals.
    let log_axis = options
        .log_scale
        .then(|| {
            ValueAxis::new(
                bars.iter().flatten().flat_map(|bar| {
                    let ends = options.show_cis && bar.high > bar.low;
                    [
                        Some(bar.shown),
                        ends.then_some(bar.high),
                        ends.then_some(bar.low),
                    ]
                    .into_iter()
                    .flatten()
                }),
                true,
            )
        })
        .flatten();
    let axis = log_axis.unwrap_or_else(|| {
        ValueAxis::from_ticks(&Ticks::covering(0.0, top_value.max(f64::MIN_POSITIVE)))
    });

    let labels: Vec<String> = rows
        .iter()
        .map(|r| shorten(&r.feature, options.truncate_labels))
        .collect();
    // Names are upright unless an angle is chosen.
    let angle = options
        .label_angle
        .filter(|a| a.is_finite())
        .map(|a| a.clamp(0.0, 90.0))
        .filter(|&a| a < 90.0);
    let longest = labels
        .iter()
        .map(|l| match angle {
            Some(angle) => crate::composition::name_height(l, angle, fonts().tick),
            None => text::width(l, fonts().tick),
        })
        .fold(0.0, f64::max);
    let padding = 0.25 * INCH;
    let column = options.column_width * INCH;
    let mut left = padding + axis.room(true);
    // A name at an angle would reach past the left edge: the plot moves
    // over, keeping its columns.
    if let Some(angle) = angle {
        left += crate::axes::room_for_names(
            padding,
            labels.iter().enumerate().map(|(i, name)| {
                let width = text::width(name, fonts().tick);
                (
                    left + column * (i as f64 + 0.5),
                    crate::axes::name_reach(width, angle),
                    1.0,
                )
            }),
        );
    }
    let height = axes::set_height(options.height);
    let frame = Frame {
        left,
        top: padding,
        right: left + column * rows.len() as f64,
        bottom: height - padding - longest - axes::TICK_PAD,
    };
    if !crate::axes::room(f64::INFINITY, frame.height() - 0.5 * INCH) {
        return Figure::message("The plot is too short for its labels; increase the figure height");
    }
    let mut figure = Figure::new(frame.right + padding, height);
    let y = frame.y_scale(axis.min, axis.max);
    let outline = Stroke::solid(Color::BLACK, 1.0);
    let bar_width = column * (options.bar_width_percent / 100.0).clamp(0.05, 1.0) / 2.0;

    let mut x_ticks = Vec::new();
    for (i, (row, pair)) in rows.iter().zip(&bars).enumerate() {
        let start = frame.left + column * i as f64 + (column - 2.0 * bar_width) / 2.0;
        for (s, bar) in pair.iter().enumerate() {
            let shown = bar.shown;
            let x = start + bar_width * s as f64;
            // On a logarithmic axis a feature absent from a sample is a
            // stub up to the zero line, and other bars rise from the break.
            let (base, top) = axis.bar_ends(shown);
            let (base, top) = (y.map(base), y.map(top));
            figure.rect(
                x,
                top,
                bar_width,
                base - top,
                Some(group_color(s)),
                Some(outline),
            );
            if options.show_cis && bar.high > bar.low {
                let centre = x + bar_width / 2.0;
                let (low, high) = (
                    y.map(axis.clamped(bar.low.max(0.0))),
                    y.map(axis.coord(bar.high)),
                );
                figure.line(&[(centre, low), (centre, high)], outline);
                if options.end_cap_size > 0.0 {
                    for cap in [low, high] {
                        figure.line(
                            &[
                                (centre - options.end_cap_size, cap),
                                (centre + options.end_cap_size, cap),
                            ],
                            outline,
                        );
                    }
                }
            }
        }
        let centre = start + bar_width;
        let tallest = y.map(axis.clamped(pair.iter().map(bar_top).fold(0.0, f64::max)));
        // A highlighted feature has a red dot above its taller bar (and
        // above the star of a significant one), as the bar plots mark a
        // highlighted sample.
        let mut dot = tallest - crate::figure::HIGHLIGHT_DOT_GAP;
        if options.show_p_values && row.p_value_corrected <= options.p_value_threshold {
            figure.text(
                centre,
                tallest - 2.0,
                "*",
                tick_style().align(HAlign::Center, VAlign::Baseline),
            );
            dot -= 0.75 * fonts().tick;
        }
        if options.highlighted.contains(&row.feature) {
            figure.circle(
                centre,
                dot,
                crate::figure::HIGHLIGHT_DOT,
                Some(Color::RED),
                None,
            );
        }
        x_ticks.push((centre, labels[i].clone()));
        figure.region(
            frame.left + column * i as f64,
            frame.top,
            column,
            frame.height(),
            &row.feature,
            format!(
                "{}\n{}: {:.3}\n{}: {:.3}\n{}: {:.3e}",
                row.feature,
                profile.profile.sample_names[0],
                pair[0].shown,
                profile.profile.sample_names[1],
                pair[1].shown,
                corrected_kind.label(),
                row.p_value_corrected
            ),
        );
    }

    // Names at an angle are written here; the axis draws its line.
    let name_style = match angle {
        Some(angle) => crate::composition::slanted(angle),
        None => tick_style()
            .align(HAlign::Right, VAlign::Middle)
            .rotated(90.0),
    };
    x_axis(
        &mut figure,
        &frame,
        if angle.is_some() { &[] } else { &x_ticks },
        None,
        LabelRotation::Vertical,
        AXES_COLOR,
    );
    if angle.is_some() {
        for (tick, label) in x_ticks.iter().zip(&labels) {
            figure.text(
                tick.0,
                frame.bottom + axes::TICK_PAD,
                label.clone(),
                name_style,
            );
        }
    }
    let y_label = if options.sequence_counts {
        "Raw values"
    } else {
        "Proportions (%)"
    };
    y_axis(
        &mut figure,
        &frame,
        &axis.scaled(&y),
        Some(&axes::scale_label(y_label, axis.log)),
        AXES_COLOR,
    );
    axis.draw_break(&mut figure, &frame, &y, false);
    let names = &profile.profile.sample_names;
    let entries = vec![
        (shorten(&names[0], options.truncate_names), group_color(0)),
        (shorten(&names[1], options.truncate_names), group_color(1)),
    ];
    legend(&mut figure, &frame, &entries, options.legend);
    figure
}

// ---------------------------------------------------- bar plot of a field

/// The statistic shown by the two-sample bar plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BarField {
    Sequences,
    ParentSequences,
    Proportions,
    PValues,
    CorrectedPValues,
    EffectSize,
}

/// Appearance of the two-sample bar plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StatBarOptions {
    pub width: f64,
    pub row_height: f64,
    pub field: BarField,
    /// Order the features by the plotted value.
    pub sort: bool,
    /// Draw at most this many features: the first in the plot's order
    /// when sorted, and otherwise those with the smallest p-values (in
    /// the order given).
    pub max_features: Option<usize>,
    pub legend: LegendPosition,
    /// Shorten the features' names to this many characters.
    pub truncate_labels: Option<usize>,
    /// Shorten the samples' names (in the legend) to this many characters.
    pub truncate_names: Option<usize>,
    pub highlighted: Vec<String>,
}

impl Default for StatBarOptions {
    fn default() -> Self {
        StatBarOptions {
            width: 7.0,
            row_height: 0.2,
            field: BarField::Proportions,
            sort: true,
            max_features: None,
            legend: LegendPosition::LowerRight,
            truncate_labels: Some(50),
            truncate_names: Some(50),
            highlighted: Vec::new(),
        }
    }
}

/// The tooltip of one feature of [`stat_bar`]: both samples' values when
/// there are two bars, p-values in the usual form, and a ratio as well as
/// the logarithm drawn.
fn bar_tooltip(
    row: &SampleRow,
    x_label: &str,
    first: f64,
    second: Option<f64>,
    field: BarField,
    log: bool,
    profile: &SampleProfile,
) -> String {
    let names = &profile.profile.sample_names;
    let number = |v: f64| match field {
        BarField::Proportions => format!("{v:.4}"),
        _ => format!("{v}"),
    };
    let values = match (field, second) {
        (_, Some(second)) => format!(
            "{}: {}\n{}: {}",
            names[0],
            number(first),
            names[1],
            number(second)
        ),
        (BarField::PValues | BarField::CorrectedPValues, None) => format_p_value(first, -15),
        (BarField::EffectSize, None) if log => {
            format!("{:.4} (log10 {first:.4})", row.effect_size)
        }
        _ => format!("{first:.4}"),
    };
    match second {
        Some(_) => format!("{}\n{x_label}\n{values}", row.feature),
        None => format!("{}\n{x_label}: {values}", row.feature),
    }
}

/// Horizontal bars of one statistic for each feature: a pair of bars for
/// per-sample statistics, a single bar otherwise.
pub fn stat_bar<'a>(
    profile: &SampleProfile,
    results: &SampleResults,
    rows: impl IntoIterator<Item = &'a SampleRow>,
    options: &StatBarOptions,
) -> Figure {
    let rows: Vec<&SampleRow> = rows.into_iter().collect();
    crate::axes::fitted(|| stat_bar_unfitted(profile, results, rows.iter().copied(), options))
}

/// [`stat_bar`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn stat_bar_unfitted<'a>(
    profile: &SampleProfile,
    results: &SampleResults,
    rows: impl IntoIterator<Item = &'a SampleRow>,
    options: &StatBarOptions,
) -> Figure {
    let ci = results.analysis.ci_method;
    let log = options.field == BarField::EffectSize && ci.is_ratio();
    let values = |r: &SampleRow| -> (f64, Option<f64>) {
        match options.field {
            BarField::Sequences => (r.seq1, Some(r.seq2)),
            BarField::ParentSequences => (r.parent_seq1, Some(r.parent_seq2)),
            BarField::Proportions => (r.rel_freq1, Some(r.rel_freq2)),
            BarField::PValues => (r.p_value, None),
            BarField::CorrectedPValues => (r.p_value_corrected, None),
            BarField::EffectSize => (
                if log {
                    r.effect_size.log10()
                } else {
                    r.effect_size
                },
                None,
            ),
        }
    };
    let x_label = match options.field {
        BarField::Sequences => "Raw values".to_string(),
        BarField::ParentSequences => "Number of parent sequences".to_string(),
        BarField::Proportions => "Proportions (%)".to_string(),
        BarField::PValues => PValueKind::Uncorrected.plural().to_string(),
        BarField::CorrectedPValues => PValueKind::of(results.correction.method)
            .plural()
            .to_string(),
        BarField::EffectSize if log => format!("log10({})", ci.plot_label()),
        BarField::EffectSize => ci.plot_label().to_string(),
    };

    // Rows are listed top to bottom.
    let mut rows: Vec<&SampleRow> = rows.into_iter().collect();
    if options.sort {
        match options.field {
            BarField::PValues | BarField::CorrectedPValues => {
                rows.sort_by(|a, b| values(a).0.total_cmp(&values(b).0))
            }
            // Largest effects first, those that could not be measured
            // (NaN, or the logarithm of a zero ratio) last.
            BarField::EffectSize => {
                rows.sort_by(|a, b| crate::larger_magnitude_first(values(a).0, values(b).0))
            }
            _ => rows.sort_by(|a, b| values(b).0.total_cmp(&values(a).0)),
        }
    }
    if let Some(limit) = options.max_features.filter(|&n| n < rows.len()) {
        let limit = limit.max(1);
        if options.sort {
            rows.truncate(limit);
        } else {
            // Unsorted, the order says nothing about which features matter:
            // keep the most significant, in the order given.
            let mut kept = rows.clone();
            kept.sort_by(|a, b| a.p_value.total_cmp(&b.p_value));
            kept.truncate(limit);
            rows.retain(|r| kept.iter().any(|k| std::ptr::eq(*k, *r)));
        }
    }
    if rows.is_empty() {
        return Figure::message(NOTHING);
    }

    let all: Vec<f64> = rows
        .iter()
        .flat_map(|r| {
            let (a, b) = values(r);
            [Some(a), b]
        })
        .flatten()
        .filter(|v| v.is_finite())
        .collect();
    let (low, high) = all
        .iter()
        .fold((0.0f64, 0.0f64), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let ticks = Ticks::covering(low, if high > low { high } else { low + 1.0 });

    let labels: Vec<String> = rows
        .iter()
        .map(|r| shorten(&r.feature, options.truncate_labels))
        .collect();
    let label_width = labels
        .iter()
        .map(|l| text::width(l, fonts().tick))
        .fold(0.0, f64::max);
    let padding = 0.2 * INCH;
    let n = rows.len() as f64;
    let mut figure = Figure::new(
        crate::axes::set_width(options.width),
        n * options.row_height * INCH + padding + crate::axes::x_axis_room(),
    );
    let frame = Frame {
        left: label_width + 0.1 * INCH,
        top: padding,
        right: figure.width - padding,
        bottom: figure.height - crate::axes::x_axis_room(),
    };
    if !crate::axes::room(frame.width() - INCH, f64::INFINITY) {
        return Figure::message("The plot is too narrow for its labels; increase the figure width");
    }
    let x = frame.x_scale(ticks.min, ticks.max);
    let row_height = frame.height() / n;
    let outline = Stroke::solid(Color::BLACK, 1.0);
    let origin = x.map(0.0f64.clamp(ticks.min, ticks.max));

    for (i, row) in rows.iter().enumerate() {
        let centre = frame.top + row_height * (i as f64 + 0.5);
        let (first, second) = values(row);
        let bar = row_height * 0.35;
        let mut draw = |value: f64, top: f64, height: f64, color: Color| {
            if value.is_finite() {
                let end = x.map(value);
                figure.rect(
                    origin.min(end),
                    top,
                    (end - origin).abs(),
                    height,
                    Some(color),
                    Some(outline),
                );
            }
        };
        match second {
            Some(second) => {
                draw(first, centre - bar, bar, group_color(0));
                draw(second, centre, bar, group_color(1));
            }
            None => draw(first, centre - bar, 2.0 * bar, Color::grey(0.5)),
        }
        let color = if options.highlighted.contains(&row.feature) {
            Color::RED
        } else {
            Color::BLACK
        };
        figure.text(
            frame.left - axes::TICK_PAD,
            centre,
            labels[i].clone(),
            tick_style()
                .align(HAlign::Right, VAlign::Middle)
                .color(color),
        );
        figure.region(
            0.0,
            centre - row_height / 2.0,
            figure.width,
            row_height,
            &row.feature,
            bar_tooltip(row, &x_label, first, second, options.field, log, profile),
        );
    }
    x_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&ticks, &x),
        Some(&x_label),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    figure.line(
        &[(frame.left, frame.top), (frame.left, frame.bottom)],
        Stroke::solid(AXES_COLOR, 1.0),
    );
    if matches!(
        options.field,
        BarField::Sequences | BarField::ParentSequences | BarField::Proportions
    ) {
        let names = &profile.profile.sample_names;
        let entries = vec![
            (shorten(&names[0], options.truncate_names), group_color(0)),
            (shorten(&names[1], options.truncate_names), group_color(1)),
        ];
        legend(&mut figure, &frame, &entries, options.legend);
    }
    figure
}

// ------------------------------------------------- multiple comparisons

/// Appearance of the multiple-comparison plots. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct MultCompOptions {
    pub width: f64,
    pub height: f64,
    pub bin_width: f64,
    /// Count the features of the histogram on a logarithmic axis.
    pub log_scale: bool,
    /// Largest corrected p-value in the histogram.
    pub histogram_limit: f64,
    /// Largest corrected p-value in the corrected-against-uncorrected plot.
    pub correction_limit: f64,
    /// Largest corrected p-value in the plot of significant features.
    pub significant_limit: f64,
}

impl Default for MultCompOptions {
    fn default() -> Self {
        MultCompOptions {
            width: 7.0,
            height: 3.5,
            bin_width: 0.01,
            log_scale: false,
            histogram_limit: 0.1,
            correction_limit: 1.0,
            significant_limit: 0.1,
        }
    }
}

/// Smallest power of ten written as a number in the tooltips of the
/// multiple comparison plots; smaller p-values are written as below it.
const MIN_P_VALUE_EXPONENT: i32 = -15;

/// Three views of a multiple-test correction: a histogram of corrected
/// p-values, corrected against uncorrected p-values, and the number of
/// significant features at each significance level.
pub fn multiple_comparison(results: &SampleResults, options: &MultCompOptions) -> Figure {
    crate::axes::fitted(|| multiple_comparison_unfitted(results, options))
}

/// [`multiple_comparison`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn multiple_comparison_unfitted(results: &SampleResults, options: &MultCompOptions) -> Figure {
    let mut pairs: Vec<(f64, f64, &str)> = results
        .rows
        .iter()
        .map(|r| (r.p_value_corrected, r.p_value, r.feature.as_str()))
        .filter(|(c, p, _)| c.is_finite() && p.is_finite())
        .collect();
    if pairs.is_empty() || !(options.bin_width.is_finite() && options.bin_width > 0.0) {
        return Figure::message(NOTHING);
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let x_label = PValueKind::of(results.correction.method).label();

    let mut figure = Figure::with_size_inches(options.width, options.height);
    let (left_margin, gap) = (0.55 * INCH, 0.6 * INCH);
    let panel_width = (figure.width - left_margin - 0.2 * INCH - 2.0 * gap) / 3.0;
    if !crate::axes::room((panel_width - 0.7 * INCH) * 3.0, figure.height - 1.5 * INCH) {
        return Figure::message("The figure is too small for these plots");
    }
    let panel_bottom = figure.height - 0.45 * INCH;
    let panel = |index: usize| {
        let left = left_margin + (panel_width + gap) * index as f64;
        Frame {
            left,
            top: 0.2 * INCH,
            right: left + panel_width,
            bottom: panel_bottom,
        }
    };
    let grey = Color::grey(0.5);
    // Each panel's x axis runs from 0 to a p-value: no further than 1, and
    // far enough to be drawn (a limit that is not a number is 1).
    let x_limit = |limit: f64| {
        if limit.is_finite() {
            limit.clamp(1e-6, 1.0)
        } else {
            1.0
        }
    };

    // 1. Histogram of corrected values.
    let frame = panel(0);
    let limit = x_limit(options.histogram_limit);
    let bins = ((limit / options.bin_width).ceil() as usize).clamp(1, 10_000);
    let mut counts = vec![0usize; bins];
    for (corrected, _, _) in pairs.iter().filter(|(c, _, _)| *c <= limit) {
        counts[((corrected / options.bin_width) as usize).min(bins - 1)] += 1;
    }
    let most = counts.iter().copied().max().unwrap_or(0);
    let x = frame.x_scale(0.0, limit);
    let (y, y_tick_labels) = crate::histogram::count_axis(&frame, most, options.log_scale);
    for (i, &n) in counts.iter().enumerate() {
        if n > 0 {
            let (a, b) = (
                x.map(i as f64 * options.bin_width),
                x.map(((i + 1) as f64 * options.bin_width).min(limit)),
            );
            figure.rect(
                a,
                y(n as f64),
                b - a,
                frame.bottom - y(n as f64),
                Some(grey),
                Some(Stroke::solid(Color::BLACK, 0.5)),
            );
        }
    }
    let few_ticks = |limit: f64| {
        let t = Ticks::inside(0.0, limit);
        // Narrow panels: label every other tick.
        let labels = t.labels();
        t.positions
            .iter()
            .zip(labels)
            .enumerate()
            .map(|(i, (p, l))| (*p, if i % 2 == 0 { l } else { String::new() }))
            .collect::<Vec<_>>()
    };
    let x_ticks: Vec<(f64, String)> = few_ticks(limit)
        .into_iter()
        .map(|(p, l)| (x.map(p), l))
        .collect();
    x_axis(
        &mut figure,
        &frame,
        &x_ticks,
        Some(x_label),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &y_tick_labels,
        Some("Number of features"),
        AXES_COLOR,
    );

    // 2. Corrected against uncorrected values.
    let frame = panel(1);
    let limit = x_limit(options.correction_limit);
    let shown: Vec<&(f64, f64, &str)> = pairs.iter().filter(|(c, _, _)| *c <= limit).collect();
    let y_ticks = Ticks::covering(
        0.0,
        shown
            .iter()
            .map(|(_, p, _)| *p)
            .fold(f64::MIN_POSITIVE, f64::max),
    );
    let (x, y) = (
        frame.x_scale(0.0, limit),
        frame.y_scale(y_ticks.min, y_ticks.max),
    );
    let kind = PValueKind::of(results.correction.method);
    let markers: Vec<Dot> = shown
        .iter()
        .map(|&&(corrected, raw, feature)| Dot {
            x: x.map(corrected),
            y: y.map(raw),
            radius: 2.0,
            fill: Some(grey),
            edge: Some(Stroke::solid(Color::BLACK, 0.5)),
            item: feature.to_string(),
            tooltip: format!(
                "{feature}\n\n{}",
                tooltip_lines(
                    &format_p_value(raw, MIN_P_VALUE_EXPONENT),
                    &format_p_value(corrected, MIN_P_VALUE_EXPONENT),
                    kind,
                )
            ),
            mergeable: true,
            margin: 1.0,
        })
        .collect();
    // Markers on top of one another are drawn as one.
    crate::merge::draw(&mut figure, &markers, "features");
    let x_ticks: Vec<(f64, String)> = few_ticks(limit)
        .into_iter()
        .map(|(p, l)| (x.map(p), l))
        .collect();
    x_axis(
        &mut figure,
        &frame,
        &x_ticks,
        Some(x_label),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&y_ticks, &y),
        Some(PValueKind::Uncorrected.label()),
        AXES_COLOR,
    );

    // 3. Number of significant features at each level.
    let frame = panel(2);
    let limit = x_limit(options.significant_limit);
    let within = pairs.iter().filter(|(c, _, _)| *c <= limit).count();
    let y_ticks = Ticks::covering(0.0, (within.max(1)) as f64);
    let (x, y) = (
        frame.x_scale(0.0, limit),
        frame.y_scale(y_ticks.min, y_ticks.max),
    );
    let mut points: Vec<(f64, f64)> = vec![(x.map(0.0), y.map(0.0))];
    for (i, (corrected, _, _)) in pairs.iter().take(within).enumerate() {
        // A step up at each corrected value.
        points.push((x.map(*corrected), y.map(i as f64)));
        points.push((x.map(*corrected), y.map(i as f64 + 1.0)));
    }
    points.push((x.map(limit), y.map(within as f64)));
    figure.line(&points, Stroke::solid(Color::BLACK, 1.0));
    let x_ticks: Vec<(f64, String)> = few_ticks(limit)
        .into_iter()
        .map(|(p, l)| (x.map(p), l))
        .collect();
    x_axis(
        &mut figure,
        &frame,
        &x_ticks,
        Some(x_label),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&y_ticks, &y),
        Some("# significant features"),
        AXES_COLOR,
    );
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;
    use stamp_core::stats::ci::SampleCi;
    use stamp_core::stats::correction::Correction;
    use stamp_core::stats::results::{run_sample_analysis, SampleAnalysis};
    use stamp_core::stats::two_sample::SampleTest;
    use stamp_core::stats::{rng_from_seed, StatsSettings, TestType};
    use stamp_core::{ProfileTree, Unclassified};

    fn setup(ci_method: SampleCi) -> (SampleProfile, SampleResults) {
        let mut spf = String::from("F\tA\tB\n");
        for i in 1..=12 {
            spf.push_str(&format!("feature {i}\t{}\t{}\n", i * i * 10, (13 - i) * 40));
        }
        let tree = ProfileTree::read(&spf).unwrap();
        let profile = tree
            .sample_profile("A", "B", None, "F", Unclassified::Retain)
            .unwrap();
        let analysis = SampleAnalysis {
            test: SampleTest::Fisher,
            test_type: TestType::TwoSided,
            ci_method,
            coverage: 0.95,
            correction: Correction::BenjaminiHochberg,
        };
        let results = run_sample_analysis(
            &profile,
            analysis,
            &StatsSettings::default(),
            &mut rng_from_seed(1),
            &mut |_, _| true,
        )
        .unwrap();
        (profile, results)
    }

    fn rects(figure: &Figure, color: Color) -> usize {
        figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == color))
            .count()
    }

    fn has_text(figure: &Figure, needle: &str) -> bool {
        figure
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, .. } if text == needle))
    }

    #[test]
    fn profile_bar_shows_the_most_abundant_features() {
        let (profile, results) = setup(SampleCi::DiffBetweenPropAsymptotic);
        let figure = profile_bar(
            &profile,
            PValueKind::Corrected,
            &results.rows,
            &ProfileBarOptions {
                legend: LegendPosition::None,
                ..Default::default()
            },
        );
        assert_eq!(rects(&figure, group_color(0)), 12);
        assert_eq!(rects(&figure, group_color(1)), 12);
        // Most abundant in the first sample comes first.
        assert_eq!(figure.regions[0].item, "feature 12");
        assert!(has_text(&figure, "*") && has_text(&figure, "Proportions (%)"));
        // The corrected values are named as the caller says.
        assert!(figure.regions[0].tooltip.contains("\nCorrected p-value: "));

        let top3 = profile_bar(
            &profile,
            PValueKind::Corrected,
            &results.rows,
            &ProfileBarOptions {
                features_to_show: 3,
                legend: LegendPosition::None,
                ..Default::default()
            },
        );
        assert_eq!(rects(&top3, group_color(0)), 3);
        assert!(top3.width < figure.width);
        let counts = profile_bar(
            &profile,
            PValueKind::Corrected,
            &results.rows,
            &ProfileBarOptions {
                sequence_counts: true,
                show_cis: false,
                show_p_values: false,
                ..Default::default()
            },
        );
        assert!(has_text(&counts, "Raw values") && !has_text(&counts, "*"));
        assert_eq!(
            profile_bar(
                &profile,
                PValueKind::Corrected,
                [],
                &ProfileBarOptions::default()
            )
            .shapes
            .len(),
            1
        );
    }

    #[test]
    fn profile_bar_intervals_run_from_the_lower_to_the_upper_limit() {
        // Each feature is all of one sample and absent from the other. The
        // Wilson interval of 0 of 20 reaches up to 16%, that of 20 of 20
        // down to 84% and no further than 100%.
        let tree = ProfileTree::read("F\tA\tB\nf1\t20\t0\nf2\t0\t20\n").unwrap();
        let profile = tree
            .sample_profile("A", "B", None, "F", Unclassified::Retain)
            .unwrap();
        let analysis = SampleAnalysis {
            test: SampleTest::Fisher,
            test_type: TestType::TwoSided,
            ci_method: SampleCi::DiffBetweenPropAsymptotic,
            coverage: 0.95,
            correction: Correction::None,
        };
        let results = run_sample_analysis(
            &profile,
            analysis,
            &StatsSettings::default(),
            &mut rng_from_seed(1),
            &mut |_, _| true,
        )
        .unwrap();
        let plot = |show_cis: bool| {
            profile_bar(
                &profile,
                PValueKind::Corrected,
                &results.rows,
                &ProfileBarOptions {
                    show_cis,
                    show_p_values: false,
                    legend: LegendPosition::None,
                    ..Default::default()
                },
            )
        };
        let vertical = |figure: &Figure| -> Vec<(f64, f64)> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Line { points, .. } if points.len() == 2 => {
                        let [(x1, y1), (x2, y2)] = [points[0], points[1]];
                        (x1 == x2).then_some((y1.max(y2), y1.min(y2)))
                    }
                    _ => None,
                })
                .collect()
        };
        let (with, without) = (plot(true), plot(false));
        // Every bar has its interval, the empty ones included.
        assert_eq!(vertical(&with).len(), vertical(&without).len() + 4);
        // The axis stops at 100%, the top of the intervals of the full bars.
        assert!(has_text(&with, "100") && !has_text(&with, "120"));
        let bar_tops: Vec<f64> = with
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect {
                    y, fill: Some(_), ..
                } => Some(*y),
                _ => None,
            })
            .collect();
        let full_top = bar_tops.iter().copied().fold(f64::INFINITY, f64::min);
        let intervals = vertical(&with);
        let highest = intervals.iter().map(|l| l.1).fold(f64::INFINITY, f64::min);
        assert!((highest - full_top).abs() < 1e-9, "{highest} {full_top}");
    }

    #[test]
    fn profile_bar_draws_absent_features_up_to_the_zero_line_of_a_log_axis() {
        // f1 is absent from B: on a logarithmic axis its bar is a stub up
        // to the zero line, with its interval, and the other bars rise
        // from the break; none runs through it.
        let tree = ProfileTree::read("F\tA\tB\nf1\t20\t0\nf2\t5\t20\n").unwrap();
        let profile = tree
            .sample_profile("A", "B", None, "F", Unclassified::Retain)
            .unwrap();
        let analysis = SampleAnalysis {
            test: SampleTest::Fisher,
            test_type: TestType::TwoSided,
            ci_method: SampleCi::DiffBetweenPropAsymptotic,
            coverage: 0.95,
            correction: Correction::None,
        };
        let results = run_sample_analysis(
            &profile,
            analysis,
            &StatsSettings::default(),
            &mut rng_from_seed(1),
            &mut |_, _| true,
        )
        .unwrap();
        let figure = profile_bar(
            &profile,
            PValueKind::Corrected,
            &results.rows,
            &ProfileBarOptions {
                log_scale: true,
                show_p_values: false,
                legend: LegendPosition::None,
                ..Default::default()
            },
        );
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
        assert_eq!(bars.len(), 4);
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
        // The stub's interval runs from the zero line to above the break.
        assert!(figure.shapes.iter().any(|s| match s {
            Shape::Line { points, .. } if points.len() == 2 && points[0].0 == points[1].0 => {
                let (low, high) = (points[0].1.max(points[1].1), points[0].1.min(points[1].1));
                (low - zero).abs() < 1e-9 && high < broken
            }
            _ => false,
        }));
    }

    #[test]
    fn long_slanted_feature_names_stay_inside_the_figure() {
        let long = "Glacier-fed stream sediment of the far north";
        let padding = 0.25 * INCH;
        // The most abundant feature in A is drawn first: the long name
        // first, or second behind a short one.
        for place in [0, 1] {
            let mut spf = String::from("F\tA\tB\n");
            for i in 1..=12 {
                let name = if 12 - i == place {
                    long.to_string()
                } else {
                    format!("feature {i}")
                };
                spf.push_str(&format!("{name}\t{}\t{}\n", i * i * 10, (13 - i) * 40));
            }
            let tree = ProfileTree::read(&spf).unwrap();
            let profile = tree
                .sample_profile("A", "B", None, "F", Unclassified::Retain)
                .unwrap();
            let (_, results) = setup(SampleCi::DiffBetweenPropAsymptotic);
            let results = run_sample_analysis(
                &profile,
                results.analysis,
                &StatsSettings::default(),
                &mut rng_from_seed(1),
                &mut |_, _| true,
            )
            .unwrap();
            for angle in [30.0, 45.0, 60.0] {
                let options = ProfileBarOptions {
                    label_angle: Some(angle),
                    ..Default::default()
                };
                let figure = profile_bar(&profile, PValueKind::Corrected, &results.rows, &options);
                let left = crate::axes::left_of_text(&figure, long);
                assert!(left >= padding - 1e-6, "{place} {angle}: {left}");
            }
        }
    }

    #[test]
    fn profile_bar_order_log_axis_and_slanted_names() {
        let (profile, results) = setup(SampleCi::DiffBetweenPropAsymptotic);
        let plot = |options: ProfileBarOptions| {
            profile_bar(&profile, PValueKind::Corrected, &results.rows, &options)
        };
        let plain = ProfileBarOptions {
            legend: LegendPosition::None,
            ..Default::default()
        };
        // The second sample is richest in feature 1; names sort as text.
        let second = plot(ProfileBarOptions {
            order: ProfileOrder::SecondSample,
            ..plain.clone()
        });
        assert_eq!(second.regions[0].item, "feature 1");
        let named = plot(ProfileBarOptions {
            order: ProfileOrder::Name,
            ..plain.clone()
        });
        assert_eq!(named.regions[1].item, "feature 10");
        // The features that differ most are at the ends of the profile
        // (22.2 against 1.3%, 18.6 against 2.6% and 0.2 against 15.4%).
        let differing = plot(ProfileBarOptions {
            order: ProfileOrder::Difference,
            features_to_show: 3,
            ..plain.clone()
        });
        let items: Vec<&str> = differing.regions.iter().map(|r| r.item.as_str()).collect();
        assert_eq!(items[0], "feature 12");
        assert!(items.contains(&"feature 11") && items.contains(&"feature 1"));
        let by_p = plot(ProfileBarOptions {
            order: ProfileOrder::PValue,
            ..plain.clone()
        });
        let first = |name: &str| {
            results
                .rows
                .iter()
                .find(|r| r.feature == name)
                .unwrap()
                .p_value_corrected
        };
        assert!(results
            .rows
            .iter()
            .all(|r| first(&by_p.regions[0].item) <= r.p_value_corrected));

        // A logarithmic axis keeps every bar and says so on the axis.
        let log = plot(ProfileBarOptions {
            log_scale: true,
            ..plain.clone()
        });
        assert_eq!(rects(&log, group_color(0)), 12);
        assert!(log.shapes.iter().any(
            |s| matches!(s, Shape::Text { text, .. } if text.starts_with("Proportions (%)") && text != "Proportions (%)")
        ));
        assert!(log.shapes.iter().all(
            |s| !matches!(s, Shape::Rect { height, .. } if !height.is_finite() || *height < 0.0)
        ));

        // Names at 45 degrees take less room below than upright ones, which
        // leaves more of the figure's height to the bars.
        let slanted = plot(ProfileBarOptions {
            label_angle: Some(45.0),
            highlighted: vec!["feature 12".into()],
            ..plain.clone()
        });
        let upright = plot(plain);
        let tallest = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect { height, .. } => Some(*height),
                    _ => None,
                })
                .fold(0.0, f64::max)
        };
        assert_eq!(slanted.height, upright.height);
        assert!(tallest(&slanted) > tallest(&upright));
        let rotations: Vec<f64> = slanted
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, style, .. } if text.starts_with("feature ") => {
                    Some(style.rotation)
                }
                _ => None,
            })
            .collect();
        assert_eq!(rotations.len(), 12);
        assert!(rotations.iter().all(|r| (r - 45.0).abs() < 1e-9));
        // A highlighted feature has a red dot above its bars; its name
        // stays black.
        assert!(slanted.shapes.iter().all(|s| !matches!(
            s,
            Shape::Text { text, style, .. } if text == "feature 12" && style.color == Color::RED
        )));
        let dots = slanted
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, Shape::Circle { fill: Some(c), radius, .. }
                    if *c == Color::RED && *radius == crate::figure::HIGHLIGHT_DOT)
            })
            .count();
        assert_eq!(dots, 1);
    }

    #[test]
    fn stat_bar_fields() {
        let (profile, results) = setup(SampleCi::DiffBetweenPropAsymptotic);
        let paired = stat_bar(
            &profile,
            &results,
            &results.rows,
            &StatBarOptions {
                legend: LegendPosition::None,
                ..Default::default()
            },
        );
        assert_eq!(
            (
                rects(&paired, group_color(0)),
                rects(&paired, group_color(1))
            ),
            (12, 12)
        );
        assert!((paired.height - (12.0 * 0.2 + 0.6) * 72.0).abs() < 1e-9);
        // The tooltip names both samples' values.
        let tooltip = &paired.regions[0].tooltip;
        let names = &profile.profile.sample_names;
        assert!(
            tooltip.contains(&format!("\n{}: ", names[0]))
                && tooltip.contains(&format!("\n{}: ", names[1])),
            "{tooltip}"
        );

        let p = stat_bar(
            &profile,
            &results,
            &results.rows,
            &StatBarOptions {
                field: BarField::CorrectedPValues,
                ..Default::default()
            },
        );
        assert_eq!(rects(&p, Color::grey(0.5)), 12);
        // Benjamini-Hochberg q-values.
        assert!(has_text(&p, "q-values"));
        // Smallest p-value at the top, written as p-values are elsewhere
        // (not "0.0000" when it is small).
        assert_eq!(p.regions[0].item, results.rows[0].feature);
        assert!(p.regions[0]
            .tooltip
            .ends_with(&format_p_value(results.rows[0].p_value_corrected, -15)));

        let effect = stat_bar(
            &profile,
            &results,
            &results.rows,
            &StatBarOptions {
                field: BarField::EffectSize,
                ..Default::default()
            },
        );
        assert!(has_text(&effect, "Difference in proportions (%)"));
        let (profile, ratio) = setup(SampleCi::RatioProportions);
        let effect = stat_bar(
            &profile,
            &ratio,
            &ratio.rows,
            &StatBarOptions {
                field: BarField::EffectSize,
                ..Default::default()
            },
        );
        assert!(has_text(&effect, "log10(Ratio of proportions)"));
    }

    #[test]
    fn stat_bar_puts_effects_that_could_not_be_measured_last() {
        // A ratio of zero (log10 = -inf) and NaN sorted before every
        // finite effect.
        let (profile, results) = setup(SampleCi::RatioProportions);
        let mut rows = results.rows.clone();
        rows[0].effect_size = 0.0;
        rows[1].effect_size = f64::NAN;
        let odd = [rows[0].feature.clone(), rows[1].feature.clone()];
        let drawn = |max_features| -> Vec<String> {
            stat_bar(
                &profile,
                &results,
                &rows,
                &StatBarOptions {
                    field: BarField::EffectSize,
                    max_features,
                    ..Default::default()
                },
            )
            .regions
            .iter()
            .map(|r| r.item.clone())
            .collect()
        };
        let all = drawn(None);
        assert_eq!(all.len(), rows.len());
        assert_eq!(all[all.len() - 2..], odd);
        let size = |name: &str| {
            let row = rows.iter().find(|r| r.feature == name).unwrap();
            row.effect_size.log10().abs()
        };
        assert!(all[..all.len() - 2]
            .windows(2)
            .all(|w| size(&w[0]) >= size(&w[1])));
        let five = drawn(Some(5));
        assert_eq!(five, all[..5]);
        assert!(five.iter().all(|f| !odd.contains(f)));
    }

    #[test]
    fn stat_bar_draws_at_most_the_features_asked_for() {
        let (profile, results) = setup(SampleCi::DiffBetweenPropAsymptotic);
        let drawn = |options: &StatBarOptions| -> Vec<String> {
            stat_bar(&profile, &results, &results.rows, options)
                .regions
                .iter()
                .map(|r| r.item.clone())
                .collect()
        };
        assert_eq!(drawn(&StatBarOptions::default()).len(), 12);
        // Sorted: the first five in the plot's order.
        let sorted = drawn(&StatBarOptions {
            field: BarField::PValues,
            ..Default::default()
        });
        let five = drawn(&StatBarOptions {
            field: BarField::PValues,
            max_features: Some(5),
            ..Default::default()
        });
        assert_eq!(five, sorted[..5]);
        // Unsorted: the five smallest p-values, in the order given.
        let unsorted = drawn(&StatBarOptions {
            sort: false,
            max_features: Some(5),
            ..Default::default()
        });
        let mut smallest: Vec<&SampleRow> = results.rows.iter().collect();
        smallest.sort_by(|a, b| a.p_value.total_cmp(&b.p_value));
        let expected: Vec<String> = results
            .rows
            .iter()
            .filter(|r| smallest[..5].iter().any(|s| std::ptr::eq(*s, *r)))
            .map(|r| r.feature.clone())
            .collect();
        assert_eq!(unsorted, expected);
        // More than there are: all of them.
        let all = drawn(&StatBarOptions {
            max_features: Some(100),
            ..Default::default()
        });
        assert_eq!(all.len(), 12);
    }

    #[test]
    fn multiple_comparison_panels() {
        let (_, results) = setup(SampleCi::DiffBetweenPropAsymptotic);
        let figure = multiple_comparison(&results, &MultCompOptions::default());
        for label in [
            "Number of features",
            "Uncorrected p-value",
            "# significant features",
            // Benjamini-Hochberg q-values.
            "q-value",
        ] {
            assert!(has_text(&figure, label), "missing {label}");
        }
        let circles = figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Circle { .. }))
            .count();
        // Features with the same p-values are drawn as one point, whose
        // tooltip says how many it stands for: all 12 are accounted for.
        assert!(circles < 12, "{circles}");
        assert_eq!(figure.regions.len(), circles);
        let stood_for: usize = figure
            .regions
            .iter()
            .map(|r| {
                r.tooltip
                    .split_once(" features at this point")
                    .map_or(1, |(n, _)| n.parse().unwrap())
            })
            .sum();
        assert_eq!(stood_for, 12);
        assert!(figure
            .regions
            .iter()
            .all(|r| r.tooltip.contains("Uncorrected p-value: ")));
        assert_eq!(
            multiple_comparison(
                &results,
                &MultCompOptions {
                    width: 2.0,
                    ..Default::default()
                }
            )
            .shapes
            .len(),
            1
        );
        // Limits of the x axes beyond 0 to 1, or not numbers, are brought
        // within it.
        let odd = multiple_comparison(
            &results,
            &MultCompOptions {
                histogram_limit: f64::NAN,
                correction_limit: 5.0,
                significant_limit: 0.0,
                ..Default::default()
            },
        );
        let svg = crate::svg::to_svg(&odd);
        assert!(!svg.contains("NaN"));
        // A bin width that is not a number gives a message, not NaN bars.
        for bin_width in [f64::NAN, f64::INFINITY, -1.0] {
            let figure = multiple_comparison(
                &results,
                &MultCompOptions {
                    bin_width,
                    ..Default::default()
                },
            );
            assert!(!crate::svg::to_svg(&figure).contains("NaN"));
            assert!(has_text(&figure, NOTHING), "{bin_width}");
        }
        // Every feature is still drawn, as with the usual limit.
        assert_eq!(
            odd.shapes
                .iter()
                .filter(|s| matches!(s, Shape::Circle { .. }))
                .count(),
            circles
        );
    }
}
