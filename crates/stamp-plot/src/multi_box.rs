//! Box plots of one or several features across groups: one panel per
//! feature (small multiples) or the features side by side with a box per
//! group at each, on a linear or logarithmic value axis, upright or lying
//! down, optionally with every sample drawn as a point.
//!
//! The statistics of a box never depend on the axis: the quartiles, the
//! median and the whiskers (the most extreme samples within 1.5
//! interquartile ranges of the box, Tukey's rule) are computed on the
//! values themselves and then placed on the axis. On a logarithmic axis
//! zeros, which have no logarithm, are drawn on a line labelled 0 below a
//! break in the axis.

use crate::axes::{
    fonts, line_height, x_axis, y_axis, Frame, LabelRotation, AXES_COLOR, INCH, TICK_PAD,
};
use crate::axis::{self, LinearScale, Ticks};
use crate::feature_plots::{
    box_stats, shorten, star, BoxLayout, BoxOptions, BoxStyle, FeatureData, GroupOrder, NOTHING,
};
use crate::figure::{Color, Figure, HAlign, Stroke, TextStyle, VAlign};
use crate::group_heatmap::format_significant;
use crate::text;

/// The least room between a title and the p-value beside it, in points.
const TITLE_GAP: f64 = 8.0;

/// A value axis, linear or logarithmic, in the units it is drawn in (the
/// logarithm of the value on a logarithmic axis).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValueAxis {
    pub min: f64,
    pub max: f64,
    pub log: bool,
    /// Where zeros are drawn on a logarithmic axis that has any.
    pub zero: Option<f64>,
    /// Where the axis is broken between the zero line and the powers of
    /// ten.
    pub break_at: Option<f64>,
    /// Positions (in axis units) and labels of the ticks.
    pub ticks: Vec<(f64, String)>,
}

impl ValueAxis {
    /// An axis covering `values`; `None` if none is finite. A linear axis
    /// ends on round numbers, as STAMP v2's did; a logarithmic one on
    /// powers of ten.
    pub fn new(values: impl IntoIterator<Item = f64>, log: bool) -> Option<ValueAxis> {
        let values: Vec<f64> = values.into_iter().filter(|v| v.is_finite()).collect();
        if values.is_empty() {
            return None;
        }
        if !log {
            let (low, high) = values
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
                    (lo.min(v), hi.max(v))
                });
            let ticks = Ticks::covering(low, high);
            return Some(ValueAxis {
                min: ticks.min,
                max: ticks.max,
                log: false,
                zero: None,
                break_at: None,
                ticks: ticks
                    .positions
                    .iter()
                    .copied()
                    .zip(ticks.labels())
                    .collect(),
            });
        }
        let positive: Vec<f64> = values.iter().copied().filter(|&v| v > 0.0).collect();
        let has_zero = positive.len() < values.len();
        let (low, high) = if positive.is_empty() {
            (-1, 0)
        } else {
            let smallest = positive.iter().copied().fold(f64::INFINITY, f64::min);
            let largest = positive.iter().copied().fold(0.0, f64::max);
            let low = (smallest.log10() + 1e-9).floor() as i32;
            let high = (largest.log10() - 1e-9).ceil() as i32;
            (low, high.max(low + 1))
        };
        Some(ValueAxis::logarithmic(low, high, has_zero))
    }

    /// A logarithmic axis from ten to the power `low` to ten to the power
    /// `high`, with a line for zeros below a break if `has_zero`.
    fn logarithmic(low: i32, high: i32, has_zero: bool) -> ValueAxis {
        let mut ticks = axis::log_ticks(low, high);
        let (mut min, mut zero, mut break_at) = (low as f64, None, None);
        if has_zero {
            let gap = (0.15 * (high - low) as f64).max(0.6);
            let z = low as f64 - gap;
            zero = Some(z);
            break_at = Some(low as f64 - gap / 2.0);
            min = z - 0.4 * gap;
            ticks.insert(0, (z, "0".to_string()));
        }
        ValueAxis {
            min,
            max: high as f64,
            log: true,
            zero,
            break_at,
            ticks,
        }
    }

    /// A linear axis with the limits and ticks of `ticks`.
    pub fn from_ticks(ticks: &Ticks) -> ValueAxis {
        ValueAxis {
            min: ticks.min,
            max: ticks.max,
            log: false,
            zero: None,
            break_at: None,
            ticks: ticks
                .positions
                .iter()
                .copied()
                .zip(ticks.labels())
                .collect(),
        }
    }

    /// An axis covering `values`, or from the lower to the upper of
    /// `limits` if they are given (finite, and the right way round). A
    /// logarithmic axis runs between the powers of ten that enclose the
    /// limits; a lower limit of zero or less leaves its lower end to the
    /// values.
    pub fn with_limits(
        values: impl IntoIterator<Item = f64>,
        log: bool,
        limits: Option<(f64, f64)>,
    ) -> Option<ValueAxis> {
        let Some((lower, upper)) = axis::usable_limits(limits) else {
            return ValueAxis::new(values, log);
        };
        if !log {
            return Some(ValueAxis::from_ticks(&Ticks::inside(lower, upper)));
        }
        if upper <= 0.0 {
            return ValueAxis::new(values, log);
        }
        let high = (upper.log10() - 1e-9).ceil() as i32;
        if lower > 0.0 {
            let low = ((lower.log10() + 1e-9).floor() as i32).min(high - 1);
            return Some(ValueAxis {
                min: low as f64,
                max: high as f64,
                log: true,
                zero: None,
                break_at: None,
                ticks: axis::log_ticks(low, high),
            });
        }
        // The lower end, and the zeros, as the values have them.
        let kept: Vec<f64> = values
            .into_iter()
            .filter(|v| v.is_finite() && *v <= upper)
            .collect();
        let fitted = ValueAxis::new(kept, true)?;
        let low = (fitted.ticks_min().round() as i32).min(high - 1);
        // The zero line and the break go below the lowest power drawn,
        // which a small upper limit can push below the values'.
        Some(ValueAxis::logarithmic(low, high, fitted.zero.is_some()))
    }

    /// True if a value lies within the axis.
    pub fn contains(&self, value: f64) -> bool {
        if !value.is_finite() || (self.log && value <= 0.0 && self.zero.is_none()) {
            return false;
        }
        let at = self.coord(value);
        let slack = 1e-9 * (self.max - self.min).abs().max(1.0);
        at >= self.min - slack && at <= self.max + slack
    }

    /// Where a value goes, in axis units, kept within the axis.
    pub fn clamped(&self, value: f64) -> f64 {
        self.coord(value).clamp(self.min, self.max)
    }

    /// The same axis with labels thinned out so that they fit, side by
    /// side, along `length` points (a logarithmic axis only).
    pub fn fitted(&self, length: f64) -> ValueAxis {
        if !self.log {
            return self.clone();
        }
        let low = self.ticks_min().round() as i32;
        let high = self.max.round() as i32;
        let widest = self.label_width() + 8.0;
        let room = (length / widest).floor().max(2.0) as usize;
        let mut ticks = axis::log_ticks_at_most(low, high, room);
        if let Some(zero) = self.zero {
            ticks.insert(0, (zero, "0".to_string()));
        }
        ValueAxis {
            ticks,
            ..self.clone()
        }
    }

    /// The lowest power of ten (or other value) with a tick, in axis
    /// units, leaving out the zero line.
    pub fn ticks_min(&self) -> f64 {
        self.ticks
            .iter()
            .map(|t| t.0)
            .filter(|&t| Some(t) != self.zero)
            .fold(f64::INFINITY, f64::min)
    }

    /// Where a value goes, in axis units.
    pub fn coord(&self, value: f64) -> f64 {
        if !self.log {
            value
        } else if value > 0.0 {
            value.log10()
        } else {
            self.zero.unwrap_or(self.min)
        }
    }

    /// The ends of a bar for `value`, in axis units: its base, then its
    /// top (kept within the axis). A bar rises from the bottom of the
    /// axis, except on a logarithmic axis with a zero line: there a zero
    /// is a stub from the bottom to the zero line, and any other bar rises
    /// from the break, so that no bar runs through the break or the zero
    /// line.
    pub fn bar_ends(&self, value: f64) -> (f64, f64) {
        let top = self.clamped(value);
        match (self.log, self.zero, self.break_at) {
            (true, Some(_), Some(at)) if value > 0.0 => (at, top.max(at)),
            (true, Some(zero), Some(_)) => (self.min, zero),
            _ => (self.min, top),
        }
    }

    /// Where a value goes, in axis units, however far beyond the axis: on
    /// a logarithmic axis a value of zero or less goes far below it.
    pub fn coord_unclamped(&self, value: f64) -> f64 {
        if !self.log {
            value
        } else if value > 0.0 {
            value.log10()
        } else {
            self.min - 1e6
        }
    }

    /// Widest tick label, in points.
    pub fn label_width(&self) -> f64 {
        self.ticks
            .iter()
            .map(|(_, label)| text::width(label, fonts().tick))
            .fold(0.0, f64::max)
    }

    /// Width needed left of a frame for the tick labels of this axis and,
    /// if it has one, its name.
    pub fn room(&self, has_label: bool) -> f64 {
        let label = if has_label {
            4.0 + crate::axes::line_height(fonts().axis_label)
        } else {
            0.0
        };
        crate::axes::TICK_PAD + self.label_width() + label
    }

    /// The ticks placed by `scale`.
    pub fn scaled(&self, scale: &LinearScale) -> Vec<(f64, String)> {
        self.ticks
            .iter()
            .map(|(position, label)| (scale.map(*position), label.clone()))
            .collect()
    }

    /// Mark the break of a logarithmic axis with zeros: a gap with two
    /// slanted strokes on the axis line, and a faint dashed line across
    /// the frame separating the zeros from the rest.
    pub fn draw_break(
        &self,
        figure: &mut Figure,
        frame: &Frame,
        scale: &LinearScale,
        horizontal: bool,
    ) {
        let Some(at) = self.break_at else { return };
        let p = scale.map(at);
        let stroke = Stroke::solid(AXES_COLOR, 1.0);
        let faint = Stroke::dashed(Color::grey(0.75), 0.6, 2.0, 2.0);
        if horizontal {
            let y = frame.bottom;
            figure.line(&[(p, frame.top), (p, frame.bottom)], faint);
            figure.rect(p - 2.0, y - 4.0, 4.0, 8.0, Some(Color::WHITE), None);
            figure.line(&[(p - 3.5, y + 4.0), (p - 0.5, y - 4.0)], stroke);
            figure.line(&[(p + 0.5, y + 4.0), (p + 3.5, y - 4.0)], stroke);
        } else {
            let x = frame.left;
            figure.line(&[(frame.left, p), (frame.right, p)], faint);
            figure.rect(x - 4.0, p - 2.0, 8.0, 4.0, Some(Color::WHITE), None);
            figure.line(&[(x - 4.0, p + 3.5), (x + 4.0, p + 0.5)], stroke);
            figure.line(&[(x - 4.0, p - 0.5), (x + 4.0, p - 3.5)], stroke);
        }
    }
}

/// The order in which the groups are drawn, as indices into the groups of
/// the features. `categories` holds the category of each group, for
/// [`GroupOrder::Category`] (which falls back to the given order without
/// it). `list` is the order the groups are listed in, where that is not
/// the order of the features' groups (the two groups of a comparison are
/// first and second whichever is listed first): the given order
/// ([`GroupOrder::AsGiven`]) is then that of the list, with the groups it
/// does not name after the others as they come.
pub fn group_order(
    features: &[FeatureData],
    categories: Option<&[String]>,
    order: GroupOrder,
    list: &[String],
) -> Vec<usize> {
    let Some(first) = features.first() else {
        return Vec::new();
    };
    let groups = &first.groups;
    let mut indices: Vec<usize> = (0..groups.len()).collect();
    if !list.is_empty() {
        // A stable sort: groups the list does not name keep their order.
        indices.sort_by_key(|&g| {
            list.iter()
                .position(|listed| *listed == groups[g].name)
                .unwrap_or(usize::MAX)
        });
    }
    let name = |g: usize| groups[g].name.to_lowercase();
    match order {
        GroupOrder::AsGiven => {}
        GroupOrder::Alphabetical => indices.sort_by_key(|&g| (name(g), g)),
        GroupOrder::Median => {
            let summary: Vec<(f64, f64)> = groups
                .iter()
                .map(|g| match box_stats(&g.values) {
                    Some(s) => (
                        s.median,
                        g.values.iter().sum::<f64>() / g.values.len() as f64,
                    ),
                    None => (f64::NEG_INFINITY, f64::NEG_INFINITY),
                })
                .collect();
            indices.sort_by(|&a, &b| {
                summary[b]
                    .0
                    .total_cmp(&summary[a].0)
                    .then(summary[b].1.total_cmp(&summary[a].1))
                    .then(name(a).cmp(&name(b)))
            });
        }
        GroupOrder::Category => {
            if let Some(categories) = categories.filter(|c| c.len() == groups.len()) {
                indices.sort_by(|&a, &b| {
                    categories[a]
                        .cmp(&categories[b])
                        .then(name(a).cmp(&name(b)))
                });
            }
        }
    }
    indices
}

/// Box plot of `features` (each with the same groups) across the groups.
/// One feature is drawn as STAMP's box plot always was; several follow
/// [`BoxOptions::layout`]. `categories` gives each group's category in a
/// coarser metadata field, for [`GroupOrder::Category`].
pub fn plot(
    features: &[FeatureData],
    categories: Option<&[String]>,
    options: &BoxOptions,
) -> Figure {
    if features.is_empty() || features.iter().any(FeatureData::is_empty) {
        return Figure::message(NOTHING);
    }
    let groups = features[0].groups.len();
    if features.iter().any(|f| f.groups.len() != groups) {
        return Figure::message("The features of the box plot have different groups");
    }
    let order = group_order(
        features,
        categories,
        options.group_order,
        &options.groups_list,
    );
    let labels: Vec<String> = order
        .iter()
        .map(|&g| {
            let group = &features[0].groups[g];
            crate::axes::group_label(
                &group.name,
                options.truncate_names,
                options.show_group_sizes.then_some(group.values.len()),
            )
        })
        .collect();
    // Pairs are joined between the two boxes of a panel.
    let pairs = options.show_pairs
        && groups == 2
        && features
            .iter()
            .all(|f| f.paired && f.groups[0].values.len() == f.groups[1].values.len());
    if features.len() == 1 || options.layout == BoxLayout::Panels || pairs {
        // Lines between the categories of groups ordered by category.
        let breaks: Vec<usize> = match categories {
            Some(c) if options.group_order == GroupOrder::Category && c.len() == groups => (1
                ..order.len())
                .filter(|&k| c[order[k]] != c[order[k - 1]])
                .collect(),
            _ => Vec::new(),
        };
        panels(features, &order, &labels, &breaks, pairs, options)
    } else {
        grouped(features, &order, &labels, options)
    }
}

/// What the value axis of a box plot must cover for a feature: its values,
/// and the quartiles of each group, which on a logarithmic axis can lie
/// below the smallest value above zero (a quartile between a zero and a
/// small value). Means are not included: the mean of a group of mostly
/// zeros can be orders of magnitude below every value, and a mean below
/// the axis is left out of the drawing (its tooltip still gives it).
fn drawn_values(feature: &FeatureData) -> Vec<f64> {
    let mut values = Vec::new();
    for group in &feature.groups {
        values.extend(group.values.iter().copied());
        if let Some(s) = box_stats(&group.values) {
            values.extend([s.q1, s.median, s.q3]);
        }
    }
    values
}

pub(crate) use crate::p_values::p_value_text as p_text;

/// How category labels go along an axis with slots of width `slot`: at
/// the `angle` chosen (degrees from level), or else level if the widest
/// fits and at 45 degrees if not; and the depth they take below the axis.
fn category_labels(widest: f64, slot: f64, angle: Option<f64>) -> (LabelRotation, f64) {
    let line = line_height(fonts().tick);
    let rotation = match angle.filter(|a| a.is_finite()) {
        Some(angle) => LabelRotation::at(angle),
        None if widest <= slot * 0.95 => LabelRotation::Horizontal,
        None => LabelRotation::Diagonal,
    };
    (rotation, TICK_PAD + rotation.depth(widest, line))
}

/// Room to add left of a plot so that none of the category names in its
/// first slots, written at `angle` degrees and ending at their ticks, starts
/// further left than `padding`. The plot starts at `left` and is `width`
/// wide, split into `slots` equal slots with a tick in the middle of each;
/// room taken for the names narrows the slots and moves the ticks less
/// the further right they are.
fn slanted_name_room(
    names: &[String],
    angle: f64,
    left: f64,
    width: f64,
    slots: usize,
    padding: f64,
) -> f64 {
    let slots = slots.max(1) as f64;
    crate::axes::room_for_names(
        padding,
        names.iter().enumerate().map(|(i, name)| {
            let at = (i as f64 + 0.5) / slots;
            (
                left + width * at,
                crate::axes::name_reach(text::width(name, fonts().tick), angle),
                1.0 - at,
            )
        }),
    )
}

fn widest(labels: &[String], size: f64) -> f64 {
    labels
        .iter()
        .map(|l| text::width(l, size))
        .fold(0.0, f64::max)
}

/// Room for the name of a value axis beside or below it.
fn axis_label_room() -> f64 {
    4.0 + line_height(fonts().axis_label)
}

/// A value as text: three decimals, or three significant digits for small
/// values (as on a logarithmic axis).
fn number(value: f64) -> String {
    if value != 0.0 && value.abs() < 0.1 {
        format_significant(value, 3)
    } else {
        format!("{value:.3}")
    }
}

/// One panel per feature, the groups along the category axis of each.
fn panels(
    features: &[FeatureData],
    order: &[usize],
    labels: &[String],
    breaks: &[usize],
    pairs: bool,
    options: &BoxOptions,
) -> Figure {
    crate::axes::fitted(|| panels_unfitted(features, order, labels, breaks, pairs, options))
}

/// [`panels`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn panels_unfitted(
    features: &[FeatureData],
    order: &[usize],
    labels: &[String],
    breaks: &[usize],
    pairs: bool,
    options: &BoxOptions,
) -> Figure {
    let n = features.len();
    let multi = n > 1;
    // Panels about as wide as they are high.
    let columns = if multi {
        ((n as f64 * options.width / options.height.max(0.1))
            .sqrt()
            .ceil() as usize)
            .clamp(1, n)
    } else {
        1
    };
    let rows = n.div_ceil(columns);
    let axes: Vec<ValueAxis> = if options.shared_axis || !multi {
        match ValueAxis::with_limits(
            features.iter().flat_map(drawn_values),
            options.log_scale,
            options.value_limits,
        ) {
            Some(axis) => vec![axis; n],
            None => return Figure::message(NOTHING),
        }
    } else {
        let mut axes = Vec::new();
        for feature in features {
            match ValueAxis::with_limits(
                drawn_values(feature),
                options.log_scale,
                options.value_limits,
            ) {
                Some(axis) => axes.push(axis),
                None => return Figure::message(NOTHING),
            }
        }
        axes
    };
    let sizes = fonts();
    let padding = 0.25 * INCH;
    let tick_width = axes.iter().map(ValueAxis::label_width).fold(0.0, f64::max);
    let group_width = widest(labels, sizes.tick);
    let has_p = options.show_p_value && features.iter().any(|f| f.p_value.is_some());
    // In panels the statistics of a test have a line of their own above
    // its p-value: a panel is too narrow for both on one.
    let has_statistics = options.show_p_value
        && features
            .iter()
            .any(|f| f.p_value.is_some() && !f.statistics.is_empty());
    let title_room = if multi {
        (if options.show_title {
            options.title_font_size * 1.3
        } else {
            0.0
        }) + if has_p {
            options.p_value_font_size * 1.25
        } else {
            0.0
        } + if has_statistics {
            options.p_value_font_size * 1.25
        } else {
            0.0
        } + 6.0
    } else {
        2.0 * padding
    };
    let mut figure = Figure::with_size_inches(options.width, options.height);
    let gap = if multi { 0.12 * INCH } else { 0.0 };

    // Room left of each column of panels.
    let (left_rooms, mut frames): (Vec<f64>, Vec<Frame>);
    let rotation;
    if !options.horizontal {
        let mut rooms: Vec<f64> = (0..columns)
            .map(|c| TICK_PAD + tick_width + if c == 0 { axis_label_room() } else { 4.0 })
            .collect();
        let width_of = |rooms: &[f64]| {
            (figure.width - 3.0 * padding - rooms.iter().sum::<f64>() - gap * (columns - 1) as f64)
                / columns as f64
        };
        let (turn, depth) = category_labels(
            group_width,
            width_of(&rooms) / order.len() as f64,
            options.label_angle,
        );
        // A slanted group name would reach past the left edge. The
        // narrower panels this leaves keep the names slanted.
        if turn.is_slanted() {
            rooms[0] += slanted_name_room(
                labels,
                turn.degrees(),
                padding + rooms[0],
                width_of(&rooms) * columns as f64,
                order.len() * columns,
                padding,
            );
        }
        let panel_width = width_of(&rooms);
        left_rooms = rooms;
        rotation = turn;
        let bottom = depth.max(0.3 * INCH);
        let panel_height = (figure.height - padding) / rows as f64 - title_room - bottom;
        if !crate::axes::room(
            (panel_width - 0.6 * INCH) * columns as f64,
            (panel_height - 0.6 * INCH) * rows as f64,
        ) {
            return Figure::message("The figure is too small for a box plot");
        }
        frames = (0..n)
            .map(|i| {
                let (r, c) = (i / columns, i % columns);
                let left =
                    padding + left_rooms[..=c].iter().sum::<f64>() + c as f64 * (panel_width + gap);
                let top = r as f64 * (title_room + panel_height + bottom) + title_room;
                Frame {
                    left,
                    top,
                    right: left + panel_width,
                    bottom: top + panel_height,
                }
            })
            .collect();
    } else {
        rotation = LabelRotation::Horizontal;
        left_rooms = vec![TICK_PAD + group_width + 4.0; columns];
        let bottom = TICK_PAD + line_height(sizes.tick) + axis_label_room();
        let panel_width = (figure.width
            - 3.0 * padding
            - left_rooms.iter().sum::<f64>()
            - gap * (columns - 1) as f64)
            / columns as f64;
        let panel_height = (figure.height - padding) / rows as f64 - title_room - bottom;
        if !crate::axes::room(
            (panel_width - 0.6 * INCH) * columns as f64,
            (panel_height - 0.6 * INCH) * rows as f64,
        ) {
            return Figure::message("The figure is too small for a box plot");
        }
        frames = (0..n)
            .map(|i| {
                let (r, c) = (i / columns, i % columns);
                let left =
                    padding + left_rooms[..=c].iter().sum::<f64>() + c as f64 * (panel_width + gap);
                let top = r as f64 * (title_room + panel_height + bottom) + title_room;
                Frame {
                    left,
                    top,
                    right: left + panel_width,
                    bottom: top + panel_height,
                }
            })
            .collect();
    }

    // A single box plot writes its p-value in the top-right corner, beside
    // the title, unless the two would run into each other (a narrow
    // figure, a long name): the p-value then goes under the title, as in
    // panels, and the frame moves down to make room for the second line.
    let title_of = |feature: &FeatureData| {
        if options.show_title {
            shorten(&feature.feature, options.truncate_labels)
        } else {
            String::new()
        }
    };
    // The p-value of a feature as it is written, after the statistics of
    // its test: on one line where a single plot is wide enough, and
    // otherwise (and in panels) with the statistics on the line above.
    let lines_of = |feature: &FeatureData, frame: &Frame| {
        if options.show_p_value {
            let width = if multi { 0.0 } else { frame.width() };
            feature.p_lines(options.p_value_font_size, width)
        } else {
            Vec::new()
        }
    };
    let stacked = multi || {
        let feature = &features[0];
        let title = title_of(feature);
        let frame = &frames[0];
        match lines_of(feature, frame).as_slice() {
            [p] if !title.is_empty() => {
                let centre = (frame.left + frame.right) / 2.0;
                centre + text::width(&title, options.title_font_size) / 2.0 + TITLE_GAP
                    > frame.right - text::width(p, options.p_value_font_size)
            }
            [] | [_] => false,
            // Two lines, which cannot go in the corner.
            _ => true,
        }
    };
    if stacked && !multi {
        let lines = lines_of(&features[0], &frames[0]).len();
        let title = if title_of(&features[0]).is_empty() {
            0.0
        } else {
            options.title_font_size * 1.3
        };
        let needed = title + options.p_value_font_size * 1.25 * lines as f64 + 6.0;
        if needed > title_room {
            frames[0].top += needed - title_room;
            if !crate::axes::room(f64::INFINITY, frames[0].height() - 0.6 * INCH) {
                return Figure::message("The figure is too small for a box plot");
            }
        }
    }

    for (i, ((feature, frame), axis)) in features.iter().zip(&frames).zip(&axes).enumerate() {
        let column = i % columns;
        // The value axis is named once per row (upright) or column (lying).
        let name_axis = if options.horizontal {
            i + columns >= n
        } else {
            column == 0
        };
        let (category_start, category_end) = if options.horizontal {
            (frame.top, frame.bottom)
        } else {
            (frame.left, frame.right)
        };
        let categories =
            LinearScale::new(0.5, order.len() as f64 + 0.5, category_start, category_end);
        // Brackets take room beyond the top of the value axis.
        let extent = if options.horizontal {
            frame.width()
        } else {
            frame.height()
        };
        let brackets = fit_brackets(bracket_rows(feature, order, options), extent);
        let bracket_room = bracket_room(&brackets);
        let values = if options.horizontal {
            LinearScale::new(axis.min, axis.max, frame.left, frame.right - bracket_room)
        } else {
            LinearScale::new(axis.min, axis.max, frame.bottom, frame.top + bracket_room)
        };
        let fitted = if options.horizontal {
            axis.fitted(frame.width())
        } else {
            axis.clone()
        };
        let axis = &fitted;
        let half = (category_end - category_start) / order.len() as f64 * 0.25;
        let between = Stroke::dashed(Color::grey(0.6), 0.75, 3.0, 2.0);
        for &k in breaks {
            let at = categories.map(k as f64 + 0.5);
            let points = if options.horizontal {
                [(frame.left, at), (frame.right, at)]
            } else {
                [(at, frame.top), (at, frame.bottom)]
            };
            figure.line(&points, between);
        }
        let mut ticks = Vec::new();
        if pairs {
            draw_pairs(
                &mut figure,
                &BoxPlace {
                    centre: categories.map(1.0),
                    half,
                    frame: *frame,
                    axis,
                    scale: &values,
                },
                categories.map(2.0),
                feature,
                order,
                options,
            );
        }
        for (k, &g) in order.iter().enumerate() {
            let centre = categories.map(k as f64 + 1.0);
            ticks.push((centre, labels[k].clone()));
            let group = &feature.groups[g];
            draw_box(
                &mut figure,
                &BoxPlace {
                    centre,
                    half,
                    frame: *frame,
                    axis,
                    scale: &values,
                },
                group.color,
                &group.values,
                &group.samples,
                &tooltip_title(multi.then_some(&feature.feature), &group.name),
                (i * 7919 + g) as u64,
                options,
            );
        }
        draw_brackets(
            &mut figure,
            frame,
            &brackets,
            &|position: usize| categories.map(position as f64 + 1.0),
            options.horizontal,
        );
        // Upright panels in several rows share one name for their value
        // axes, centred down the figure, drawn below.
        let one_name = multi && !options.horizontal && rows > 1;
        let label = (name_axis && !one_name)
            .then(|| crate::axes::scale_label(feature.axis_label(), options.log_scale));
        let label = label.as_deref();
        if options.horizontal {
            y_axis(&mut figure, frame, &ticks, None, AXES_COLOR);
            x_axis(
                &mut figure,
                frame,
                &axis.scaled(&values),
                label,
                LabelRotation::Horizontal,
                AXES_COLOR,
            );
        } else {
            x_axis(&mut figure, frame, &ticks, None, rotation, AXES_COLOR);
            y_axis(&mut figure, frame, &axis.scaled(&values), label, AXES_COLOR);
        }
        axis.draw_break(&mut figure, frame, &values, options.horizontal);

        let title = title_of(feature);
        let lines = lines_of(feature, frame);
        let (size, p_size) = (options.title_font_size, options.p_value_font_size);
        let centre = (frame.left + frame.right) / 2.0;
        let style = TextStyle::new(size).align(HAlign::Center, VAlign::Baseline);
        let p_style = TextStyle::new(p_size).align(HAlign::Center, VAlign::Baseline);
        // Data without a name of its own (the alpha diversity of the
        // samples, named on the value axis) has no title, and nor has a
        // plot whose titles are left out.
        if stacked {
            // The title, then the lines of the p-value down to the frame.
            let step = p_size * 1.25;
            if !title.is_empty() {
                figure.text(
                    centre,
                    frame.top - 6.0 - step * lines.len() as f64,
                    title,
                    style,
                );
            }
            for (i, line) in lines.iter().rev().enumerate() {
                figure.text(
                    centre,
                    frame.top - 6.0 - step * i as f64,
                    line.clone(),
                    p_style,
                );
            }
        } else {
            if !title.is_empty() {
                crate::axes::title(&mut figure, frame, &title, size);
            }
            if let [p] = lines.as_slice() {
                crate::axes::corner_note(&mut figure, frame, p, p_size);
            }
        }
    }
    if multi && !options.horizontal && rows > 1 {
        let (top, bottom) = (frames[0].top, frames[n - 1].bottom);
        figure.text(
            padding,
            (top + bottom) / 2.0,
            crate::axes::scale_label(features[0].axis_label(), options.log_scale),
            crate::axes::axis_label_style()
                .align(HAlign::Center, VAlign::Top)
                .rotated(90.0),
        );
    }
    figure
}

/// The features along the category axis, a box per group at each.
fn grouped(
    features: &[FeatureData],
    order: &[usize],
    labels: &[String],
    options: &BoxOptions,
) -> Figure {
    crate::axes::fitted(|| grouped_unfitted(features, order, labels, options))
}

/// [`grouped`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn grouped_unfitted(
    features: &[FeatureData],
    order: &[usize],
    labels: &[String],
    options: &BoxOptions,
) -> Figure {
    let all = features.iter().flat_map(drawn_values);
    let Some(axis) = ValueAxis::with_limits(all, options.log_scale, options.value_limits) else {
        return Figure::message(NOTHING);
    };
    let sizes = fonts();
    let padding = 0.25 * INCH;
    let names: Vec<String> = features
        .iter()
        .map(|f| shorten(&f.feature, options.truncate_labels))
        .collect();
    // Side by side, the slots are too narrow for "Corrected p-value = ..."
    // above each feature: the name of the values is written once above
    // them, and each slot shows its value. Beside the features (horizontal)
    // there is room for the whole text.
    let kinds: Vec<_> = features.iter().filter_map(|f| f.p_value_kind).collect();
    let shared_kind = (!options.horizontal
        && !kinds.is_empty()
        && kinds.len() == features.len()
        && kinds.iter().all(|k| *k == kinds[0]))
    .then(|| kinds[0]);
    let p_values: Vec<Option<String>> = features
        .iter()
        .map(|f| {
            f.p_value
                .as_ref()
                .filter(|_| options.show_p_value)
                .map(|p| match shared_kind {
                    Some(_) => p.clone(),
                    None => p_text(p, f.p_value_kind),
                })
        })
        .collect();
    let has_p = p_values.iter().any(Option::is_some);
    let p_heading = shared_kind.filter(|_| has_p).map(|kind| kind.plural());
    let p_size = options.p_value_font_size;
    // The statistics of each feature's test, a line each, with its
    // p-value: above it over an upright plot, and with it beside a lying
    // one.
    let statistics: Vec<&[String]> = features
        .iter()
        .zip(&p_values)
        .map(|(f, p)| match p {
            Some(_) => f.statistics.as_slice(),
            None => &[],
        })
        .collect();
    let statistic_rows = statistics.iter().map(|s| s.len()).max().unwrap_or(0);
    let p_step = p_size * 1.25;
    let p_width = p_values
        .iter()
        .flatten()
        .chain(statistics.iter().copied().flatten())
        .map(|p| text::width(p, p_size))
        .fold(0.0, f64::max);
    // The legend of the groups, right of the frame.
    let (swatch, mark_gap) = (crate::axes::LEGEND_MARK, crate::axes::LEGEND_MARK_GAP);
    let legend_width = swatch + mark_gap + widest(labels, sizes.legend);
    let line = crate::axes::legend_line();
    let mut figure = Figure::with_size_inches(options.width, options.height);
    let right = figure.width - padding - legend_width - 8.0;
    let frame = if options.horizontal {
        let left = padding + widest(&names, sizes.tick) + TICK_PAD + 4.0;
        let right = if has_p { right - p_width - 10.0 } else { right };
        Frame {
            left,
            top: padding,
            right,
            bottom: figure.height
                - padding
                - TICK_PAD
                - line_height(sizes.tick)
                - axis_label_room(),
        }
    } else {
        let mut left = padding + TICK_PAD + axis.label_width() + axis_label_room();
        let (turn, depth) = category_labels(
            widest(&names, sizes.tick),
            (right - left) / features.len() as f64,
            options.label_angle,
        );
        // A slanted feature name would reach past the left edge.
        if turn.is_slanted() {
            left += slanted_name_room(
                &names,
                turn.degrees(),
                left,
                right - left,
                features.len(),
                padding,
            );
        }
        let top = padding
            + if has_p { p_size * 1.5 } else { 0.0 }
            + if p_heading.is_some() {
                p_size * 1.3
            } else {
                0.0
            }
            + p_step * statistic_rows as f64;
        Frame {
            left,
            top,
            right,
            bottom: figure.height - padding - depth.max(0.3 * INCH),
        }
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for a box plot");
    }
    let (category_start, category_end) = if options.horizontal {
        (frame.top, frame.bottom)
    } else {
        (frame.left, frame.right)
    };
    let k = features.len();
    let categories = LinearScale::new(0.5, k as f64 + 0.5, category_start, category_end);
    let values = if options.horizontal {
        frame.x_scale(axis.min, axis.max)
    } else {
        frame.y_scale(axis.min, axis.max)
    };
    let axis = if options.horizontal {
        axis.fitted(frame.width())
    } else {
        axis
    };
    if let Some(heading) = p_heading {
        figure.text(
            frame.left,
            frame.top - 5.0 - p_size * 1.3,
            heading,
            TextStyle::new(p_size).align(HAlign::Left, VAlign::Baseline),
        );
    }
    let slot = (category_end - category_start) / k as f64;
    let spacing = slot * 0.8 / order.len() as f64;
    let half = spacing * 0.38;
    let separator = Stroke::solid(Color::grey(0.85), 0.75);
    let mut ticks = Vec::new();
    for (f, feature) in features.iter().enumerate() {
        let centre = categories.map(f as f64 + 1.0);
        ticks.push((centre, names[f].clone()));
        if f > 0 {
            let at = centre - slot / 2.0;
            let points = if options.horizontal {
                [(frame.left, at), (frame.right, at)]
            } else {
                [(at, frame.top), (at, frame.bottom)]
            };
            figure.line(&points, separator);
        }
        for (j, &g) in order.iter().enumerate() {
            let offset = (j as f64 - (order.len() as f64 - 1.0) / 2.0) * spacing;
            let group = &feature.groups[g];
            draw_box(
                &mut figure,
                &BoxPlace {
                    centre: centre + offset,
                    half,
                    frame,
                    axis: &axis,
                    scale: &values,
                },
                group.color,
                &group.values,
                &group.samples,
                &tooltip_title(Some(&feature.feature), &group.name),
                (f * 7919 + g) as u64,
                options,
            );
        }
        if let Some(p) = &p_values[f] {
            let style = TextStyle::new(p_size);
            let statistics = statistics[f];
            if options.horizontal {
                // The statistics and the p-value, a line each, about the
                // middle of the feature.
                let lines = statistics.iter().chain(std::iter::once(p));
                let first = centre - p_step * statistics.len() as f64 / 2.0;
                for (i, line) in lines.enumerate() {
                    figure.text(
                        frame.right + 6.0,
                        first + p_step * i as f64,
                        line.clone(),
                        style.align(HAlign::Left, VAlign::Middle),
                    );
                }
            } else {
                figure.text(
                    centre,
                    frame.top - 5.0,
                    p.clone(),
                    style.align(HAlign::Center, VAlign::Baseline),
                );
                // The statistics above the heading of the p-values.
                let above = frame.top
                    - 5.0
                    - if p_heading.is_some() {
                        p_size * 1.3
                    } else {
                        0.0
                    };
                for (i, line) in statistics.iter().rev().enumerate() {
                    figure.text(
                        centre,
                        above - p_step * (i + 1) as f64,
                        line.clone(),
                        style.align(HAlign::Center, VAlign::Baseline),
                    );
                }
            }
        }
    }
    let label = crate::axes::scale_label(features[0].axis_label(), options.log_scale);
    let label = label.as_str();
    if options.horizontal {
        y_axis(&mut figure, &frame, &ticks, None, AXES_COLOR);
        x_axis(
            &mut figure,
            &frame,
            &axis.scaled(&values),
            Some(label),
            LabelRotation::Horizontal,
            AXES_COLOR,
        );
    } else {
        let (rotation, _) = category_labels(widest(&names, sizes.tick), slot, options.label_angle);
        x_axis(&mut figure, &frame, &ticks, None, rotation, AXES_COLOR);
        y_axis(
            &mut figure,
            &frame,
            &axis.scaled(&values),
            Some(label),
            AXES_COLOR,
        );
    }
    axis.draw_break(&mut figure, &frame, &values, options.horizontal);

    // Legend of the groups.
    let x = figure.width - padding - legend_width;
    let mut y = frame.top;
    for (j, &g) in order.iter().enumerate() {
        let centre = y + line / 2.0;
        figure.rect(
            x,
            centre - 3.0,
            swatch,
            6.0,
            Some(features[0].groups[g].color),
            Some(Stroke::solid(Color::BLACK, 1.0)),
        );
        figure.text(
            x + swatch + mark_gap,
            centre,
            labels[j].clone(),
            crate::axes::legend_style().align(HAlign::Left, VAlign::Middle),
        );
        y += line;
    }
    figure
}

/// A bracket over two boxes: their positions along the category axis
/// (the first to the left), the row it is drawn in (0 nearest the boxes),
/// and its p-value as written.
#[derive(Debug, Clone, PartialEq)]
struct Bracket {
    from: usize,
    to: usize,
    row: usize,
    text: String,
}

/// Height of a row of brackets, in points.
fn bracket_row_height() -> f64 {
    fonts().tick * 1.2 + 7.0
}

/// The brackets drawn for a feature, and how many more did not fit.
#[derive(Debug, Clone, PartialEq, Default)]
struct Brackets {
    shown: Vec<Bracket>,
    left_out: usize,
}

impl Brackets {
    /// Rows of brackets, and one more for the note of those left out.
    fn rows(&self) -> usize {
        self.shown.iter().map(|b| b.row + 1).max().unwrap_or(0) + usize::from(self.left_out > 0)
    }
}

/// The most of a panel's value axis that brackets may take.
const BRACKET_SHARE: f64 = 0.45;

/// Keep the rows of brackets that fit in [`BRACKET_SHARE`] of `extent`, the
/// length of the panel's value axis; with many groups, room for every
/// bracket would leave the boxes none (or less than none, turning the axis
/// upside down). Those left out are counted, for a note in the last row.
fn fit_brackets(brackets: Vec<Bracket>, extent: f64) -> Brackets {
    let all = Brackets {
        shown: brackets,
        left_out: 0,
    };
    if room_for_rows(all.rows()) <= BRACKET_SHARE * extent {
        return all;
    }
    let rows = ((BRACKET_SHARE * extent - 4.0) / bracket_row_height()).floor();
    // One row is the note's.
    let rows = (rows.max(1.0) as usize) - 1;
    let (shown, left_out): (Vec<Bracket>, Vec<Bracket>) =
        all.shown.into_iter().partition(|b| b.row < rows);
    Brackets {
        shown,
        left_out: left_out.len(),
    }
}

fn room_for_rows(rows: usize) -> f64 {
    if rows == 0 {
        0.0
    } else {
        rows as f64 * bracket_row_height() + 4.0
    }
}

/// Room the brackets take beyond the value axis.
fn bracket_room(brackets: &Brackets) -> f64 {
    room_for_rows(brackets.rows())
}

/// The brackets of a feature whose groups are drawn in `order`: its
/// comparisons with a p-value at or below the level asked for, the
/// narrowest nearest the boxes, each in the lowest row where it is clear of
/// those already placed.
fn bracket_rows(feature: &FeatureData, order: &[usize], options: &BoxOptions) -> Vec<Bracket> {
    if !options.show_brackets {
        return Vec::new();
    }
    let position = |group: usize| order.iter().position(|&g| g == group);
    let mut spans: Vec<(usize, usize, &str)> = feature
        .comparisons
        .iter()
        .filter(|c| c.p_value.is_finite() && c.p_value <= options.bracket_level)
        .filter_map(|c| {
            let (a, b) = (position(c.first)?, position(c.second)?);
            (a != b).then_some((a.min(b), a.max(b), c.text.as_str()))
        })
        .collect();
    spans.sort_by_key(|&(from, to, _)| (to - from, from));
    let mut placed: Vec<Bracket> = Vec::new();
    for (from, to, text) in spans {
        // Brackets that meet end to end share a row.
        let row = (0..)
            .find(|&row| {
                placed
                    .iter()
                    .filter(|b| b.row == row)
                    .all(|b| to <= b.from || from >= b.to)
            })
            .unwrap_or(0);
        placed.push(Bracket {
            from,
            to,
            row,
            text: text.to_string(),
        });
    }
    placed
}

/// Draw brackets in the room kept for them at the far end of the value
/// axis of `frame`; `centre` gives where a position of the category axis
/// is drawn.
fn draw_brackets(
    figure: &mut Figure,
    frame: &Frame,
    brackets: &Brackets,
    centre: &dyn Fn(usize) -> f64,
    horizontal: bool,
) {
    let stroke = Stroke::solid(Color::BLACK, 0.75);
    let (row_height, foot, inset) = (bracket_row_height(), 3.0, 3.0);
    let style = crate::axes::tick_style();
    let room = bracket_room(brackets);
    if brackets.left_out > 0 {
        let note = format!(
            "{} more {} not fit; increase the figure size",
            brackets.left_out,
            if brackets.left_out == 1 {
                "bracket does"
            } else {
                "brackets do"
            }
        );
        let out = 4.0 + (brackets.rows() - 1) as f64 * row_height + foot;
        if horizontal {
            figure.text(
                frame.right - room + out + 2.0,
                (frame.top + frame.bottom) / 2.0,
                note,
                style.align(HAlign::Center, VAlign::Top).rotated(90.0),
            );
        } else {
            figure.text(
                (frame.left + frame.right) / 2.0,
                frame.top + room - out - 2.0,
                note,
                style.align(HAlign::Center, VAlign::Baseline),
            );
        }
    }
    for bracket in &brackets.shown {
        let (from, to) = (centre(bracket.from) + inset, centre(bracket.to) - inset);
        let middle = (from + to) / 2.0;
        // How far the line of the bracket is from the boxes' end of the
        // room.
        let out = 4.0 + bracket.row as f64 * row_height + foot;
        if horizontal {
            let x = frame.right - room + out;
            figure.line(
                &[(x - foot, from), (x, from), (x, to), (x - foot, to)],
                stroke,
            );
            figure.text(
                x + 2.0,
                middle,
                bracket.text.clone(),
                style.align(HAlign::Center, VAlign::Top).rotated(90.0),
            );
        } else {
            let y = frame.top + room - out;
            figure.line(
                &[(from, y + foot), (from, y), (to, y), (to, y + foot)],
                stroke,
            );
            figure.text(
                middle,
                y - 2.0,
                bracket.text.clone(),
                style.align(HAlign::Center, VAlign::Baseline),
            );
        }
    }
}

/// First lines of a box's tooltip: the feature (with several) and group.
fn tooltip_title(feature: Option<&String>, group: &str) -> String {
    match feature {
        Some(feature) => format!("{feature}\n{group}"),
        None => group.to_string(),
    }
}

/// Where a box goes: the centre and half-width of its box along the
/// category axis, and the frame and value axis it is drawn against.
struct BoxPlace<'a> {
    centre: f64,
    half: f64,
    frame: Frame,
    axis: &'a ValueAxis,
    scale: &'a LinearScale,
}

impl BoxPlace<'_> {
    /// The figure point of a position along the category axis and a value.
    /// A value beyond the axis is drawn at its end.
    fn point(&self, category: f64, value: f64, horizontal: bool) -> (f64, f64) {
        let v = self.scale.map(self.axis.clamped(value));
        if horizontal {
            (v, category)
        } else {
            (category, v)
        }
    }
}

/// Radius of the points of samples: their area is the marker size.
fn point_radius(options: &BoxOptions) -> f64 {
    options.marker_size.max(0.25).sqrt() / 2.0
}

/// A number from 0 to 1 for the `k`th sample of a box: a low-discrepancy
/// sequence, so points spread evenly and the plot is the same every time.
fn jitter(seed: u64, k: usize) -> f64 {
    let x = (seed as f64 * 0.754_877_666 + k as f64 * 0.618_033_988_75).fract();
    2.0 * x - 1.0
}

/// The lines of a paired box plot: one per pair of samples, from beside the
/// first box (`place`) to beside the second (centred on `second_centre`),
/// colored by the group whose value is higher, with a point at each end.
/// The space between the boxes gets a tooltip counting the pairs each way.
fn draw_pairs(
    figure: &mut Figure,
    place: &BoxPlace,
    second_centre: f64,
    feature: &FeatureData,
    order: &[usize],
    options: &BoxOptions,
) {
    let (first, second) = (&feature.groups[order[0]], &feature.groups[order[1]]);
    let horizontal = options.horizontal;
    let inset = place.half + (place.half * 0.3).clamp(2.0, 8.0);
    let (from, to) = (place.centre + inset, second_centre - inset);
    let faded = |color: Color| Color { a: 215, ..color };
    let radius = point_radius(options);
    let dot = Color {
        a: 190,
        ..Color::rgb(40, 40, 40)
    };
    let (mut higher_first, mut higher_second, mut equal) = (0usize, 0usize, 0usize);
    let mut ends = Vec::new();
    for (&a, &b) in first.values.iter().zip(&second.values) {
        if !a.is_finite() || !b.is_finite() {
            continue;
        }
        if !(place.axis.contains(a) && place.axis.contains(b)) {
            continue;
        }
        let color = if a > b {
            higher_first += 1;
            first.color
        } else if b > a {
            higher_second += 1;
            second.color
        } else {
            equal += 1;
            Color::grey(0.5)
        };
        let (start, end) = (
            place.point(from, a, horizontal),
            place.point(to, b, horizontal),
        );
        figure.line(&[start, end], Stroke::solid(faded(color), 0.9));
        ends.extend([start, end]);
    }
    // The points over the lines.
    for (x, y) in ends {
        figure.circle(x, y, radius, Some(dot), None);
    }
    let mut tooltip = format!(
        "{}\n{} pairs\nHigher in {}: {higher_first}\nHigher in {}: {higher_second}",
        feature.feature,
        higher_first + higher_second + equal,
        first.name,
        second.name,
    );
    if equal > 0 {
        tooltip.push_str(&format!("\nEqual: {equal}"));
    }
    let frame = place.frame;
    if horizontal {
        figure.region(
            frame.left,
            from,
            frame.width(),
            to - from,
            &feature.feature,
            tooltip,
        );
    } else {
        figure.region(
            from,
            frame.top,
            to - from,
            frame.height(),
            &feature.feature,
            tooltip,
        );
    }
}

/// The samples of a box as small, semi-transparent points spread across a
/// width of `spread` either side of its centre. Returns where each point
/// was drawn, with the index of its value.
fn draw_points(
    figure: &mut Figure,
    place: &BoxPlace,
    values: &[f64],
    spread: f64,
    seed: u64,
    options: &BoxOptions,
) -> Vec<(usize, f64, f64)> {
    let n = values.iter().filter(|v| v.is_finite()).count();
    let opacity = if n <= 30 {
        0.75
    } else {
        (0.75 * (30.0 / n as f64).sqrt()).max(0.12)
    };
    let fill = Color {
        a: (opacity * 255.0).round() as u8,
        ..Color::rgb(40, 40, 40)
    };
    let radius = point_radius(options);
    let mut drawn = Vec::new();
    let finite = values.iter().enumerate().filter(|(_, v)| v.is_finite());
    for (k, (index, &value)) in finite.enumerate() {
        if !place.axis.contains(value) {
            continue;
        }
        let (x, y) = place.point(
            place.centre + jitter(seed, k) * spread,
            value,
            options.horizontal,
        );
        figure.circle(x, y, radius, Some(fill), None);
        drawn.push((index, x, y));
    }
    drawn
}

/// The relative width (0 to 1, 1 at the widest) of a violin at evenly
/// spaced positions from the lowest to the highest of `positions`: a
/// Gaussian kernel density estimate with Silverman's bandwidth. The violin
/// ends at the lowest and highest sample, so it never reaches values no
/// sample has. `None` for fewer than two samples or samples all alike,
/// which have no shape to show.
pub(crate) fn violin_profile(positions: &[f64], steps: usize) -> Option<Vec<(f64, f64)>> {
    let n = positions.len();
    if n < 2 || steps < 2 {
        return None;
    }
    let mut sorted = positions.to_vec();
    sorted.sort_by(f64::total_cmp);
    let (low, high) = (sorted[0], sorted[n - 1]);
    if high <= low {
        return None;
    }
    let mean = sorted.iter().sum::<f64>() / n as f64;
    let sd = (sorted.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt();
    let iqr = quantile(&sorted, 0.75) - quantile(&sorted, 0.25);
    let spread = if iqr > 0.0 { sd.min(iqr / 1.34) } else { sd };
    let bandwidth = 0.9 * spread * (n as f64).powf(-0.2);
    let density: Vec<(f64, f64)> = (0..steps)
        .map(|step| {
            let at = low + (high - low) * step as f64 / (steps - 1) as f64;
            let sum: f64 = sorted
                .iter()
                .map(|v| (-0.5 * ((at - v) / bandwidth).powi(2)).exp())
                .sum();
            (at, sum)
        })
        .collect();
    let peak = density.iter().map(|(_, d)| *d).fold(0.0, f64::max);
    (peak > 0.0).then(|| density.into_iter().map(|(at, d)| (at, d / peak)).collect())
}

/// Quantile of sorted values by linear interpolation.
fn quantile(sorted: &[f64], q: f64) -> f64 {
    let position = q * (sorted.len() - 1) as f64;
    let (below, above) = (position.floor() as usize, position.ceil() as usize);
    sorted[below] + (sorted[above] - sorted[below]) * (position - below as f64)
}

/// Offsets from the centre line for points of radius `radius` at the given
/// positions along the value axis (in figure points), so that no two
/// overlap: each point, taken in order of position, goes as near the centre
/// as the points already placed allow (a beeswarm). If the swarm would be
/// wider than `limit` either side, every offset is scaled down to fit, and
/// points then overlap.
pub(crate) fn swarm_offsets(positions: &[f64], radius: f64, limit: f64) -> Vec<f64> {
    let mut order: Vec<usize> = (0..positions.len()).collect();
    order.sort_by(|&a, &b| positions[a].total_cmp(&positions[b]));
    let diameter = 2.0 * radius;
    let mut offsets = vec![0.0; positions.len()];
    let mut placed: Vec<usize> = Vec::new();
    for &index in &order {
        let at = positions[index];
        // Points near enough along the value axis to touch this one.
        let near: Vec<(f64, f64)> = placed
            .iter()
            .rev()
            .take_while(|&&other| at - positions[other] < diameter)
            .map(|&other| {
                let gap = at - positions[other];
                (offsets[other], (diameter * diameter - gap * gap).sqrt())
            })
            .collect();
        let free = |offset: f64| {
            near.iter()
                .all(|(other, reach)| (offset - other).abs() >= reach - 1e-9)
        };
        // The centre, or just beside one of the points in the way.
        let mut best = 0.0;
        if !free(0.0) {
            best = f64::INFINITY;
            for (other, reach) in &near {
                for candidate in [other - reach, other + reach] {
                    if candidate.abs() < f64::abs(best) && free(candidate) {
                        best = candidate;
                    }
                }
            }
        }
        offsets[index] = best;
        placed.push(index);
    }
    let widest = offsets.iter().fold(0.0f64, |w, o| w.max(o.abs()));
    if widest > limit && widest > 0.0 {
        for offset in &mut offsets {
            *offset *= limit / widest;
        }
    }
    offsets
}

/// Width of a notched box at its median, as a share of its full width.
const NOTCH_WAIST: f64 = 0.5;

/// One box (or violin, or swarm of points: `options.style`), with its
/// median, mean and tooltip. The points of its samples, where drawn, are
/// regions of their own, named by `samples` (in the order of `values`)
/// when it names them all.
#[allow(clippy::too_many_arguments)]
fn draw_box(
    figure: &mut Figure,
    place: &BoxPlace,
    color: Color,
    values: &[f64],
    samples: &[String],
    title: &str,
    seed: u64,
    options: &BoxOptions,
) {
    let Some(s) = box_stats(values) else { return };
    let horizontal = options.horizontal;
    let (c, half) = (place.centre, place.half);
    let black = Stroke::solid(Color::BLACK, 1.0);
    let point = |category: f64, value: f64| place.point(category, value, horizontal);
    let corners = |from: (f64, f64), to: (f64, f64)| {
        (
            from.0.min(to.0),
            from.1.min(to.1),
            (to.0 - from.0).abs(),
            (to.1 - from.1).abs(),
        )
    };
    // A position along the category axis and one along the value axis, the
    // latter already in figure points.
    let placed = |category: f64, along: f64| {
        if horizontal {
            (along, category)
        } else {
            (category, along)
        }
    };
    let along = |value: f64| place.scale.map(place.axis.coord(value));
    // The samples drawn one by one: those within the axis.
    // The samples drawn one by one: those within the axis, with the index
    // of each in `values`.
    let shown_at: Vec<usize> = (0..values.len())
        .filter(|&i| place.axis.contains(values[i]))
        .collect();
    let shown: Vec<f64> = shown_at.iter().map(|&i| values[i]).collect();
    // Where each sample's point was drawn, if they were, and its radius.
    let mut points: Vec<(usize, f64, f64)> = Vec::new();
    let mut point_size = point_radius(options);
    let notch = options
        .notches
        .then(|| crate::feature_plots::notch(values))
        .flatten()
        // Kept within the box.
        .map(|(low, high)| (low.max(s.q1), high.min(s.q3)));
    // Half the length of the line at the median.
    let mut median_half = half;

    match options.style {
        BoxStyle::Box => {
            let (bx, by, bw, bh) = corners(point(c - half, s.q1), point(c + half, s.q3));
            // Whiskers with caps.
            for (from, to) in [(s.q1, s.whisker_low), (s.q3, s.whisker_high)] {
                figure.line(&[point(c, from), point(c, to)], black);
                figure.line(
                    &[point(c - half / 2.0, to), point(c + half / 2.0, to)],
                    black,
                );
            }
            // The outline of a notched box: in at the median, by half the
            // box's width.
            let notched: Option<Vec<(f64, f64)>> = notch.map(|(low, high)| {
                let waist = half * NOTCH_WAIST;
                vec![
                    point(c - half, s.q1),
                    point(c - half, low),
                    point(c - waist, s.median),
                    point(c - half, high),
                    point(c - half, s.q3),
                    point(c + half, s.q3),
                    point(c + half, high),
                    point(c + waist, s.median),
                    point(c + half, low),
                    point(c + half, s.q1),
                ]
            });
            // A notched box is not convex, and is not star-shaped about
            // the mean of its corners (which the screen fills from) when
            // the median is near a quartile, so it is filled as its two
            // halves, either side of the median, which are convex.
            let outline =
                |figure: &mut Figure, fill: Option<Color>, stroke: Option<Stroke>| match &notched {
                    Some(points) => {
                        if let Some(fill) = fill {
                            let lower = [0, 1, 2, 7, 8, 9].map(|i| points[i]).to_vec();
                            let upper = [2, 3, 4, 5, 6, 7].map(|i| points[i]).to_vec();
                            for half in [lower, upper] {
                                figure.shapes.push(crate::figure::Shape::Polygon {
                                    points: half,
                                    fill: Some(fill),
                                    stroke: None,
                                });
                            }
                        }
                        if stroke.is_some() {
                            figure.shapes.push(crate::figure::Shape::Polygon {
                                points: points.clone(),
                                fill: None,
                                stroke,
                            });
                        }
                    }
                    None => figure.rect(bx, by, bw, bh, fill, stroke),
                };
            if notched.is_some() {
                median_half = half * NOTCH_WAIST;
            }
            if options.show_points {
                // The fill under the points, the outline over them.
                outline(figure, Some(color), None);
                points = draw_points(figure, place, values, half * 0.8, seed, options);
                outline(figure, None, Some(black));
            } else {
                outline(figure, Some(color), Some(black));
                if options.show_outliers {
                    for &outlier in s.outliers.iter().filter(|&&v| place.axis.contains(v)) {
                        let (px, py) = point(c, outlier);
                        let arm = 3.0;
                        figure.line(&[(px - arm, py), (px + arm, py)], black);
                        figure.line(&[(px, py - arm), (px, py + arm)], black);
                    }
                }
            }
        }
        BoxStyle::Violin => {
            // The outline is of the samples where they are drawn, so that
            // on a logarithmic axis it is the shape seen.
            let positions: Vec<f64> = shown.iter().map(|&v| along(v)).collect();
            if let Some(profile) = violin_profile(&positions, 80) {
                let mut ring: Vec<(f64, f64)> = profile
                    .iter()
                    .map(|&(at, width)| placed(c - half * width, at))
                    .collect();
                ring.extend(
                    profile
                        .iter()
                        .rev()
                        .map(|&(at, width)| placed(c + half * width, at)),
                );
                figure.area(vec![ring.clone()], color);
                ring.push(ring[0]);
                figure.line(&ring, black);
            }
            if options.show_points {
                points = draw_points(figure, place, values, half * 0.4, seed, options);
            }
            // A narrow box inside: whiskers without caps, the quartiles.
            let inner = (half * 0.16).clamp(1.5, 5.0);
            figure.line(&[point(c, s.whisker_low), point(c, s.whisker_high)], black);
            let (bx, by, bw, bh) = corners(point(c - inner, s.q1), point(c + inner, s.q3));
            figure.rect(bx, by, bw, bh, Some(Color::WHITE), Some(black));
            median_half = inner;
        }
        BoxStyle::Swarm => {
            let radius = point_radius(options) + 0.5;
            let positions: Vec<f64> = shown.iter().map(|&v| along(v)).collect();
            let offsets = swarm_offsets(&positions, radius, (half - radius).max(radius));
            let outline = Stroke::solid(Color::rgb(60, 60, 60), 0.4);
            for ((&at, offset), &index) in positions.iter().zip(offsets).zip(&shown_at) {
                let (x, y) = placed(c + offset, at);
                figure.circle(x, y, radius, Some(color), Some(outline));
                points.push((index, x, y));
            }
            point_size = radius;
        }
    }
    figure.line(
        &[
            point(c - median_half, s.median),
            point(c + median_half, s.median),
        ],
        if options.style == BoxStyle::Swarm {
            Stroke::solid(Color::BLACK, 1.5)
        } else {
            black
        },
    );
    let finite: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let mean = finite.iter().sum::<f64>() / finite.len() as f64;
    let off_axis = (place.axis.log && mean > 0.0 && mean.log10() < place.axis.ticks_min())
        || !place.axis.contains(mean);
    if options.show_averages && !off_axis {
        let (x, y) = point(c, mean);
        star(figure, x, y, 4.5f64.min(half * 0.9).max(2.0));
    }
    let zeros = finite.iter().filter(|&&v| v == 0.0).count();
    let mut tooltip = format!(
        "{title}\nMedian: {}\nMean: {}\nQuartiles: {} to {}\nSamples: {}",
        number(s.median),
        number(mean),
        number(s.q1),
        number(s.q3),
        finite.len()
    );
    if options.log_scale && zeros > 0 {
        tooltip.push_str(&format!("\nZeros: {zeros}"));
    }
    if let (true, Some((low, high))) = (options.notches, crate::feature_plots::notch(values)) {
        tooltip.push_str(&format!("\nNotch: {} to {}", number(low), number(high)));
    }
    let frame = place.frame;
    let item = title.lines().last().unwrap_or(title);
    if horizontal {
        figure.region(
            frame.left,
            c - half,
            frame.width(),
            2.0 * half,
            item,
            tooltip,
        );
    } else {
        figure.region(
            c - half,
            frame.top,
            2.0 * half,
            frame.height(),
            item,
            tooltip,
        );
    }
    // Each sample's point, over the box's region so that it answers where
    // it is drawn.
    if samples.len() == values.len() {
        let r = point_size + 1.0;
        for (index, x, y) in points {
            figure.sample_region(
                x - r,
                y - r,
                2.0 * r,
                2.0 * r,
                &samples[index],
                format!("{}\n{title}\n{}", samples[index], number(values[index])),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axes::group_color;
    use crate::feature_plots::{Field, Group, PairComparison};
    use crate::figure::{ItemKind, Region, Shape};
    use crate::p_values::PValueKind;

    /// The regions of features (boxes) or of samples (points).
    fn of_kind(figure: &Figure, kind: ItemKind) -> Vec<&Region> {
        figure.regions.iter().filter(|r| r.kind == kind).collect()
    }

    /// Number of the shapes that are points of samples.
    fn point_count(figure: &Figure) -> usize {
        figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Circle { stroke: None, .. }))
            .count()
    }

    fn feature(name: &str, scale: f64) -> FeatureData {
        FeatureData {
            feature: name.to_string(),
            field: Field::Proportion,
            groups: vec![
                Group {
                    name: "Horse".to_string(),
                    color: group_color(0),
                    samples: (0..6).map(|i| format!("H{i}")).collect(),
                    values: [0.0, 0.01, 0.05, 0.2, 1.0, 4.0]
                        .iter()
                        .map(|v| v * scale)
                        .collect(),
                },
                Group {
                    name: "Tapir".to_string(),
                    color: group_color(1),
                    samples: vec!["T1".into(), "T2".into()],
                    values: vec![2.0 * scale, 8.0 * scale],
                },
                Group {
                    name: "Ape".to_string(),
                    color: group_color(2),
                    samples: vec!["A1".into(), "A2".into(), "A3".into()],
                    values: vec![0.0, 0.0, 0.003 * scale],
                },
            ],
            p_value: Some("0.01".to_string()),
            p_value_kind: None,
            statistics: Vec::new(),
            value_label: None,
            paired: false,
            comparisons: Vec::new(),
        }
    }

    /// A feature whose groups have enough samples for boxes with
    /// whiskers, one with a sample far beyond them.
    fn boxes() -> FeatureData {
        let group = |name: &str, index: usize, values: &[f64]| Group {
            name: name.to_string(),
            color: group_color(index),
            samples: (0..values.len()).map(|i| format!("{name}{i}")).collect(),
            values: values.to_vec(),
        };
        FeatureData {
            feature: "Bacteroides".to_string(),
            field: Field::Proportion,
            groups: vec![
                group("A", 0, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 30.0]),
                group("B", 1, &[11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0]),
                group("C", 2, &[2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]),
            ],
            p_value: None,
            p_value_kind: None,
            statistics: Vec::new(),
            value_label: None,
            paired: false,
            comparisons: vec![
                PairComparison {
                    first: 0,
                    second: 1,
                    p_value: 0.001,
                    text: "0.001".to_string(),
                },
                PairComparison {
                    first: 0,
                    second: 2,
                    p_value: 0.6,
                    text: "0.600".to_string(),
                },
                PairComparison {
                    first: 1,
                    second: 2,
                    p_value: 0.02,
                    text: "0.020".to_string(),
                },
            ],
        }
    }

    /// The crosses of samples beyond the whiskers: two short lines each.
    fn crosses(figure: &Figure) -> usize {
        figure
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, Shape::Line { points, .. }
                    if points.len() == 2
                        && ((points[0].0 - points[1].0).abs() - 6.0).abs() < 1e-9
                        && points[0].1 == points[1].1)
            })
            .count()
    }

    #[test]
    fn outliers_can_be_hidden_and_boxes_notched() {
        let data = [boxes()];
        let figure = plot(&data, None, &BoxOptions::default());
        assert_eq!(crosses(&figure), 1);
        let hidden = BoxOptions {
            show_outliers: false,
            ..BoxOptions::default()
        };
        assert_eq!(crosses(&plot(&data, None, &hidden)), 0);

        // A notched box is a polygon of ten corners, in by half its width
        // at the median, and its tooltip gives the notch.
        let notched = BoxOptions {
            notches: true,
            // (The star at the mean is a polygon of ten corners too.)
            show_averages: false,
            ..BoxOptions::default()
        };
        let figure = plot(&data, None, &notched);
        let polygons: Vec<&Vec<(f64, f64)>> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Polygon { points, .. } if points.len() == 10 => Some(points),
                _ => None,
            })
            .collect();
        assert_eq!(polygons.len(), 3);
        let (full, waist) = (
            polygons[0][5].0 - polygons[0][0].0,
            polygons[0][7].0 - polygons[0][2].0,
        );
        assert!((waist - full * NOTCH_WAIST).abs() < 1e-9);
        assert!(figure.regions[1].tooltip.contains("Notch: "));
        // Group B: median 14.5, quartiles 12.75 and 16.25, eight samples.
        let (low, high) = crate::feature_plots::notch(&data[0].groups[1].values).unwrap();
        let half = 1.57 * 3.5 / 8f64.sqrt();
        assert!((low - (14.5 - half)).abs() < 1e-12 && (high - (14.5 + half)).abs() < 1e-12);
        assert!(!plot(&data, None, &BoxOptions::default()).regions[1]
            .tooltip
            .contains("Notch"));
    }

    #[test]
    fn a_notched_box_is_filled_in_pieces_the_screen_can_fill() {
        // The screen fills a polygon as a fan of triangles from the mean of
        // its corners. With the median near the lower quartile (and the
        // notch cut off there) that point lies above the notches, outside
        // what the fan needs, so the box is filled as its two halves.
        let mut data = boxes();
        data.groups[0].values = vec![0.0, 1.0, 1.0, 1.0, 1.2, 8.0, 9.0, 10.0];
        let area = |points: &[(f64, f64)]| -> f64 {
            (0..points.len())
                .map(|i| {
                    let (a, b) = (points[i], points[(i + 1) % points.len()]);
                    a.0 * b.1 - b.0 * a.1
                })
                .sum::<f64>()
                / 2.0
        };
        for horizontal in [false, true] {
            let options = BoxOptions {
                notches: true,
                show_averages: false,
                horizontal,
                ..BoxOptions::default()
            };
            let figure = plot(std::slice::from_ref(&data), None, &options);
            let (mut filled, mut outlines) = (Vec::new(), Vec::new());
            for shape in &figure.shapes {
                if let Shape::Polygon {
                    points,
                    fill,
                    stroke,
                } = shape
                {
                    if fill.is_some() {
                        assert!(stroke.is_none());
                        filled.push(points.clone());
                    } else {
                        assert!(stroke.is_some() && points.len() == 10);
                        outlines.push(points.clone());
                    }
                }
            }
            assert_eq!((filled.len(), outlines.len()), (6, 3));
            // Every triangle of the fan turns the same way.
            for points in &filled {
                let n = points.len() as f64;
                let centre = (
                    points.iter().map(|p| p.0).sum::<f64>() / n,
                    points.iter().map(|p| p.1).sum::<f64>() / n,
                );
                let turns: Vec<f64> = (0..points.len())
                    .map(|i| area(&[centre, points[i], points[(i + 1) % points.len()]]))
                    .collect();
                assert!(
                    turns.iter().all(|&t| t >= -1e-9) || turns.iter().all(|&t| t <= 1e-9),
                    "{points:?}"
                );
            }
            // The two halves of each box cover its outline.
            for (b, outline) in outlines.iter().enumerate() {
                let halves = area(&filled[2 * b]).abs() + area(&filled[2 * b + 1]).abs();
                assert!((halves - area(outline).abs()).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn limits_of_the_value_axis_cut_off_what_is_beyond() {
        let data = [boxes()];
        let limited = BoxOptions {
            value_limits: Some((0.0, 20.0)),
            ..BoxOptions::default()
        };
        let figure = plot(&data, None, &limited);
        let all = texts(&figure);
        assert!(all.contains(&"20".to_string()) && !all.contains(&"30".to_string()));
        // The sample at 30 is beyond the axis: no cross for it.
        assert_eq!(crosses(&figure), 0);
        // Nothing is drawn above the frame.
        let top = figure.regions[0].y;
        for shape in &figure.shapes {
            if let Shape::Line { points, .. } = shape {
                assert!(points.iter().all(|p| p.1 >= top - 1e-9), "{points:?}");
            }
        }
        // Limits the wrong way round are ignored.
        let wrong = BoxOptions {
            value_limits: Some((20.0, 0.0)),
            ..BoxOptions::default()
        };
        assert_eq!(
            plot(&data, None, &wrong),
            plot(&data, None, &BoxOptions::default())
        );
    }

    #[test]
    fn brackets_join_groups_that_differ() {
        let data = [boxes()];
        let plain = plot(&data, None, &BoxOptions::default());
        let bracketed = BoxOptions {
            show_brackets: true,
            ..BoxOptions::default()
        };
        let figure = plot(&data, None, &bracketed);
        // A and B (0.001) and B and C (0.02) differ at 0.05; they meet end
        // to end, so share a row. A and C (0.6) get no bracket.
        let brackets: Vec<&Vec<(f64, f64)>> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { points, .. } if points.len() == 4 => Some(points),
                _ => None,
            })
            .collect();
        assert_eq!(brackets.len(), 2);
        assert_eq!(brackets[0][1].1, brackets[1][1].1);
        let all = texts(&figure);
        assert!(all.contains(&"0.001".to_string()) && all.contains(&"0.020".to_string()));
        assert!(!all.contains(&"0.600".to_string()));
        // The boxes move down to make room: the brackets are above them.
        let median = |figure: &Figure| -> f64 {
            figure
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Rect {
                        y, fill: Some(_), ..
                    } => Some(*y),
                    _ => None,
                })
                .unwrap()
        };
        assert!(median(&figure) > median(&plain));
        assert!(brackets[0][1].1 < median(&figure));

        // Every pair: a third bracket, in a row of its own above.
        let every = BoxOptions {
            bracket_level: 1.0,
            ..bracketed.clone()
        };
        let figure = plot(&data, None, &every);
        let rows: Vec<f64> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { points, .. } if points.len() == 4 => Some(points[1].1),
                _ => None,
            })
            .collect();
        assert_eq!(rows.len(), 3);
        assert!(rows[2] < rows[0]);
        // Lying boxes have their brackets to the right.
        let lying = BoxOptions {
            horizontal: true,
            ..bracketed
        };
        let figure = plot(&data, None, &lying);
        assert_eq!(
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Line { points, .. } if points.len() == 4))
                .count(),
            2
        );
    }

    #[test]
    fn brackets_that_do_not_fit_are_left_out_with_a_note() {
        // Ten groups, every pair different: 45 brackets in many rows,
        // whose room would be more than the panel.
        let mut data = boxes();
        data.groups = (0..10)
            .map(|g| Group {
                name: format!("G{g}"),
                color: group_color(g),
                samples: (0..4).map(|i| format!("G{g}.{i}")).collect(),
                values: (0..4).map(|i| (g * 10 + i) as f64).collect(),
            })
            .collect();
        data.comparisons = (0..10)
            .flat_map(|a| (a + 1..10).map(move |b| (a, b)))
            .map(|(first, second)| PairComparison {
                first,
                second,
                p_value: 0.001,
                text: "0.001".to_string(),
            })
            .collect();
        let options = BoxOptions {
            show_brackets: true,
            ..BoxOptions::default()
        };
        let figure = plot(&[data], None, &options);
        let all = texts(&figure);
        let note = all
            .iter()
            .find(|t| t.contains("not fit"))
            .expect("a note of the brackets left out");
        assert!(note.ends_with("brackets do not fit; increase the figure size"));
        // The boxes keep more than half of the panel, the right way up:
        // the first group's box (values 0 to 3) is below the last's.
        let frame = &figure.regions[0];
        let boxes: Vec<(f64, f64)> = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect {
                    y,
                    height,
                    fill: Some(_),
                    ..
                } => Some((*y, *height)),
                _ => None,
            })
            .collect();
        assert!(boxes.len() >= 10);
        assert!(boxes.iter().all(|&(_, h)| h >= 0.0));
        assert!(boxes[0].0 > boxes[boxes.len() - 1].0);
        let lowest_bracket = figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { points, .. } if points.len() == 4 => Some(points[0].1),
                _ => None,
            })
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(lowest_bracket - frame.y <= BRACKET_SHARE * frame.height + 1e-9);
    }

    #[test]
    fn the_marker_size_is_the_area_of_the_points() {
        let data = [boxes()];
        let radius = |marker_size: f64| -> f64 {
            let options = BoxOptions {
                show_points: true,
                marker_size,
                ..BoxOptions::default()
            };
            plot(&data, None, &options)
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Circle {
                        radius,
                        stroke: None,
                        ..
                    } => Some(*radius),
                    _ => None,
                })
                .unwrap()
        };
        assert!((radius(16.0) - 2.0).abs() < 1e-12);
        assert!((radius(36.0) - 3.0).abs() < 1e-12);
    }

    /// A single box plot writes its p-value beside the title, or under it
    /// when the figure is too narrow for the two on one line; they never
    /// overlap.
    #[test]
    fn the_p_value_goes_under_a_title_it_would_run_into() {
        let name = "Methanolinea of the produced water";
        let place = |width: f64, height: f64| {
            let options = BoxOptions {
                width,
                height,
                ..BoxOptions::default()
            };
            let figure = plot(&[feature(name, 1.0)], None, &options);
            let at = |wanted: &str| {
                figure
                    .shapes
                    .iter()
                    .find_map(|s| match s {
                        Shape::Text { text, x, y, style } if text.contains(wanted) => {
                            Some((*x, *y, text::width(text, style.size), style.h_align))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{wanted} in {:?}", texts(&figure)))
            };
            (at(name), at("0.01"))
        };
        // Wide: on one line, the p-value at the right.
        let (title, p) = place(7.0, 5.0);
        assert_eq!(title.1, p.1);
        assert_eq!(p.3, HAlign::Right);
        assert!(title.0 + title.2 / 2.0 + TITLE_GAP <= p.0 - p.2 + 1e-9);
        // Narrow: the p-value centred on a line of its own, under the title.
        let (title, p) = place(3.0, 3.0);
        assert_eq!(p.3, HAlign::Center);
        assert_eq!(title.0, p.0);
        assert!(
            p.1 >= title.1 + BoxOptions::default().title_font_size,
            "{title:?} {p:?}"
        );
        // Both above the frame (the axis line's top end), the title within
        // the figure.
        assert!(title.1 - BoxOptions::default().title_font_size > 0.0);
    }

    /// The statistics of a test are written before its p-value: on its
    /// line above a single plot wide enough for both and on the line above
    /// it otherwise, as in panels, and a line each above the p-values of
    /// features side by side.
    #[test]
    fn the_statistics_of_a_test_go_before_its_p_value() {
        let (h, eta) = ("H = 5.213", "\u{3b7}\u{b2} = 0.268");
        let with = |name: &str| FeatureData {
            p_value: Some("0.012".to_string()),
            p_value_kind: Some(PValueKind::Corrected),
            statistics: vec![h.to_string(), eta.to_string()],
            ..feature(name, 1.0)
        };
        let at = |figure: &Figure, wanted: &str| -> Vec<(f64, f64)> {
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text { text, x, y, .. } if text == wanted => Some((*x, *y)),
                    _ => None,
                })
                .collect()
        };
        let sized = |width: f64, height: f64| BoxOptions {
            width,
            height,
            ..BoxOptions::default()
        };
        let p = "Corrected p-value = 0.012";

        // One plot, wide: a single line.
        let figure = plot(&[with("")], None, &sized(7.0, 5.0));
        assert_eq!(
            at(&figure, &format!("{h}, {eta}, {p}")).len(),
            1,
            "{:?}",
            texts(&figure)
        );
        // Narrow: the statistics on the line above the p-value.
        let figure = plot(&[with("")], None, &sized(2.5, 4.0));
        let (statistics, p_at) = (at(&figure, &format!("{h}, {eta}")), at(&figure, p));
        assert_eq!(
            (statistics.len(), p_at.len()),
            (1, 1),
            "{:?}",
            texts(&figure)
        );
        assert_eq!(statistics[0].0, p_at[0].0);
        assert!(statistics[0].1 < p_at[0].1);
        // They are shown and hidden with the p-value.
        let hidden = BoxOptions {
            show_p_value: false,
            ..sized(7.0, 5.0)
        };
        let figure = plot(&[with("")], None, &hidden);
        assert!(!texts(&figure).iter().any(|t| t.contains("H = ")));

        // Panels: the title, the statistics and the p-value, a line each.
        let two = [with("Equivita"), with("Tapirivita")];
        let panels = BoxOptions {
            layout: BoxLayout::Panels,
            ..sized(7.0, 5.0)
        };
        let figure = plot(&two, None, &panels);
        let (title, statistics, p_at) = (
            at(&figure, "Equivita"),
            at(&figure, &format!("{h}, {eta}")),
            at(&figure, p),
        );
        assert_eq!(
            (statistics.len(), p_at.len()),
            (2, 2),
            "{:?}",
            texts(&figure)
        );
        assert!(title[0].1 < statistics[0].1 && statistics[0].1 < p_at[0].1);
        let size = BoxOptions::default().p_value_font_size;
        assert!(statistics[0].1 - title[0].1 >= size && p_at[0].1 - statistics[0].1 >= size);

        // Side by side: the statistics a line each above the p-values,
        // which are named once.
        let figure = plot(&two, None, &sized(7.0, 5.0));
        let (hs, etas, ps, heading) = (
            at(&figure, h),
            at(&figure, eta),
            at(&figure, "0.012"),
            at(&figure, "Corrected p-values"),
        );
        assert_eq!(
            (hs.len(), etas.len(), ps.len()),
            (2, 2, 2),
            "{:?}",
            texts(&figure)
        );
        for i in 0..2 {
            assert_eq!((hs[i].0, etas[i].0), (ps[i].0, ps[i].0));
            assert!(hs[i].1 + size <= etas[i].1 && etas[i].1 + size <= heading[0].1);
            assert!(heading[0].1 + size <= ps[i].1);
            assert!(hs[i].1 - size > 0.0);
        }
        // A feature without them leaves its lines empty.
        let mixed = [with("Equivita"), feature("Tapirivita", 1.0)];
        let figure = plot(&mixed, None, &sized(7.0, 5.0));
        assert_eq!(at(&figure, h).len(), 1);

        // Lying down: beside each feature, the p-value last.
        let lying = BoxOptions {
            horizontal: true,
            ..sized(7.0, 5.0)
        };
        let figure = plot(&two, None, &lying);
        let (hs, etas, ps) = (at(&figure, h), at(&figure, eta), at(&figure, p));
        assert_eq!(
            (hs.len(), etas.len(), ps.len()),
            (2, 2, 2),
            "{:?}",
            texts(&figure)
        );
        for i in 0..2 {
            assert_eq!((hs[i].0, etas[i].0), (ps[i].0, ps[i].0));
            assert!(hs[i].1 < etas[i].1 && etas[i].1 < ps[i].1);
        }
        assert!(ps[0].1 < hs[1].1, "the lines of two features overlap");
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

    fn filled(figure: &Figure, color: Color) -> usize {
        figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Rect { fill: Some(c), .. } if *c == color))
            .count()
    }

    #[test]
    fn logarithmic_axis_with_zeros() {
        let axis = ValueAxis::new([0.0, 0.0012, 3.0], true).unwrap();
        assert!(axis.log);
        let labels: Vec<&str> = axis.ticks.iter().map(|t| t.1.as_str()).collect();
        assert_eq!(labels, ["0", "0.001", "0.01", "0.1", "1", "10"]);
        assert_eq!(axis.max, 1.0);
        let zero = axis.zero.unwrap();
        assert!(zero < -3.0 && axis.min < zero);
        assert!(axis.break_at.unwrap() > zero && axis.break_at.unwrap() < -3.0);
        assert_eq!(axis.coord(0.0), zero);
        assert!((axis.coord(0.01) + 2.0).abs() < 1e-12);
        // Without zeros the axis starts at the power of ten below the data.
        let axis = ValueAxis::new([0.02, 0.5], true).unwrap();
        assert_eq!((axis.min, axis.max, axis.zero), (-2.0, 0.0, None));
        // Exact powers of ten are not pushed out to the next one.
        let axis = ValueAxis::new([0.001, 10.0], true).unwrap();
        assert_eq!((axis.min, axis.max), (-3.0, 1.0));
        // A linear axis is that of STAMP v2.
        let axis = ValueAxis::new([10.0, 34.0], false).unwrap();
        assert_eq!((axis.min, axis.max), (10.0, 35.0));
        assert!(ValueAxis::new([f64::NAN], true).is_none());
    }

    #[test]
    fn limits_of_a_logarithmic_axis_keep_it_the_right_way_up() {
        // Zeros, and an upper limit below the smallest positive value: the
        // zero line and the break go below the lowest power drawn.
        let axis = ValueAxis::with_limits([0.0, 0.5, 3.0], true, Some((0.0, 0.01))).unwrap();
        assert_eq!(axis.max, -2.0);
        let zero = axis.zero.unwrap();
        let lowest = axis.ticks_min();
        assert!(axis.min < zero && zero < axis.break_at.unwrap());
        assert!(axis.break_at.unwrap() < lowest && lowest < axis.max);
        // Limits that are not finite are ignored, as limits the wrong way
        // round are.
        let values = [1.0, 2.0, 30.0];
        let auto = ValueAxis::new(values, false);
        for limits in [
            (0.0, f64::INFINITY),
            (f64::NAN, 3.0),
            (f64::NEG_INFINITY, 0.0),
        ] {
            assert_eq!(ValueAxis::with_limits(values, false, Some(limits)), auto);
            assert_eq!(
                ValueAxis::with_limits(values, true, Some(limits)),
                ValueAxis::new(values, true)
            );
        }
    }

    #[test]
    fn group_orders() {
        let data = [feature("Equivita", 1.0)];
        let names = |order: &[usize]| -> Vec<String> {
            order
                .iter()
                .map(|&g| data[0].groups[g].name.clone())
                .collect()
        };
        assert_eq!(
            names(&group_order(&data, None, GroupOrder::AsGiven, &[])),
            ["Horse", "Tapir", "Ape"]
        );
        // As listed: the groups the list names in its order, then the
        // others as they come. Only the given order follows the list.
        let list = ["Ape".to_string(), "Zebra".into(), "Horse".into()];
        assert_eq!(
            names(&group_order(&data, None, GroupOrder::AsGiven, &list)),
            ["Ape", "Horse", "Tapir"]
        );
        let list = ["Tapir".to_string()];
        assert_eq!(
            names(&group_order(&data, None, GroupOrder::AsGiven, &list)),
            ["Tapir", "Horse", "Ape"]
        );
        assert_eq!(
            names(&group_order(&data, None, GroupOrder::Category, &list)),
            ["Tapir", "Horse", "Ape"]
        );
        for sorted in [GroupOrder::Alphabetical, GroupOrder::Median] {
            assert_eq!(
                group_order(&data, None, sorted, &list),
                group_order(&data, None, sorted, &[])
            );
        }
        assert_eq!(
            names(&group_order(&data, None, GroupOrder::Alphabetical, &[])),
            ["Ape", "Horse", "Tapir"]
        );
        // Medians: Horse 0.125, Tapir 5, Ape 0.
        assert_eq!(
            names(&group_order(&data, None, GroupOrder::Median, &[])),
            ["Tapir", "Horse", "Ape"]
        );
        let categories = [
            "Perissodactyla".to_string(),
            "Perissodactyla".into(),
            "Primates".into(),
        ];
        assert_eq!(
            names(&group_order(
                &data,
                Some(&categories),
                GroupOrder::Category,
                &[]
            )),
            ["Horse", "Tapir", "Ape"]
        );
        let categories = ["b".to_string(), "c".into(), "a".into()];
        assert_eq!(
            names(&group_order(
                &data,
                Some(&categories),
                GroupOrder::Category,
                &[]
            )),
            ["Ape", "Horse", "Tapir"]
        );
        // Without categories, as given.
        assert_eq!(
            names(&group_order(&data, None, GroupOrder::Category, &[])),
            ["Horse", "Tapir", "Ape"]
        );
    }

    #[test]
    fn grouped_boxes_for_several_features() {
        let data = [
            feature("Equivita", 1.0),
            feature("Tapirivita", 0.1),
            feature("Gorillivita", 0.01),
        ];
        let options = BoxOptions {
            log_scale: true,
            show_group_sizes: true,
            ..BoxOptions::default()
        };
        let figure = plot(&data, None, &options);
        // A box per feature and group, plus a legend swatch per group.
        assert_eq!(filled(&figure, group_color(0)), 4);
        assert_eq!(figure.regions.len(), 9);
        assert!(figure.regions[0].tooltip.starts_with("Equivita\nHorse\n"));
        let texts = texts(&figure);
        for wanted in [
            "Equivita",
            "Gorillivita",
            "Horse (6)",
            "Tapir (2)",
            "0",
            "0.001",
            "p = 0.01",
        ] {
            assert!(
                texts.iter().any(|t| t == wanted),
                "missing {wanted} in {texts:?}"
            );
        }
        // Zeros are counted in the tooltip.
        assert!(figure.regions[0].tooltip.contains("Zeros: 1"));
        // p-values of an analysis: their name once above the features, the
        // value above each; lying down, the whole text beside each.
        let named: Vec<FeatureData> = data
            .iter()
            .map(|f| FeatureData {
                p_value_kind: Some(PValueKind::Corrected),
                statistics: Vec::new(),
                ..f.clone()
            })
            .collect();
        let texts = texts_of(&plot(&named, None, &options));
        assert_eq!(
            texts.iter().filter(|t| *t == "Corrected p-values").count(),
            1
        );
        // Each feature's value (one more "0.01" is a tick of the axis), and no
        // value with its name.
        assert_eq!(
            texts.iter().filter(|t| *t == "0.01").count(),
            data.len() + 1
        );
        assert!(!texts.iter().any(|t| t.ends_with("p-value = 0.01")));
        let lying = texts_of(&plot(
            &named,
            None,
            &BoxOptions {
                horizontal: true,
                ..options.clone()
            },
        ));
        assert!(lying.iter().any(|t| t == "Corrected p-value = 0.01"));
        assert!(!lying.iter().any(|t| t == "Corrected p-values"));
        // Lying down, the same boxes.
        let lying = plot(
            &data,
            None,
            &BoxOptions {
                horizontal: true,
                ..options.clone()
            },
        );
        assert_eq!(lying.regions.len(), 9);
        let r = &lying.regions[0];
        assert!(r.width > r.height);
    }

    #[test]
    fn one_panel_per_feature() {
        let data = [
            feature("Equivita", 1.0),
            feature("Tapirivita", 0.1),
            feature("Gorillivita", 0.01),
        ];
        let options = BoxOptions {
            layout: BoxLayout::Panels,
            show_points: true,
            ..BoxOptions::default()
        };
        let figure = plot(&data, None, &options);
        let (boxes, points) = (
            of_kind(&figure, ItemKind::Feature),
            of_kind(&figure, ItemKind::Sample),
        );
        assert_eq!(boxes.len(), 9);
        // Every sample is a point: 11 per feature, each a region of its
        // sample, which answers over the box.
        assert_eq!(point_count(&figure), 33);
        assert_eq!(points.len(), 33);
        assert_eq!(points[0].item, "H0");
        assert!(points[0].tooltip.starts_with("H0\nEquivita\nHorse\n"));
        let (x, y) = (
            points[0].x + points[0].width / 2.0,
            points[0].y + points[0].height / 2.0,
        );
        assert_eq!(figure.region_at(x, y).unwrap().item, "H0");
        // No crosses for outliers when the points are drawn.
        let texts = texts(&figure);
        assert_eq!(texts.iter().filter(|t| *t == "Horse").count(), 3);
        assert_eq!(texts.iter().filter(|t| *t == "p = 0.01").count(), 3);
        // Independent axes: each panel ends at its own largest value.
        let shared_top = |figure: &Figure| texts_of(figure).contains(&"8".to_string());
        assert!(shared_top(&figure));
        let independent = plot(
            &data,
            None,
            &BoxOptions {
                shared_axis: false,
                ..options.clone()
            },
        );
        assert!(texts_of(&independent)
            .iter()
            .any(|t| t == "0.08" || t == "0.080"));
        let lying = plot(
            &data,
            None,
            &BoxOptions {
                horizontal: true,
                ..options
            },
        );
        assert_eq!(point_count(&lying), 33);
    }

    fn texts_of(figure: &Figure) -> Vec<String> {
        texts(figure)
    }

    #[test]
    fn violins_show_the_distribution_and_swarms_every_sample() {
        let data = [feature("Equivita", 1.0)];
        let styled = |style: BoxStyle, show_points: bool| {
            plot(
                &data,
                None,
                &BoxOptions {
                    style,
                    show_points,
                    ..BoxOptions::default()
                },
            )
        };
        let areas = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Area { .. }))
                .count()
        };
        let outlined_points = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .filter(|s| {
                    matches!(
                        s,
                        Shape::Circle {
                            stroke: Some(_),
                            ..
                        }
                    )
                })
                .count()
        };
        let samples: usize = data[0].groups.iter().map(|g| g.values.len()).sum();

        // Boxes: neither outlines of distributions nor a point per sample.
        let boxes = styled(BoxStyle::Box, false);
        assert_eq!((areas(&boxes), outlined_points(&boxes)), (0, 0));

        // A violin for each group with samples that differ, and the
        // samples as points on it only when asked.
        let groups = data[0]
            .groups
            .iter()
            .filter(|g| g.values.len() >= 2)
            .count();
        let violins = styled(BoxStyle::Violin, false);
        assert_eq!(areas(&violins), groups);
        assert_eq!(point_count(&violins), 0);
        assert_eq!(point_count(&styled(BoxStyle::Violin, true)), samples);

        // A swarm: a point for every sample, and no box or violin.
        let swarm = styled(BoxStyle::Swarm, false);
        assert_eq!(outlined_points(&swarm), samples);
        assert_eq!(of_kind(&swarm, ItemKind::Sample).len(), samples);
        assert_eq!(areas(&swarm), 0);
        // The same groups, tooltips and axis whatever the style.
        for figure in [&violins, &swarm] {
            let groups = of_kind(figure, ItemKind::Feature);
            assert_eq!(groups.len(), boxes.regions.len());
            assert_eq!(groups[0].tooltip, boxes.regions[0].tooltip);
            assert_eq!(texts(figure), texts(&boxes));
        }
    }

    #[test]
    fn a_violin_is_widest_where_the_samples_are() {
        // Samples crowded near 0 and a few near 10.
        let positions = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 9.5, 10.0];
        let profile = violin_profile(&positions, 101).unwrap();
        // From the lowest to the highest sample, and no further.
        assert_eq!(profile[0].0, 0.0);
        assert_eq!(profile[100].0, 10.0);
        assert!(profile.iter().all(|(_, w)| (0.0..=1.0).contains(w)));
        let widest = profile.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        assert_eq!(widest.1, 1.0);
        assert!(widest.0 < 1.0, "{widest:?}");
        // Narrow in the gap, wider again at the far samples.
        let width_at = |at: usize| profile[at].1;
        assert!(width_at(50) < 0.05);
        assert!(width_at(98) > width_at(50));
        // Nothing to show for one sample, or samples all alike.
        assert!(violin_profile(&[1.0], 50).is_none());
        assert!(violin_profile(&[2.0, 2.0, 2.0], 50).is_none());
    }

    #[test]
    fn swarm_points_do_not_overlap_until_there_is_no_room() {
        let radius = 1.0;
        // Ten points at the same value and two apart from them.
        let mut positions = vec![5.0; 10];
        positions.extend([20.0, 40.0]);
        let offsets = swarm_offsets(&positions, radius, 100.0);
        // A point alone sits on the centre line.
        assert_eq!(offsets[10], 0.0);
        assert_eq!(offsets[11], 0.0);
        // The ten are side by side, a diameter apart, about the centre.
        let mut row: Vec<f64> = offsets[..10].to_vec();
        row.sort_by(f64::total_cmp);
        assert!(row.windows(2).all(|w| (w[1] - w[0] - 2.0).abs() < 1e-9));
        assert!(row[0] < 0.0 && row[9] > 0.0);
        // No two points anywhere overlap.
        for i in 0..positions.len() {
            for j in 0..i {
                let apart = (positions[i] - positions[j]).hypot(offsets[i] - offsets[j]);
                assert!(apart >= 2.0 * radius - 1e-9, "{i} and {j}");
            }
        }
        // Points close in value, but not equal, are nudged apart too.
        let near = swarm_offsets(&[0.0, 1.0], radius, 100.0);
        assert_eq!(near[0], 0.0);
        assert!((near[1].abs() - 3f64.sqrt()).abs() < 1e-9);
        // Without room for the swarm, it is squeezed to fit.
        let squeezed = swarm_offsets(&positions, radius, 4.0);
        assert!(squeezed.iter().all(|o| o.abs() <= 4.0 + 1e-9));
        assert!(squeezed.iter().any(|o| (o.abs() - 4.0).abs() < 1e-9));
    }

    #[test]
    fn one_feature_is_the_classic_box_plot_on_any_axis() {
        let data = [feature("Equivita", 1.0)];
        let linear = plot(&data, None, &BoxOptions::default());
        assert_eq!(linear.regions.len(), 3);
        assert_eq!(linear.regions[0].tooltip.lines().next(), Some("Horse"));
        let log = plot(
            &data,
            None,
            &BoxOptions {
                log_scale: true,
                ..BoxOptions::default()
            },
        );
        assert!(texts(&log).iter().any(|t| t == "0.001"));
        // The quartiles do not depend on the axis.
        assert_eq!(
            linear.regions[0].tooltip,
            log.regions[0].tooltip.replace("\nZeros: 1", "")
        );
        // A broken axis: a white gap on the axis line.
        assert!(log.shapes.iter().any(|s| matches!(
            s,
            Shape::Rect {
                fill: Some(Color::WHITE),
                stroke: None,
                ..
            }
        )));
        assert!(!linear.shapes.iter().any(|s| matches!(
            s,
            Shape::Rect {
                fill: Some(Color::WHITE),
                stroke: None,
                ..
            }
        )));
    }

    #[test]
    fn paired_samples_are_joined_between_the_boxes() {
        let paired = |name: &str| FeatureData {
            feature: name.to_string(),
            field: Field::Proportion,
            groups: vec![
                Group {
                    name: "Downstream".to_string(),
                    color: group_color(0),
                    samples: (0..4).map(|i| format!("D{i}")).collect(),
                    values: vec![2.0, 3.0, 1.0, 5.0],
                },
                Group {
                    name: "Upstream".to_string(),
                    color: group_color(1),
                    samples: (0..4).map(|i| format!("U{i}")).collect(),
                    values: vec![1.0, 1.5, 4.0, 5.0],
                },
            ],
            p_value: None,
            p_value_kind: None,
            statistics: Vec::new(),
            value_label: None,
            paired: true,
            comparisons: Vec::new(),
        };
        let options = BoxOptions {
            show_pairs: true,
            ..BoxOptions::default()
        };
        let lines_of = |figure: &Figure, color: Color| {
            figure
                .shapes
                .iter()
                .filter(
                    |s| matches!(s, Shape::Line { stroke, .. } if stroke.color == Color { a: 215, ..color }),
                )
                .count()
        };
        let figure = plot(&[paired("Nitrospiraceae")], None, &options);
        // A line per pair in the color of the higher group; grey for a tie.
        assert_eq!(lines_of(&figure, group_color(0)), 2);
        assert_eq!(lines_of(&figure, group_color(1)), 1);
        assert_eq!(lines_of(&figure, Color::grey(0.5)), 1);
        assert_eq!(point_count(&figure), 8);
        let between = figure
            .regions
            .iter()
            .find(|r| r.item == "Nitrospiraceae")
            .expect("a region between the boxes");
        assert_eq!(
            between.tooltip,
            "Nitrospiraceae\n4 pairs\nHigher in Downstream: 2\nHigher in Upstream: 1\nEqual: 1"
        );
        // The lines lie between the boxes, which keep their own regions.
        let boxes: Vec<&crate::figure::Region> = figure
            .regions
            .iter()
            .filter(|r| r.item != "Nitrospiraceae")
            .collect();
        assert_eq!(boxes.len(), 2);
        assert!(boxes[0].x + boxes[0].width < between.x);
        assert!(between.x + between.width < boxes[1].x);

        // Without the option, or for samples that are not paired, the plot
        // is the ordinary box plot.
        let plain = plot(&[paired("Nitrospiraceae")], None, &BoxOptions::default());
        assert_eq!(point_count(&plain), 0);
        assert_eq!(plain.regions.len(), 2);
        let mut unpaired = paired("Nitrospiraceae");
        unpaired.paired = false;
        assert_eq!(plot(&[unpaired], None, &options), plain);

        // Several features get a panel each, whatever the layout, and the
        // lines follow the boxes when they lie down.
        let two = [paired("Nitrospiraceae"), paired("Hyphomicrobiaceae")];
        let figure = plot(&two, None, &options);
        assert_eq!(point_count(&figure), 16);
        assert_eq!(figure.regions.len(), 6);
        let lying = plot(
            &two[..1],
            None,
            &BoxOptions {
                horizontal: true,
                ..options.clone()
            },
        );
        let between = lying
            .regions
            .iter()
            .find(|r| r.item == "Nitrospiraceae")
            .unwrap();
        assert!(between.height < between.width);
        assert_eq!(point_count(&lying), 8);
    }

    #[test]
    fn long_slanted_names_stay_inside_the_figure() {
        let long = "Glacier-fed stream sediment of the far north";
        // Where the text starts (its left end), for a name written at 45
        // degrees ending at its tick.
        let start = |figure: &Figure, name: &str| -> f64 {
            figure
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { x, text, style, .. } if text.starts_with(name) => {
                        assert_eq!(style.rotation, 45.0, "{text}");
                        Some(x - text::width(text, style.size) * std::f64::consts::FRAC_1_SQRT_2)
                    }
                    _ => None,
                })
                .unwrap()
        };
        let padding = 0.25 * INCH;
        // The long name first, where it would reach furthest, and second,
        // where it would still reach past a short first name.
        for place in [0, 1] {
            let mut one = feature("Equivita", 1.0);
            // Seven groups, for slots narrow enough that the second name
            // reaches as far as the first.
            for k in 3..7 {
                let mut group = one.groups[1].clone();
                group.name = format!("G{k}");
                group.color = group_color(k);
                one.groups.push(group);
            }
            one.groups[place].name = long.to_string();
            let mut panels = vec![one.clone(); 4];
            for (k, feature) in panels.iter_mut().enumerate() {
                feature.feature = format!("F{k}");
            }
            // One feature, then one panel per feature in two columns.
            let figure = plot(std::slice::from_ref(&one), None, &BoxOptions::default());
            let left = start(&figure, long);
            assert!(left >= padding - 1e-6, "{place}: {left}");
            let options = BoxOptions {
                layout: BoxLayout::Panels,
                ..BoxOptions::default()
            };
            let figure = plot(&panels, None, &options);
            let left = start(&figure, long);
            // The panels are narrow enough that the name sets the margin.
            assert!((left - padding).abs() < 1e-6, "{place}: {left}");
            // Several features side by side: the features are named below.
            let mut data = [
                feature("Equivita", 1.0),
                feature("Tapirivita", 0.1),
                feature("Gorillivita", 0.01),
            ];
            data[place].feature = long.to_string();
            let figure = plot(&data, None, &BoxOptions::default());
            let left = start(&figure, long);
            assert!(left >= padding - 1e-6, "{place}: {left}");
            if place == 0 {
                assert!((left - padding).abs() < 1e-6, "{left}");
            }
        }
    }

    /// The names beneath the boxes are at the angle chosen, whether or
    /// not they would fit level, and stay inside the figure; boxes on their
    /// sides keep their names level beside them.
    #[test]
    fn names_beneath_the_boxes_take_the_angle_chosen() {
        let long = "Glacier-fed stream sediment of the far north";
        let mut one = feature("Equivita", 1.0);
        one.groups[0].name = long.to_string();
        let short = one.groups[1].name.clone();
        let written = |options: &BoxOptions, name: &str| -> (f64, f64, f64) {
            let figure = plot(std::slice::from_ref(&one), None, options);
            figure
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text {
                        x, y, text, style, ..
                    } if text.starts_with(name) => {
                        let cos = style.rotation.to_radians().cos();
                        let start = if style.rotation > 0.0 && style.rotation < 90.0 {
                            x - text::width(text, style.size) * cos
                        } else {
                            *x
                        };
                        Some((style.rotation, start, *y))
                    }
                    _ => None,
                })
                .unwrap()
        };
        let at = |angle: Option<f64>| BoxOptions {
            label_angle: angle,
            ..BoxOptions::default()
        };
        // Automatic: the long name does not fit level, so both are slanted.
        assert_eq!(written(&at(None), &short).0, 45.0);
        for angle in [0.0, 20.0, 60.0, 90.0] {
            let (rotation, start, _) = written(&at(Some(angle)), long);
            assert_eq!(rotation, angle);
            assert_eq!(written(&at(Some(angle)), &short).0, angle);
            assert!(start >= 0.25 * INCH - 1e-6, "{angle}: {start}");
        }
        // Steeper names take more room below the boxes.
        let tick_y = |angle: f64| written(&at(Some(angle)), &short).2;
        assert!(tick_y(60.0) < tick_y(20.0));
        // Lying down, the names are level beside the boxes.
        let lying = BoxOptions {
            horizontal: true,
            ..at(Some(60.0))
        };
        assert_eq!(written(&lying, &short).0, 0.0);
    }

    #[test]
    fn mismatched_or_empty_features() {
        let mut other = feature("B", 1.0);
        other.groups.pop();
        let figure = plot(&[feature("A", 1.0), other], None, &BoxOptions::default());
        assert!(texts(&figure)[0].contains("different groups"));
        assert_eq!(texts(&plot(&[], None, &BoxOptions::default())), [NOTHING]);
    }
}

/// The reader of the reference values that the tests of stamp-core use;
/// `scatter.rs` takes it from here.
#[cfg(test)]
#[path = "../../stamp-core/tests/reference_support/mod.rs"]
pub(crate) mod reference_support;

/// The violin's density estimate against R and SciPy. The reference values
/// are in `tests/reference/values/python_plot.json` (written by
/// `tests/reference/cases_python.py`, which names the versions); the test
/// is here because `violin_profile` is not public.
#[cfg(test)]
mod reference_tests {
    use super::reference_support::{Suite, Tol};
    use super::violin_profile;

    #[test]
    fn violin_profile_is_a_gaussian_kernel_density_with_rs_bandwidth() {
        let mut suite = Suite::load("python_plot.json");
        suite.each("violin_profile", |suite, case| {
            let values = case.input_vec("values");
            for steps in case.input_vec("steps") {
                let steps = steps as usize;
                let ours = violin_profile(&values, steps);
                if !case.ran() {
                    // A single value, or values all alike (R's bandwidth is
                    // then a made-up one): no shape to show.
                    suite.holds(
                        case,
                        "one value, or no variation: no profile",
                        ours.is_none(),
                    );
                    continue;
                }
                let Some(ours) = ours else {
                    suite.holds(case, "STAMP gives no profile", false);
                    continue;
                };
                let (at, width): (Vec<f64>, Vec<f64>) = ours.into_iter().unzip();
                let scale = values.iter().fold(0.0f64, |a, b| a.max(b.abs()));
                suite.close_all(
                    case,
                    &format!("positions ({steps} steps)"),
                    &at,
                    &case.expected_vec(&format!("at_{steps}")),
                    Tol::new(0.0, 1e-12 * scale),
                );
                // The estimate itself: a Gaussian kernel of R's bandwidth
                // (bw.nrd0, Silverman's rule) on every value, summed by
                // SciPy's gaussian_kde at the same positions. Widths are
                // relative to the widest, and sums of exponentials.
                suite.close_all(
                    case,
                    &format!("relative width ({steps} steps)"),
                    &width,
                    &case.expected_vec(&format!("relative_width_{steps}")),
                    Tol::new(1e-9, 1e-12),
                );
                // R's own density() bins the values on a grid of 512
                // points and smooths with a Fourier transform, so it is
                // approximate: within 0.2% of the peak (0.13% at worst here) while the grid
                // is finer than the bandwidth, and not comparable when it
                // is not (an extreme outlier stretches the grid).
                let (low, high) = (at[0], at[steps - 1]);
                if (high - low) / 511.0 < 0.5 * case.expected("bandwidth") {
                    suite.close_all(
                        case,
                        &format!("relative width against R's density() ({steps} steps)"),
                        &width,
                        &case.expected_vec(&format!("relative_width_r_density_{steps}")),
                        Tol::new(0.0, R_DENSITY),
                    );
                }
            }
        });
        suite.finish();
    }

    /// How closely R's binned `density()` follows the exact estimate.
    const R_DENSITY: f64 = 2e-3;
}
