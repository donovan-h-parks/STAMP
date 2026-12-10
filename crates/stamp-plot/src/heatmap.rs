//! Heatmap of features against samples, with optional dendrograms.

use stamp_core::stats::cluster::{cluster, Dendrogram, Linkage};
use stamp_core::{GroupProfile, MultiGroupProfile, Profile};

use crate::axes::{
    axis_label_style, color_scale_ends, fonts, group_color, legend, tick_style, ColorRange, Frame,
    LegendPosition, INCH, NOTE_SIZE,
};
pub use crate::composition::Labels;
use crate::figure::{Color, Figure, HAlign, Stroke, TextStyle, VAlign};
use crate::group_heatmap::{
    format_significant, format_value, text_color_on, text_number, ZERO_COLOR,
};
pub use crate::group_heatmap::{NumberFormat, Scale};
use crate::text;

/// Color scales for the cells, from low to high values: the fourteen of
/// STAMP v2, under the same names, and four perceptually uniform maps
/// (viridis, plasma, magma and cividis) for continuous values elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ColorMap {
    Blues,
    BlueToRedToGreen,
    BlueToWhiteToRed,
    Cividis,
    CoolToWarm,
    Grayscale,
    Jet,
    Magma,
    OrangeToRed,
    Paired,
    Plasma,
    PurpleToGreen,
    Reds,
    RedToBlue,
    RedToYellowToBlue,
    Spectral,
    Viridis,
    YellowToOrangeToRed,
}

impl ColorMap {
    pub const ALL: [ColorMap; 18] = [
        ColorMap::Blues,
        ColorMap::BlueToRedToGreen,
        ColorMap::BlueToWhiteToRed,
        ColorMap::Cividis,
        ColorMap::CoolToWarm,
        ColorMap::Grayscale,
        ColorMap::Jet,
        ColorMap::Magma,
        ColorMap::OrangeToRed,
        ColorMap::Paired,
        ColorMap::Plasma,
        ColorMap::PurpleToGreen,
        ColorMap::Reds,
        ColorMap::RedToBlue,
        ColorMap::RedToYellowToBlue,
        ColorMap::Spectral,
        ColorMap::Viridis,
        ColorMap::YellowToOrangeToRed,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ColorMap::Blues => "Blues",
            ColorMap::BlueToRedToGreen => "Blue to red to green",
            ColorMap::BlueToWhiteToRed => "Blue to white to red",
            ColorMap::CoolToWarm => "Cool to warm",
            ColorMap::Grayscale => "Greyscale",
            ColorMap::Jet => "Jet",
            ColorMap::OrangeToRed => "Orange to red",
            ColorMap::Paired => "Paired",
            ColorMap::PurpleToGreen => "Purple to green",
            ColorMap::Reds => "Reds",
            ColorMap::RedToBlue => "Red to blue",
            ColorMap::RedToYellowToBlue => "Red to yellow to blue",
            ColorMap::Spectral => "Spectral",
            ColorMap::YellowToOrangeToRed => "Yellow to orange to red",
            ColorMap::Viridis => "Viridis",
            ColorMap::Plasma => "Plasma",
            ColorMap::Magma => "Magma",
            ColorMap::Cividis => "Cividis",
        }
    }

    /// Anchor colors, evenly spaced from 0 to 1, between which colors
    /// are interpolated. These follow the matplotlib color maps STAMP v2
    /// used (`Blues`, `brg`, `bwr`, `cool`, `gist_yarg`, `jet`, `OrRd`,
    /// `Paired`, `PRGn`, `Reds`, `RdBu`, `RdYlBu`, `spectral`, `YlOrRd`).
    fn anchors(self) -> &'static [(u8, u8, u8)] {
        match self {
            ColorMap::Blues => &[
                (247, 251, 255),
                (198, 219, 239),
                (107, 174, 214),
                (33, 113, 181),
                (8, 48, 107),
            ],
            ColorMap::Reds => &[
                (255, 245, 240),
                (252, 187, 161),
                (251, 106, 74),
                (203, 24, 29),
                (103, 0, 13),
            ],
            ColorMap::Grayscale => &[(255, 255, 255), (0, 0, 0)],
            ColorMap::OrangeToRed => &[
                (255, 247, 236),
                (253, 212, 158),
                (252, 141, 89),
                (215, 48, 31),
                (127, 0, 0),
            ],
            ColorMap::YellowToOrangeToRed => &[
                (255, 255, 204),
                (254, 217, 118),
                (253, 141, 60),
                (227, 26, 28),
                (128, 0, 38),
            ],
            ColorMap::BlueToWhiteToRed => &[(0, 0, 255), (255, 255, 255), (255, 0, 0)],
            ColorMap::BlueToRedToGreen => &[(0, 0, 255), (255, 0, 0), (0, 255, 0)],
            ColorMap::CoolToWarm => &[(0, 255, 255), (255, 0, 255)],
            ColorMap::Jet => &[
                (0, 0, 128),
                (0, 0, 255),
                (0, 128, 255),
                (0, 255, 255),
                (128, 255, 128),
                (255, 255, 0),
                (255, 128, 0),
                (255, 0, 0),
                (128, 0, 0),
            ],
            ColorMap::Paired => &[
                (166, 206, 227),
                (31, 120, 180),
                (178, 223, 138),
                (51, 160, 44),
                (251, 154, 153),
                (227, 26, 28),
                (253, 191, 111),
                (255, 127, 0),
                (202, 178, 214),
                (106, 61, 154),
                (255, 255, 153),
                (177, 89, 40),
            ],
            ColorMap::PurpleToGreen => &[
                (64, 0, 75),
                (118, 42, 131),
                (153, 112, 171),
                (194, 165, 207),
                (231, 212, 232),
                (247, 247, 247),
                (217, 240, 211),
                (166, 219, 160),
                (90, 174, 97),
                (27, 120, 55),
                (0, 68, 27),
            ],
            ColorMap::RedToBlue => &[
                (103, 0, 31),
                (178, 24, 43),
                (214, 96, 77),
                (244, 165, 130),
                (253, 219, 199),
                (247, 247, 247),
                (209, 229, 240),
                (146, 197, 222),
                (67, 147, 195),
                (33, 102, 172),
                (5, 48, 97),
            ],
            ColorMap::RedToYellowToBlue => &[
                (165, 0, 38),
                (215, 48, 39),
                (244, 109, 67),
                (253, 174, 97),
                (254, 224, 144),
                (255, 255, 191),
                (224, 243, 248),
                (171, 217, 233),
                (116, 173, 209),
                (69, 117, 180),
                (49, 54, 149),
            ],
            ColorMap::Spectral => &[
                (0, 0, 0),
                (119, 0, 136),
                (136, 0, 153),
                (0, 0, 170),
                (0, 0, 221),
                (0, 119, 221),
                (0, 153, 221),
                (0, 170, 170),
                (0, 170, 136),
                (0, 153, 0),
                (0, 187, 0),
                (0, 221, 0),
                (0, 255, 0),
                (187, 255, 0),
                (238, 238, 0),
                (255, 204, 0),
                (255, 153, 0),
                (255, 0, 0),
                (221, 0, 0),
                (204, 0, 0),
                (204, 204, 204),
            ],
            // matplotlib's perceptually uniform maps, sampled at nine
            // evenly spaced points.
            ColorMap::Viridis => &[
                (68, 1, 84),
                (71, 45, 123),
                (59, 82, 139),
                (44, 114, 142),
                (33, 145, 140),
                (40, 174, 128),
                (94, 201, 98),
                (173, 220, 48),
                (253, 231, 37),
            ],
            ColorMap::Plasma => &[
                (13, 8, 135),
                (76, 2, 161),
                (126, 3, 168),
                (169, 35, 149),
                (204, 71, 120),
                (229, 107, 93),
                (248, 149, 64),
                (253, 197, 39),
                (240, 249, 33),
            ],
            ColorMap::Magma => &[
                (0, 0, 4),
                (28, 16, 68),
                (79, 18, 123),
                (129, 37, 129),
                (181, 54, 122),
                (229, 80, 100),
                (251, 135, 97),
                (254, 194, 135),
                (252, 253, 191),
            ],
            ColorMap::Cividis => &[
                (0, 34, 78),
                (18, 53, 112),
                (59, 73, 108),
                (87, 93, 109),
                (112, 113, 115),
                (138, 135, 121),
                (166, 157, 117),
                (196, 181, 108),
                (254, 232, 56),
            ],
        }
    }

    /// Color for a value between 0 and 1.
    pub fn color(self, fraction: f64) -> Color {
        interpolate(self.anchors(), fraction)
    }
}

/// The color a fraction (0 to 1) of the way along a gradient through
/// `anchors`, evenly spaced; not-a-number counts as 0.
pub(crate) fn interpolate(anchors: &[(u8, u8, u8)], fraction: f64) -> Color {
    let t = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let position = t * (anchors.len() - 1) as f64;
    let low = (position.floor() as usize).min(anchors.len() - 2);
    let mix = position - low as f64;
    let channel = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * mix).round() as u8;
    let (a, b) = (anchors[low], anchors[low + 1]);
    Color::rgb(channel(a.0, b.0), channel(a.1, b.1), channel(a.2, b.2))
}

/// How rows or columns are ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Order {
    /// By hierarchical clustering, which can also be drawn as a dendrogram.
    Cluster(Linkage),
    Alphabetical,
    /// Most abundant first.
    MeanAbundance,
    /// As given.
    Original,
}

/// What a heatmap shows: `values[feature][sample]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub features: Vec<String>,
    pub samples: Vec<String>,
    pub values: Vec<Vec<f64>>,
    /// Group of each sample, as an index into `groups`.
    pub sample_groups: Vec<usize>,
    pub groups: Vec<String>,
    /// Label of the color scale.
    pub value_label: String,
    /// Color of each group; groups beyond the list use the default palette.
    pub group_colors: Vec<Color>,
    /// Another field of the metadata, shown as a second strip of color
    /// above the columns.
    pub annotation: Option<Annotation>,
}

/// The value of each sample in a field of the metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct Annotation {
    pub field: String,
    /// The value of each sample, in the order of [`Data::samples`]; empty
    /// where the metadata has none.
    pub values: Vec<String>,
}

/// Color of samples without a value in the annotation strip.
const NO_ANNOTATION: Color = Color::rgb(0xd0, 0xd0, 0xd0);

impl Annotation {
    /// The color of each sample and the entries that explain them in the
    /// legend. A field of numbers with more than six different values is
    /// colored along viridis; any other by category.
    fn colors(&self) -> (Vec<Color>, Vec<(String, Color)>) {
        let values: Vec<&str> = self.values.iter().map(|v| v.trim()).collect();
        let mut names: Vec<&str> = values.iter().copied().filter(|v| !v.is_empty()).collect();
        names.sort_unstable();
        names.dedup();
        let numbers: Option<Vec<f64>> = names
            .iter()
            .map(|v| v.parse::<f64>().ok().filter(|x| x.is_finite()))
            .collect();
        let missing = values.iter().any(|v| v.is_empty());
        let mut entries: Vec<(String, Color)> = Vec::new();
        let colors: Vec<Color> = match numbers.filter(|n| n.len() > 6) {
            Some(numbers) => {
                let (low, high) = numbers
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
                        (lo.min(v), hi.max(v))
                    });
                let span = if high > low { high - low } else { 1.0 };
                for (value, end) in [(low, 0.0), (high, 1.0)] {
                    entries.push((
                        format!(
                            "{}: {}",
                            crate::axes::field_label(&self.field),
                            text_number(value)
                        ),
                        ColorMap::Viridis.color(end),
                    ));
                }
                values
                    .iter()
                    .map(|v| match v.parse::<f64>() {
                        Ok(x) if !v.is_empty() => ColorMap::Viridis.color((x - low) / span),
                        _ => NO_ANNOTATION,
                    })
                    .collect()
            }
            None => {
                let color = |name: &str| {
                    let index = names.iter().position(|n| *n == name).unwrap_or(0);
                    crate::composition::Palette::ColorBlindSafe.color(index, names.len())
                };
                entries.extend(names.iter().map(|name| {
                    (
                        format!("{}: {name}", crate::axes::field_label(&self.field)),
                        color(name),
                    )
                }));
                values
                    .iter()
                    .map(|v| {
                        if v.is_empty() {
                            NO_ANNOTATION
                        } else {
                            color(v)
                        }
                    })
                    .collect()
            }
        };
        if missing {
            entries.push((
                format!("{}: (none)", crate::axes::field_label(&self.field)),
                NO_ANNOTATION,
            ));
        }
        (colors, entries)
    }
}

/// Each value of a row as the number of standard deviations it lies from
/// the mean of the row; zeros for a row that does not vary.
pub fn z_scores(row: &[f64]) -> Vec<f64> {
    let finite: Vec<f64> = row.iter().copied().filter(|v| v.is_finite()).collect();
    let n = finite.len() as f64;
    let mean = finite.iter().sum::<f64>() / n.max(1.0);
    let sd = if finite.len() > 1 {
        (finite.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
    } else {
        0.0
    };
    row.iter()
        .map(|&v| {
            if !v.is_finite() {
                v
            } else if sd > 0.0 {
                (v - mean) / sd
            } else {
                0.0
            }
        })
        .collect()
}

/// The angle of the names beneath the columns, if they are not upright.
fn column_angle(angle: Option<f64>) -> Option<f64> {
    angle
        .filter(|a| a.is_finite())
        .map(|a| a.clamp(0.0, 90.0))
        .filter(|&a| a < 90.0)
}

/// The style of a name beneath a column, written at `angle` degrees from
/// level and ending beneath the column, or upright if there is no angle.
pub(crate) fn column_name_style(size: f64, angle: Option<f64>) -> TextStyle {
    let style = TextStyle::new(size);
    match column_angle(angle) {
        None => style.align(HAlign::Right, VAlign::Middle).rotated(90.0),
        Some(angle) if angle <= 0.0 => style.align(HAlign::Center, VAlign::Top),
        Some(angle) => style.align(HAlign::Right, VAlign::Top).rotated(angle),
    }
}

/// The height such a name takes, and how far it reaches to the left of
/// the middle of its column.
pub(crate) fn column_name_extent(name: &str, size: f64, angle: Option<f64>) -> (f64, f64) {
    let width = text::width(name, size);
    match column_angle(angle) {
        None => (width, size / 2.0),
        Some(angle) if angle <= 0.0 => (size * 1.2, width / 2.0),
        Some(angle) => {
            let (sin, cos) = angle.to_radians().sin_cos();
            (width * sin + size * 1.2 * cos, width * cos)
        }
    }
}

impl Data {
    /// Color of the group at `index`.
    pub fn group_color(&self, index: usize) -> Color {
        self.group_colors
            .get(index)
            .copied()
            .unwrap_or_else(|| group_color(index))
    }
}

impl Data {
    /// The proportions (or, with `sequence_counts`, the raw values) of the
    /// features of a profile whose sample `i` is of group
    /// `sample_groups[i]`; `features` restricts the rows.
    pub fn from_profile(
        profile: &Profile,
        sample_groups: Vec<usize>,
        groups: Vec<String>,
        features: Option<&[String]>,
        sequence_counts: bool,
    ) -> Data {
        let chosen: Vec<&stamp_core::Feature> = match features {
            Some(names) => names.iter().filter_map(|n| profile.feature(n)).collect(),
            None => profile.features().iter().collect(),
        };
        Data {
            features: chosen.iter().map(|f| f.name.clone()).collect(),
            samples: profile.sample_names.clone(),
            values: chosen
                .iter()
                .map(|f| {
                    if sequence_counts {
                        f.counts.to_vec()
                    } else {
                        profile.percentages(f)
                    }
                })
                .collect(),
            sample_groups,
            groups,
            value_label: if sequence_counts {
                "Raw values"
            } else {
                "Proportions (%)"
            }
            .to_string(),
            group_colors: Vec::new(),
            annotation: None,
        }
    }

    /// Proportions in a two-group profile; `features` restricts the rows.
    pub fn from_group_profile(profile: &GroupProfile, features: Option<&[String]>) -> Data {
        Data::from_group_profile_field(profile, features, false)
    }

    /// As [`Data::from_group_profile`], showing sequence counts instead of
    /// proportions if `sequence_counts` is set.
    pub fn from_group_profile_field(
        profile: &GroupProfile,
        features: Option<&[String]>,
        sequence_counts: bool,
    ) -> Data {
        let first = profile.samples_in_group1().len();
        let groups = (0..profile.profile.sample_names.len())
            .map(|i| usize::from(i >= first))
            .collect();
        Data::from_profile(
            &profile.profile,
            groups,
            vec![profile.group_name1.clone(), profile.group_name2.clone()],
            features,
            sequence_counts,
        )
    }

    /// Proportions in a multiple-group profile; `features` restricts the rows.
    pub fn from_multi_group_profile(
        profile: &MultiGroupProfile,
        features: Option<&[String]>,
    ) -> Data {
        Data::from_multi_group_profile_field(profile, features, false)
    }

    /// As [`Data::from_multi_group_profile`], showing sequence counts instead
    /// of proportions if `sequence_counts` is set.
    pub fn from_multi_group_profile_field(
        profile: &MultiGroupProfile,
        features: Option<&[String]>,
        sequence_counts: bool,
    ) -> Data {
        let groups = profile
            .samples_in_groups()
            .iter()
            .enumerate()
            .flat_map(|(g, members)| std::iter::repeat_n(g, members.len()))
            .collect();
        Data::from_profile(
            &profile.profile,
            groups,
            profile.group_names.clone(),
            features,
            sequence_counts,
        )
    }
}

/// Appearance of the heatmap. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    pub row_order: Order,
    pub column_order: Order,
    pub show_row_dendrogram: bool,
    pub show_column_dendrogram: bool,
    /// Space given to each dendrogram.
    pub row_dendrogram_width: f64,
    pub column_dendrogram_height: f64,
    pub color_map: ColorMap,
    /// Show the scale that relates colors to values.
    pub show_color_scale: bool,
    /// How far the color scale reaches: from zero (on a logarithmic scale
    /// from the smallest value; for z-scores as far below zero as above),
    /// or from the smallest value drawn to the largest.
    pub color_range: ColorRange,
    /// Ends of the color scale set by hand (in the values' own units, or
    /// z-scores), overriding `color_range`; values beyond them take the
    /// color of the nearer end.
    pub color_limits: Option<(f64, f64)>,
    /// Where the legend naming the groups goes, within the whole figure.
    pub legend: LegendPosition,
    /// Mark clusters of features with a colored strip beside the feature
    /// dendrogram.
    pub show_row_clusters: bool,
    /// Features joined below this fraction of the greatest distance in the
    /// dendrogram form one cluster.
    pub row_cluster_threshold: f64,
    /// Shorten the features' names to this many characters.
    pub truncate_labels: Option<usize>,
    /// Shorten the sample and group names to this many characters.
    pub truncate_names: Option<usize>,
    /// Write the number of samples of each group after its name, as in
    /// "Greenland (7)".
    pub show_group_sizes: bool,
    /// Size of the names of the features and samples, in points.
    pub label_font_size: f64,
    /// Write the names beside the rows and beneath the columns.
    pub show_labels: bool,
    /// What the names beneath the columns name: each sample, each group
    /// (once beneath each run of its columns) or nothing.
    pub labels: Labels,
    /// Angle of the names beneath the columns, in degrees from level (0)
    /// to upright (90); `None` writes them upright.
    pub label_angle: Option<f64>,
    /// Size the figure to give every cell `cell_width` by `cell_height`
    /// rather than fitting the cells to `width` and `height`.
    pub fit_to_cells: bool,
    pub cell_width: f64,
    pub cell_height: f64,
    /// Colors from the values or from their logarithms.
    pub scale: Scale,
    /// Smallest value on a logarithmic scale; smaller values are drawn as
    /// it.
    pub log_floor: f64,
    /// Draw cells whose value is zero in grey, apart from the color scale.
    pub grey_zeros: bool,
    /// Show only this many features, those of highest mean value.
    pub max_features: Option<usize>,
    /// Color each feature by how far each sample lies from the feature's
    /// mean, in standard deviations (z-scores), on a scale centred on
    /// zero. The scale is then linear and zeros are not set apart.
    pub standardise: bool,
    /// Write each cell's value in it.
    pub show_values: bool,
    pub number_format: NumberFormat,
    pub digits: usize,
    pub value_font_size: f64,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 7.0,
            row_order: Order::Cluster(Linkage::Average),
            column_order: Order::Cluster(Linkage::Average),
            show_row_dendrogram: true,
            show_column_dendrogram: true,
            row_dendrogram_width: 1.5,
            column_dendrogram_height: 1.5,
            color_map: ColorMap::Blues,
            show_color_scale: true,
            color_range: ColorRange::Full,
            color_limits: None,
            legend: LegendPosition::LowerLeft,
            show_row_clusters: true,
            row_cluster_threshold: 0.75,
            truncate_labels: Some(50),
            truncate_names: Some(50),
            show_group_sizes: false,
            label_font_size: NOTE_SIZE,
            show_labels: true,
            labels: Labels::Samples,
            label_angle: None,
            fit_to_cells: false,
            cell_width: 0.22,
            cell_height: 0.16,
            scale: Scale::Linear,
            log_floor: 0.001,
            grey_zeros: false,
            max_features: Some(25),
            standardise: false,
            show_values: false,
            number_format: NumberFormat::Decimals,
            digits: 1,
            value_font_size: 6.0,
        }
    }
}

/// Colors of the clusters of features (ColorBrewer Set3), used in turn.
const CLUSTER_COLORS: [(u8, u8, u8); 12] = [
    (141, 211, 199),
    (255, 255, 179),
    (190, 186, 218),
    (251, 128, 114),
    (128, 177, 211),
    (253, 180, 98),
    (179, 222, 105),
    (252, 205, 229),
    (217, 217, 217),
    (188, 128, 189),
    (204, 235, 197),
    (255, 237, 111),
];

/// The cluster of each item when a dendrogram is cut at a height: items
/// joined at or below `cutoff` share a cluster. Clusters are numbered from
/// zero in the order of the dendrogram's leaves.
pub fn flat_clusters(tree: &Dendrogram, cutoff: f64) -> Vec<usize> {
    let n = tree.order.len();
    let mut parent: Vec<usize> = (0..n + tree.merges.len()).collect();
    fn root(parent: &mut [usize], mut node: usize) -> usize {
        while parent[node] != node {
            parent[node] = parent[parent[node]];
            node = parent[node];
        }
        node
    }
    for (i, merge) in tree.merges.iter().enumerate() {
        if merge.height <= cutoff {
            for child in [merge.left, merge.right] {
                let top = root(&mut parent, child);
                parent[top] = n + i;
            }
        }
    }
    let mut numbers: Vec<(usize, usize)> = Vec::new();
    let mut clusters = vec![0; n];
    for &item in &tree.order {
        let top = root(&mut parent, item);
        let number = match numbers.iter().find(|(node, _)| *node == top) {
            Some((_, number)) => *number,
            None => {
                numbers.push((top, numbers.len()));
                numbers.len() - 1
            }
        };
        clusters[item] = number;
    }
    clusters
}

/// The most rows or columns a heatmap will draw.
pub const MAX_ITEMS: usize = 1000;

/// Order of items (each a vector of values) and, if clustered, their tree.
pub(crate) fn arrange(
    items: &[Vec<f64>],
    names: &[String],
    order: Order,
) -> (Vec<usize>, Option<Dendrogram>) {
    let identity: Vec<usize> = (0..items.len()).collect();
    match order {
        Order::Original => (identity, None),
        Order::Alphabetical => {
            let mut sorted = identity;
            sorted.sort_by(|&a, &b| names[a].cmp(&names[b]));
            (sorted, None)
        }
        Order::MeanAbundance => {
            let mean = |i: usize| items[i].iter().sum::<f64>() / items[i].len().max(1) as f64;
            let mut sorted = identity;
            sorted.sort_by(|&a, &b| {
                mean(b)
                    .total_cmp(&mean(a))
                    .then_with(|| names[a].cmp(&names[b]))
            });
            (sorted, None)
        }
        Order::Cluster(linkage) => match cluster(items, linkage) {
            Some(tree) => (tree.order.clone(), Some(tree)),
            None => (identity, None),
        },
    }
}

/// Draw a dendrogram. `leaf` gives the position of each leaf along the items;
/// `height` maps a merge height to a position across them. With `vertical`,
/// leaves run along x and heights along y; otherwise the reverse.
pub(crate) fn dendrogram(
    figure: &mut Figure,
    tree: &Dendrogram,
    leaf: &dyn Fn(usize) -> f64,
    height: &dyn Fn(f64) -> f64,
    vertical: bool,
) {
    let n = tree.order.len();
    let stroke = Stroke::solid(Color::BLACK, 0.75);
    let mut rank = vec![0usize; n];
    for (position, &item) in tree.order.iter().enumerate() {
        rank[item] = position;
    }
    // Position along the items and height of every cluster.
    let mut along: Vec<f64> = (0..n).map(|item| leaf(rank[item])).collect();
    let mut across: Vec<f64> = vec![height(0.0); n];
    for merge in &tree.merges {
        let (a, b) = (along[merge.left], along[merge.right]);
        let (ha, hb, top) = (
            across[merge.left],
            across[merge.right],
            height(merge.height),
        );
        let path = [(a, ha), (a, top), (b, top), (b, hb)];
        let points: Vec<(f64, f64)> = if vertical {
            path.to_vec()
        } else {
            path.iter().map(|&(p, q)| (q, p)).collect()
        };
        figure.line(&points, stroke);
        along.push((a + b) / 2.0);
        across.push(top);
    }
}

pub fn plot(data: &Data, options: &Options) -> Figure {
    crate::axes::fitted(|| plot_unfitted(data, options))
}

/// [`plot`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn plot_unfitted(data: &Data, options: &Options) -> Figure {
    let (all_rows, columns) = (data.features.len(), data.samples.len());
    if all_rows < 2
        || columns < 2
        || data.values.len() != all_rows
        || data.values.iter().any(|r| r.len() != columns)
    {
        return Figure::message("A heatmap needs at least two features and two samples");
    }
    if columns > MAX_ITEMS {
        return Figure::message(&format!(
            "Heatmap plots are limited to {MAX_ITEMS} samples, and there are {columns}.\n\
             Use the group heatmap, which shows each group in one column,\n\
             or keep fewer samples with a sample filter."
        ));
    }
    // The features of highest mean value, in their own order, if their
    // number is limited.
    let mean = |row: &[f64]| {
        let (sum, n) = row
            .iter()
            .filter(|v| v.is_finite())
            .fold((0.0, 0usize), |(sum, n), v| (sum + v, n + 1));
        sum / n.max(1) as f64
    };
    let mut kept: Vec<usize> = (0..all_rows).collect();
    let cap = options.max_features.map(|n| n.max(2));
    if let Some(cap) = cap.filter(|&cap| cap < all_rows) {
        kept.sort_by(|&a, &b| {
            mean(&data.values[b])
                .total_cmp(&mean(&data.values[a]))
                .then(a.cmp(&b))
        });
        kept.truncate(cap);
        kept.sort_unstable();
    }
    let rows = kept.len();
    if rows > MAX_ITEMS {
        return Figure::message(&format!(
            "Heatmap plots are limited to {MAX_ITEMS} features, and there are {rows}. \
             Filter the features first."
        ));
    }
    let features: Vec<String> = kept.iter().map(|&r| data.features[r].clone()).collect();
    let original: Vec<Vec<f64>> = kept.iter().map(|&r| data.values[r].clone()).collect();

    // What colors the cells: the values, their logarithms, or how far
    // each lies from the mean of its feature.
    let standardised = options.standardise;
    let log = options.scale == Scale::Log10 && !standardised;
    let floor = options.log_floor.max(1e-12);
    let is_zero = |v: f64| v == 0.0 && options.grey_zeros && !standardised;
    let scaled: Vec<Vec<f64>> = original
        .iter()
        .map(|row| {
            if standardised {
                z_scores(row)
            } else if log {
                row.iter()
                    .map(|&v| {
                        if v.is_finite() {
                            v.max(floor).log10()
                        } else {
                            v
                        }
                    })
                    .collect()
            } else {
                row.clone()
            }
        })
        .collect();
    let data_range = original
        .iter()
        .flatten()
        .zip(scaled.iter().flatten())
        .filter(|&(&v, s)| s.is_finite() && !is_zero(v))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (_, &s)| {
            (lo.min(s), hi.max(s))
        });
    let full = if standardised {
        // Centred on the mean of each feature.
        let furthest = data_range.0.abs().max(data_range.1.abs());
        // Every feature constant: every z-score is 0, the middle of the
        // scale.
        let furthest = if furthest > 0.0 { furthest } else { 1.0 };
        (-furthest, furthest)
    } else if options.grey_zeros && !log {
        // Apart from the zeros, the scale still starts at zero.
        (data_range.0.min(0.0), data_range.1)
    } else {
        data_range
    };
    // Limits set by hand are values; on a logarithmic scale, their
    // logarithms.
    let limits = options.color_limits.map(|(a, b)| {
        if log {
            (a.max(floor).log10(), b.max(floor).log10())
        } else {
            (a, b)
        }
    });
    let (low, high) = color_scale_ends(options.color_range, limits, full, data_range);
    let span = high - low;
    let any_zero = original.iter().flatten().any(|&v| is_zero(v));

    // Rows and columns are clustered by what is drawn, and put in order
    // of abundance by the values themselves.
    let columns_of = |values: &[Vec<f64>]| -> Vec<Vec<f64>> {
        (0..columns)
            .map(|c| values.iter().map(|r| r[c]).collect())
            .collect()
    };
    let (row_order, row_tree) = match options.row_order {
        Order::MeanAbundance => arrange(&original, &features, Order::MeanAbundance),
        order => arrange(&scaled, &features, order),
    };
    let (column_order, column_tree) = match options.column_order {
        Order::MeanAbundance => {
            arrange(&columns_of(&original), &data.samples, Order::MeanAbundance)
        }
        order => arrange(&columns_of(&scaled), &data.samples, order),
    };
    let row_tree = row_tree.filter(|_| options.show_row_dendrogram);
    let column_tree = column_tree.filter(|_| options.show_column_dendrogram);

    let shorten = |name: &str| match options.truncate_labels {
        Some(length) => text::truncate(name, length),
        None => name.to_string(),
    };
    let row_labels: Vec<String> = row_order.iter().map(|&r| shorten(&features[r])).collect();
    let shorten_name = |name: &str| match options.truncate_names {
        Some(length) => text::truncate(name, length),
        None => name.to_string(),
    };
    // The names beneath the columns, each with the number of columns it
    // names from the left and how many columns it spans: a sample's name,
    // or a group's beneath each run of its samples.
    let group_of = |c: usize| data.sample_groups.get(c).copied().unwrap_or(0);
    // A group's name, with the number of its samples (its columns) where
    // asked.
    let group_name = |group: usize| {
        let size = data.sample_groups.iter().filter(|&&g| g == group).count();
        crate::axes::group_label(
            data.groups.get(group).map_or("", String::as_str),
            options.truncate_names,
            options.show_group_sizes.then_some(size),
        )
    };
    let column_names: Vec<(usize, usize, String)> = match options.labels {
        Labels::Samples => column_order
            .iter()
            .enumerate()
            .map(|(position, &c)| (position, 1, shorten_name(&data.samples[c])))
            .collect(),
        Labels::Groups => {
            let mut runs: Vec<(usize, usize, usize)> = Vec::new();
            for (position, &c) in column_order.iter().enumerate() {
                match runs.last_mut() {
                    Some((group, _, count)) if *group == group_of(c) => *count += 1,
                    _ => runs.push((group_of(c), position, 1)),
                }
            }
            runs.into_iter()
                .map(|(group, first, count)| (first, count, group_name(group)))
                .collect()
        }
        Labels::None => Vec::new(),
    };
    // Without the names, neither the features' nor the columns'.
    let column_names = if options.show_labels {
        column_names
    } else {
        Vec::new()
    };
    let row_label_width = row_labels
        .iter()
        .filter(|_| options.show_labels)
        .map(|l| text::width(l, options.label_font_size))
        .fold(0.0, f64::max);
    let name_extent =
        |name: &str| column_name_extent(name, options.label_font_size, options.label_angle);
    let column_label_height = column_names
        .iter()
        .map(|(_, _, name)| name_extent(name).0)
        .fold(0.0, f64::max);

    // The value written in each cell, which sets the smallest cell when
    // the figure is fitted to its cells.
    let cell_text = |row: usize, column: usize| {
        let value = if standardised {
            scaled[row][column]
        } else {
            original[row][column]
        };
        format_value(value, options.number_format, options.digits)
    };
    let widest_value = if options.show_values {
        (0..rows)
            .flat_map(|r| (0..columns).map(move |c| (r, c)))
            .map(|(r, c)| text::width(&cell_text(r, c), options.value_font_size))
            .fold(0.0, f64::max)
    } else {
        0.0
    };

    // A second field of the metadata, in a strip beneath that of the
    // groups.
    let annotation = data
        .annotation
        .as_ref()
        .filter(|a| a.values.len() == columns)
        .map(Annotation::colors);

    let margin = 0.15 * INCH;
    let strip = 6.0; // group color strip above the columns
    let strips = (strip + 2.0) * if annotation.is_some() { 2.0 } else { 1.0 };
    // The color scale along the bottom: its bar and end values (22 points
    // up from the margin) and its title above, clear of the column names.
    let legend_height = if options.show_color_scale {
        22.0 + 3.0 + crate::axes::line_height(fonts().axis_label) + 3.0
    } else {
        0.0
    };
    let row_clusters = row_tree
        .as_ref()
        .filter(|_| options.show_row_clusters)
        .map(|tree| flat_clusters(tree, options.row_cluster_threshold * tree.max_height()));
    // Room for the strip of cluster colors beside the feature dendrogram.
    let cluster_strip = if row_clusters.is_some() {
        strip + 2.0
    } else {
        0.0
    };
    let mut left = margin
        + if row_tree.is_some() {
            options.row_dendrogram_width * INCH
        } else {
            0.0
        }
        + cluster_strip;
    // A first name written at an angle would reach past the left edge.
    if let Some((_, _, name)) = column_names
        .first()
        .filter(|_| options.label_angle.is_some())
    {
        left = left.max(margin + name_extent(name).1);
    }
    let top = margin
        + if column_tree.is_some() {
            options.column_dendrogram_height * INCH
        } else {
            0.0
        }
        + strips;
    let right_of_cells = 4.0 + row_label_width + margin;
    let below_cells = 4.0 + column_label_height + legend_height + margin;
    // The width of a cell when the figure is fitted to its cells.
    let fitted_cell_w = (options.cell_width * INCH).max(if options.show_values {
        widest_value + 3.0
    } else {
        1.0
    });
    // Any later name at an angle, not only the first, can reach past the
    // left edge. Cells of a set width move over whole; cells that share
    // the figure's width narrow, which moves them less the further right
    // they are.
    if options.label_angle.is_some() {
        let columns = columns as f64;
        let fixed_cell = options.fit_to_cells.then_some(fitted_cell_w);
        // The set width is asked for only where the cells share it: cells
        // of a set size make the figure as wide as they need.
        let shared = if options.fit_to_cells {
            0.0
        } else {
            crate::axes::set_width(options.width) - left - right_of_cells
        };
        left += crate::axes::room_for_names(
            margin,
            column_names.iter().map(|(first, count, name)| {
                let middle = *first as f64 + *count as f64 / 2.0;
                let reach = name_extent(name).1;
                match fixed_cell {
                    Some(cell) => (left + cell * middle, reach, 1.0),
                    None => (
                        left + shared * middle / columns,
                        reach,
                        1.0 - middle / columns,
                    ),
                }
            }),
        );
    }
    let (cell_w, cell_h, mut figure) = if options.fit_to_cells {
        let cell_w = fitted_cell_w;
        let cell_h = (options.cell_height * INCH).max(if options.show_values {
            options.value_font_size * 1.15
        } else {
            1.0
        });
        let width = (left + cell_w * columns as f64 + right_of_cells).max(3.5 * INCH);
        let height = top + cell_h * rows as f64 + below_cells;
        (cell_w, cell_h, Figure::new(width, height))
    } else {
        let figure = Figure::with_size_inches(options.width, options.height);
        let (w, h) = (
            figure.width - left - right_of_cells,
            figure.height - top - below_cells,
        );
        if !crate::axes::room(w - 0.5 * INCH, h - 0.5 * INCH) {
            return Figure::message("The figure is too small for this heatmap; increase its size or shorten the dendrograms");
        }
        (w / columns as f64, h / rows as f64, figure)
    };
    let right = left + cell_w * columns as f64;
    let bottom = top + cell_h * rows as f64;

    let value_style = TextStyle::new(options.value_font_size).align(HAlign::Center, VAlign::Middle);
    for (r, &row) in row_order.iter().enumerate() {
        for (c, &column) in column_order.iter().enumerate() {
            let color = if is_zero(original[row][column]) {
                ZERO_COLOR
            } else {
                options.color_map.color((scaled[row][column] - low) / span)
            };
            let (x, y) = (left + cell_w * c as f64, top + cell_h * r as f64);
            // Cells overlap slightly so no background shows between them.
            figure.rect(x, y, cell_w + 0.3, cell_h + 0.3, Some(color), None);
            if options.show_values && original[row][column].is_finite() {
                figure.text(
                    x + cell_w / 2.0,
                    y + cell_h / 2.0,
                    cell_text(row, column),
                    value_style.color(text_color_on(color)),
                );
            }
        }
    }
    figure.rect(
        left,
        top,
        right - left,
        bottom - top,
        None,
        Some(Stroke::solid(Color::BLACK, 0.5)),
    );
    for (r, &row) in row_order.iter().enumerate() {
        figure.region(
            left,
            top + cell_h * r as f64,
            right - left,
            cell_h,
            &features[row],
            features[row].clone(),
        );
        // A row, even a short one.
        figure.mark_last(crate::figure::Mark::Outline);
    }

    // Labels, when the cells are large enough to read them.
    let style = TextStyle::new(options.label_font_size);
    if options.show_labels && cell_h >= options.label_font_size * 0.8 {
        for (r, label) in row_labels.iter().enumerate() {
            figure.text(
                right + 4.0,
                top + cell_h * (r as f64 + 0.5),
                label.clone(),
                style.align(HAlign::Left, VAlign::Middle),
            );
        }
    }
    let column_style = column_name_style(options.label_font_size, options.label_angle);
    for (first, count, label) in &column_names {
        if cell_w * *count as f64 >= options.label_font_size * 0.8 {
            figure.text(
                left + cell_w * (*first as f64 + *count as f64 / 2.0),
                bottom + 4.0,
                label.clone(),
                column_style,
            );
        }
    }

    // Group of each sample, and beneath it the sample's value in the
    // second field.
    for (c, &column) in column_order.iter().enumerate() {
        let group = group_of(column);
        figure.rect(
            left + cell_w * c as f64,
            top - strips,
            cell_w + 0.3,
            strip,
            Some(data.group_color(group)),
            None,
        );
        if let Some((colors, _)) = &annotation {
            figure.rect(
                left + cell_w * c as f64,
                top - strip - 2.0,
                cell_w + 0.3,
                strip,
                Some(colors[column]),
                None,
            );
        }
        // The strips above a column stand for its sample.
        let sample = &data.samples[column];
        let mut tooltip = format!(
            "{sample}\n{}",
            data.groups.get(group).map_or("", String::as_str)
        );
        if let Some(field) = &data.annotation {
            let value = field.values.get(column).map_or("", String::as_str);
            tooltip.push_str(&format!("\n{}: {value}", field.field));
        }
        figure.sample_region(
            left + cell_w * c as f64,
            top - strips,
            cell_w,
            strips,
            sample,
            tooltip,
        );
        // A strip, even a square one; highlighted, its whole column.
        figure.mark_last(crate::figure::Mark::Outline);
        figure.outline_last(
            left + cell_w * c as f64,
            top - strips,
            cell_w,
            bottom - top + strips,
        );
    }

    if let Some(clusters) = &row_clusters {
        for (r, &row) in row_order.iter().enumerate() {
            let (red, green, blue) = CLUSTER_COLORS[clusters[row] % CLUSTER_COLORS.len()];
            figure.rect(
                left - cluster_strip,
                top + cell_h * r as f64,
                strip,
                cell_h + 0.3,
                Some(Color::rgb(red, green, blue)),
                None,
            );
        }
    }
    if let Some(tree) = &row_tree {
        let max = tree.max_height().max(f64::MIN_POSITIVE);
        let leaf = |position: usize| top + cell_h * (position as f64 + 0.5);
        let base = left - cluster_strip - 2.0;
        let across = |h: f64| base - (base - margin) * h / max;
        dendrogram(&mut figure, tree, &leaf, &across, false);
    }
    if let Some(tree) = &column_tree {
        let max = tree.max_height().max(f64::MIN_POSITIVE);
        let base = top - strips - 2.0;
        let leaf = |position: usize| left + cell_w * (position as f64 + 0.5);
        let across = |h: f64| base - (base - margin) * h / max;
        dendrogram(&mut figure, tree, &leaf, &across, true);
    }

    let mut entries: Vec<(String, Color)> = data
        .groups
        .iter()
        .enumerate()
        .map(|(g, _)| (group_name(g), data.group_color(g)))
        .collect();
    if let Some((_, explained)) = &annotation {
        entries.extend(explained.iter().cloned());
    }
    let legend_width = crate::axes::LEGEND_MARK
        + crate::axes::LEGEND_MARK_GAP
        + entries
            .iter()
            .map(|(name, _)| text::width(name, fonts().legend))
            .fold(0.0, f64::max);

    if options.show_color_scale {
        // The scale sits in the band along the bottom, clear of a legend in
        // the lower-left corner.
        let mut bar_left = if options.legend == LegendPosition::LowerLeft {
            margin + 8.0 + legend_width + 0.25 * INCH
        } else {
            margin
        };
        // The scale narrows to fit the figure; where even a short one does
        // not fit beside the legend (a long group name in a narrow figure),
        // it goes against the right edge instead of past it.
        let swatch = if any_zero { 22.0 } else { 0.0 };
        let right_edge = figure.width - margin;
        let min_bar = 0.6 * INCH;
        if right_edge - bar_left - swatch < min_bar {
            bar_left = (right_edge - swatch - 1.5 * INCH).max(margin);
        }
        let bar_w = (right_edge - bar_left - swatch).clamp(0.0, 1.5 * INCH);
        let (bar_top, bar_h) = (figure.height - margin - 22.0, 8.0);
        if any_zero {
            // What a grey cell is: a swatch for zero before the scale.
            figure.rect(
                bar_left,
                bar_top,
                10.0,
                bar_h,
                Some(ZERO_COLOR),
                Some(Stroke::solid(Color::BLACK, 0.5)),
            );
            figure.text(
                bar_left + 5.0,
                bar_top + bar_h + 3.0,
                "0",
                tick_style().align(HAlign::Center, VAlign::Top),
            );
            bar_left += 22.0;
        }
        let steps = 60;
        for i in 0..steps {
            let color = options.color_map.color(i as f64 / (steps - 1) as f64);
            figure.rect(
                bar_left + bar_w * i as f64 / steps as f64,
                bar_top,
                bar_w / steps as f64 + 0.3,
                bar_h,
                Some(color),
                None,
            );
        }
        figure.rect(
            bar_left,
            bar_top,
            bar_w,
            bar_h,
            None,
            Some(Stroke::solid(Color::BLACK, 0.5)),
        );
        let end = |value: f64| {
            if log {
                format_significant(10f64.powf(value), 2)
            } else {
                format!("{value:.2}")
            }
        };
        figure.text(
            bar_left,
            bar_top + bar_h + 3.0,
            end(low),
            tick_style().align(HAlign::Left, VAlign::Top),
        );
        figure.text(
            bar_left + bar_w,
            bar_top + bar_h + 3.0,
            end(high),
            tick_style().align(HAlign::Right, VAlign::Top),
        );
        let title = if standardised {
            format!("{} (z-score)", data.value_label)
        } else if log {
            format!("{} (log scale)", data.value_label)
        } else {
            data.value_label.clone()
        };
        // Centred over the bar, but not past the edges of the figure.
        let half = text::width(&title, fonts().axis_label) / 2.0;
        let centre = (bar_left + bar_w / 2.0)
            .min(right_edge - half)
            .max(margin + half);
        figure.text(
            centre,
            bar_top - 3.0,
            title,
            axis_label_style().align(HAlign::Center, VAlign::Bottom),
        );
    }

    // The groups, in a corner of the whole figure as in STAMP v2.
    let whole = Frame {
        left: margin - 8.0,
        top: margin - 8.0,
        right: figure.width - margin + 8.0,
        bottom: figure.height - margin + 8.0,
    };
    legend(&mut figure, &whole, &entries, options.legend);
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::{ItemKind, Shape};

    fn data() -> Data {
        Data {
            features: vec!["zeta".into(), "alpha".into(), "mid".into()],
            samples: vec!["s1".into(), "s2".into(), "s3".into(), "s4".into()],
            values: vec![
                vec![1.0, 9.0, 1.2, 9.5],
                vec![5.0, 5.1, 5.0, 5.2],
                vec![1.1, 8.0, 1.0, 9.0],
            ],
            sample_groups: vec![0, 1, 0, 1],
            groups: vec!["Lean".into(), "Obese".into()],
            value_label: "Proportions (%)".to_string(),
            group_colors: Vec::new(),
            annotation: None,
        }
    }

    /// The color scale stays inside the figure beside a legend widened by
    /// a long group name, and its title stays clear of the column names.
    #[test]
    fn the_color_scale_stays_inside_the_figure() {
        let n = 14;
        let data = Data {
            features: vec!["x".into(), "y".into(), "z".into()],
            samples: (0..n).map(|i| format!("S{i}")).collect(),
            values: vec![
                (0..n).map(|i| i as f64).collect(),
                (0..n).map(|i| (n - i) as f64).collect(),
                (0..n).map(|i| (i % 3) as f64).collect(),
            ],
            sample_groups: (0..n).map(|i| i / 2).collect(),
            groups: (0..n / 2)
                .map(|g| match g {
                    1 => "Glacier-fed stream sediment of the far north".to_string(),
                    _ => format!("G{g}"),
                })
                .collect(),
            value_label: "Proportions (%)".into(),
            group_colors: Vec::new(),
            annotation: None,
        };
        for width in [3.0, 3.5, 4.0, 6.0] {
            for grey_zeros in [false, true] {
                let options = Options {
                    width,
                    grey_zeros,
                    ..Options::default()
                };
                let figure = plot(&data, &options);
                let boxes: Vec<(String, (f64, f64, f64, f64))> = figure
                    .shapes
                    .iter()
                    .filter_map(|s| match s {
                        Shape::Text { x, y, text, style } => {
                            Some((text.clone(), crate::axes::text_box(*x, *y, text, style)))
                        }
                        _ => None,
                    })
                    .collect();
                for (text, (left, _, right, _)) in &boxes {
                    assert!(
                        *left >= -1e-6 && *right <= figure.width + 1e-6,
                        "{width} {grey_zeros}: {text} from {left} to {right} of {}",
                        figure.width
                    );
                }
                let names_end = boxes
                    .iter()
                    .filter(|(text, _)| text.starts_with('S'))
                    .map(|(_, b)| b.3)
                    .fold(f64::NEG_INFINITY, f64::max);
                let title_top = boxes
                    .iter()
                    .find(|(text, _)| text == "Proportions (%)")
                    .map(|(_, b)| b.1)
                    .unwrap_or_else(|| panic!("{width} {grey_zeros}: {boxes:?}"));
                assert!(title_top >= names_end, "{width} {grey_zeros}");
            }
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

    fn row_order(figure: &Figure) -> Vec<String> {
        figure
            .regions
            .iter()
            .filter(|r| r.kind == ItemKind::Feature)
            .map(|r| r.item.clone())
            .collect()
    }

    /// The strips above each column stand for its sample, by name, so
    /// that clicking them can show the sample; they lie above the cells.
    #[test]
    fn the_strips_of_a_column_are_its_sample() {
        let figure = plot(&data(), &Options::default());
        let samples: Vec<&crate::figure::Region> = figure
            .regions
            .iter()
            .filter(|r| r.kind == ItemKind::Sample)
            .collect();
        let mut names: Vec<&str> = samples.iter().map(|r| r.item.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["s1", "s2", "s3", "s4"]);
        let top = figure
            .regions
            .iter()
            .filter(|r| r.kind == ItemKind::Feature)
            .map(|r| r.y)
            .fold(f64::INFINITY, f64::min);
        for region in &samples {
            assert!(region.y + region.height <= top + 1e-9);
            assert!(region.tooltip.starts_with(&format!("{}\n", region.item)));
            let centre = (
                region.x + region.width / 2.0,
                region.y + region.height / 2.0,
            );
            assert_eq!(
                figure.region_at(centre.0, centre.1).unwrap().item,
                region.item
            );
        }
    }

    #[test]
    fn the_columns_can_be_named_by_group() {
        let names = |labels: Labels, column_order: Order| {
            let figure = plot(
                &data(),
                &Options {
                    labels,
                    column_order,
                    legend: LegendPosition::None,
                    ..Options::default()
                },
            );
            texts(&figure)
                .into_iter()
                .filter(|t| t.starts_with('s') || t == "Lean" || t == "Obese")
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(Labels::Samples, Order::Original),
            ["s1", "s2", "s3", "s4"]
        );
        assert!(names(Labels::None, Order::Original).is_empty());
        // In the given order the groups alternate, so every column is named;
        // clustered, the samples of each group are together and the group is
        // named once beneath them.
        assert_eq!(
            names(Labels::Groups, Order::Original),
            ["Lean", "Obese", "Lean", "Obese"]
        );
        let mut clustered = names(Labels::Groups, Order::Cluster(Linkage::Average));
        clustered.sort();
        assert_eq!(clustered, ["Lean", "Obese"]);
    }

    #[test]
    fn color_maps_run_from_light_to_dark() {
        assert_eq!(ColorMap::Blues.color(0.0), Color::rgb(247, 251, 255));
        assert_eq!(ColorMap::Blues.color(1.0), Color::rgb(8, 48, 107));
        assert_eq!(ColorMap::Grayscale.color(0.5), Color::rgb(128, 128, 128));
        assert_eq!(ColorMap::BlueToWhiteToRed.color(0.5), Color::WHITE);
        assert_eq!(ColorMap::Reds.color(f64::NAN), ColorMap::Reds.color(0.0));
        assert_eq!(ColorMap::Reds.color(7.0), ColorMap::Reds.color(1.0));
    }

    #[test]
    fn clustering_puts_similar_rows_and_columns_together() {
        let figure = plot(&data(), &Options::default());
        let order = row_order(&figure);
        let position = |name: &str| order.iter().position(|n| n == name).unwrap();
        assert_eq!(position("zeta").abs_diff(position("mid")), 1);
        // 12 cells, 4 group strips, 3 cluster strips, the color bar and
        // the legend.
        let filled = figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Rect { fill: Some(_), .. }))
            .count();
        assert_eq!(filled, 12 + 4 + 3 + 60 + 2);
        // Two dendrograms: 2 + 3 merges.
        let trees = figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Line { points, .. } if points.len() == 4))
            .count();
        assert_eq!(trees, 5);
        let texts = texts(&figure);
        for expected in [
            "zeta",
            "s4",
            "Lean",
            "Obese",
            "1.00",
            "9.50",
            "Proportions (%)",
        ] {
            assert!(texts.iter().any(|t| t == expected), "missing {expected}");
        }
    }

    #[test]
    fn other_orders_and_options() {
        let plain = |row_order| Options {
            row_order,
            column_order: Order::Original,
            show_color_scale: false,
            ..Options::default()
        };
        assert_eq!(
            row_order(&plot(&data(), &plain(Order::Alphabetical))),
            ["alpha", "mid", "zeta"]
        );
        assert_eq!(
            row_order(&plot(&data(), &plain(Order::MeanAbundance))),
            ["zeta", "alpha", "mid"]
        );
        assert_eq!(
            row_order(&plot(&data(), &plain(Order::Original))),
            ["zeta", "alpha", "mid"]
        );

        let no_trees = Options {
            show_row_dendrogram: false,
            show_column_dendrogram: false,
            ..Options::default()
        };
        let figure = plot(&data(), &no_trees);
        assert!(!figure
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Line { points, .. } if points.len() == 4)));
    }

    fn cell_fills(figure: &Figure) -> Vec<(f64, f64, Color)> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect {
                    width,
                    height,
                    fill: Some(fill),
                    stroke: None,
                    ..
                } => Some((*width, *height, *fill)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn rows_can_be_standardised() {
        assert_eq!(z_scores(&[1.0, 2.0, 3.0]), [-1.0, 0.0, 1.0]);
        assert_eq!(z_scores(&[4.0, 4.0, 4.0]), [0.0, 0.0, 0.0]);
        let with_gap = z_scores(&[1.0, f64::NAN, 3.0]);
        assert!(with_gap[1].is_nan() && (with_gap[2] - 0.5f64.sqrt()).abs() < 1e-12);

        let figure = plot(
            &data(),
            &Options {
                standardise: true,
                // Ignored: z-scores are on a linear scale, zeros with the rest.
                scale: Scale::Log10,
                grey_zeros: true,
                ..Options::default()
            },
        );
        let texts = texts(&figure);
        assert!(texts.contains(&"Proportions (%) (z-score)".to_string()));
        // The scale is centred on zero: its ends are the same distance away.
        let ends: Vec<f64> = texts.iter().filter_map(|t| t.parse().ok()).collect();
        assert_eq!(ends.len(), 2);
        assert!(ends[0] < 0.0 && (ends[0] + ends[1]).abs() < 1e-9);
        // The feature that barely varies is as strongly colored as the
        // others: its highest sample has the largest z-score of its row.
        let alpha = z_scores(&data().values[1]);
        assert!(alpha[3] > 1.0);
    }

    #[test]
    fn rows_that_do_not_vary_take_the_middle_color_when_standardised() {
        let mut flat = data();
        for row in &mut flat.values {
            let first = row[0];
            row.iter_mut().for_each(|v| *v = first);
        }
        let options = Options {
            standardise: true,
            ..Options::default()
        };
        let figure = plot(&flat, &options);
        // The cells come first (then the color bar).
        let cells = flat.values.len() * flat.values[0].len();
        let fills: Vec<Color> = cell_fills(&figure)
            .iter()
            .take(cells)
            .map(|c| c.2)
            .collect();
        assert_eq!(fills.len(), cells);
        // Every z-score is 0, the middle of a scale from -1 to 1.
        let middle = options.color_map.color(0.5);
        assert!(fills.iter().all(|&c| c == middle), "{fills:?} {middle:?}");
        let ends: Vec<f64> = texts(&figure)
            .iter()
            .filter_map(|t| t.parse().ok())
            .collect();
        assert_eq!(ends, [-1.0, 1.0]);
    }

    #[test]
    fn logarithmic_colors_grey_zeros_and_values_in_the_cells() {
        let log = plot(
            &data(),
            &Options {
                scale: Scale::Log10,
                ..Options::default()
            },
        );
        let log_texts = texts(&log);
        assert!(log_texts.contains(&"Proportions (%) (log scale)".to_string()));
        assert!(log_texts.contains(&"1.0".to_string()) && log_texts.contains(&"9.5".to_string()));
        // On a logarithmic scale 5 lies well past the middle of 1 to 9.5.
        let linear = plot(&data(), &Options::default());
        let shade =
            |figure: &Figure| -> Vec<Color> { cell_fills(figure).iter().map(|c| c.2).collect() };
        assert_ne!(shade(&log), shade(&linear));

        let mut zeros = data();
        zeros.values[0][0] = 0.0;
        let grey = plot(
            &zeros,
            &Options {
                grey_zeros: true,
                ..Options::default()
            },
        );
        assert_eq!(
            cell_fills(&grey)
                .iter()
                .filter(|c| c.2 == ZERO_COLOR)
                .count(),
            1
        );
        // The swatch that explains it, and a scale that starts at zero.
        let grey_texts = texts(&grey);
        assert!(grey_texts.contains(&"0".to_string()) && grey_texts.contains(&"0.00".to_string()));
        let plain = plot(&zeros, &Options::default());
        assert!(cell_fills(&plain).iter().all(|c| c.2 != ZERO_COLOR));

        let written = plot(
            &data(),
            &Options {
                show_values: true,
                digits: 1,
                ..Options::default()
            },
        );
        let written = texts(&written);
        for value in ["1.0", "9.5", "5.2", "8.0"] {
            assert!(written.contains(&value.to_string()), "{value}");
        }
    }

    #[test]
    fn the_most_abundant_features_and_cells_of_a_chosen_size() {
        let capped = plot(
            &data(),
            &Options {
                max_features: Some(2),
                row_order: Order::Original,
                ..Options::default()
            },
        );
        // "mid" has the lowest mean (4.775 against 5.175 and 5.075).
        assert_eq!(row_order(&capped), ["zeta", "alpha"]);
        // No note says how many features were left out.
        assert!(!texts(&capped)
            .iter()
            .any(|t| t.contains("features of highest mean value")));
        let all = plot(
            &data(),
            &Options {
                max_features: Some(3),
                ..Options::default()
            },
        );
        assert_eq!(row_order(&all).len(), 3);
        assert!(!texts(&all).iter().any(|t| t.starts_with("The 3 features")));

        let fitted = |cell_width: f64, cell_height: f64| {
            plot(
                &data(),
                &Options {
                    fit_to_cells: true,
                    cell_width,
                    cell_height,
                    ..Options::default()
                },
            )
        };
        let small = fitted(0.5, 0.25);
        let cells: Vec<(f64, f64, Color)> = cell_fills(&small)
            .into_iter()
            .filter(|c| (c.1 - (0.25 * INCH + 0.3)).abs() < 1e-9)
            .collect();
        assert!(cells.len() >= 12);
        assert!(
            cells
                .iter()
                .filter(|c| (c.0 - (0.5 * INCH + 0.3)).abs() < 1e-9)
                .count()
                == 12
        );
        // Larger cells make a larger figure.
        let large = fitted(1.0, 0.5);
        assert!((large.width - small.width - 4.0 * 0.5 * INCH).abs() < 1e-6);
        assert!((large.height - small.height - 3.0 * 0.25 * INCH).abs() < 1e-6);
    }

    #[test]
    fn column_names_at_an_angle_and_a_second_strip() {
        let rotations = |label_angle| -> Vec<f64> {
            let figure = plot(
                &data(),
                &Options {
                    label_angle,
                    ..Options::default()
                },
            );
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text { text, style, .. } if text.starts_with('s') && text.len() == 2 => {
                        Some(style.rotation)
                    }
                    _ => None,
                })
                .collect()
        };
        assert_eq!(rotations(None), [90.0; 4]);
        assert_eq!(rotations(Some(45.0)), [45.0; 4]);
        assert_eq!(rotations(Some(0.0)), [0.0; 4]);
        // Upright names take the most room beneath the cells.
        assert!(
            column_name_extent("sample", 9.0, Some(30.0)).0
                < column_name_extent("sample", 9.0, None).0
        );

        let mut annotated = data();
        annotated.annotation = Some(Annotation {
            field: "Site".into(),
            values: vec!["x".into(), "y".into(), "x".into(), String::new()],
        });
        let figure = plot(&annotated, &Options::default());
        let plain = plot(&data(), &Options::default());
        let strips = |figure: &Figure| cell_fills(figure).iter().filter(|c| c.1 == 6.0).count();
        assert_eq!(strips(&figure), strips(&plain) + 4);
        let texts = texts(&figure);
        for entry in ["Lean", "Site: x", "Site: y", "Site: (none)"] {
            assert!(texts.contains(&entry.to_string()), "{entry}");
        }
        // The cells are a little shorter for the strip.
        assert!(figure.regions[0].height < plain.regions[0].height);
        // The two categories have colors of their own.
        let (colors, entries) = annotated.annotation.as_ref().unwrap().colors();
        assert_eq!(colors[0], colors[2]);
        assert_ne!(colors[0], colors[1]);
        assert_eq!(colors[3], NO_ANNOTATION);
        assert_eq!(entries.len(), 3);

        // Numbers with many values are colored along a scale, explained by
        // its two ends.
        let depth = Annotation {
            field: "Depth".into(),
            values: (1..=8).map(|d| format!("{}", d * 10)).collect(),
        };
        let (colors, entries) = depth.colors();
        assert_eq!(colors[0], ColorMap::Viridis.color(0.0));
        assert_eq!(colors[7], ColorMap::Viridis.color(1.0));
        assert_eq!(
            entries.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(),
            ["Depth: 10", "Depth: 80"]
        );
    }

    #[test]
    fn limits_and_degenerate_data() {
        let mut one = data();
        one.features.truncate(1);
        one.values.truncate(1);
        assert!(texts(&plot(&one, &Options::default()))[0].contains("at least two features"));

        let big = Data {
            features: (0..1001).map(|i| format!("f{i}")).collect(),
            samples: vec!["a".into(), "b".into()],
            values: vec![vec![1.0, 2.0]; 1001],
            sample_groups: vec![0, 1],
            groups: vec!["A".into(), "B".into()],
            value_label: String::new(),
            group_colors: Vec::new(),
            annotation: None,
        };
        let every = Options {
            max_features: None,
            ..Options::default()
        };
        assert!(texts(&plot(&big, &every))[0].contains("limited to 1000 features"));
        let wide = Data {
            features: vec!["f1".into(), "f2".into()],
            samples: (0..1001).map(|i| format!("s{i}")).collect(),
            values: vec![vec![1.0; 1001]; 2],
            sample_groups: vec![0; 1001],
            groups: vec!["A".into()],
            value_label: String::new(),
            group_colors: Vec::new(),
            annotation: None,
        };
        let lines = texts(&plot(&wide, &Options::default()));
        assert!(lines[0].contains("limited to 1000 samples, and there are 1001"));
        assert!(lines[1].contains("group heatmap"));
        assert!(texts(&plot(
            &data(),
            &Options {
                width: 2.0,
                ..Options::default()
            }
        ))[0]
            .contains("too small"));

        // Constant values still draw.
        let mut flat = data();
        flat.values = vec![vec![2.0; 4]; 3];
        assert_eq!(row_order(&plot(&flat, &Options::default())).len(), 3);
    }

    #[test]
    fn every_color_map_has_a_name_and_colors() {
        let mut names: Vec<&str> = ColorMap::ALL.iter().map(|m| m.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 18);
        for map in ColorMap::ALL {
            // The two ends differ, and nothing goes wrong in between.
            assert_ne!(map.color(0.0), map.color(1.0), "{}", map.name());
            for step in 0..=100 {
                map.color(f64::from(step) / 100.0);
            }
        }
        assert_eq!(ColorMap::Jet.color(0.0), Color::rgb(0, 0, 128));
        assert_eq!(ColorMap::CoolToWarm.color(0.5), Color::rgb(128, 128, 255));
        assert_eq!(ColorMap::BlueToRedToGreen.color(0.5), Color::rgb(255, 0, 0));
        assert_eq!(ColorMap::RedToBlue.color(0.5), Color::rgb(247, 247, 247));
        assert_eq!(ColorMap::Spectral.color(1.0), Color::rgb(204, 204, 204));
        // matplotlib's viridis runs from dark purple to yellow.
        assert_eq!(ColorMap::Viridis.color(0.0), Color::rgb(68, 1, 84));
        assert_eq!(ColorMap::Viridis.color(1.0), Color::rgb(253, 231, 37));
    }

    #[test]
    fn dendrograms_are_cut_into_clusters() {
        let items = vec![
            vec![0.0, 0.0],
            vec![10.0, 10.0],
            vec![0.1, 0.0],
            vec![10.0, 10.2],
            vec![30.0, 30.0],
        ];
        let tree = cluster(&items, Linkage::Average).unwrap();
        let max = tree.max_height();
        // Cut near the top: the two tight pairs join, the outlier stays apart.
        let wide = flat_clusters(&tree, 0.75 * max);
        assert_eq!(wide[0], wide[2]);
        assert_eq!(wide[1], wide[3]);
        assert_eq!(wide[0], wide[1]);
        assert_ne!(wide[0], wide[4]);
        // Cut low: only the tight pairs remain together.
        let tight = flat_clusters(&tree, 0.05 * max);
        assert_eq!(tight[0], tight[2]);
        assert_eq!(tight[1], tight[3]);
        assert_ne!(tight[0], tight[1]);
        // At the top everything is one cluster; below every merge, none.
        assert!(flat_clusters(&tree, max).iter().all(|&c| c == 0));
        let mut apart = flat_clusters(&tree, -1.0);
        apart.sort_unstable();
        assert_eq!(apart, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn cluster_strip_legend_and_counts() {
        let filled = |options: &Options| {
            plot(&data(), options)
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Rect { fill: Some(_), .. }))
                .count()
        };
        let all = filled(&Options::default());
        let no_clusters = Options {
            show_row_clusters: false,
            ..Options::default()
        };
        assert_eq!(filled(&no_clusters), all - 3);
        let no_legend = Options {
            legend: LegendPosition::None,
            ..Options::default()
        };
        assert_eq!(filled(&no_legend), all - 2);
        assert!(!texts(&plot(&data(), &no_legend)).contains(&"Lean".to_string()));

        // The legend goes to the corner asked for.
        let swatch_x = |position| {
            let figure = plot(
                &data(),
                &Options {
                    legend: position,
                    ..Options::default()
                },
            );
            let label = figure
                .shapes
                .iter()
                .position(|s| matches!(s, Shape::Text { text, .. } if text == "Lean"));
            match &figure.shapes[label.unwrap() - 1] {
                Shape::Rect { x, y, .. } => (*x, *y),
                other => panic!("{other:?}"),
            }
        };
        let (left, low) = swatch_x(LegendPosition::LowerLeft);
        let (right, high) = swatch_x(LegendPosition::UpperRight);
        assert!(left < 100.0 && right > 300.0 && low > 300.0 && high < 100.0);
    }

    /// The color scale runs from zero (beside grey zeros), from the
    /// smallest value or between limits set by hand.
    #[test]
    fn the_color_scale_runs_from_zero_the_data_or_the_limits() {
        let ends = |options: &Options| {
            let shown = texts(&plot(&data(), options));
            (
                shown.contains(&"0.00".to_string()),
                shown.contains(&"1.00".to_string()),
            )
        };
        let grey = Options {
            grey_zeros: true,
            ..Options::default()
        };
        assert_eq!(ends(&grey), (true, false));
        let data_range = Options {
            color_range: ColorRange::Data,
            ..grey.clone()
        };
        assert_eq!(ends(&data_range), (false, true));
        let limited = Options {
            color_limits: Some((2.0, 5.0)),
            ..grey.clone()
        };
        let shown = texts(&plot(&data(), &limited));
        assert!(shown.contains(&"2.00".to_string()), "{shown:?}");
        assert!(shown.contains(&"5.00".to_string()), "{shown:?}");
        assert!(!shown.contains(&"9.50".to_string()), "{shown:?}");
    }

    #[test]
    fn groups_can_be_named_with_their_sizes() {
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
        assert!(plain.contains(&"Lean".to_string()), "{plain:?}");
        assert!(!plain.contains(&"Lean (2)".to_string()), "{plain:?}");
        let sized = written(true);
        assert!(sized.contains(&"Lean (2)".to_string()), "{sized:?}");
        assert!(sized.contains(&"Obese (2)".to_string()), "{sized:?}");
    }
}
