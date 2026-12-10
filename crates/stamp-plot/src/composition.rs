//! Stacked bar plot of composition: what each sample, or each group, is
//! made of.

use stamp_core::stats::cluster::{cluster, Linkage};
use stamp_core::{Counts, Profile};

use crate::axes::{
    fonts, group_color, legend_grid, legend_line, legend_style, line_height, scaled_ticks,
    tick_style, x_axis, y_axis, y_axis_width, Frame, LabelRotation, AXES_COLOR, INCH,
    LEGEND_COLUMN_GAP, LEGEND_MARK, LEGEND_MARK_GAP,
};
use crate::axis::Ticks;
use crate::figure::{Color, Figure, HAlign, Stroke, VAlign};
use crate::text;

/// What a plot shows: `values[feature][sample]`, in percent.
#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub features: Vec<String>,
    pub samples: Vec<String>,
    /// Kept as the values that are not zero: a profile has tens of
    /// thousands of features, of which each sample has few.
    pub values: Vec<Counts>,
    /// Group of each sample, as an index into `groups`.
    pub sample_groups: Vec<usize>,
    pub groups: Vec<String>,
    /// Color of each group; groups beyond the list use the default palette.
    pub group_colors: Vec<Color>,
    /// Each sample's value of the metadata field the samples are sorted by
    /// ([`SampleOrder::MetadataField`]); empty if there is none.
    pub sort_keys: Vec<String>,
    /// Each sample's percentage of unclassified sequences that are not a
    /// feature (those counted in the totals but set aside, by "Use only for
    /// calculating feature proportions"); empty if there are none. The
    /// plot adds features named unclassified to it.
    pub unclassified: Vec<f64>,
    /// The total of each sample, which turns its percentages back into
    /// raw values ([`Options::raw_values`]); empty if it is not known.
    pub totals: Vec<f64>,
}

impl Data {
    /// The relative frequencies of every feature of a profile in each whole
    /// sample, where sample `i` belongs to group `sample_groups[i]`. They
    /// are percentages of the sample even when the profile has a parent
    /// level, so that a sample's features add up to 100%.
    pub fn from_profile(profile: &Profile, sample_groups: Vec<usize>, groups: Vec<String>) -> Data {
        let totals = profile.sample_totals();
        let values: Vec<Counts> = profile
            .features()
            .iter()
            .map(|f| {
                Counts::from_nonzero(
                    f.counts.len(),
                    f.counts
                        .nonzero()
                        .map(|(s, count)| (s, stamp_core::profile::percent(count, totals[s]))),
                )
            })
            .collect();
        // What the features leave of each sample: the unclassified
        // sequences set aside (nothing, to rounding, otherwise). Each sum
        // takes the features in order; the zeros left out change none.
        let mut sums = vec![0.0; profile.sample_names.len()];
        for row in &values {
            for (sample, value) in row.nonzero() {
                sums[sample] += value;
            }
        }
        let unclassified = (0..profile.sample_names.len())
            .map(|sample| {
                let rest = 100.0 - sums[sample];
                if totals[sample] > 0.0 && rest.is_finite() && rest > 1e-9 {
                    rest
                } else {
                    0.0
                }
            })
            .collect();
        Data {
            features: profile.features().iter().map(|f| f.name.clone()).collect(),
            samples: profile.sample_names.clone(),
            values,
            sample_groups,
            groups,
            group_colors: Vec::new(),
            sort_keys: Vec::new(),
            unclassified,
            totals,
        }
    }

    /// The data as raw values rather than percentages of each sample.
    fn in_counts(&self) -> Data {
        let total = |sample: usize| self.totals.get(sample).copied().unwrap_or(0.0);
        Data {
            values: self
                .values
                .iter()
                .map(|row| {
                    Counts::from_nonzero(
                        row.len(),
                        row.nonzero()
                            .map(|(sample, value)| (sample, value * total(sample) / 100.0)),
                    )
                })
                .collect(),
            unclassified: self
                .unclassified
                .iter()
                .enumerate()
                .map(|(sample, value)| value * total(sample) / 100.0)
                .collect(),
            ..self.clone()
        }
    }

    /// Sample `sample`'s percentage of unclassified sequences that are not
    /// a feature.
    fn set_aside(&self, sample: usize) -> f64 {
        self.unclassified.get(sample).copied().unwrap_or(0.0)
    }

    pub fn group_color(&self, index: usize) -> Color {
        self.group_colors
            .get(index)
            .copied()
            .unwrap_or_else(|| group_color(index))
    }

    /// One bar per group: the mean of each feature over the group's samples.
    /// The name of a group as a legend writes it: with the number of its
    /// samples after it, "Greenland (7)", if `with_size`. A pair of samples
    /// are groups of their own and have no size to give.
    pub(crate) fn group_name(&self, group: usize, with_size: bool) -> String {
        let members =
            || (0..self.samples.len()).filter(|&s| self.sample_groups.get(s) == Some(&group));
        let name = self.groups.get(group).map_or("", String::as_str);
        let own = members().count() == 1 && members().all(|s| self.samples[s] == name);
        crate::axes::group_label(name, None, (with_size && !own).then(|| members().count()))
    }

    /// The data with each group in place of its samples: the mean of each
    /// feature over every sample of the group.
    pub(crate) fn by_group(&self) -> Data {
        self.summarised(GroupSummary::Mean)
    }

    /// As [`Data::by_group`], with the median of each feature over every
    /// sample of the group in place of its mean: zero for a feature that
    /// fewer than half of the group's samples have. (What is set aside as
    /// unclassified and the totals stay means; nothing that draws medians
    /// uses them.)
    pub(crate) fn by_group_median(&self) -> Data {
        self.summarised(GroupSummary::Median)
    }

    fn summarised(&self, summary: GroupSummary) -> Data {
        let members: Vec<Vec<usize>> = (0..self.groups.len())
            .map(|group| {
                (0..self.samples.len())
                    .filter(|&s| self.sample_groups.get(s) == Some(&group))
                    .collect()
            })
            .collect();
        let kept: Vec<usize> = (0..self.groups.len())
            .filter(|&g| !members[g].is_empty())
            .collect();
        // The bar of each sample's group, if it has one.
        let mut bar_of = vec![usize::MAX; self.samples.len()];
        for (bar, &g) in kept.iter().enumerate() {
            for &s in &members[g] {
                bar_of[s] = bar;
            }
        }
        // Each group's sum takes its samples in order, as the values are
        // kept; the zeros left out change none. A median needs the values
        // that are not zero and how many samples the group has.
        let mut sums = vec![0.0; kept.len()];
        let mut found: Vec<Vec<f64>> = vec![Vec::new(); kept.len()];
        let values = self
            .values
            .iter()
            .map(|row| match summary {
                GroupSummary::Mean => {
                    sums.fill(0.0);
                    for (s, value) in row.nonzero() {
                        if let Some(sum) = sums.get_mut(bar_of[s]) {
                            *sum += value;
                        }
                    }
                    Counts::from_nonzero(
                        kept.len(),
                        kept.iter()
                            .enumerate()
                            .map(|(bar, &g)| (bar, sums[bar] / members[g].len() as f64)),
                    )
                }
                GroupSummary::Median => {
                    found.iter_mut().for_each(Vec::clear);
                    for (s, value) in row.nonzero() {
                        if let Some(values) = found.get_mut(bar_of[s]) {
                            values.push(value);
                        }
                    }
                    Counts::from_nonzero(
                        kept.len(),
                        kept.iter().enumerate().map(|(bar, &g)| {
                            (bar, median_with_zeros(&mut found[bar], members[g].len()))
                        }),
                    )
                }
            })
            .collect();
        Data {
            features: self.features.clone(),
            samples: kept.iter().map(|&g| self.groups[g].clone()).collect(),
            values,
            unclassified: kept
                .iter()
                .map(|&g| {
                    members[g].iter().map(|&s| self.set_aside(s)).sum::<f64>()
                        / members[g].len() as f64
                })
                .collect(),
            sample_groups: kept.clone(),
            groups: self.groups.clone(),
            group_colors: self.group_colors.clone(),
            sort_keys: Vec::new(),
            totals: if self.totals.len() == self.samples.len() {
                kept.iter()
                    .map(|&g| {
                        members[g].iter().map(|&s| self.totals[s]).sum::<f64>()
                            / members[g].len() as f64
                    })
                    .collect()
            } else {
                Vec::new()
            },
        }
    }
}

/// What stands for a feature in a group: see [`Data::by_group`].
#[derive(Clone, Copy)]
enum GroupSummary {
    Mean,
    Median,
}

/// The median of `n` values of which only those that are not zero are
/// given, none of them below zero (they are proportions): the others are
/// zeros, the smallest of the values. With an even number of values, the
/// mean of the two in the middle, as usual.
fn median_with_zeros(nonzero: &mut [f64], n: usize) -> f64 {
    if n == 0 {
        return 0.0;
    }
    nonzero.sort_by(f64::total_cmp);
    let zeros = n.saturating_sub(nonzero.len());
    let at = |i: usize| match i.checked_sub(zeros) {
        Some(i) => nonzero.get(i).copied().unwrap_or(0.0),
        None => 0.0,
    };
    if n % 2 == 1 {
        at(n / 2)
    } else {
        (at(n / 2 - 1) + at(n / 2)) / 2.0
    }
}

/// Where the list of the features goes: [`LegendPosition`], right of the
/// plot by default.
pub use crate::axes::LegendPosition as Legend;

/// The colors of the features.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Palette {
    /// Nine strong colors, then a pale shade of each.
    #[default]
    Standard,
    /// Paul Tol's "muted" scheme, which people with the common forms of
    /// color blindness can tell apart. Written `ColourBlindSafe` in
    /// settings saved before the spelling changed, which are still read.
    #[serde(alias = "ColourBlindSafe")]
    ColorBlindSafe,
    /// ColorBrewer's "Set3" without its grey.
    Pastel,
    /// ColorBrewer's "Set1" without its grey.
    Vivid,
    /// ColorBrewer's 12-class "Paired": six pairs of a pale and a strong
    /// shade.
    Paired,
    /// Tableau's classic "Tableau 20" (now "Tableau Classic 20") without
    /// its greys: nine pairs of a strong and a pale shade.
    #[serde(alias = "Classic20")]
    Classic,
    /// Tableau's "Tableau 20" of version 10.0, Maureen Stone's softer
    /// redesign of the classic one, without its greys.
    #[serde(alias = "Classic20Muted")]
    ClassicMuted,
    /// Steps along viridis, from the most abundant feature (dark) to the
    /// least (light).
    Viridis,
    /// Steps along ColorBrewer's 11-class "Spectral", from the most
    /// abundant feature (red) through yellow to the least (blue).
    Spectral,
}

/// ColorBrewer's 11-class "Spectral", red to blue.
const SPECTRAL: [(u8, u8, u8); 11] = [
    (158, 1, 66),
    (213, 62, 79),
    (244, 109, 67),
    (253, 174, 97),
    (254, 224, 139),
    (255, 255, 191),
    (230, 245, 152),
    (171, 221, 164),
    (102, 194, 165),
    (50, 136, 189),
    (94, 79, 162),
];

impl Palette {
    /// In the order they are offered: lists of colors, then gradients.
    pub const ALL: [Palette; 9] = [
        Palette::Standard,
        Palette::Classic,
        Palette::ClassicMuted,
        Palette::Paired,
        Palette::Pastel,
        Palette::Vivid,
        Palette::ColorBlindSafe,
        Palette::Viridis,
        Palette::Spectral,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Palette::Standard => "Standard",
            Palette::ColorBlindSafe => "Color-blind safe",
            Palette::Pastel => "Pastel",
            Palette::Vivid => "Vivid",
            Palette::Paired => "Paired",
            Palette::Classic => "Classic",
            Palette::ClassicMuted => "Classic muted",
            Palette::Viridis => "Viridis",
            Palette::Spectral => "Spectral",
        }
    }

    /// The name with the number of colors, as offered in the settings:
    /// "Standard (18 colors)".
    pub fn label(self) -> String {
        match self.colors() {
            Some(list) => format!("{} ({} colors)", self.name(), list.len()),
            None => format!("{} (one per feature)", self.name()),
        }
    }

    /// The palette's list of colors; `None` for the gradients (Viridis,
    /// Spectral), whose colors depend on the number of features.
    pub fn colors(self) -> Option<&'static [Color]> {
        match self {
            Palette::Standard => Some(&FEATURE_COLORS),
            Palette::ColorBlindSafe => Some(&MUTED_COLORS),
            Palette::Pastel => Some(&PASTEL_COLORS),
            Palette::Vivid => Some(&VIVID_COLORS),
            Palette::Paired => Some(&PAIRED_COLORS),
            Palette::Classic => Some(&CLASSIC_COLORS),
            Palette::ClassicMuted => Some(&CLASSIC_MUTED_COLORS),
            Palette::Viridis | Palette::Spectral => None,
        }
    }

    /// The color of the feature of `rank` (0 is the most abundant) among
    /// the `shown` drawn in their own color. The lists are used in turn
    /// if there are more features than colors.
    pub fn color(self, rank: usize, shown: usize) -> Color {
        let Some(list) = self.colors() else {
            let steps = shown.saturating_sub(1).max(1) as f64;
            let fraction = rank.min(shown) as f64 / steps;
            return match self {
                Palette::Spectral => crate::heatmap::interpolate(&SPECTRAL, fraction),
                _ => crate::heatmap::ColorMap::Viridis.color(fraction),
            };
        };
        list[rank % list.len()]
    }
}

/// What each bar stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Bars {
    Samples,
    /// The mean composition of each group's samples.
    Groups,
}

/// The order of the samples within each group, when there is a bar for
/// each sample. Groups stay in their own order, one after another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SampleOrder {
    /// Alphabetically by name.
    Name,
    /// Samples with similar profiles side by side: the leaf order of an
    /// average-linkage (UPGMA) clustering of their proportions.
    Composition,
    /// By the proportion of the most abundant feature (the lowest in the
    /// stacks), highest first.
    DominantFeature,
    /// By the value of a metadata field ([`Options::sort_field`]): as
    /// numbers, smallest first, when every value is one, and otherwise
    /// alphabetically; samples without a value last.
    MetadataField,
    /// As in the profile file.
    File,
}

impl SampleOrder {
    pub const ALL: [SampleOrder; 5] = [
        SampleOrder::Composition,
        SampleOrder::Name,
        SampleOrder::DominantFeature,
        SampleOrder::MetadataField,
        SampleOrder::File,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SampleOrder::Name => "Sample name",
            SampleOrder::Composition => "Composition",
            SampleOrder::DominantFeature => "Dominant feature",
            SampleOrder::MetadataField => "Metadata field",
            SampleOrder::File => "Order in the profile file",
        }
    }
}

/// The order of the groups, one after another: of their bars, with a bar
/// for each sample, or of the bars themselves, with a bar for each group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum GroupOrder {
    /// As in the Groups list (the order of the analysis's groups).
    #[default]
    AsGiven,
    Alphabetical,
    /// Groups with similar mean profiles side by side: the leaf order of
    /// an average-linkage (UPGMA) clustering of their mean proportions.
    Composition,
    /// By the mean proportion of the most abundant feature (the lowest in
    /// the stacks), highest first.
    DominantFeature,
}

impl GroupOrder {
    pub const ALL: [GroupOrder; 4] = [
        GroupOrder::AsGiven,
        GroupOrder::Alphabetical,
        GroupOrder::Composition,
        GroupOrder::DominantFeature,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GroupOrder::AsGiven => "As in Groups list",
            GroupOrder::Alphabetical => "Alphabetical",
            GroupOrder::Composition => "Composition",
            GroupOrder::DominantFeature => "Dominant feature",
        }
    }
}

/// What the names beneath the bars name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Labels {
    /// One name for each group, beneath its bars, tilted at 30 degrees.
    /// With a bar for each group, the name of each bar.
    Groups,
    /// The name of each bar.
    Samples,
    None,
}

impl Labels {
    pub const ALL: [Labels; 3] = [Labels::Groups, Labels::Samples, Labels::None];

    pub fn name(self) -> &'static str {
        match self {
            Labels::Groups => "Each group",
            Labels::Samples => "Each sample",
            Labels::None => "None",
        }
    }
}

/// Appearance of the plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    pub bars: Bars,
    /// Number of features drawn in their own color, most abundant first.
    /// The rest are added up as "Other".
    pub features_to_show: usize,
    /// Draw "Other" on top of the features shown.
    pub show_other: bool,
    /// Draw the unclassified sequences, as "Unclassified", at the top of
    /// each bar.
    pub show_unclassified: bool,
    /// The color of "Unclassified": a preference of the window, so not
    /// saved with the plot's options.
    #[serde(skip)]
    pub unclassified_color: Color,
    /// The order of the groups.
    pub group_order: GroupOrder,
    /// The order of the samples within each group.
    pub sample_order: SampleOrder,
    /// The metadata field of [`SampleOrder::MetadataField`].
    pub sort_field: Option<String>,
    /// What the names beneath the bars name.
    pub labels: Labels,
    /// The angle of the names beneath the bars, in degrees from
    /// horizontal (0 to 90). `None`: group names at 30 degrees, and sample
    /// names across where they fit and upright where they do not.
    pub label_angle: Option<f64>,
    /// Space between the bars of one group and those of the next, in
    /// points, when there is a bar for each sample.
    pub group_space: f64,
    /// Where the features are named.
    pub legend: Legend,
    /// Shorten feature names to this many characters.
    pub truncate_labels: Option<usize>,
    /// Shorten the sample and group names beside the bars to this many
    /// characters.
    pub truncate_names: Option<usize>,
    /// Bars lying on their sides, one beneath another, with the names to
    /// their left (written across, whatever [`Options::label_angle`]).
    pub horizontal: bool,
    /// Stack the raw values of each sample rather than their percentages,
    /// so that bars differ in length with the size of the samples. With a
    /// bar for each group, the mean raw values of its samples.
    pub raw_values: bool,
    /// The colors of the features.
    pub palette: Palette,
    /// Write each group's number of samples after its name, "Core (8)":
    /// beside a group's bar, or where the groups of the samples' bars are
    /// named.
    #[serde(alias = "show_counts")]
    pub show_group_sizes: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 5.0,
            bars: Bars::Samples,
            features_to_show: 10,
            show_other: true,
            show_unclassified: true,
            unclassified_color: UNCLASSIFIED_COLOR,
            group_order: GroupOrder::AsGiven,
            sample_order: SampleOrder::Composition,
            sort_field: None,
            labels: Labels::Groups,
            label_angle: None,
            group_space: 6.0,
            legend: Legend::Right,
            truncate_labels: Some(40),
            truncate_names: Some(40),
            horizontal: false,
            raw_values: false,
            palette: Palette::Standard,
            show_group_sizes: false,
        }
    }
}

/// Colors of the features, most abundant first: a palette of pairs of a
/// strong and a pale shade (matplotlib's "tab20" without its greys, which
/// are kept for "Other"). They are used in turn if more features are asked
/// for.
const FEATURE_COLORS: [Color; 18] = [
    Color::rgb(31, 119, 180),
    Color::rgb(255, 127, 14),
    Color::rgb(44, 160, 44),
    Color::rgb(214, 39, 40),
    Color::rgb(148, 103, 189),
    Color::rgb(140, 86, 75),
    Color::rgb(227, 119, 194),
    Color::rgb(188, 189, 34),
    Color::rgb(23, 190, 207),
    Color::rgb(174, 199, 232),
    Color::rgb(255, 187, 120),
    Color::rgb(152, 223, 138),
    Color::rgb(255, 152, 150),
    Color::rgb(197, 176, 213),
    Color::rgb(196, 156, 148),
    Color::rgb(247, 182, 210),
    Color::rgb(219, 219, 141),
    Color::rgb(158, 218, 229),
];
/// Paul Tol's "muted" qualitative scheme.
const MUTED_COLORS: [Color; 9] = [
    Color::rgb(51, 34, 136),
    Color::rgb(136, 204, 238),
    Color::rgb(68, 170, 153),
    Color::rgb(17, 119, 51),
    Color::rgb(153, 153, 51),
    Color::rgb(221, 204, 119),
    Color::rgb(204, 102, 119),
    Color::rgb(136, 34, 85),
    Color::rgb(170, 68, 153),
];
/// ColorBrewer's "Set3" without its grey.
const PASTEL_COLORS: [Color; 11] = [
    Color::rgb(141, 211, 199),
    Color::rgb(255, 255, 179),
    Color::rgb(190, 186, 218),
    Color::rgb(251, 128, 114),
    Color::rgb(128, 177, 211),
    Color::rgb(253, 180, 98),
    Color::rgb(179, 222, 105),
    Color::rgb(252, 205, 229),
    Color::rgb(188, 128, 189),
    Color::rgb(204, 235, 197),
    Color::rgb(255, 237, 111),
];
/// ColorBrewer's "Set1" without its grey.
const VIVID_COLORS: [Color; 8] = [
    Color::rgb(228, 26, 28),
    Color::rgb(55, 126, 184),
    Color::rgb(77, 175, 74),
    Color::rgb(152, 78, 163),
    Color::rgb(255, 127, 0),
    Color::rgb(255, 255, 51),
    Color::rgb(166, 86, 40),
    Color::rgb(247, 129, 191),
];
/// ColorBrewer's 12-class "Paired" (colorbrewer2.org), in its order.
const PAIRED_COLORS: [Color; 12] = [
    Color::rgb(166, 206, 227),
    Color::rgb(31, 120, 180),
    Color::rgb(178, 223, 138),
    Color::rgb(51, 160, 44),
    Color::rgb(251, 154, 153),
    Color::rgb(227, 26, 28),
    Color::rgb(253, 191, 111),
    Color::rgb(255, 127, 0),
    Color::rgb(202, 178, 214),
    Color::rgb(106, 61, 154),
    Color::rgb(255, 255, 153),
    Color::rgb(177, 89, 40),
];
/// Tableau's classic "Tableau 20" without its two greys (kept for "Other"
/// and "Unclassified"), each strong color followed by its pale shade (the
/// values of Tableau's list of discontinued palettes, help.tableau.com,
/// "Create Custom Color Palettes").
const CLASSIC_COLORS: [Color; 18] = [
    Color::rgb(0x1f, 0x77, 0xb4),
    Color::rgb(0xae, 0xc7, 0xe8),
    Color::rgb(0xff, 0x7f, 0x0e),
    Color::rgb(0xff, 0xbb, 0x78),
    Color::rgb(0x2c, 0xa0, 0x2c),
    Color::rgb(0x98, 0xdf, 0x8a),
    Color::rgb(0xd6, 0x27, 0x28),
    Color::rgb(0xff, 0x98, 0x96),
    Color::rgb(0x94, 0x67, 0xbd),
    Color::rgb(0xc5, 0xb0, 0xd5),
    Color::rgb(0x8c, 0x56, 0x4b),
    Color::rgb(0xc4, 0x9c, 0x94),
    Color::rgb(0xe3, 0x77, 0xc2),
    Color::rgb(0xf7, 0xb6, 0xd2),
    Color::rgb(0xbc, 0xbd, 0x22),
    Color::rgb(0xdb, 0xdb, 0x8d),
    Color::rgb(0x17, 0xbe, 0xcf),
    Color::rgb(0x9e, 0xda, 0xe5),
];
/// Tableau's "Tableau 20" of version 10.0 without its two greys, in
/// Tableau's order (as listed by the ggthemes R package).
const CLASSIC_MUTED_COLORS: [Color; 18] = [
    Color::rgb(0x4e, 0x79, 0xa7),
    Color::rgb(0xa0, 0xcb, 0xe8),
    Color::rgb(0xf2, 0x8e, 0x2b),
    Color::rgb(0xff, 0xbe, 0x7d),
    Color::rgb(0x59, 0xa1, 0x4f),
    Color::rgb(0x8c, 0xd1, 0x7d),
    Color::rgb(0xb6, 0x99, 0x2d),
    Color::rgb(0xf1, 0xce, 0x63),
    Color::rgb(0x49, 0x98, 0x94),
    Color::rgb(0x86, 0xbc, 0xb6),
    Color::rgb(0xe1, 0x57, 0x59),
    Color::rgb(0xff, 0x9d, 0x9a),
    Color::rgb(0xd3, 0x72, 0x95),
    Color::rgb(0xfa, 0xbf, 0xd2),
    Color::rgb(0xb0, 0x7a, 0xa1),
    Color::rgb(0xd4, 0xa6, 0xc8),
    Color::rgb(0x9d, 0x76, 0x60),
    Color::rgb(0xd7, 0xb5, 0xa6),
];
const OTHER_COLOR: Color = Color::rgb(164, 164, 164);
/// Name of the features that are not drawn on their own.
pub const OTHER: &str = "Other";
/// The color of "Unclassified" unless another is chosen.
pub const UNCLASSIFIED_COLOR: Color = Color::rgb(216, 216, 216);
/// Name of the unclassified sequences, at the top of each bar.
pub const UNCLASSIFIED: &str = "Unclassified";

/// The feature most abundant on average over the bars of `data`, which
/// lies lowest in the stacks: one of the classified features (those named
/// unclassified are drawn at the top of the bars), unless there are none.
fn dominant_feature(data: &Data) -> Option<usize> {
    let bars = data.samples.len().max(1) as f64;
    let classified: Vec<usize> = (0..data.values.len())
        .filter(|&f| {
            !data
                .features
                .get(f)
                .is_some_and(|name| stamp_core::profile::is_unclassified_feature(name))
        })
        .collect();
    let candidates = if classified.is_empty() {
        (0..data.values.len()).collect()
    } else {
        classified
    };
    let means: Vec<f64> = data.values.iter().map(|row| row.sum() / bars).collect();
    candidates.into_iter().max_by(|&a, &b| {
        means[a]
            .total_cmp(&means[b])
            .then_with(|| data.features[b].cmp(&data.features[a]))
    })
}

/// The proportions of the bars `members` of `data`, as a row of every
/// feature for each, read row by row as the values are kept (a profile has
/// tens of thousands of features).
fn bar_profiles(data: &Data, members: &[usize]) -> Vec<Vec<f64>> {
    let mut column = vec![usize::MAX; data.samples.len()];
    for (k, &s) in members.iter().enumerate() {
        column[s] = k;
    }
    let mut profiles = vec![vec![0.0; data.values.len()]; members.len()];
    for (f, row) in data.values.iter().enumerate() {
        for (s, value) in row.nonzero() {
            if let Some(profile) = profiles.get_mut(column[s]) {
                if value.is_finite() {
                    profile[f] = value;
                }
            }
        }
    }
    profiles
}

/// The groups that have samples, in `order`: indices into `data.groups`.
fn group_order(data: &Data, order: GroupOrder) -> Vec<usize> {
    let mut groups: Vec<usize> = data.sample_groups.clone();
    groups.sort_unstable();
    groups.dedup();
    groups.retain(|&g| g < data.groups.len());
    match order {
        GroupOrder::AsGiven => groups,
        GroupOrder::Alphabetical => {
            groups.sort_by(|&a, &b| {
                data.groups[a]
                    .to_lowercase()
                    .cmp(&data.groups[b].to_lowercase())
                    .then_with(|| data.groups[a].cmp(&data.groups[b]))
                    .then(a.cmp(&b))
            });
            groups
        }
        GroupOrder::Composition | GroupOrder::DominantFeature => {
            // One bar per group with samples, in the order of `groups`.
            let means = data.by_group();
            match order {
                GroupOrder::Composition => {
                    let bars: Vec<usize> = (0..means.samples.len()).collect();
                    match cluster(&bar_profiles(&means, &bars), Linkage::Average) {
                        Some(tree) => tree.order.iter().map(|&i| groups[i]).collect(),
                        None => groups,
                    }
                }
                _ => {
                    let Some(f) = dominant_feature(data) else {
                        return groups;
                    };
                    let mut bars: Vec<usize> = (0..groups.len()).collect();
                    bars.sort_by(|&a, &b| {
                        means.values[f][b]
                            .total_cmp(&means.values[f][a])
                            .then(a.cmp(&b))
                    });
                    bars.iter().map(|&i| groups[i]).collect()
                }
            }
        }
    }
}

/// The bars of each sample, group by group (in `groups`) and within a
/// group in `order`.
fn sample_order(data: &Data, groups: &[usize], order: SampleOrder) -> Vec<usize> {
    let dominant = dominant_feature(data);
    let mut bars = Vec::with_capacity(data.samples.len());
    for &group in groups {
        let mut members: Vec<usize> = (0..data.samples.len())
            .filter(|&s| data.sample_groups.get(s) == Some(&group))
            .collect();
        match order {
            SampleOrder::File => {}
            SampleOrder::Name => members.sort_by(|&a, &b| {
                data.samples[a]
                    .to_lowercase()
                    .cmp(&data.samples[b].to_lowercase())
                    .then_with(|| data.samples[a].cmp(&data.samples[b]))
            }),
            SampleOrder::DominantFeature => {
                if let Some(f) = dominant {
                    members.sort_by(|&a, &b| {
                        data.values[f][b]
                            .total_cmp(&data.values[f][a])
                            .then_with(|| data.samples[a].cmp(&data.samples[b]))
                    });
                }
            }
            SampleOrder::MetadataField => {
                if data.sort_keys.len() == data.samples.len() {
                    let keys = &data.sort_keys;
                    let number = |s: usize| keys[s].trim().parse::<f64>().ok();
                    let numeric = members
                        .iter()
                        .filter(|&&s| !keys[s].trim().is_empty())
                        .all(|&s| number(s).is_some());
                    members.sort_by(|&a, &b| {
                        let (ka, kb) = (keys[a].trim(), keys[b].trim());
                        // Samples without a value come last.
                        ka.is_empty()
                            .cmp(&kb.is_empty())
                            .then_with(|| {
                                if numeric {
                                    number(a)
                                        .unwrap_or(f64::INFINITY)
                                        .total_cmp(&number(b).unwrap_or(f64::INFINITY))
                                } else {
                                    ka.to_lowercase().cmp(&kb.to_lowercase())
                                }
                            })
                            .then_with(|| data.samples[a].cmp(&data.samples[b]))
                    });
                }
            }
            SampleOrder::Composition => {
                if let Some(tree) = cluster(&bar_profiles(data, &members), Linkage::Average) {
                    members = tree.order.iter().map(|&i| members[i]).collect();
                }
            }
        }
        bars.extend(members);
    }
    bars
}

/// The data with the samples in the order of `bars`.
fn reordered(data: &Data, bars: &[usize]) -> Data {
    Data {
        features: data.features.clone(),
        samples: bars.iter().map(|&s| data.samples[s].clone()).collect(),
        values: data.values.iter().map(|row| row.in_order(bars)).collect(),
        sample_groups: bars
            .iter()
            .map(|&s| data.sample_groups.get(s).copied().unwrap_or(0))
            .collect(),
        groups: data.groups.clone(),
        group_colors: data.group_colors.clone(),
        sort_keys: Vec::new(),
        unclassified: bars.iter().map(|&s| data.set_aside(s)).collect(),
        totals: if data.totals.len() == data.samples.len() {
            bars.iter().map(|&s| data.totals[s]).collect()
        } else {
            Vec::new()
        },
    }
}

/// The tooltip of a bar's sample: its name and group.
fn sample_tooltip(data: &Data, bar: usize) -> String {
    let group = data.sample_groups.get(bar).copied().unwrap_or(0);
    match data.groups.get(group) {
        Some(name) => format!("{}\n{name}", data.samples[bar]),
        None => data.samples[bar].clone(),
    }
}

/// A raw value as text: whole, or to one decimal place when it is a mean.
fn count_text(value: f64) -> String {
    if (value - value.round()).abs() < 1e-6 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// The list of the features in the order the eye meets them in the bars:
/// `entries` run from the bottom of the stack to its top, which is the
/// order of horizontal bars, read left to right; upright bars are read
/// from the top down, so they list the entries in reverse (`upright`). Row
/// by row in columns that start `columns` to the right of `x` (one for
/// each column), from `top` and no lower than `bottom`.
fn draw_legend(
    figure: &mut Figure,
    entries: &[(String, Color)],
    upright: bool,
    (x, top, bottom): (f64, f64, f64),
    columns: &[f64],
) {
    let line = legend_line();
    let listed: Vec<&(String, Color)> = if upright {
        entries.iter().rev().collect()
    } else {
        entries.iter().collect()
    };
    let across = columns.len().max(1);
    for (i, (name, color)) in listed.into_iter().enumerate() {
        let (row, column) = (i / across, i % across);
        let centre = top + line * (row as f64 + 0.5);
        if centre + line / 2.0 > bottom {
            break;
        }
        let x = x + columns.get(column).copied().unwrap_or(0.0);
        figure.rect(
            x,
            centre - 3.0,
            LEGEND_MARK,
            6.0,
            Some(*color),
            Some(Stroke::solid(Color::BLACK, 0.5)),
        );
        figure.text(
            x + LEGEND_MARK + LEGEND_MARK_GAP,
            centre,
            name.clone(),
            legend_style().align(HAlign::Left, VAlign::Middle),
        );
    }
}

/// The thinnest a bar may be drawn, in points.
const MIN_BAR: f64 = 0.5;

/// The angle of the group names beneath bars of each sample, in degrees,
/// unless another is chosen.
pub(crate) const GROUP_LABEL_ANGLE: f64 = 30.0;

/// The angle, in degrees, at which to slant names written beneath an axis
/// when none is chosen: the smallest from [`GROUP_LABEL_ANGLE`] to 90 at
/// which no two neighbouring names overlap. `names` holds each name's
/// anchor along the axis (where it ends, see [`slanted`]) and its width,
/// from left to right; `line` is the height of a line of their text. Two
/// names `d` apart, written at an angle θ, are `d`·sin θ apart across
/// their lines, and the right-hand one reaches back `d`·cos θ along its
/// line before it is level with the left-hand one, so they are clear of
/// each other when `d`·sin θ ≥ `line` or the right-hand name is no longer
/// than `d`·cos θ. Names closer than a line stay overlapping even upright.
pub(crate) fn group_label_angle(names: &[(f64, f64)], line: f64) -> f64 {
    let clear = |angle: f64| {
        let (sin, cos) = angle.to_radians().sin_cos();
        names.windows(2).all(|pair| {
            let d = (pair[1].0 - pair[0].0).abs();
            d * sin >= line || pair[1].1 <= d * cos
        })
    };
    (GROUP_LABEL_ANGLE as u32..90)
        .map(f64::from)
        .find(|&angle| clear(angle))
        .unwrap_or(90.0)
}

/// The height a name of `size` points takes, written at `angle` degrees.
pub(crate) fn name_height(name: &str, angle: f64, size: f64) -> f64 {
    let (sin, cos) = angle.to_radians().sin_cos();
    text::width(name, size) * sin + (size + 3.0) * cos + 2.0
}

/// The style of a name beneath a bar written at `angle` degrees: across
/// and centred under the bar, or turned to end beneath its middle.
pub(crate) fn slanted(angle: f64) -> crate::figure::TextStyle {
    if angle <= 0.0 {
        tick_style().align(HAlign::Center, VAlign::Top)
    } else if angle >= 90.0 {
        tick_style()
            .align(HAlign::Right, VAlign::Middle)
            .rotated(90.0)
    } else {
        tick_style()
            .align(HAlign::Right, VAlign::Top)
            .rotated(angle)
    }
}

pub fn plot(data: &Data, options: &Options) -> Figure {
    // Grid lines would cross the stacked bars: never drawn here.
    crate::axes::with_grid(false, || plot_bars(data, options))
}

fn plot_bars(data: &Data, options: &Options) -> Figure {
    crate::axes::fitted(|| plot_bars_unfitted(data, options))
}

/// [`plot_bars`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn plot_bars_unfitted(data: &Data, options: &Options) -> Figure {
    // A value row for each feature (the sample order below looks features
    // up by row before the checks further down).
    if data.values.len() != data.features.len() {
        return Figure::message(
            "Nothing to plot: no feature passes the filters, or the values do not vary.",
        );
    }
    // Raw values are the percentages times the totals of the samples; the
    // order of the samples is that of their proportions either way.
    let raw = options.raw_values && data.totals.len() == data.samples.len();
    let counts;
    let source = if raw {
        counts = data.in_counts();
        &counts
    } else {
        data
    };
    let arranged;
    // The number of samples behind each bar of a group, in the bars' order.
    let mut bar_sizes: Vec<usize> = Vec::new();
    let data = match options.bars {
        Bars::Samples => {
            if data
                .values
                .iter()
                .any(|row| row.len() != data.samples.len())
            {
                return Figure::message(
                    "Nothing to plot: no feature passes the filters, or the values do not vary.",
                );
            }
            let groups = group_order(data, options.group_order);
            arranged = reordered(source, &sample_order(data, &groups, options.sample_order));
            &arranged
        }
        Bars::Groups => {
            // The bars of the groups with samples, in the order of their
            // indices, put in the order asked for.
            let groups = group_order(data, options.group_order);
            let means = source.by_group();
            let bars: Vec<usize> = groups
                .iter()
                .filter_map(|g| means.sample_groups.iter().position(|k| k == g))
                .collect();
            bar_sizes = bars
                .iter()
                .map(|&bar| {
                    let group = means.sample_groups[bar];
                    source.sample_groups.iter().filter(|&&g| g == group).count()
                })
                .collect();
            arranged = reordered(&means, &bars);
            &arranged
        }
    };
    let bars = data.samples.len();
    if data.features.is_empty()
        || bars == 0
        || data.values.len() != data.features.len()
        || data.values.iter().any(|row| row.len() != bars)
    {
        return Figure::message(
            "Nothing to plot: no feature passes the filters, or the values do not vary.",
        );
    }

    // Features named unclassified go with the unclassified sequences set
    // aside, at the top of the bars, rather than among the features.
    let (unnamed, classified): (Vec<usize>, Vec<usize>) = (0..data.features.len())
        .partition(|&f| stamp_core::profile::is_unclassified_feature(&data.features[f]));
    let unclassified: Vec<f64> = (0..bars)
        .map(|bar| {
            data.set_aside(bar)
                + unnamed
                    .iter()
                    .map(|&f| data.values[f][bar])
                    .filter(|v| v.is_finite())
                    .sum::<f64>()
        })
        .collect();
    let has_unclassified = options.show_unclassified && unclassified.iter().any(|&v| v > 0.0);

    // The most abundant features on average, largest first; ties by name
    // so that the order does not depend on the order of the profile.
    // Each mean is worked out once: profiles have tens of thousands of
    // features, and sorting compares each of them many times.
    let means: Vec<f64> = data
        .values
        .iter()
        .map(|row| row.sum() / bars as f64)
        .collect();
    let mut order = classified;
    order.sort_by(|&a, &b| {
        means[b]
            .total_cmp(&means[a])
            .then_with(|| data.features[a].cmp(&data.features[b]))
    });
    let shown = options.features_to_show.max(1).min(order.len());
    let (top, rest) = order.split_at(shown);
    // Feature by feature, as the values are kept, rather than bar by bar
    // across every row; each bar's sum is taken in the same order, from
    // what an empty sum is. Only the values that are not zero are added,
    // which gives the same sums: a sum of zeros alone is 0.0, not -0.0.
    let start = if rest.is_empty() {
        std::iter::empty::<f64>().sum::<f64>()
    } else {
        0.0
    };
    let mut other = vec![start; bars];
    for &f in rest {
        for (bar, value) in data.values[f].nonzero() {
            other[bar] += value;
        }
    }
    let has_other = options.show_other && !rest.is_empty();

    let shorten = |name: &str| match options.truncate_labels {
        Some(length) => text::truncate(name, length),
        None => name.to_string(),
    };
    // Legend entries from the bottom of the stack to the top.
    let mut entries: Vec<(String, Color)> = top
        .iter()
        .enumerate()
        .map(|(rank, &f)| {
            (
                shorten(&data.features[f]),
                options.palette.color(rank, shown),
            )
        })
        .collect();
    if has_other {
        entries.push((OTHER.to_string(), OTHER_COLOR));
    }
    if has_unclassified {
        entries.push((UNCLASSIFIED.to_string(), options.unclassified_color));
    }

    // The axis reaches the tallest stack: 100 when every part is drawn,
    // less when Other or Unclassified is not.
    let stacked = |bar: usize| {
        let features: f64 = top
            .iter()
            .map(|&f| data.values[f][bar])
            .filter(|v| v.is_finite())
            .sum();
        features
            + if has_other { other[bar] } else { 0.0 }
            + if has_unclassified {
                unclassified[bar]
            } else {
                0.0
            }
    };
    let tallest = (0..bars).map(stacked).fold(0.0, f64::max);
    let y_ticks = Ticks::covering(
        0.0,
        match (tallest > 0.0, raw) {
            (true, true) => tallest,
            (true, false) => tallest.min(100.0),
            (false, true) => 1.0,
            (false, false) => 100.0,
        },
    );
    let axis_label = if raw { "Raw values" } else { "Proportions (%)" };
    let amount = |value: f64| {
        if raw {
            count_text(value)
        } else {
            format!("{value:.2}%")
        }
    };
    // The parts of a bar, from the bottom of its stack to the top.
    let segments = |bar: usize| {
        top.iter()
            .enumerate()
            .map(move |(rank, &f)| {
                (
                    data.features[f].as_str(),
                    data.values[f][bar],
                    options.palette.color(rank, shown),
                )
            })
            .chain(has_other.then_some((OTHER, other[bar], OTHER_COLOR)))
            .chain(has_unclassified.then_some((
                UNCLASSIFIED,
                unclassified[bar],
                options.unclassified_color,
            )))
            // Nothing to draw for a feature that is absent (or not a
            // number).
            .filter(|&(_, value, _)| value.is_finite() && value > 0.0)
    };

    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.2 * INCH;
    // The color of its group, beside each bar.
    let strip = 6.0;
    // The names beside the bars are sized as tick labels, the list of
    // features as a legend.
    let sizes = fonts();
    let line = sizes.tick + 3.0;
    let legend_line = legend_line();
    // The entries in the order they are listed (see `draw_legend`).
    let entry_widths: Vec<f64> = {
        let widths = entries
            .iter()
            .map(|(name, _)| LEGEND_MARK + LEGEND_MARK_GAP + text::width(name, sizes.legend));
        if options.horizontal {
            widths.collect()
        } else {
            widths.rev().collect()
        }
    };
    let entry_width = entry_widths.iter().copied().fold(0.0, f64::max);
    // Above or beneath the plot the features are listed in as few rows as
    // fit the figure's width, each column as wide as its longest name.
    let (legend_rows, _, grid_widths, grid_width) = legend_grid(
        &entry_widths,
        LEGEND_COLUMN_GAP,
        figure.width - 2.0 * padding,
    );
    // Where each column starts.
    let grid_columns: Vec<f64> = grid_widths
        .iter()
        .scan(0.0, |x, width| {
            let start = *x;
            *x += width + LEGEND_COLUMN_GAP;
            Some(start)
        })
        .collect();
    // Space between the list and the plot beside it, and above or below.
    let (beside_gap, outside_gap) = (8.0, 5.0);
    // With the bars on their sides the axis of values runs across, and
    // the number at its end is centred on the edge of the plot, so half
    // of it is beyond the plot: a list to the right starts clear of it.
    let right_gap = beside_gap
        + if options.horizontal {
            y_ticks
                .labels()
                .last()
                .map_or(0.0, |label| text::width(label, sizes.tick) / 2.0)
        } else {
            0.0
        };
    let outside_height = legend_rows as f64 * legend_line + outside_gap;
    // The room the list takes to the left, to the right, below and above.
    let (legend_left, legend_right, legend_below, legend_above) = match options.legend {
        Legend::Right => (0.0, right_gap + entry_width, 0.0, 0.0),
        Legend::Left => (entry_width + beside_gap, 0.0, 0.0, 0.0),
        Legend::Below => (0.0, 0.0, outside_height, 0.0),
        Legend::Above => (0.0, 0.0, 0.0, outside_height),
        // In the plot the list takes no room of its own.
        _ => (0.0, 0.0, 0.0, 0.0),
    };
    // Centred across the figure.
    let centred = ((figure.width - grid_width) / 2.0).max(padding);
    let legend_at = |frame: &Frame, figure: &Figure| match options.legend {
        Legend::Right => Some((frame.right + right_gap, frame.top, figure.height - padding)),
        Legend::Left => Some((padding, frame.top, figure.height - padding)),
        Legend::Below => Some((
            centred,
            figure.height - padding - legend_below + outside_gap,
            figure.height - padding + 1.0,
        )),
        Legend::Above => Some((centred, padding, padding + legend_above - outside_gap + 1.0)),
        _ => None,
    };
    let legend_columns: &[f64] = if matches!(options.legend, Legend::Above | Legend::Below) {
        &grid_columns
    } else {
        &[0.0]
    };
    // With a bar for each sample, the groups are runs of bars, named once
    // each beside the middle of their run.
    let runs: Vec<(usize, usize, usize)> = {
        let mut runs: Vec<(usize, usize, usize)> = Vec::new();
        for (bar, &group) in data.sample_groups.iter().enumerate() {
            match runs.last_mut() {
                Some((g, _, end)) if *g == group => *end = bar + 1,
                _ => runs.push((group, bar, bar + 1)),
            }
        }
        runs
    };
    let group_labels = options.bars == Bars::Samples && options.labels == Labels::Groups;
    // The run (group) of each bar, and the space left between runs.
    let run_of: Vec<usize> = (0..bars)
        .map(|bar| {
            runs.iter()
                .position(|&(_, s, e)| (s..e).contains(&bar))
                .unwrap_or(0)
        })
        .collect();
    let space = if options.bars == Bars::Samples {
        options.group_space.clamp(0.0, 72.0)
    } else {
        0.0
    };
    let spaces = space * runs.len().saturating_sub(1) as f64;
    // Where a bar starts, or a run's middle lies, from the first bar.
    let at = |cell: f64, position: f64, run: usize| cell * position + space * run as f64;
    // Sample and group names as written beside the bars (the tooltips keep
    // them whole).
    let shorten_name = |name: &str| match options.truncate_names {
        Some(length) => text::truncate(name, length),
        None => name.to_string(),
    };
    let names: Vec<String> = data
        .samples
        .iter()
        .enumerate()
        .map(|(bar, name)| match bar_sizes.get(bar) {
            // A bar for a group: the group's name, with its size.
            Some(&n) if options.show_group_sizes => {
                crate::axes::group_label(name, options.truncate_names, Some(n))
            }
            _ => shorten_name(name),
        })
        .collect();
    // A group named beside the run of its samples' bars, with the number
    // of its samples among the bars where asked.
    let group_name = |group: usize| {
        let size = data.sample_groups.iter().filter(|&&g| g == group).count();
        crate::axes::group_label(
            data.groups.get(group).map_or("", |g| g.as_str()),
            options.truncate_names,
            options.show_group_sizes.then_some(size),
        )
    };
    let stroke = Stroke::solid(AXES_COLOR, 1.0);
    let too_small =
        || Figure::message("The figure is too small for this plot; widen it or shorten the names");
    // The list of features beside, above or beneath the plot, or in it on
    // a white box; "Best" in the plot, or right of it when every place in
    // the plot would cover bars. Drawn last.
    let finish = |mut figure: Figure, frame: &Frame, upright: bool| -> Figure {
        if let Some(place) = legend_at(frame, &figure) {
            draw_legend(&mut figure, &entries, upright, place, legend_columns);
        } else if options.legend.is_inside() && !entries.is_empty() {
            let (width, height) = (entry_width, entries.len() as f64 * legend_line);
            let place = crate::axes::block_place(
                &figure,
                frame,
                (width, height),
                options.legend,
                Legend::Right,
            );
            if place == Legend::Right {
                return plot(
                    data,
                    &Options {
                        legend: Legend::Right,
                        ..options.clone()
                    },
                );
            }
            let (x, y) = place.origin(frame, width, height);
            crate::axes::legend_backdrop(&mut figure, x, y, width, height);
            draw_legend(
                &mut figure,
                &entries,
                upright,
                (x, y, y + height + 1.0),
                &[0.0],
            );
        }
        figure
    };

    if options.horizontal {
        // Names are written across, to the left of the bars.
        let named_bars = !group_labels && options.labels != Labels::None;
        let name_width = if group_labels {
            runs.iter()
                .map(|&(group, _, _)| text::width(&group_name(group), sizes.tick))
                .fold(0.0, f64::max)
        } else if named_bars {
            names
                .iter()
                .map(|name| text::width(name, sizes.tick))
                .fold(0.0, f64::max)
        } else {
            0.0
        };
        let frame = Frame {
            left: padding
                + legend_left
                + name_width
                + if name_width > 0.0 { 3.0 } else { 0.0 }
                + strip
                + 3.0,
            top: padding + legend_above,
            right: figure.width - padding - legend_right,
            // The list of features beneath starts a padding above the
            // bottom; keep the axis title clear of it.
            bottom: figure.height
                - legend_below
                - crate::axes::x_axis_room()
                - if options.legend == Legend::Below {
                    padding
                } else {
                    0.0
                },
        };
        if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
            return too_small();
        }
        let x = frame.x_scale(y_ticks.min, y_ticks.max);
        let cell = (frame.height() - spaces) / bars as f64;
        // The spaces between groups can leave no room for the bars.
        if !crate::axes::room(f64::INFINITY, (cell - MIN_BAR) * bars as f64) {
            return too_small();
        }
        let gap = (cell * 0.1).min(3.0);
        // Each bar is named where the bars are deep enough to tell the
        // names apart.
        let named_bars = named_bars && cell >= sizes.tick * 0.9;
        let names_end = frame.left - 3.0 - strip - 3.0;
        let name_style = tick_style().align(HAlign::Right, VAlign::Middle);
        for (bar, &run) in run_of.iter().enumerate().take(bars) {
            let y0 = frame.top + at(cell, bar as f64, run) + gap / 2.0;
            let height = cell - gap;
            let mut base = 0.0;
            for (name, value, color) in segments(bar) {
                let (from, to) = (x.map(base), x.map(base + value));
                figure.rect(from, y0, to - from, height, Some(color), None);
                figure.region(
                    from,
                    y0,
                    to - from,
                    height,
                    name,
                    format!("{name}\n{}\n{}", data.samples[bar], amount(value)),
                );
                figure.mark_last(crate::figure::Mark::Outline);
                base += value;
            }
            // The group the bar belongs to.
            let group = data.sample_groups.get(bar).copied().unwrap_or(0);
            figure.rect(
                frame.left - 3.0 - strip,
                y0,
                strip,
                height,
                Some(data.group_color(group)),
                None,
            );
            if named_bars {
                figure.text(names_end, y0 + height / 2.0, names[bar].clone(), name_style);
            }
            // The strip and the name beside a bar of one sample stand for
            // the sample.
            if options.bars == Bars::Samples {
                let start = if named_bars {
                    names_end - text::width(&names[bar], sizes.tick)
                } else {
                    frame.left - 3.0 - strip
                };
                figure.sample_region(
                    start,
                    y0,
                    frame.left - start,
                    height,
                    &data.samples[bar],
                    sample_tooltip(data, bar),
                );
                // Highlighted, a dot beyond the end of the bar.
                figure.dot_last(
                    x.map(base) + crate::figure::HIGHLIGHT_DOT_GAP,
                    y0 + height / 2.0,
                );
            }
        }
        if group_labels {
            for (run, &(group, start, end)) in runs.iter().enumerate() {
                let centre = frame.top + at(cell, (start + end) as f64 / 2.0, run);
                figure.text(names_end, centre, group_name(group), name_style);
            }
        }
        figure.line(
            &[(frame.left, frame.top), (frame.left, frame.bottom)],
            stroke,
        );
        x_axis(
            &mut figure,
            &frame,
            &scaled_ticks(&y_ticks, &x),
            Some(axis_label),
            LabelRotation::Horizontal,
            AXES_COLOR,
        );
        // Most abundant first, as the bars are read from the left.
        return finish(figure, &frame, false);
    }

    // The angle of the names, if not chosen from the room there is.
    let angle = options
        .label_angle
        .filter(|a| a.is_finite())
        .map(|a| a.clamp(0.0, 90.0));
    let start = padding + legend_left + y_axis_width(&y_ticks, true);
    let right = figure.width - padding - legend_right;
    // The left of the plot, with the group names at `group_angle`: a long
    // name, written at an angle, would reach past the left edge, or into
    // the list of features there. Any of the names, not only the first,
    // can reach furthest.
    let left_of = |group_angle: f64| {
        // Each name with its angle, where its bar or run is centred (in
        // bars from the first) and the run it is in.
        let named: Vec<(String, f64, f64, usize)> = if group_labels {
            runs.iter()
                .enumerate()
                .map(|(run, &(group, start, end))| {
                    (
                        group_name(group),
                        group_angle,
                        (start + end) as f64 / 2.0,
                        run,
                    )
                })
                .collect()
        } else if options.labels != Labels::None {
            match angle.filter(|&a| a > 0.0) {
                Some(a) => names
                    .iter()
                    .enumerate()
                    .map(|(bar, name)| (name.clone(), a, bar as f64 + 0.5, run_of[bar]))
                    .collect(),
                None => Vec::new(),
            }
        } else {
            Vec::new()
        };
        // Room taken from the bars narrows them, which moves a name less
        // the further right it is.
        let cell = (right - start - spaces) / bars as f64;
        start
            + crate::axes::room_for_names(
                padding + legend_left,
                named.iter().map(|(name, angle, position, run)| {
                    (
                        start + at(cell, *position, *run),
                        crate::axes::name_reach(text::width(name, sizes.tick), *angle),
                        1.0 - position / bars as f64,
                    )
                }),
            )
    };
    // Group names are slanted steeply enough to keep clear of each other.
    // The bars are narrowest with the names at the least angle, which
    // reach furthest to the left, so an angle that keeps them clear there
    // keeps them clear at the width they are drawn.
    let group_angle = match angle {
        Some(angle) => angle,
        None if group_labels => {
            let cell = (right - left_of(GROUP_LABEL_ANGLE) - spaces) / bars as f64;
            let anchors: Vec<(f64, f64)> = runs
                .iter()
                .enumerate()
                .map(|(run, &(group, start, end))| {
                    (
                        at(cell, (start + end) as f64 / 2.0, run),
                        text::width(&group_name(group), sizes.tick),
                    )
                })
                .collect();
            group_label_angle(&anchors, line_height(sizes.tick))
        }
        None => GROUP_LABEL_ANGLE,
    };
    let left = left_of(group_angle);
    let cell = (right - left - spaces) / bars as f64;
    // The spaces between groups can leave no room for the bars.
    if !crate::axes::room((cell - MIN_BAR) * bars as f64, f64::INFINITY) {
        return too_small();
    }
    let slanted_height = |name: &str, angle: f64| name_height(name, angle, sizes.tick);
    // Names are written upright beneath the bars where the bars are wide
    // enough to tell them apart, and across when there is room for that.
    let widest_name = names
        .iter()
        .map(|name| text::width(name, sizes.tick))
        .fold(0.0, f64::max);
    let across = widest_name + 4.0 <= cell;
    let labelled =
        !group_labels && options.labels != Labels::None && (across || cell >= sizes.tick * 0.9);
    let label_height = if group_labels {
        runs.iter()
            .map(|&(group, _, _)| slanted_height(&group_name(group), group_angle))
            .fold(0.0, f64::max)
    } else {
        match (labelled, angle, across) {
            (false, _, _) => 0.0,
            (true, Some(angle), _) => names
                .iter()
                .map(|name| slanted_height(name, angle))
                .fold(0.0, f64::max),
            (true, None, true) => line,
            (true, None, false) => widest_name + 4.0,
        }
    };
    let frame = Frame {
        left,
        top: padding + legend_above,
        right,
        // The strip is 3 points below the frame, and the names 3 points
        // below the strip.
        bottom: figure.height
            - padding
            - legend_below
            - 3.0
            - strip
            - if label_height > 0.0 { 3.0 } else { 0.0 }
            - label_height,
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return too_small();
    }
    let y = frame.y_scale(y_ticks.min, y_ticks.max);

    let gap = (cell * 0.1).min(3.0);
    for (bar, &run) in run_of.iter().enumerate().take(bars) {
        let x0 = frame.left + at(cell, bar as f64, run) + gap / 2.0;
        let width = cell - gap;
        let mut base = 0.0;
        for (name, value, color) in segments(bar) {
            let (bottom, top_edge) = (y.map(base), y.map(base + value));
            figure.rect(x0, top_edge, width, bottom - top_edge, Some(color), None);
            figure.region(
                x0,
                top_edge,
                width,
                bottom - top_edge,
                name,
                format!("{name}\n{}\n{}", data.samples[bar], amount(value)),
            );
            figure.mark_last(crate::figure::Mark::Outline);
            base += value;
        }
        // The group the bar belongs to.
        let group = data.sample_groups.get(bar).copied().unwrap_or(0);
        figure.rect(
            x0,
            frame.bottom + 3.0,
            width,
            strip,
            Some(data.group_color(group)),
            None,
        );
        if labelled {
            let centre = x0 + width / 2.0;
            let below = frame.bottom + 3.0 + strip + 3.0;
            let angle = angle.unwrap_or(if across { 0.0 } else { 90.0 });
            figure.text(centre, below, names[bar].clone(), slanted(angle));
        }
        // The strip and the name beneath a bar of one sample stand for the
        // sample.
        if options.bars == Bars::Samples {
            let depth = 3.0 + strip + if labelled { 3.0 + label_height } else { 0.0 };
            figure.sample_region(
                x0,
                frame.bottom,
                width,
                depth,
                &data.samples[bar],
                sample_tooltip(data, bar),
            );
            // Highlighted, a dot above the bar.
            figure.dot_last(
                x0 + width / 2.0,
                y.map(base) - crate::figure::HIGHLIGHT_DOT_GAP,
            );
        }
    }

    if group_labels {
        let below = frame.bottom + 3.0 + strip + 3.0;
        for (run, &(group, start, end)) in runs.iter().enumerate() {
            let centre = frame.left + at(cell, (start + end) as f64 / 2.0, run);
            figure.text(centre, below, group_name(group), slanted(group_angle));
        }
    }

    figure.line(
        &[(frame.left, frame.bottom), (frame.right, frame.bottom)],
        stroke,
    );
    y_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&y_ticks, &y),
        Some(axis_label),
        AXES_COLOR,
    );
    // From the top of the stacks down: Unclassified first.
    finish(figure, &frame, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::{ItemKind, Region, Shape};

    /// The regions of the segments of the bars: features, not samples.
    fn segments(figure: &Figure) -> Vec<&Region> {
        figure
            .regions
            .iter()
            .filter(|r| r.kind == ItemKind::Feature)
            .collect()
    }

    fn data() -> Data {
        Data {
            features: vec![
                "rare".into(),
                "common".into(),
                "middling".into(),
                "trace".into(),
            ],
            samples: vec!["a1".into(), "a2".into(), "b1".into()],
            values: vec![
                vec![5.0, 3.0, 1.0],
                vec![60.0, 70.0, 20.0],
                vec![30.0, 25.0, 70.0],
                vec![5.0, 2.0, 9.0],
            ]
            .into_iter()
            .map(stamp_core::Counts::from)
            .collect(),
            sample_groups: vec![0, 0, 1],
            groups: vec!["A".into(), "B".into()],
            group_colors: Vec::new(),
            sort_keys: Vec::new(),
            unclassified: Vec::new(),
            totals: Vec::new(),
        }
    }

    /// The strip and name beside a bar of one sample stand for the sample,
    /// by name, so that clicking them can show it; a bar of a group's mean
    /// has none.
    #[test]
    fn the_strip_and_name_of_a_bar_are_its_sample() {
        for horizontal in [false, true] {
            let figure = plot(
                &data(),
                &Options {
                    horizontal,
                    labels: Labels::Samples,
                    ..Options::default()
                },
            );
            let samples: Vec<&Region> = figure
                .regions
                .iter()
                .filter(|r| r.kind == ItemKind::Sample)
                .collect();
            let mut names: Vec<&str> = samples.iter().map(|r| r.item.as_str()).collect();
            names.sort_unstable();
            assert_eq!(names, ["a1", "a2", "b1"], "horizontal: {horizontal}");
            // Clear of the bars, and over the sample's name.
            for region in &samples {
                let centre = (
                    region.x + region.width / 2.0,
                    region.y + region.height / 2.0,
                );
                assert_eq!(
                    figure.region_at(centre.0, centre.1).unwrap().item,
                    region.item
                );
                let name = figure
                    .shapes
                    .iter()
                    .find_map(|s| match s {
                        Shape::Text { x, y, text, .. } if *text == region.item => Some((*x, *y)),
                        _ => None,
                    })
                    .unwrap();
                let inside = |(x, y): (f64, f64)| {
                    (region.x - 0.5..=region.x + region.width + 0.5).contains(&x)
                        && (region.y - 0.5..=region.y + region.height + 0.5).contains(&y)
                };
                // The name's anchor, or a point just inside it.
                assert!(
                    inside(name)
                        || inside((name.0 - 1.0, name.1))
                        || inside((name.0, name.1 + 1.0)),
                    "{name:?} outside {region:?}"
                );
            }
            let groups = plot(
                &data(),
                &Options {
                    horizontal,
                    bars: Bars::Groups,
                    ..Options::default()
                },
            );
            assert!(groups.regions.iter().all(|r| r.kind == ItemKind::Feature));
        }
    }

    #[test]
    fn more_value_rows_than_features_gives_a_message() {
        let mut data = data();
        data.features.truncate(1);
        data.values[2] = data.values[3].clone();
        for bars in [Bars::Samples, Bars::Groups] {
            let figure = plot(
                &data,
                &Options {
                    bars,
                    ..Options::default()
                },
            );
            assert!(figure.shapes.iter().any(
                |s| matches!(s, Shape::Text { text, .. } if text.starts_with("Nothing to plot"))
            ));
        }
    }

    #[test]
    fn a_parent_level_does_not_change_the_whole_sample_percentages() {
        // Percentages of the parent would add up to 100% per parent, so a
        // stack of every feature would pass 100%.
        let tree = stamp_core::ProfileTree::read(
            "Phylum\tGenus\ts1\ts2\n\
             P1\tg1\t30\t10\n\
             P1\tg2\t10\t30\n\
             P2\tg3\t60\t20\n",
        )
        .unwrap();
        let samples = ["s1", "s2"];
        let whole = tree
            .profile(&samples, None, "Genus", stamp_core::Unclassified::Retain)
            .unwrap();
        let within = tree
            .profile(
                &samples,
                Some("Phylum"),
                "Genus",
                stamp_core::Unclassified::Retain,
            )
            .unwrap();
        let groups = vec!["G".to_string()];
        let a = Data::from_profile(&whole, vec![0, 0], groups.clone());
        let b = Data::from_profile(&within, vec![0, 0], groups);
        assert_eq!(a.values, b.values);
        assert_eq!(b.values[0], [30.0, 10.0 * 100.0 / 60.0]);
        for sample in 0..2 {
            let sum: f64 = b.values.iter().map(|v| v[sample]).sum();
            assert!((sum - 100.0).abs() < 1e-9);
        }
    }

    /// Two samples of 100 and 95 sequences, 55 of each unclassified.
    fn with_unclassified(unclassified: stamp_core::Unclassified) -> Data {
        let tree = stamp_core::ProfileTree::read(
            "Phylum\tGenus\ts1\ts2\n\
             P1\tg1\t30\t10\n\
             P1\tg2\t10\t25\n\
             P1\tg3\t5\t5\n\
             P2\tunclassified\t55\t55\n",
        )
        .unwrap();
        let profile = tree
            .profile(&["s1", "s2"], None, "Genus", unclassified)
            .unwrap();
        Data::from_profile(&profile, vec![0, 0], vec!["G".to_string()])
    }

    /// The value in the tooltip of a segment.
    fn value_of(figure: &Figure, feature: &str, bar: &str) -> Option<f64> {
        let region = figure
            .regions
            .iter()
            .find(|r| r.item == feature && r.tooltip.contains(&format!("\n{bar}\n")))?;
        region
            .tooltip
            .rsplit('\n')
            .next()?
            .trim_end_matches('%')
            .parse()
            .ok()
    }

    /// The largest number on the y axis.
    fn axis_top(figure: &Figure) -> f64 {
        texts(figure)
            .iter()
            .filter_map(|t| t.parse::<f64>().ok())
            .fold(0.0, f64::max)
    }

    #[test]
    fn unclassified_sequences_are_drawn_at_the_top_of_the_bars() {
        let options = Options {
            features_to_show: 1,
            labels: Labels::Samples,
            ..Options::default()
        };
        // Set aside: in the totals, but not a feature.
        let data = with_unclassified(stamp_core::Unclassified::ProportionsOnly);
        assert_eq!(data.features, ["g1", "g2", "g3"]);
        assert!((data.unclassified[0] - 55.0).abs() < 1e-9);
        assert!((data.unclassified[1] - 55.0 * 100.0 / 95.0).abs() < 1e-9);
        let figure = plot(&data, &options);
        assert_eq!(value_of(&figure, UNCLASSIFIED, "s1"), Some(55.0));
        assert_eq!(value_of(&figure, OTHER, "s1"), Some(15.0));
        assert!(texts(&figure).contains(&UNCLASSIFIED.to_string()));
        assert_eq!(axis_top(&figure), 100.0);
        // Unclassified lies on top: highest on the page.
        let top = figure
            .regions
            .iter()
            .filter(|r| r.tooltip.contains("\ns1\n"))
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap();
        assert_eq!(top.item, UNCLASSIFIED);

        // Drawn in the color given.
        let pink = Color::rgb(255, 0, 200);
        let colored = plot(
            &data,
            &Options {
                unclassified_color: pink,
                ..options.clone()
            },
        );
        let fills = |figure: &Figure, color: Color| {
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == color))
                .count()
        };
        // A segment in each of the two bars, and the legend's swatch.
        assert_eq!(fills(&colored, pink), 3);
        assert_eq!(fills(&figure, UNCLASSIFIED_COLOR), 3);

        // A group's bar has the mean of its samples.
        let groups = plot(
            &data,
            &Options {
                bars: Bars::Groups,
                ..options.clone()
            },
        );
        let mean = (55.0 + 55.0 * 100.0 / 95.0) / 2.0;
        let drawn = value_of(&groups, UNCLASSIFIED, "G").unwrap();
        assert!((drawn - mean).abs() < 0.005, "{drawn}");

        // Kept as a feature, it is drawn the same way, not as a feature.
        let retained = plot(
            &with_unclassified(stamp_core::Unclassified::Retain),
            &options,
        );
        assert_eq!(value_of(&retained, UNCLASSIFIED, "s1"), Some(55.0));
        assert_eq!(value_of(&retained, "g1", "s1"), Some(30.0));
        assert!(!retained.regions.iter().any(|r| r.item.contains("P2")));
        // Removed, there is nothing unclassified to draw.
        let removed = plot(
            &with_unclassified(stamp_core::Unclassified::Remove),
            &options,
        );
        assert!(!removed.regions.iter().any(|r| r.item == UNCLASSIFIED));
        assert!(!texts(&removed).contains(&UNCLASSIFIED.to_string()));
    }

    #[test]
    fn other_and_unclassified_can_be_hidden_and_the_axis_shrinks() {
        let data = with_unclassified(stamp_core::Unclassified::ProportionsOnly);
        let with = |show_other: bool, show_unclassified: bool| {
            plot(
                &data,
                &Options {
                    features_to_show: 1,
                    show_other,
                    show_unclassified,
                    ..Options::default()
                },
            )
        };
        let no_other = with(false, true);
        assert!(!no_other.regions.iter().any(|r| r.item == OTHER));
        assert!(!texts(&no_other).contains(&OTHER.to_string()));
        assert_eq!(value_of(&no_other, UNCLASSIFIED, "s1"), Some(55.0));
        // g1 and Unclassified: 85% of s1 at most.
        let top = axis_top(&no_other);
        assert!((85.0..100.0).contains(&top), "{top}");

        let no_unclassified = with(true, false);
        assert!(!no_unclassified
            .regions
            .iter()
            .any(|r| r.item == UNCLASSIFIED));
        assert!(!texts(&no_unclassified).contains(&UNCLASSIFIED.to_string()));
        assert_eq!(value_of(&no_unclassified, OTHER, "s1"), Some(15.0));

        // g1 alone: 30% of s1 at most.
        let features_only = with(false, false);
        assert_eq!(segments(&features_only).len(), 2);
        let top = axis_top(&features_only);
        assert!((30.0..40.0).contains(&top), "{top}");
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

    /// Height on the page of the segment of a feature in a bar.
    fn segment(figure: &Figure, feature: &str, bar: &str) -> Option<f64> {
        figure
            .regions
            .iter()
            .find(|r| r.item == feature && r.tooltip.contains(&format!("\n{bar}\n")))
            .map(|r| r.height)
    }

    #[test]
    fn the_most_abundant_features_are_stacked_and_the_rest_pooled() {
        let options = Options {
            features_to_show: 2,
            labels: Labels::Samples,
            ..Options::default()
        };
        let figure = plot(&data(), &options);
        // Two features and "Other" in each of three bars.
        assert_eq!(segments(&figure).len(), 9);
        let texts = texts(&figure);
        for expected in ["common", "middling", OTHER, "a1", "b1", "Proportions (%)"] {
            assert!(texts.iter().any(|t| t == expected), "missing {expected}");
        }
        assert!(!texts.contains(&"rare".to_string()));
        // "Other" is the two features left out: 10% of a1, 5% of a2.
        let other = figure
            .regions
            .iter()
            .find(|r| r.item == OTHER && r.tooltip.contains("\na1\n"))
            .unwrap();
        assert!(other.tooltip.ends_with("10.00%"), "{}", other.tooltip);
        // Heights are in proportion to the values, and each bar is full.
        let unit = segment(&figure, "common", "a1").unwrap() / 60.0;
        assert!((segment(&figure, "middling", "b1").unwrap() / 70.0 - unit).abs() < 1e-9);
        let full: f64 = ["common", "middling", OTHER]
            .iter()
            .filter_map(|f| segment(&figure, f, "a2"))
            .sum();
        assert!((full / unit - 100.0).abs() < 1e-6);
        // The most abundant feature has the first color and sits lowest.
        let lowest = figure
            .regions
            .iter()
            .filter(|r| r.tooltip.contains("\na1\n"))
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap();
        assert_eq!(lowest.item, "common");
        assert!(figure
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == FEATURE_COLORS[0])));
    }

    #[test]
    fn groups_are_drawn_as_their_mean_composition() {
        let options = Options {
            bars: Bars::Groups,
            features_to_show: 10,
            ..Options::default()
        };
        let figure = plot(&data(), &options);
        // Every feature in both groups, and nothing left for "Other".
        assert_eq!(figure.regions.len(), 8);
        assert!(!texts(&figure).contains(&OTHER.to_string()));
        let common_a = figure
            .regions
            .iter()
            .find(|r| r.item == "common" && r.tooltip.contains("\nA\n"))
            .unwrap();
        assert!(common_a.tooltip.ends_with("65.00%"), "{}", common_a.tooltip);
        // A strip in the color of each group lies beneath its bar.
        for group in 0..2 {
            assert!(figure.shapes.iter().any(
                |s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == group_color(group))
            ));
        }
    }

    fn rects(figure: &Figure) -> Vec<(f64, f64, f64, f64, Color)> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect {
                    x,
                    y,
                    width,
                    height,
                    fill: Some(fill),
                    ..
                } => Some((*x, *y, *width, *height, *fill)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_list_of_features_can_be_left_right_or_below() {
        let at = |legend| {
            let figure = plot(
                &data(),
                &Options {
                    legend,
                    ..Options::default()
                },
            );
            // The swatches of the list are 14 by 6 points and outlined.
            let swatches: Vec<(f64, f64)> = figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect {
                        x,
                        y,
                        width,
                        stroke: Some(_),
                        ..
                    } if *width == LEGEND_MARK => Some((*x, *y)),
                    _ => None,
                })
                .collect();
            let bars_left = figure
                .regions
                .iter()
                .map(|r| r.x)
                .fold(f64::INFINITY, f64::min);
            let bars_bottom = figure
                .regions
                .iter()
                .map(|r| r.y + r.height)
                .fold(0.0, f64::max);
            (swatches, bars_left, bars_bottom, figure)
        };
        let (right, right_left, right_bottom, figure) = at(Legend::Right);
        assert_eq!(right.len(), 4);
        assert!(right.iter().all(|&(x, _)| x > figure.width / 2.0));
        let (left, left_left, _, _) = at(Legend::Left);
        assert_eq!(left.len(), 4);
        assert!(left.iter().all(|&(x, _)| x + LEGEND_MARK < left_left));
        assert!(left_left > right_left);
        // Below, the four names fit on one line, under the names of the
        // groups, and the bars are shorter for it.
        let (below, _, below_bottom, figure) = at(Legend::Below);
        assert_eq!(below.len(), 4);
        assert!(below.iter().all(|&(_, y)| y > below_bottom));
        assert!(below.iter().all(|&(_, y)| y == below[0].1));
        assert!(below.iter().all(|&(_, y)| y + 6.0 < figure.height));
        assert!(below_bottom < right_bottom);
        assert!(at(Legend::None).0.is_empty());

        // In the plot, the list is on a white box in the corner of the bars,
        // which take the whole width; "Best" finds no clear place among
        // bars that fill the plot, and puts it right of the plot.
        let (inside, inside_left, _, figure) = at(Legend::UpperLeft);
        assert_eq!(inside.len(), 4);
        assert!(inside
            .iter()
            .all(|&(x, _)| x > inside_left && x < figure.width / 2.0));
        assert!(figure.shapes.iter().any(|s| matches!(
            s,
            Shape::Rect { fill: Some(c), stroke: Some(_), .. } if *c == Color::WHITE
        )));
        assert_eq!(at(Legend::Best).3, at(Legend::Right).3);
    }

    /// Right of bars on their sides, the list starts clear of the number
    /// at the end of the axis, half of which is beyond the plot.
    #[test]
    fn the_list_right_of_sideways_bars_is_clear_of_the_axis() {
        let gap = |horizontal: bool| {
            let figure = plot(
                &data(),
                &Options {
                    horizontal,
                    legend: Legend::Right,
                    ..Options::default()
                },
            );
            let swatch = figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect {
                        x,
                        width,
                        stroke: Some(_),
                        ..
                    } if *width == LEGEND_MARK => Some(*x),
                    _ => None,
                })
                .fold(f64::INFINITY, f64::min);
            // The right end of the last number written along the bottom.
            let number = figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text { x, text: t, .. } if t == "100" => {
                        Some(x + text::width(t, fonts().tick) / 2.0)
                    }
                    _ => None,
                })
                .fold(f64::NEG_INFINITY, f64::max);
            let bars = figure
                .regions
                .iter()
                .map(|r| r.x + r.width)
                .fold(0.0, f64::max);
            (swatch - number, swatch - bars)
        };
        let (from_number, sideways) = gap(true);
        assert!((from_number - 8.0).abs() < 1e-6, "{from_number}");
        // Upright bars have their numbers at the left: the list stays as
        // close to the bars as it was.
        let (_, upright) = gap(false);
        assert!(upright < sideways - 5.0, "{upright} {sideways}");
    }

    #[test]
    fn no_grid_lines_cross_the_bars() {
        let data = data();
        let plain = plot(&data, &Options::default());
        let asked = crate::axes::with_grid(true, || plot(&data, &Options::default()));
        assert_eq!(plain, asked);
    }

    #[test]
    fn names_beneath_upright_bars_stay_out_of_the_margin() {
        let figure = plot(
            &data(),
            &Options {
                labels: Labels::Samples,
                legend: Legend::None,
                ..Options::default()
            },
        );
        // The strips of the groups' colors, 3 points below the frame.
        let strip_bottom = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect {
                    y,
                    height,
                    fill: Some(_),
                    ..
                } if *height == 6.0 => Some(y + height),
                _ => None,
            })
            .fold(0.0, f64::max);
        // The names, written across, start 3 points below the strips and
        // end a line further down, at the margin of the figure.
        let names: Vec<(f64, f64)> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, y, style, .. }
                    if ["a1", "a2", "b1"].contains(&text.as_str()) =>
                {
                    Some((*y, style.rotation))
                }
                _ => None,
            })
            .collect();
        assert_eq!(names.len(), 3);
        let line = fonts().tick + 3.0;
        for (y, rotation) in names {
            assert_eq!(rotation, 0.0);
            assert!((y - (strip_bottom + 3.0)).abs() < 1e-9);
            assert!(
                (y + line - (figure.height - 0.2 * INCH)).abs() < 1e-9,
                "{y} {line} {}",
                figure.height
            );
        }
    }

    /// With a bar for each group, its number of samples can follow its
    /// name, upright or lying; bars of samples are not counted.
    #[test]
    fn group_bars_can_show_their_number_of_samples() {
        for horizontal in [false, true] {
            let written_with = |bars: Bars, show_group_sizes: bool, labels: Labels| {
                let figure = plot(
                    &data(),
                    &Options {
                        bars,
                        show_group_sizes,
                        horizontal,
                        labels,
                        ..Options::default()
                    },
                );
                texts(&figure)
            };
            let written = |bars: Bars, sizes: bool| written_with(bars, sizes, Labels::Samples);
            let counted = written(Bars::Groups, true);
            assert!(counted.contains(&"A (2)".to_string()), "{counted:?}");
            assert!(counted.contains(&"B (1)".to_string()), "{counted:?}");
            let plain = written(Bars::Groups, false);
            assert!(plain.contains(&"A".to_string()), "{plain:?}");
            assert!(!plain.contains(&"A (2)".to_string()), "{plain:?}");
            // Bars of samples named by sample name no group; named by
            // group, each run of bars has its group's name and size.
            let samples = written(Bars::Samples, true);
            assert!(!samples.iter().any(|t| t.starts_with("A (")), "{samples:?}");
            let runs = written_with(Bars::Samples, true, Labels::Groups);
            assert!(runs.contains(&"A (2)".to_string()), "{runs:?}");
            assert!(runs.contains(&"B (1)".to_string()), "{runs:?}");
            let runs = written_with(Bars::Samples, false, Labels::Groups);
            assert!(runs.contains(&"A".to_string()) && runs.contains(&"B".to_string()));
        }
    }

    /// The legend lists the features in the order the eye meets them:
    /// from the top of upright stacks down (Unclassified first), and from
    /// the left of horizontal ones (the most abundant feature first).
    #[test]
    fn the_legend_follows_the_direction_of_the_bars() {
        let data = with_unclassified(stamp_core::Unclassified::ProportionsOnly);
        let legend = |horizontal: bool| -> Vec<String> {
            let figure = plot(
                &data,
                &Options {
                    horizontal,
                    features_to_show: 2,
                    ..Options::default()
                },
            );
            let mut entries: Vec<(f64, String)> = figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text { text, y, .. }
                        if ["g1", "g2", OTHER, UNCLASSIFIED].contains(&text.as_str()) =>
                    {
                        Some((*y, text.clone()))
                    }
                    _ => None,
                })
                .collect();
            entries.sort_by(|a, b| a.0.total_cmp(&b.0));
            entries.into_iter().map(|(_, text)| text).collect()
        };
        assert_eq!(legend(false), [UNCLASSIFIED, OTHER, "g2", "g1"]);
        assert_eq!(legend(true), ["g1", "g2", OTHER, UNCLASSIFIED]);
    }

    #[test]
    fn bars_can_lie_on_their_sides() {
        let options = Options {
            horizontal: true,
            labels: Labels::Samples,
            sample_order: SampleOrder::Name,
            ..Options::default()
        };
        let figure = plot(&data(), &options);
        // The same parts as the upright plot, of the same values.
        let upright = plot(
            &data(),
            &Options {
                horizontal: false,
                ..options.clone()
            },
        );
        assert_eq!(figure.regions.len(), upright.regions.len());
        for (a, b) in figure.regions.iter().zip(&upright.regions) {
            assert_eq!(a.tooltip, b.tooltip);
        }
        // The samples run down the page and their stacks to the right, the
        // most abundant feature first.
        let part = |feature: &str, sample: &str| {
            figure
                .regions
                .iter()
                .find(|r| r.item == feature && r.tooltip.contains(&format!("\n{sample}\n")))
                .unwrap()
        };
        assert!(part("common", "a1").y < part("common", "a2").y);
        assert!(part("common", "a2").y < part("common", "b1").y);
        assert!(part("common", "a1").x < part("middling", "a1").x);
        assert!(
            (part("common", "a1").width / part("middling", "a1").width - 2.0).abs() < 1e-6,
            "60% is twice as long as 30%"
        );
        // Names are written across, to the left of the bars.
        let names: Vec<(f64, f64)> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, x, style, .. }
                    if ["a1", "a2", "b1"].contains(&text.as_str()) =>
                {
                    Some((*x, style.rotation))
                }
                _ => None,
            })
            .collect();
        assert_eq!(names.len(), 3);
        assert!(names
            .iter()
            .all(|&(x, rotation)| rotation == 0.0 && x < part("common", "a1").x));
        assert!(texts(&figure).contains(&"Proportions (%)".to_string()));
        // One name for each group, with the bars of the samples.
        let grouped = plot(
            &data(),
            &Options {
                labels: Labels::Groups,
                ..options
            },
        );
        let texts = texts(&grouped);
        assert!(texts.contains(&"A".to_string()) && texts.contains(&"B".to_string()));
        assert!(!texts.contains(&"a1".to_string()));
    }

    #[test]
    fn sample_and_group_names_are_truncated() {
        let mut named = data();
        named.samples = vec!["sample one".into(), "sample two".into(), "other".into()];
        named.groups = vec!["Group alpha".into(), "B".into()];
        let short = |labels| {
            let figure = plot(
                &named,
                &Options {
                    labels,
                    label_angle: Some(0.0),
                    truncate_names: Some(3),
                    ..Options::default()
                },
            );
            texts(&figure)
        };
        let samples = short(Labels::Samples);
        assert!(samples.contains(&"sam...".to_string()), "{samples:?}");
        assert!(samples.contains(&"other".to_string()));
        let groups = short(Labels::Groups);
        assert!(groups.contains(&"Gro...".to_string()), "{groups:?}");
        assert!(groups.contains(&"B".to_string()));
        // The tooltips keep the whole names.
        let figure = plot(
            &named,
            &Options {
                truncate_names: Some(3),
                ..Options::default()
            },
        );
        assert!(figure
            .regions
            .iter()
            .any(|r| r.tooltip.contains("sample one")));
        // Below the bars, the list of features is centred.
        let figure = plot(
            &data(),
            &Options {
                legend: Legend::Below,
                ..Options::default()
            },
        );
        let swatches: Vec<_> = rects(&figure).into_iter().filter(|r| r.3 == 6.0).collect();
        let left = swatches.iter().map(|r| r.0).fold(f64::MAX, f64::min);
        assert!(left > 0.2 * INCH + 1.0, "{left}");
    }

    #[test]
    fn raw_values_and_palettes() {
        let mut counted = data();
        counted.totals = vec![1000.0, 200.0, 50.0];
        let options = Options {
            raw_values: true,
            labels: Labels::Samples,
            ..Options::default()
        };
        let figure = plot(&counted, &options);
        let tooltip = |figure: &Figure, feature: &str, sample: &str| {
            figure
                .regions
                .iter()
                .find(|r| r.item == feature && r.tooltip.contains(&format!("\n{sample}\n")))
                .map(|r| r.tooltip.clone())
                .unwrap()
        };
        assert_eq!(tooltip(&figure, "common", "a1"), "common\na1\n600");
        assert_eq!(tooltip(&figure, "middling", "b1"), "middling\nb1\n35");
        assert!(texts(&figure).contains(&"Raw values".to_string()));
        assert_eq!(axis_top(&figure), 1000.0);
        // The mean raw values of a group's samples.
        let groups = plot(
            &counted,
            &Options {
                bars: Bars::Groups,
                ..options.clone()
            },
        );
        assert_eq!(tooltip(&groups, "common", "A"), "common\nA\n370");
        // Without the totals, the percentages are drawn.
        let unknown = plot(&data(), &options);
        assert!(texts(&unknown).contains(&"Proportions (%)".to_string()));

        // Each palette gives the features colors of its own.
        let colors = |palette| -> Vec<Color> {
            let figure = plot(
                &data(),
                &Options {
                    palette,
                    features_to_show: 3,
                    labels: Labels::None,
                    legend: Legend::None,
                    ..Options::default()
                },
            );
            let mut colors: Vec<Color> = rects(&figure)
                .into_iter()
                .filter(|r| r.3 != 6.0)
                .map(|r| r.4)
                .collect();
            colors.dedup();
            colors.truncate(3);
            colors
        };
        assert_eq!(colors(Palette::Standard)[0], Color::rgb(31, 119, 180));
        assert_eq!(colors(Palette::ColorBlindSafe)[0], Color::rgb(51, 34, 136));
        assert_eq!(colors(Palette::Pastel)[1], Color::rgb(255, 255, 179));
        assert_eq!(colors(Palette::Vivid)[2], Color::rgb(77, 175, 74));
        assert_eq!(colors(Palette::Paired)[1], Color::rgb(31, 120, 180));
        assert_eq!(colors(Palette::Classic)[1], Color::rgb(174, 199, 232));
        assert_eq!(colors(Palette::ClassicMuted)[0], Color::rgb(78, 121, 167));
        assert_eq!(Palette::Standard.label(), "Standard (18 colors)");
        assert_eq!(Palette::Paired.label(), "Paired (12 colors)");
        assert_eq!(Palette::Classic.label(), "Classic (18 colors)");
        assert_eq!(Palette::ClassicMuted.label(), "Classic muted (18 colors)");
        assert_eq!(Palette::Viridis.label(), "Viridis (one per feature)");
        let viridis = colors(Palette::Viridis);
        assert_eq!(viridis[0], Color::rgb(68, 1, 84));
        assert_eq!(viridis[2], Color::rgb(253, 231, 37));
        // Spectral: red for the most abundant, through pale yellow, to blue.
        assert_eq!(Palette::Spectral.label(), "Spectral (one per feature)");
        assert_eq!(Palette::Spectral.color(0, 3), Color::rgb(158, 1, 66));
        assert_eq!(Palette::Spectral.color(1, 3), Color::rgb(255, 255, 191));
        assert_eq!(Palette::Spectral.color(2, 3), Color::rgb(94, 79, 162));
        // Offered in this order: lists of colors, then the gradients.
        let names: Vec<&str> = Palette::ALL.iter().map(|p| p.name()).collect();
        assert_eq!(
            names,
            [
                "Standard",
                "Classic",
                "Classic muted",
                "Paired",
                "Pastel",
                "Vivid",
                "Color-blind safe",
                "Viridis",
                "Spectral"
            ]
        );
        assert_eq!(
            Palette::Standard.color(18, 30),
            Palette::Standard.color(0, 30)
        );
    }

    #[test]
    fn options_and_degenerate_data() {
        let bare = plot(
            &data(),
            &Options {
                labels: Labels::None,
                legend: Legend::None,
                ..Options::default()
            },
        );
        let texts = texts(&bare);
        assert!(!texts.contains(&"a1".to_string()) && !texts.contains(&"common".to_string()));

        let mut empty = data();
        empty.features.clear();
        empty.values.clear();
        assert_eq!(plot(&empty, &Options::default()).shapes.len(), 1);

        // Proportions that do not add up to 100 leave the bars short.
        let mut partial = data();
        for row in &mut partial.values {
            *row = row.iter().map(|value| value / 2.0).collect();
        }
        let figure = plot(&partial, &Options::default());
        assert!(self::texts(&figure).contains(&"50".to_string()));
        assert!(!self::texts(&figure).contains(&"100".to_string()));
    }

    /// The bars of each sample, in order, by the tooltips of the regions.
    fn bar_order(figure: &Figure) -> Vec<String> {
        let mut bars: Vec<(f64, String)> = segments(figure)
            .into_iter()
            .map(|r| (r.x, r.tooltip.lines().nth(1).unwrap_or("").to_string()))
            .collect();
        bars.sort_by(|a, b| a.0.total_cmp(&b.0));
        bars.dedup_by(|a, b| a.1 == b.1);
        bars.into_iter().map(|(_, name)| name).collect()
    }

    fn unsorted() -> Data {
        // Group A: z is mostly "common", m mostly "middling", a in between
        // but closest to z; group B after it.
        Data {
            features: vec!["common".into(), "middling".into()],
            samples: vec!["z".into(), "b1".into(), "m".into(), "a".into()],
            values: vec![vec![90.0, 50.0, 10.0, 80.0], vec![10.0, 50.0, 90.0, 20.0]]
                .into_iter()
                .map(stamp_core::Counts::from)
                .collect(),
            sample_groups: vec![0, 1, 0, 0],
            groups: vec!["A".into(), "B".into()],
            group_colors: Vec::new(),
            sort_keys: Vec::new(),
            unclassified: Vec::new(),
            totals: Vec::new(),
        }
    }

    #[test]
    fn samples_are_ordered_within_their_groups() {
        let order = |sample_order| {
            bar_order(&plot(
                &unsorted(),
                &Options {
                    sample_order,
                    ..Options::default()
                },
            ))
        };
        assert_eq!(order(SampleOrder::Name), ["a", "m", "z", "b1"]);
        assert_eq!(order(SampleOrder::File), ["z", "m", "a", "b1"]);
        // "common" is the most abundant feature on average.
        assert_eq!(order(SampleOrder::DominantFeature), ["z", "a", "m", "b1"]);
        // z and a are alike, m apart from them.
        let clustered = order(SampleOrder::Composition);
        let at = |name: &str| clustered.iter().position(|s| s == name).unwrap();
        assert_eq!(at("z").abs_diff(at("a")), 1, "{clustered:?}");
        assert_eq!(at("b1"), 3);
        // By a metadata field: as numbers (2 before 10), a sample without
        // a value last; as text when a value is not a number.
        let by_field = |keys: [&str; 4]| {
            let mut data = unsorted();
            data.sort_keys = keys.iter().map(|k| k.to_string()).collect();
            bar_order(&plot(
                &data,
                &Options {
                    sample_order: SampleOrder::MetadataField,
                    ..Options::default()
                },
            ))
        };
        // Samples in file order: z, b1, m, a.
        assert_eq!(by_field(["10", "1", "2", ""]), ["m", "z", "a", "b1"]);
        assert_eq!(by_field(["b", "1", "C", "a"]), ["a", "z", "m", "b1"]);
        // Without values for the samples, the file's order.
        assert_eq!(by_field_none(), ["z", "m", "a", "b1"]);
    }

    /// Three groups, listed C, A, B. "common" is the dominant feature:
    /// A has most of it (90%), C some (60%), B little (10%), so C is
    /// closer to A than to B.
    fn three_groups() -> Data {
        Data {
            features: vec!["common".into(), "middling".into()],
            samples: vec!["c1".into(), "a1".into(), "b1".into(), "c2".into()],
            values: vec![vec![55.0, 90.0, 10.0, 65.0], vec![45.0, 10.0, 90.0, 35.0]]
                .into_iter()
                .map(stamp_core::Counts::from)
                .collect(),
            sample_groups: vec![0, 1, 2, 0],
            groups: vec!["C".into(), "A".into(), "B".into()],
            group_colors: Vec::new(),
            sort_keys: Vec::new(),
            unclassified: Vec::new(),
            totals: Vec::new(),
        }
    }

    #[test]
    fn groups_can_be_put_in_order() {
        let order = |bars, group_order| {
            bar_order(&plot(
                &three_groups(),
                &Options {
                    bars,
                    group_order,
                    sample_order: SampleOrder::File,
                    ..Options::default()
                },
            ))
        };
        let samples = |group_order| order(Bars::Samples, group_order);
        assert_eq!(samples(GroupOrder::AsGiven), ["c1", "c2", "a1", "b1"]);
        assert_eq!(samples(GroupOrder::Alphabetical), ["a1", "b1", "c1", "c2"]);
        assert_eq!(
            samples(GroupOrder::DominantFeature),
            ["a1", "c1", "c2", "b1"]
        );
        let clustered = samples(GroupOrder::Composition);
        let at = |name: &str| clustered.iter().position(|s| s == name).unwrap();
        assert!(at("a1").abs_diff(at("c1")).min(at("a1").abs_diff(at("c2"))) == 1);
        assert_eq!(at("c1").abs_diff(at("c2")), 1, "{clustered:?}");
        assert!(at("b1") == 0 || at("b1") == 3, "{clustered:?}");
        // A bar for each group: the bars themselves are ordered.
        let groups = |group_order| order(Bars::Groups, group_order);
        assert_eq!(groups(GroupOrder::AsGiven), ["C", "A", "B"]);
        assert_eq!(groups(GroupOrder::Alphabetical), ["A", "B", "C"]);
        assert_eq!(groups(GroupOrder::DominantFeature), ["A", "C", "B"]);
        let clustered = groups(GroupOrder::Composition);
        let at = |name: &str| clustered.iter().position(|s| s == name).unwrap();
        assert_eq!(at("A").abs_diff(at("C")), 1, "{clustered:?}");
    }

    fn by_field_none() -> Vec<String> {
        bar_order(&plot(
            &unsorted(),
            &Options {
                sample_order: SampleOrder::MetadataField,
                ..Options::default()
            },
        ))
    }

    #[test]
    fn the_angle_of_the_names_can_be_chosen() {
        let rotations = |figure: &Figure, names: &[&str]| -> Vec<f64> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text { text, style, .. } if names.contains(&text.as_str()) => {
                        Some(style.rotation)
                    }
                    _ => None,
                })
                .collect()
        };
        // The bottom of the bars: the lowest horizontal line drawn.
        let axis = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Line { points, .. }
                        if points.len() == 2 && points[0].1 == points[1].1 =>
                    {
                        Some(points[0].1)
                    }
                    _ => None,
                })
                .fold(0.0, f64::max)
        };
        let with = |labels: Labels, label_angle: Option<f64>| {
            plot(
                &unsorted(),
                &Options {
                    labels,
                    label_angle,
                    ..Options::default()
                },
            )
        };
        assert_eq!(
            rotations(&with(Labels::Groups, Some(60.0)), &["A", "B"]),
            [60.0, 60.0]
        );
        let flat = with(Labels::Groups, Some(0.0));
        assert_eq!(rotations(&flat, &["A", "B"]), [0.0, 0.0]);
        // Steeper long names take more room beneath the bars.
        let mut long = unsorted();
        long.groups = vec!["A long group name".into(), "Another long name".into()];
        let at = |label_angle: f64| {
            axis(&plot(
                &long,
                &Options {
                    label_angle: Some(label_angle),
                    ..Options::default()
                },
            ))
        };
        assert!(at(0.0) > at(30.0) && at(30.0) > at(90.0));
        // Sample names too; out of range, the nearest angle allowed.
        let samples = ["a", "m", "z", "b1"];
        assert_eq!(
            rotations(&with(Labels::Samples, Some(45.0)), &samples),
            [45.0; 4]
        );
        assert_eq!(
            rotations(&with(Labels::Samples, Some(120.0)), &samples),
            [90.0; 4]
        );
    }

    #[test]
    fn slanted_names_keep_clear_of_their_neighbours() {
        let line = 10.0;
        // Far apart: the least angle.
        assert_eq!(
            group_label_angle(&[(0.0, 50.0), (40.0, 50.0)], line),
            GROUP_LABEL_ANGLE
        );
        // Closer: the smallest whole angle at which d sin θ reaches a line
        // (asin(10 / 15) = 41.8 degrees).
        assert_eq!(group_label_angle(&[(0.0, 50.0), (15.0, 50.0)], line), 42.0);
        // The closest pair decides.
        assert_eq!(
            group_label_angle(&[(0.0, 50.0), (40.0, 50.0), (55.0, 50.0)], line),
            42.0
        );
        // A right-hand name too short to reach back to its neighbour.
        assert_eq!(
            group_label_angle(&[(0.0, 50.0), (15.0, 10.0)], line),
            GROUP_LABEL_ANGLE
        );
        // Closer than a line: upright, the best there is.
        assert_eq!(group_label_angle(&[(0.0, 50.0), (8.0, 50.0)], line), 90.0);
        // One name, or none.
        assert_eq!(group_label_angle(&[(0.0, 50.0)], line), GROUP_LABEL_ANGLE);
        assert_eq!(group_label_angle(&[], line), GROUP_LABEL_ANGLE);
    }

    #[test]
    fn group_names_of_small_groups_side_by_side_are_slanted_apart() {
        // A sample in each of sixteen groups with long names, in a narrow
        // figure (as Infant and Unclassified at the end of Enterotypes).
        let names: Vec<String> = (0..16).map(|g| format!("A long group name {g}")).collect();
        let samples: Vec<String> = (0..16).map(|i| format!("s{i}")).collect();
        let data = Data {
            features: vec!["Firmicutes".into()],
            samples,
            values: vec![vec![50.0; 16]]
                .into_iter()
                .map(stamp_core::Counts::from)
                .collect(),
            sample_groups: (0..16).collect(),
            groups: names.clone(),
            group_colors: Vec::new(),
            sort_keys: Vec::new(),
            unclassified: vec![50.0; 16],
            totals: Vec::new(),
        };
        let options = Options {
            width: 4.0,
            ..Options::default()
        };
        let figure = plot(&data, &options);
        let labels: Vec<(f64, f64)> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { x, text, style, .. } if names.contains(text) => {
                    Some((*x, style.rotation))
                }
                _ => None,
            })
            .collect();
        assert_eq!(labels.len(), 16);
        let angle = labels[0].1;
        assert!(angle > GROUP_LABEL_ANGLE, "{angle}");
        let line = line_height(fonts().tick);
        for pair in labels.windows(2) {
            assert_eq!(pair[1].1, angle);
            let apart = pair[1].0 - pair[0].0;
            assert!(
                apart * angle.to_radians().sin() >= line - 1e-9,
                "{apart} at {angle}"
            );
        }
        // A chosen angle is kept.
        let chosen = plot(
            &data,
            &Options {
                label_angle: Some(30.0),
                ..options
            },
        );
        assert!(chosen.shapes.iter().any(|s| matches!(s,
            Shape::Text { text, style, .. } if names.contains(text) && style.rotation == 30.0)));
    }

    #[test]
    fn groups_are_named_once_beneath_their_bars_at_an_angle() {
        let figure = plot(&unsorted(), &Options::default());
        let labels: Vec<(String, f64)> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, style, .. } => Some((text.clone(), style.rotation)),
                _ => None,
            })
            .filter(|(text, _)| ["A", "B", "a", "m", "z", "b1"].contains(&text.as_str()))
            .collect();
        assert_eq!(
            labels,
            [
                ("A".to_string(), GROUP_LABEL_ANGLE),
                ("B".to_string(), GROUP_LABEL_ANGLE)
            ]
        );
        // Each sample named instead, when asked.
        let samples = plot(
            &unsorted(),
            &Options {
                labels: Labels::Samples,
                ..Options::default()
            },
        );
        let texts = texts(&samples);
        assert!(["a", "m", "z", "b1"]
            .iter()
            .all(|n| texts.contains(&n.to_string())));
        assert!(!texts.contains(&"A".to_string()));
    }

    #[test]
    fn too_many_groups_for_their_spaces_is_too_small_a_figure() {
        let n = 100;
        let data = Data {
            features: vec!["common".into()],
            samples: (0..n).map(|i| format!("s{i}")).collect(),
            values: vec![vec![50.0; n]]
                .into_iter()
                .map(stamp_core::Counts::from)
                .collect(),
            sample_groups: (0..n).collect(),
            groups: (0..n).map(|i| format!("g{i}")).collect(),
            group_colors: Vec::new(),
            sort_keys: Vec::new(),
            unclassified: Vec::new(),
            totals: Vec::new(),
        };
        for horizontal in [false, true] {
            let figure = plot(
                &data,
                &Options {
                    group_space: 72.0,
                    horizontal,
                    ..Options::default()
                },
            );
            assert!(figure.regions.is_empty());
            assert!(texts(&figure).iter().any(|t| t.contains("too small")));
            // With no space between them, the bars fit.
            let fitting = plot(
                &data,
                &Options {
                    group_space: 0.0,
                    horizontal,
                    ..Options::default()
                },
            );
            assert_eq!(segments(&fitting).len(), n);
            assert!(rects(&fitting).iter().all(|r| r.2 > 0.0 && r.3 > 0.0));
        }
    }

    #[test]
    fn the_dominant_feature_is_a_classified_one() {
        // "unclassified" is the largest on average, but is drawn at the top
        // of the bars; the samples are ordered by "common".
        let mut data = unsorted();
        data.features.push("unclassified".into());
        data.values.push(vec![60.0, 70.0, 95.0, 70.0].into());
        let figure = plot(
            &data,
            &Options {
                sample_order: SampleOrder::DominantFeature,
                ..Options::default()
            },
        );
        assert_eq!(bar_order(&figure), ["z", "a", "m", "b1"]);
    }

    /// Beneath a narrow figure, each column of the list is as wide as its
    /// longest name, so that one long name does not cost every column its
    /// width: two rows here, where columns of one width would make four.
    #[test]
    fn a_list_beneath_has_columns_as_wide_as_their_names() {
        let mut data = data();
        data.features = vec![
            "A feature with a long name here".into(),
            "b".into(),
            "c".into(),
            "d".into(),
        ];
        let figure = plot(
            &data,
            &Options {
                width: 3.5,
                legend: Legend::Below,
                ..Options::default()
            },
        );
        let swatches: Vec<(f64, f64)> = rects(&figure)
            .iter()
            .filter(|r| r.2 == LEGEND_MARK && r.3 == 6.0)
            .map(|r| (r.0, r.1))
            .collect();
        assert_eq!(swatches.len(), 4);
        let mut rows: Vec<f64> = swatches.iter().map(|s| s.1).collect();
        rows.dedup();
        assert_eq!(rows.len(), 2, "{swatches:?}");
        // The second column starts where the first one's names end, not
        // a long name's width further in both rows.
        let mut columns: Vec<f64> = swatches.iter().map(|s| s.0).collect();
        columns.sort_by(f64::total_cmp);
        columns.dedup();
        assert_eq!(columns.len(), 2, "{swatches:?}");
        assert!(swatches.iter().all(|s| s.0 >= 0.0 && s.0 < figure.width));
    }

    #[test]
    fn the_axis_title_is_clear_of_a_list_beneath() {
        let large = crate::axes::Fonts {
            tick: 14.0,
            axis_label: 16.0,
            legend: 14.0,
            ..crate::axes::Fonts::default()
        };
        let figure = crate::axes::with_fonts(large, || {
            plot(
                &data(),
                &Options {
                    horizontal: true,
                    legend: Legend::Below,
                    ..Options::default()
                },
            )
        });
        let title_bottom = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { y, text, .. } if text == "Proportions (%)" => {
                    Some(y + crate::axes::line_height(16.0))
                }
                _ => None,
            })
            .unwrap();
        // The swatches of the list, 6 points tall.
        let list_top = rects(&figure)
            .iter()
            .filter(|r| r.2 == LEGEND_MARK && r.3 == 6.0)
            .map(|r| r.1)
            .fold(f64::INFINITY, f64::min);
        let line = 14.0 + 2.0;
        assert!(
            title_bottom <= list_top - (line / 2.0 - 3.0),
            "{title_bottom} {list_top}"
        );
    }

    #[test]
    fn a_name_written_across_takes_half_its_width_left_of_its_bar() {
        let mut data = unsorted();
        data.groups[0] = "A group with a very long name indeed, ".repeat(3);
        let left_of_first_bar = |angle: f64| {
            let figure = plot(
                &data,
                &Options {
                    label_angle: Some(angle),
                    truncate_names: None,
                    sample_order: SampleOrder::File,
                    ..Options::default()
                },
            );
            figure
                .regions
                .iter()
                .map(|r| r.x)
                .fold(f64::INFINITY, f64::min)
        };
        // Centred beneath its three bars, the name reaches less far left
        // than at a slight angle, where it ends beneath their middle.
        assert!(left_of_first_bar(0.0) < left_of_first_bar(1.0));
    }

    #[test]
    fn groups_are_set_apart_by_a_space() {
        let left_edges = |group_space| {
            let figure = plot(
                &unsorted(),
                &Options {
                    group_space,
                    sample_order: SampleOrder::File,
                    ..Options::default()
                },
            );
            let mut xs: Vec<f64> = figure.regions.iter().map(|r| r.x).collect();
            xs.sort_by(f64::total_cmp);
            xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            xs
        };
        // Three bars of A, then B: the step from A's last bar to B's first
        // is wider than between A's bars by the space.
        let plain = left_edges(0.0);
        let spaced = left_edges(20.0);
        let steps = |xs: &[f64]| xs.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>();
        let (p, s) = (steps(&plain), steps(&spaced));
        assert!((p[0] - p[2]).abs() < 1e-9);
        assert!((s[2] - s[0] - 20.0).abs() < 1e-9, "{s:?}");
    }

    fn four_samples() -> Data {
        Data {
            features: ["a", "b", "c"].map(String::from).to_vec(),
            samples: ["S1", "S2", "S3", "S4"].map(String::from).to_vec(),
            values: vec![
                vec![60.0, 10.0, 20.0, 50.0],
                vec![30.0, 0.0, 0.0, 50.0],
                vec![10.0, 90.0, 80.0, 0.0],
            ]
            .into_iter()
            .map(Counts::from)
            .collect(),
            sample_groups: vec![0, 0, 0, 1],
            groups: vec!["A".to_string(), "B".to_string()],
            group_colors: Vec::new(),
            sort_keys: Vec::new(),
            unclassified: Vec::new(),
            totals: Vec::new(),
        }
    }

    /// A group's median counts the samples without a feature as zeros: it
    /// is the median of every value, as the aggregates of custom plots
    /// (checked against NumPy) give it.
    #[test]
    fn group_medians_count_the_samples_without_a_feature() {
        use crate::custom::data::{aggregate, Cell};
        for values in [
            vec![5.0],
            vec![0.0],
            vec![0.0, 4.0],
            vec![3.0, 0.0, 0.0],
            vec![0.0, 2.0, 8.0],
            vec![0.0, 0.0, 6.0, 2.0],
            vec![1.5, 0.0, 9.0, 2.5, 0.0],
            vec![7.0, 3.0, 1.0, 4.0, 0.0, 2.0],
        ] {
            let mut nonzero: Vec<f64> = values.iter().copied().filter(|v| *v != 0.0).collect();
            let cells: Vec<Cell> = values.iter().map(|v| Cell::Num(*v)).collect();
            let Ok(Cell::Num(expected)) = aggregate("median", &cells) else {
                panic!("a median of {values:?}");
            };
            assert_eq!(
                median_with_zeros(&mut nonzero, values.len()),
                expected,
                "{values:?}"
            );
        }
        assert_eq!(median_with_zeros(&mut [], 0), 0.0);

        // Group A has three samples, group B one.
        let data = four_samples();
        let medians = data.by_group_median();
        assert_eq!(medians.samples, ["A", "B"]);
        let of = |data: &Data, feature: usize| data.values[feature].to_vec();
        assert_eq!(of(&medians, 0), [20.0, 50.0]);
        // Two of the three samples of A lack b.
        assert_eq!(of(&medians, 1), [0.0, 50.0]);
        assert_eq!(of(&medians, 2), [80.0, 0.0]);
        // The means, for comparison, count the same zeros.
        let means = data.by_group();
        assert_eq!(of(&means, 0), [30.0, 50.0]);
        assert_eq!(of(&means, 1), [10.0, 50.0]);
        assert_eq!(of(&means, 2), [60.0, 0.0]);
    }
}
