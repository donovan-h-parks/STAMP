//! Markers drawn on top of one another, drawn as one.
//!
//! A plot of every feature of a large profile draws most markers on top of
//! others: features with the same values, or values too close to tell
//! apart, land on the same spot (tens of thousands of OTUs absent from
//! both samples compared all lie at one point). Markers whose centres lie
//! within [`MERGE_DISTANCE`] of the first marker of a group, and that are
//! drawn alike, are drawn as one marker, with one area pointed at whose
//! tooltip says how many it stands for. No marker moves by more than half
//! a point, and a merged marker is as opaque as the stack it replaces, so
//! the picture is the same; the figure holds far fewer shapes, on screen
//! and in every format it is saved in.

use std::collections::HashMap;

use crate::figure::{Color, Figure, Stroke};

/// How close, in points, the centre of a marker must be to the first
/// marker of a group to join it.
pub const MERGE_DISTANCE: f64 = 0.5;

/// Names of the other members listed in the tooltip of a merged marker.
const NAMES_LISTED: usize = 5;

/// One circular marker of a plot, with the area pointed at around it.
#[derive(Debug, Clone, PartialEq)]
pub struct Dot {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub fill: Option<Color>,
    pub edge: Option<Stroke>,
    /// What it stands for (a feature, a pair of samples), as the region's
    /// item.
    pub item: String,
    pub tooltip: String,
    /// Whether it may be drawn as one with others; highlighted features
    /// keep their own marker.
    pub mergeable: bool,
    /// How far the area pointed at reaches beyond the circle.
    pub margin: f64,
}

impl Dot {
    fn alike(&self, other: &Dot) -> bool {
        self.radius == other.radius && self.fill == other.fill && self.edge == other.edge
    }
}

/// The markers in groups, each drawn as one: the indices of its members in
/// the order given (drawing order), the groups in the order of their first
/// member. A marker joins the earliest group whose first marker is drawn
/// alike and lies within [`MERGE_DISTANCE`] of it.
pub fn groups(markers: &[Dot]) -> Vec<Vec<usize>> {
    let cell = |x: f64, y: f64| {
        (
            (x / MERGE_DISTANCE).floor() as i64,
            (y / MERGE_DISTANCE).floor() as i64,
        )
    };
    let mut groups: Vec<Vec<usize>> = Vec::new();
    // The groups whose first marker lies in each cell.
    let mut first_in: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, marker) in markers.iter().enumerate() {
        let finite = marker.x.is_finite() && marker.y.is_finite();
        let mut joined = None;
        if marker.mergeable && finite {
            let (cx, cy) = cell(marker.x, marker.y);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let Some(candidates) = first_in.get(&(cx + dx, cy + dy)) else {
                        continue;
                    };
                    for &group in candidates {
                        let first = &markers[groups[group][0]];
                        let close =
                            (first.x - marker.x).hypot(first.y - marker.y) <= MERGE_DISTANCE;
                        if close && first.alike(marker) && joined.is_none_or(|j| group < j) {
                            joined = Some(group);
                        }
                    }
                }
            }
        }
        match joined {
            Some(group) => groups[group].push(index),
            None => {
                if marker.mergeable && finite {
                    first_in
                        .entry(cell(marker.x, marker.y))
                        .or_default()
                        .push(groups.len());
                }
                groups.push(vec![index]);
            }
        }
    }
    groups
}

/// Draw the markers, those on top of one another as one ([`groups`]), each
/// with its area pointed at. Returns the circles drawn, (x, y, radius),
/// which names beside points keep clear of.
pub fn draw(figure: &mut Figure, markers: &[Dot], noun: &str) -> Vec<(f64, f64, f64)> {
    let mut drawn = Vec::new();
    for group in groups(markers) {
        let first = &markers[group[0]];
        let count = group.len();
        let fill = first.fill.map(|c| stacked(c, count));
        let edge = first.edge.map(|s| Stroke {
            color: stacked(s.color, count),
            ..s
        });
        figure.circle(first.x, first.y, first.radius, fill, edge);
        drawn.push((first.x, first.y, first.radius));
        let reach = first.radius + first.margin;
        let tooltip = if count == 1 {
            first.tooltip.clone()
        } else {
            merged_tooltip(&group, markers, noun)
        };
        figure.region(
            first.x - reach,
            first.y - reach,
            2.0 * reach,
            2.0 * reach,
            &first.item,
            tooltip,
        );
    }
    drawn
}

/// A colour as opaque as `count` layers of it: the opacity of one marker
/// standing for that many drawn on top of one another.
fn stacked(color: Color, count: usize) -> Color {
    if count <= 1 || color.a == 255 {
        return color;
    }
    let clear = 1.0 - f64::from(color.a) / 255.0;
    let exponent = i32::try_from(count).unwrap_or(i32::MAX);
    color.with_opacity(1.0 - clear.powi(exponent))
}

/// Tooltip of a marker that stands for several: how many, the tooltip of
/// the first, and the names of a few others.
fn merged_tooltip(group: &[usize], markers: &[Dot], noun: &str) -> String {
    let first = &markers[group[0]];
    let mut text = format!(
        "{} {noun} at this point\n\n{}\n\nAlso here:",
        count_text(group.len()),
        first.tooltip
    );
    for &other in group.iter().skip(1).take(NAMES_LISTED) {
        text.push('\n');
        text.push_str(&markers[other].item);
    }
    let rest = group.len() - 1 - (group.len() - 1).min(NAMES_LISTED);
    if rest > 0 {
        text.push_str(&format!("\nand {} more", count_text(rest)));
    }
    text
}

/// A count written with a comma between thousands: 46,278.
pub fn count_text(count: usize) -> String {
    let digits = count.to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// A straight line from one point to another.
pub type Segment = ((f64, f64), (f64, f64));

/// Line segments drawn on top of one another, kept once: the indices of
/// the segments to draw, in the order given. A segment is left out when
/// both its ends lie within [`MERGE_DISTANCE`] of those of one kept.
pub fn distinct_segments(segments: &[Segment]) -> Vec<usize> {
    let cell = |(x, y): (f64, f64)| {
        (
            (x / MERGE_DISTANCE).floor() as i64,
            (y / MERGE_DISTANCE).floor() as i64,
        )
    };
    let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1) <= MERGE_DISTANCE;
    let mut kept: Vec<usize> = Vec::new();
    let mut kept_in: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, &(start, end)) in segments.iter().enumerate() {
        let finite = [start.0, start.1, end.0, end.1]
            .iter()
            .all(|v| v.is_finite());
        if finite {
            let (cx, cy) = cell(start);
            let covered = (-1..=1).any(|dx| {
                (-1..=1).any(|dy| {
                    kept_in.get(&(cx + dx, cy + dy)).is_some_and(|others| {
                        others.iter().any(|&k| {
                            let (s, e) = segments[k];
                            near(s, start) && near(e, end)
                        })
                    })
                })
            });
            if covered {
                continue;
            }
            kept_in.entry((cx, cy)).or_default().push(index);
        }
        kept.push(index);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;

    fn marker(x: f64, y: f64, item: &str) -> Dot {
        Dot {
            x,
            y,
            radius: 2.0,
            fill: Some(Color::rgb(200, 0, 0).with_opacity(0.5)),
            edge: Some(Stroke::solid(Color::BLACK, 0.5)),
            item: item.to_string(),
            tooltip: format!("{item}\n\nValue: {x}"),
            mergeable: true,
            margin: 1.0,
        }
    }

    #[test]
    fn markers_within_half_a_point_are_drawn_as_one() {
        let markers = vec![
            marker(10.0, 10.0, "a"),
            marker(10.3, 10.3, "b"),
            // Just over half a point from "a" (0.51 along x).
            marker(10.51, 10.0, "c"),
            marker(30.0, 30.0, "d"),
        ];
        assert_eq!(groups(&markers), vec![vec![0, 1], vec![2], vec![3]]);
    }

    #[test]
    fn only_markers_drawn_alike_and_mergeable_are_merged() {
        let mut other_colour = marker(10.0, 10.0, "b");
        other_colour.fill = Some(Color::rgb(0, 0, 200));
        let mut highlighted = marker(10.0, 10.0, "c");
        highlighted.mergeable = false;
        let mut larger = marker(10.0, 10.0, "d");
        larger.radius = 3.0;
        let markers = vec![
            marker(10.0, 10.0, "a"),
            other_colour,
            highlighted,
            larger,
            marker(10.0, 10.0, "e"),
        ];
        assert_eq!(
            groups(&markers),
            vec![vec![0, 4], vec![1], vec![2], vec![3]]
        );
        // A marker that may not be merged does not take others either.
        let markers = vec![highlighted_at(5.0), marker(5.0, 5.0, "x")];
        assert_eq!(groups(&markers), vec![vec![0], vec![1]]);
    }

    fn highlighted_at(at: f64) -> Dot {
        Dot {
            mergeable: false,
            ..marker(at, at, "h")
        }
    }

    #[test]
    fn merged_marker_is_as_opaque_as_the_stack_and_says_how_many() {
        let markers: Vec<Dot> = (0..8)
            .map(|i| marker(10.0, 10.0, &format!("f{i}")))
            .chain([marker(50.0, 50.0, "alone")])
            .collect();
        let mut figure = Figure::new(100.0, 100.0);
        let drawn = draw(&mut figure, &markers, "features");
        assert_eq!(drawn.len(), 2);
        let circles: Vec<&Shape> = figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Circle { .. }))
            .collect();
        assert_eq!(circles.len(), 2);
        // Eight layers at half opacity: 1 - 0.5^8 of the colour.
        let Shape::Circle {
            fill: Some(fill), ..
        } = circles[0]
        else {
            panic!("{circles:?}");
        };
        let one = f64::from(Color::rgb(200, 0, 0).with_opacity(0.5).a) / 255.0;
        let expected = 1.0 - (1.0 - one).powi(8);
        assert!(
            (f64::from(fill.a) / 255.0 - expected).abs() < 1.0 / 255.0,
            "{fill:?}"
        );
        assert_eq!(figure.regions.len(), 2);
        let merged = &figure.regions[0];
        assert_eq!(merged.item, "f0");
        assert!(merged
            .tooltip
            .starts_with("8 features at this point\n\nf0\n\nValue: 10"));
        assert!(merged
            .tooltip
            .contains("Also here:\nf1\nf2\nf3\nf4\nf5\nand 2 more"));
        // A marker alone keeps its own tooltip.
        assert_eq!(figure.regions[1].tooltip, "alone\n\nValue: 50");
        assert_eq!(figure.regions[1].x, 50.0 - 3.0);
    }

    #[test]
    fn counts_are_written_with_commas() {
        assert_eq!(count_text(7), "7");
        assert_eq!(count_text(999), "999");
        assert_eq!(count_text(1000), "1,000");
        assert_eq!(count_text(46278), "46,278");
        assert_eq!(count_text(1_234_567), "1,234,567");
    }

    #[test]
    fn segments_on_top_of_one_another_are_kept_once() {
        let segments = vec![
            ((0.0, 0.0), (10.0, 0.0)),
            ((0.2, 0.1), (10.1, 0.2)),
            // Same start, other end.
            ((0.0, 0.0), (12.0, 0.0)),
            ((0.0, 0.0), (10.0, 0.0)),
        ];
        assert_eq!(distinct_segments(&segments), vec![0, 2]);
    }
}
