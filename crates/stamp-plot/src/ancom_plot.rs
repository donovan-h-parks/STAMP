//! ANCOM plot: for every feature, how many of its log ratios with the other
//! features differ between groups (W) against how much it differs on the
//! centred log-ratio scale.

use stamp_core::stats::ancom::AncomResult;

use crate::axes::{
    legend, point_labels_avoiding, scaled_ticks, x_axis, y_axis, y_axis_width, Frame,
    LabelRotation, LegendPosition, PointLabel, AXES_COLOR, HIGHLIGHT_LABEL_COLOR, INCH,
    POINT_LABEL_COLOR,
};
use crate::axis::Ticks;
use crate::figure::{Color, Figure, HAlign, Stroke, VAlign};
use crate::merge::Dot;

/// Appearance of the plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    /// Area of the markers, in square points.
    pub marker_size: f64,
    pub legend: LegendPosition,
    /// Size of the summary written above the plot, in points.
    pub note_font_size: f64,
    /// Features outlined in red.
    pub highlighted: Vec<String>,
    /// Opacity of the markers, from 0 to 1.
    pub opacity: f64,
    /// Draw the dashed line at the W above which features are called
    /// different.
    pub show_cutoff: bool,
    /// Name highlighted features beside their points.
    pub label_highlighted: bool,
    /// Name this many of the features called different, those with the
    /// largest W first.
    pub label_top: usize,
    /// Size of the names, in points, and the length they are shortened to.
    pub label_font_size: f64,
    pub truncate_labels: Option<usize>,
    /// Write names beside the points at all: cleared, neither the
    /// highlighted features nor the top ones are named.
    pub show_labels: bool,
    /// Write the summary of the test above the plot.
    pub show_notes: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 6.0,
            marker_size: 20.0,
            legend: LegendPosition::Best,
            note_font_size: crate::axes::NOTE_SIZE,
            highlighted: Vec::new(),
            opacity: 1.0,
            show_cutoff: true,
            label_highlighted: true,
            label_top: 0,
            label_font_size: crate::axes::NOTE_SIZE,
            show_labels: true,
            show_notes: true,
            truncate_labels: Some(40),
        }
    }
}

/// Color of features called different, and of the rest.
const DIFFERENT: Color = Color::rgb(215, 95, 75);
const SAME: Color = Color::rgb(200, 200, 200);

/// The plot of an ANCOM result of `features` (those given to ANCOM, of
/// which it tested some), comparing `groups`.
pub fn plot(
    result: &AncomResult,
    features: &[String],
    groups: &[String],
    options: &Options,
) -> Figure {
    crate::axes::fitted(|| plot_unfitted(result, features, groups, options))
}

/// [`plot`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn plot_unfitted(
    result: &AncomResult,
    features: &[String],
    groups: &[String],
    options: &Options,
) -> Figure {
    if result.rows.is_empty()
        || result.features != features.len()
        || result.rows.iter().any(|r| r.feature >= features.len())
    {
        return Figure::message("No features to show");
    }
    // The features tested, of which W counts the others.
    let tested = result.rows.len();
    let name = |i: usize| &features[result.rows[i].feature];
    let effect_name = AncomResult::effect_name(groups.len());
    let (low, high) = result
        .rows
        .iter()
        .map(|r| r.clr_effect)
        .filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
    if !low.is_finite() {
        return Figure::message("No features to show");
    }
    let x_ticks = if groups.len() == 2 {
        // Symmetric about no difference.
        let reach = low.abs().max(high.abs()).max(1e-6) * 1.08;
        Ticks::covering(-reach, reach)
    } else {
        Ticks::covering(0.0, high.max(1e-6) * 1.05)
    };
    let most = tested.saturating_sub(1).max(1) as f64;
    let y_ticks = Ticks::covering(0.0, most);

    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.2 * INCH;
    let frame = Frame {
        left: padding + y_axis_width(&y_ticks, true),
        // The summary's line, unless it is left out.
        top: padding + if options.show_notes { 0.25 * INCH } else { 0.0 },
        right: figure.width - padding,
        bottom: figure.height - padding - crate::axes::x_axis_room(),
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for an ANCOM plot");
    }
    let (x, y) = (
        frame.x_scale(x_ticks.min, x_ticks.max),
        frame.y_scale(y_ticks.min, y_ticks.max),
    );
    let dashed = Stroke::dashed(AXES_COLOR, 1.0, 5.0, 4.0);
    if let (true, Some(cutoff)) = (options.show_cutoff, result.cutoff) {
        let at = y.map(cutoff);
        figure.line(&[(frame.left, at), (frame.right, at)], dashed);
    }
    if groups.len() == 2 {
        let at = x.map(0.0);
        figure.line(&[(at, frame.top), (at, frame.bottom)], dashed);
    }

    let radius = options.marker_size.max(0.0).sqrt() / 2.0;
    // Features called different are drawn last, on top.
    let mut order: Vec<usize> = (0..tested).collect();
    order.sort_by_key(|&i| result.rows[i].reject);
    // The features called different with the largest W, which are named:
    // the larger difference first among equal ones.
    let mut top: Vec<usize> = (0..tested)
        .filter(|&i| result.rows[i].reject && result.rows[i].clr_effect.is_finite())
        .collect();
    top.sort_by(|&a, &b| {
        let (a, b) = (&result.rows[a], &result.rows[b]);
        b.w.cmp(&a.w)
            .then(b.clr_effect.abs().total_cmp(&a.clr_effect.abs()))
    });
    top.truncate(if options.show_labels {
        options.label_top
    } else {
        0
    });
    let mut labels: Vec<PointLabel> = Vec::new();
    let mut markers: Vec<Dot> = Vec::with_capacity(order.len());
    for i in order {
        let row = &result.rows[i];
        if !row.clr_effect.is_finite() {
            continue;
        }
        let (cx, cy) = (x.map(row.clr_effect), y.map(row.w as f64));
        let highlighted = options.highlighted.contains(name(i));
        let color = if row.reject { DIFFERENT } else { SAME };
        let (fill, edge) = if highlighted {
            (color, Stroke::solid(Color::RED, 2.0))
        } else {
            (
                color.with_opacity(options.opacity),
                Stroke::solid(Color::BLACK.with_opacity(options.opacity), 0.5),
            )
        };
        let named_as_highlighted = highlighted && options.label_highlighted && options.show_labels;
        if named_as_highlighted || top.contains(&i) {
            labels.push(PointLabel {
                x: cx,
                y: cy,
                radius,
                text: crate::feature_plots::shorten(name(i), options.truncate_labels),
                color: if named_as_highlighted {
                    HIGHLIGHT_LABEL_COLOR
                } else {
                    POINT_LABEL_COLOR
                },
                // The largest W first.
                priority: -(row.w as f64),
            });
        }
        markers.push(Dot {
            x: cx,
            y: cy,
            radius,
            fill: Some(fill),
            edge: Some(edge),
            item: name(i).clone(),
            tooltip: format!(
                "{}\n\nW: {} of {}\n{effect_name}: {:.3}\nDifferent: {}",
                name(i),
                row.w,
                tested - 1,
                row.clr_effect,
                if row.reject { "yes" } else { "no" }
            ),
            mergeable: !highlighted,
            margin: 1.0,
        });
    }
    // Markers on top of one another are drawn as one.
    let drawn = crate::merge::draw(&mut figure, &markers, "features");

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
        Some(effect_name),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&y_ticks, &y),
        Some("W"),
        AXES_COLOR,
    );
    let mut summary = format!(
        "ANCOM ({}, alpha = {}): {} of {} features differ",
        result.test.name(),
        result.alpha,
        result.rejected(),
        tested
    );
    if result.left_out() > 0 {
        summary.push_str(&format!(
            "; {} in fewer than {}% of samples not tested",
            result.left_out(),
            (result.min_prevalence * 1e8).round() / 1e6
        ));
    }
    if options.show_notes {
        figure.text(
            frame.left,
            frame.top - 5.0,
            summary,
            crate::figure::TextStyle::new(options.note_font_size)
                .align(HAlign::Left, VAlign::Baseline),
        );
    }
    let mut entries = vec![("Different".to_string(), DIFFERENT)];
    entries.push(("Not different".to_string(), SAME));
    legend(&mut figure, &frame, &entries, options.legend);
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;
    use stamp_core::stats::ancom::{ancom, Detection};
    use stamp_core::stats::multi_group::MultiGroupTest;

    #[test]
    fn a_point_for_every_feature() {
        let samples: Vec<Vec<f64>> = vec![
            vec![10.0, 20.0, 30.0, 40.0],
            vec![12.0, 22.0, 28.0, 38.0],
            vec![11.0, 19.0, 31.0, 42.0],
            vec![90.0, 21.0, 29.0, 41.0],
            vec![95.0, 18.0, 32.0, 39.0],
            vec![88.0, 23.0, 27.0, 40.0],
        ];
        let result = ancom(
            &samples,
            &[0, 0, 0, 1, 1, 1],
            MultiGroupTest::Anova,
            0.05,
            Detection::Empirical,
            0.0,
        )
        .unwrap();
        let features: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        let groups = vec!["A".to_string(), "B".to_string()];
        let figure = plot(&result, &features, &groups, &Options::default());
        assert_eq!(figure.regions.len(), 4);
        assert_eq!(figure.regions.iter().filter(|r| r.item == "a").count(), 1);
        let texts: Vec<String> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"W".to_string()));
        assert!(texts.contains(&"Difference in mean CLR".to_string()));
        assert!(
            texts
                .iter()
                .any(|t| t.starts_with("ANCOM (ANOVA, alpha = 0.05): ")),
            "{texts:?}"
        );
        assert!(plot(&result, &features[..2], &groups, &Options::default())
            .regions
            .is_empty());

        // The line of the W threshold can be left out.
        let dashed = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Line { stroke, .. } if stroke.dash.is_some()))
                .count()
        };
        let cutoff = usize::from(result.cutoff.is_some());
        assert_eq!(dashed(&figure), 1 + cutoff);
        let without = Options {
            show_cutoff: false,
            ..Options::default()
        };
        assert_eq!(dashed(&plot(&result, &features, &groups, &without)), 1);

        // Features called different, and highlighted ones, can be named.
        let names = |options: &Options| -> Vec<String> {
            plot(&result, &features, &groups, options)
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text { text, .. } if features.contains(text) => Some(text.clone()),
                    _ => None,
                })
                .collect()
        };
        assert!(names(&Options::default()).is_empty());
        let different: Vec<String> = features
            .iter()
            .zip(&result.rows)
            .filter(|(_, row)| row.reject)
            .map(|(name, _)| name.clone())
            .collect();
        let top = Options {
            label_top: 10,
            ..Options::default()
        };
        let mut named = names(&top);
        named.sort();
        assert_eq!(named, different);
        let highlighted = Options {
            highlighted: vec!["c".to_string()],
            opacity: 0.5,
            ..Options::default()
        };
        assert_eq!(names(&highlighted), ["c"]);
        // See-through markers, but for the highlighted feature.
        let alphas: Vec<u8> = plot(&result, &features, &groups, &highlighted)
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { fill: Some(f), .. } => Some(f.a),
                _ => None,
            })
            .collect();
        assert_eq!(alphas.iter().filter(|&&a| a == 128).count(), 3);
        assert_eq!(alphas.iter().filter(|&&a| a == 255).count(), 1);
    }
}
