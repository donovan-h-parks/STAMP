//! Wilson score interval for a single proportion.

/// Wilson score interval for `positive` out of `total`, for the normal
/// critical value `z` (1.96 for 95% coverage). Returns the lower limit, the
/// upper limit and the observed proportion. A total of zero is treated as
/// one. (STAMP v2 treated any total below one as one, which made the
/// proportion of a fractional count, as in a profile of coverages, too
/// small.)
pub fn wilson_interval(positive: f64, total: f64, z: f64) -> (f64, f64, f64) {
    let total = if total > 0.0 { total } else { 1.0 };
    let p = positive / total;
    let z2 = z * z;
    let centre = p + z2 / (2.0 * total);
    let offset = z * (p * (1.0 - p) / total + z2 / (4.0 * total * total)).sqrt();
    let denominator = 1.0 + z2 / total;
    // A proportion lies between 0 and 1; rounding can put a limit that is
    // exactly 0 or 1 a hair outside.
    (
        ((centre - offset) / denominator).clamp(0.0, 1.0),
        ((centre + offset) / denominator).clamp(0.0, 1.0),
        p,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_textbook_example() {
        // 10 of 30 at 95%: binom::confint(10, 30, methods = "wilson") in R.
        let (low, high, p) = wilson_interval(10.0, 30.0, 1.959963984540054);
        assert!((p - 1.0 / 3.0).abs() < 1e-15);
        assert!((low - 0.1923050).abs() < 1e-6, "{low}");
        assert!((high - 0.5121995).abs() < 1e-6, "{high}");
        let (low, high, p) = wilson_interval(0.0, 0.0, 1.96);
        assert!(p == 0.0 && low.abs() < 1e-15 && high > 0.0 && high < 1.0);
    }

    /// A total below one (a profile of coverages) is used as it is: 0.25
    /// of 0.5 is a half, not a quarter as when the total was raised to one.
    #[test]
    fn fractional_totals_are_kept() {
        let (low, high, p) = wilson_interval(0.25, 0.5, 1.96);
        assert_eq!(p, 0.5);
        assert!(low < 0.5 && high > 0.5);
    }
}
