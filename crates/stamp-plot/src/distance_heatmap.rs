//! The distance heatmap: the community distance between every pair of
//! samples (or the mean distance between the samples of every pair of
//! groups), as a square of colored cells with the same order along both
//! sides: by default that of the clustering the sample dendrogram draws,
//! with the tree in the margins.

use stamp_core::stats::cluster::{cluster_distances, Dendrogram, Linkage};
use stamp_core::stats::diversity::{Distance, DistanceMatrix};
use stamp_core::stats::results::format_fixed;

use crate::axes::{
    color_scale_ends, fonts, legend_backdrop, line_height, outside_legend, swatch_legend_at,
    swatch_legend_size, ColorRange, Frame, LegendPosition, INCH, NOTE_SIZE, POINT_LABEL_COLOR,
};
use crate::axis::Ticks;
use crate::community_plots::Community;
use crate::figure::{Color, Figure, HAlign, Stroke, TextStyle, VAlign};
use crate::group_heatmap::{color_bar, color_bar_height, text_color_on, ZERO_COLOR};
use crate::heatmap::{column_name_extent, column_name_style, dendrogram, ColorMap};
use crate::text;

/// Where the color bar goes: above or below the plot, level, or left or
/// right of it, upright with its label running beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ScalePosition {
    Above,
    #[default]
    Below,
    Left,
    Right,
}

impl ScalePosition {
    pub const ALL: [ScalePosition; 4] = [
        ScalePosition::Above,
        ScalePosition::Below,
        ScalePosition::Left,
        ScalePosition::Right,
    ];

    /// The names of the legend positions outside the plot.
    pub fn name(self) -> &'static str {
        match self {
            ScalePosition::Above => LegendPosition::Above.name(),
            ScalePosition::Below => LegendPosition::Below.name(),
            ScalePosition::Left => LegendPosition::Left.name(),
            ScalePosition::Right => LegendPosition::Right.name(),
        }
    }

    /// Whether the bar is upright, beside the plot.
    pub fn is_upright(self) -> bool {
        matches!(self, ScalePosition::Left | ScalePosition::Right)
    }
}

/// What each row and column of the heatmap is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Cells {
    /// Every sample: each cell the distance between two samples.
    #[default]
    Samples,
    /// Every group: each cell the mean distance between the samples of two
    /// groups, or, on the diagonal, between two samples of one group.
    Groups,
}

/// The order of the rows, which is also that of the columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Order {
    /// By hierarchical clustering of the distances, drawn as a dendrogram.
    Cluster(Linkage),
    /// The groups in their order (the samples of each together, in the
    /// order given).
    Groups,
}

/// The side of the cells the names of the rows are written on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum RowLabels {
    /// Between the tree (if there is one) and the cells.
    Left,
    #[default]
    Right,
    /// The rows are not named.
    None,
}

impl RowLabels {
    pub const ALL: [RowLabels; 3] = [RowLabels::Left, RowLabels::Right, RowLabels::None];

    pub fn name(self) -> &'static str {
        match self {
            RowLabels::Left => "Left",
            RowLabels::Right => "Right",
            RowLabels::None => "None",
        }
    }
}

/// The side of the cells the names of the columns are written on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ColumnLabels {
    /// Between the tree (if there is one) and the cells.
    Top,
    #[default]
    Bottom,
    /// The columns are not named.
    None,
}

impl ColumnLabels {
    pub const ALL: [ColumnLabels; 3] =
        [ColumnLabels::Top, ColumnLabels::Bottom, ColumnLabels::None];

    pub fn name(self) -> &'static str {
        match self {
            ColumnLabels::Top => "Top",
            ColumnLabels::Bottom => "Bottom",
            ColumnLabels::None => "None",
        }
    }
}

/// What is written at the columns of samples in place of their names:
/// the value each sample has in a metadata field.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldLabels {
    pub field: String,
    /// The value of each sample, in the order of the community's samples;
    /// empty where a sample has none.
    pub values: Vec<String>,
}

/// Appearance of the plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    /// Which of the two decides the size of the square; both are limits
    /// unless one is named.
    pub sized_by: crate::axes::SizedBy,
    pub cells: Cells,
    pub order: Order,
    /// Draw the tree of a clustered order above and beside the cells.
    pub show_dendrogram: bool,
    /// Space given to each dendrogram.
    pub dendrogram_size: f64,
    pub color_map: ColorMap,
    /// The color map runs from the largest distance to the smallest.
    pub reverse_colors: bool,
    /// How far the color scale reaches: from 0 to the largest the
    /// distance can be (to the largest distance drawn, rounded up, for the
    /// Aitchison distance), or from the smallest distance between two
    /// samples to the largest.
    pub color_range: ColorRange,
    /// Ends of the color scale set by hand, overriding `color_range`;
    /// distances beyond them take the color of the nearer end.
    pub color_limits: Option<(f64, f64)>,
    pub show_color_scale: bool,
    pub color_scale_position: ScalePosition,
    /// The note above the plot naming the distance and the order.
    pub show_notes: bool,
    pub note_font_size: f64,
    /// The names of the samples or groups at the rows and the columns;
    /// left out when the cells are too small for them.
    pub show_labels: bool,
    /// Largest size of the names, in points; smaller for small cells.
    pub label_size: f64,
    /// The side of the cells the rows are named on, if any.
    pub row_labels: RowLabels,
    /// The side of the cells the columns are named on, if any.
    pub column_labels: ColumnLabels,
    /// Angle of the names of the columns, in degrees from level (0) to
    /// upright (90); `None` writes them upright.
    pub label_angle: Option<f64>,
    /// Write each cell's distance in it, where it fits.
    pub show_values: bool,
    pub digits: usize,
    pub value_font_size: f64,
    /// The strips of group colors beside the rows and above the columns
    /// (at the leaves of the trees); without them there is no legend.
    pub show_group_colors: bool,
    /// Where the legend naming the groups' colors goes. Outside the
    /// plot it is beside the trees, cells, names and color bar; in the
    /// plot, in a corner or at a side of the trees and cells, on a white
    /// box where it covers them. The best place is the corner the trees
    /// leave empty, upper left, when the legend fits there, and otherwise
    /// below the plot.
    pub legend: LegendPosition,
    /// Write the number of samples of each group after its name, as in
    /// "Greenland (7)": in the legend, and beside the rows and beneath the
    /// columns when they are groups.
    pub show_group_sizes: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 7.5,
            sized_by: crate::axes::SizedBy::Smaller,
            cells: Cells::Samples,
            order: Order::Cluster(Linkage::Average),
            show_dendrogram: true,
            dendrogram_size: 1.0,
            color_map: ColorMap::Viridis,
            reverse_colors: false,
            color_range: ColorRange::Full,
            color_limits: None,
            show_color_scale: true,
            color_scale_position: ScalePosition::Below,
            show_notes: true,
            note_font_size: NOTE_SIZE,
            show_labels: true,
            label_size: NOTE_SIZE,
            row_labels: RowLabels::Right,
            column_labels: ColumnLabels::Bottom,
            label_angle: None,
            show_values: true,
            digits: 2,
            value_font_size: 7.0,
            show_group_colors: true,
            legend: LegendPosition::Best,
            show_group_sizes: false,
        }
    }
}

/// The most samples drawn: a cell for every pair.
pub const MAX_SAMPLES: usize = 1000;
/// Above this many samples the cells have no tooltips (there would be a
/// great many of them); the names and strips still do.
const MOST_CELL_TIPS: usize = 200;
/// Names smaller than this are not written.
const SMALLEST_LABEL: f64 = 3.0;
/// Width of the strips of group colors along the sides, in points.
const STRIP: f64 = 6.0;
const GAP: f64 = 3.0;
/// Color of a group's diagonal cell when it has a single sample.
const NO_VALUE: Color = ZERO_COLOR;

/// What the heatmap draws: a name, a color and a group for each row, and
/// the value of each cell.
struct Square {
    names: Vec<String>,
    /// The names as they are written beside the rows and beneath the
    /// columns: those of groups with their numbers of samples after them,
    /// if asked for.
    labels: Vec<String>,
    /// What is written at the columns: `labels`, or the samples' values
    /// in a metadata field.
    column_labels: Vec<String>,
    /// The metadata field of `column_labels`, for the tooltips.
    column_field: Option<String>,
    colors: Vec<Color>,
    /// For the tooltips: the group of each row (samples), if any.
    groups: Vec<Option<String>>,
    /// `values[row][column]`, by the order of `names`.
    values: Vec<Vec<f64>>,
    /// Whether the rows are samples (whose names can be pointed at).
    samples: bool,
}

/// The distance heatmap of a community from the distances between its
/// samples (as a [`crate::community_plots::CommunityRun`] finds them). Only
/// the samples, groups and rarefying depth of the community's table are
/// used.
pub fn draw_distance_heatmap(
    community: &Community,
    distance: Distance,
    matrix: &DistanceMatrix,
    options: &Options,
) -> Figure {
    draw_distance_heatmap_labelled(community, distance, matrix, None, options)
}

/// [`draw_distance_heatmap`] with the columns of samples named by their
/// values in a metadata field (`column_labels`) instead of by the samples'
/// names; the rows keep the names. Columns of groups are named by the
/// groups either way.
pub fn draw_distance_heatmap_labelled(
    community: &Community,
    distance: Distance,
    matrix: &DistanceMatrix,
    column_labels: Option<&FieldLabels>,
    options: &Options,
) -> Figure {
    let n = community.samples.len();
    let column_labels = column_labels.filter(|labels| labels.values.len() == n);
    if matrix.size() != n || n < 2 {
        return Figure::message("A distance heatmap needs at least two samples");
    }
    let group_of = |s: usize| {
        community
            .sample_groups
            .get(s)
            .copied()
            .filter(|&g| g < community.groups.len())
    };
    let mut used: Vec<usize> = (0..n).filter_map(group_of).collect();
    used.sort_unstable();
    used.dedup();
    // With one group, color tells nothing.
    let colored = used.len() >= 2;
    let square = match options.cells {
        Cells::Samples => {
            if n > MAX_SAMPLES {
                return Figure::message(&format!(
                    "The distance heatmap of samples is limited to {MAX_SAMPLES} samples, \
                     and there are {n}.\nShow the groups instead, or keep fewer samples \
                     with a sample filter."
                ));
            }
            Square {
                names: community.samples.clone(),
                labels: community.samples.clone(),
                column_labels: match column_labels {
                    Some(labels) => labels.values.clone(),
                    None => community.samples.clone(),
                },
                column_field: column_labels.map(|labels| labels.field.clone()),
                colors: (0..n)
                    .map(|s| match group_of(s) {
                        Some(g) if colored => community.group_color(g),
                        _ => Color::grey(0.6),
                    })
                    .collect(),
                groups: (0..n)
                    .map(|s| group_of(s).map(|g| community.groups[g].clone()))
                    .collect(),
                values: (0..n)
                    .map(|i| (0..n).map(|j| matrix.get(i, j)).collect())
                    .collect(),
                samples: true,
            }
        }
        Cells::Groups => {
            if used.len() < 2 {
                return Figure::message("A distance heatmap of groups needs at least two groups");
            }
            let members: Vec<Vec<usize>> = used
                .iter()
                .map(|&g| (0..n).filter(|&s| group_of(s) == Some(g)).collect())
                .collect();
            let values = group_means(matrix, &members);
            let labels: Vec<String> = used
                .iter()
                .map(|&g| community.group_name(g, options.show_group_sizes))
                .collect();
            Square {
                names: used.iter().map(|&g| community.groups[g].clone()).collect(),
                column_labels: labels.clone(),
                column_field: None,
                labels,
                colors: used.iter().map(|&g| community.group_color(g)).collect(),
                groups: vec![None; used.len()],
                values,
                samples: false,
            }
        }
    };
    // The order of the rows and columns, and the tree if clustered.
    let (order, tree): (Vec<usize>, Option<Dendrogram>) = match options.order {
        Order::Cluster(linkage) => match cluster_distances(
            &DistanceMatrix::from_fn(square.names.len(), |i, j| square.values[i][j]),
            linkage,
        ) {
            Some(tree) => (tree.order.clone(), Some(tree)),
            None => ((0..square.names.len()).collect(), None),
        },
        Order::Groups => {
            let mut order: Vec<usize> = (0..square.names.len()).collect();
            if square.samples {
                // By group, in the groups' order; samples of no group last.
                let rank = |s: usize| group_of(s).unwrap_or(community.groups.len());
                order.sort_by_key(|&s| (rank(s), s));
            }
            (order, None)
        }
    };
    let mut note = format!("{} distance", distance.name());
    if square.samples {
        if let (Order::Cluster(linkage), Some(_)) = (options.order, &tree) {
            note.push_str(&format!(", {} linkage", linkage.name()));
        }
    } else {
        note.push_str(" between groups (mean); within each group on the diagonal");
    }
    if let Some(depth) = community.depth_note() {
        note.push_str(&format!(". {depth}"));
    }
    plot_square(
        &square,
        &order,
        tree.as_ref(),
        &note,
        distance,
        options,
        community,
        &used,
        colored,
    )
}

/// The mean distance between the samples of every two groups (`members`),
/// and on the diagonal the mean distance between two samples of a group
/// (not a number for a group of one sample).
fn group_means(matrix: &DistanceMatrix, members: &[Vec<usize>]) -> Vec<Vec<f64>> {
    let g = members.len();
    let mean = |a: usize, b: usize| -> f64 {
        let (mut sum, mut count) = (0.0, 0usize);
        for (x, &s) in members[a].iter().enumerate() {
            let others: &[usize] = if a == b {
                &members[b][x + 1..]
            } else {
                &members[b]
            };
            for &t in others {
                sum += matrix.get(s, t);
                count += 1;
            }
        }
        if count == 0 {
            f64::NAN
        } else {
            sum / count as f64
        }
    };
    (0..g)
        .map(|a| (0..g).map(|b| mean(a, b)).collect())
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn plot_square(
    square: &Square,
    order: &[usize],
    tree: Option<&Dendrogram>,
    note: &str,
    distance: Distance,
    options: &Options,
    community: &Community,
    used: &[usize],
    colored: bool,
) -> Figure {
    crate::axes::fitted(|| {
        plot_square_unfitted(
            square, order, tree, note, distance, options, community, used, colored,
        )
    })
}

/// [`plot_square`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
#[allow(clippy::too_many_arguments)]
fn plot_square_unfitted(
    square: &Square,
    order: &[usize],
    tree: Option<&Dendrogram>,
    note: &str,
    distance: Distance,
    options: &Options,
    community: &Community,
    used: &[usize],
    colored: bool,
) -> Figure {
    let n = order.len();
    let mut figure = options.sized_by.figure(options.width, options.height);
    let padding = 0.2 * INCH;
    // The note, then a color bar above the plot.
    let notes_end = if options.show_notes {
        padding + line_height(options.note_font_size) + 4.0
    } else {
        padding
    };
    let dendro = if tree.is_some() && options.show_dendrogram {
        options.dendrogram_size.max(0.0) * INCH
    } else {
        0.0
    };
    let colored = colored && options.show_group_colors;
    let strip = if colored { STRIP + 1.0 } else { 0.0 };

    // The color of a distance: from the bottom of the scale to its top.
    // A sample's distance to itself, always 0, is not counted among the
    // distances drawn.
    let drawn: Vec<f64> = (0..n)
        .flat_map(|i| (0..n).map(move |j| (i, j)))
        .filter(|&(i, j)| i != j || !square.samples)
        .map(|(i, j)| square.values[i][j])
        .filter(|v| v.is_finite())
        .collect();
    let lowest = drawn.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = drawn.iter().copied().fold(0.0, f64::max);
    let bound = distance.upper_bound();
    let rounded_up = Ticks::covering(0.0, highest.max(f64::MIN_POSITIVE)).max;
    let full = (0.0, bound.map_or(rounded_up, |b| b.max(highest)));
    let (low, high) = color_scale_ends(
        options.color_range,
        options.color_limits,
        full,
        (lowest, highest),
    );
    let ticks = if options.color_limits.is_none()
        && options.color_range == ColorRange::Full
        && bound.is_none()
    {
        Ticks::covering(0.0, high)
    } else {
        Ticks::inside(low, high)
    };
    let scale_ticks: Vec<(f64, String)> = ticks
        .positions
        .iter()
        .copied()
        .zip(ticks.labels())
        .collect();

    // The room the color bar takes: above or below the plot, a band
    // across; beside it, a column.
    let position = options.color_scale_position;
    let shown = |p: ScalePosition| options.show_color_scale && position == p;
    let band = color_bar_height() + 8.0;
    let column = upright_bar_width(&scale_ticks) + 10.0;
    let (scale_above, scale_room) = (
        if shown(ScalePosition::Above) {
            band
        } else {
            0.0
        },
        if shown(ScalePosition::Below) {
            band
        } else {
            0.0
        },
    );
    let (scale_left, scale_right) = (
        if shown(ScalePosition::Left) {
            column
        } else {
            0.0
        },
        if shown(ScalePosition::Right) {
            column
        } else {
            0.0
        },
    );
    let top = notes_end + scale_above;
    // The cells are square; their size depends on the room the names
    // leave, and the names' size on that of the cells. The names are sized
    // for the room that names of the largest size need, which is never too
    // little.
    let widest_at = |size: f64| {
        square
            .labels
            .iter()
            .map(|s| text::width(s, size))
            .fold(0.0, f64::max)
    };
    // The names of the columns: the room they take above or below the
    // cells, and how far each reaches left and right of the middle of its
    // column.
    let above = options.column_labels == ColumnLabels::Top;
    let column_name =
        |name: &str, size: f64| column_name_reach(name, size, options.label_angle, above);
    let column_names_at = |size: f64| {
        square
            .column_labels
            .iter()
            .map(|s| column_name(s, size).0)
            .fold(0.0, f64::max)
    };
    let named_rows = options.show_labels && options.row_labels != RowLabels::None;
    let named_columns = options.show_labels && options.column_labels != ColumnLabels::None;
    // `names` beside the rows, `beyond` above or below the columns and
    // `spare` further room left and right of the cells.
    let side_for = |names: f64, beyond: f64, spare: f64| {
        let across = figure.width
            - 2.0 * padding
            - scale_left
            - dendro
            - strip
            - names
            - spare
            - scale_right;
        let down = figure.height - top - padding - dendro - strip - beyond - scale_room;
        (across, down)
    };
    let largest = if named_rows || named_columns {
        options.label_size
    } else {
        0.0
    };
    let rooms_at = |size: f64| {
        (
            if named_rows {
                widest_at(size) + GAP
            } else {
                0.0
            },
            if named_columns {
                column_names_at(size) + GAP
            } else {
                0.0
            },
        )
    };
    let first = {
        let (names, beyond) = rooms_at(largest);
        let (across, down) = side_for(names, beyond, 0.0);
        options.sized_by.side(across, down)
    };
    let size = largest.min(first / n as f64 * 0.9);
    let fits = size >= SMALLEST_LABEL;
    let (row_names, column_names) = (named_rows && fits, named_columns && fits);
    let (names_room, beyond_room) = match fits {
        true => rooms_at(size),
        false => (0.0, 0.0),
    };
    let (names_left, names_right) = match options.row_labels {
        RowLabels::Left => (names_room, 0.0),
        _ => (0.0, names_room),
    };
    let (names_above, beneath_room) = match options.column_labels {
        ColumnLabels::Top => (beyond_room, 0.0),
        _ => (0.0, beyond_room),
    };
    // Names slanted at the first or the last columns can reach past the
    // edges of the figure: the cells move over, or narrow.
    let (before, after) = if column_names {
        let start = padding + scale_left + dendro + names_left + strip;
        let (across, down) = side_for(names_room, beyond_room, 0.0);
        let side = options.sized_by.side(across, down);
        let reaches: Vec<(f64, f64, f64)> = order
            .iter()
            .enumerate()
            .map(|(p, &i)| {
                let (_, left, right) = column_name(&square.column_labels[i], size);
                ((p as f64 + 0.5) / n as f64, left, right)
            })
            .collect();
        (
            crate::axes::room_for_names(
                padding,
                reaches
                    .iter()
                    .map(|&(at, left, _)| (start + side * at, left, 1.0 - at)),
            ),
            // The same from the right edge, where the room narrows the
            // cells: beside the rows' names and the color bar there.
            crate::axes::room_for_names(
                padding,
                reaches.iter().map(|&(at, _, right)| {
                    (
                        padding + scale_right + names_right + side * (1.0 - at),
                        right,
                        at,
                    )
                }),
            ),
        )
    } else {
        (0.0, 0.0)
    };
    let (across, down) = side_for(names_room, beyond_room, before + after);
    let side = options.sized_by.side(across, down);
    let spare = options.sized_by.spare(across, down, INCH);
    if !crate::axes::room(spare.0, spare.1) {
        return Figure::message("The figure is too small for the distance heatmap");
    }
    // Sized by its width or its height alone, the figure is as large the
    // other way as the square makes it.
    options.sized_by.close(&mut figure, across, down, side);
    let cell = side / n as f64;
    // From the left: the tree, the rows' names (if on this side), the
    // strip of group colors, the cells. From the top, the same.
    let left = padding + scale_left + before + dendro + names_left + strip;
    let cells_top = top + dendro + names_above + strip;

    // In a hundred steps, which the eye cannot tell apart, so that more
    // neighbouring cells share a color and are drawn as one.
    let color_of = |value: f64| {
        let fraction = ((value - low) / (high - low)).clamp(0.0, 1.0);
        let fraction = (fraction * 100.0).round() / 100.0;
        options.color_map.color(if options.reverse_colors {
            1.0 - fraction
        } else {
            fraction
        })
    };
    let tips = !square.samples || n <= MOST_CELL_TIPS;
    let values_fit = options.show_values && cell >= options.value_font_size * 2.0;
    let value_style = TextStyle::new(options.value_font_size).align(HAlign::Center, VAlign::Middle);
    let label = format!("{} distance", distance.name());
    for (row, &i) in order.iter().enumerate() {
        let y = cells_top + row as f64 * cell;
        // Cells of one color side by side are drawn as one, which keeps
        // the figure of hundreds of samples small.
        let mut run: Option<(usize, Color)> = None;
        let flush = |figure: &mut Figure, from: usize, to: usize, color: Color| {
            figure.rect(
                left + from as f64 * cell,
                y,
                (to - from) as f64 * cell + 0.3,
                cell + 0.3,
                Some(color),
                None,
            );
        };
        for (column, &j) in order.iter().enumerate() {
            let value = square.values[i][j];
            let color = if value.is_finite() {
                color_of(value)
            } else {
                NO_VALUE
            };
            match run {
                Some((_, c)) if c == color => {}
                Some((from, c)) => {
                    flush(&mut figure, from, column, c);
                    run = Some((column, color));
                }
                None => run = Some((column, color)),
            }
        }
        if let Some((from, c)) = run {
            flush(&mut figure, from, n, c);
        }
        for (column, &j) in order.iter().enumerate() {
            let value = square.values[i][j];
            let x = left + column as f64 * cell;
            if values_fit {
                let text = if value.is_finite() {
                    format_fixed(value, options.digits)
                } else {
                    "–".to_string()
                };
                if text::width(&text, options.value_font_size) <= cell * 0.95 {
                    let background = if value.is_finite() {
                        color_of(value)
                    } else {
                        NO_VALUE
                    };
                    figure.text(
                        x + cell / 2.0,
                        y + cell / 2.0,
                        text,
                        value_style.color(text_color_on(background)),
                    );
                }
            }
            if tips {
                let (a, b) = (&square.names[i], &square.names[j]);
                let what = if square.samples {
                    format!("{a} : {b}")
                } else if i == j {
                    format!("Within {a}")
                } else {
                    format!("{a} : {b}")
                };
                let shown = if value.is_finite() {
                    format_fixed(value, 4)
                } else {
                    "no pair of samples".to_string()
                };
                figure.region(x, y, cell, cell, &what, format!("{what}\n{label}: {shown}"));
            }
        }
    }
    figure.rect(
        left,
        cells_top,
        side,
        side,
        None,
        Some(Stroke::solid(Color::grey(0.5), 0.5)),
    );

    // The strips of group colors and the names, with the areas that stand
    // for each sample (or group).
    let name_style = TextStyle::new(size).color(POINT_LABEL_COLOR);
    for (p, &i) in order.iter().enumerate() {
        let along = p as f64 * cell;
        let name = &square.names[i];
        let tip = match &square.groups[i] {
            Some(group) => format!("{name}\nGroup: {group}"),
            None => name.clone(),
        };
        if colored {
            let color = square.colors[i];
            figure.rect(
                left - strip,
                cells_top + along,
                STRIP,
                cell,
                Some(color),
                None,
            );
            figure.rect(
                left + along,
                cells_top - strip,
                cell,
                STRIP,
                Some(color),
                None,
            );
        }
        // The row's name, and the area that stands for it.
        let (name_x, name_align) = match options.row_labels {
            RowLabels::Left => (left - strip - GAP, HAlign::Right),
            _ => (left + side + GAP, HAlign::Left),
        };
        if row_names {
            figure.text(
                name_x,
                cells_top + along + cell / 2.0,
                square.labels[i].clone(),
                name_style.align(name_align, VAlign::Middle),
            );
        }
        let row_area = (
            match options.row_labels {
                RowLabels::Left => left - strip - names_left,
                _ => left + side,
            },
            cells_top + along,
            names_room,
            cell,
        );
        // The column's.
        let column_label = &square.column_labels[i];
        if column_names {
            let (y, style) = match options.column_labels {
                ColumnLabels::Top => (
                    cells_top - strip - GAP,
                    column_name_style_above(size, options.label_angle),
                ),
                _ => (
                    cells_top + side + GAP,
                    column_name_style(size, options.label_angle),
                ),
            };
            figure.text(
                left + along + cell / 2.0,
                y,
                column_label.clone(),
                style.color(POINT_LABEL_COLOR),
            );
        }
        let column_area = (
            left + along,
            match options.column_labels {
                ColumnLabels::Top => cells_top - strip - names_above,
                _ => cells_top + side,
            },
            cell,
            beyond_room,
        );
        let column_tip = match &square.column_field {
            Some(field) if !column_label.is_empty() => format!("{tip}\n{field}: {column_label}"),
            _ => tip.clone(),
        };
        for ((x, y, width, height), tip) in [(row_area, tip), (column_area, column_tip)] {
            if square.samples {
                figure.sample_region(x, y, width, height, name, tip);
            } else {
                figure.region(x, y, width, height, name, tip);
            }
        }
    }

    // The trees above and to the left of the cells.
    if let (Some(tree), true) = (tree, dendro > 0.0) {
        let tallest = tree.max_height();
        let tallest = if tallest > 0.0 { tallest } else { 1.0 };
        let leaf = |p: usize| (p as f64 + 0.5) * cell;
        let columns = |p: usize| left + leaf(p);
        let rows = |p: usize| cells_top + leaf(p);
        let base_top = cells_top - strip - names_above - 2.0;
        let above = |h: f64| base_top - (h / tallest) * (dendro - 4.0);
        dendrogram(&mut figure, tree, &columns, &above, true);
        let base_left = left - strip - names_left - 2.0;
        let beside = |h: f64| base_left - (h / tallest) * (dendro - 4.0);
        dendrogram(&mut figure, tree, &rows, &beside, false);
    }

    // The note above, the color bar where it was asked for, and the
    // legend of the groups.
    if options.show_notes {
        figure.text(
            padding,
            padding,
            note.to_string(),
            TextStyle::new(options.note_font_size).align(HAlign::Left, VAlign::Top),
        );
    }
    let bottom = cells_top + side + beneath_room;
    if options.show_color_scale {
        let color = |fraction: f64| {
            options.color_map.color(if options.reverse_colors {
                1.0 - fraction
            } else {
                fraction
            })
        };
        let length = side.min(3.0 * INCH);
        match position {
            ScalePosition::Above | ScalePosition::Below => {
                let y = if position == ScalePosition::Above {
                    notes_end
                } else {
                    bottom + 8.0
                };
                color_bar(
                    &mut figure,
                    left + (side - length) / 2.0,
                    y,
                    length,
                    &color,
                    (low, high),
                    &scale_ticks,
                    &label,
                );
            }
            ScalePosition::Left | ScalePosition::Right => {
                let x = if position == ScalePosition::Left {
                    padding
                } else {
                    left + side + names_right + 10.0
                };
                upright_bar(
                    &mut figure,
                    (x, cells_top + (side - length) / 2.0),
                    length,
                    position == ScalePosition::Left,
                    &color,
                    (low, high),
                    &scale_ticks,
                    &label,
                );
            }
        }
    }
    if colored && options.legend != LegendPosition::None {
        let entries: Vec<(String, Color)> = used
            .iter()
            .map(|&g| {
                (
                    community.group_name(g, options.show_group_sizes),
                    community.group_color(g),
                )
            })
            .collect();
        let (w, h) = swatch_legend_size(&entries);
        // The plot: the trees, the strips and the cells. The corner left
        // of the top tree and above the side one is empty.
        let plot = Frame {
            left: left - strip - names_left - dendro,
            top: cells_top - strip - names_above - dendro,
            right: left + side,
            bottom: cells_top + side,
        };
        // The corner is as wide as the tree, the rows' names on this side
        // and the strip, and as high as the tree and the strip: names
        // above the columns are level with what is beneath those.
        let fits_corner = w <= dendro + names_left + strip - 6.0 && h <= dendro + strip - 6.0;
        let place = match options.legend {
            LegendPosition::Best if fits_corner => LegendPosition::UpperLeft,
            LegendPosition::Best => LegendPosition::Below,
            place => place,
        };
        if place.is_outside() {
            // Next to what is drawn (the plot is at the top left of the
            // figure, and may leave room to its right or below it), the
            // figure growing only if the legend needs more.
            outside_legend(&mut figure, &plot, &entries, None, place);
        } else if place == LegendPosition::UpperLeft && fits_corner {
            swatch_legend_at(&mut figure, &entries, plot.left, plot.top + 2.0);
        } else {
            let (x, y) = place.origin(&plot, w, h);
            legend_backdrop(&mut figure, x, y, w, h);
            swatch_legend_at(&mut figure, &entries, x, y);
        }
    }
    figure
}

/// The style of a name above a column, the mirror of
/// [`column_name_style`]: written at `angle` degrees from level and
/// starting above the column, or upright if there is no angle.
fn column_name_style_above(size: f64, angle: Option<f64>) -> TextStyle {
    let style = TextStyle::new(size);
    match slant(angle) {
        None => style.align(HAlign::Left, VAlign::Middle).rotated(90.0),
        Some(angle) if angle <= 0.0 => style.align(HAlign::Center, VAlign::Bottom),
        Some(angle) => style.align(HAlign::Left, VAlign::Bottom).rotated(angle),
    }
}

/// The angle of the names of the columns, if they are not upright.
fn slant(angle: Option<f64>) -> Option<f64> {
    angle
        .filter(|a| a.is_finite())
        .map(|a| a.clamp(0.0, 90.0))
        .filter(|&a| a < 90.0)
}

/// The height the name of a column takes, and how far it reaches left and
/// right of the middle of its column. Beneath the cells a slanted name
/// ends at its column and reaches left; above them (`above`) it starts
/// there and reaches right.
fn column_name_reach(name: &str, size: f64, angle: Option<f64>, above: bool) -> (f64, f64, f64) {
    let (height, far) = column_name_extent(name, size, angle);
    // The other way, a slanted name reaches by the slant of its height.
    let near = match slant(angle) {
        Some(angle) if angle > 0.0 => size * 1.2 * angle.to_radians().sin(),
        _ => far,
    };
    if above {
        (height, near, far)
    } else {
        (height, far, near)
    }
}

/// Width of the bar of [`upright_bar`], its ticks and their labels.
const UPRIGHT_BAR: f64 = 8.0;

/// Width taken by [`upright_bar`] with these ticks: the label, the bar,
/// the ticks and their labels.
fn upright_bar_width(ticks: &[(f64, String)]) -> f64 {
    let widest = ticks
        .iter()
        .map(|(_, t)| text::width(t, fonts().tick))
        .fold(0.0, f64::max);
    line_height(fonts().axis_label) + 6.0 + UPRIGHT_BAR + 3.5 + widest
}

/// An upright color scale with its top-left corner at `(x, y)`,
/// `length` tall: `color` from `low` (bottom) to `high`, ticks at the
/// given values with their labels away from the plot, and the label
/// running up beside them, furthest from the plot. `on_left` puts the
/// bar on the plot's left, so that the bar is nearest the plot on
/// either side.
#[allow(clippy::too_many_arguments)]
fn upright_bar(
    figure: &mut Figure,
    (x, y): (f64, f64),
    length: f64,
    on_left: bool,
    color: &dyn Fn(f64) -> Color,
    (low, high): (f64, f64),
    ticks: &[(f64, String)],
    label: &str,
) {
    let width = upright_bar_width(ticks);
    // Left of the plot: label, tick labels, bar; right of it: bar, tick
    // labels, label.
    let bar_left = if on_left { x + width - UPRIGHT_BAR } else { x };
    let steps = 80;
    for i in 0..steps {
        let fraction = (i as f64 + 0.5) / steps as f64;
        figure.rect(
            bar_left,
            y + length * (1.0 - (i + 1) as f64 / steps as f64),
            UPRIGHT_BAR,
            length / steps as f64 + 0.3,
            Some(color(fraction)),
            None,
        );
    }
    figure.rect(
        bar_left,
        y,
        UPRIGHT_BAR,
        length,
        None,
        Some(Stroke::solid(Color::BLACK, 0.5)),
    );
    let span = if high > low { high - low } else { 1.0 };
    for (value, text) in ticks {
        let at = y + length * (1.0 - (value - low) / span);
        let (tick_from, tick_to, text_x, align) = if on_left {
            (bar_left, bar_left - 2.5, bar_left - 3.5, HAlign::Right)
        } else {
            let right = bar_left + UPRIGHT_BAR;
            (right, right + 2.5, right + 3.5, HAlign::Left)
        };
        figure.line(
            &[(tick_from, at), (tick_to, at)],
            Stroke::solid(Color::BLACK, 0.5),
        );
        figure.text(
            text_x,
            at,
            text.clone(),
            crate::axes::tick_style().align(align, VAlign::Middle),
        );
    }
    // Written upwards, at the outer edge: on the left its tops face the
    // edge of the figure, on the right its feet do.
    let (label_x, v_align) = if on_left {
        (x, VAlign::Top)
    } else {
        (x + width, VAlign::Bottom)
    };
    figure.text(
        label_x,
        y + length / 2.0,
        label.to_string(),
        crate::axes::axis_label_style()
            .align(HAlign::Center, v_align)
            .rotated(90.0),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::{ItemKind, Shape};
    use stamp_core::stats::diversity::CommunityTable;

    /// Six samples: S1-S3 alike, S4-S6 alike, the two sets far apart; the
    /// groups split them unevenly.
    fn community() -> (Community, DistanceMatrix) {
        let community = Community {
            samples: (1..=6).map(|i| format!("S{i}")).collect(),
            sample_groups: vec![0, 0, 1, 1, 1, 1],
            groups: vec!["A".to_string(), "B".to_string()],
            group_colors: Vec::new(),
            group_markers: Vec::new(),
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

    fn tooltip(figure: &Figure, item: &str) -> String {
        figure
            .regions
            .iter()
            .find(|r| r.item == item)
            .map(|r| r.tooltip.clone())
            .unwrap_or_default()
    }

    /// The names beneath the columns are upright unless an angle is
    /// chosen, and stay inside the figure at any angle; the names beside
    /// the rows stay level.
    #[test]
    fn names_beneath_the_columns_take_the_angle_chosen() {
        // The angle of each name written, and where its text starts.
        fn written(figure: &Figure, name: &str) -> Vec<(f64, f64)> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text { x, text, style, .. } if text == name => {
                        let slanted = style.rotation > 0.0 && style.rotation < 90.0;
                        let reach = if slanted {
                            text::width(text, style.size) * style.rotation.to_radians().cos()
                        } else {
                            0.0
                        };
                        Some((style.rotation, x - reach))
                    }
                    _ => None,
                })
                .collect()
        }
        let (mut community, matrix) = community();
        let long = "A sample with a long name";
        community.samples[0] = long.to_string();
        let at = |angle: Option<f64>| {
            draw_distance_heatmap(
                &community,
                Distance::BrayCurtis,
                &matrix,
                &Options {
                    label_angle: angle,
                    // No tree to the left, where a slanted name could reach.
                    show_dendrogram: false,
                    ..Options::default()
                },
            )
        };
        let mut upright = written(&at(None), "S2");
        upright.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(upright.iter().map(|w| w.0).collect::<Vec<_>>(), [0.0, 90.0]);
        for angle in [0.0, 30.0, 60.0, 90.0] {
            let figure = at(Some(angle));
            let mut angles: Vec<f64> = written(&figure, "S2").iter().map(|w| w.0).collect();
            angles.sort_by(f64::total_cmp);
            assert_eq!(angles, [0.0, angle]);
            for (_, start) in written(&figure, long) {
                assert!(start >= 0.2 * INCH - 1e-6, "{angle}: {start}");
            }
        }
    }

    #[test]
    fn every_pair_of_samples_has_a_cell_in_the_clustered_order() {
        let (community, matrix) = community();
        let figure = draw_distance_heatmap(
            &community,
            Distance::BrayCurtis,
            &matrix,
            &Options::default(),
        );
        assert!(tooltip(&figure, "S1 : S4").ends_with("Bray-Curtis distance: 0.9000"));
        assert!(tooltip(&figure, "S4 : S1").ends_with("0.9000"));
        let cells = figure
            .regions
            .iter()
            .filter(|r| r.item.contains(" : "))
            .count();
        assert_eq!(cells, 36);
        // The rows, named down the right, in the order of the tree: S1 and
        // S2 together, S4 to S6 together.
        let rows: Vec<String> = figure
            .regions
            .iter()
            .filter(|r| r.kind == ItemKind::Sample)
            .step_by(2)
            .map(|r| r.item.clone())
            .collect();
        assert_eq!(rows.len(), 6);
        let at = |s: &str| rows.iter().position(|r| r == s).unwrap();
        assert_eq!(at("S1").abs_diff(at("S2")), 1, "{rows:?}");
        let texts = texts(&figure);
        assert!(texts
            .iter()
            .any(|t| t.starts_with("Bray-Curtis distance, Average neighbour")));
        assert!(texts.iter().any(|t| t == "0.90"), "{texts:?}");
        for name in ["A", "B", "Bray-Curtis distance"] {
            assert!(texts.iter().any(|t| t == name), "{name} in {texts:?}");
        }
    }

    /// The color scale of a bounded distance runs to its bound (Bray-Curtis
    /// to 1, however far apart the samples are), of the Aitchison distance
    /// to the largest distance rounded up; or from the smallest distance
    /// between two samples to the largest; or between limits set by hand.
    #[test]
    fn the_color_scale_reaches_the_bound_the_data_or_the_limits() {
        let (community, matrix) = community();
        // Half as far apart: the largest distance is 0.525.
        let matrix = DistanceMatrix::from_fn(6, |i, j| matrix.get(i, j) / 2.0);
        let draw = |distance: Distance, color_range: ColorRange, color_limits| {
            draw_distance_heatmap(
                &community,
                distance,
                &matrix,
                &Options {
                    color_range,
                    color_limits,
                    show_values: false,
                    ..Options::default()
                },
            )
        };
        // The cell of the two samples furthest apart, S1 and S6.
        let fill_of = |figure: &Figure| {
            // Neighbouring cells of one color are drawn as one rectangle:
            // the last filled one under the middle of the cell.
            let region = figure.regions.iter().find(|r| r.item == "S1 : S6").unwrap();
            let (cx, cy) = (
                region.x + region.width / 2.0,
                region.y + region.height / 2.0,
            );
            figure
                .shapes
                .iter()
                .rev()
                .find_map(|s| match s {
                    Shape::Rect {
                        x,
                        y,
                        width,
                        height,
                        fill: Some(c),
                        ..
                    } if *x <= cx && cx <= x + width && *y <= cy && cy <= y + height => Some(*c),
                    _ => None,
                })
                .unwrap()
        };
        let viridis = |f: f64| ColorMap::Viridis.color(f);

        let full = draw(Distance::BrayCurtis, ColorRange::Full, None);
        assert!(
            texts(&full).iter().any(|t| t == "1.0"),
            "{:?}",
            texts(&full)
        );
        assert_eq!(fill_of(&full), viridis(0.53));

        let data = draw(Distance::BrayCurtis, ColorRange::Data, None);
        assert!(!texts(&data).iter().any(|t| t == "1.0"));
        assert_eq!(fill_of(&data), viridis(1.0));
        // The closest pair, S1 and S2 (0.05 apart), is the bottom.
        let tip = |figure: &Figure, item: &str| tooltip(figure, item);
        assert!(tip(&data, "S1 : S2").ends_with("0.0500"));

        // The Aitchison distance has no bound: 0 to 0.6.
        let aitchison = draw(Distance::Aitchison, ColorRange::Full, None);
        assert!(texts(&aitchison).iter().any(|t| t == "0.6"));
        assert!(!texts(&aitchison).iter().any(|t| t == "1.0"));

        // Limits by hand win; distances beyond them take the end colors.
        let limited = draw(Distance::BrayCurtis, ColorRange::Full, Some((0.0, 0.25)));
        assert_eq!(fill_of(&limited), viridis(1.0));
        assert!(texts(&limited).iter().any(|t| t == "0.25"));
    }

    #[test]
    fn groups_are_their_mean_distances() {
        let (community, matrix) = community();
        let options = Options {
            cells: Cells::Groups,
            ..Default::default()
        };
        let figure = draw_distance_heatmap(&community, Distance::Jaccard, &matrix, &options);
        // A: S1, S2; B: S3-S6. Within A: 0.1. Within B: the six pairs of
        // 0.25, 0.9, 1.0, 1.05: (0.65 + 0.75 + 0.8 + 0.1 + 0.15 + 0.05) / 6.
        let within_b = (0.65 + 0.75 + 0.8 + 0.1 + 0.15 + 0.05) / 6.0;
        assert!(tooltip(&figure, "Within A").ends_with(&format_fixed(0.1, 4)));
        assert!(tooltip(&figure, "Within B").ends_with(&format_fixed(within_b, 4)));
        let between: f64 = [0.25, 0.9, 1.0, 1.05, 0.15, 0.8, 0.9, 0.95]
            .iter()
            .sum::<f64>()
            / 8.0;
        assert!(tooltip(&figure, "A : B").ends_with(&format_fixed(between, 4)));
        assert!(!figure.regions.iter().any(|r| r.kind == ItemKind::Sample));
        // A group of one sample has no distance within it.
        let (mut community, matrix) = self::community();
        community.sample_groups = vec![0, 1, 1, 1, 1, 1];
        let figure = draw_distance_heatmap(&community, Distance::Jaccard, &matrix, &options);
        assert!(tooltip(&figure, "Within A").ends_with("no pair of samples"));
        assert!(texts(&figure).iter().any(|t| t == "–"));
    }

    #[test]
    fn samples_by_group_and_without_a_tree() {
        let (mut community, matrix) = community();
        community.sample_groups = vec![1, 0, 1, 0, 1, 0];
        let options = Options {
            order: Order::Groups,
            ..Default::default()
        };
        let figure = draw_distance_heatmap(&community, Distance::BrayCurtis, &matrix, &options);
        let rows: Vec<String> = figure
            .regions
            .iter()
            .filter(|r| r.kind == ItemKind::Sample)
            .step_by(2)
            .map(|r| r.item.clone())
            .collect();
        assert_eq!(rows, ["S2", "S4", "S6", "S1", "S3", "S5"]);
        assert!(!texts(&figure).iter().any(|t| t.contains("linkage")));
    }

    #[test]
    fn large_and_degenerate_cases() {
        let n = 300;
        let community = Community {
            samples: (0..n).map(|i| format!("Sample{i}")).collect(),
            sample_groups: (0..n).map(|i| i % 3).collect(),
            groups: ["A", "B", "C"].map(String::from).to_vec(),
            group_colors: Vec::new(),
            group_markers: Vec::new(),
            styling: Default::default(),
            profile_level: String::new(),
            table: CommunityTable::of_features(Vec::new()),
        };
        let matrix =
            DistanceMatrix::from_fn(n, |i, j| ((i % 7) as f64 - (j % 7) as f64).abs() / 7.0);
        let figure = draw_distance_heatmap(
            &community,
            Distance::BrayCurtis,
            &matrix,
            &Options::default(),
        );
        // No names in cells this small, no tooltips for 90,000 cells, but
        // every sample to point at, and cells of one color drawn as one.
        assert!(!texts(&figure).iter().any(|t| t.starts_with("Sample")));
        assert!(!figure.regions.iter().any(|r| r.item.contains(" : ")));
        assert_eq!(
            figure
                .regions
                .iter()
                .filter(|r| r.kind == ItemKind::Sample)
                .count(),
            2 * n
        );
        let rects = figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Rect { .. }))
            .count();
        assert!(rects < n * n / 4, "{rects}");

        let (mut community, matrix) = self::community();
        community.samples.truncate(1);
        assert!(draw_distance_heatmap(
            &community,
            Distance::BrayCurtis,
            &matrix,
            &Options::default()
        )
        .regions
        .is_empty());
        let (mut community, matrix) = self::community();
        community.sample_groups = vec![0; 6];
        let groups = Options {
            cells: Cells::Groups,
            ..Default::default()
        };
        assert!(
            draw_distance_heatmap(&community, Distance::BrayCurtis, &matrix, &groups)
                .regions
                .is_empty()
        );
    }

    /// The note above the plot can be hidden, giving its room to the cells,
    /// and its size chosen.
    #[test]
    fn the_note_above_the_plot_can_be_hidden() {
        let (community, matrix) = community();
        let at = |show_notes: bool, note_font_size: f64| {
            draw_distance_heatmap(
                &community,
                Distance::BrayCurtis,
                &matrix,
                &Options {
                    show_notes,
                    note_font_size,
                    ..Options::default()
                },
            )
        };
        let note = |figure: &Figure| {
            figure.shapes.iter().find_map(|s| match s {
                Shape::Text { text, style, .. } if text.contains("linkage") => Some(style.size),
                _ => None,
            })
        };
        let top = |figure: &Figure| {
            figure
                .regions
                .iter()
                .filter(|r| r.item.contains(" : "))
                .map(|r| r.y)
                .fold(f64::INFINITY, f64::min)
        };
        let (shown, hidden) = (at(true, NOTE_SIZE), at(false, NOTE_SIZE));
        assert_eq!(note(&shown), Some(NOTE_SIZE));
        assert_eq!(note(&hidden), None);
        assert!(top(&hidden) < top(&shown));
        assert_eq!(note(&at(true, 11.0)), Some(11.0));
    }

    /// The color bar goes above, below, left or right of the cells; beside
    /// them it is upright, with its label written upwards along it, and the
    /// figure keeps its size.
    #[test]
    fn the_color_bar_goes_on_any_side() {
        let (community, matrix) = community();
        let label = "Bray-Curtis distance";
        for position in ScalePosition::ALL {
            let figure = draw_distance_heatmap(
                &community,
                Distance::BrayCurtis,
                &matrix,
                &Options {
                    color_scale_position: position,
                    ..Options::default()
                },
            );
            assert_eq!((figure.width, figure.height), (7.0 * INCH, 7.5 * INCH));
            let cells: Vec<&crate::figure::Region> = figure
                .regions
                .iter()
                .filter(|r| r.item.contains(" : "))
                .collect();
            let left = cells.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
            let right = cells.iter().map(|r| r.x + r.width).fold(0.0, f64::max);
            let top = cells.iter().map(|r| r.y).fold(f64::INFINITY, f64::min);
            let bottom = cells.iter().map(|r| r.y + r.height).fold(0.0, f64::max);
            let (x, y, rotation) = figure
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { x, y, text, style } if text == label => {
                        Some((*x, *y, style.rotation))
                    }
                    _ => None,
                })
                .expect("the color bar's label");
            assert_eq!(rotation, if position.is_upright() { 90.0 } else { 0.0 });
            match position {
                ScalePosition::Above => assert!(y < top),
                ScalePosition::Below => assert!(y > bottom),
                ScalePosition::Left => assert!(x < left && y > top && y < bottom),
                ScalePosition::Right => assert!(x > right && y > top && y < bottom),
            }
            // The bar, outlined in black, runs along its side: across, or
            // upright.
            let (width, height) = figure
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Rect {
                        width,
                        height,
                        fill: None,
                        stroke: Some(stroke),
                        ..
                    } if stroke.color == Color::BLACK => Some((*width, *height)),
                    _ => None,
                })
                .expect("the color bar");
            if position.is_upright() {
                assert!(height > 5.0 * width, "{position:?}");
            } else {
                assert!(width > 5.0 * height, "{position:?}");
            }
        }
    }

    /// The legend of the groups goes where it is asked to: outside the
    /// plot, next to what is drawn there; in the plot, in the empty corner
    /// between the trees or on a white box over the trees and cells. The
    /// best place is that corner, or below the plot when the legend does
    /// not fit there.
    #[test]
    fn the_legend_of_groups_goes_where_asked() {
        let (community, matrix) = community();
        let draw = |community: &Community, options: Options| {
            draw_distance_heatmap(community, Distance::BrayCurtis, &matrix, &options)
        };
        // Left, top, right and bottom of the regions chosen.
        let bounds = |regions: Vec<&crate::figure::Region>| {
            (
                regions.iter().map(|r| r.x).fold(f64::INFINITY, f64::min),
                regions.iter().map(|r| r.y).fold(f64::INFINITY, f64::min),
                regions.iter().map(|r| r.x + r.width).fold(0.0, f64::max),
                regions.iter().map(|r| r.y + r.height).fold(0.0, f64::max),
            )
        };
        let cells = |figure: &Figure| {
            bounds(
                figure
                    .regions
                    .iter()
                    .filter(|r| r.item.contains(" : "))
                    .collect(),
            )
        };
        let legend = |figure: &Figure| bounds(figure.legend.iter().collect());
        let backdrops = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter(|s| {
                    matches!(s, Shape::Rect { fill: Some(fill), stroke: Some(_), .. }
                        if *fill == Color::WHITE)
                })
                .count()
        };
        let size = (7.0 * INCH, 7.5 * INCH);
        let plain = draw(&community, Options::default());
        let (left, top, right, bottom) = cells(&plain);
        for position in LegendPosition::ALL {
            let figure = draw(
                &community,
                Options {
                    legend: position,
                    ..Options::default()
                },
            );
            if position == LegendPosition::None {
                assert!(figure.legend.is_empty());
                continue;
            }
            assert_eq!(figure.legend.len(), 2, "{position:?}");
            let (l, t, r, b) = legend(&figure);
            let (cells_left, cells_top, cells_right, cells_bottom) = cells(&figure);
            match position {
                LegendPosition::Above => {
                    assert!(b < cells_top && figure.height > size.1);
                    assert_eq!(figure.width, size.0);
                }
                LegendPosition::Below => {
                    assert!(t > cells_bottom);
                    assert_eq!(figure.width, size.0);
                }
                LegendPosition::Left => {
                    assert!(r < cells_left && figure.width > size.0);
                    assert!(cells_left > left);
                }
                LegendPosition::Right => assert!(l > cells_right),
                _ => {
                    // In the plot the figure and the cells stay as they
                    // are, and the legend is among the trees and cells.
                    assert_eq!((figure.width, figure.height), size, "{position:?}");
                    assert_eq!((cells_left, cells_top), (left, top), "{position:?}");
                    assert!(r <= right && b <= bottom, "{position:?}");
                    // Only the corner between the trees is empty.
                    let clear =
                        matches!(position, LegendPosition::Best | LegendPosition::UpperLeft);
                    assert_eq!(backdrops(&figure), usize::from(!clear), "{position:?}");
                    if clear {
                        assert!(r < left && b < top, "{position:?}");
                    }
                }
            }
            assert!(l >= 0.0 && t >= 0.0 && r <= figure.width && b <= figure.height);
        }
        // Next to the plot, not at the far edge of a figure wider or taller
        // than the plot needs.
        let wide = draw(
            &community,
            Options {
                width: 12.0,
                legend: LegendPosition::Right,
                ..Options::default()
            },
        );
        assert_eq!(wide.width, 12.0 * INCH);
        assert!(legend(&wide).0 < cells(&wide).2 + INCH);
        let tall = draw(
            &community,
            Options {
                height: 12.0,
                legend: LegendPosition::Below,
                ..Options::default()
            },
        );
        assert_eq!(tall.height, 12.0 * INCH);
        assert!(legend(&tall).1 < cells(&tall).3 + 1.5 * INCH);

        // The heatmap of groups has the legend too.
        let groups = draw(
            &community,
            Options {
                cells: Cells::Groups,
                ..Options::default()
            },
        );
        assert_eq!(groups.legend.len(), 2);
        let none = draw(
            &community,
            Options {
                cells: Cells::Groups,
                legend: LegendPosition::None,
                ..Options::default()
            },
        );
        assert!(none.legend.is_empty());

        // A legend too large for the corner, or no trees: below the plot.
        let mut long = community.clone();
        long.groups = vec![
            "A group with a long name".to_string(),
            "Another group with a long name".to_string(),
        ];
        let figure = draw(&long, Options::default());
        assert!(legend(&figure).1 > cells(&figure).3);
        assert_eq!(backdrops(&figure), 0);
        let figure = draw(
            &community,
            Options {
                order: Order::Groups,
                ..Options::default()
            },
        );
        assert!(legend(&figure).1 > cells(&figure).3);
    }

    /// The strips of the groups' colors can be left out: the trees then
    /// meet the cells, which have their room, and no legend is drawn.
    #[test]
    fn the_strips_of_group_colors_can_be_hidden() {
        let (community, matrix) = community();
        let draw = |options: Options| {
            draw_distance_heatmap(&community, Distance::BrayCurtis, &matrix, &options)
        };
        // Filled rectangles of the first group's color: its strips and
        // its entry of the legend.
        let color = community.group_color(0);
        let of_group = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Rect { fill: Some(fill), .. } if *fill == color))
                .count()
        };
        let cell = |figure: &Figure| {
            figure
                .regions
                .iter()
                .find(|r| r.item.contains(" : "))
                .map(|r| r.width)
                .expect("a cell")
        };
        for cells in [Cells::Samples, Cells::Groups] {
            let shown = draw(Options {
                cells,
                ..Options::default()
            });
            let hidden = draw(Options {
                cells,
                show_group_colors: false,
                ..Options::default()
            });
            assert!(of_group(&shown) >= 2, "{cells:?}");
            assert_eq!(of_group(&hidden), 0, "{cells:?}");
            assert!(hidden.legend.is_empty(), "{cells:?}");
            assert!(cell(&hidden) > cell(&shown), "{cells:?}");
            assert_eq!((hidden.width, hidden.height), (shown.width, shown.height));
        }
    }

    #[test]
    fn the_legend_can_give_the_sizes_of_the_groups() {
        let (community, matrix) = community();
        let written = |show_group_sizes| {
            texts(&draw_distance_heatmap(
                &community,
                Distance::BrayCurtis,
                &matrix,
                &Options {
                    legend: LegendPosition::Right,
                    show_group_colors: true,
                    show_group_sizes,
                    ..Options::default()
                },
            ))
        };
        let plain = written(false);
        assert!(plain.contains(&"A".to_string()), "{plain:?}");
        let sized = written(true);
        let groups = &community.groups;
        for (g, name) in groups.iter().enumerate() {
            let size = community.sample_groups.iter().filter(|&&s| s == g).count();
            assert!(sized.contains(&format!("{name} ({size})")), "{sized:?}");
        }
    }

    /// With a row and a column for each group, the names beside the rows
    /// and beneath the columns carry the sizes too, with or without the
    /// legend and the strips of group colors; what the areas stand for,
    /// and their tooltips, keep the plain names.
    #[test]
    fn rows_and_columns_of_groups_can_give_their_sizes() {
        let (community, matrix) = community();
        let drawn = |show_group_sizes, show_group_colors| {
            draw_distance_heatmap(
                &community,
                Distance::BrayCurtis,
                &matrix,
                &Options {
                    cells: Cells::Groups,
                    legend: LegendPosition::Right,
                    show_group_colors,
                    show_group_sizes,
                    ..Options::default()
                },
            )
        };
        let count =
            |figure: &Figure, wanted: &str| texts(figure).iter().filter(|t| *t == wanted).count();
        for (g, name) in community.groups.iter().enumerate() {
            let size = community.sample_groups.iter().filter(|&&s| s == g).count();
            let sized = format!("{name} ({size})");
            // A row, a column and the legend; without the colors, no legend.
            for (colors, times) in [(true, 3), (false, 2)] {
                let plain = drawn(false, colors);
                assert_eq!(count(&plain, name), times, "{name}");
                assert_eq!(count(&plain, &sized), 0, "{name}");
                let with_sizes = drawn(true, colors);
                assert_eq!(count(&with_sizes, &sized), times, "{name}");
                assert_eq!(count(&with_sizes, name), 0, "{name}");
                assert!(with_sizes.regions.iter().any(|r| r.item == *name));
                assert!(!with_sizes
                    .regions
                    .iter()
                    .any(|r| r.item == sized || r.tooltip.contains(&sized)));
            }
        }
        // The longer names are given their room: inside the figure.
        let with_sizes = drawn(true, true);
        for shape in &with_sizes.shapes {
            if let Shape::Text { x, y, .. } = shape {
                assert!(*x >= 0.0 && *x <= with_sizes.width);
                assert!(*y >= 0.0 && *y <= with_sizes.height);
            }
        }
    }

    /// The box of each piece of text reading `name`.
    fn boxes(figure: &Figure, name: &str) -> Vec<(f64, f64, f64, f64)> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { x, y, text, style } if text == name => {
                    Some(crate::axes::text_box(*x, *y, text, style))
                }
                _ => None,
            })
            .collect()
    }

    /// The cells: their left, top, right and bottom.
    fn cells(figure: &Figure) -> (f64, f64, f64, f64) {
        let cells = figure.regions.iter().filter(|r| r.item.contains(" : "));
        cells.fold(
            (f64::INFINITY, f64::INFINITY, 0.0, 0.0),
            |(left, top, right, bottom): (f64, f64, f64, f64), r| {
                (
                    left.min(r.x),
                    top.min(r.y),
                    right.max(r.x + r.width),
                    bottom.max(r.y + r.height),
                )
            },
        )
    }

    /// The names of the rows go left or right of the cells and those of
    /// the columns above or below them, each on its own, or are left out.
    /// On the tree's side they are between the tree and the cells.
    #[test]
    fn the_names_of_rows_and_columns_go_on_the_side_chosen() {
        let (community, matrix) = community();
        let drawn = |row_labels: RowLabels, column_labels: ColumnLabels, angle: Option<f64>| {
            crate::axes::fitting(|| {
                draw_distance_heatmap(
                    &community,
                    Distance::BrayCurtis,
                    &matrix,
                    &Options {
                        row_labels,
                        column_labels,
                        label_angle: angle,
                        ..Options::default()
                    },
                )
            })
        };
        // The tree beside the rows ends this far left of the cells, and
        // the one above the columns this far above them.
        let trees = |figure: &Figure| {
            let (left, top, ..) = cells(figure);
            let lines = figure.shapes.iter().filter_map(|s| match s {
                Shape::Line { points, .. } => Some((
                    points.iter().map(|p| p.0).fold(0.0, f64::max),
                    points.iter().map(|p| p.1).fold(0.0, f64::max),
                )),
                _ => None,
            });
            lines.fold((0.0, 0.0), |(beside, above): (f64, f64), (x, y)| {
                (
                    if x < left { beside.max(x) } else { beside },
                    if y < top { above.max(y) } else { above },
                )
            })
        };
        for angle in [None, Some(0.0), Some(45.0)] {
            for rows in RowLabels::ALL {
                for columns in ColumnLabels::ALL {
                    let figure = drawn(rows, columns, angle);
                    let what = format!("{rows:?} {columns:?} {angle:?}");
                    let (left, top, right, bottom) = cells(&figure);
                    // Each sample is named once for its row and once for
                    // its column, where those are named.
                    let named = boxes(&figure, "S4");
                    let beside: Vec<_> =
                        named.iter().filter(|b| b.1 > top && b.3 < bottom).collect();
                    let beyond: Vec<_> = named
                        .iter()
                        .filter(|b| b.3 <= top + 0.5 || b.1 >= bottom - 0.5)
                        .collect();
                    assert_eq!(
                        (beside.len(), beyond.len()),
                        (
                            usize::from(rows != RowLabels::None),
                            usize::from(columns != ColumnLabels::None)
                        ),
                        "{what}: {named:?}"
                    );
                    let (tree_beside, tree_above) = trees(&figure);
                    match rows {
                        RowLabels::Left => {
                            let name = beside[0];
                            assert!(name.2 < left, "{what}: {name:?} {left}");
                            // Right of the tree.
                            assert!(name.0 > tree_beside - 0.5, "{what}: {name:?} {tree_beside}");
                        }
                        RowLabels::Right => assert!(beside[0].0 > right, "{what}"),
                        RowLabels::None => {}
                    }
                    match columns {
                        ColumnLabels::Top => {
                            let name = beyond[0];
                            assert!(name.3 < top + 0.5, "{what}: {name:?} {top}");
                            // Beneath the tree.
                            assert!(name.1 > tree_above - 0.5, "{what}: {name:?} {tree_above}");
                        }
                        ColumnLabels::Bottom => assert!(beyond[0].1 > bottom - 0.5, "{what}"),
                        ColumnLabels::None => {}
                    }
                    // Everything inside the figure, which keeps its size
                    // one way at least.
                    let (l, t, r, b) = crate::axes::content_bounds(&figure).unwrap();
                    assert!(
                        l >= 7.0 && t >= 7.0 && r <= figure.width - 7.0 && b <= figure.height - 7.0,
                        "{what}: {l} {t} {r} {b} in {} by {}",
                        figure.width,
                        figure.height
                    );
                    // The areas that stand for the samples are where the
                    // names are.
                    for area in figure.regions.iter().filter(|r| r.item == "S4") {
                        let inside = area.x >= left - 0.5
                            && area.x + area.width <= right + 0.5
                            && area.y >= top - 0.5
                            && area.y + area.height <= bottom + 0.5;
                        assert!(!inside || area.width == 0.0 || area.height == 0.0, "{what}");
                    }
                }
            }
        }
        // Names that are left out give their room to the cells.
        let side = |figure: &Figure| cells(figure).2 - cells(figure).0;
        let both = drawn(RowLabels::Right, ColumnLabels::Bottom, None);
        let neither = drawn(RowLabels::None, ColumnLabels::None, None);
        assert!(side(&neither) > side(&both) + 5.0);
        // On the left the names take the same room as on the right.
        let left = drawn(RowLabels::Left, ColumnLabels::Bottom, None);
        assert!((side(&left) - side(&both)).abs() < 1.0);
    }

    /// The columns of samples can be named by a metadata field; the rows
    /// keep the samples' names, and pointing at a column's name gives both.
    #[test]
    fn the_columns_can_be_named_by_a_metadata_field() {
        let (community, matrix) = community();
        let sites = FieldLabels {
            field: "Site".to_string(),
            values: [
                "North",
                "North",
                "East",
                "East",
                "",
                "A far longer site name",
            ]
            .map(String::from)
            .to_vec(),
        };
        let drawn = |cells: Cells, labels: Option<&FieldLabels>| {
            draw_distance_heatmap_labelled(
                &community,
                Distance::BrayCurtis,
                &matrix,
                labels,
                &Options {
                    cells,
                    ..Options::default()
                },
            )
        };
        let figure = drawn(Cells::Samples, Some(&sites));
        let (_, top, _, bottom) = cells(&figure);
        // Each sample's name once, beside its row; each site beneath the
        // columns of its samples.
        for sample in &community.samples {
            let named = boxes(&figure, sample);
            assert_eq!(named.len(), 1, "{sample}");
            assert!(named[0].1 > top && named[0].3 < bottom, "{sample}");
        }
        for (site, count) in [("North", 2), ("East", 2), ("A far longer site name", 1)] {
            let named = boxes(&figure, site);
            assert_eq!(named.len(), count, "{site}");
            assert!(named.iter().all(|b| b.1 > bottom - 0.5), "{site}");
        }
        // The room beneath the columns is that of the longest site.
        let plain = drawn(Cells::Samples, None);
        assert!(cells(&figure).3 - top < cells(&plain).3 - cells(&plain).1 - 20.0);
        // The areas of a sample: its row's says the sample and its group,
        // its column's the site as well; a sample with no value has none.
        let tips = |figure: &Figure, sample: &str| -> Vec<String> {
            let areas = figure.regions.iter().filter(|r| r.item == sample);
            areas.map(|r| r.tooltip.clone()).collect()
        };
        assert_eq!(
            tips(&figure, "S1"),
            ["S1\nGroup: A", "S1\nGroup: A\nSite: North"]
        );
        assert_eq!(tips(&figure, "S5"), ["S5\nGroup: B", "S5\nGroup: B"]);
        // Columns of groups are named by the groups, and labels that are
        // not one for each sample are not used.
        let groups = drawn(Cells::Groups, Some(&sites));
        assert!(!texts(&groups).iter().any(|t| t == "North"));
        // (Its row, its column and the legend.)
        assert_eq!(boxes(&groups, "A").len(), 3);
        let short = FieldLabels {
            field: "Site".to_string(),
            values: vec!["North".to_string()],
        };
        assert_eq!(drawn(Cells::Samples, Some(&short)), plain);
    }
}
