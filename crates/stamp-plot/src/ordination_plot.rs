//! Ordination plots (PCoA, NMDS, db-RDA and CCA): samples placed on the
//! first axes of an ordination, in up to three panels, colored and shaped
//! by group or by metadata, with the explanatory variables of a
//! constrained ordination drawn over them (arrows for numbers, centroids
//! for categories). The ordination itself is computed elsewhere
//! (`community_plots`).

use crate::axes::{
    group_color, marker_legend_at, marker_styled, repeated_colors_note, scaled_ticks,
    swatch_legend_at, swatch_legend_origin, swatch_legend_size, x_axis, y_axis, y_axis_width,
    Frame, LabelRotation, LegendPosition, Marker, AXES_COLOR, INCH,
};
use crate::axis::Ticks;
use crate::figure::{Color, Figure, Stroke};
use crate::heatmap::ColorMap;
use crate::ordination_style::{
    category_counts, draw_legend, legend_size, short_number, ColorScale, ColorSource, DrawOrder,
    LegendItem, SampleColors, ShapePlan, Styling, ValueScale, NO_VALUE_COLOR,
};

/// The explanatory variables of a constrained ordination, drawn over its
/// samples.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Biplot {
    /// Numeric variables, drawn as arrows from the origin.
    pub arrows: Vec<BiplotItem>,
    /// Categories, drawn as crosses at the centroids of their samples.
    pub centroids: Vec<BiplotItem>,
}

/// A variable or category of a [`Biplot`].
#[derive(Debug, Clone, PartialEq)]
pub struct BiplotItem {
    pub name: String,
    /// The end of the arrow or the centroid, on each axis. Arrows are
    /// stretched together to fit each panel; centroids are in the units of
    /// the samples.
    pub position: Vec<f64>,
    pub tooltip: String,
}

/// The color of the arrows and centroids of the explanatory variables.
pub const BIPLOT_COLOR: Color = Color::rgb(31, 78, 145);

/// The gap between the tip of an arrow and its name, in points.
const LABEL_GAP: f64 = 3.0;

/// The shortest an axis is drawn at a fixed scale, as a share of the
/// longest.
const SHORTEST_AXIS: f64 = 0.25;

/// The share of the way to the edge of a panel that the longest arrow
/// reaches.
const ARROW_REACH: f64 = 0.8;

/// The names of `count` axes: `prefix` and a number.
pub fn numbered_axes(prefix: &str, count: usize) -> Vec<String> {
    (1..=count).map(|i| format!("{prefix}{i}")).collect()
}

/// A sample with its group.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub name: String,
    /// Index of the sample's group in [`Data::groups`].
    pub group: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub samples: Vec<Sample>,
    pub groups: Vec<String>,
    /// Color of each group; groups beyond the list use the default palette.
    pub group_colors: Vec<Color>,
    /// Marker of each group, for a caller that gives the groups shapes of
    /// their own (so that a group keeps its shape when others are left
    /// out); groups beyond the list take theirs by their place.
    pub group_markers: Vec<Marker>,
    /// What colors and shapes the samples, if not only their groups.
    pub styling: Styling,
}

impl Data {
    /// Marker of the group at `index`, when the groups have their own.
    pub fn group_marker(&self, index: usize) -> Marker {
        self.group_markers
            .get(index)
            .copied()
            .unwrap_or_else(|| Marker::for_group(index))
    }

    /// Color of the group at `index`.
    pub fn group_color(&self, index: usize) -> Color {
        self.group_colors
            .get(index)
            .copied()
            .unwrap_or_else(|| group_color(index))
    }
}

/// Appearance of an ordination plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    /// Area of the markers, in square points.
    pub marker_size: f64,
    /// Show the third component against the second, beside the main panel.
    pub show_pc3_vs_pc2: bool,
    /// Show the first component against the third, beneath the main panel.
    pub show_pc1_vs_pc3: bool,
    /// Draw the tick labels of the PC3 axis beside the main panel at an
    /// angle.
    pub rotate_pc3_labels: bool,
    /// Give every axis the same length per unit of distance, so that
    /// distances between samples compare across panels. The height of the
    /// figure then follows from its width.
    pub fixed_scale: bool,
    /// Give each group its own marker shape as well as its own color.
    pub unique_shapes: bool,
    pub legend: LegendPosition,
    /// Write the notes above the plot (the distance, the stress and the
    /// tests).
    pub show_notes: bool,
    /// Size of the notes above the plot (the distance and the community
    /// tests, for PCoA and NMDS), in points.
    pub note_font_size: f64,
    /// What colors the samples: their group (the default), a metadata
    /// field, or a feature's relative abundance. Resolved into
    /// [`Data::styling`] by [`crate::ordination_style::resolve`].
    pub color_by: ColorSource,
    /// A categorical metadata field that gives the samples their marker
    /// shapes (`None`: by group if `unique_shapes`, else circles).
    pub shape_by: Option<String>,
    /// The color scale and how numbers are placed on it, when the samples
    /// are colored by a number.
    pub color_map: ColorMap,
    pub color_scale: ColorScale,
    /// Ends of the color scale set by hand; otherwise it runs from the
    /// smallest value to the largest.
    pub color_limits: Option<(f64, f64)>,
    /// Which samples are drawn on top when colored by a number.
    pub draw_order: DrawOrder,
    /// Opacity of the markers, from 0 (invisible) to 1.
    pub opacity: f64,
    /// Draw the explanatory variables of a constrained ordination.
    pub show_variables: bool,
    /// Write the names of the explanatory variables beside their arrows
    /// and centroids.
    pub label_variables: bool,
    /// Size of the names of the explanatory variables, in points.
    pub variable_font_size: f64,
    /// What is drawn around the samples of each group.
    pub group_outline: GroupOutline,
    /// The share of a group's samples its ellipse is expected to hold, if
    /// they are spread as a normal distribution: 0.95, say.
    pub ellipse_coverage: f64,
    /// Write each sample's name beside its marker.
    pub label_samples: bool,
    /// Size of the names of the samples, in points.
    pub label_font_size: f64,
    /// Shorten the names of the samples to this many characters.
    pub truncate_labels: Option<usize>,
    /// Write the number of samples after the name of each group, and of
    /// each value of a field that colors or shapes the samples, in the
    /// legend: "Greenland (7)".
    pub show_group_sizes: bool,
}

/// What is drawn around the samples of each group, in each panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum GroupOutline {
    #[default]
    None,
    /// The ellipse of the group's covariance about its centroid, scaled
    /// to hold a share of a normal distribution
    /// ([`Options::ellipse_coverage`]); for groups of three samples or more.
    Ellipse,
    /// The convex hull: the smallest outline without dents that holds
    /// every sample of the group.
    Hull,
}

impl GroupOutline {
    pub const ALL: [GroupOutline; 3] = [
        GroupOutline::None,
        GroupOutline::Ellipse,
        GroupOutline::Hull,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GroupOutline::None => "None",
            GroupOutline::Ellipse => "Ellipses",
            GroupOutline::Hull => "Convex hulls",
        }
    }
}

/// A point of a plot: its x and y.
pub type Point = (f64, f64);

/// The ellipse of the covariance of `points` about their centroid, scaled
/// to hold `coverage` of a normal distribution with that covariance: the
/// points at a squared Mahalanobis distance of the chi-squared quantile
/// with two degrees of freedom, `-2 ln(1 - coverage)` (as `ordiellipse(kind
/// = "sd", conf = coverage)` of the R package vegan draws). Returns the
/// centroid, and the outline as `steps` points; `None` for fewer than
/// three points, or points on one line.
pub fn covariance_ellipse(
    points: &[(f64, f64)],
    coverage: f64,
    steps: usize,
) -> Option<(Point, Vec<Point>)> {
    let n = points.len() as f64;
    if points.len() < 3 {
        return None;
    }
    let (mx, my) = (
        points.iter().map(|p| p.0).sum::<f64>() / n,
        points.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    for &(x, y) in points {
        sxx += (x - mx) * (x - mx);
        sxy += (x - mx) * (y - my);
        syy += (y - my) * (y - my);
    }
    let (sxx, sxy, syy) = (sxx / (n - 1.0), sxy / (n - 1.0), syy / (n - 1.0));
    // The Cholesky factor of the covariance turns a circle into the
    // ellipse.
    let l11 = sxx.sqrt();
    // Also refuses a variance that is not a number.
    if l11.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let l21 = sxy / l11;
    let rest = syy - l21 * l21;
    if rest.partial_cmp(&(syy * 1e-12)) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let l22 = rest.sqrt();
    let radius = (-2.0 * (1.0 - coverage.clamp(0.01, 0.999)).ln()).sqrt();
    let outline = (0..steps.max(8))
        .map(|i| {
            let (sin, cos) = (std::f64::consts::TAU * i as f64 / steps.max(8) as f64).sin_cos();
            (
                mx + radius * l11 * cos,
                my + radius * (l21 * cos + l22 * sin),
            )
        })
        .collect();
    Some(((mx, my), outline))
}

/// The convex hull of `points`, in order around it (Andrew's monotone
/// chain). Fewer than three different points, or points on one line, give
/// the points at its ends.
pub fn convex_hull(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut sorted: Vec<(f64, f64)> = points
        .iter()
        .copied()
        .filter(|p| p.0.is_finite() && p.1.is_finite())
        .collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut hull: Vec<(f64, f64)> = Vec::new();
    for pass in 0..2 {
        let start = hull.len();
        let points: Box<dyn Iterator<Item = &(f64, f64)>> = if pass == 0 {
            Box::new(sorted.iter())
        } else {
            Box::new(sorted.iter().rev())
        };
        for &point in points {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0
            {
                hull.pop();
            }
            hull.push(point);
        }
        // The last point of each half starts the other.
        hull.pop();
    }
    hull
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 6.0,
            marker_size: 30.0,
            show_pc3_vs_pc2: true,
            show_pc1_vs_pc3: true,
            rotate_pc3_labels: true,
            fixed_scale: true,
            unique_shapes: true,
            legend: LegendPosition::None,
            show_notes: true,
            note_font_size: crate::axes::NOTE_SIZE,
            color_by: ColorSource::Group,
            shape_by: None,
            color_map: ColorMap::Viridis,
            color_scale: ColorScale::Linear,
            color_limits: None,
            draw_order: DrawOrder::HighOnTop,
            opacity: 1.0,
            show_variables: true,
            label_variables: true,
            variable_font_size: 9.0,
            group_outline: GroupOutline::None,
            ellipse_coverage: 0.95,
            label_samples: false,
            label_font_size: crate::axes::NOTE_SIZE,
            truncate_labels: Some(20),
            show_group_sizes: false,
        }
    }
}

/// How one sample is drawn.
struct Look {
    shape: Marker,
    fill: Option<Color>,
    edge: Stroke,
    area: f64,
    tooltip: String,
}

/// The name and samples of each entry of a legend, in order.
type Members = Vec<(String, Vec<String>)>;

/// The colors, shapes and tooltips of the samples, the order to draw them
/// in, and the legend beside the plot (empty for a plot colored and shaped
/// only by group, whose legend goes inside the frame) with the name and
/// samples of each of its entries.
fn looks(data: &Data, options: &Options) -> (Vec<Look>, Vec<usize>, Vec<LegendItem>, Members) {
    let styling = &data.styling;
    let alpha = (options.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let with_alpha = |c: Color| Color { a: alpha, ..c };
    let edge = Stroke::solid(with_alpha(Color::BLACK), 0.75);
    let names = || data.samples.iter().map(|s| s.name.as_str());
    let group_name = |group: usize| data.groups.get(group).map(String::as_str).unwrap_or("");
    let mut items = Vec::new();
    // The samples of each entry of the legend, in order.
    let mut color_members: Members = Vec::new();
    let mut shape_members: Members = Vec::new();
    let samples_where = |keep: &dyn Fn(&Sample) -> bool| -> Vec<String> {
        data.samples
            .iter()
            .filter(|s| keep(s))
            .map(|s| s.name.clone())
            .collect()
    };
    // A group, or a value of a field, as the legend names it.
    let named = |name: &str, samples: usize| {
        crate::axes::group_label(name, None, options.show_group_sizes.then_some(samples))
    };
    let no_value_entry = |count: usize, shape: Marker| LegendItem::Entry {
        shape,
        fill: None,
        edge: NO_VALUE_COLOR,
        label: format!("No value ({count})"),
    };

    // Colors: a color per sample, or `None` for a sample without a value.
    let mut fills: Vec<Option<Color>> = Vec::new();
    let mut color_text: Vec<Option<String>> = vec![None; data.samples.len()];
    let mut sort_keys: Option<Vec<f64>> = None;
    let mut color_items = Vec::new();
    match &styling.color {
        SampleColors::Group => {
            fills = data
                .samples
                .iter()
                .map(|s| Some(data.group_color(s.group)))
                .collect();
            color_items.push(LegendItem::Title(styling.group_label().to_string()));
            for (i, group) in data.groups.iter().enumerate() {
                let samples = samples_where(&|s| s.group == i);
                let label = named(group, samples.len());
                color_items.push(LegendItem::Entry {
                    shape: Marker::Circle,
                    fill: Some(data.group_color(i)),
                    edge: Color::BLACK,
                    label: label.clone(),
                });
                color_members.push((label, samples));
            }
        }
        SampleColors::Categories { label, values } => {
            let counts = category_counts(names(), values);
            let categories: Vec<&String> = counts.keys().collect();
            for sample in &data.samples {
                let category = values.get(&sample.name);
                fills
                    .push(category.map(|c| {
                        group_color(categories.iter().position(|k| *k == c).unwrap_or(0))
                    }));
            }
            for (i, sample) in data.samples.iter().enumerate() {
                color_text[i] = Some(format!(
                    "{label}: {}",
                    values.get(&sample.name).map_or("no value", String::as_str)
                ));
            }
            color_items.push(LegendItem::Title(label.clone()));
            for (i, (category, count)) in counts.iter().enumerate() {
                color_items.push(LegendItem::Entry {
                    shape: Marker::Circle,
                    fill: Some(group_color(i)),
                    edge: Color::BLACK,
                    label: named(category, *count),
                });
                color_members.push((
                    named(category, *count),
                    samples_where(&|s| values.get(&s.name) == Some(category)),
                ));
            }
            let missing = fills.iter().filter(|f| f.is_none()).count();
            if missing > 0 {
                color_items.push(no_value_entry(missing, Marker::Circle));
                color_members.push((
                    format!("No value ({missing})"),
                    samples_where(&|s| !values.contains_key(&s.name)),
                ));
            }
            if let Some(note) = repeated_colors_note(counts.len()) {
                color_items.push(LegendItem::Note(note.replace("groups", "values")));
            }
        }
        SampleColors::Values { label, values } => {
            let raw: Vec<Option<f64>> = names().map(|n| values.get(n).copied()).collect();
            let present: Vec<f64> = raw.iter().flatten().copied().collect();
            let scale = ValueScale::new(&present, options.color_scale, options.color_limits);
            fills = raw
                .iter()
                .map(|v| v.map(|v| options.color_map.color(scale.fraction(v))))
                .collect();
            for (i, v) in raw.iter().enumerate() {
                color_text[i] = Some(format!(
                    "{label}: {}",
                    v.map_or("no value".to_string(), short_number)
                ));
            }
            sort_keys = Some(raw.iter().map(|v| v.unwrap_or(f64::NAN)).collect());
            color_items.extend(scale.legend(label, options.color_map));
            let missing = raw.iter().filter(|v| v.is_none()).count();
            if missing > 0 {
                color_items.push(no_value_entry(missing, Marker::Circle));
                color_members.push((
                    format!("No value ({missing})"),
                    samples_where(&|s| !values.contains_key(&s.name)),
                ));
            }
        }
    }

    // Shapes: from the field asked for, else by group if wanted.
    let mut shapes = vec![Marker::Circle; data.samples.len()];
    let mut shape_text: Vec<Option<String>> = vec![None; data.samples.len()];
    let mut shape_items = Vec::new();
    // Colored by something else, the groups keep their own shapes (if
    // wanted), treated like a shape field.
    let group_shapes =
        (styling.shape.is_none() && options.unique_shapes && styling.color != SampleColors::Group)
            .then(|| crate::ordination_style::SampleShapes {
                label: styling.group_label().to_string(),
                values: data
                    .samples
                    .iter()
                    .map(|s| (s.name.clone(), group_name(s.group).to_string()))
                    .collect(),
            });
    // The groups' own markers, where the plot was given them and no two
    // groups share one; otherwise the groups are shaped as the values of a
    // field are.
    let own_markers = group_shapes.is_some()
        && data.group_markers.len() >= data.groups.len()
        && (0..data.groups.len())
            .all(|a| (0..a).all(|b| data.group_markers[a] != data.group_markers[b]));
    if own_markers {
        shape_items.push(LegendItem::Title(styling.group_label().to_string()));
        for (group, name) in data.groups.iter().enumerate() {
            let samples = samples_where(&|s| s.group == group);
            if samples.is_empty() {
                continue;
            }
            let label = named(name, samples.len());
            shape_items.push(LegendItem::Entry {
                shape: data.group_markers[group],
                fill: Some(crate::ordination_style::SHAPE_FILL),
                edge: Color::BLACK,
                label: label.clone(),
            });
            shape_members.push((label, samples));
        }
        for (i, sample) in data.samples.iter().enumerate() {
            shapes[i] = data.group_marker(sample.group);
        }
    } else if let Some(field) = styling.shape.as_ref().or(group_shapes.as_ref()) {
        let counts = category_counts(names(), &field.values);
        let missing = names().filter(|n| !field.values.contains_key(*n)).count();
        let plan = ShapePlan::new(&counts, missing);
        for (i, sample) in data.samples.iter().enumerate() {
            let value = field.values.get(&sample.name);
            shapes[i] = plan.shape(value);
            if group_shapes.is_none() {
                shape_text[i] = Some(format!(
                    "{}: {}",
                    field.label,
                    value.map_or("no value", String::as_str)
                ));
            }
        }
        shape_items = plan.legend(&field.label, &counts, missing, &named);
        for item in &shape_items {
            if let LegendItem::Entry { shape, label, .. } = item {
                let samples = samples_where(&|s| plan.shape(field.values.get(&s.name)) == *shape);
                shape_members.push((label.clone(), samples));
            }
        }
    } else if options.unique_shapes {
        for (i, sample) in data.samples.iter().enumerate() {
            shapes[i] = data.group_marker(sample.group);
        }
    }
    let looks = data
        .samples
        .iter()
        .enumerate()
        .map(|(i, sample)| {
            let mut tooltip = format!("{}\n{}", sample.name, group_name(sample.group));
            for extra in [&color_text[i], &shape_text[i]].into_iter().flatten() {
                tooltip.push('\n');
                tooltip.push_str(extra);
            }
            match fills[i] {
                Some(fill) => Look {
                    shape: shapes[i],
                    fill: Some(with_alpha(fill)),
                    edge,
                    area: options.marker_size,
                    tooltip,
                },
                // Without a value: small, hollow and grey.
                None => Look {
                    shape: shapes[i],
                    fill: None,
                    edge: Stroke::solid(with_alpha(NO_VALUE_COLOR), 0.75),
                    area: options.marker_size * 0.5,
                    tooltip,
                },
            }
        })
        .collect();

    // Samples without a value first, then by value as asked.
    let mut order: Vec<usize> = (0..data.samples.len()).collect();
    order.sort_by_key(|&i| fills[i].is_some());
    if let Some(keys) = &sort_keys {
        match options.draw_order {
            DrawOrder::HighOnTop => order.sort_by(|&a, &b| {
                fills[a]
                    .is_some()
                    .cmp(&fills[b].is_some())
                    .then(keys[a].total_cmp(&keys[b]))
            }),
            DrawOrder::LowOnTop => order.sort_by(|&a, &b| {
                fills[a]
                    .is_some()
                    .cmp(&fills[b].is_some())
                    .then(keys[b].total_cmp(&keys[a]))
            }),
            DrawOrder::AsGiven => {}
        }
    }

    let mut members = Vec::new();
    if styling.is_extended() {
        items.extend(color_items);
        members.extend(color_members);
        if !shape_items.is_empty() {
            items.push(LegendItem::Gap);
            items.extend(shape_items);
            members.extend(shape_members);
        }
    }
    (looks, order, items, members)
}

/// Draw samples at positions found by any ordination: `positions[sample]`
/// holds the coordinates of the sample of `data` with the same index, and
/// `variance_fractions` the share of the variation each axis accounts for.
/// `axes` names the axes, `notes` are written above the plot, one to a
/// line, and `biplot` is drawn over the samples.
pub fn plot_ordination(
    data: &Data,
    positions: &[Vec<f64>],
    variance_fractions: &[f64],
    axes: &[String],
    notes: &[String],
    biplot: &Biplot,
    options: &Options,
) -> Figure {
    crate::axes::fitted(|| {
        plot_ordination_unfitted(
            data,
            positions,
            variance_fractions,
            axes,
            notes,
            biplot,
            options,
        )
    })
}

/// [`plot_ordination`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn plot_ordination_unfitted(
    data: &Data,
    positions: &[Vec<f64>],
    variance_fractions: &[f64],
    axes: &[String],
    notes: &[String],
    biplot: &Biplot,
    options: &Options,
) -> Figure {
    if positions.len() != data.samples.len() {
        return Figure::message("Degenerate plot: the ordination does not match the samples");
    }
    // As given (the notes are wrapped below), to draw the plot again.
    let given_notes = notes;
    // Samples the ordination left out (a CCA leaves out samples with
    // nothing in any feature) have no position, and are not drawn.
    let placed = |s: usize| positions[s].iter().all(|x| x.is_finite());
    if !(0..positions.len()).all(placed) {
        let kept: Vec<usize> = (0..positions.len()).filter(|&s| placed(s)).collect();
        let data = Data {
            samples: kept.iter().map(|&s| data.samples[s].clone()).collect(),
            ..data.clone()
        };
        let positions: Vec<Vec<f64>> = kept.iter().map(|&s| positions[s].clone()).collect();
        return plot_ordination(
            &data,
            &positions,
            variance_fractions,
            axes,
            notes,
            biplot,
            options,
        );
    }
    let components = variance_fractions.len().min(axes.len());
    if components < 2 {
        return Figure::message("Degenerate plot: the samples vary along a single direction.");
    }
    let (looks, order, mut items, entry_samples) = looks(data, options);
    if options.legend == LegendPosition::None {
        items.clear();
    }
    let beside = options.show_pc3_vs_pc2 && components >= 3;
    let beneath = options.show_pc1_vs_pc3 && components >= 3;
    let coordinate = |sample: usize, component: usize| positions[sample][component];
    // An ordination with no share of the variation per axis (NMDS) gives
    // `NaN`, and its axes are named only.
    let label = |component: usize| {
        let fraction = variance_fractions[component];
        if fraction.is_nan() {
            axes[component].clone()
        } else {
            format!("{} ({:.1}%)", axes[component], fraction * 100.0)
        }
    };
    let biplot = if options.show_variables {
        biplot
    } else {
        &Biplot::default()
    };
    // The samples of each group, for what is drawn around them.
    let members: Vec<Vec<usize>> = if options.group_outline == GroupOutline::None {
        Vec::new()
    } else {
        (0..data.groups.len())
            .map(|group| {
                (0..data.samples.len())
                    .filter(|&s| data.samples[s].group == group)
                    .collect()
            })
            .collect()
    };
    let ticks_for = |component: usize| {
        let values = (0..data.samples.len()).map(|s| coordinate(s, component));
        let (mut low, mut high) =
            values.fold((0.0f64, 0.0f64), |(lo, hi), v| (lo.min(v), hi.max(v)));
        // An ellipse reaches, along an axis, the radius of the ellipse
        // times the group's standard deviation there from its mean,
        // whatever the other axis of the panel: the axis makes room.
        if options.group_outline == GroupOutline::Ellipse {
            let radius = (-2.0 * (1.0 - options.ellipse_coverage.clamp(0.01, 0.999)).ln()).sqrt();
            for group in members.iter().filter(|m| m.len() >= 3) {
                let n = group.len() as f64;
                let mean = group.iter().map(|&s| coordinate(s, component)).sum::<f64>() / n;
                let sd = (group
                    .iter()
                    .map(|&s| (coordinate(s, component) - mean).powi(2))
                    .sum::<f64>()
                    / (n - 1.0))
                    .sqrt();
                if sd.is_finite() {
                    low = low.min(mean - radius * sd);
                    high = high.max(mean + radius * sd);
                }
            }
        }
        let pad = (high - low) * 0.05;
        Ticks::inside(low - pad, high + pad)
    };
    let mut ticks: Vec<Ticks> = (0..if beside || beneath { 3 } else { 2 })
        .map(ticks_for)
        .collect();
    if options.fixed_scale {
        // At one length per unit, an axis along which the samples hardly
        // spread (a second constrained axis, say) would make a panel too
        // thin to see: it is given empty room on both sides instead.
        let widest = ticks.iter().map(|t| t.max - t.min).fold(0.0, f64::max);
        let least = widest * SHORTEST_AXIS;
        for t in ticks.iter_mut() {
            if t.max - t.min < least {
                let centre = (t.max + t.min) / 2.0;
                *t = Ticks::inside(centre - least / 2.0, centre + least / 2.0);
            }
        }
    }
    let span = |component: usize| ticks[component].max - ticks[component].min;

    let width = crate::axes::set_width(options.width);
    let padding = 0.25 * INCH;
    // The legend of the colors and shapes: right of the plot within the
    // width of the figure, or placed once the plot is drawn ("Best" in the
    // plot, or right of it when every place in it would cover samples).
    let (legend_width, legend_height) = legend_size(&items);
    let legend_right = !items.is_empty() && options.legend == LegendPosition::Right;
    let legend_room = if legend_right {
        legend_width + 8.0
    } else {
        0.0
    };
    let left = padding + y_axis_width(&ticks[1], true);
    // Room above the plot for the notes, each wrapped to the width from
    // the left of the plot to the right of the figure.
    let notes: Vec<String> = if options.show_notes {
        notes
            .iter()
            .flat_map(|note| {
                crate::text::wrap(note, options.note_font_size, width - left - padding)
            })
            .collect()
    } else {
        Vec::new()
    };
    let note_line = options.note_font_size + 3.0;
    let top = padding + note_line * notes.len() as f64;
    let bottom_labels = crate::axes::x_axis_room();
    let gap = 0.35 * INCH;
    let inner_width = width - left - padding - legend_room;
    // Width and height of the main panel, and the sizes of the others.
    let (main_w, main_h, beside_w, beneath_h, mut height);
    if options.fixed_scale {
        // One length per unit of distance, set by what must fit across.
        let across = span(0) + if beside { span(2) } else { 0.0 };
        let room = inner_width - if beside { gap } else { 0.0 };
        if !(span(0) > 0.0 && span(1) > 0.0) {
            return Figure::message("Degenerate plot");
        }
        // Room for a main panel three quarters of an inch wide, before
        // the height the scale gives is looked at: a figure too narrow
        // says so, with the width it needs.
        if !crate::axes::room(room - 0.75 * INCH * across / span(0), f64::INFINITY) {
            return Figure::message("The figure is too small for this plot");
        }
        let unit = room / across;
        main_w = span(0) * unit;
        main_h = span(1) * unit;
        beside_w = if beside { span(2) * unit } else { 0.0 };
        beneath_h = if beneath { span(2) * unit } else { 0.0 };
        height =
            top + padding + main_h + if beneath { gap + beneath_h } else { 0.0 } + bottom_labels;
        if height > 6.0 * width {
            return Figure::message(
                "The plot would be too tall; untick \"Fixed scale (recommended)\"",
            );
        }
    } else {
        height = crate::axes::set_height(options.height);
        let inner_height = height - top - padding - bottom_labels;
        // With further panels the main one takes about two thirds.
        main_w = if beside {
            (inner_width - gap) * 0.66
        } else {
            inner_width
        };
        main_h = if beneath {
            (inner_height - gap) * 0.6
        } else {
            inner_height
        };
        beside_w = inner_width - gap - main_w;
        beneath_h = inner_height - gap - main_h;
    }
    // The main panel takes a share of the room where there are others.
    let share = |main: f64, inner: f64| {
        if inner > 0.0 {
            (main / inner).clamp(0.2, 1.0)
        } else {
            1.0
        }
    };
    if !crate::axes::room(
        (main_w - 0.75 * INCH) / share(main_w, inner_width),
        if options.fixed_scale {
            f64::INFINITY
        } else {
            (main_h - 0.75 * INCH) / 0.6
        },
    ) {
        return Figure::message("The figure is too small for this plot");
    }
    // A tall legend makes the figure taller.
    if legend_right {
        height = height.max(top + legend_height + padding);
    }
    let mut figure = Figure::new(width, height);
    let main = Frame {
        left,
        top,
        right: left + main_w,
        bottom: top + main_h,
    };
    for (line, note) in notes.iter().enumerate() {
        figure.text(
            main.left,
            padding + note_line * (line as f64 + 0.5) - 4.0,
            note.clone(),
            crate::figure::TextStyle::new(options.note_font_size)
                .align(crate::figure::HAlign::Left, crate::figure::VAlign::Middle),
        );
    }

    let dashed = Stroke::dashed(AXES_COLOR, 1.0, 5.0, 4.0);
    // Draws one panel and returns the y coordinate below its x axis.
    let panel = |figure: &mut Figure,
                 frame: Frame,
                 cx: usize,
                 cy: usize,
                 x_label: bool,
                 y_label: bool,
                 rotate: bool|
     -> f64 {
        let (x, y) = (
            frame.x_scale(ticks[cx].min, ticks[cx].max),
            frame.y_scale(ticks[cy].min, ticks[cy].max),
        );
        if (ticks[cx].min..=ticks[cx].max).contains(&0.0) {
            figure.line(
                &[(x.map(0.0), frame.top), (x.map(0.0), frame.bottom)],
                dashed,
            );
        }
        if (ticks[cy].min..=ticks[cy].max).contains(&0.0) {
            figure.line(
                &[(frame.left, y.map(0.0)), (frame.right, y.map(0.0))],
                dashed,
            );
        }
        // What surrounds each group, beneath its samples.
        for (group, members) in members.iter().enumerate() {
            let color = data.group_color(group);
            let outline: Vec<(f64, f64)> = match options.group_outline {
                GroupOutline::None => Vec::new(),
                GroupOutline::Ellipse => {
                    let points: Vec<(f64, f64)> = members
                        .iter()
                        .map(|&s| (coordinate(s, cx), coordinate(s, cy)))
                        .collect();
                    covariance_ellipse(&points, options.ellipse_coverage, 72)
                        .map(|(_, outline)| {
                            outline
                                .into_iter()
                                .map(|(vx, vy)| (x.map(vx), y.map(vy)))
                                .collect()
                        })
                        .unwrap_or_default()
                }
                GroupOutline::Hull => convex_hull(
                    &members
                        .iter()
                        .map(|&s| (x.map(coordinate(s, cx)), y.map(coordinate(s, cy))))
                        .collect::<Vec<_>>(),
                ),
            };
            match outline.len() {
                0 | 1 => {}
                2 => figure.line(&outline, Stroke::solid(color, 1.0)),
                _ => figure.shapes.push(crate::figure::Shape::Polygon {
                    points: outline,
                    fill: Some(color.with_opacity(0.12)),
                    stroke: Some(Stroke::solid(color, 1.0)),
                }),
            }
        }
        for &index in &order {
            let look = &looks[index];
            let (px, py) = (x.map(coordinate(index, cx)), y.map(coordinate(index, cy)));
            marker_styled(figure, look.shape, px, py, look.area, look.fill, look.edge);
        }
        if options.label_samples {
            let names: Vec<crate::axes::PointLabel> = data
                .samples
                .iter()
                .enumerate()
                .map(|(index, sample)| crate::axes::PointLabel {
                    x: x.map(coordinate(index, cx)),
                    y: y.map(coordinate(index, cy)),
                    radius: looks[index].area.max(0.0).sqrt() / 2.0,
                    text: crate::feature_plots::shorten(&sample.name, options.truncate_labels),
                    color: crate::axes::POINT_LABEL_COLOR,
                    priority: 0.0,
                })
                .collect();
            crate::axes::point_labels(figure, &frame, &names, options.label_font_size);
        }
        draw_biplot(figure, biplot, &frame, (&x, &y), (cx, cy), options);
        // Tooltips in the order the markers are drawn, so that where they
        // overlap the one on top answers.
        for &index in &order {
            let sample = &data.samples[index];
            let (px, py) = (x.map(coordinate(index, cx)), y.map(coordinate(index, cy)));
            let r = options.marker_size.max(0.0).sqrt() / 2.0 + 1.0;
            figure.sample_region(
                px - r,
                py - r,
                2.0 * r,
                2.0 * r,
                &sample.name,
                looks[index].tooltip.clone(),
            );
        }
        let x_ticks = if x_label {
            scaled_ticks(&ticks[cx], &x)
        } else {
            scaled_ticks(&ticks[cx], &x)
                .into_iter()
                .map(|(p, _)| (p, String::new()))
                .collect()
        };
        let rotation = if rotate {
            LabelRotation::Diagonal
        } else {
            LabelRotation::Horizontal
        };
        // Unlabelled axes still get their tick marks.
        let stroke = Stroke::solid(AXES_COLOR, 1.0);
        if !x_label {
            for (p, _) in &x_ticks {
                figure.line(&[(*p, frame.bottom), (*p, frame.bottom - 4.0)], stroke);
            }
        }
        let below = x_axis(
            figure,
            &frame,
            &x_ticks,
            x_label.then(|| label(cx)).as_deref(),
            rotation,
            AXES_COLOR,
        );
        if y_label {
            y_axis(
                figure,
                &frame,
                &scaled_ticks(&ticks[cy], &y),
                Some(&label(cy)),
                AXES_COLOR,
            );
        } else {
            figure.line(
                &[(frame.left, frame.top), (frame.left, frame.bottom)],
                stroke,
            );
            for (p, _) in scaled_ticks(&ticks[cy], &y) {
                figure.line(&[(frame.left, p), (frame.left + 4.0, p)], stroke);
            }
        }
        below
    };

    // Neighbouring panels share an axis: PC2 with the panel beside the main
    // one, PC1 with the panel beneath it.
    panel(&mut figure, main, 0, 1, !beneath, true, false);
    // With all three panels the cell at the bottom right is empty, and the
    // legend of the groups goes there: `spare` is that cell, from below the
    // x axis of the panel above it.
    let mut spare = None;
    if beside {
        let frame = Frame {
            left: main.right + gap,
            top: main.top,
            right: main.right + gap + beside_w,
            bottom: main.bottom,
        };
        let below = panel(
            &mut figure,
            frame,
            2,
            1,
            true,
            false,
            options.rotate_pc3_labels,
        );
        if beneath {
            spare = Some(Frame {
                left: frame.left,
                top: below,
                right: frame.right,
                bottom: (main.bottom + gap + beneath_h).max(below),
            });
        }
    }
    if beneath {
        let frame = Frame {
            left: main.left,
            top: main.bottom + gap,
            right: main.right,
            bottom: main.bottom + gap + beneath_h,
        };
        panel(&mut figure, frame, 0, 2, true, true, false);
    }

    if data.styling.is_extended() {
        if !items.is_empty() {
            let (x, y) = if legend_right {
                (width - padding - legend_width, top)
            } else {
                let place = crate::axes::block_place(
                    &figure,
                    &main,
                    (legend_width, legend_height),
                    options.legend,
                    LegendPosition::Right,
                );
                if place == LegendPosition::Right {
                    return plot_ordination(
                        data,
                        positions,
                        variance_fractions,
                        axes,
                        given_notes,
                        biplot,
                        &Options {
                            legend: LegendPosition::Right,
                            ..options.clone()
                        },
                    );
                }
                if matches!(place, LegendPosition::Above | LegendPosition::Below) {
                    // In columns across the figure's width.
                    let flow = crate::ordination_style::legend_flow(
                        &items,
                        figure.width - 2.0 * crate::axes::LEGEND_OUTSIDE_GAP,
                    );
                    let (x, y) = crate::axes::outside_block(
                        &mut figure,
                        &main,
                        flow.size.0,
                        flow.size.1,
                        place,
                    );
                    let first = figure.legend.len();
                    crate::ordination_style::draw_legend_flow(
                        &mut figure,
                        &items,
                        &flow,
                        x,
                        y,
                        options.marker_size,
                    );
                    figure.legend_members(first, entry_samples);
                    return figure;
                } else if place.is_outside() {
                    crate::axes::outside_block(
                        &mut figure,
                        &main,
                        legend_width,
                        legend_height,
                        place,
                    )
                } else {
                    let (x, y) = place.origin(&main, legend_width, legend_height);
                    crate::axes::legend_backdrop(&mut figure, x, y, legend_width, legend_height);
                    (x, y)
                }
            };
            let first = figure.legend.len();
            draw_legend(&mut figure, &items, x, y, options.marker_size);
            figure.legend_members(first, entry_samples);
        }
    } else {
        let entries: Vec<(String, Color)> = data
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let samples = data.samples.iter().filter(|s| s.group == i).count();
                let name =
                    crate::axes::group_label(g, None, options.show_group_sizes.then_some(samples));
                (name, data.group_color(i))
            })
            .collect();
        // Each group's shape beside its color, when the groups have their
        // own shapes.
        let markers: Vec<Marker> = (0..entries.len()).map(|g| data.group_marker(g)).collect();
        let draw_at = |figure: &mut Figure, x: f64, y: f64| {
            if options.unique_shapes {
                marker_legend_at(figure, &entries, &markers, options.marker_size, x, y);
            } else {
                swatch_legend_at(figure, &entries, x, y);
            }
        };
        // In the main panel, "Best" goes above the plot when every place
        // within it would cover samples; the spare cell is empty.
        let position = match spare {
            Some(_) => options.legend,
            None => crate::axes::legend_place(&figure, &main, &entries, options.legend),
        };
        if position.is_outside() {
            let markers = options
                .unique_shapes
                .then_some((markers.as_slice(), options.marker_size));
            crate::axes::outside_legend(&mut figure, &main, &entries, markers, position);
            return figure;
        }
        match spare {
            // The place is taken within the empty cell. A legend larger
            // than the cell is kept below the axis above it and clear of
            // the panel to its left where the figure has the room, and
            // the figure grows downwards to hold it.
            Some(cell) => {
                if let Some((x, y)) = swatch_legend_origin(&figure, &cell, &entries, options.legend)
                {
                    let (legend_width, legend_height) = swatch_legend_size(&entries);
                    let x = x.max(main.right + 8.0).min(width - 4.0 - legend_width);
                    let y = y.max(cell.top);
                    draw_at(&mut figure, x, y);
                    figure.height = figure.height.max(y + legend_height + 4.0);
                }
            }
            None => {
                if let Some((x, y)) = swatch_legend_origin(&figure, &main, &entries, position) {
                    draw_at(&mut figure, x, y);
                }
            }
        }
    }
    figure
}

/// Draw the explanatory variables in a panel showing axes `cx` and `cy`:
/// arrows stretched together so that the longest reaches most of the way
/// to the edge, and crosses at the centroids of categories.
fn draw_biplot(
    figure: &mut Figure,
    biplot: &Biplot,
    frame: &Frame,
    (x, y): (&crate::axis::LinearScale, &crate::axis::LinearScale),
    (cx, cy): (usize, usize),
    options: &Options,
) {
    use crate::figure::{HAlign, TextStyle, VAlign};
    let on = |item: &BiplotItem, axis: usize| item.position.get(axis).copied().unwrap_or(0.0);
    let style = |dx: f64, dy: f64| {
        let h = if dx.abs() < 1e-9 {
            HAlign::Center
        } else if dx > 0.0 {
            HAlign::Left
        } else {
            HAlign::Right
        };
        let v = if dy.abs() < 1e-9 || dx.abs() > dy.abs() {
            VAlign::Middle
        } else if dy > 0.0 {
            VAlign::Bottom
        } else {
            VAlign::Top
        };
        TextStyle::new(options.variable_font_size)
            .color(BIPLOT_COLOR)
            .align(h, v)
    };
    let (x0, y0) = (x.map(0.0), y.map(0.0));
    // How far the arrows may stretch: from the origin to each edge.
    let room = |toward: f64, low: f64, high: f64, origin: f64| -> f64 {
        if toward > 0.0 {
            (high - origin) / toward
        } else if toward < 0.0 {
            (low - origin) / toward
        } else {
            f64::INFINITY
        }
    };
    // The box of an arrow's name around its tip, in page points (y
    // downwards), as `style` aligns it: (left, right, top, bottom).
    let size = options.variable_font_size;
    let label_box = |name: &str, ux: f64, uy: f64| -> (f64, f64, f64, f64) {
        let (w, h) = (crate::text::width(name, size), size);
        let (ax, ay) = (ux * LABEL_GAP, uy * LABEL_GAP);
        let (left, right) = if ux.abs() < 1e-9 {
            (ax - w / 2.0, ax + w / 2.0)
        } else if ux > 0.0 {
            (ax, ax + w)
        } else {
            (ax - w, ax)
        };
        let (top, bottom) = if uy.abs() < 1e-9 || ux.abs() > uy.abs() {
            (ay - h / 2.0, ay + h / 2.0)
        } else if uy < 0.0 {
            // Pointing up: the name above the tip.
            (ay - h, ay)
        } else {
            (ay, ay + h)
        };
        (left, right, top, bottom)
    };
    // How far the arrows may stretch: the longest most of the way to the
    // edge.
    let stretch = biplot
        .arrows
        .iter()
        .map(|a| {
            // In points on the page, y downwards.
            let dx = x.map(on(a, cx)) - x0;
            let dy = y.map(on(a, cy)) - y0;
            room(dx, frame.left, frame.right, x0).min(room(dy, frame.top, frame.bottom, y0))
                * ARROW_REACH
        })
        .fold(f64::INFINITY, f64::min);
    let stroke = Stroke::solid(BIPLOT_COLOR, 1.25);
    if stretch.is_finite() && stretch > 0.0 {
        for arrow in &biplot.arrows {
            let dx = (x.map(on(arrow, cx)) - x0) * stretch;
            let dy = (y.map(on(arrow, cy)) - y0) * stretch;
            let length = (dx * dx + dy * dy).sqrt();
            if length < 1.0 {
                continue;
            }
            let (tx, ty) = (x0 + dx, y0 + dy);
            figure.line(&[(x0, y0), (tx, ty)], stroke);
            // The head: a filled triangle at the tip.
            let (ux, uy) = (dx / length, dy / length);
            let (head, half) = (7.0, 3.0);
            let (bx, by) = (tx - ux * head, ty - uy * head);
            figure.area(
                vec![vec![
                    (tx, ty),
                    (bx - uy * half, by + ux * half),
                    (bx + uy * half, by - ux * half),
                ]],
                BIPLOT_COLOR,
            );
            // A name that would cross the edge of the panel is moved back
            // inside it.
            let (left, right, top, bottom) = label_box(&arrow.name, ux, uy);
            let inside = |at: f64, low: f64, high: f64, first: f64, last: f64| {
                if at + low < first {
                    first - low
                } else if at + high > last {
                    last - high
                } else {
                    at
                }
            };
            if options.label_variables {
                figure.text(
                    inside(tx, left, right, frame.left, frame.right) + ux * LABEL_GAP,
                    inside(ty, top, bottom, frame.top, frame.bottom) + uy * LABEL_GAP,
                    arrow.name.clone(),
                    style(ux, -uy),
                );
            }
            figure.region(
                tx - 5.0,
                ty - 5.0,
                10.0,
                10.0,
                &arrow.name,
                arrow.tooltip.clone(),
            );
        }
    }
    for centroid in &biplot.centroids {
        let (px, py) = (x.map(on(centroid, cx)), y.map(on(centroid, cy)));
        let r = 4.0;
        figure.line(&[(px - r, py - r), (px + r, py + r)], stroke);
        figure.line(&[(px - r, py + r), (px + r, py - r)], stroke);
        if options.label_variables {
            figure.text(px + r + 2.0, py, centroid.name.clone(), style(1.0, 0.0));
        }
        figure.region(
            px - r,
            py - r,
            2.0 * r,
            2.0 * r,
            &centroid.name,
            centroid.tooltip.clone(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;

    fn data() -> Data {
        let sample = |name: &str, group: usize| Sample {
            name: name.to_string(),
            group,
        };
        Data {
            samples: vec![
                sample("a1", 0),
                sample("a2", 0),
                sample("a3", 0),
                sample("b1", 1),
                sample("b2", 1),
            ],
            groups: vec!["A".to_string(), "B".to_string()],
            group_colors: Vec::new(),
            group_markers: Vec::new(),
            styling: Styling::default(),
        }
    }

    /// Where an ordination of [`data`] puts its samples, on three axes.
    fn positions(data: &Data) -> Vec<Vec<f64>> {
        data.samples
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let i = i as f64;
                vec![
                    0.3 * (1.3 * i).sin() + 0.4 * s.group as f64,
                    0.2 * (0.7 * i + 0.5).cos(),
                    0.1 * (2.1 * i).sin(),
                ]
            })
            .collect()
    }

    /// The share of the variation on each of the three axes.
    const FRACTIONS: [f64; 3] = [0.6, 0.3, 0.1];

    fn plot(data: &Data, options: &Options) -> Figure {
        plot_ordination(
            data,
            &positions(data),
            &FRACTIONS,
            &numbered_axes("PC", 3),
            &[],
            &Biplot::default(),
            options,
        )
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

    #[test]
    fn three_panels_show_every_sample() {
        let figure = plot(&data(), &Options::default());
        assert_eq!(figure.regions.len(), 15);
        let texts = texts(&figure);
        for component in ["PC1 (", "PC2 (", "PC3 ("] {
            assert!(
                texts.iter().any(|t| t.starts_with(component)),
                "missing {component}"
            );
        }
        // Percentages are of the total variance.
        let percent = |prefix: &str| -> f64 {
            let t = texts.iter().find(|t| t.starts_with(prefix)).unwrap();
            t[prefix.len()..t.len() - 2].parse().unwrap()
        };
        assert!(percent("PC1 (") >= percent("PC2 (") && percent("PC2 (") >= percent("PC3 ("));
        assert!(figure.regions[3].tooltip.ends_with("\nB"));
        // Every point, in every panel, is its sample's, by the sample's
        // name, so that clicking it can show the sample.
        let names = ["a1", "a2", "a3", "b1", "b2"];
        for region in &figure.regions {
            assert_eq!(region.kind, crate::figure::ItemKind::Sample);
            assert!(names.contains(&region.item.as_str()), "{}", region.item);
        }
        for name in names {
            assert_eq!(figure.regions.iter().filter(|r| r.item == name).count(), 3);
        }

        let two = plot(
            &data(),
            &Options {
                show_pc3_vs_pc2: false,
                show_pc1_vs_pc3: false,
                legend: LegendPosition::UpperRight,
                ..Options::default()
            },
        );
        assert_eq!(two.regions.len(), 5);
        assert!(self::texts(&two).contains(&"A".to_string()));
    }

    /// What the legend draws beside a group's name: the shape just before
    /// the last text that is the name.
    fn key_of<'a>(figure: &'a Figure, name: &str) -> &'a Shape {
        let at = figure
            .shapes
            .iter()
            .rposition(|s| matches!(s, Shape::Text { text, .. } if text == name))
            .unwrap();
        &figure.shapes[at - 1]
    }

    #[test]
    fn the_legend_shows_the_shape_of_each_group() {
        for panels in [true, false] {
            let with = |unique_shapes: bool| {
                plot(
                    &data(),
                    &Options {
                        unique_shapes,
                        legend: LegendPosition::UpperRight,
                        show_pc3_vs_pc2: panels,
                        show_pc1_vs_pc3: panels,
                        ..Options::default()
                    },
                )
            };
            // A's circle and B's square, as on the plot.
            let shaped = with(true);
            assert!(
                matches!(key_of(&shaped, "A"), Shape::Circle { fill: Some(c), .. } if *c == group_color(0)),
                "{:?}",
                key_of(&shaped, "A")
            );
            assert!(matches!(
                key_of(&shaped, "B"),
                Shape::Rect { width, height, fill: Some(c), .. }
                    if width == height && *c == group_color(1)
            ));
            // Every group a circle: color swatches.
            let swatches = with(false);
            for name in ["A", "B"] {
                assert!(matches!(
                    key_of(&swatches, name),
                    Shape::Rect { width, height, .. } if width > height
                ));
            }
        }
    }

    #[test]
    fn the_legend_of_three_panels_is_in_the_empty_cell() {
        // Where a group's name is written in the legend.
        let name_at = |figure: &Figure, name: &str| {
            figure
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { x, y, text, .. } if text == name => Some((*x, *y)),
                    _ => None,
                })
                .unwrap()
        };
        let with = |legend: LegendPosition, panels: bool| {
            plot(
                &data(),
                &Options {
                    legend,
                    show_pc3_vs_pc2: panels,
                    show_pc1_vs_pc3: panels,
                    ..Options::default()
                },
            )
        };
        // The panels are drawn main, beside, beneath, five samples each:
        // the cell is right of the main panel's samples and below those of
        // the panel beside it.
        let edges = |figure: &Figure| {
            let right = figure.regions[..5]
                .iter()
                .map(|r| r.x + r.width)
                .fold(0.0, f64::max);
            let bottom = figure.regions[5..10]
                .iter()
                .map(|r| r.y + r.height)
                .fold(0.0, f64::max);
            (right, bottom)
        };
        for position in [
            LegendPosition::Best,
            LegendPosition::UpperLeft,
            LegendPosition::LowerRight,
        ] {
            let figure = with(position, true);
            let (right, bottom) = edges(&figure);
            for name in ["A", "B"] {
                let (x, y) = name_at(&figure, name);
                assert!(x > right && y > bottom, "{position:?} {name}");
                assert!(y < figure.height);
            }
        }
        // The position is taken within the cell.
        let upper = name_at(&with(LegendPosition::UpperLeft, true), "A");
        let lower = name_at(&with(LegendPosition::LowerRight, true), "A");
        assert!(upper.0 < lower.0 && upper.1 < lower.1);
        // No legend when none is asked for.
        assert!(!texts(&with(LegendPosition::None, true)).contains(&"A".to_string()));

        // Without the three panels there is no empty cell, and the legend
        // stays in the main panel.
        let single = with(LegendPosition::UpperLeft, false);
        let (x, _) = name_at(&single, "A");
        let right = single
            .regions
            .iter()
            .map(|r| r.x + r.width)
            .fold(0.0, f64::max);
        assert!(x < right);
    }

    #[test]
    fn panels_are_chosen_one_by_one() {
        let regions = |beside: bool, beneath: bool| {
            plot(
                &data(),
                &Options {
                    show_pc3_vs_pc2: beside,
                    show_pc1_vs_pc3: beneath,
                    ..Options::default()
                },
            )
            .regions
            .len()
        };
        assert_eq!(regions(true, false), 10);
        assert_eq!(regions(false, true), 10);
        assert_eq!(regions(false, false), 5);

        // The PC3 tick labels beside the main panel are drawn at an angle
        // unless asked otherwise.
        let angled = |rotate: bool| {
            plot(
                &data(),
                &Options {
                    rotate_pc3_labels: rotate,
                    ..Options::default()
                },
            )
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Text { style, .. } if style.rotation != 0.0 && style.rotation != 90.0))
            .count()
        };
        assert!(angled(true) > 0);
        assert_eq!(angled(false), 0);
    }

    #[test]
    fn a_fixed_scale_gives_every_axis_the_same_length_per_unit() {
        // The frame of each panel is its bottom and left axis lines.
        let fixed = plot(&data(), &Options::default());
        let free = plot(
            &data(),
            &Options {
                fixed_scale: false,
                ..Options::default()
            },
        );
        // Without it the figure has the height asked for; with it the
        // height follows from the data.
        assert_eq!(free.height, 6.0 * INCH);
        assert_eq!(fixed.width, 7.0 * INCH);
        assert!(fixed.height != free.height);
        assert_eq!(fixed.regions.len(), 15);

        // Two samples one unit apart along PC1 and along PC2 are as far
        // apart on the page in both directions.
        let placed = positions(&data());
        let (a, b) = (&placed[0], &placed[3]);
        let (ra, rb) = (&fixed.regions[0], &fixed.regions[3]);
        let per_unit_x = (rb.x - ra.x) / (b[0] - a[0]);
        let per_unit_y = (ra.y - rb.y) / (b[1] - a[1]);
        assert!(
            (per_unit_x - per_unit_y).abs() < 1e-6 * per_unit_x.abs(),
            "{per_unit_x} against {per_unit_y}"
        );
    }

    #[test]
    fn groups_get_their_own_shapes() {
        let shaped = plot(
            &data(),
            &Options {
                show_pc3_vs_pc2: false,
                show_pc1_vs_pc3: false,
                ..Options::default()
            },
        );
        let squares = shaped
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == group_color(1)))
            .count();
        assert_eq!(squares, 2);
        let round = plot(
            &data(),
            &Options {
                show_pc3_vs_pc2: false,
                show_pc1_vs_pc3: false,
                unique_shapes: false,
                ..Options::default()
            },
        );
        assert_eq!(
            round
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Circle { .. }))
                .count(),
            5
        );
    }

    #[test]
    fn groups_keep_the_markers_they_are_given() {
        // B is the first of the groups shown, but keeps the diamond it was
        // given rather than taking the circle of the first place.
        let given = Data {
            group_markers: vec![Marker::Square, Marker::Diamond],
            ..data()
        };
        let figure = plot(&given, &two_panels_in_corner());
        assert!(matches!(
            key_of(&figure, "A"),
            Shape::Rect { width, height, fill: Some(c), .. }
                if width == height && *c == group_color(0)
        ));
        assert!(matches!(
            key_of(&figure, "B"),
            Shape::Polygon { points, fill: Some(c), .. }
                if points.len() == 4 && *c == group_color(1)
        ));
        // No sample is a circle: three squares and two diamonds.
        let circles = figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Circle { fill: Some(_), .. }))
            .count();
        assert_eq!(circles, 0);

        // Colored by something else, the legend of the groups' shapes
        // lists the same markers.
        let values = [
            ("a1", 1.0),
            ("a2", 5.0),
            ("a3", 3.0),
            ("b1", 0.5),
            ("b2", 2.0),
        ]
        .iter()
        .map(|(s, v)| (s.to_string(), *v))
        .collect();
        let by_number = Data {
            group_markers: vec![Marker::Square, Marker::Diamond],
            ..styled(
                SampleColors::Values {
                    label: "Depth".to_string(),
                    values,
                },
                None,
            )
        };
        let figure = plot(
            &by_number,
            &Options {
                legend: LegendPosition::Right,
                show_group_sizes: true,
                ..two_panels()
            },
        );
        assert!(matches!(
            key_of(&figure, "A (3)"),
            Shape::Rect { width, height, .. } if width == height
        ));
        assert!(matches!(
            key_of(&figure, "B (2)"),
            Shape::Polygon { points, .. } if points.len() == 4
        ));
        // Markers that two groups share cannot tell them apart: the groups
        // are then shaped as the values of a field are, each its own.
        let shared = Data {
            group_markers: vec![Marker::Square, Marker::Square],
            ..by_number
        };
        let figure = plot(
            &shared,
            &Options {
                legend: LegendPosition::Right,
                show_group_sizes: true,
                ..two_panels()
            },
        );
        assert!(matches!(key_of(&figure, "A (3)"), Shape::Circle { .. }));
        assert!(matches!(key_of(&figure, "B (2)"), Shape::Rect { .. }));
    }

    fn two_panels_in_corner() -> Options {
        Options {
            legend: LegendPosition::UpperRight,
            ..two_panels()
        }
    }

    fn two_panels() -> Options {
        Options {
            show_pc3_vs_pc2: false,
            show_pc1_vs_pc3: false,
            legend: LegendPosition::Best,
            ..Options::default()
        }
    }

    fn styled(color: SampleColors, shape: Option<&[(&str, &str)]>) -> Data {
        Data {
            styling: Styling {
                color,
                shape: shape.map(|pairs| crate::ordination_style::SampleShapes {
                    label: "Site".to_string(),
                    values: pairs
                        .iter()
                        .map(|(s, v)| (s.to_string(), v.to_string()))
                        .collect(),
                }),
                group_label: Some("Diet".to_string()),
            },
            ..data()
        }
    }

    /// The fill color of the marker drawn for each sample, in drawing
    /// order (circles only).
    fn circle_fills(figure: &Figure) -> Vec<Option<Color>> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { fill, .. } => Some(*fill),
                _ => None,
            })
            .collect()
    }

    /// The tooltip of a sample's point (in the first panel).
    fn tooltip_of<'a>(figure: &'a Figure, sample: &str) -> &'a str {
        figure
            .regions
            .iter()
            .find(|r| r.item == sample)
            .map(|r| r.tooltip.as_str())
            .unwrap_or_default()
    }

    #[test]
    fn samples_are_colored_by_a_number() {
        let values = [("a1", 1.0), ("a2", 5.0), ("a3", 3.0), ("b1", 0.0)]
            .iter()
            .map(|(s, v)| (s.to_string(), *v))
            .collect();
        let data = styled(
            SampleColors::Values {
                label: "Depth".to_string(),
                values,
            },
            None,
        );
        let options = Options {
            unique_shapes: false,
            legend: LegendPosition::Right,
            ..two_panels()
        };
        let figure = plot(&data, &options);
        let texts = texts(&figure);
        assert!(texts.contains(&"Depth".to_string()));
        // b2 has no value: a hollow point, listed in the legend.
        assert!(texts.contains(&"No value (1)".to_string()));
        assert!(tooltip_of(&figure, "b2").contains("Depth: no value"));
        assert!(tooltip_of(&figure, "a2").ends_with("Depth: 5"));
        assert!(tooltip_of(&figure, "a2").starts_with("a2\nA\n"));
        // The tooltips are in the order the points are drawn, so that the
        // point on top answers where points overlap.
        let items: Vec<&str> = figure.regions[..5]
            .iter()
            .map(|r| r.item.as_str())
            .collect();
        assert_eq!(items, ["b2", "b1", "a1", "a3", "a2"]);
        // The first five circles are the samples: without a value first,
        // then from low to high, the highest drawn last in the brightest
        // color of viridis.
        let fills = circle_fills(&figure);
        assert_eq!(fills[0], None);
        assert_eq!(fills[1], Some(ColorMap::Viridis.color(0.0)));
        assert_eq!(fills[4], Some(ColorMap::Viridis.color(1.0)));
        let low_on_top = plot(
            &data,
            &Options {
                draw_order: DrawOrder::LowOnTop,
                ..options.clone()
            },
        );
        assert_eq!(
            circle_fills(&low_on_top)[4],
            Some(ColorMap::Viridis.color(0.0))
        );

        // On a log scale the zero is drawn at a floor of half the smallest
        // positive value, and said so.
        let log = plot(
            &data,
            &Options {
                color_scale: ColorScale::Log10,
                ..options.clone()
            },
        );
        let texts = self::texts(&log);
        assert!(texts.contains(&"log10 scale".to_string()));
        assert!(texts.iter().any(|t| t == "1 zero drawn at 0.5"));
        assert!(texts.contains(&"0".to_string()));
        // The legend is beside the plot, to the right of the main panel.
        let legend_x = log
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { x, text, .. } if text == "log10 scale" => Some(*x),
                _ => None,
            })
            .unwrap();
        let rightmost_region = log
            .regions
            .iter()
            .map(|r| r.x + r.width)
            .fold(0.0, f64::max);
        assert!(legend_x > rightmost_region);
        // In the plot, it is on a white box within the main panel; left of
        // the plot, the figure grows and the legend is left of the points.
        let legend_x = |legend: LegendPosition| {
            let figure = plot(
                &data,
                &Options {
                    color_scale: ColorScale::Log10,
                    legend,
                    ..options.clone()
                },
            );
            let x = figure
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { x, text, .. } if text == "log10 scale" => Some(*x),
                    _ => None,
                })
                .unwrap();
            let leftmost_region = figure.regions.iter().map(|r| r.x).fold(f64::MAX, f64::min);
            (x, leftmost_region, figure.width)
        };
        let (inside, leftmost, width) = legend_x(LegendPosition::UpperLeft);
        assert!(inside < rightmost_region && inside > leftmost - 20.0);
        assert_eq!(width, log.width);
        let (left, leftmost, width) = legend_x(LegendPosition::Left);
        assert!(left < leftmost && width > log.width);

        // Opacity applies to the markers.
        let faint = plot(
            &data,
            &Options {
                opacity: 0.5,
                ..options
            },
        );
        assert_eq!(circle_fills(&faint)[4].unwrap().a, 128);
    }

    #[test]
    fn samples_are_colored_by_category_and_shaped_by_another_field() {
        let categories = [("a1", "x"), ("a2", "y"), ("b1", "y"), ("b2", "z")]
            .iter()
            .map(|(s, v)| (s.to_string(), v.to_string()))
            .collect();
        let data = styled(
            SampleColors::Categories {
                label: "Host".to_string(),
                values: categories,
            },
            Some(&[("a1", "North"), ("a2", "South"), ("a3", "North")]),
        );
        // With the sizes asked for: the number of samples with each value.
        let sized = Options {
            show_group_sizes: true,
            ..two_panels()
        };
        let plain = self::texts(&plot(&data, &two_panels()));
        for wanted in ["Host", "x", "y", "z", "Site", "North", "South"] {
            assert!(plain.contains(&wanted.to_string()), "missing {wanted}");
        }
        // Samples without a value are counted either way.
        assert!(plain.contains(&"No value (1)".to_string()));
        assert!(!plain.iter().any(|t| t == "x (1)" || t == "North (2)"));
        let figure = plot(&data, &sized);
        let texts = texts(&figure);
        for wanted in [
            "Host",
            "x (1)",
            "y (2)",
            "z (1)",
            "No value (1)",
            "Site",
            "North (2)",
            "South (1)",
            "No value (2)",
        ] {
            assert!(texts.contains(&wanted.to_string()), "missing {wanted}");
        }
        assert!(tooltip_of(&figure, "a1").ends_with("Host: x\nSite: North"));
        // Shapes by Site: circles for North, squares for South and
        // triangles for no value.
        let squares = figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == group_color(1)))
            .count();
        assert_eq!(squares, 1);

        // Too many values for the shapes: the commonest keep theirs.
        let many: Vec<(String, String)> = ["a1", "a2", "a3", "b1", "b2"]
            .iter()
            .enumerate()
            .map(|(i, s)| (s.to_string(), format!("v{i}")))
            .collect();
        let pairs: Vec<(&str, &str)> = many.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let mut data = styled(SampleColors::Group, Some(&pairs));
        data.styling.shape.as_mut().unwrap().values.clear();
        for i in 0..14 {
            data.samples.push(Sample {
                name: format!("c{i}"),
                ..data.samples[i % 5].clone()
            });
            data.styling
                .shape
                .as_mut()
                .unwrap()
                .values
                .insert(format!("c{i}"), format!("w{i:02}"));
        }
        let texts = self::texts(&plot(&data, &two_panels()));
        assert!(texts.iter().any(|t| t.starts_with("Other: ")), "{texts:?}");
        assert!(texts.iter().any(|t| t == "14 values but 12 shapes"));
        // Colored by group with a shape field, the groups are listed under
        // the name of their field.
        assert!(texts.contains(&"Diet".to_string()));
    }

    #[test]
    fn categories_beyond_the_palette_are_noted() {
        let mut data = data();
        let mut values = std::collections::HashMap::new();
        for i in 0..22 {
            let name = format!("s{i}");
            data.samples.push(Sample {
                name: name.clone(),
                ..data.samples[i % 5].clone()
            });
            values.insert(name, format!("c{i:02}"));
        }
        data.styling.color = SampleColors::Categories {
            label: "Country".to_string(),
            values,
        };
        let texts = texts(&plot(&data, &two_panels()));
        assert!(texts.iter().any(|t| t.contains("22 values but 20 colors")));
    }

    /// The ellipse against `vegan:::veganCovEllipse(cov(x), colMeans(x),
    /// sqrt(qchisq(0.95, 2)))` (vegan 2.7.5, R 4.5.3), which `ordiellipse(kind
    /// = "sd", conf = 0.95)` draws: vegan's points lie on this outline.
    #[test]
    fn the_ellipse_of_a_group_is_that_of_vegan() {
        let points = [(1.0, 2.0), (2.0, 1.0), (4.0, 5.0), (7.0, 4.0), (8.0, 9.0)];
        let (centre, outline) = covariance_ellipse(&points, 0.95, 72).unwrap();
        assert!((centre.0 - 4.4).abs() < 1e-12 && (centre.1 - 4.2).abs() < 1e-12);
        // Squared Mahalanobis distance from the centroid, with cov(x) of R:
        // variances 9.3 and 9.7, covariance 7.9.
        let (sxx, sxy, syy) = (9.3, 7.9, 9.7);
        let distance = |(x, y): (f64, f64)| {
            let (dx, dy) = (x - 4.4, y - 4.2);
            (syy * dx * dx - 2.0 * sxy * dx * dy + sxx * dy * dy) / (sxx * syy - sxy * sxy)
        };
        // qchisq(0.95, 2)
        let quantile = 5.99146454710798;
        assert_eq!(outline.len(), 72);
        for &point in &outline {
            assert!((distance(point) - quantile).abs() < 1e-9, "{point:?}");
        }
        for vegan in [
            (10.60880072408869, 11.82346418021016),
            (10.25965142173085, 6.55577998769362),
            (1.81266301676762, -1.96751207779870),
            (-3.05871361771808, -1.96751207779870),
            (2.37759845513092, 6.55577998769362),
        ] {
            assert!((distance(vegan) - quantile).abs() < 1e-9, "{vegan:?}");
        }
        // It reaches the radius times the standard deviation along each axis.
        let right = outline.iter().map(|p| p.0).fold(f64::MIN, f64::max);
        assert!((right - (4.4 + (quantile * sxx).sqrt())).abs() < 1e-9);
        // Too few points, or points on a line, have no ellipse.
        assert!(covariance_ellipse(&points[..2], 0.95, 72).is_none());
        assert!(covariance_ellipse(&[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)], 0.95, 72).is_none());
    }

    #[test]
    fn convex_hulls() {
        // A square with a point inside and one on an edge.
        let hull = convex_hull(&[
            (0.0, 0.0),
            (2.0, 2.0),
            (1.0, 1.0),
            (2.0, 0.0),
            (1.0, 0.0),
            (0.0, 2.0),
            (0.0, 0.0),
        ]);
        assert_eq!(hull, [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]);
        assert_eq!(
            convex_hull(&[(1.0, 1.0), (0.0, 0.0)]),
            [(0.0, 0.0), (1.0, 1.0)]
        );
        assert_eq!(
            convex_hull(&[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)]),
            [(0.0, 0.0), (2.0, 2.0)]
        );
        assert!(convex_hull(&[]).is_empty());
    }

    #[test]
    fn groups_are_outlined_and_samples_named() {
        let data = data();
        let positions = positions(&data);
        let draw = |options: Options| {
            plot_ordination(
                &data,
                &positions,
                &[0.5, 0.3, 0.2],
                &numbered_axes("PC", 3),
                &[],
                &Biplot::default(),
                &options,
            )
        };
        let outlines = |figure: &Figure| -> Vec<(usize, Color)> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Polygon {
                        points,
                        fill: Some(fill),
                        stroke: Some(stroke),
                    } if fill.a < 255 => Some((points.len(), stroke.color)),
                    _ => None,
                })
                .collect()
        };
        let plain = draw(Options::default());
        assert!(outlines(&plain).is_empty());
        // Group A has three samples and B two: an ellipse for A in each of
        // the three panels, and none for B.
        let ellipses = draw(Options {
            group_outline: GroupOutline::Ellipse,
            ..Options::default()
        });
        assert_eq!(outlines(&ellipses), [(72, data.group_color(0)); 3]);
        // Every ellipse is inside the figure: the axes made room for it.
        for shape in &ellipses.shapes {
            if let Shape::Polygon {
                points,
                fill: Some(fill),
                ..
            } = shape
            {
                if fill.a < 255 {
                    assert!(points.iter().all(|&(x, y)| x >= 0.0
                        && x <= ellipses.width
                        && y >= 0.0
                        && y <= ellipses.height));
                }
            }
        }
        // The hull of A is a triangle; that of B a line between its two
        // samples.
        let hulls = draw(Options {
            group_outline: GroupOutline::Hull,
            ..Options::default()
        });
        assert_eq!(outlines(&hulls), [(3, data.group_color(0)); 3]);
        let lines = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Line { stroke, .. } if stroke.color == data.group_color(1)))
                .count()
        };
        assert_eq!(lines(&hulls), lines(&plain) + 3);

        let named = draw(Options {
            label_samples: true,
            truncate_labels: None,
            ..Options::default()
        });
        let names = |figure: &Figure, name: &str| {
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Text { text, .. } if text == name))
                .count()
        };
        assert_eq!(names(&plain, "a1"), 0);
        // Once in each panel.
        assert_eq!(names(&named, "a1"), 3);
        assert_eq!(names(&named, "b2"), 3);
    }

    #[test]
    fn degenerate_data() {
        // One axis only: a single direction of variation.
        let line: Vec<Vec<f64>> = (0..5).map(|i| vec![i as f64]).collect();
        let axes = numbered_axes("PC", 3);
        let none = Biplot::default();
        let single = plot_ordination(
            &data(),
            &line,
            &[1.0],
            &axes,
            &[],
            &none,
            &Options::default(),
        );
        assert!(texts(&single)[0].contains("single direction"));
        // Positions for some other samples.
        let wrong = plot_ordination(
            &data(),
            &line[..3],
            &FRACTIONS,
            &axes,
            &[],
            &none,
            &Options::default(),
        );
        assert!(texts(&wrong)[0].contains("does not match"));
        assert!(texts(&plot(
            &data(),
            &Options {
                width: 1.5,
                ..Options::default()
            }
        ))[0]
            .contains("too small"));
    }

    #[test]
    fn notes_and_variable_names_can_be_left_out() {
        let biplot = Biplot {
            arrows: vec![BiplotItem {
                name: "pH".to_string(),
                position: vec![0.9, -0.2, 0.0],
                tooltip: "pH".to_string(),
            }],
            centroids: vec![BiplotItem {
                name: "Site A".to_string(),
                position: vec![0.1, 0.05, 0.0],
                tooltip: "Site = A".to_string(),
            }],
        };
        let draw = |show_notes: bool, label_variables: bool| {
            plot_ordination(
                &data(),
                &positions(&data()),
                &FRACTIONS,
                &numbered_axes("dbRDA", 3),
                &["Bray-Curtis distance".to_string()],
                &biplot,
                &Options {
                    show_notes,
                    label_variables,
                    ..Options::default()
                },
            )
        };
        let all = texts(&draw(true, true));
        assert!(all.contains(&"Bray-Curtis distance".to_string()));
        assert!(all.contains(&"pH".to_string()) && all.contains(&"Site A".to_string()));
        let without = draw(false, false);
        let shown = texts(&without);
        assert!(!shown.contains(&"Bray-Curtis distance".to_string()));
        assert!(!shown.contains(&"pH".to_string()) && !shown.contains(&"Site A".to_string()));
        // The arrows and their tooltips stay.
        assert!(without.regions.iter().any(|r| r.tooltip == "Site = A"));
    }

    #[test]
    fn explanatory_variables_are_drawn_as_arrows_and_centroids() {
        let biplot = Biplot {
            arrows: vec![BiplotItem {
                name: "pH".to_string(),
                position: vec![0.9, -0.2, 0.0],
                tooltip: "pH".to_string(),
            }],
            centroids: vec![BiplotItem {
                name: "Site A".to_string(),
                position: vec![0.1, 0.05, 0.0],
                tooltip: "Site = A".to_string(),
            }],
        };
        let draw = |show_variables: bool| {
            plot_ordination(
                &data(),
                &positions(&data()),
                &FRACTIONS,
                &numbered_axes("dbRDA", 3),
                &[],
                &biplot,
                &Options {
                    show_variables,
                    // Circles only, to find the samples.
                    unique_shapes: false,
                    ..Options::default()
                },
            )
        };
        let figure = draw(true);
        let names = texts(&figure);
        // Once in each of the three panels.
        assert_eq!(names.iter().filter(|t| *t == "pH").count(), 3);
        assert_eq!(names.iter().filter(|t| *t == "Site A").count(), 3);
        assert!(names.iter().any(|t| t.starts_with("dbRDA1 (")));
        assert!(figure.regions.iter().any(|r| r.tooltip == "Site = A"));
        // The variables and categories are not samples.
        for region in figure
            .regions
            .iter()
            .filter(|r| r.item == "pH" || r.item == "Site A")
        {
            assert_eq!(region.kind, crate::figure::ItemKind::Feature);
        }
        assert_eq!(
            figure
                .regions
                .iter()
                .filter(|r| r.kind == crate::figure::ItemKind::Sample)
                .count(),
            15
        );
        // The longest arrow reaches most of the way to the right of the
        // main panel: its name is right of every sample drawn there but the
        // rightmost.
        let ph_x = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { x, text, .. } if text == "pH" => Some(*x),
                _ => None,
            })
            .unwrap();
        let mut main: Vec<f64> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { cx, .. } => Some(*cx),
                _ => None,
            })
            .take(5)
            .collect();
        main.sort_by(f64::total_cmp);
        assert!(ph_x > main[3], "{ph_x} vs {main:?}");
        let hidden = texts(&draw(false));
        assert!(!hidden.iter().any(|t| t == "pH" || t == "Site A"));
    }
}
