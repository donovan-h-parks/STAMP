//! The sample dendrogram: the samples clustered by the community distance
//! between them (Bray-Curtis, Jaccard, Aitchison or Euclidean, as the
//! community analysis measures it), drawn as a tree whose leaves are the
//! samples, coloured by group. Samples that join low in the tree are alike;
//! groups whose samples sit together in it differ from one another.

use stamp_core::stats::cluster::{cluster_distances, Dendrogram, Linkage};
use stamp_core::stats::diversity::{Distance, DistanceMatrix};

use crate::axes::{
    fonts, legend, line_height, scaled_ticks, title, x_axis, x_axis_room, y_axis, y_axis_width,
    Frame, LabelRotation, LegendPosition, AXES_COLOR, INCH, NOTE_SIZE, POINT_LABEL_COLOR,
};
use crate::axis::{LinearScale, Ticks};
use crate::community_plots::Community;
use crate::figure::{Color, Figure, HAlign, Stroke, TextStyle, VAlign};
use crate::text;

/// Appearance of the plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    /// How the distance between two clusters of samples is measured.
    pub linkage: Linkage,
    /// The samples listed down the right, the tree growing from the left;
    /// otherwise along the bottom, the tree growing upwards.
    pub horizontal: bool,
    /// Branches whose samples are all of one group drawn in its colour.
    pub color_branches: bool,
    /// The names of the samples beside the leaves. They are left out when
    /// the leaves are too close together for them.
    pub show_labels: bool,
    /// Largest size of the names of the samples, in points; smaller when
    /// the leaves are close together.
    pub label_size: f64,
    pub line_width: f64,
    pub legend: LegendPosition,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 7.0,
            linkage: Linkage::Average,
            horizontal: true,
            color_branches: true,
            show_labels: true,
            label_size: 8.0,
            line_width: 0.75,
            legend: LegendPosition::Best,
        }
    }
}

/// Names smaller than this are not written.
const SMALLEST_LABEL: f64 = 3.0;
/// Width of the strip of group colours beside the leaves, in points.
const STRIP: f64 = 6.0;
/// Space between the leaves and the strip, and the strip and the names.
const GAP: f64 = 3.0;
/// Colour of branches that join samples of different groups.
const MIXED: Color = Color::BLACK;

/// The dendrogram of a community's samples from the distances between them
/// (as a [`crate::community_plots::CommunityRun`] finds them). Only the
/// samples, groups and rarefying depth of the community's table are used.
pub fn draw_dendrogram(
    community: &Community,
    distance: Distance,
    matrix: &DistanceMatrix,
    options: &Options,
) -> Figure {
    let n = community.samples.len();
    if matrix.size() != n || n < 2 {
        return Figure::message("A dendrogram needs at least two samples");
    }
    let Some(tree) = cluster_distances(matrix, options.linkage) else {
        return Figure::message("The distances between the samples could not be clustered");
    };
    plot_tree(community, distance, &tree, options)
}

/// The group of each sample, if it is one of the community's groups.
fn group_of(community: &Community, sample: usize) -> Option<usize> {
    community
        .sample_groups
        .get(sample)
        .copied()
        .filter(|&g| g < community.groups.len())
}

fn plot_tree(
    community: &Community,
    distance: Distance,
    tree: &Dendrogram,
    options: &Options,
) -> Figure {
    let n = community.samples.len();
    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.2 * INCH;
    // The groups the samples are in; with only one, colour tells nothing.
    let mut used: Vec<usize> = (0..n).filter_map(|s| group_of(community, s)).collect();
    used.sort_unstable();
    used.dedup();
    let colored = used.len() >= 2;
    let color_of = |sample: usize| match group_of(community, sample) {
        Some(group) if colored => community.group_color(group),
        _ => Color::grey(0.6),
    };

    let mut note = format!("{} linkage", options.linkage.name());
    if let Some(depth) = community.depth_note() {
        note.push_str(&format!(". {depth}"));
    }
    let top = padding + line_height(NOTE_SIZE) + 4.0;
    let ticks = Ticks::covering(0.0, tree.max_height().max(f64::MIN_POSITIVE));
    let axis_label = format!("{} distance", distance.name());

    // How far apart the leaves are, and so how large their names can be,
    // depends on the room the names leave; the names' room on their size.
    // The size is found for the room that names of the largest size need,
    // which is never too little.
    let along = if options.horizontal {
        figure.height - top - padding - x_axis_room()
    } else {
        figure.height - top - padding
    };
    let spacing = along / n as f64;
    let size = if options.show_labels {
        options.label_size.min(spacing * 0.9)
    } else {
        0.0
    };
    let labels = size >= SMALLEST_LABEL;
    if options.show_labels && !labels {
        note.push_str(". Too many samples to name in a figure of this size");
    }
    let widest = if labels {
        community
            .samples
            .iter()
            .map(|s| text::width(s, size))
            .fold(0.0, f64::max)
    } else {
        0.0
    };
    let beside = GAP + STRIP + if labels { GAP + widest } else { 0.0 };

    let frame = if options.horizontal {
        Frame {
            left: padding,
            top,
            right: figure.width - padding - beside,
            bottom: figure.height - padding - x_axis_room(),
        }
    } else {
        Frame {
            left: padding + y_axis_width(&ticks, true),
            top,
            right: figure.width - padding,
            bottom: figure.height - padding - beside,
        }
    };
    if frame.width() < INCH || frame.height() < INCH {
        return Figure::message("The figure is too small for the dendrogram");
    }
    // Leaves at the middle of equal shares of the frame, in the tree's order.
    let (start, length) = if options.horizontal {
        (frame.top, frame.height())
    } else {
        (frame.left, frame.width())
    };
    let step = length / n as f64;
    let leaf = |position: usize| start + (position as f64 + 0.5) * step;
    let scale = if options.horizontal {
        LinearScale::new(ticks.min, ticks.max, frame.right, frame.left)
    } else {
        frame.y_scale(ticks.min, ticks.max)
    };
    let place = |along: f64, height: f64| {
        if options.horizontal {
            (scale.map(height), along)
        } else {
            (along, scale.map(height))
        }
    };

    // The branches, each cluster in the colour of its group if all its
    // samples are of one.
    let mut position = vec![0usize; n];
    for (p, &sample) in tree.order.iter().enumerate() {
        position[sample] = p;
    }
    let mut middle: Vec<f64> = (0..n).map(|s| leaf(position[s])).collect();
    let mut height: Vec<f64> = vec![0.0; n];
    let mut group: Vec<Option<usize>> = (0..n).map(|s| group_of(community, s)).collect();
    for merge in &tree.merges {
        let (l, r) = (merge.left, merge.right);
        let joined = match (group[l], group[r]) {
            (Some(a), Some(b)) if a == b => Some(a),
            _ => None,
        };
        let stroke = |cluster: Option<usize>| {
            let color = match cluster {
                Some(g) if colored && options.color_branches => community.group_color(g),
                _ => MIXED,
            };
            Stroke::solid(color, options.line_width)
        };
        // Each child's stem in its own colour, the bar joining them in the
        // colour of the two together.
        let top = merge.height;
        figure.line(
            &[place(middle[l], height[l]), place(middle[l], top)],
            stroke(group[l]),
        );
        figure.line(
            &[place(middle[r], height[r]), place(middle[r], top)],
            stroke(group[r]),
        );
        figure.line(
            &[place(middle[l], top), place(middle[r], top)],
            stroke(joined),
        );
        middle.push((middle[l] + middle[r]) / 2.0);
        height.push(top);
        group.push(joined);
    }

    // The strip of group colours and the names beside the leaves.
    let label_style = TextStyle::new(size).color(POINT_LABEL_COLOR);
    for (p, &sample) in tree.order.iter().enumerate() {
        let name = &community.samples[sample];
        let centre = leaf(p);
        let tooltip = match group_of(community, sample) {
            Some(g) => format!("{name}\nGroup: {}", community.groups[g]),
            None => name.clone(),
        };
        if options.horizontal {
            let x = frame.right + GAP;
            figure.rect(
                x,
                centre - step / 2.0,
                STRIP,
                step,
                Some(color_of(sample)),
                None,
            );
            if labels {
                figure.text(
                    x + STRIP + GAP,
                    centre,
                    name.clone(),
                    label_style.align(HAlign::Left, VAlign::Middle),
                );
            }
            figure.sample_region(x, centre - step / 2.0, beside - GAP, step, name, tooltip);
        } else {
            let y = frame.bottom + GAP;
            figure.rect(
                centre - step / 2.0,
                y,
                step,
                STRIP,
                Some(color_of(sample)),
                None,
            );
            if labels {
                figure.text(
                    centre,
                    y + STRIP + GAP,
                    name.clone(),
                    label_style
                        .align(HAlign::Right, VAlign::Middle)
                        .rotated(90.0),
                );
            }
            figure.sample_region(centre - step / 2.0, y, step, beside - GAP, name, tooltip);
        }
    }

    let drawn = scaled_ticks(&ticks, &scale);
    if options.horizontal {
        x_axis(
            &mut figure,
            &frame,
            &drawn,
            Some(&axis_label),
            LabelRotation::Horizontal,
            AXES_COLOR,
        );
    } else {
        y_axis(&mut figure, &frame, &drawn, Some(&axis_label), AXES_COLOR);
    }
    title(
        &mut figure,
        &frame,
        &note,
        NOTE_SIZE.min(fonts().axis_label),
    );
    if colored {
        let entries: Vec<(String, Color)> = used
            .iter()
            .map(|&g| (community.groups[g].clone(), community.group_color(g)))
            .collect();
        legend(&mut figure, &frame, &entries, options.legend);
    }
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::{ItemKind, Shape};
    use stamp_core::stats::diversity::CommunityTable;

    /// Six samples: S1-S3 alike, S4-S6 alike, the two sets far apart.
    fn community() -> (Community, DistanceMatrix) {
        let samples: Vec<String> = (1..=6).map(|i| format!("S{i}")).collect();
        let community = Community {
            samples,
            sample_groups: vec![0, 0, 1, 1, 1, 1],
            groups: vec!["A".to_string(), "B".to_string()],
            group_colors: Vec::new(),
            styling: Default::default(),
            profile_level: String::new(),
            table: CommunityTable::of_features(Vec::new()),
        };
        let position: [f64; 6] = [0.0, 0.1, 0.25, 0.9, 1.0, 1.05];
        let matrix = DistanceMatrix::from_fn(6, |i, j| (position[i] - position[j]).abs());
        (community, matrix)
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

    /// The samples in the order the figure lists them, from their regions.
    fn leaves(figure: &Figure) -> Vec<String> {
        figure
            .regions
            .iter()
            .filter(|r| r.kind == ItemKind::Sample)
            .map(|r| r.item.clone())
            .collect()
    }

    fn line_colors(figure: &Figure) -> Vec<Color> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { stroke, .. } => Some(stroke.color),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn alike_samples_are_neighbours_and_named() {
        let (community, matrix) = community();
        for horizontal in [true, false] {
            let options = Options {
                horizontal,
                ..Default::default()
            };
            let figure = draw_dendrogram(&community, Distance::BrayCurtis, &matrix, &options);
            let order = leaves(&figure);
            assert_eq!(order.len(), 6, "{order:?}");
            let at = |s: &str| order.iter().position(|o| o == s).unwrap();
            assert!(at("S1").abs_diff(at("S2")) == 1, "{order:?}");
            assert!(
                at("S4").max(at("S5")).max(at("S6")) - at("S4").min(at("S5")).min(at("S6")) == 2
            );
            let texts = texts(&figure);
            for name in ["S1", "S6", "Bray-Curtis distance", "A", "B"] {
                assert!(texts.iter().any(|t| t == name), "{name} in {texts:?}");
            }
            assert!(texts
                .iter()
                .any(|t| t.starts_with("Average neighbour (UPGMA) linkage")));
        }
    }

    #[test]
    fn branches_take_the_colour_of_a_group_they_hold_alone() {
        let (community, matrix) = community();
        let figure = draw_dendrogram(
            &community,
            Distance::BrayCurtis,
            &matrix,
            &Options::default(),
        );
        let colors = line_colors(&figure);
        let (a, b) = (community.group_color(0), community.group_color(1));
        assert!(colors.contains(&a) && colors.contains(&b) && colors.contains(&MIXED));
        let plain = Options {
            color_branches: false,
            ..Default::default()
        };
        let figure = draw_dendrogram(&community, Distance::BrayCurtis, &matrix, &plain);
        assert!(!line_colors(&figure).contains(&a));
    }

    #[test]
    fn names_are_left_out_when_the_leaves_are_crowded() {
        let n = 400;
        let community = Community {
            samples: (0..n).map(|i| format!("Sample{i}")).collect(),
            sample_groups: (0..n).map(|i| i % 2).collect(),
            groups: vec!["A".to_string(), "B".to_string()],
            group_colors: Vec::new(),
            styling: Default::default(),
            profile_level: String::new(),
            table: CommunityTable::of_features(Vec::new()),
        };
        let matrix =
            DistanceMatrix::from_fn(n, |i, j| ((i % 7) as f64 - (j % 7) as f64).abs() + 0.5);
        let figure = draw_dendrogram(&community, Distance::Jaccard, &matrix, &Options::default());
        assert!(!texts(&figure).iter().any(|t| t.starts_with("Sample")));
        assert!(texts(&figure)
            .iter()
            .any(|t| t.contains("Too many samples to name")));
        // Every sample is still there, to point at.
        assert_eq!(leaves(&figure).len(), n);
    }

    #[test]
    fn too_few_samples_and_one_group() {
        let (mut community, matrix) = community();
        community.samples.truncate(1);
        let figure = draw_dendrogram(
            &community,
            Distance::BrayCurtis,
            &matrix,
            &Options::default(),
        );
        assert!(figure.regions.is_empty());
        let (mut community, matrix) = self::community();
        community.sample_groups = vec![0; 6];
        let figure = draw_dendrogram(
            &community,
            Distance::BrayCurtis,
            &matrix,
            &Options::default(),
        );
        // No legend, and every branch black.
        assert!(!texts(&figure).iter().any(|t| t == "A"));
        assert!(line_colors(&figure)
            .iter()
            .all(|&c| c == MIXED || c == AXES_COLOR));
    }
}
