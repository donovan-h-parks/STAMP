//! Histograms: of p-values, and of the sequence counts of two samples.

use stamp_core::SampleProfile;

use crate::axes::{
    group_color, legend, scaled_ticks, tick_style, x_axis, y_axis, Frame, LabelRotation,
    LegendPosition, AXES_COLOR, INCH,
};
use crate::axis::{LinearScale, Ticks};
use crate::figure::{Color, Figure, HAlign, Stroke, VAlign};

/// One series of a histogram: counts per bin, with a color.
struct Series {
    counts: Vec<usize>,
    color: Color,
}

/// Edges of bins of `bin_width` from 0 that cover `max`; the last bin ends
/// at `max` or just past it and includes its upper edge. Edges are
/// multiples of the width rather than sums of it, whose rounding error put
/// a value of exactly `max` (a p-value of 1, say) in an extra bin past the
/// end of the axis, where it was not drawn.
fn bin_edges(max: f64, bin_width: f64) -> Vec<f64> {
    // Guard against a bin width so small that the plot could never be drawn.
    let bins = ((max / bin_width - 1e-9).ceil().max(1.0) as usize).min(100_000);
    let mut edges: Vec<f64> = (0..=bins).map(|i| i as f64 * bin_width).collect();
    if let Some(last) = edges.last_mut() {
        *last = last.max(max);
    }
    edges
}

fn count(values: &[f64], edges: &[f64]) -> Vec<usize> {
    let mut counts = vec![0usize; edges.len() - 1];
    let last = edges.len() - 2;
    for &value in values {
        if !value.is_finite() || value < edges[0] || value > edges[edges.len() - 1] {
            continue;
        }
        // The last bin includes its upper edge.
        let index = edges
            .partition_point(|e| *e <= value)
            .saturating_sub(1)
            .min(last);
        counts[index] += 1;
    }
    counts
}

/// The highest bar of a histogram, or line of the expected count.
fn most_in_a_bin(counts: &[usize], expected: Option<f64>) -> usize {
    counts
        .iter()
        .copied()
        .max()
        .unwrap_or(0)
        .max(expected.map_or(0, |count| count.ceil() as usize))
}

/// Room left of a frame for the count axis of a histogram whose highest
/// bar is `most`: its tick labels and title, and at least half an inch.
fn count_axis_room(most: usize, log: bool) -> f64 {
    let unit = Frame {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };
    let sizes = crate::axes::fonts();
    let widest = count_axis(&unit, most, log)
        .1
        .iter()
        .map(|(_, label)| crate::text::width(label, sizes.tick))
        .fold(0.0, f64::max);
    let needed =
        crate::axes::TICK_PAD + widest + 4.0 + crate::axes::line_height(sizes.axis_label) + 2.0;
    needed.max(0.5 * INCH)
}

/// The vertical scale of a histogram and its ticks.
#[allow(clippy::type_complexity)]
pub(crate) fn count_axis(
    frame: &Frame,
    most: usize,
    log: bool,
) -> (Box<dyn Fn(f64) -> f64>, Vec<(f64, String)>) {
    if log {
        // Counts on a log scale, starting just below one.
        let top = (most.max(1) as f64).log10().ceil().max(1.0);
        let scale = LinearScale::new(-0.3, top, frame.bottom, frame.top);
        let ticks = (0..=top as i32)
            .map(|power| {
                (
                    scale.map(f64::from(power)),
                    format!("{}", 10f64.powi(power)),
                )
            })
            .collect();
        (
            Box::new(move |count: f64| scale.map(count.max(0.5).log10())),
            ticks,
        )
    } else {
        let ticks = Ticks::covering(0.0, most.max(1) as f64);
        let scale = frame.y_scale(ticks.min, ticks.max);
        let labels = scaled_ticks(&ticks, &scale);
        (Box::new(move |count: f64| scale.map(count)), labels)
    }
}

/// Draw bars for one or more series sharing bins, side by side within a bin.
fn bars(
    figure: &mut Figure,
    frame: &Frame,
    x: &LinearScale,
    y: &dyn Fn(f64) -> f64,
    edges: &[f64],
    series: &[Series],
) {
    let outline = Stroke::solid(Color::BLACK, 0.5);
    for (s, one) in series.iter().enumerate() {
        for (i, &n) in one.counts.iter().enumerate() {
            if n == 0 {
                continue;
            }
            // This series' share of the bin, cut off at the frame (each
            // bar on its own, so that a bin cut by a limit keeps its bars'
            // widths).
            let (left, right) = (x.map(edges[i]), x.map(edges[i + 1]));
            let slot = (right - left) / series.len() as f64;
            let (left, right) = (left + slot * s as f64, left + slot * (s + 1) as f64);
            let (left, right) = (left.max(frame.left), right.min(frame.right));
            if right <= left {
                continue;
            }
            let top = y(n as f64);
            figure.rect(
                left,
                top,
                right - left,
                frame.bottom - top,
                Some(one.color),
                Some(outline),
            );
        }
    }
}

/// Appearance of the p-value histogram. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PValueOptions {
    pub width: f64,
    pub height: f64,
    pub bin_width: f64,
    pub log_scale: bool,
    /// Label of the x axis: a [`crate::p_values::PValueKind`] label, such as
    /// `Corrected p-value`.
    pub label: String,
    /// A second, zoomed histogram of the smallest p-values in the top-right.
    pub inset: Option<Inset>,
    /// Draw the number of features expected in each bin if no feature
    /// differed: uncorrected p-values are then spread evenly from 0 to 1,
    /// so each bin holds the number of features times its width. Bars
    /// above the line at small p-values are features that differ.
    /// (Corrected p-values are not spread evenly, whatever the data.)
    pub show_uniform: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Inset {
    /// Size as a percentage of the main plot.
    pub width_percent: f64,
    pub height_percent: f64,
    pub bin_width: f64,
    /// Largest p-value shown.
    pub x_limit: f64,
    pub log_scale: bool,
}

impl Default for PValueOptions {
    fn default() -> Self {
        PValueOptions {
            width: 7.0,
            height: 7.0,
            bin_width: 0.01,
            log_scale: false,
            label: crate::p_values::PValueKind::Corrected.label().to_string(),
            inset: Some(Inset {
                width_percent: 60.0,
                height_percent: 60.0,
                bin_width: 0.002,
                x_limit: 0.05,
                log_scale: false,
            }),
            show_uniform: false,
        }
    }
}

const GREY: Color = Color::rgb(128, 128, 128);
/// Color of the line of the counts expected of evenly spread p-values.
const UNIFORM: Color = Color::rgb(170, 0, 0);
const NOTHING: &str = "Nothing to plot: no feature passes the filters, or the values do not vary.";

#[allow(clippy::too_many_arguments)]
fn one_histogram(
    figure: &mut Figure,
    frame: &Frame,
    values: &[f64],
    limit: f64,
    bin_width: f64,
    log: bool,
    x_label: Option<&str>,
    y_label: Option<&str>,
    // The number of values expected in each bin, and whether to say what
    // the line is.
    expected: Option<(f64, bool)>,
) {
    let edges = bin_edges(limit, bin_width);
    let counts = count(values, &edges);
    let most = most_in_a_bin(&counts, expected.map(|(count, _)| count));
    let x_ticks = Ticks::inside(0.0, limit);
    let x = frame.x_scale(0.0, limit);
    let (y, y_ticks) = count_axis(frame, most, log);
    bars(
        figure,
        frame,
        &x,
        &*y,
        &edges,
        &[Series {
            counts,
            color: GREY,
        }],
    );
    x_axis(
        figure,
        frame,
        &scaled_ticks(&x_ticks, &x),
        x_label,
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    if let Some((count, named)) = expected.filter(|(count, _)| count.is_finite() && *count > 0.0) {
        let level = y(count);
        figure.line(
            &[(frame.left, level), (frame.right, level)],
            Stroke::dashed(UNIFORM, 1.0, 4.0, 3.0),
        );
        if named {
            figure.text(
                frame.left + 5.0,
                level - 3.0,
                "Expected if no feature differed",
                tick_style()
                    .color(UNIFORM)
                    .align(HAlign::Left, VAlign::Bottom),
            );
        }
    }
    let y_label = y_label.map(|l| crate::axes::scale_label(l, log));
    y_axis(figure, frame, &y_ticks, y_label.as_deref(), AXES_COLOR);
}

/// Histogram of p-values between 0 and 1.
pub fn p_value_histogram(p_values: &[f64], options: &PValueOptions) -> Figure {
    crate::axes::fitted(|| p_value_histogram_unfitted(p_values, options))
}

/// [`p_value_histogram`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn p_value_histogram_unfitted(p_values: &[f64], options: &PValueOptions) -> Figure {
    let values: Vec<f64> = p_values.iter().copied().filter(|p| p.is_finite()).collect();
    if values.is_empty() || options.bin_width <= 0.0 {
        return Figure::message(NOTHING);
    }
    let mut figure = Figure::with_size_inches(options.width, options.height);
    let expected = values.len() as f64 * options.bin_width;
    let most = most_in_a_bin(
        &count(&values, &bin_edges(1.0, options.bin_width)),
        options.show_uniform.then_some(expected),
    );
    let frame = Frame {
        left: count_axis_room(most, options.log_scale),
        top: 0.2 * INCH,
        right: figure.width - 0.2 * INCH,
        bottom: figure.height - crate::axes::x_axis_room(),
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for a histogram");
    }
    one_histogram(
        &mut figure,
        &frame,
        &values,
        1.0,
        options.bin_width,
        options.log_scale,
        Some(&options.label),
        Some("Number of features"),
        options.show_uniform.then_some((expected, true)),
    );

    if let Some(inset) = &options.inset {
        let small: Vec<f64> = values
            .iter()
            .copied()
            .filter(|p| *p <= inset.x_limit)
            .collect();
        // Drawn even when no p-value is that small (as is common for
        // corrected p-values), saying so, rather than left out as if it had
        // not been asked for.
        if inset.bin_width > 0.0 && inset.x_limit > 0.0 {
            let (w, h) = (
                frame.width() * inset.width_percent / 100.0,
                frame.height() * inset.height_percent / 100.0,
            );
            // Set in from the corner by 5% of the plot's height and width.
            let right = frame.right - 0.05 * frame.width();
            let top = frame.top + 0.05 * frame.height();
            let inner = Frame {
                left: right - w + 6.0,
                top,
                right,
                bottom: top + h - 6.0,
            };
            if inner.width() > 0.5 * INCH && inner.height() > 0.5 * INCH {
                figure.rect(
                    inner.left - 30.0,
                    inner.top - 4.0,
                    inner.width() + 36.0,
                    inner.height() + 22.0,
                    Some(Color::WHITE),
                    None,
                );
                // Drawn apart and then added, so that its grid lines go
                // beneath its bars but above its white background.
                let mut drawn = Figure::new(figure.width, figure.height);
                one_histogram(
                    &mut drawn,
                    &inner,
                    &small,
                    inset.x_limit,
                    inset.bin_width,
                    inset.log_scale,
                    None,
                    None,
                    options
                        .show_uniform
                        .then_some((values.len() as f64 * inset.bin_width, false)),
                );
                figure.shapes.extend(drawn.shapes);
                figure.regions.extend(drawn.regions);
                figure.legend.extend(drawn.legend);
                if small.is_empty() {
                    figure.text(
                        (inner.left + inner.right) / 2.0,
                        (inner.top + inner.bottom) / 2.0,
                        format!(
                            "No {} \u{2264} {}",
                            options.label.to_lowercase(),
                            inset.x_limit
                        ),
                        tick_style().align(HAlign::Center, VAlign::Middle),
                    );
                }
            }
        }
    }
    figure
}

/// Appearance of the sequence histogram. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SequenceOptions {
    pub width: f64,
    pub height: f64,
    /// Width of the bins; a fortieth of the range if `None`.
    pub bin_width: Option<f64>,
    pub log_scale: bool,
    /// Limits of the x axis; the full range if `None`.
    pub x_limits: Option<(f64, f64)>,
    pub legend: LegendPosition,
}

impl Default for SequenceOptions {
    fn default() -> Self {
        SequenceOptions {
            width: 7.0,
            height: 7.0,
            bin_width: None,
            log_scale: false,
            x_limits: None,
            legend: LegendPosition::UpperRight,
        }
    }
}

/// Histogram of the number of sequences assigned to each feature, for the
/// two samples of a profile.
pub fn sequence_histogram(profile: &SampleProfile, options: &SequenceOptions) -> Figure {
    crate::axes::fitted(|| sequence_histogram_unfitted(profile, options))
}

/// [`sequence_histogram`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn sequence_histogram_unfitted(profile: &SampleProfile, options: &SequenceOptions) -> Figure {
    let features = profile.profile.features();
    let series: Vec<Vec<f64>> = (0..2)
        .map(|s| features.iter().map(|f| f.counts[s]).collect())
        .collect();
    let all = series.iter().flatten().copied().filter(|v| v.is_finite());
    let (min, max) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
        (lo.min(v), hi.max(v))
    });
    if features.is_empty() || !min.is_finite() || max <= 0.0 {
        return Figure::message(NOTHING);
    }
    // Forty bins across the counts, or from zero to them when every count
    // is the same (STAMP v2 never finished drawing that).
    let spread = if max > min { max - min } else { max };
    let bin_width = options
        .bin_width
        .filter(|w| *w > 0.0)
        .unwrap_or((spread / 40.0).max(1e-9));
    let edges = bin_edges(max, bin_width);
    let counted: Vec<Series> = series
        .iter()
        .enumerate()
        .map(|(i, values)| Series {
            counts: count(values, &edges),
            color: group_color(i),
        })
        .collect();
    let most = counted
        .iter()
        .flat_map(|s| s.counts.iter().copied())
        .max()
        .unwrap_or(0);

    let mut figure = Figure::with_size_inches(options.width, options.height);
    let frame = Frame {
        left: count_axis_room(most, options.log_scale),
        top: 0.2 * INCH,
        right: figure.width - 0.2 * INCH,
        bottom: figure.height - crate::axes::x_axis_room(),
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for a histogram");
    }
    let (x_min, x_max) = options
        .x_limits
        .and_then(|limits| crate::axis::usable_limits(Some(limits)))
        .unwrap_or((0.0, edges[edges.len() - 1]));
    let x_ticks = Ticks::inside(x_min, x_max);
    let x = frame.x_scale(x_min, x_max);
    let (y, y_ticks) = count_axis(&frame, most, options.log_scale);
    bars(&mut figure, &frame, &x, &*y, &edges, &counted);
    x_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&x_ticks, &x),
        Some("Sequences"),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &y_ticks,
        Some(&crate::axes::scale_label(
            "Number of features",
            options.log_scale,
        )),
        AXES_COLOR,
    );

    let names = &profile.profile.sample_names;
    let entries = vec![
        (names[0].clone(), group_color(0)),
        (names[1].clone(), group_color(1)),
    ];
    legend(&mut figure, &frame, &entries, options.legend);
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;
    use stamp_core::{ProfileTree, Unclassified};

    fn rects(figure: &Figure, color: Color) -> usize {
        figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == color))
            .count()
    }

    #[test]
    fn binning() {
        let edges = bin_edges(1.0, 0.25);
        assert_eq!(edges, [0.0, 0.25, 0.5, 0.75, 1.0]);
        assert_eq!(
            count(&[0.0, 0.1, 0.25, 0.99, 1.0, f64::NAN, -1.0, 1.5], &edges),
            [2, 1, 0, 2]
        );
        assert!(bin_edges(1.0, 1e-9).len() <= 100_001);
        // A value of exactly the limit is in the last bin, which ends at the
        // limit, for every bin width the window offers (a p-value of 1 used
        // to fall into a bin past the axis for widths of 0.1, 0.2, 0.25 and
        // 0.5, and 0.05 in the inset for 0.025 and 0.05).
        for (limit, width) in [
            (1.0, 0.1),
            (1.0, 0.2),
            (1.0, 0.25),
            (1.0, 0.5),
            (1.0, 0.01),
            (1.0, 0.03),
            (0.05, 0.025),
            (0.05, 0.05),
            (0.05, 0.002),
        ] {
            let edges = bin_edges(limit, width);
            assert!(*edges.last().unwrap() >= limit);
            assert!(edges[edges.len() - 2] < limit, "{limit} {width}");
            let counts = count(&[limit], &edges);
            assert_eq!(counts.last(), Some(&1), "{limit} {width}");
        }
    }

    #[test]
    fn p_value_histogram_with_and_without_inset() {
        let p: Vec<f64> = (0..200).map(|i| (i as f64 / 200.0).powi(2)).collect();
        let with_inset = p_value_histogram(&p, &PValueOptions::default());
        let without = p_value_histogram(
            &p,
            &PValueOptions {
                inset: None,
                ..PValueOptions::default()
            },
        );
        assert!(rects(&without, GREY) > 20);
        assert!(rects(&with_inset, GREY) > rects(&without, GREY));
        let labelled = |f: &Figure, needle: &str| {
            f.shapes
                .iter()
                .any(|s| matches!(s, Shape::Text { text, .. } if text == needle))
        };
        assert!(
            labelled(&without, "Corrected p-value") && labelled(&without, "Number of features")
        );

        let log = p_value_histogram(
            &p,
            &PValueOptions {
                log_scale: true,
                inset: None,
                ..PValueOptions::default()
            },
        );
        assert!(labelled(&log, "10") && labelled(&log, "1"));
        assert_eq!(
            p_value_histogram(&[], &PValueOptions::default())
                .shapes
                .len(),
            1
        );
        assert_eq!(
            p_value_histogram(&[f64::NAN], &PValueOptions::default())
                .shapes
                .len(),
            1
        );
    }

    #[test]
    fn the_counts_expected_of_evenly_spread_p_values() {
        // 200 p-values evenly spread, in bins of 0.05: ten in each.
        let even: Vec<f64> = (0..200).map(|i| (i as f64 + 0.5) / 200.0).collect();
        let options = PValueOptions {
            bin_width: 0.05,
            inset: None,
            ..PValueOptions::default()
        };
        let lines = |figure: &Figure| -> Vec<f64> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Line { points, stroke } if stroke.dash.is_some() => Some(points[0].1),
                    _ => None,
                })
                .collect()
        };
        assert!(lines(&p_value_histogram(&even, &options)).is_empty());
        let figure = p_value_histogram(
            &even,
            &PValueOptions {
                show_uniform: true,
                ..options.clone()
            },
        );
        // The line lies along the tops of the bars.
        let level = lines(&figure);
        assert_eq!(level.len(), 1);
        let tops: Vec<f64> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect {
                    y, fill: Some(_), ..
                } => Some(*y),
                _ => None,
            })
            .collect();
        assert_eq!(tops.len(), 20);
        assert!(tops.iter().all(|top| (top - level[0]).abs() < 1e-9));
        assert!(figure.shapes.iter().any(
            |s| matches!(s, Shape::Text { text, .. } if text == "Expected if no feature differed")
        ));
        // The inset has a line of its own, for its narrower bins, and the
        // axis reaches a line that is above every bar.
        let with_inset = p_value_histogram(
            &[0.5, 0.6, 0.7, 0.8],
            &PValueOptions {
                show_uniform: true,
                bin_width: 0.5,
                ..PValueOptions::default()
            },
        );
        let levels = lines(&with_inset);
        assert_eq!(levels.len(), 2);
        assert!(levels.iter().all(|&y| y > 0.0 && y < with_inset.height));
    }

    #[test]
    fn sequence_histogram_has_both_samples() {
        let mut spf = String::from("F\tA\tB\n");
        for i in 0..50 {
            spf.push_str(&format!("f{i}\t{}\t{}\n", i * 10, (50 - i) * 7));
        }
        let tree = ProfileTree::read(&spf).unwrap();
        let profile = tree
            .sample_profile("A", "B", None, "F", Unclassified::Retain)
            .unwrap();
        let figure = sequence_histogram(&profile, &SequenceOptions::default());
        // Bars of both colors, plus one legend swatch each.
        assert!(rects(&figure, group_color(0)) > 10 && rects(&figure, group_color(1)) > 10);
        let wide = sequence_histogram(
            &profile,
            &SequenceOptions {
                bin_width: Some(250.0),
                legend: LegendPosition::None,
                ..SequenceOptions::default()
            },
        );
        assert_eq!(rects(&wide, group_color(0)), 2);
        let zoomed = sequence_histogram(
            &profile,
            &SequenceOptions {
                x_limits: Some((0.0, 100.0)),
                ..SequenceOptions::default()
            },
        );
        assert!(rects(&zoomed, group_color(0)) < rects(&figure, group_color(0)));
    }

    #[test]
    fn sequence_histogram_of_equal_counts_has_bins_of_a_fortieth() {
        // Every count is 5: forty bins from 0 to 5, the bars in the last,
        // rather than one bar from 0.0001 to 5 after 100,000 empty bins.
        let tree = ProfileTree::read("F\tA\tB\nf1\t5\t5\nf2\t5\t5\nf3\t5\t5\n").unwrap();
        let profile = tree
            .sample_profile("A", "B", None, "F", Unclassified::Retain)
            .unwrap();
        let figure = sequence_histogram(
            &profile,
            &SequenceOptions {
                legend: LegendPosition::None,
                ..SequenceOptions::default()
            },
        );
        let bars: Vec<f64> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect {
                    width,
                    fill: Some(c),
                    ..
                } if *c == group_color(0) || *c == group_color(1) => Some(*width),
                _ => None,
            })
            .collect();
        assert_eq!(bars.len(), 2);
        // The frame is the plot's width less its margins: each bar, half a
        // bin, is an eightieth of it.
        let frame = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { points, .. } if points.len() == 2 && points[0].1 == points[1].1 => {
                    Some((points[1].0 - points[0].0).abs())
                }
                _ => None,
            })
            .fold(0.0, f64::max);
        for width in bars {
            assert!((width - frame / 80.0).abs() < 1e-6, "{width} {frame}");
        }
    }

    #[test]
    fn room_for_large_counts_and_grid_lines_in_the_inset() {
        // 3000 p-values in one bin: a count axis labelled to 3000.
        let p = vec![0.001; 3000];
        let figure =
            crate::axes::with_grid(true, || p_value_histogram(&p, &PValueOptions::default()));
        // The title of the count axis, upright, lies within the figure.
        let title_left = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { x, text, .. } if text == "Number of features" => Some(*x),
                _ => None,
            })
            .unwrap()
            - crate::axes::line_height(crate::axes::fonts().axis_label);
        assert!(title_left >= 0.0, "{title_left}");
        // The inset's grid lines are drawn over its white background.
        let background = figure
            .shapes
            .iter()
            .position(|s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == Color::WHITE))
            .unwrap();
        let grid_after = figure.shapes[background..]
            .iter()
            .filter(|s| {
                matches!(s, Shape::Line { stroke, .. } if stroke.color == crate::axes::GRID_COLOR)
            })
            .count();
        assert!(grid_after > 0);
        // At the usual counts the margin is half an inch, as before.
        let usual = p_value_histogram(&[0.2, 0.5], &PValueOptions::default());
        let axis_x = usual
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line { points, .. } if points[0].0 == points[1].0 => Some(points[0].0),
                _ => None,
            })
            .unwrap();
        assert!((axis_x - 0.5 * INCH).abs() < 1e-9, "{axis_x}");
    }

    #[test]
    fn bars_cut_off_by_a_limit_keep_their_width() {
        let edges = [0.0, 10.0, 20.0];
        let frame = Frame {
            left: 100.0,
            top: 0.0,
            right: 300.0,
            bottom: 100.0,
        };
        // The axis starts half-way through the first bin.
        let x = LinearScale::new(5.0, 20.0, frame.left, frame.right);
        let series = [
            Series {
                counts: vec![1, 1],
                color: group_color(0),
            },
            Series {
                counts: vec![1, 1],
                color: group_color(1),
            },
        ];
        let mut figure = Figure::new(400.0, 100.0);
        bars(&mut figure, &frame, &x, &|_| 50.0, &edges, &series);
        let widths: Vec<(f64, f64)> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, width, .. } => Some((*x, *width)),
                _ => None,
            })
            .collect();
        // The first bin's first bar lies wholly before the axis; its second
        // is drawn whole. Every bar of the second bin is whole.
        let whole = 5.0 / 15.0 * 200.0;
        assert_eq!(widths.len(), 3, "{widths:?}");
        assert!(
            widths.iter().all(|w| (w.1 - whole).abs() < 1e-9),
            "{widths:?}"
        );
        assert!(widths.iter().any(|w| (w.0 - frame.left).abs() < 1e-9));
    }

    /// The inset is drawn when asked for even if no p-value is as small as
    /// its limit, as is common for corrected p-values; it says so.
    #[test]
    fn the_inset_is_drawn_without_small_p_values() {
        let p: Vec<f64> = (0..100).map(|i| 0.3 + 0.007 * i as f64).collect();
        let figure = p_value_histogram(&p, &PValueOptions::default());
        assert!(figure
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == Color::WHITE)));
        assert!(figure
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, .. }
            if text == "No corrected p-value \u{2264} 0.05")));
        let without = p_value_histogram(
            &p,
            &PValueOptions {
                inset: None,
                ..PValueOptions::default()
            },
        );
        assert!(!without
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, .. } if text.starts_with("No "))));
    }
}
