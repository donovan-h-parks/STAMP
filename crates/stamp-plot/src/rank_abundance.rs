//! Rank-abundance curves: each sample's features from the most abundant to
//! the least, against their proportion of the sample. Either axis is
//! linear or logarithmic (base 2 or 10): proportions on a logarithmic
//! scale as the plot starts, and ranks too for communities with a long
//! tail of rare features. A steep curve is a community dominated by a few
//! features; a flat one is even.

use crate::axes::{
    fonts, legend, line_height, scaled_ticks, x_axis, y_axis, y_axis_width, Frame, LabelRotation,
    LegendPosition, AXES_COLOR, INCH, TICK_PAD,
};
use crate::axis::{LinearScale, Ticks};
use crate::composition;
use crate::figure::{Color, Figure, Stroke};
use crate::text;

/// What each curve stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Curves {
    Samples,
    /// The mean proportions of each group's samples.
    Groups,
    /// The median proportions of each group's samples: of every sample of
    /// the group, so a feature that fewer than half of them have has a
    /// median of zero and is not on the group's curve.
    GroupMedians,
}

impl Curves {
    /// Whether a curve stands for a group rather than a sample.
    pub fn of_groups(self) -> bool {
        self != Curves::Samples
    }
}

/// How the values of an axis are spaced along it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AxisScale {
    Linear,
    /// Evenly spaced powers of two.
    Log2,
    /// Evenly spaced powers of ten.
    Log10,
}

impl AxisScale {
    pub const ALL: [AxisScale; 3] = [AxisScale::Linear, AxisScale::Log2, AxisScale::Log10];

    pub fn name(self) -> &'static str {
        match self {
            AxisScale::Linear => "Linear",
            AxisScale::Log2 => "Log2",
            AxisScale::Log10 => "Log10",
        }
    }

    /// The base of the logarithms of a logarithmic scale.
    fn base(self) -> Option<i32> {
        match self {
            AxisScale::Linear => None,
            AxisScale::Log2 => Some(2),
            AxisScale::Log10 => Some(10),
        }
    }

    /// Where `value` (above zero on a logarithmic scale) lies along the
    /// axis: the value, or its logarithm.
    fn place(self, value: f64) -> f64 {
        match self {
            AxisScale::Linear => value,
            AxisScale::Log2 => value.log2(),
            AxisScale::Log10 => value.log10(),
        }
    }

    /// An axis title, naming the scale when it is logarithmic.
    fn title(self, label: &str) -> String {
        match self.base() {
            None => label.to_string(),
            Some(base) => format!("{label} (log{base} scale)"),
        }
    }
}

/// Appearance of the plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, from = "Read")]
pub struct Options {
    pub width: f64,
    pub height: f64,
    pub curves: Curves,
    /// The scale of the ranks.
    pub x_scale: AxisScale,
    /// The scale of the proportions.
    pub y_scale: AxisScale,
    pub line_width: f64,
    pub legend: LegendPosition,
    /// Write the number of samples of each group after its name in the
    /// legend, as in "Greenland (7)".
    pub show_group_sizes: bool,
    /// Samples whose curves are drawn last, above the others, in the order
    /// the curves otherwise have; the curve of a group's mean is drawn
    /// above the others if any of its samples is named. Not a setting:
    /// the window fills it with the samples selected.
    #[serde(skip)]
    pub on_top: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 5.0,
            curves: Curves::Samples,
            x_scale: AxisScale::Linear,
            y_scale: AxisScale::Log10,
            line_width: 1.5,
            legend: LegendPosition::Best,
            show_group_sizes: false,
            on_top: Vec::new(),
        }
    }
}

/// The options as they are read: those of [`Options`], and `log_scale`,
/// the switch between a linear and a log10 y-axis that settings saved
/// before the axes had scales of their own hold. It sets the y-axis
/// unless `y_scale` is given too.
#[derive(serde::Deserialize)]
#[serde(default)]
struct Read {
    width: f64,
    height: f64,
    curves: Curves,
    x_scale: AxisScale,
    #[serde(deserialize_with = "given")]
    y_scale: Option<AxisScale>,
    #[serde(deserialize_with = "given")]
    log_scale: Option<bool>,
    line_width: f64,
    legend: LegendPosition,
    show_group_sizes: bool,
}

/// A value that is there, read as it is written (`Log10`, not
/// `Some(Log10)`, which is how the format settings are saved in writes an
/// `Option`); one that is not there is `None` by the default of [`Read`].
fn given<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

impl Default for Read {
    fn default() -> Self {
        let options = Options::default();
        Read {
            width: options.width,
            height: options.height,
            curves: options.curves,
            x_scale: options.x_scale,
            y_scale: None,
            log_scale: None,
            line_width: options.line_width,
            legend: options.legend,
            show_group_sizes: options.show_group_sizes,
        }
    }
}

impl From<Read> for Options {
    fn from(read: Read) -> Options {
        let earlier = read.log_scale.map(|log| match log {
            true => AxisScale::Log10,
            false => AxisScale::Linear,
        });
        Options {
            width: read.width,
            height: read.height,
            curves: read.curves,
            x_scale: read.x_scale,
            y_scale: read
                .y_scale
                .or(earlier)
                .unwrap_or(Options::default().y_scale),
            line_width: read.line_width,
            legend: read.legend,
            show_group_sizes: read.show_group_sizes,
            on_top: Vec::new(),
        }
    }
}

/// The most ticks a logarithmic axis labels: every power of its base, or
/// every second, third... over a range of more powers than this.
const LOG_LABELS: i32 = 9;

/// An axis of the plot: its ends and its ticks, in what [`AxisScale::place`]
/// gives (the values, or their logarithms).
struct Axis {
    scale: AxisScale,
    min: f64,
    max: f64,
    ticks: AxisTicks,
}

enum AxisTicks {
    /// At round numbers.
    Linear(Ticks),
    /// At powers of the base: the power and the value written out.
    Log(Vec<(f64, String)>),
}

impl Axis {
    /// A linear axis with ticks at round numbers from `low` to `high`, or
    /// a logarithmic one at the powers of its base covering them (both
    /// above zero).
    fn covering(scale: AxisScale, low: f64, high: f64) -> Axis {
        let Some(base) = scale.base() else {
            let ticks = Ticks::covering(low, high);
            return Axis {
                scale,
                min: ticks.min,
                max: ticks.max,
                ticks: AxisTicks::Linear(ticks),
            };
        };
        // A value that is a power of the base is at its own tick, whatever
        // the last digit of its logarithm.
        let first = (scale.place(low) + 1e-9).floor() as i32;
        let last = ((scale.place(high) - 1e-9).ceil() as i32).max(first + 1);
        // Labels at every `step` powers, from the first to one that is
        // at or beyond the last.
        let step = (last - first + LOG_LABELS - 2) / (LOG_LABELS - 1);
        let last = first + step * ((last - first + step - 1) / step);
        let labels = (first..=last)
            .step_by(step as usize)
            .map(|k| (f64::from(k), power_label(base, k)))
            .collect();
        Axis {
            scale,
            min: f64::from(first),
            max: f64::from(last),
            ticks: AxisTicks::Log(labels),
        }
    }

    /// The axis of the ranks, from the first to the `longest`. Powers of
    /// ten are far apart for ranks (a hundred features would fill half of
    /// an axis that ran to the next power), so a log10 axis ends at the
    /// first of 1, 2 and 5 times a power of ten that holds every rank,
    /// with ticks at those steps too unless the powers are many.
    fn ranks(scale: AxisScale, longest: usize) -> Axis {
        let longest = longest.max(2) as f64;
        if scale != AxisScale::Log10 {
            return Axis::covering(scale, 1.0, longest);
        }
        let power = (longest.log10() + 1e-9).floor() as i32;
        let end = [1.0, 2.0, 5.0, 10.0]
            .map(|step| step * 10f64.powi(power))
            .into_iter()
            .find(|end| *end >= longest)
            .unwrap_or(longest);
        let mut labels = Vec::new();
        for k in 0..=power + 1 {
            for step in [1.0, 2.0, 5.0] {
                let value = step * 10f64.powi(k);
                if value <= end && (step == 1.0 || power < 3) {
                    labels.push((value.log10(), format!("{value:.0}")));
                }
            }
        }
        Axis {
            scale,
            min: 0.0,
            max: end.log10(),
            ticks: AxisTicks::Log(labels),
        }
    }

    /// Where `value` lies between the ends of the axis.
    fn place(&self, value: f64) -> f64 {
        self.scale.place(value)
    }

    /// The ticks as the axis draws them: where each is along `scale`, and
    /// its label.
    fn drawn(&self, scale: &LinearScale) -> Vec<(f64, String)> {
        match &self.ticks {
            AxisTicks::Linear(ticks) => scaled_ticks(ticks, scale),
            AxisTicks::Log(labels) => labels
                .iter()
                .map(|(power, label)| (scale.map(*power), label.clone()))
                .collect(),
        }
    }

    /// The width a y-axis of these ticks takes, with its title.
    fn width(&self) -> f64 {
        match &self.ticks {
            AxisTicks::Linear(ticks) => y_axis_width(ticks, true),
            // The values drawn (0.0001), not the powers the ticks hold
            // (-4).
            AxisTicks::Log(labels) => {
                let widest = labels
                    .iter()
                    .map(|(_, label)| text::width(label, fonts().tick))
                    .fold(0.0, f64::max);
                TICK_PAD + widest + 4.0 + line_height(fonts().axis_label)
            }
        }
    }
}

/// `base` to the power `k`, written out: 0.001, 1, 1000 for powers of ten;
/// 0.125, 1, 1024 for powers of two, the small ones to three significant
/// digits (0.0156 for 1/64), since each has a digit more than the last.
fn power_label(base: i32, k: i32) -> String {
    if base == 10 {
        return crate::axis::format_power(1.0, k);
    }
    let value = f64::from(base).powi(k);
    if k >= 0 {
        return if k <= 30 {
            format!("{value:.0}")
        } else {
            format!("{base}^{k}")
        };
    }
    // Three significant digits, without zeros at the end; the power
    // itself where that would be a long run of zeros.
    let decimals = (2 - value.log10().floor() as i32).clamp(0, 300) as usize;
    if decimals > 9 {
        return format!("{base}^\u{2212}{}", -i64::from(k));
    }
    let text = format!("{value:.decimals$}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn plot(data: &composition::Data, options: &Options) -> Figure {
    crate::axes::fitted(|| plot_unfitted(data, options))
}

/// [`plot`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn plot_unfitted(data: &composition::Data, options: &Options) -> Figure {
    let shown = match options.curves {
        Curves::Samples => data.clone(),
        Curves::Groups => data.by_group(),
        Curves::GroupMedians => data.by_group_median(),
    };
    // Every feature of the data (unclassified ones are among them or not
    // as the data was made) that each sample has, in the order of the
    // features, read row by row as the values are kept.
    let mut present = vec![Vec::new(); shown.samples.len()];
    for row in &shown.values {
        for (s, value) in row.nonzero() {
            if value.is_finite() && value > 0.0 {
                if let Some(values) = present.get_mut(s) {
                    values.push(value);
                }
            }
        }
    }
    // Each curve: its name, its group, and its proportions largest first.
    let mut curves: Vec<(String, usize, Vec<f64>)> = present
        .into_iter()
        .enumerate()
        .map(|(s, mut values)| {
            values.sort_by(|a, b| b.total_cmp(a));
            (
                shown.samples[s].clone(),
                shown.sample_groups.get(s).copied().unwrap_or(0),
                values,
            )
        })
        .filter(|(_, _, values)| !values.is_empty())
        .collect();
    if curves.is_empty() {
        return Figure::message("No features to show");
    }
    // The curves asked to be on top are drawn last, each set in the order
    // it had: a sample's by its name, a group's by any of its samples.
    if !options.on_top.is_empty() {
        let named = |sample: &String| options.on_top.contains(sample);
        let raised_groups: Vec<usize> = match options.curves {
            Curves::Samples => Vec::new(),
            Curves::Groups | Curves::GroupMedians => data
                .samples
                .iter()
                .zip(&data.sample_groups)
                .filter(|(sample, _)| named(sample))
                .map(|(_, &group)| group)
                .collect(),
        };
        curves.sort_by_key(|(name, group, _)| match options.curves {
            Curves::Samples => named(name),
            Curves::Groups | Curves::GroupMedians => raised_groups.contains(group),
        });
    }
    let longest = curves.iter().map(|c| c.2.len()).max().unwrap_or(1);
    let highest = curves.iter().map(|c| c.2[0]).fold(0.0, f64::max);
    let lowest = curves
        .iter()
        .filter_map(|c| c.2.last().copied())
        .fold(f64::INFINITY, f64::min);

    // Ranks from the first to the last; proportions from the smallest to
    // the largest on a logarithmic scale, which has no zero, and from zero
    // on a linear one.
    let x_axis_of = Axis::ranks(options.x_scale, longest);
    let y_axis_of = match options.y_scale {
        AxisScale::Linear => Axis::covering(AxisScale::Linear, 0.0, highest * 1.05),
        scale => Axis::covering(scale, lowest, highest),
    };
    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.2 * INCH;
    let frame = Frame {
        left: padding + y_axis_of.width() + 0.1 * INCH,
        top: padding,
        right: figure.width - padding,
        bottom: figure.height - padding - crate::axes::x_axis_room(),
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for rank-abundance curves");
    }
    let x = frame.x_scale(x_axis_of.min, x_axis_of.max);
    let y: LinearScale = frame.y_scale(y_axis_of.min, y_axis_of.max);
    for (name, group, values) in &curves {
        let color = shown.group_color(*group);
        let points: Vec<(f64, f64)> = values
            .iter()
            .enumerate()
            .map(|(rank, &value)| {
                (
                    x.map(x_axis_of.place((rank + 1) as f64)),
                    y.map(y_axis_of.place(value)),
                )
            })
            .collect();
        if points.len() == 1 {
            figure.circle(points[0].0, points[0].1, 2.0, Some(color), None);
        } else {
            figure.line(&points, Stroke::solid(color, options.line_width));
        }
        let (cx, cy) = points[0];
        let group_name = match options.curves {
            Curves::Samples => shown
                .groups
                .get(*group)
                .map(|g| format!("\nGroup: {g}"))
                .unwrap_or_default(),
            Curves::Groups | Curves::GroupMedians => String::new(),
        };
        // A median curve has the features that at least half of the
        // group's samples have: the others have a median of zero.
        let tooltip = match options.curves {
            Curves::GroupMedians => format!(
                "{name} (median of its samples)\n\nFeatures in at least half of its samples: \
                 {}\nHighest median: {:.3}%",
                values.len(),
                values[0]
            ),
            _ => format!(
                "{name}{group_name}\n\nFeatures present: {}\nMost abundant: {:.3}%",
                values.len(),
                values[0]
            ),
        };
        // A curve of a sample, or of a group's mean or median.
        if options.curves.of_groups() {
            figure.region(cx - 4.0, cy - 4.0, 8.0, 8.0, name, tooltip);
        } else {
            figure.sample_region(cx - 4.0, cy - 4.0, 8.0, 8.0, name, tooltip);
        }
    }

    x_axis(
        &mut figure,
        &frame,
        &x_axis_of.drawn(&x),
        Some(&options.x_scale.title("Rank")),
        LabelRotation::Horizontal,
        AXES_COLOR,
    );
    y_axis(
        &mut figure,
        &frame,
        &y_axis_of.drawn(&y),
        Some(&options.y_scale.title("Proportions (%)")),
        AXES_COLOR,
    );
    let mut used: Vec<usize> = curves.iter().map(|c| c.1).collect();
    used.sort_unstable();
    used.dedup();
    let entries: Vec<(String, Color)> = used
        .iter()
        .filter(|&&g| g < shown.groups.len())
        .map(|&g| {
            // The samples of the group, whether its curve is theirs or
            // that of their mean or median.
            (
                data.group_name(g, options.show_group_sizes),
                shown.group_color(g),
            )
        })
        .collect();
    legend(&mut figure, &frame, &entries, options.legend);
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;

    fn data() -> composition::Data {
        composition::Data {
            features: ["a", "b", "c"].map(String::from).to_vec(),
            samples: ["S1", "S2", "S3"].map(String::from).to_vec(),
            values: vec![
                vec![60.0, 10.0, 30.0],
                vec![30.0, 0.0, 30.0],
                vec![5.0, 80.0, 30.0],
            ]
            .into_iter()
            .map(stamp_core::Counts::from)
            .collect(),
            sample_groups: vec![0, 0, 1],
            groups: vec!["A".to_string(), "B".to_string()],
            group_colors: Vec::new(),
            sort_keys: Vec::new(),
            unclassified: Vec::new(),
            totals: Vec::new(),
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

    #[test]
    fn a_curve_for_every_sample_or_group() {
        let figure = plot(&data(), &Options::default());
        assert_eq!(figure.regions.len(), 3);
        // S2 has two of the three features.
        assert!(figure.regions[1].tooltip.contains("Features present: 2"));
        assert!(figure.regions[0].tooltip.contains("Group: A"));
        // A sample's curve is the sample's; a group's is not a sample's.
        assert_eq!(
            (figure.regions[1].item.as_str(), figure.regions[1].kind),
            ("S2", crate::figure::ItemKind::Sample)
        );
        let shown = texts(&figure);
        for label in [
            "Rank",
            "Proportions (%) (log10 scale)",
            "1",
            "10",
            "100",
            "A",
            "B",
        ] {
            assert!(shown.contains(&label.to_string()), "{label}: {shown:?}");
        }
        let groups = plot(
            &data(),
            &Options {
                curves: Curves::Groups,
                y_scale: AxisScale::Linear,
                ..Options::default()
            },
        );
        assert_eq!(groups.regions.len(), 2);
        assert!(groups
            .regions
            .iter()
            .all(|r| r.kind == crate::figure::ItemKind::Feature));
        assert!(groups.regions[0].tooltip.starts_with('A'));
        assert!(!texts(&groups).contains(&"100".to_string()) || !groups.regions.is_empty());
    }

    /// The labels of a logarithmic axis covering `low` to `high`.
    fn log_labels(scale: AxisScale, low: f64, high: f64) -> (f64, f64, Vec<String>) {
        let axis = Axis::covering(scale, low, high);
        let AxisTicks::Log(labels) = &axis.ticks else {
            panic!("a linear axis");
        };
        // Evenly spaced, from one end of the axis to the other.
        assert_eq!(labels[0].0, axis.min);
        assert_eq!(labels.last().unwrap().0, axis.max);
        let step = labels[1].0 - labels[0].0;
        assert!(labels.windows(2).all(|w| w[1].0 - w[0].0 == step));
        assert!(labels.len() <= LOG_LABELS as usize, "{labels:?}");
        (
            axis.min,
            axis.max,
            labels.iter().map(|(_, t)| t.clone()).collect(),
        )
    }

    #[test]
    fn log_ticks_cover_the_values() {
        let (min, max, names) = log_labels(AxisScale::Log10, 0.05, 60.0);
        assert_eq!((min, max), (-2.0, 2.0));
        assert_eq!(names, ["0.01", "0.1", "1", "10", "100"]);
        let (min, max, _) = log_labels(AxisScale::Log10, 10.0, 10.0);
        assert!(max > min);
        // A value that is a power of the base ends the axis, whichever way
        // its logarithm is rounded (log10 of 1000 is a hair under 3).
        let (min, max, names) = log_labels(AxisScale::Log10, 0.001, 1000.0);
        assert_eq!((min, max), (-3.0, 3.0));
        assert_eq!(names.len(), 7);
        // Powers of two, the small ones to three significant digits.
        let (min, max, names) = log_labels(AxisScale::Log2, 0.02, 60.0);
        assert_eq!((min, max), (-6.0, 6.0));
        assert_eq!(names, ["0.0156", "0.0625", "0.25", "1", "4", "16", "64"]);
        let (min, max, names) = log_labels(AxisScale::Log2, 1.0, 5.0);
        assert_eq!((min, max), (0.0, 3.0));
        assert_eq!(names, ["1", "2", "4", "8"]);
        // A long axis labels every second, third... power, and ends on a
        // label at or beyond the largest value.
        let (min, max, names) = log_labels(AxisScale::Log2, 1.0, 100_000.0);
        assert_eq!((min, max), (0.0, 18.0));
        assert_eq!(names.first().unwrap(), "1");
        assert_eq!(names.last().unwrap(), "262144");
        let (min, max, names) = log_labels(AxisScale::Log10, 1e-12, 100.0);
        assert_eq!((min, max), (-12.0, 2.0));
        assert_eq!(names.len(), 8);
        assert_eq!(power_label(2, -1), "0.5");
        assert_eq!(power_label(2, -10), "0.000977");
        assert_eq!(power_label(2, -40), "2^\u{2212}40");
        assert_eq!(power_label(2, 40), "2^40");
    }

    #[test]
    fn a_log10_axis_of_ranks_ends_near_the_last_rank() {
        let ranks = |longest: usize| {
            let axis = Axis::ranks(AxisScale::Log10, longest);
            let AxisTicks::Log(labels) = &axis.ticks else {
                panic!("a linear axis");
            };
            assert_eq!(axis.min, 0.0);
            // The last rank is on the axis, which ends on a tick.
            assert!(axis.max >= (longest as f64).log10() - 1e-12);
            assert!((labels.last().unwrap().0 - axis.max).abs() < 1e-12 || longest >= 1000);
            let names: Vec<String> = labels.iter().map(|(_, t)| t.clone()).collect();
            (10f64.powf(axis.max).round(), names.join(" "))
        };
        assert_eq!(ranks(1), (2.0, "1 2".to_string()));
        assert_eq!(ranks(3), (5.0, "1 2 5".to_string()));
        assert_eq!(ranks(12), (20.0, "1 2 5 10 20".to_string()));
        assert_eq!(ranks(100), (100.0, "1 2 5 10 20 50 100".to_string()));
        assert_eq!(
            ranks(537),
            (1000.0, "1 2 5 10 20 50 100 200 500 1000".to_string())
        );
        // Many powers: only they are labelled, and the axis still ends
        // just beyond the last rank.
        assert_eq!(ranks(1500), (2000.0, "1 10 100 1000".to_string()));
        assert_eq!(
            ranks(60_000),
            (100_000.0, "1 10 100 1000 10000 100000".to_string())
        );
        // The other scales end on a round number or a power of two.
        let log2 = Axis::ranks(AxisScale::Log2, 12);
        assert_eq!((log2.min, log2.max), (0.0, 4.0));
        let linear = Axis::ranks(AxisScale::Linear, 12);
        assert_eq!((linear.min, linear.max), (0.0, 12.0));
    }

    /// Where the curve of the first sample is drawn: its points.
    fn first_curve(figure: &Figure) -> Vec<(f64, f64)> {
        figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line { points, .. } if points.len() == 3 => Some(points.clone()),
                _ => None,
            })
            .expect("a curve of three features")
    }

    #[test]
    fn each_axis_has_a_scale_of_its_own() {
        // S1 has 60, 30 and 5 percent: ranks 1, 2 and 3.
        let spacing = |x_scale, y_scale| {
            let figure = plot(
                &data(),
                &Options {
                    x_scale,
                    y_scale,
                    ..Options::default()
                },
            );
            let points = first_curve(&figure);
            let x = (points[2].0 - points[1].0) / (points[1].0 - points[0].0);
            let y = (points[2].1 - points[1].1) / (points[1].1 - points[0].1);
            (x, y, texts(&figure))
        };
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} {b}");
        // Linear: ranks evenly spaced, and proportions by their difference.
        let (x, y, shown) = spacing(AxisScale::Linear, AxisScale::Linear);
        close(x, 1.0);
        close(y, 25.0 / 30.0);
        assert!(shown.contains(&"Rank".to_string()), "{shown:?}");
        assert!(shown.contains(&"Proportions (%)".to_string()), "{shown:?}");
        // Logarithmic, in either base: by their ratios, so the curve has
        // the same shape in base 2 and base 10; the ticks and the title
        // tell the two apart.
        let ranks = (3f64 / 2.0).ln() / 2f64.ln();
        let proportions = (30f64 / 5.0).ln() / (60f64 / 30.0).ln();
        for (scale, title, ticks, others) in [
            (AxisScale::Log2, "log2", ["1", "2", "4"], ["10", "100"]),
            // Three ranks on a log10 axis: to 5, by 1, 2 and 5.
            (AxisScale::Log10, "log10", ["1", "10", "100"], ["4", "8"]),
        ] {
            let (x, y, shown) = spacing(scale, scale);
            close(x, ranks);
            close(y, proportions);
            for label in [
                format!("Rank ({title} scale)"),
                format!("Proportions (%) ({title} scale)"),
            ] {
                assert!(shown.contains(&label), "{label}: {shown:?}");
            }
            for tick in ticks {
                assert!(shown.contains(&tick.to_string()), "{tick}: {shown:?}");
            }
            for tick in others {
                assert!(!shown.contains(&tick.to_string()), "{tick}: {shown:?}");
            }
            // One axis alone: the other is as it was.
            let (x, y, shown) = spacing(scale, AxisScale::Linear);
            close(x, ranks);
            close(y, 25.0 / 30.0);
            assert!(shown.contains(&format!("Rank ({title} scale)")));
            assert!(shown.contains(&"Proportions (%)".to_string()));
        }
        // As the plot starts: ranks as they are, proportions in base 10.
        let (x, y, _) = spacing(AxisScale::Linear, AxisScale::Log10);
        close(x, 1.0);
        close(y, proportions);
        assert_eq!(
            (Options::default().x_scale, Options::default().y_scale),
            (AxisScale::Linear, AxisScale::Log10)
        );
    }

    /// Settings saved when the y-axis had a "Log10 y-axis" switch are read
    /// as the scale it stood for.
    #[test]
    fn the_earlier_switch_of_the_y_axis_is_still_read() {
        let read = |json: &str| serde_json::from_str::<Options>(json).unwrap();
        assert_eq!(read(r#"{"log_scale": false}"#).y_scale, AxisScale::Linear);
        assert_eq!(read(r#"{"log_scale": true}"#).y_scale, AxisScale::Log10);
        assert_eq!(read("{}"), Options::default());
        let chosen = read(r#"{"x_scale": "Log2", "y_scale": "Log2", "height": 4.0}"#);
        assert_eq!(
            (chosen.x_scale, chosen.y_scale, chosen.height),
            (AxisScale::Log2, AxisScale::Log2, 4.0)
        );
        // What is written is read back as it was.
        let written = serde_json::to_string(&chosen).unwrap();
        assert!(!written.contains("log_scale"), "{written}");
        assert_eq!(read(&written), chosen);
    }

    #[test]
    fn room_is_left_for_the_labels_of_tiny_proportions() {
        let mut tiny = data();
        tiny.values[1] = vec![0.000002, 0.0, 30.0].into();
        let figure = plot(&tiny, &Options::default());
        let shown = texts(&figure);
        assert!(shown.contains(&"0.000001".to_string()), "{shown:?}");
        // The axis title, upright, lies wholly within the figure.
        let title_left = figure
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { x, text, .. } if text == "Proportions (%) (log10 scale)" => Some(*x),
                _ => None,
            })
            .unwrap()
            - line_height(fonts().axis_label);
        assert!(title_left >= 0.0, "{title_left}");
        // On a linear scale the title says nothing of a log scale.
        let linear = plot(
            &tiny,
            &Options {
                y_scale: AxisScale::Linear,
                ..Options::default()
            },
        );
        assert!(texts(&linear).contains(&"Proportions (%)".to_string()));
    }

    #[test]
    fn nothing_to_show() {
        let mut empty = data();
        empty.values = vec![stamp_core::Counts::zeros(3); 4];
        assert!(plot(&empty, &Options::default()).regions.is_empty());
    }

    /// The color of each curve, in the order the curves are drawn: the
    /// lines in the color of a group.
    fn curve_colors(figure: &Figure) -> Vec<Color> {
        let groups = [crate::axes::group_color(0), crate::axes::group_color(1)];
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { stroke, .. } if groups.contains(&stroke.color) => Some(stroke.color),
                _ => None,
            })
            .collect()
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

    #[test]
    fn chosen_samples_are_drawn_above_the_others() {
        let drawn = |curves, on_top: &[&str]| {
            let figure = plot(
                &data(),
                &Options {
                    curves,
                    legend: LegendPosition::None,
                    on_top: on_top.iter().map(|s| s.to_string()).collect(),
                    ..Options::default()
                },
            );
            curve_colors(&figure)
        };
        // A curve per sample: S1 and S2 of group A, then S3 of group B.
        let (a, b) = (crate::axes::group_color(0), crate::axes::group_color(1));
        assert_eq!(drawn(Curves::Samples, &[]), [a, a, b]);
        // The samples of A are drawn last, above that of B; one of them
        // alone likewise.
        assert_eq!(drawn(Curves::Samples, &["S1", "S2"]), [b, a, a]);
        assert_eq!(drawn(Curves::Samples, &["S1"]), [a, b, a]);
        // Those of B are last already; an unknown sample changes nothing.
        assert_eq!(drawn(Curves::Samples, &["S3"]), [a, a, b]);
        assert_eq!(drawn(Curves::Samples, &["nobody"]), [a, a, b]);
        // A curve per group: a group is raised by any of its samples.
        assert_eq!(drawn(Curves::Groups, &[]), [a, b]);
        assert_eq!(drawn(Curves::Groups, &["S2"]), [b, a]);
        assert_eq!(drawn(Curves::GroupMedians, &[]), [a, b]);
        assert_eq!(drawn(Curves::GroupMedians, &["S2"]), [b, a]);
    }

    /// A curve for each group can be of the medians of its samples: of
    /// every sample, so a feature that fewer than half of them have is not
    /// on the curve.
    #[test]
    fn group_curves_can_be_of_medians() {
        // Group A has S1 to S3, group B has S4.
        let four = |values: [[f64; 4]; 3]| composition::Data {
            samples: ["S1", "S2", "S3", "S4"].map(String::from).to_vec(),
            values: values
                .iter()
                .map(|row| stamp_core::Counts::from(row.to_vec()))
                .collect(),
            sample_groups: vec![0, 0, 0, 1],
            ..data()
        };
        let about = |data: &composition::Data, curves| {
            let figure = plot(
                data,
                &Options {
                    curves,
                    legend: LegendPosition::Right,
                    ..Options::default()
                },
            );
            let tooltips: Vec<(String, String)> = figure
                .regions
                .iter()
                .map(|r| (r.item.clone(), r.tooltip.clone()))
                .collect();
            (tooltips, texts(&figure))
        };
        // The medians in A: 20, 0 and 80; its means: 30, 10 and 60.
        let data = four([
            [60.0, 10.0, 20.0, 50.0],
            [30.0, 0.0, 0.0, 50.0],
            [10.0, 90.0, 80.0, 0.0],
        ]);
        let (medians, _) = about(&data, Curves::GroupMedians);
        assert_eq!(medians.len(), 2);
        assert_eq!(medians[0].0, "A");
        assert_eq!(
            medians[0].1,
            "A (median of its samples)\n\nFeatures in at least half of its samples: 2\n\
             Highest median: 80.000%"
        );
        // A group of one sample: its medians are its proportions.
        assert!(
            medians[1].1.ends_with(": 2\nHighest median: 50.000%"),
            "{}",
            medians[1].1
        );
        let (means, _) = about(&data, Curves::Groups);
        assert_eq!(
            means[0].1,
            "A\n\nFeatures present: 3\nMost abundant: 60.000%"
        );

        // No feature is in half of the samples of A: it has no curve, and
        // the legend does not name it.
        let apart = four([
            [100.0, 0.0, 0.0, 50.0],
            [0.0, 100.0, 0.0, 50.0],
            [0.0, 0.0, 100.0, 0.0],
        ]);
        let (medians, written) = about(&apart, Curves::GroupMedians);
        assert_eq!(medians.len(), 1);
        assert_eq!(medians[0].0, "B");
        assert!(written.contains(&"B".to_string()), "{written:?}");
        assert!(!written.contains(&"A".to_string()), "{written:?}");
        let (means, written) = about(&apart, Curves::Groups);
        assert_eq!(means.len(), 2);
        assert!(written.contains(&"A".to_string()), "{written:?}");
    }
}
