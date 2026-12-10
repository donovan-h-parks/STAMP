//! Rarefaction curves: the number of features each sample is expected to
//! show against the number of its sequences read.

use stamp_core::stats::rarefaction::{
    absence_probability, accumulation, chao1, chao2, expected_richness, richness_standard_error,
    whole_counts,
};
use stamp_core::{Profile, ProfileTree, Unclassified};

use crate::axes::{
    group_color, legend, scaled_ticks, x_axis, y_axis, y_axis_width, Frame, LabelRotation,
    LegendPosition, AXES_COLOR, INCH, NOTE_SIZE,
};
use crate::axis::LinearScale;
use crate::axis::Ticks;
use crate::figure::{Color, Figure, HAlign, Stroke, TextStyle, VAlign};
use crate::multi_box::ValueAxis;
use crate::text;

/// One sample: the sequences assigned to each feature that counts towards
/// its richness, and all of its sequences.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub name: String,
    /// Index into [`Data::groups`].
    pub group: usize,
    /// The sequences of each feature the sample has. Features it lacks are
    /// left out: profiles are mostly zeros, and a feature without sequences
    /// adds nothing to a sample's richness.
    pub counts: Vec<u64>,
    /// The feature (its index in the profile) of each of `counts`, in
    /// increasing order.
    pub features: Vec<u32>,
    /// Every sequence of the sample, including those in categories that are
    /// not counted as features.
    pub total: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub samples: Vec<Sample>,
    /// What the curves are colored by: groups of samples or, for a pair of
    /// samples, the samples themselves.
    pub groups: Vec<String>,
    /// Color of each group; groups beyond the list use the default palette.
    pub group_colors: Vec<Color>,
    /// The hierarchical level the features are of ("Genus"), which the
    /// axis of features names; empty to name none.
    pub profile_level: String,
    /// Whether the samples' `counts` are numbers of sequences. A profile of
    /// fractional values (proportions, coverages) says which features each
    /// sample has and no more: every count is then one, and only the
    /// curves that need nothing else can be drawn ([`Data::refusal`]).
    pub counted: bool,
}

/// Why a profile cannot be rarefied.
pub const NOT_COUNTS: &str = "Rarefaction needs counts of sequences, and this profile holds \
                              fractional values. Use a profile of raw counts.";

/// As [`NOT_COUNTS`], where the curves of groups against their number of
/// samples can be drawn instead.
pub const NOT_COUNTS_BUT_SAMPLES: &str =
    "Rarefaction needs counts of sequences, and this profile holds fractional values. Use a \
     profile of raw counts, or draw the curves of each group by number of samples, which only \
     need to know which features each sample has.";

impl Data {
    /// The name of a group as the plot writes it: with the number of its
    /// samples after it, "Greenland (7)", if `with_size`. A pair of samples
    /// are groups of their own and have no size to give.
    fn group_name(&self, group: usize, with_size: bool) -> String {
        let members = || self.samples.iter().filter(|s| s.group == group);
        let name = self.groups.get(group).map_or("", String::as_str);
        let own = members().count() == 1 && members().all(|s| s.name == name);
        crate::axes::group_label(name, None, (with_size && !own).then(|| members().count()))
    }

    /// Rarefaction data for the samples of `profile`, where sample `i`
    /// belongs to group `sample_groups[i]`.
    ///
    /// Every feature of the profile is counted. Sequences of a sample
    /// that are in none of its features (unclassified ones, in a profile
    /// that uses them only for calculating proportions) are part of the
    /// sample and are drawn like any others, but are not counted.
    ///
    /// A profile of fractional values gives the features each sample has
    /// (those above zero), with `counted` false. Fails if the profile holds
    /// a value that is negative or not a number, which is neither a count
    /// nor a presence.
    pub fn from_profile(
        profile: &Profile,
        sample_groups: Vec<usize>,
        groups: Vec<String>,
    ) -> Result<Data, &'static str> {
        let mut samples: Vec<Sample> = profile
            .sample_names
            .iter()
            .enumerate()
            .map(|(i, name)| Sample {
                name: name.clone(),
                group: sample_groups.get(i).copied().unwrap_or(0),
                counts: Vec::new(),
                features: Vec::new(),
                total: 0,
            })
            .collect();
        let counted = whole_counts(&profile.sample_totals()).is_some()
            && profile
                .features()
                .iter()
                .all(|feature| whole_counts(feature.counts.nonzero_values()).is_some());
        if counted {
            let totals = whole_counts(&profile.sample_totals()).ok_or(NOT_COUNTS)?;
            for (sample, total) in samples.iter_mut().zip(totals) {
                sample.total = total;
            }
        }
        for (index, feature) in profile.features().iter().enumerate() {
            let values = feature.counts.nonzero_values();
            let counts = if counted {
                whole_counts(values).ok_or(NOT_COUNTS)?
            } else if values.iter().all(|value| value.is_finite() && *value > 0.0) {
                // Present, which is all a fractional value says here.
                vec![1; values.len()]
            } else {
                return Err(NOT_COUNTS);
            };
            for (&sample, count) in feature.counts.nonzero_indices().iter().zip(counts) {
                let sample = &mut samples[sample as usize];
                sample.counts.push(count);
                sample.features.push(index as u32);
                if !counted {
                    sample.total += count;
                }
            }
        }
        Ok(Data {
            samples,
            groups,
            group_colors: Vec::new(),
            profile_level: String::new(),
            counted,
        })
    }

    /// Why the curves `options` asks for cannot be drawn from these data,
    /// if they cannot: curves against the number of sequences rarefy the
    /// samples, which takes counts of sequences. Curves by number of
    /// samples only ask which features each sample has; without counts
    /// they are drawn from the samples as they are, whatever
    /// `truncate_to_smallest` says, since there is no depth to bring the
    /// samples to.
    pub fn refusal(&self, options: &Options) -> Option<&'static str> {
        if self.counted {
            return None;
        }
        match options.curves {
            Curves::GroupsAccumulated => None,
            // Named only where there is a group to draw such a curve for.
            _ if (0..self.groups.len())
                .any(|group| self.samples.iter().filter(|s| s.group == group).count() >= 2) =>
            {
                Some(NOT_COUNTS_BUT_SAMPLES)
            }
            _ => Some(NOT_COUNTS),
        }
    }

    /// The label of the axis of features: what is counted, at which level.
    fn features_label(&self) -> String {
        if self.profile_level.is_empty() {
            "Expected features".to_string()
        } else {
            format!("Expected features ({})", self.profile_level)
        }
    }

    /// Rarefaction data for some samples of a profile tree at a
    /// hierarchical level, with the treatment of unclassified features the
    /// analysis itself uses. The curves count the features of a whole
    /// sample, as the alpha diversity measures do, so unclassified
    /// sequences used only for calculating proportions count as one more
    /// category, as if they had been pooled into one.
    pub fn from_tree(
        tree: &ProfileTree,
        samples: &[String],
        profile_level: &str,
        unclassified: Unclassified,
        sample_groups: Vec<usize>,
        groups: Vec<String>,
    ) -> Result<Data, String> {
        let names: Vec<&str> = samples.iter().map(String::as_str).collect();
        let profile = tree
            .profile(
                &names,
                None,
                profile_level,
                match unclassified {
                    Unclassified::ProportionsOnly => Unclassified::Pool,
                    other => other,
                },
            )
            .map_err(|e| e.to_string())?;
        let mut data =
            Data::from_profile(&profile, sample_groups, groups).map_err(str::to_string)?;
        data.profile_level = profile_level.to_string();
        Ok(data)
    }

    /// The samples of each group taken together as one: their counts added
    /// up feature by feature. Groups without samples are left out.
    pub fn pooled(&self) -> Data {
        let samples = (0..self.groups.len())
            .filter_map(|group| {
                let members: Vec<&Sample> =
                    self.samples.iter().filter(|s| s.group == group).collect();
                members.first()?;
                let features = members
                    .iter()
                    .filter_map(|s| s.features.last())
                    .max()
                    .map_or(0, |&f| f as usize + 1);
                let mut sums = vec![0u64; features];
                for member in &members {
                    for (&feature, count) in member.features.iter().zip(&member.counts) {
                        sums[feature as usize] += count;
                    }
                }
                let (mut counts, mut features) = (Vec::new(), Vec::new());
                for (feature, sum) in sums.into_iter().enumerate() {
                    if sum > 0 {
                        counts.push(sum);
                        features.push(feature as u32);
                    }
                }
                Some(Sample {
                    name: self.groups[group].clone(),
                    group,
                    counts,
                    features,
                    total: members.iter().map(|s| s.total).sum(),
                })
            })
            .collect();
        Data {
            samples,
            groups: self.groups.clone(),
            group_colors: self.group_colors.clone(),
            profile_level: self.profile_level.clone(),
            counted: self.counted,
        }
    }

    pub fn group_color(&self, index: usize) -> Color {
        self.group_colors
            .get(index)
            .copied()
            .unwrap_or_else(|| group_color(index))
    }
}

/// What each curve stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Curves {
    /// One curve per sample, against the number of its sequences read.
    Samples,
    /// One curve per group, against the number of sequences read from all
    /// of its samples taken together: has the group been sequenced deeply
    /// enough?
    GroupsPooled,
    /// One curve per group, against the number of its samples: would more
    /// samples find more features?
    GroupsAccumulated,
}

impl Curves {
    pub const ALL: [Curves; 3] = [
        Curves::Samples,
        Curves::GroupsPooled,
        Curves::GroupsAccumulated,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Curves::Samples => "Each sample",
            Curves::GroupsPooled => "Each group, pooled sequences",
            Curves::GroupsAccumulated => "Each group, by number of samples",
        }
    }
}

/// Appearance of the plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub curves: Curves,
    pub width: f64,
    pub height: f64,
    /// Number of depths at which each curve is computed.
    pub points: usize,
    /// End every curve at the depth of the smallest sample (or pooled
    /// group), where they can be compared, instead of at each one's own
    /// depth. For curves by number of samples, every sample is first
    /// rarefied to the depth of the smallest, so that deeply sequenced
    /// samples do not count for more; this has no effect on data without
    /// counts of sequences ([`Data::counted`]), which have no depth.
    pub truncate_to_smallest: bool,
    /// Draw the Chao estimate of total richness as a dashed line: Chao1
    /// for curves against sequences, Chao2 for curves against samples.
    pub show_chao1: bool,
    /// Write each sample's or group's name at the end of its curve.
    pub label_samples: bool,
    /// Size of the names at the ends of the curves, in points.
    pub label_font_size: f64,
    pub legend: LegendPosition,
    /// Write the number of samples of each group after its name, as in
    /// "Greenland (7)".
    pub show_group_sizes: bool,
    /// Width of the curves, in points.
    pub line_width: f64,
    /// A logarithmic axis for the number of sequences, which spreads out
    /// the start of the curves. Curves against the number of samples keep
    /// their linear axis.
    pub log_depth: bool,
    /// Shade one standard error of the expected number of features either
    /// side of each curve against sequences (Heck et al. 1975): how much
    /// the number found would vary from one subsample to another.
    pub show_band: bool,
    /// A vertical line at this number of sequences: the depth samples are
    /// to be rarefied to, say. For curves against sequences.
    pub depth_line: Option<f64>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            curves: Curves::Samples,
            width: 7.0,
            height: 5.0,
            points: 100,
            truncate_to_smallest: false,
            show_chao1: false,
            label_samples: true,
            label_font_size: NOTE_SIZE,
            legend: LegendPosition::Best,
            show_group_sizes: false,
            line_width: 1.25,
            log_depth: false,
            show_band: false,
            depth_line: None,
        }
    }
}

/// The most depths at which the standard error of a curve is computed for
/// its band: the work grows with the square of the number of different
/// counts in a sample, and a band needs fewer points than a curve.
const BAND_POINTS: usize = 40;

/// The depths at which a curve that ends at `end` is computed on a
/// logarithmic axis: `points` of them from one sequence, evenly spread
/// along the axis, always including the end.
fn log_depths(end: u64, points: usize) -> Vec<u64> {
    if end < 2 {
        return (1..=end).collect();
    }
    let points = points.max(2);
    let top = (end as f64).ln();
    let mut depths: Vec<u64> = (0..points)
        .map(|i| ((top * i as f64 / (points - 1) as f64).exp().round() as u64).clamp(1, end))
        .collect();
    if let Some(last) = depths.last_mut() {
        *last = end;
    }
    depths.dedup();
    depths
}

/// The depths at which a curve that ends at `end` is computed: `points` of
/// them, evenly spread from zero, always including the end.
fn depths(end: u64, points: usize) -> Vec<u64> {
    let points = points.max(2) as u64;
    if end < points {
        return (0..=end).collect();
    }
    let mut depths: Vec<u64> = (0..points)
        .map(|i| (i as u128 * end as u128 / (points - 1) as u128) as u64)
        .collect();
    depths.dedup();
    depths
}

/// A count with thousands separated, for tooltips.
fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Names at the ends of curves. Each is `(x, y, name, color)`, with `x`
/// where the name starts. Where names would overlap, a name is moved up or
/// down by whole lines to the nearest free place; one that would have to
/// move too far from its curve to mean anything is left out, and the curve
/// can still be told by pointing at it.
fn label_curve_ends(
    figure: &mut Figure,
    frame: &Frame,
    mut ends: Vec<(f64, f64, String)>,
    size: f64,
) {
    const FURTHEST: i32 = 4;
    let line = size + 1.0;
    // Longest curves first: their ends are the least crowded.
    ends.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    // Left, right and middle height of the names placed so far.
    let mut placed: Vec<(f64, f64, f64)> = Vec::new();
    for (left, wanted, name) in ends {
        let right = left + text::width(&name, size);
        let free = |middle: f64, placed: &[(f64, f64, f64)]| {
            middle - line / 2.0 >= frame.top - line
                && middle + line / 2.0 <= frame.bottom
                && !placed
                    .iter()
                    .any(|&(l, r, m)| left < r && right > l && (middle - m).abs() < line)
        };
        let position = (0..=FURTHEST)
            .flat_map(|step| [f64::from(step), -f64::from(step)])
            .map(|lines| wanted + lines * line)
            .find(|&middle| free(middle, &placed));
        if let Some(middle) = position {
            placed.push((left, right, middle));
            figure.text(
                left,
                middle,
                name,
                TextStyle::new(size).align(HAlign::Left, VAlign::Middle),
            );
        }
    }
}

pub fn plot(data: &Data, options: &Options) -> Figure {
    if let Some(why) = data.refusal(options) {
        return Figure::message(why);
    }
    match options.curves {
        Curves::Samples => plot_by_sequences(data, options),
        Curves::GroupsPooled => {
            // A curve of a group's samples pooled is not a sample's.
            let mut figure = plot_by_sequences(&data.pooled(), options);
            figure.regions_not_samples();
            figure
        }
        Curves::GroupsAccumulated => plot_by_samples(data, options),
    }
}

/// Curves of expected features against the number of samples of a group.
fn plot_by_samples(data: &Data, options: &Options) -> Figure {
    crate::axes::fitted(|| plot_by_samples_unfitted(data, options))
}

/// [`plot_by_samples`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn plot_by_samples_unfitted(data: &Data, options: &Options) -> Figure {
    let line_width = options.line_width.clamp(0.1, 10.0);
    let sampled: Vec<&Sample> = data.samples.iter().filter(|s| s.total > 0).collect();
    let smallest = sampled.iter().map(|s| s.total).min().unwrap_or(0);

    struct Curve {
        group: usize,
        /// Expected features in 0, 1, 2, ... of the group's samples.
        richness: Vec<f64>,
        observed: usize,
        chao2: f64,
    }
    let curves: Vec<Curve> = (0..data.groups.len())
        .filter_map(|group| {
            let members: Vec<&&Sample> = sampled.iter().filter(|s| s.group == group).collect();
            members.first()?;
            // Only the features some member has: one that none has is
            // never found, whichever samples are chosen.
            let mut features: Vec<u32> = members
                .iter()
                .flat_map(|s| s.features.iter().copied())
                .collect();
            features.sort_unstable();
            features.dedup();
            let mut row = vec![u32::MAX; features.last().map_or(0, |&f| f as usize + 1)];
            for (index, &feature) in features.iter().enumerate() {
                row[feature as usize] = index as u32;
            }
            let mut absent = vec![vec![1.0; members.len()]; features.len()];
            let mut incidence = vec![0usize; features.len()];
            for (column, sample) in members.iter().enumerate() {
                let depth = if options.truncate_to_smallest && data.counted {
                    smallest
                } else {
                    sample.total
                };
                for (&feature, &count) in sample.features.iter().zip(&sample.counts) {
                    let index = row[feature as usize] as usize;
                    absent[index][column] = absence_probability(count, sample.total, depth);
                    incidence[index] += usize::from(count > 0);
                }
            }
            Some(Curve {
                group,
                richness: accumulation(&absent, members.len()),
                observed: incidence.iter().filter(|&&n| n > 0).count(),
                chao2: chao2(&incidence, members.len()),
            })
        })
        .collect();
    let most_samples = curves
        .iter()
        .map(|c| c.richness.len() - 1)
        .max()
        .unwrap_or(0);
    if most_samples < 2 {
        return Figure::message(
            "Curves by number of samples need a group with at least two samples",
        );
    }
    let mut highest = curves
        .iter()
        .flat_map(|c| c.richness.iter().copied())
        .fold(1.0, f64::max);
    if options.show_chao1 {
        highest = curves.iter().map(|c| c.chao2).fold(highest, f64::max);
    }
    let y_ticks = Ticks::covering(0.0, highest);

    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.2 * INCH;
    let label_width = if options.label_samples {
        6.0 + data
            .groups
            .iter()
            .enumerate()
            .map(|(g, _)| {
                text::width(
                    &data.group_name(g, options.show_group_sizes),
                    options.label_font_size,
                )
            })
            .fold(0.0, f64::max)
    } else {
        0.0
    };
    let frame = Frame {
        left: padding + y_axis_width(&y_ticks, true),
        top: padding,
        right: figure.width - padding - label_width,
        bottom: figure.height - padding - crate::axes::x_axis_room(),
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for the rarefaction curves");
    }
    // Whole numbers of samples along the bottom, about ten of them at most.
    let x = LinearScale::new(0.0, most_samples as f64, frame.left, frame.right);
    let y = frame.y_scale(y_ticks.min, y_ticks.max);
    let step = most_samples.div_ceil(10).max(1);
    let x_ticks: Vec<(f64, String)> = (0..=most_samples)
        .step_by(step)
        .map(|k| (x.map(k as f64), k.to_string()))
        .collect();

    let mut ends = Vec::new();
    for curve in &curves {
        let color = data.group_color(curve.group);
        let name = &data.groups[curve.group];
        let samples = curve.richness.len() - 1;
        let points: Vec<(f64, f64)> = curve
            .richness
            .iter()
            .enumerate()
            .map(|(k, &richness)| (x.map(k as f64), y.map(richness)))
            .collect();
        figure.line(&points, Stroke::solid(color, line_width));
        if options.show_chao1 {
            let level = y.map(curve.chao2);
            let end = points.last().map_or(frame.right, |p| p.0);
            figure.line(
                &[(frame.left, level), (end, level)],
                Stroke::dashed(color, 0.75, 4.0, 3.0),
            );
        }
        // A mark at each number of samples, which is all the curve is.
        for (k, (&richness, &(px, py))) in curve.richness.iter().zip(&points).enumerate().skip(1) {
            figure.circle(
                px,
                py,
                2.5,
                Some(color),
                Some(Stroke::solid(Color::BLACK, 0.5)),
            );
            figure.region(
                px - 4.0,
                py - 4.0,
                8.0,
                8.0,
                name,
                format!(
                    "{name}\n\n{k} of {samples} samples: {richness:.1} features expected\n\
                     Features observed in all {samples}: {}\nChao2 estimate: {:.1}",
                    curve.observed, curve.chao2
                ),
            );
        }
        if let (true, Some(&(px, py))) = (options.label_samples, points.last()) {
            let name = data.group_name(curve.group, options.show_group_sizes);
            ends.push((px + 6.0, py, name));
        }
    }
    label_curve_ends(&mut figure, &frame, ends, options.label_font_size);

    x_axis(
        &mut figure,
        &frame,
        &x_ticks,
        Some("Number of samples"),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&y_ticks, &y),
        Some(&data.features_label()),
        AXES_COLOR,
    );
    let entries: Vec<(String, Color)> = curves
        .iter()
        .map(|c| {
            (
                data.group_name(c.group, options.show_group_sizes),
                data.group_color(c.group),
            )
        })
        .collect();
    legend(&mut figure, &frame, &entries, options.legend);
    figure
}

/// Curves of expected features against the number of sequences read.
fn plot_by_sequences(data: &Data, options: &Options) -> Figure {
    crate::axes::fitted(|| plot_by_sequences_unfitted(data, options))
}

/// [`plot_by_sequences`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn plot_by_sequences_unfitted(data: &Data, options: &Options) -> Figure {
    let line_width = options.line_width.clamp(0.1, 10.0);
    let sampled: Vec<&Sample> = data.samples.iter().filter(|s| s.total > 0).collect();
    if sampled.is_empty() {
        return Figure::message("No sample has any sequences to rarefy");
    }
    let smallest = sampled.iter().map(|s| s.total).min().unwrap_or(0);
    let end_of = |sample: &Sample| {
        if options.truncate_to_smallest {
            smallest
        } else {
            sample.total
        }
    };

    // Each curve, and the estimate of where it would level off.
    struct Curve<'a> {
        sample: &'a Sample,
        depths: Vec<u64>,
        richness: Vec<f64>,
        /// Some of the depths, with the expected features and their
        /// standard error there, if the band is drawn.
        band: Vec<(u64, f64, f64)>,
        observed: usize,
        chao1: f64,
    }
    let curves: Vec<Curve<'_>> = sampled
        .iter()
        .map(|&sample| {
            let depths = if options.log_depth {
                log_depths(end_of(sample), options.points)
            } else {
                depths(end_of(sample), options.points)
            };
            let richness = expected_richness(&sample.counts, sample.total, &depths);
            let band = if options.show_band {
                let step = depths.len().div_ceil(BAND_POINTS).max(1);
                let mut at: Vec<usize> = (0..depths.len()).step_by(step).collect();
                if at.last() != Some(&(depths.len() - 1)) {
                    at.push(depths.len() - 1);
                }
                let chosen: Vec<u64> = at.iter().map(|&i| depths[i]).collect();
                let errors = richness_standard_error(&sample.counts, sample.total, &chosen);
                at.iter()
                    .zip(errors)
                    .map(|(&i, error)| (depths[i], richness[i], error))
                    .collect()
            } else {
                Vec::new()
            };
            Curve {
                richness,
                band,
                depths,
                observed: sample.counts.iter().filter(|&&c| c > 0).count(),
                chao1: chao1(&sample.counts),
                sample,
            }
        })
        .collect();

    let deepest = curves
        .iter()
        .filter_map(|c| c.depths.last().copied())
        .max()
        .unwrap_or(1)
        .max(1);
    let mut highest = curves
        .iter()
        .flat_map(|c| c.richness.iter().copied())
        .fold(1.0, f64::max);
    if options.show_chao1 {
        highest = curves.iter().map(|c| c.chao1).fold(highest, f64::max);
    }
    highest = curves
        .iter()
        .flat_map(|c| c.band.iter().map(|&(_, richness, error)| richness + error))
        .fold(highest, f64::max);
    // The axis of the number of sequences: from zero, or logarithmic from
    // one sequence.
    let x_axis_values = options
        .log_depth
        .then(|| ValueAxis::new([1.0, deepest as f64], true))
        .flatten()
        .unwrap_or_else(|| ValueAxis::from_ticks(&Ticks::covering(0.0, deepest as f64)));
    let y_ticks = Ticks::covering(0.0, highest);

    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.2 * INCH;
    let label_width = if options.label_samples {
        6.0 + curves
            .iter()
            .map(|c| text::width(&c.sample.name, options.label_font_size))
            .fold(0.0, f64::max)
    } else {
        0.0
    };
    let frame = Frame {
        left: padding + y_axis_width(&y_ticks, true),
        top: padding,
        right: figure.width - padding - label_width,
        bottom: figure.height - padding - crate::axes::x_axis_room(),
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for the rarefaction curves");
    }
    let (x_scale, y) = (
        frame.x_scale(x_axis_values.min, x_axis_values.max),
        frame.y_scale(y_ticks.min, y_ticks.max),
    );
    let x = |depth: f64| x_scale.map(x_axis_values.coord(depth));

    // The depth chosen, behind the curves.
    if let Some(depth) = options
        .depth_line
        .filter(|&d| d.is_finite() && d > 0.0 && x_axis_values.contains(d))
    {
        let px = x(depth);
        figure.line(
            &[(px, frame.top), (px, frame.bottom)],
            Stroke::dashed(Color::rgb(90, 90, 90), 0.75, 4.0, 3.0),
        );
        // Named beside the top of the line, on the side with more room.
        let name = grouped(depth.round() as u64);
        let on_left = px + 4.0 + text::width(&name, options.label_font_size) > frame.right;
        figure.text(
            if on_left { px - 4.0 } else { px + 4.0 },
            frame.top + 2.0,
            name,
            TextStyle::new(options.label_font_size)
                .color(Color::rgb(90, 90, 90))
                .align(
                    if on_left { HAlign::Right } else { HAlign::Left },
                    VAlign::Top,
                ),
        );
    }
    // One standard error either side of each curve, beneath all of them.
    for curve in curves.iter().filter(|c| c.band.len() > 1) {
        let upper = curve
            .band
            .iter()
            .map(|&(depth, richness, error)| (x(depth as f64), y.map(richness + error)));
        let lower =
            curve.band.iter().rev().map(|&(depth, richness, error)| {
                (x(depth as f64), y.map((richness - error).max(0.0)))
            });
        // An area, which is triangulated: the band is not star-shaped about
        // its centre, as the screen painter's fill of a polygon assumes.
        figure.area(
            vec![upper.chain(lower).collect()],
            data.group_color(curve.sample.group).with_opacity(0.2),
        );
    }

    for curve in &curves {
        let color = data.group_color(curve.sample.group);
        let points: Vec<(f64, f64)> = curve
            .depths
            .iter()
            .zip(&curve.richness)
            .map(|(&depth, &richness)| (x(depth as f64), y.map(richness)))
            .collect();
        figure.line(&points, Stroke::solid(color, line_width));
        if options.show_chao1 {
            let level = y.map(curve.chao1);
            let end = points.last().map_or(frame.right, |p| p.0);
            figure.line(
                &[(frame.left, level), (end, level)],
                Stroke::dashed(color, 0.75, 4.0, 3.0),
            );
        }
        // Pointing anywhere along a curve says which sample it is.
        let group = data
            .groups
            .get(curve.sample.group)
            .map(String::as_str)
            .unwrap_or("");
        let heading = if group == curve.sample.name {
            group.to_string()
        } else {
            format!("{}\n{group}", curve.sample.name)
        };
        let about = format!(
            "{heading}\n\nSequences: {}\nFeatures observed: {}\nChao1 estimate: {:.1}",
            grouped(curve.sample.total),
            curve.observed,
            curve.chao1
        );
        let first = figure.regions.len();
        for ((&depth, &richness), &(px, py)) in
            curve.depths.iter().zip(&curve.richness).zip(&points)
        {
            figure.sample_region(
                px - 3.0,
                py - 3.0,
                6.0,
                6.0,
                &curve.sample.name,
                format!(
                    "{about}\n\nAt {} sequences: {richness:.1} features expected",
                    grouped(depth)
                ),
            );
        }
        // A sample selected elsewhere is marked at the end of its curve.
        let last = figure.regions.len().saturating_sub(1).max(first);
        for region in &mut figure.regions[first..last] {
            region.mark = crate::figure::Mark::None;
        }
    }

    if options.label_samples {
        let ends = curves
            .iter()
            .filter_map(|curve| {
                let depth = *curve.depths.last()?;
                let richness = *curve.richness.last()?;
                Some((
                    x(depth as f64) + 4.0,
                    y.map(richness),
                    curve.sample.name.clone(),
                ))
            })
            .collect();
        label_curve_ends(&mut figure, &frame, ends, options.label_font_size);
    }

    x_axis(
        &mut figure,
        &frame,
        &x_axis_values.scaled(&x_scale),
        Some(&crate::axes::scale_label(
            "Number of sequences",
            x_axis_values.log,
        )),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&y_ticks, &y),
        Some(&data.features_label()),
        AXES_COLOR,
    );
    let entries: Vec<(String, Color)> = data
        .groups
        .iter()
        .enumerate()
        .map(|(i, _)| {
            (
                data.group_name(i, options.show_group_sizes),
                data.group_color(i),
            )
        })
        .collect();
    legend(&mut figure, &frame, &entries, options.legend);
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::{ItemKind, Shape};

    fn data() -> Data {
        let spf = "Phylum\tGenus\tA1\tA2\tB1\n\
            P1\ta\t50\t5\t10\n\
            P1\tb\t30\t5\t10\n\
            P1\tunclassified\t40\t0\t10\n\
            P2\tc\t15\t5\t0\n\
            P2\td\t4\t0\t0\n\
            P2\te\t1\t0\t0\n";
        let tree = ProfileTree::read(spf).unwrap();
        let profile = tree
            .profile(
                &["A1", "A2", "B1"],
                None,
                "Genus",
                Unclassified::ProportionsOnly,
            )
            .unwrap();
        Data::from_profile(&profile, vec![0, 0, 1], vec!["A".into(), "B".into()]).unwrap()
    }

    fn curves(figure: &Figure) -> Vec<&Vec<(f64, f64)>> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { points, .. } if points.len() > 2 => Some(points),
                _ => None,
            })
            .collect()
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
    fn unclassified_sequences_are_drawn_but_not_counted() {
        let data = data();
        let a1 = &data.samples[0];
        // Five classified genera; the unclassified 40 sequences are part of
        // the sample only.
        assert_eq!(a1.counts, [50, 30, 15, 4, 1]);
        assert_eq!(a1.total, 140);
        assert_eq!(data.samples[2].total, 30);
    }

    /// A profile of fractional values cannot be rarefied, but says which
    /// features each sample has, which is all the curves of groups by
    /// number of samples need.
    #[test]
    fn fractional_profiles_give_only_curves_by_number_of_samples() {
        let spf = "F\tA1\tA2\tA3\tB1\n\
            v\t0.5\t0.25\t0\t1.5\n\
            w\t0.25\t0\t0\t0\n\
            x\t0.25\t0.5\t1\t0\n\
            y\t0\t0.25\t0\t0\n";
        let tree = ProfileTree::read(spf).unwrap();
        let names = ["A1", "A2", "A3", "B1"].map(String::from);
        let fractions = Data::from_tree(
            &tree,
            &names,
            "F",
            Unclassified::Retain,
            vec![0, 0, 0, 1],
            vec!["A".into(), "B".into()],
        )
        .unwrap();
        assert!(!fractions.counted);
        // Each feature a sample has, once.
        assert_eq!(fractions.samples[0].features, [0, 1, 2]);
        assert_eq!(fractions.samples[0].counts, [1, 1, 1]);
        assert_eq!(fractions.samples[2].features, [2]);

        // Against sequences: refused, naming the curves that can be drawn.
        for curves in [Curves::Samples, Curves::GroupsPooled] {
            let options = Options {
                curves,
                ..Options::default()
            };
            assert_eq!(fractions.refusal(&options), Some(NOT_COUNTS_BUT_SAMPLES));
            assert_eq!(texts(&plot(&fractions, &options)), [NOT_COUNTS_BUT_SAMPLES]);
        }
        // By number of samples: the same curve as from counts of the same
        // features, whatever the counts are.
        let by_samples = Options {
            curves: Curves::GroupsAccumulated,
            ..Options::default()
        };
        assert_eq!(fractions.refusal(&by_samples), None);
        let counts = "F\tA1\tA2\tA3\tB1\n\
            v\t50\t2\t0\t7\n\
            w\t1\t0\t0\t0\n\
            x\t9\t300\t4\t0\n\
            y\t0\t12\t0\t0\n";
        let counted = Data::from_tree(
            &ProfileTree::read(counts).unwrap(),
            &names,
            "F",
            Unclassified::Retain,
            vec![0, 0, 0, 1],
            vec!["A".into(), "B".into()],
        )
        .unwrap();
        assert!(counted.counted);
        let (drawn, wanted) = (plot(&fractions, &by_samples), plot(&counted, &by_samples));
        assert_eq!(drawn, wanted);
        // A has v, w, x and y among three samples: 3, 3 and 1 of them, so
        // one sample shows 7 / 3 on average.
        let first = &drawn
            .regions
            .iter()
            .find(|r| r.item == "A")
            .unwrap()
            .tooltip;
        assert!(
            first.contains("1 of 3 samples: 2.3 features expected"),
            "{first}"
        );
        assert!(texts(&drawn).contains(&"Expected features (F)".to_string()));
        // Rarefying the samples to the smallest first needs their counts:
        // without them the setting changes nothing, and with them it
        // lowers the curve.
        let even = Options {
            truncate_to_smallest: true,
            ..by_samples.clone()
        };
        assert_eq!(fractions.refusal(&even), None);
        assert_eq!(plot(&fractions, &even), drawn);
        assert_ne!(plot(&counted, &even), wanted);

        // Two samples, each its own group: no such curve to point to.
        let pair = Data::from_tree(
            &tree,
            &names[..2],
            "F",
            Unclassified::Retain,
            vec![0, 1],
            vec!["A1".into(), "A2".into()],
        )
        .unwrap();
        assert_eq!(pair.refusal(&Options::default()), Some(NOT_COUNTS));

        // A negative value is neither a count nor a presence.
        let negative = ProfileTree::read("F\tS1\tS2\nx\t-1.5\t2\ny\t3\t4\n");
        if let Ok(tree) = negative {
            let profile = tree
                .profile(&["S1", "S2"], None, "F", Unclassified::Retain)
                .unwrap();
            assert_eq!(
                Data::from_profile(&profile, vec![0, 0], vec!["S".into()]),
                Err(NOT_COUNTS)
            );
        }
    }

    #[test]
    fn one_rising_curve_per_sample() {
        let figure = plot(&data(), &Options::default());
        let curves = curves(&figure);
        assert_eq!(curves.len(), 3);
        for curve in &curves {
            // Left to right, and never downwards (y grows down the page).
            assert!(curve
                .windows(2)
                .all(|p| p[0].0 < p[1].0 && p[0].1 >= p[1].1 - 1e-9));
        }
        // Each ends at its own depth: the deepest sample furthest right.
        let end = |i: usize| curves[i].last().unwrap().0;
        assert!(end(0) > end(2) && end(2) > end(1));
        let texts = texts(&figure);
        for expected in [
            "A1",
            "A2",
            "B1",
            "A",
            "B",
            "Number of sequences",
            "Expected features",
        ] {
            assert!(texts.iter().any(|t| t == expected), "missing {expected}");
        }
        // The tooltip of a curve's last point reports the whole sample.
        let last = figure.regions.iter().rfind(|r| r.item == "A1").unwrap();
        assert!(last.tooltip.contains("Sequences: 140"), "{}", last.tooltip);
        assert!(last.tooltip.contains("Features observed: 5"));
        assert!(last
            .tooltip
            .contains("At 140 sequences: 5.0 features expected"));
        // A sample selected elsewhere is marked once, at the curve's end.
        let regions: Vec<_> = figure.regions.iter().filter(|r| r.item == "A1").collect();
        assert!(regions.len() > 1);
        let marked: Vec<_> = regions
            .iter()
            .filter(|r| r.mark != crate::figure::Mark::None)
            .collect();
        assert_eq!(marked.len(), 1);
        assert_eq!(*marked[0], last);
    }

    #[test]
    fn options_change_what_is_drawn() {
        // Truncated, every curve ends at the smallest sample's depth.
        let truncated = plot(
            &data(),
            &Options {
                truncate_to_smallest: true,
                ..Options::default()
            },
        );
        let ends: Vec<f64> = curves(&truncated)
            .iter()
            .map(|c| c.last().unwrap().0)
            .collect();
        assert!(ends.iter().all(|end| (end - ends[0]).abs() < 1e-9));

        // Chao1 adds a dashed line per sample; labels can be left out.
        let dashed = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Line { stroke, points } if stroke.dash.is_some() && points.len() == 2))
                .count()
        };
        let plain = plot(&data(), &Options::default());
        let with_chao = plot(
            &data(),
            &Options {
                show_chao1: true,
                label_samples: false,
                legend: LegendPosition::None,
                ..Options::default()
            },
        );
        assert_eq!(dashed(&with_chao) - dashed(&plain), 3);
        assert!(!texts(&with_chao).contains(&"A1".to_string()));
        assert!(!texts(&with_chao).contains(&"A".to_string()));

        // Few sequences: a point at every depth; many: the number asked for.
        assert_eq!(depths(5, 100), [0, 1, 2, 3, 4, 5]);
        let many = depths(1_000_000, 50);
        assert_eq!(many.len(), 50);
        assert_eq!((many[0], many[49]), (0, 1_000_000));
        assert_eq!(grouped(1234567), "1,234,567");
        assert_eq!(grouped(999), "999");
    }

    #[test]
    fn line_width_logarithmic_depths_band_and_chosen_depth() {
        let plain = plot(&data(), &Options::default());
        let widths = |figure: &Figure| -> Vec<f64> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Line { points, stroke } if points.len() > 2 => Some(stroke.width),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(widths(&plain), [1.25; 3]);
        let thick = plot(
            &data(),
            &Options {
                line_width: 3.0,
                ..Options::default()
            },
        );
        assert_eq!(widths(&thick), [3.0; 3]);

        // A logarithmic axis starts at one sequence, at powers of ten, and
        // gives the first sequences of a curve most of its width.
        assert_eq!(log_depths(1000, 4), [1, 10, 100, 1000]);
        assert_eq!(log_depths(1, 10), [1]);
        assert_eq!(log_depths(0, 10), Vec::<u64>::new());
        assert_eq!(log_depths(5, 50), [1, 2, 3, 4, 5]);
        let log = plot(
            &data(),
            &Options {
                log_depth: true,
                ..Options::default()
            },
        );
        let log_texts = texts(&log);
        assert!(log_texts.contains(&"Number of sequences (log scale)".to_string()));
        assert!(log_texts.contains(&"1".to_string()) && log_texts.contains(&"100".to_string()));
        assert_eq!(curves(&log).len(), 3);
        // Ten of the 140 sequences of A1 lie halfway along its curve
        // rather than at its start.
        let (first, last) = (curves(&log)[0][0].0, curves(&log)[0].last().unwrap().0);
        let ten = log
            .regions
            .iter()
            .find(|r| r.item == "A1" && r.tooltip.contains("At 10 sequences"))
            .map(|r| r.x + 3.0)
            .expect("a point at ten sequences");
        let along = (ten - first) / (last - first);
        assert!((along - 10f64.ln() / 140f64.ln()).abs() < 0.01, "{along}");

        // The band of each curve: shaded, in the color of its group, and
        // around the curve.
        let bands = |figure: &Figure| -> Vec<Vec<(f64, f64)>> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Area { rings, fill, .. } if fill.a < 255 => Some(rings[0].clone()),
                    _ => None,
                })
                .collect()
        };
        assert!(bands(&plain).is_empty());
        let banded = plot(
            &data(),
            &Options {
                show_band: true,
                ..Options::default()
            },
        );
        let drawn = bands(&banded);
        assert_eq!(drawn.len(), 3);
        // Halfway along the first curve the band is one standard error
        // above and below it, and it closes at the end, where every
        // sequence is drawn.
        let a1 = &data().samples[0];
        let error = richness_standard_error(&a1.counts, a1.total, &[70])[0];
        let expected = expected_richness(&a1.counts, a1.total, &[70])[0];
        assert!(error > 0.3 && error < expected);
        let half = drawn[0].len() / 2;
        let (top_edge, bottom_edge) = (&drawn[0][..half], &drawn[0][half..]);
        let widest = top_edge
            .iter()
            .zip(bottom_edge.iter().rev())
            .map(|(up, down)| {
                assert!((up.0 - down.0).abs() < 1e-9 && down.1 >= up.1);
                down.1 - up.1
            })
            .fold(0.0, f64::max);
        assert!(widest > 0.0);
        let end = (top_edge.last().unwrap(), bottom_edge.first().unwrap());
        assert!((end.0 .1 - end.1 .1).abs() < 1e-9);
        // The band is triangulated, so the screen fills exactly its area
        // (a fan from its centre covered parts twice and parts outside).
        let shoelace = |p: &[(f64, f64)]| {
            (0..p.len())
                .map(|i| {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    a.0 * b.1 - b.0 * a.1
                })
                .sum::<f64>()
                .abs()
                / 2.0
        };
        for shape in &banded.shapes {
            if let Shape::Area {
                rings, triangles, ..
            } = shape
            {
                let points = &rings[0];
                let covered: f64 = triangles
                    .chunks(3)
                    .map(|t| {
                        shoelace(&[
                            points[t[0] as usize],
                            points[t[1] as usize],
                            points[t[2] as usize],
                        ])
                    })
                    .sum();
                let area = shoelace(points);
                assert!(
                    (covered - area).abs() <= 1e-6 * area.max(1.0),
                    "{covered} {area}"
                );
            }
        }

        // A line at the depth chosen, named with it; none beyond the axis.
        let dashed = |figure: &Figure| -> Vec<Vec<(f64, f64)>> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Line { points, stroke }
                        if stroke.dash.is_some()
                            && points.len() == 2
                            && points[0].0 == points[1].0 =>
                    {
                        Some(points.clone())
                    }
                    _ => None,
                })
                .collect()
        };
        assert!(dashed(&plain).is_empty());
        let marked = plot(
            &data(),
            &Options {
                depth_line: Some(15.0),
                ..Options::default()
            },
        );
        let lines = dashed(&marked);
        assert_eq!(lines.len(), 1);
        // At the end of the shallowest sample's curve (15 sequences).
        let a2_end = curves(&marked)[1].last().unwrap().0;
        assert!((lines[0][0].0 - a2_end).abs() < 1e-6);
        assert!(texts(&marked).contains(&"15".to_string()));
        let beyond = plot(
            &data(),
            &Options {
                depth_line: Some(1e9),
                ..Options::default()
            },
        );
        assert!(dashed(&beyond).is_empty());
    }

    #[test]
    fn labels_do_not_overlap_and_empty_data_says_so() {
        // Curves ending at almost the same height.
        let sample = |name: &str, extra: u64| Sample {
            name: name.to_string(),
            group: 0,
            counts: vec![20, 20, 20 + extra],
            features: vec![0, 1, 2],
            total: 60 + extra,
        };
        let close_together = Data {
            samples: vec![sample("one", 0), sample("two", 1), sample("three", 2)],
            groups: vec!["G".into()],
            group_colors: Vec::new(),
            profile_level: String::new(),
            counted: true,
        };
        let figure = plot(&close_together, &Options::default());
        let mut heights: Vec<f64> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, y, .. } if ["one", "two", "three"].contains(&text.as_str()) => {
                    Some(*y)
                }
                _ => None,
            })
            .collect();
        heights.sort_by(f64::total_cmp);
        assert_eq!(heights.len(), 3);
        assert!(heights.windows(2).all(|p| p[1] - p[0] >= NOTE_SIZE));
        // Named in black, not in the color of the sample's group.
        assert!(figure.shapes.iter().all(|s| match s {
            Shape::Text { text, style, .. } if ["one", "two", "three"].contains(&text.as_str()) =>
                style.color == Color::BLACK,
            _ => true,
        }));

        let empty = Data {
            samples: vec![Sample {
                name: "x".into(),
                group: 0,
                counts: Vec::new(),
                features: Vec::new(),
                total: 0,
            }],
            groups: vec!["G".into()],
            group_colors: Vec::new(),
            profile_level: String::new(),
            counted: true,
        };
        assert!(texts(&plot(&empty, &Options::default()))[0].contains("No sample"));
    }

    #[test]
    fn groups_pooled_by_sequences() {
        let pooled = data().pooled();
        assert_eq!(pooled.samples.len(), 2);
        let a = &pooled.samples[0];
        assert_eq!((a.name.as_str(), a.group), ("A", 0));
        // A1 and A2 added up; the unclassified sequences only in the total.
        assert_eq!(a.counts, [55, 35, 20, 4, 1]);
        assert_eq!(a.total, 140 + 15);
        assert_eq!(pooled.samples[1].total, 30);

        let figure = plot(
            &data(),
            &Options {
                curves: Curves::GroupsPooled,
                ..Options::default()
            },
        );
        assert_eq!(curves(&figure).len(), 2);
        let last = figure.regions.iter().rfind(|r| r.item == "A").unwrap();
        assert!(
            last.tooltip.starts_with("A\n\nSequences: 155"),
            "{}",
            last.tooltip
        );
        assert!(last.tooltip.contains("Features observed: 5"));
        // A group's samples pooled are not a sample.
        assert!(figure.regions.iter().all(|r| r.kind == ItemKind::Feature));
        // A sample's curve is the sample's, by name.
        let samples = plot(&data(), &Options::default());
        assert!(!samples.regions.is_empty());
        for region in &samples.regions {
            assert_eq!(region.kind, ItemKind::Sample);
            assert!(data().samples.iter().any(|s| s.name == region.item));
        }
    }

    #[test]
    fn groups_accumulated_by_samples() {
        let options = Options {
            curves: Curves::GroupsAccumulated,
            show_chao1: true,
            ..Options::default()
        };
        let figure = plot(&data(), &options);
        // Group A has two samples: genera a, b and c are in both, d and e
        // in one. One sample shows (5 + 3) / 2 of them on average, two all.
        let tooltip = |k: usize| {
            figure
                .regions
                .iter()
                .filter(|r| r.item == "A")
                .nth(k - 1)
                .unwrap()
                .tooltip
                .clone()
        };
        assert!(
            tooltip(1).contains("1 of 2 samples: 4.0 features expected"),
            "{}",
            tooltip(1)
        );
        assert!(tooltip(2).contains("2 of 2 samples: 5.0 features expected"));
        assert!(tooltip(2).contains("Features observed in all 2: 5"));
        // Chao2: 5 + (1 / 2) * 2 * 1 / (2 * 4).
        assert!(tooltip(2).contains("Chao2 estimate: 5.1"), "{}", tooltip(2));
        // A group's curve is not a sample's.
        assert!(figure.regions.iter().all(|r| r.kind == ItemKind::Feature));
        // A mark for every number of samples of every group: 2 for A, 1 for B.
        let marks = figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Circle { .. }))
            .count();
        assert_eq!(marks, 3);
        let texts = texts(&figure);
        assert!(texts.contains(&"Number of samples".to_string()));
        assert!(texts.contains(&"A".to_string()) && texts.contains(&"B".to_string()));

        // Rarefied to the smallest sample first (15 sequences in A2), the
        // deep sample A1 is no longer sure to show its rare genera.
        let even = plot(
            &data(),
            &Options {
                truncate_to_smallest: true,
                ..options.clone()
            },
        );
        let expected = |figure: &Figure| -> f64 {
            let region = figure
                .regions
                .iter()
                .filter(|r| r.item == "A")
                .nth(1)
                .unwrap();
            let text = &region.tooltip;
            let start = text.find("samples: ").unwrap() + "samples: ".len();
            text[start..].split(' ').next().unwrap().parse().unwrap()
        };
        assert!(expected(&even) < expected(&figure));

        // No group with two samples: nothing to accumulate.
        let mut single = data();
        single.samples.remove(1);
        assert!(self::texts(&plot(&single, &options))[0].contains("at least two samples"));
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
        assert!(plain.contains(&"A".to_string()) && !plain.contains(&"A (2)".to_string()));
        let sized = written(true);
        assert!(sized.contains(&"A (2)".to_string()), "{sized:?}");
        assert!(sized.contains(&"B (1)".to_string()), "{sized:?}");
    }
}
