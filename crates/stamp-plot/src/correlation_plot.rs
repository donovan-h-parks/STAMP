//! A feature against a number known for each sample: one point per sample,
//! with the least-squares line through them.

use stamp_core::stats::correlation::FittedLine;
use stamp_core::CorrelationProfile;

use crate::axes::{
    group_color, legend, marker_legend, marker_styled, scale_label, x_axis, y_axis, Frame,
    LabelRotation, LegendPosition, Marker, AXES_COLOR, INCH,
};
use crate::axis::Ticks;
use crate::figure::{Color, Figure, HAlign, Stroke, TextStyle, VAlign};

use crate::multi_box::ValueAxis;

/// One sample.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub sample: String,
    /// The value of the metadata field.
    pub value: f64,
    /// Relative frequency of the feature (%).
    pub percent: f64,
    /// Index of the sample's group, if the samples are grouped.
    pub group: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub feature: String,
    /// Name of the metadata field.
    pub field: String,
    pub points: Vec<Point>,
    /// Names of the groups the points are colored by; empty for none.
    pub groups: Vec<String>,
    /// Color of each group; the default palette where missing.
    pub group_colors: Vec<Color>,
    /// Marker of each group, for a caller that gives the groups shapes of
    /// their own; by the group's place where missing.
    pub group_markers: Vec<Marker>,
    /// The correlation and its p-value, written on the plot.
    pub statistics: Option<String>,
    /// Name of the values on the vertical axis; `None` for the proportion
    /// of the feature, in percent.
    pub value_label: Option<String>,
}

impl Data {
    /// The samples of a profile for one feature, not grouped. `None` if
    /// the profile has no such feature.
    pub fn from_profile(profile: &CorrelationProfile, feature: &str) -> Option<Data> {
        let found = profile.profile.feature(feature)?;
        let percentages = profile.profile.percentages(found);
        Some(Data {
            feature: feature.to_string(),
            field: crate::axes::field_label(&profile.field),
            points: profile
                .profile
                .sample_names
                .iter()
                .zip(&profile.values)
                .zip(percentages)
                .map(|((sample, &value), percent)| Point {
                    sample: sample.clone(),
                    value,
                    percent,
                    group: None,
                })
                .collect(),
            groups: Vec::new(),
            group_colors: Vec::new(),
            group_markers: Vec::new(),
            statistics: None,
            value_label: None,
        })
    }

    fn color_of(&self, group: usize) -> Color {
        self.group_colors
            .get(group)
            .copied()
            .unwrap_or_else(|| group_color(group))
    }

    fn marker_of(&self, group: usize) -> Marker {
        self.group_markers
            .get(group)
            .copied()
            .unwrap_or_else(|| Marker::for_group(group))
    }
}

/// Appearance of the plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    /// Area of the markers, in square points.
    pub marker_size: f64,
    /// Draw the least-squares line through the points.
    pub show_line: bool,
    /// Write the correlation and its p-value on the plot.
    pub show_statistics: bool,
    /// Give each group its own marker shape as well as its color.
    pub unique_shapes: bool,
    pub legend: LegendPosition,
    /// Shorten the feature's name to this many characters.
    pub truncate_labels: Option<usize>,
    /// Shorten the group names (in the legend) to this many characters.
    pub truncate_names: Option<usize>,
    /// Write the number of samples drawn of each group after its name, as
    /// in "Greenland (7)".
    pub show_group_sizes: bool,
    /// Write the title (the feature's name) above the plot.
    pub show_title: bool,
    /// Size of the title (the feature's name), in points.
    pub title_font_size: f64,
    /// Size of the correlation and p-value written above the plot.
    pub note_font_size: f64,
    /// Opacity of the markers, from 0 to 1.
    pub opacity: f64,
    /// Shade the confidence band of the fitted line: where the line itself
    /// lies with the coverage `band_coverage` (0.95 for 95%).
    pub show_band: bool,
    pub band_coverage: f64,
    /// Logarithmic axes.
    pub log_x: bool,
    pub log_y: bool,
    /// Limits of the axes; `None` fits them to the samples. Samples
    /// outside the limits are not drawn.
    pub x_limits: Option<(f64, f64)>,
    pub y_limits: Option<(f64, f64)>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 6.0,
            marker_size: 30.0,
            show_line: true,
            show_statistics: true,
            unique_shapes: true,
            legend: LegendPosition::Best,
            truncate_labels: Some(50),
            truncate_names: Some(50),
            show_group_sizes: false,
            show_title: true,
            title_font_size: crate::axes::TITLE_SIZE,
            note_font_size: crate::axes::NOTE_SIZE,
            opacity: 1.0,
            show_band: false,
            band_coverage: 0.95,
            log_x: false,
            log_y: false,
            x_limits: None,
            y_limits: None,
        }
    }
}

/// Color of the points when the samples are not grouped.
const UNGROUPED: Color = Color::rgb(128, 177, 211);
/// Color of the fitted line.
const LINE: Color = Color::rgb(60, 60, 60);

pub fn plot(data: &Data, options: &Options) -> Figure {
    plot_points(data, options, false)
}

/// [`plot`] for points that each stand for a pair of samples (the Mantel
/// test plot): markers on top of one another are drawn as one, whose
/// tooltip says how many pairs it stands for. (Points that stand for one
/// sample are never merged, so that each can be selected and
/// highlighted.)
pub(crate) fn plot_pairs(data: &Data, options: &Options) -> Figure {
    plot_points(data, options, true)
}

fn plot_points(data: &Data, options: &Options, pairs: bool) -> Figure {
    crate::axes::fitted(|| plot_points_unfitted(data, options, pairs))
}

/// [`plot_points`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn plot_points_unfitted(data: &Data, options: &Options, pairs: bool) -> Figure {
    let points: Vec<&Point> = data
        .points
        .iter()
        .filter(|p| p.value.is_finite() && p.percent.is_finite())
        .collect();
    if points.is_empty() {
        return Figure::message("No samples have a number in this field");
    }
    let range = |values: &mut dyn Iterator<Item = f64>| {
        values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        })
    };
    let (x_low, x_high) = range(&mut points.iter().map(|p| p.value));
    let (_, y_high) = range(&mut points.iter().map(|p| p.percent));
    // A little room on either side, so that no point sits on the frame.
    let x_pad = if x_high > x_low {
        0.04 * (x_high - x_low)
    } else {
        0.5
    };
    // Linear axes fitted to the samples have a little room either side of
    // the values, and start at zero for the proportions.
    let chosen = crate::axis::usable_limits;
    let x_values = points.iter().map(|p| p.value);
    let x_axis_ = if options.log_x || chosen(options.x_limits).is_some() {
        ValueAxis::with_limits(x_values, options.log_x, options.x_limits)
    } else {
        Some(ValueAxis::from_ticks(&Ticks::covering(
            x_low - x_pad,
            x_high + x_pad,
        )))
    };
    let y_values = points.iter().map(|p| p.percent);
    let y_axis_ = if options.log_y || chosen(options.y_limits).is_some() {
        ValueAxis::with_limits(y_values, options.log_y, options.y_limits)
    } else {
        Some(ValueAxis::from_ticks(&Ticks::covering(
            0.0,
            if y_high > 0.0 { y_high * 1.05 } else { 1.0 },
        )))
    };
    let (Some(x_axis_), Some(y_axis_)) = (x_axis_, y_axis_) else {
        return Figure::message("No samples have a number in this field");
    };

    let statistics_shown = options.show_statistics && data.statistics.is_some();
    let statistics_line = if statistics_shown {
        options.note_font_size + 4.0
    } else {
        0.0
    };
    let title_line = if options.show_title {
        options.title_font_size + 4.0
    } else {
        0.0
    };
    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.2 * INCH;
    let frame = Frame {
        left: padding + y_axis_.room(true),
        // A line for the title, and one for the correlation beneath it,
        // each only if it is written.
        top: padding + title_line + statistics_line + 5.0,
        right: figure.width - padding,
        bottom: figure.height - padding - crate::axes::x_axis_room(),
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for a scatter plot");
    }
    let x_axis_ = x_axis_.fitted(frame.width());
    let (x, y) = (
        frame.x_scale(x_axis_.min, x_axis_.max),
        frame.y_scale(y_axis_.min, y_axis_.max),
    );

    // The band first, so that the points lie on top of it, and the line
    // after the points (`line_pieces`), so that it lies on top of them. It
    // is fitted to the values themselves, whatever the scales of the axes,
    // on which it is then a curve.
    let mut line_pieces: Vec<Vec<(f64, f64)>> = Vec::new();
    let xs: Vec<f64> = points.iter().map(|p| p.value).collect();
    let ys: Vec<f64> = points.iter().map(|p| p.percent).collect();
    let fitted = FittedLine::fit(&xs, &ys);
    if let (true, Some(line)) = (options.show_line, fitted) {
        // Across the values of the samples that are on the x axis.
        let (from, to) = (
            x_axis_.clamped(x_low).max(if x_axis_.log {
                x_axis_.ticks_min()
            } else {
                x_axis_.min
            }),
            x_axis_.clamped(x_high),
        );
        let straight = !x_axis_.log && !y_axis_.log;
        let steps = if straight { 1 } else { 80 };
        // Values of x along the line, and where they are drawn.
        let along: Vec<(f64, f64)> = (0..=steps)
            .map(|i| from + (to - from) * i as f64 / steps as f64)
            .map(|u| (if x_axis_.log { 10f64.powf(u) } else { u }, x.map(u)))
            .collect();
        // Neither the line nor its band crosses the break of a logarithmic
        // y axis into the zeros.
        let floor = y_axis_.break_at.unwrap_or(y_axis_.min);
        let height = |value: f64| {
            y.map(
                y_axis_
                    .coord_unclamped(value)
                    .clamp(floor.min(y_axis_.max), y_axis_.max),
            )
        };
        let above_break = Frame {
            bottom: y.map(floor),
            ..frame
        };
        if to > from {
            if options.show_band {
                // The band: its upper edge left to right, then its lower
                // edge back, kept inside the frame.
                let edges: Vec<(f64, f64, f64)> = along
                    .iter()
                    .filter_map(|&(value, px)| {
                        let (low, high) = line.confidence_interval(value, options.band_coverage)?;
                        Some((px, height(high), height(low)))
                    })
                    .collect();
                // A curved band needs more points than its ends.
                let edges = if straight && edges.len() == 2 {
                    (0..=60)
                        .filter_map(|i| {
                            let u = from + (to - from) * i as f64 / 60.0;
                            let (low, high) = line.confidence_interval(u, options.band_coverage)?;
                            Some((x.map(u), height(high), height(low)))
                        })
                        .collect()
                } else {
                    edges
                };
                if edges.len() >= 2 {
                    let mut outline: Vec<(f64, f64)> =
                        edges.iter().map(|&(px, top, _)| (px, top)).collect();
                    outline.extend(edges.iter().rev().map(|&(px, _, bottom)| (px, bottom)));
                    // An area, which is triangulated: a curved band is not
                    // star-shaped about its centre, as the screen
                    // painter's fill of a polygon assumes.
                    figure.area(vec![outline], LINE.with_opacity(0.15));
                }
            }
            // The line, in the pieces of it that are inside the frame.
            let mut piece: Vec<(f64, f64)> = Vec::new();
            for pair in along.windows(2) {
                let ends = crate::axes::clip_segment(
                    (
                        pair[0].1,
                        y.map(y_axis_.coord_unclamped(line.at(pair[0].0))),
                    ),
                    (
                        pair[1].1,
                        y.map(y_axis_.coord_unclamped(line.at(pair[1].0))),
                    ),
                    &above_break,
                );
                match ends {
                    Some([a, b]) => {
                        if piece.last() != Some(&a) {
                            if piece.len() >= 2 {
                                line_pieces.push(std::mem::take(&mut piece));
                            }
                            piece = vec![a];
                        }
                        piece.push(b);
                    }
                    None => {
                        if piece.len() >= 2 {
                            line_pieces.push(std::mem::take(&mut piece));
                        }
                        piece.clear();
                    }
                }
            }
            if piece.len() >= 2 {
                line_pieces.push(piece);
            }
        }
    }

    let radius = options.marker_size.max(0.0).sqrt() / 2.0;
    let edge = Stroke::solid(Color::BLACK.with_opacity(options.opacity), 0.75);
    let mut pair_markers: Vec<crate::merge::Dot> = Vec::new();
    for point in &points {
        if !(x_axis_.contains(point.value) && y_axis_.contains(point.percent)) {
            continue;
        }
        let (cx, cy) = (
            x.map(x_axis_.coord(point.value)),
            y.map(y_axis_.coord(point.percent)),
        );
        let (color, shape) = match point.group {
            Some(group) if options.unique_shapes => (data.color_of(group), data.marker_of(group)),
            Some(group) => (data.color_of(group), Marker::for_group(0)),
            None => (UNGROUPED, Marker::for_group(0)),
        };
        if pairs {
            // Pairs of samples are not grouped: every marker is a circle.
            pair_markers.push(crate::merge::Dot {
                x: cx,
                y: cy,
                radius,
                fill: Some(color.with_opacity(options.opacity)),
                edge: Some(edge),
                item: point.sample.clone(),
                tooltip: format!(
                    "{}\n\n{}: {:.4}\n{}: {:.4}",
                    point.sample,
                    data.field,
                    point.value,
                    data.value_label.as_deref().unwrap_or(&data.feature),
                    point.percent
                ),
                mergeable: true,
                margin: 1.0,
            });
            continue;
        }
        marker_styled(
            &mut figure,
            shape,
            cx,
            cy,
            options.marker_size,
            Some(color.with_opacity(options.opacity)),
            edge,
        );
        let group = point
            .group
            .and_then(|g| data.groups.get(g))
            .map(|name| format!("\nGroup: {name}"))
            .unwrap_or_default();
        figure.sample_region(
            cx - radius - 1.0,
            cy - radius - 1.0,
            2.0 * radius + 2.0,
            2.0 * radius + 2.0,
            &point.sample,
            match &data.value_label {
                None => format!(
                    "{}{group}\n\n{}: {}\n{}: {:.3}%",
                    point.sample, data.field, point.value, data.feature, point.percent
                ),
                Some(label) => format!(
                    "{}{group}\n\n{}: {:.4}\n{label}: {:.4}",
                    point.sample, data.field, point.value, point.percent
                ),
            },
        );
    }
    // Pairs on top of one another are drawn as one.
    crate::merge::draw(&mut figure, &pair_markers, "pairs of samples");
    for piece in &line_pieces {
        figure.line(piece, Stroke::solid(LINE, 1.5));
    }

    x_axis(
        &mut figure,
        &frame,
        &x_axis_.scaled(&x),
        Some(&scale_label(&data.field, x_axis_.log)),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &y_axis_.scaled(&y),
        Some(&scale_label(
            data.value_label.as_deref().unwrap_or("Proportions (%)"),
            y_axis_.log,
        )),
        AXES_COLOR,
    );
    x_axis_.draw_break(&mut figure, &frame, &x, true);
    y_axis_.draw_break(&mut figure, &frame, &y, false);
    // The title above the line of the correlation, so that the two never
    // overlap.
    if options.show_title {
        figure.text(
            (frame.left + frame.right) / 2.0,
            frame.top - 5.0 - statistics_line,
            crate::feature_plots::shorten(&data.feature, options.truncate_labels),
            TextStyle::new(options.title_font_size).align(HAlign::Center, VAlign::Baseline),
        );
    }
    if let (true, Some(statistics)) = (options.show_statistics, &data.statistics) {
        figure.text(
            frame.left,
            frame.top - 5.0,
            statistics.clone(),
            TextStyle::new(options.note_font_size).align(HAlign::Left, VAlign::Baseline),
        );
    }
    let used: Vec<usize> = {
        let mut groups: Vec<usize> = points.iter().filter_map(|p| p.group).collect();
        groups.sort_unstable();
        groups.dedup();
        groups
    };
    let entries: Vec<(String, Color)> = used
        .iter()
        .filter_map(|&g| {
            let size = points.iter().filter(|p| p.group == Some(g)).count();
            Some((
                crate::axes::group_label(
                    data.groups.get(g)?,
                    options.truncate_names,
                    options.show_group_sizes.then_some(size),
                ),
                data.color_of(g),
            ))
        })
        .collect();
    if options.unique_shapes {
        let markers: Vec<Marker> = used.iter().map(|&g| data.marker_of(g)).collect();
        marker_legend(
            &mut figure,
            &frame,
            &entries,
            &markers,
            options.marker_size,
            options.legend,
        );
    } else {
        legend(&mut figure, &frame, &entries, options.legend);
    }
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;

    fn data() -> Data {
        let point = |sample: &str, value: f64, percent: f64, group: usize| Point {
            sample: sample.to_string(),
            value,
            percent,
            group: Some(group),
        };
        Data {
            feature: "Bacteroides".to_string(),
            field: "Depth (m)".to_string(),
            points: vec![
                point("S1", 1.0, 10.0, 0),
                point("S2", 2.0, 14.0, 0),
                point("S3", 3.0, 13.0, 1),
                point("S4", 4.0, 19.0, 1),
                point("S5", 5.0, 22.0, 1),
            ],
            groups: vec!["Shallow".to_string(), "Deep".to_string()],
            group_colors: Vec::new(),
            group_markers: Vec::new(),
            statistics: Some("rho = 0.900, p = 0.037".to_string()),
            value_label: None,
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

    fn lines(figure: &Figure, color: Color) -> usize {
        figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Line { stroke, .. } if stroke.color == color))
            .count()
    }

    #[test]
    fn the_legend_shows_the_shape_of_each_group() {
        let key_of = |figure: &Figure, name: &str| {
            let at = figure
                .shapes
                .iter()
                .rposition(|s| matches!(s, Shape::Text { text, .. } if text == name))
                .unwrap();
            figure.shapes[at - 1].clone()
        };
        let with = |unique_shapes: bool| {
            plot(
                &data(),
                &Options {
                    unique_shapes,
                    legend: LegendPosition::UpperLeft,
                    ..Options::default()
                },
            )
        };
        let shaped = with(true);
        assert!(matches!(key_of(&shaped, "Shallow"), Shape::Circle { .. }));
        assert!(matches!(
            key_of(&shaped, "Deep"),
            Shape::Rect { width, height, .. } if width == height
        ));
        let swatches = with(false);
        assert!(matches!(
            key_of(&swatches, "Deep"),
            Shape::Rect { width, height, .. } if width > height
        ));
    }

    #[test]
    fn a_point_for_every_sample_and_a_line_through_them() {
        let figure = plot(&data(), &Options::default());
        assert_eq!(figure.regions.len(), 5);
        assert!(figure.regions[2].tooltip.contains("Group: Deep"));
        assert!(figure.regions[2].tooltip.contains("Depth (m): 3"));
        assert_eq!(figure.regions[2].item, "S3");
        assert_eq!(figure.regions[2].kind, crate::figure::ItemKind::Sample);
        let texts = texts(&figure);
        for expected in [
            "Bacteroides",
            "Depth (m)",
            "Proportions (%)",
            "rho = 0.900, p = 0.037",
            "Shallow",
            "Deep",
        ] {
            assert!(
                texts.contains(&expected.to_string()),
                "{expected}: {texts:?}"
            );
        }
        assert_eq!(lines(&figure, LINE), 1);

        let bare = plot(
            &data(),
            &Options {
                show_line: false,
                show_statistics: false,
                legend: LegendPosition::None,
                ..Options::default()
            },
        );
        assert_eq!(lines(&bare, LINE), 0);
        let texts = self::texts(&bare);
        assert!(!texts.iter().any(|t| t.starts_with("rho")));
        assert!(!texts.contains(&"Shallow".to_string()));
    }

    /// The fitted line is drawn on top of every point, of samples and of
    /// pairs of samples (the Mantel plot), and its band beneath them.
    #[test]
    fn the_line_lies_on_top_of_the_points() {
        let options = Options {
            show_band: true,
            unique_shapes: false,
            ..Options::default()
        };
        let mut pairs = data();
        for point in &mut pairs.points {
            point.group = None;
        }
        for figure in [plot(&data(), &options), plot_pairs(&pairs, &options)] {
            let at = |wanted: &dyn Fn(&Shape) -> bool| -> Vec<usize> {
                (0..figure.shapes.len())
                    .filter(|&i| wanted(&figure.shapes[i]))
                    .collect()
            };
            let circles = at(&|s| matches!(s, Shape::Circle { .. }));
            let line = at(&|s| matches!(s, Shape::Line { stroke, .. } if stroke.color == LINE));
            let band = at(&|s| matches!(s, Shape::Area { .. }));
            assert_eq!(circles.len(), 5);
            assert_eq!(line.len(), 1);
            assert_eq!(band.len(), 1);
            assert!(line[0] > *circles.last().unwrap(), "{line:?} {circles:?}");
            assert!(band[0] < circles[0], "{band:?} {circles:?}");
        }
    }

    /// The confidence band is a shaded area about the line, narrowest at
    /// the mean of the field; it is not drawn unless asked for.
    #[test]
    fn the_confidence_band_of_the_line() {
        let band = |figure: &Figure| -> Option<Vec<(f64, f64)>> {
            figure.shapes.iter().find_map(|s| match s {
                Shape::Area { rings, fill, .. } if fill.a < 255 => Some(rings[0].clone()),
                _ => None,
            })
        };
        assert!(band(&plot(&data(), &Options::default())).is_none());
        let shaded = Options {
            show_band: true,
            ..Options::default()
        };
        let figure = plot(&data(), &shaded);
        let outline = band(&figure).expect("a band");
        // Upper edge left to right, then the lower edge back.
        let half = outline.len() / 2;
        let width_at = |i: usize| outline[outline.len() - 1 - i].1 - outline[i].1;
        assert!(width_at(0) > width_at(half / 2) && width_at(half - 1) > width_at(half / 2));
        // The line lies inside it.
        assert_eq!(lines(&figure, LINE), 1);
        // A wider coverage is a wider band.
        let wide = Options {
            band_coverage: 0.99,
            ..shaded.clone()
        };
        let wider = band(&plot(&data(), &wide)).unwrap();
        assert!(wider[0].1 < outline[0].1);
        // Without the line there is no band.
        let no_line = Options {
            show_line: false,
            ..shaded
        };
        assert!(band(&plot(&data(), &no_line)).is_none());
    }

    #[test]
    fn logarithmic_axes_limits_and_opacity() {
        let log = Options {
            log_x: true,
            log_y: true,
            ..Options::default()
        };
        let figure = plot(&data(), &log);
        assert_eq!(figure.regions.len(), 5);
        let all = texts(&figure);
        for expected in [
            "Depth (m) (log scale)",
            "Proportions (%) (log scale)",
            "10",
            "100",
        ] {
            assert!(all.contains(&expected.to_string()), "{expected}: {all:?}");
        }
        // The line, fitted to the values, is a curve of many points.
        let curve = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line { points, stroke } if stroke.color == LINE => Some(points.len()),
                _ => None,
            })
            .unwrap();
        assert!(curve > 20);

        let limited = Options {
            x_limits: Some((0.0, 3.5)),
            y_limits: Some((12.0, 30.0)),
            ..Options::default()
        };
        let figure = plot(&data(), &limited);
        // S1 (10%) is below the y axis; S4 and S5 beyond the x axis.
        let drawn: Vec<&str> = figure.regions.iter().map(|r| r.item.as_str()).collect();
        assert_eq!(drawn, ["S2", "S3"]);
        assert!(texts(&figure).contains(&"30".to_string()));

        let faint = Options {
            opacity: 0.5,
            legend: LegendPosition::None,
            ..Options::default()
        };
        let figure = plot(&data(), &faint);
        let fills: Vec<u8> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { fill: Some(f), .. } | Shape::Rect { fill: Some(f), .. } => {
                    Some(f.a)
                }
                _ => None,
            })
            .collect();
        assert_eq!(fills, [128; 5]);
    }

    #[test]
    fn the_line_and_its_band_stop_at_the_break_before_the_zeros() {
        let mut zeros = data();
        for (point, y) in zeros.points.iter_mut().zip([0.0, 0.5, 2.0, 3.0, 4.0]) {
            point.percent = y;
        }
        let figure = plot(
            &zeros,
            &Options {
                log_y: true,
                show_line: true,
                show_band: true,
                ..Options::default()
            },
        );
        let break_y = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line { points, stroke }
                    if stroke.dash == Some((2.0, 2.0)) && points[0].1 == points[1].1 =>
                {
                    Some(points[0].1)
                }
                _ => None,
            })
            .expect("a break in the y axis");
        let mut drawn = 0;
        for shape in &figure.shapes {
            let points: Vec<(f64, f64)> = match shape {
                Shape::Line { points, stroke } if stroke.color == LINE => points.clone(),
                Shape::Area { rings, .. } => rings.iter().flatten().copied().collect(),
                _ => continue,
            };
            drawn += 1;
            for (_, y) in points {
                assert!(y <= break_y + 1e-9, "{y} below the break at {break_y}");
            }
        }
        assert!(drawn >= 2);
    }

    #[test]
    fn degenerate_data() {
        // Without groups there is no legend; a constant field has no line.
        let mut flat = data();
        for point in &mut flat.points {
            point.group = None;
            point.value = 2.0;
        }
        flat.groups.clear();
        let figure = plot(&flat, &Options::default());
        assert_eq!(figure.regions.len(), 5);
        assert_eq!(lines(&figure, LINE), 0);
        assert!(!texts(&figure).contains(&"Shallow".to_string()));

        let mut none = data();
        none.points.clear();
        assert!(plot(&none, &Options::default()).regions.is_empty());
        let tiny = plot(
            &data(),
            &Options {
                width: 0.5,
                height: 0.5,
                ..Options::default()
            },
        );
        assert!(tiny.regions.is_empty());
    }

    #[test]
    fn the_legend_can_give_the_sizes_of_the_groups() {
        let written = |show_group_sizes| {
            texts(&plot(
                &data(),
                &Options {
                    legend: LegendPosition::Right,
                    show_group_sizes,
                    ..Options::default()
                },
            ))
        };
        let plain = written(false);
        assert!(plain.contains(&"Shallow".to_string()), "{plain:?}");
        let sized = written(true);
        assert!(sized.contains(&"Shallow (2)".to_string()), "{sized:?}");
        assert!(sized.contains(&"Deep (3)".to_string()), "{sized:?}");
    }

    /// The title and the line of the correlation are each written only if
    /// asked for, and the plot takes the room of what is left out.
    #[test]
    fn the_title_and_the_correlation_can_be_left_out() {
        const TITLE: &str = "Bacteroides";
        const STATISTICS: &str = "rho = 0.900, p = 0.037";
        let drawn = |show_title, show_statistics| {
            plot(
                &data(),
                &Options {
                    show_title,
                    show_statistics,
                    ..Options::default()
                },
            )
        };
        // The top of the highest point: the plot reaches higher when there
        // is less above it.
        let top = |figure: &Figure| {
            figure
                .regions
                .iter()
                .map(|r| r.y)
                .fold(f64::INFINITY, f64::min)
        };
        let both = drawn(true, true);
        assert!(Options::default().show_title && Options::default().show_statistics);
        for (show_title, show_statistics) in [(true, false), (false, true), (false, false)] {
            let figure = drawn(show_title, show_statistics);
            let texts = texts(&figure);
            assert_eq!(texts.contains(&TITLE.to_string()), show_title, "{texts:?}");
            assert_eq!(
                texts.contains(&STATISTICS.to_string()),
                show_statistics,
                "{texts:?}"
            );
            // The axes, the legend and the points are as they were.
            for kept in ["Depth (m)", "Proportions (%)", "Shallow", "Deep"] {
                assert!(texts.contains(&kept.to_string()), "{kept}: {texts:?}");
            }
            assert_eq!(figure.regions.len(), both.regions.len());
            assert!(top(&figure) < top(&both) - 1.0);
            assert_eq!(
                (figure.width, figure.height),
                (both.width, both.height),
                "the figure keeps its size"
            );
        }
        // Without the title the plot is higher than without the smaller
        // line of the correlation, and highest without either.
        let (no_title, no_statistics, neither) =
            (drawn(false, true), drawn(true, false), drawn(false, false));
        assert!(top(&no_title) < top(&no_statistics));
        assert!(top(&neither) < top(&no_title));
        // What is written keeps its place above the plot.
        for figure in [&no_title, &no_statistics] {
            for shape in &figure.shapes {
                if let Shape::Text { y, text, .. } = shape {
                    if text == TITLE || text == STATISTICS {
                        assert!(*y > 0.0 && *y < top(figure), "{text} at {y}");
                    }
                }
            }
        }
    }
}
