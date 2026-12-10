//! Volcano plot: for every feature, how large the difference is against how
//! significant it is.

use stamp_core::stats::results::{
    format_p_value, CorrelationResults, GroupResults, MultiGroupResults, SampleResults,
};
use stamp_core::{GroupProfile, SampleProfile};

use crate::axes::{
    group_color, legend, point_labels_avoiding, scaled_ticks, x_axis, y_axis, y_axis_width, Frame,
    LabelRotation, LegendPosition, PointLabel, AXES_COLOR, HIGHLIGHT_LABEL_COLOR, INCH, NOTE_SIZE,
    POINT_LABEL_COLOR,
};
use crate::axis::Ticks;
use crate::extended_error_bar::{SAMPLE1_COLOR, SAMPLE2_COLOR};
use crate::figure::{Color, Figure, Stroke};
use crate::merge::{draw as draw_markers, Dot};
use crate::p_values::{tooltip_lines, PValueKind};

/// One feature.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub feature: String,
    pub effect_size: f64,
    pub p_value: f64,
    pub p_value_corrected: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub points: Vec<Point>,
    /// Label of the effect-size axis.
    pub effect_label: String,
    /// The effect size that means "no difference": zero for a difference
    /// and for the logarithm of a ratio.
    pub no_effect: f64,
    /// The two samples or groups compared, with their colors. A feature
    /// that is more abundant in the first lies to the right. `None` when
    /// the effect size has no direction, as for several groups.
    pub sides: Option<[(String, Color); 2]>,
    /// The number of samples in each of two groups; `None` for two
    /// samples.
    pub side_sizes: Option<[usize; 2]>,
    /// What the corrected p-values are, which names them.
    pub corrected_kind: PValueKind,
    /// For a ratio, plotted as its base-2 logarithm, the name of the ratio,
    /// which tooltips give alongside.
    pub log2_of: Option<String>,
}

/// Name of the effect size of two-group logistic regression.
pub const ODDS_RATIO: &str = "Odds ratio";

/// Name of the effect size of an adjusted multiple-group test.
pub const PARTIAL_ETA_SQUARED: &str = "Partial eta-squared";

impl Data {
    pub fn from_sample_results(profile: &SampleProfile, results: &SampleResults) -> Data {
        let ci = results.analysis.ci_method;
        let names = &profile.profile.sample_names;
        // A ratio is plotted as its logarithm, so that twice and half as
        // abundant lie equally far from no effect, on either side.
        let ratio = ci.is_ratio();
        Data {
            points: results
                .rows
                .iter()
                .map(|r| Point {
                    feature: r.feature.clone(),
                    effect_size: if ratio {
                        r.effect_size.log2()
                    } else {
                        r.effect_size
                    },
                    p_value: r.p_value,
                    p_value_corrected: r.p_value_corrected,
                })
                .collect(),
            effect_label: if ratio {
                format!("log2({})", ci.plot_label())
            } else {
                ci.plot_label().to_string()
            },
            no_effect: 0.0,
            log2_of: ratio.then(|| ci.plot_label().to_string()),
            sides: Some([
                (names[0].clone(), SAMPLE1_COLOR),
                (names[1].clone(), SAMPLE2_COLOR),
            ]),
            side_sizes: None,
            corrected_kind: PValueKind::of(results.correction.method),
        }
    }

    pub fn from_group_results(profile: &GroupProfile, results: &GroupResults) -> Data {
        // The odds ratios of logistic regression are plotted as their
        // logarithms, as the ratios of two-sample analyses are.
        let ratio = results.effect_is_odds_ratio();
        Data {
            points: results
                .rows
                .iter()
                .map(|r| Point {
                    feature: r.feature.clone(),
                    effect_size: if ratio {
                        r.effect_size.log2()
                    } else {
                        r.effect_size
                    },
                    p_value: r.p_value,
                    p_value_corrected: r.p_value_corrected,
                })
                .collect(),
            effect_label: if ratio {
                format!("log2({ODDS_RATIO})")
            } else {
                "Difference in mean proportions (%)".to_string()
            },
            no_effect: 0.0,
            sides: Some([
                (profile.group_name1.clone(), group_color(0)),
                (profile.group_name2.clone(), group_color(1)),
            ]),
            side_sizes: Some([
                profile.size1(),
                profile.profile.sample_names.len() - profile.size1(),
            ]),
            corrected_kind: PValueKind::of(results.correction.method),
            log2_of: ratio.then(|| ODDS_RATIO.to_string()),
        }
    }

    /// Correlation coefficients against their p-values. `field` is the
    /// metadata field the features were correlated with.
    pub fn from_correlation_results(results: &CorrelationResults, field: &str) -> Data {
        Data {
            points: results
                .rows
                .iter()
                .map(|r| Point {
                    feature: r.feature.clone(),
                    effect_size: r.coefficient,
                    p_value: r.p_value,
                    p_value_corrected: r.p_value_corrected,
                })
                .collect(),
            effect_label: if results.adjustment.is_some() {
                format!(
                    "Partial correlation ({})",
                    results.analysis.method.coefficient_name()
                )
            } else {
                format!(
                    "{} ({})",
                    results.analysis.method.name(),
                    results.analysis.method.coefficient_name()
                )
            },
            no_effect: 0.0,
            sides: Some([
                (
                    format!("samples with a high {}", crate::axes::field_label(field)),
                    POSITIVE,
                ),
                (
                    format!("samples with a low {}", crate::axes::field_label(field)),
                    NEGATIVE,
                ),
            ]),
            side_sizes: None,
            corrected_kind: PValueKind::of(results.correction.method),
            log2_of: None,
        }
    }

    pub fn from_multi_group_results(results: &MultiGroupResults) -> Data {
        Data {
            points: results
                .rows
                .iter()
                .map(|r| Point {
                    feature: r.feature.clone(),
                    effect_size: r.effect_size,
                    p_value: r.p_value,
                    p_value_corrected: r.p_value_corrected,
                })
                .collect(),
            effect_label: if results.adjustment.is_some() {
                PARTIAL_ETA_SQUARED.to_string()
            } else {
                results.analysis.effect_size.name().to_string()
            },
            no_effect: 0.0,
            sides: None,
            side_sizes: None,
            corrected_kind: PValueKind::of(results.correction.method),
            log2_of: None,
        }
    }
}

/// Appearance of the plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    /// Plot corrected rather than uncorrected p-values.
    pub corrected: bool,
    /// Features at or below this p-value count as significant; a dashed
    /// line marks it. `None` treats every feature as significant.
    pub significance: Option<f64>,
    /// Features must also differ by at least this much from no effect to
    /// count; dashed lines mark it.
    pub min_effect: Option<f64>,
    /// Area of the markers, in square points.
    pub marker_size: f64,
    pub legend: LegendPosition,
    /// Features outlined in red.
    pub highlighted: Vec<String>,
    /// p-values below ten to this power are drawn at it, and shown as a
    /// bound.
    pub min_p_value_exponent: i32,
    /// How the p-values are drawn up the y axis.
    pub y_scale: YScale,
    /// Opacity of the markers, from 0 to 1.
    pub opacity: f64,
    /// Limits of the effect-size axis and of the y axis (in what it shows:
    /// -log10 of the p-value, or the p-value); `None` fits them to the
    /// features. Features outside the limits are not drawn.
    pub x_limits: Option<(f64, f64)>,
    pub y_limits: Option<(f64, f64)>,
    /// Name highlighted features beside their points.
    pub label_highlighted: bool,
    /// Name this many of the most significant features beside their points.
    pub label_top: usize,
    /// Size of the names, in points, and the length they are shortened to.
    /// Write names beside the points at all: cleared, neither the
    /// highlighted features nor the top ones are named.
    pub show_labels: bool,
    pub label_font_size: f64,
    pub truncate_labels: Option<usize>,
    /// Shorten the sample or group names (in the legend) to this many
    /// characters.
    pub truncate_names: Option<usize>,
    /// Write the number of samples of each group after its name, as in
    /// "Greenland (7)".
    pub show_group_sizes: bool,
}

/// The scale of the y axis of the volcano plot. Either way the most
/// significant features are at the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum YScale {
    /// -log10 of the p-value, from zero (p = 1) upwards: the usual volcano
    /// plot, which spreads out the smallest p-values.
    #[default]
    NegLog10,
    /// The p-value itself, from the largest at the bottom to zero at the
    /// top.
    Linear,
}

impl YScale {
    pub const ALL: [YScale; 2] = [YScale::NegLog10, YScale::Linear];

    pub fn name(self) -> &'static str {
        match self {
            YScale::NegLog10 => "\u{2212}log10",
            YScale::Linear => "Linear",
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 6.0,
            corrected: true,
            significance: Some(0.05),
            min_effect: None,
            marker_size: 20.0,
            legend: LegendPosition::Best,
            highlighted: Vec::new(),
            min_p_value_exponent: -15,
            y_scale: YScale::NegLog10,
            opacity: 1.0,
            x_limits: None,
            y_limits: None,
            label_highlighted: true,
            label_top: 0,
            label_font_size: NOTE_SIZE,
            show_labels: true,
            truncate_labels: Some(40),
            truncate_names: Some(40),
            show_group_sizes: false,
        }
    }
}

/// Colors of features that rise and that fall with a metadata field.
const POSITIVE: Color = Color::rgb(215, 95, 75);
const NEGATIVE: Color = Color::rgb(90, 140, 200);
/// Color of the features that are not significant.
const MUTED: Color = Color::rgb(200, 200, 200);
/// Color of significant features when the effect size has no direction.
const UNDIRECTED: Color = Color::rgb(128, 177, 211);

pub fn plot(data: &Data, options: &Options) -> Figure {
    crate::axes::fitted(|| plot_unfitted(data, options))
}

/// [`plot`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn plot_unfitted(data: &Data, options: &Options) -> Figure {
    let floor = 10f64.powi(options.min_p_value_exponent);
    let p_of = |point: &Point| {
        if options.corrected {
            point.p_value_corrected
        } else {
            point.p_value
        }
    };
    // Height of a feature: -log10 of its p-value, which cannot be zero, or
    // the p-value itself on a linear scale (whose axis runs downwards).
    let linear = options.y_scale == YScale::Linear;
    let height_of = |p: f64| {
        if linear {
            p.clamp(0.0, 1.0)
        } else {
            -p.max(floor).log10()
        }
    };
    let points: Vec<&Point> = data
        .points
        .iter()
        .filter(|p| p.effect_size.is_finite() && p_of(p).is_finite())
        .collect();
    if points.is_empty() {
        return Figure::message(
            "Nothing to plot: no feature passes the filters, or the values do not vary.",
        );
    }

    // The effect axis is symmetric about "no effect" when there are two
    // sides, so that left and right can be compared at a glance.
    let (low, high) = points
        .iter()
        .map(|p| p.effect_size)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
    let chosen = crate::axis::usable_limits;
    let x_ticks = if let Some((low, high)) = chosen(options.x_limits) {
        Ticks::inside(low, high)
    } else if data.sides.is_some() {
        let reach = (high - data.no_effect)
            .abs()
            .max((low - data.no_effect).abs())
            .max(options.min_effect.unwrap_or(0.0))
            * 1.08;
        let reach = if reach > 0.0 { reach } else { 1.0 };
        Ticks::covering(data.no_effect - reach, data.no_effect + reach)
    } else {
        Ticks::covering(low.min(data.no_effect), high.max(data.no_effect))
    };
    // The y axis reaches as far as the features do, and no further: the
    // significance level is not stretched to (a line above the axis would
    // only squeeze every feature against its bottom), nor is a minimum
    // height (it did both before, so p-values that are all large were
    // drawn in the lowest part of the plot).
    let tallest = points
        .iter()
        .map(|p| height_of(p_of(p)))
        .fold(0.0, f64::max);
    let reach = if tallest > 0.0 { tallest * 1.05 } else { 0.1 };
    // Heights are never below zero: limits wholly below it are ignored.
    let y_limits = chosen(options.y_limits).filter(|&(_, high)| high > 0.0);
    let y_ticks = match y_limits {
        Some((low, high)) => Ticks::inside(low.max(0.0), high),
        None => Ticks::covering(0.0, if linear { reach.min(1.0) } else { reach }),
    };

    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.2 * INCH;
    let frame = Frame {
        left: padding + y_axis_width(&y_ticks, true),
        top: padding,
        right: figure.width - padding,
        bottom: figure.height - padding - crate::axes::x_axis_room(),
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for a volcano plot");
    }
    let (x, y) = (
        frame.x_scale(x_ticks.min, x_ticks.max),
        // A linear axis of p-values runs downwards, so that the smallest
        // p-values are at the top as on the -log10 axis.
        if linear {
            frame.y_scale(y_ticks.max, y_ticks.min)
        } else {
            frame.y_scale(y_ticks.min, y_ticks.max)
        },
    );

    // The thresholds, drawn first so that the points lie on top of them.
    let dashed = Stroke::dashed(AXES_COLOR, 1.0, 5.0, 4.0);
    // The significance level, if it is within the axis.
    if let Some(level) = options.significance {
        let height = height_of(level);
        if (y_ticks.min..=y_ticks.max).contains(&height) {
            let at = y.map(height);
            figure.line(&[(frame.left, at), (frame.right, at)], dashed);
        }
    }
    let effect_lines: Vec<f64> = match (options.min_effect, data.sides.is_some()) {
        (Some(minimum), true) => vec![data.no_effect - minimum, data.no_effect + minimum],
        (Some(minimum), false) => vec![data.no_effect + minimum],
        (None, true) => vec![data.no_effect],
        (None, false) => Vec::new(),
    };
    for value in effect_lines {
        if (x_ticks.min..=x_ticks.max).contains(&value) {
            let at = x.map(value);
            figure.line(&[(at, frame.top), (at, frame.bottom)], dashed);
        }
    }

    let significant = |point: &Point| {
        options
            .significance
            .is_none_or(|level| p_of(point) <= level)
            && options
                .min_effect
                .is_none_or(|minimum| (point.effect_size - data.no_effect).abs() >= minimum)
    };
    let p_name = if options.corrected {
        data.corrected_kind
    } else {
        PValueKind::Uncorrected
    }
    .label();
    let radius = options.marker_size.max(0.0).sqrt() / 2.0;
    // Features that are not significant first, so that those that are lie
    // on top where they crowd together.
    let mut ordered = points.clone();
    ordered.sort_by_key(|p| significant(p));
    // Features outside chosen limits are left out.
    let inside = |point: &Point| {
        (x_ticks.min..=x_ticks.max).contains(&point.effect_size)
            && (y_ticks.min..=y_ticks.max).contains(&height_of(p_of(point)))
    };
    ordered.retain(|p| inside(p));
    // The most significant features, which are named: the smallest
    // p-values first, the larger effect first among equal ones.
    let mut top: Vec<&Point> = ordered.iter().copied().filter(|p| significant(p)).collect();
    top.sort_by(|a, b| {
        p_of(a).total_cmp(&p_of(b)).then(
            (b.effect_size - data.no_effect)
                .abs()
                .total_cmp(&(a.effect_size - data.no_effect).abs()),
        )
    });
    top.truncate(if options.show_labels {
        options.label_top
    } else {
        0
    });
    let mut labels: Vec<PointLabel> = Vec::new();
    let mut markers: Vec<Dot> = Vec::with_capacity(ordered.len());
    for point in ordered {
        let color = if !significant(point) {
            MUTED
        } else {
            match &data.sides {
                Some([(_, first), (_, second)]) => {
                    if point.effect_size >= data.no_effect {
                        *first
                    } else {
                        *second
                    }
                }
                None => UNDIRECTED,
            }
        };
        let highlighted = options.highlighted.contains(&point.feature);
        let edge = if highlighted {
            Stroke::solid(Color::RED, 2.0)
        } else {
            Stroke::solid(Color::BLACK.with_opacity(options.opacity), 0.5)
        };
        let (cx, cy) = (x.map(point.effect_size), y.map(height_of(p_of(point))));
        let fill = if highlighted {
            color
        } else {
            color.with_opacity(options.opacity)
        };
        let named_as_highlighted = highlighted && options.label_highlighted && options.show_labels;
        if named_as_highlighted || top.iter().any(|p| std::ptr::eq(*p, point)) {
            labels.push(PointLabel {
                x: cx,
                y: cy,
                radius,
                text: crate::feature_plots::shorten(&point.feature, options.truncate_labels),
                color: if named_as_highlighted {
                    HIGHLIGHT_LABEL_COLOR
                } else {
                    POINT_LABEL_COLOR
                },
                // The most significant first.
                priority: p_of(point),
            });
        }
        markers.push(Dot {
            x: cx,
            y: cy,
            radius,
            fill: Some(fill),
            edge: Some(edge),
            item: point.feature.clone(),
            tooltip: format!(
                "{}\n\n{}\n{}",
                point.feature,
                match &data.log2_of {
                    Some(ratio) => format!(
                        "{ratio}: {:.3}\n{}: {:.3}",
                        point.effect_size.exp2(),
                        data.effect_label,
                        point.effect_size
                    ),
                    None => format!("{}: {:.3}", data.effect_label, point.effect_size),
                },
                tooltip_lines(
                    &format_p_value(point.p_value, options.min_p_value_exponent),
                    &format_p_value(point.p_value_corrected, options.min_p_value_exponent),
                    data.corrected_kind,
                ),
            ),
            mergeable: !highlighted,
            margin: 1.0,
        });
    }
    // Markers on top of one another are drawn as one.
    let drawn = draw_markers(&mut figure, &markers, "features");

    point_labels_avoiding(
        &mut figure,
        &frame,
        &labels,
        &drawn,
        options.label_font_size,
    );

    x_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&x_ticks, &x),
        Some(&data.effect_label),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&y_ticks, &y),
        Some(&if linear {
            p_name.to_string()
        } else {
            format!("\u{2212}log10({p_name})")
        }),
        AXES_COLOR,
    );
    if let Some(sides) = &data.sides {
        // Named for what a feature on each side has more of.
        let entries: Vec<(String, Color)> = sides
            .iter()
            .enumerate()
            .map(|(side, (name, color))| {
                let size = data.side_sizes.filter(|_| options.show_group_sizes);
                let name =
                    crate::axes::group_label(name, options.truncate_names, size.map(|s| s[side]));
                (format!("More in {name}"), *color)
            })
            .collect();
        legend(&mut figure, &frame, &entries, options.legend);
    }
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;

    fn point(name: &str, effect: f64, p: f64, corrected: f64) -> Point {
        Point {
            feature: name.to_string(),
            effect_size: effect,
            p_value: p,
            p_value_corrected: corrected,
        }
    }

    fn data() -> Data {
        Data {
            side_sizes: Some([4, 6]),
            points: vec![
                point("up", 4.0, 0.0001, 0.001),
                point("down", -3.0, 0.002, 0.01),
                point("small", 0.2, 0.001, 0.004),
                point("unsure", 2.0, 0.04, 0.2),
                point("certain", 1.0, 0.0, 0.0),
                point("broken", f64::NAN, 0.5, 0.5),
            ],
            effect_label: "Difference in mean proportions (%)".to_string(),
            no_effect: 0.0,
            sides: Some([
                ("Lean".to_string(), group_color(0)),
                ("Obese".to_string(), group_color(1)),
            ]),
            corrected_kind: PValueKind::Corrected,
            log2_of: None,
        }
    }

    fn circles(figure: &Figure) -> Vec<(f64, f64, Color)> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle {
                    cx,
                    cy,
                    fill: Some(fill),
                    ..
                } => Some((*cx, *cy, *fill)),
                _ => None,
            })
            .collect()
    }

    fn position(figure: &Figure, feature: &str) -> (f64, f64) {
        let region = figure.regions.iter().find(|r| r.item == feature).unwrap();
        (
            region.x + region.width / 2.0,
            region.y + region.height / 2.0,
        )
    }

    fn color_of(figure: &Figure, feature: &str) -> Color {
        let (x, y) = position(figure, feature);
        circles(figure)
            .into_iter()
            .find(|(cx, cy, _)| (cx - x).abs() < 1e-6 && (cy - y).abs() < 1e-6)
            .unwrap()
            .2
    }

    #[test]
    fn features_are_placed_by_effect_and_significance() {
        let figure = plot(&data(), &Options::default());
        // Five features can be drawn; the one without an effect size cannot.
        assert_eq!(figure.regions.len(), 5);
        let (up, down) = (position(&figure, "up"), position(&figure, "down"));
        // More in the first group lies to the right, and the axis is
        // symmetric about no difference.
        assert!(up.0 > down.0);
        // "certain" (+1) and "small" (+0.2) lie between them, in order.
        let (certain, small) = (position(&figure, "certain"), position(&figure, "small"));
        assert!(down.0 < small.0 && small.0 < certain.0 && certain.0 < up.0);
        // More significant is higher on the page (smaller y).
        assert!(up.1 < down.1 && down.1 < position(&figure, "unsure").1);
        // A p-value of zero is drawn at the floor rather than at infinity.
        assert!(position(&figure, "certain").1 >= 0.0);

        assert_eq!(color_of(&figure, "up"), group_color(0));
        assert_eq!(color_of(&figure, "down"), group_color(1));
        assert_eq!(color_of(&figure, "unsure"), MUTED);
        let texts: Vec<&str> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        for expected in [
            "Difference in mean proportions (%)",
            "\u{2212}log10(Corrected p-value)",
            "More in Lean",
            "More in Obese",
        ] {
            assert!(texts.contains(&expected), "missing {expected}");
        }
        let tooltip = &figure
            .regions
            .iter()
            .find(|r| r.item == "up")
            .unwrap()
            .tooltip;
        assert!(
            tooltip.contains("Uncorrected p-value: 1.00e-4\nCorrected p-value: 1.00e-3"),
            "{tooltip}"
        );
    }

    #[test]
    fn features_on_top_of_one_another_are_drawn_as_one() {
        // A thousand features absent from both groups: no difference,
        // p-value 1, all at one spot; one of them highlighted.
        let mut data = data();
        data.points
            .extend((0..1000).map(|i| point(&format!("absent{i:04}"), 0.0, 1.0, 1.0)));
        let options = Options {
            highlighted: vec!["absent0500".to_string()],
            ..Options::default()
        };
        let figure = plot(&data, &options);
        // The five features apart, the 999 drawn as one, and the
        // highlighted one on its own.
        assert_eq!(circles(&figure).len(), 7);
        assert_eq!(figure.regions.len(), 7);
        let merged = figure
            .regions
            .iter()
            .find(|r| r.item == "absent0000")
            .unwrap();
        assert!(
            merged
                .tooltip
                .starts_with("999 features at this point\n\nabsent0000\n\n"),
            "{}",
            merged.tooltip
        );
        assert!(merged.tooltip.ends_with("absent0005\nand 993 more"));
        assert!(figure.regions.iter().any(|r| r.item == "absent0500"));
        // Each feature apart keeps its own tooltip.
        let up = figure.regions.iter().find(|r| r.item == "up").unwrap();
        assert!(up.tooltip.starts_with("up\n\n"), "{}", up.tooltip);
    }

    #[test]
    fn ratios_are_plotted_as_their_logarithm() {
        use stamp_core::stats::ci::SampleCi;
        use stamp_core::stats::results::{run_sample_analysis, SampleAnalysis};
        let tree =
            stamp_core::ProfileTree::read("F\ta\tb\nup\t40\t10\ndown\t10\t40\nsame\t50\t50\n")
                .unwrap();
        let profile = tree
            .sample_profile("a", "b", None, "F", stamp_core::Unclassified::Retain)
            .unwrap();
        let analysis = SampleAnalysis {
            test: stamp_core::stats::two_sample::SampleTest::Fisher,
            test_type: stamp_core::stats::TestType::TwoSided,
            ci_method: SampleCi::RatioProportions,
            coverage: 0.95,
            correction: stamp_core::stats::correction::Correction::None,
        };
        let results = run_sample_analysis(
            &profile,
            analysis,
            &stamp_core::stats::StatsSettings::default(),
            &mut stamp_core::stats::rng_from_seed(1),
            &mut |_, _| true,
        )
        .unwrap();
        let data = Data::from_sample_results(&profile, &results);
        assert_eq!(data.effect_label, "log2(Ratio of proportions)");
        assert_eq!(data.no_effect, 0.0);
        let effect = |name: &str| {
            data.points
                .iter()
                .find(|p| p.feature == name)
                .unwrap()
                .effect_size
        };
        // Four times and a quarter as abundant lie equally far from no
        // effect, on either side.
        assert!((effect("up") - 2.0).abs() < 1e-9);
        assert!((effect("down") + 2.0).abs() < 1e-9);
        let figure = plot(&data, &Options::default());
        let tooltip = &figure
            .regions
            .iter()
            .find(|r| r.item == "up")
            .unwrap()
            .tooltip;
        assert!(
            tooltip.contains("Ratio of proportions: 4.000\nlog2(Ratio of proportions): 2.000"),
            "{tooltip}"
        );
    }

    #[test]
    fn thresholds_decide_what_is_colored() {
        // With a minimum effect, a small but significant difference is muted.
        let strict = Options {
            min_effect: Some(1.5),
            ..Options::default()
        };
        let figure = plot(&data(), &strict);
        assert_eq!(color_of(&figure, "small"), MUTED);
        assert_eq!(color_of(&figure, "up"), group_color(0));
        assert_eq!(color_of(&figure, "certain"), MUTED);
        // Uncorrected p-values: "unsure" (0.04) now passes 0.05.
        let uncorrected = Options {
            corrected: false,
            ..Options::default()
        };
        let figure = plot(&data(), &uncorrected);
        assert_eq!(color_of(&figure, "unsure"), group_color(0));
        assert!(figure
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, .. } if text == "\u{2212}log10(Uncorrected p-value)")));
        // Without a level everything is colored, and no line is drawn for it.
        let dashes = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Line { stroke, .. } if stroke.dash.is_some()))
                .count()
        };
        let none = Options {
            significance: None,
            ..Options::default()
        };
        assert_eq!(color_of(&plot(&data(), &none), "unsure"), group_color(0));
        assert_eq!(dashes(&plot(&data(), &Options::default())), 2);
        assert_eq!(dashes(&plot(&data(), &none)), 1);
        assert_eq!(dashes(&plot(&data(), &strict)), 3);

        // Highlighted features are outlined in red.
        let highlighted = plot(
            &data(),
            &Options {
                highlighted: vec!["down".to_string()],
                ..Options::default()
            },
        );
        assert!(highlighted.shapes.iter().any(|s| matches!(
            s,
            Shape::Circle { stroke: Some(stroke), .. } if stroke.color == Color::RED
        )));
    }

    #[test]
    fn undirected_effects_and_empty_data() {
        let mut several = data();
        several.sides = None;
        several.effect_label = "Eta-squared".to_string();
        several.corrected_kind = PValueKind::QValue;
        for point in &mut several.points {
            point.effect_size = point.effect_size.abs() / 5.0;
        }
        let figure = plot(&several, &Options::default());
        assert_eq!(color_of(&figure, "up"), UNDIRECTED);
        assert!(figure
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, .. } if text == "\u{2212}log10(q-value)")));
        assert!(!figure
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, .. } if text.starts_with("More in"))));

        let empty = Data {
            points: Vec::new(),
            ..data()
        };
        assert_eq!(plot(&empty, &Options::default()).shapes.len(), 1);
    }

    /// Large p-values only: the axis reaches as high as they do, not to
    /// the significance level or to 1, so they are not squeezed against
    /// its bottom; the line of the level, above the axis, is left out.
    #[test]
    fn the_y_axis_reaches_only_as_high_as_the_features() {
        let large = Data {
            points: vec![
                point("a", 1.0, 0.6, 0.6),
                point("b", -1.0, 0.9, 0.9),
                point("c", 0.5, 1.0, 1.0),
            ],
            ..data()
        };
        let figure = plot(&large, &Options::default());
        let (_, top) = position(&figure, "a");
        let (_, bottom) = position(&figure, "c");
        // -log10(0.6) = 0.22 is the top of the features; the axis ends just
        // above it, so "a" is high in the plot and "c" (p = 1) at its foot.
        assert!(top < figure.height * 0.25, "{top} of {}", figure.height);
        assert!(bottom > figure.height * 0.7);
        let horizontal_dashed = figure.shapes.iter().any(|s| {
            matches!(s, Shape::Line { points, stroke, .. }
                if stroke.dash.is_some() && points[0].1 == points[1].1)
        });
        assert!(!horizontal_dashed, "the 0.05 line is above the axis");

        // With features beyond it, the level is drawn.
        let figure = plot(&data(), &Options::default());
        assert!(figure.shapes.iter().any(|s| {
            matches!(s, Shape::Line { points, stroke, .. }
                if stroke.dash.is_some() && points[0].1 == points[1].1)
        }));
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

    /// The most significant features, and highlighted ones, are named.
    #[test]
    fn features_are_named() {
        let named = |options: &Options| -> Vec<String> {
            let all = texts(&plot(&data(), options));
            ["up", "down", "small", "unsure", "certain"]
                .into_iter()
                .filter(|name| all.iter().any(|t| t == name))
                .map(str::to_string)
                .collect()
        };
        assert!(named(&Options::default()).is_empty());
        // The two smallest corrected p-values: "certain" (0) and "up".
        let top = Options {
            label_top: 2,
            ..Options::default()
        };
        assert_eq!(named(&top), ["up", "certain"]);
        // Only significant features are named, however many are asked for.
        let all = Options {
            label_top: 10,
            ..Options::default()
        };
        assert_eq!(named(&all), ["up", "down", "small", "certain"]);
        // A highlighted feature is named unless that is switched off.
        let highlighted = Options {
            highlighted: vec!["unsure".to_string()],
            ..Options::default()
        };
        assert_eq!(named(&highlighted), ["unsure"]);
        let unnamed = Options {
            label_highlighted: false,
            ..highlighted
        };
        assert!(named(&unnamed).is_empty());
        // Long names are shortened.
        let mut long = data();
        long.points[0].feature = "a very long name of a feature".to_string();
        let short = Options {
            label_top: 5,
            truncate_labels: Some(10),
            ..Options::default()
        };
        assert!(texts(&plot(&long, &short))
            .iter()
            .any(|t| t == "a very lon..."));
    }

    /// Chosen limits set the axes, and leave out what lies beyond them;
    /// the markers can be see-through.
    #[test]
    fn limits_and_opacity() {
        let limited = Options {
            x_limits: Some((0.0, 5.0)),
            y_limits: Some((0.0, 2.5)),
            ..Options::default()
        };
        let figure = plot(&data(), &limited);
        // "down" (-3) is left of the axis; "up" (-log10 0.001 = 3) and
        // "certain" (p = 0) are above it.
        let drawn: Vec<&str> = figure.regions.iter().map(|r| r.item.as_str()).collect();
        assert_eq!(drawn.len(), 2);
        assert!(drawn.contains(&"small") && drawn.contains(&"unsure"));
        let all = texts(&figure);
        assert!(all.iter().any(|t| t == "5") && !all.iter().any(|t| t == "\u{2212}4"));
        // Limits the wrong way round are ignored.
        let wrong = Options {
            x_limits: Some((5.0, 0.0)),
            ..Options::default()
        };
        assert_eq!(plot(&data(), &wrong), plot(&data(), &Options::default()));
        // So are limits that are not finite, and heights wholly below zero.
        for (x_limits, y_limits) in [
            (Some((0.0, f64::INFINITY)), None),
            (Some((f64::NAN, 5.0)), Some((f64::NEG_INFINITY, 2.0))),
            (None, Some((-2.0, -0.5))),
        ] {
            let odd = Options {
                x_limits,
                y_limits,
                ..Options::default()
            };
            assert_eq!(plot(&data(), &odd), plot(&data(), &Options::default()));
        }

        let faint = Options {
            opacity: 0.5,
            highlighted: vec!["up".to_string()],
            ..Options::default()
        };
        let figure = plot(&data(), &faint);
        assert_eq!(color_of(&figure, "down").a, 128);
        // A highlighted feature stays solid.
        assert_eq!(color_of(&figure, "up").a, 255);
    }

    /// On the linear scale the p-values themselves are drawn, the smallest
    /// at the top, and the axis is named for them.
    #[test]
    fn the_y_axis_can_be_linear() {
        let options = Options {
            y_scale: YScale::Linear,
            ..Options::default()
        };
        let figure = plot(&data(), &options);
        let height = |name| position(&figure, name).1;
        // Corrected p-values: certain 0, up 0.001, small 0.004, down 0.01,
        // unsure 0.2; the largest is at the bottom, and equal steps of p are
        // equal distances.
        assert!(height("certain") < height("up"));
        assert!(height("down") < height("unsure"));
        let per_p = (height("unsure") - height("certain")) / 0.2;
        assert!((height("down") - height("certain") - 0.01 * per_p).abs() < 0.5);
        assert!(figure
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, .. } if text == "Corrected p-value")));
        assert!(!figure
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, .. } if text.contains("log10"))));
    }

    #[test]
    fn the_legend_can_give_the_sizes_of_the_groups() {
        let written = |show_group_sizes, data: &Data| {
            texts(&plot(
                data,
                &Options {
                    legend: LegendPosition::Right,
                    show_group_sizes,
                    ..Options::default()
                },
            ))
        };
        let plain = written(false, &data());
        assert!(plain.contains(&"More in Lean".to_string()), "{plain:?}");
        let sized = written(true, &data());
        assert!(sized.contains(&"More in Lean (4)".to_string()), "{sized:?}");
        assert!(
            sized.contains(&"More in Obese (6)".to_string()),
            "{sized:?}"
        );
        // Sides that are not groups of samples have no size.
        let ungrouped = Data {
            side_sizes: None,
            ..data()
        };
        assert_eq!(written(true, &ungrouped), plain);
    }
}
