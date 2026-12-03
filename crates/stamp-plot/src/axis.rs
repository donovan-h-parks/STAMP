//! Axis scales, tick positions and tick labels.

/// Maps data values linearly onto a span of the figure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearScale {
    pub data_min: f64,
    pub data_max: f64,
    pub start: f64,
    pub end: f64,
}

impl LinearScale {
    /// Map `data_min..data_max` onto `start..end` (which may run backwards,
    /// as for a y axis that grows upwards).
    pub fn new(data_min: f64, data_max: f64, start: f64, end: f64) -> LinearScale {
        LinearScale {
            data_min,
            data_max,
            start,
            end,
        }
    }

    pub fn map(&self, value: f64) -> f64 {
        let span = self.data_max - self.data_min;
        if span == 0.0 {
            return (self.start + self.end) / 2.0;
        }
        self.start + (value - self.data_min) / span * (self.end - self.start)
    }
}

/// A step of 1, 2 or 5 times a power of ten that divides `min..max` into at
/// most `max_intervals` intervals.
fn nice_step(min: f64, max: f64, max_intervals: usize) -> f64 {
    let range = max - min;
    if !(range.is_finite() && range > 0.0) {
        return 1.0;
    }
    let raw = range / max_intervals as f64;
    let magnitude = 10f64.powf(raw.log10().floor());
    for multiple in [1.0, 2.0, 5.0, 10.0] {
        let step = multiple * magnitude;
        // Allow for rounding when the range is an exact multiple.
        if step * max_intervals as f64 >= range * (1.0 - 1e-10) {
            return step;
        }
    }
    10.0 * magnitude
}

/// Custom limits of an axis if they can be used: finite, and the upper
/// above the lower.
pub fn usable_limits(limits: Option<(f64, f64)>) -> Option<(f64, f64)> {
    limits.filter(|(low, high)| low.is_finite() && high.is_finite() && high > low)
}

/// The most ticks [`Ticks::within`] places.
pub const MAX_TICKS: usize = 1000;

/// Tick positions for an axis, and its limits widened to the nearest ticks.
#[derive(Debug, Clone, PartialEq)]
pub struct Ticks {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub positions: Vec<f64>,
}

impl Ticks {
    /// Ticks at round numbers, with the axis limits widened so that the data
    /// range `min..max` ends on ticks. This is how STAMP v2's plots chose
    /// their limits.
    pub fn covering(min: f64, max: f64) -> Ticks {
        let (mut min, mut max) = if min <= max { (min, max) } else { (max, min) };
        if !(min.is_finite() && max.is_finite() && (max - min).is_finite()) {
            (min, max) = (0.0, 1.0);
        }
        if min == max {
            // A single value: centre it in a small range.
            let pad = if min == 0.0 { 1.0 } else { min.abs() * 0.1 };
            min -= pad;
            max += pad;
        }
        let mut step = nice_step(min, max, 9);
        // Widening to tick boundaries can add intervals; use a coarser step
        // if that leaves too many.
        loop {
            let low = (min / step + 1e-10).floor() * step;
            let high = (max / step - 1e-10).ceil() * step;
            let intervals = ((high - low) / step).round() as usize;
            if intervals <= 9 {
                return Ticks::within(low, high, step);
            }
            step = nice_step(low, high, 9).max(step * 2.0);
        }
    }

    /// Ticks at multiples of `step` inside fixed limits; none if the
    /// limits are not finite, or would need more than [`MAX_TICKS`].
    pub fn within(min: f64, max: f64, step: f64) -> Ticks {
        let first = (min / step - 1e-9).ceil();
        let last = (max / step + 1e-9).floor();
        let positions = if first.is_finite()
            && last.is_finite()
            && step > 0.0
            && last - first < MAX_TICKS as f64
        {
            (first as i64..=last as i64)
                .map(|i| i as f64 * step)
                .collect()
        } else {
            Vec::new()
        };
        Ticks {
            min,
            max,
            step,
            positions,
        }
    }

    /// Ticks at round numbers inside fixed limits, without widening them.
    pub fn inside(min: f64, max: f64) -> Ticks {
        Ticks::within(min, max, nice_step(min, max, 9))
    }

    /// Labels for the ticks, with just enough decimals for the step.
    pub fn labels(&self) -> Vec<String> {
        let decimals = if self.step >= 1.0 || self.step <= 0.0 {
            0
        } else {
            // 0.5 -> 1, 0.25 -> 2, 0.002 -> 3
            let mut decimals = (-self.step.log10()).ceil() as usize;
            let scaled = self.step * 10f64.powi(decimals as i32);
            if (scaled - scaled.round()).abs() > 1e-6 {
                decimals += 1;
            }
            decimals.min(12)
        };
        self.positions
            .iter()
            .map(|&p| format_tick(p, decimals))
            .collect()
    }
}

/// Format a tick value with a fixed number of decimals and a true minus sign.
pub fn format_tick(value: f64, decimals: usize) -> String {
    let value = if value == 0.0 { 0.0 } else { value }; // avoid "-0"
    let text = format!("{value:.decimals$}");
    match text.strip_prefix('-') {
        Some(rest) if rest.chars().any(|c| c != '0' && c != '.') => format!("\u{2212}{rest}"),
        Some(rest) => rest.to_string(),
        None => text,
    }
}

/// `mantissa` times ten to the power `k`, written as a plain decimal with
/// just enough decimals: `format_power(1.0, -3)` is "0.001",
/// `format_power(5.0, 1)` is "50". Above a million or below a millionth it
/// is written as "1e9" or "2e−7" rather than a long run of zeros.
pub fn format_power(mantissa: f64, k: i32) -> String {
    if k > 6 {
        return format!("{mantissa}e{k}");
    }
    if k < -6 {
        return format!("{mantissa}e\u{2212}{}", -i64::from(k));
    }
    let value = mantissa * 10f64.powi(k);
    if k >= 0 {
        format!("{value:.0}")
    } else {
        format!("{value:.*}", (-k) as usize)
    }
}

/// Ticks of a logarithmic axis from ten to the power `low` to ten to the
/// power `high`, as pairs of the logarithm (base 10) and the label of the
/// value: 0.001, 0.01, 0.1, 1, 10. At most nine powers are labelled (every
/// second or third over a wide range); a range of one power of ten also
/// gets ticks at 2 and 5 times the lower power.
pub fn log_ticks(low: i32, high: i32) -> Vec<(f64, String)> {
    log_ticks_at_most(low, high, 9)
}

/// [`log_ticks`] with at most `labels` labelled ticks (at least two).
pub fn log_ticks_at_most(low: i32, high: i32, labels: usize) -> Vec<(f64, String)> {
    // The powers of ten a double holds as normal numbers (the logarithm of
    // zero cast to an integer would otherwise be i32::MIN, and
    // `10f64.powi(k)` is zero below -308 and infinite above 308).
    let low = low.clamp(-308, 307);
    let high = high.clamp(-308, 308).max(low + 1);
    let span = high - low;
    let intervals = labels.max(2) as i32 - 1;
    let step = (span + intervals - 1) / intervals;
    let mut ticks: Vec<(f64, String)> = (low..=high)
        .filter(|k| (k - low) % step == 0)
        .map(|k| (k as f64, format_power(1.0, k)))
        .collect();
    if span == 1 && labels >= 4 {
        for mantissa in [2.0, 5.0] {
            let value = mantissa * 10f64.powi(low);
            ticks.push((value.log10(), format_power(mantissa, low)));
        }
        ticks.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    ticks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_ticks_stay_within_what_a_double_holds() {
        for (low, high) in [
            (i32::MIN, -300),
            (-400, -330),
            (300, i32::MAX),
            (-330, -329),
            (-309, -308),
        ] {
            for labels in [2, 4, 9] {
                for (position, label) in log_ticks_at_most(low, high, labels) {
                    assert!(position.is_finite(), "{low} {high}: {position}");
                    assert!(label.chars().count() < 8, "{low} {high}: {label}");
                    assert!(!label.contains("inf"), "{low} {high}: {label}");
                }
            }
        }
        assert_eq!(format_power(1.0, -6), "0.000001");
        assert_eq!(format_power(1.0, 6), "1000000");
        assert_eq!(format_power(1.0, -7), "1e\u{2212}7");
        assert_eq!(format_power(2.0, -12), "2e\u{2212}12");
        assert_eq!(format_power(1.0, 9), "1e9");
    }

    #[test]
    fn scale_maps_both_directions() {
        let x = LinearScale::new(0.0, 10.0, 100.0, 200.0);
        assert_eq!(x.map(5.0), 150.0);
        let y = LinearScale::new(-1.0, 3.0, 400.0, 0.0);
        assert_eq!(y.map(-1.0), 400.0);
        assert_eq!(y.map(3.0), 0.0);
        assert_eq!(LinearScale::new(2.0, 2.0, 0.0, 10.0).map(2.0), 5.0);
    }

    // Limits seen in STAMP v2's own example plots.
    #[test]
    fn limits_match_stamp_v2_examples() {
        // Iron mine example: effects from about -6.5 to 10.
        let t = Ticks::covering(-6.6, 10.1);
        assert_eq!((t.min, t.max), (-10.0, 15.0));
        assert_eq!(
            t.labels(),
            ["\u{2212}10", "\u{2212}5", "0", "5", "10", "15"]
        );
        // Enterotype post-hoc example: about -6 to 37.
        let t = Ticks::covering(-5.8, 37.2);
        assert_eq!((t.min, t.max), (-10.0, 40.0));
        assert_eq!(t.labels(), ["\u{2212}10", "0", "10", "20", "30", "40"]);
    }

    #[test]
    fn small_and_degenerate_ranges() {
        let t = Ticks::covering(0.012, 0.047);
        assert_eq!((t.min, t.max), (0.01, 0.05));
        assert_eq!(
            t.labels(),
            ["0.010", "0.015", "0.020", "0.025", "0.030", "0.035", "0.040", "0.045", "0.050"]
        );
        let t = Ticks::covering(-0.3, 0.42);
        assert_eq!(
            t.labels(),
            [
                "\u{2212}0.3",
                "\u{2212}0.2",
                "\u{2212}0.1",
                "0.0",
                "0.1",
                "0.2",
                "0.3",
                "0.4",
                "0.5"
            ]
        );

        let t = Ticks::covering(5.0, 5.0);
        assert!(t.min < 5.0 && t.max > 5.0 && t.positions.len() >= 2);
        let t = Ticks::covering(f64::NAN, 1.0);
        assert_eq!((t.min, t.max), (0.0, 1.0));
        assert!(Ticks::covering(3.0, -2.0).min <= -2.0);
    }

    #[test]
    fn fixed_limits_keep_their_ends() {
        let t = Ticks::inside(-3.0, 7.5);
        assert_eq!((t.min, t.max), (-3.0, 7.5));
        assert_eq!(t.positions.first(), Some(&-2.0));
        assert_eq!(t.positions.last(), Some(&6.0));
    }

    #[test]
    fn limits_that_are_not_finite_give_no_endless_ticks() {
        assert!(Ticks::inside(0.0, f64::INFINITY).positions.is_empty());
        assert!(Ticks::inside(f64::NEG_INFINITY, 1.0).positions.is_empty());
        assert!(Ticks::within(0.0, 1e300, 1e-300).positions.is_empty());
        assert!(Ticks::within(0.0, 1.0, 0.0).positions.is_empty());
        assert!(Ticks::within(0.0, 1.0, f64::NAN).positions.is_empty());
        // A range too wide for a double falls back to 0 to 1.
        let t = Ticks::covering(-f64::MAX, f64::MAX);
        assert_eq!((t.min, t.max), (0.0, 1.0));
        assert_eq!(usable_limits(Some((0.0, f64::INFINITY))), None);
        assert_eq!(usable_limits(Some((f64::NAN, 1.0))), None);
        assert_eq!(usable_limits(Some((2.0, 1.0))), None);
        assert_eq!(usable_limits(Some((1.0, 2.0))), Some((1.0, 2.0)));
        // The logarithm of zero, cast to an integer, is i32::MIN.
        let ticks = log_ticks(i32::MIN, 2);
        assert!(!ticks.is_empty() && ticks.len() <= 10);
    }

    #[test]
    fn logarithmic_ticks() {
        let ticks = log_ticks(-3, 1);
        let labels: Vec<&str> = ticks.iter().map(|t| t.1.as_str()).collect();
        assert_eq!(labels, ["0.001", "0.01", "0.1", "1", "10"]);
        assert_eq!(ticks[0].0, -3.0);
        let narrow = log_ticks(-2, -1);
        let labels: Vec<&str> = narrow.iter().map(|t| t.1.as_str()).collect();
        assert_eq!(labels, ["0.01", "0.02", "0.05", "0.1"]);
        assert!((narrow[1].0 - 0.02f64.log10()).abs() < 1e-12);
        // A wide range labels every second power.
        assert_eq!(log_ticks(-8, 4).len(), 7);
        assert_eq!(log_ticks(2, 2).len(), 4);
        assert_eq!(format_power(5.0, 1), "50");
        let few: Vec<f64> = log_ticks_at_most(-6, 2, 4).iter().map(|t| t.0).collect();
        assert_eq!(few, [-6.0, -3.0, 0.0]);
    }

    #[test]
    fn tick_formatting() {
        assert_eq!(format_tick(-0.0, 1), "0.0");
        assert_eq!(format_tick(-0.04, 1), "0.0");
        assert_eq!(format_tick(-2.5, 1), "\u{2212}2.5");
        assert_eq!(format_tick(1e-9, 0), "0");
    }
}
