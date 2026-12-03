//! Correlation between the proportion of a feature and a number known for
//! each sample.

use super::dist::t_cdf;
use super::mean;

/// Measures of correlation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum CorrelationMethod {
    /// Pearson's r: how close the points are to a straight line.
    Pearson,
    /// Spearman's rho: Pearson's r of the ranks, so any relationship that
    /// only ever rises or only ever falls counts in full, and outlying
    /// values count for no more than their rank.
    Spearman,
}

impl CorrelationMethod {
    pub const ALL: [CorrelationMethod; 2] =
        [CorrelationMethod::Pearson, CorrelationMethod::Spearman];

    pub fn name(self) -> &'static str {
        match self {
            CorrelationMethod::Pearson => "Pearson correlation",
            CorrelationMethod::Spearman => "Spearman rank correlation",
        }
    }

    pub fn from_name(name: &str) -> Option<CorrelationMethod> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }

    /// Symbol of the coefficient.
    pub fn coefficient_name(self) -> &'static str {
        match self {
            CorrelationMethod::Pearson => "r",
            CorrelationMethod::Spearman => "rho",
        }
    }

    /// The coefficient for paired values, from -1 to 1. `None` if there
    /// are fewer than three pairs or either set of values is constant, when
    /// no correlation is defined.
    pub fn coefficient(self, x: &[f64], y: &[f64]) -> Option<f64> {
        match self {
            CorrelationMethod::Pearson => pearson(x, y),
            CorrelationMethod::Spearman => pearson(&ranks(x), &ranks(y)),
        }
    }
}

/// Ranks of values from 1, ties sharing the average of the ranks they span.
pub fn ranks(values: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|&a, &b| values[a].total_cmp(&values[b]));
    let mut ranks = vec![0.0; values.len()];
    let mut start = 0;
    while start < order.len() {
        let mut end = start + 1;
        while end < order.len() && values[order[end]] == values[order[start]] {
            end += 1;
        }
        // Ranks start + 1 to end.
        let shared = (start + end + 1) as f64 / 2.0;
        for &index in &order[start..end] {
            ranks[index] = shared;
        }
        start = end;
    }
    ranks
}

/// Pearson's correlation coefficient; see
/// [`CorrelationMethod::coefficient`].
pub fn pearson(x: &[f64], y: &[f64]) -> Option<f64> {
    if x.len() != y.len() || x.len() < 3 {
        return None;
    }
    let (mean_x, mean_y) = (mean(x), mean(y));
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for (a, b) in x.iter().zip(y) {
        let (dx, dy) = (a - mean_x, b - mean_y);
        xx += dx * dx;
        yy += dy * dy;
        xy += dx * dy;
    }
    if xx <= 0.0 || yy <= 0.0 {
        return None;
    }
    // The product of two sums of squares of about 1e-160 underflows (or of
    // 1e160 overflows), which made the coefficient infinite (clamped to ±1)
    // or NaN; the square roots are then taken apart. Otherwise the product
    // is kept, as it is exact for a perfect line where the separate roots
    // can be a rounding error off.
    let product = xx * yy;
    let denominator = if product.is_normal() {
        product.sqrt()
    } else {
        xx.sqrt() * yy.sqrt()
    };
    Some((xy / denominator).clamp(-1.0, 1.0))
}

/// Two-sided p-value of a correlation coefficient from `n` pairs, against
/// no correlation: the coefficient is turned into a t statistic with n - 2
/// degrees of freedom. This is exact for Pearson's r when the values are
/// normally distributed, and the usual approximation for Spearman's rho
/// (as in SciPy).
pub fn correlation_p_value(coefficient: f64, n: usize) -> f64 {
    if n < 3 {
        return 1.0;
    }
    let dof = n as f64 - 2.0;
    let remainder = 1.0 - coefficient * coefficient;
    if remainder <= 0.0 {
        return 0.0;
    }
    let t = coefficient.abs() * (dof / remainder).sqrt();
    (2.0 * t_cdf(-t, dof)).clamp(0.0, 1.0)
}

/// The straight line through points that leaves the smallest squared
/// distances in y: its slope and its value at x = 0. `None` if there are
/// fewer than two points or x is constant.
pub fn least_squares(x: &[f64], y: &[f64]) -> Option<(f64, f64)> {
    if x.len() != y.len() || x.len() < 2 {
        return None;
    }
    let (mean_x, mean_y) = (mean(x), mean(y));
    let (mut xx, mut xy) = (0.0, 0.0);
    for (a, b) in x.iter().zip(y) {
        xx += (a - mean_x) * (a - mean_x);
        xy += (a - mean_x) * (b - mean_y);
    }
    if xx <= 0.0 {
        return None;
    }
    let slope = xy / xx;
    Some((slope, mean_y - slope * mean_x))
}

/// A least-squares line and what its confidence band needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FittedLine {
    pub slope: f64,
    pub intercept: f64,
    /// Number of points.
    pub n: usize,
    mean_x: f64,
    /// Sum of squared deviations of x from its mean.
    sxx: f64,
    /// Residual variance: the squared distances in y from the line, summed
    /// and divided by n - 2 (zero for fewer than three points).
    residual_variance: f64,
}

impl FittedLine {
    /// The line of [`least_squares`] through the points; `None` where that
    /// gives none.
    pub fn fit(x: &[f64], y: &[f64]) -> Option<FittedLine> {
        let (slope, intercept) = least_squares(x, y)?;
        let mean_x = mean(x);
        let sxx: f64 = x.iter().map(|a| (a - mean_x) * (a - mean_x)).sum();
        let sse: f64 = x
            .iter()
            .zip(y)
            .map(|(a, b)| {
                let residual = b - (intercept + slope * a);
                residual * residual
            })
            .sum();
        let residual_variance = if x.len() > 2 {
            sse / (x.len() - 2) as f64
        } else {
            0.0
        };
        Some(FittedLine {
            slope,
            intercept,
            n: x.len(),
            mean_x,
            sxx,
            residual_variance,
        })
    }

    /// The value of the line at `x`.
    pub fn at(&self, x: f64) -> f64 {
        self.intercept + self.slope * x
    }

    /// The confidence interval of the line's value at `x` (of the mean of
    /// y there, not of a new observation), with the given coverage (0.95
    /// for 95%): the value give or take the t quantile with n - 2 degrees
    /// of freedom times its standard error. `None` for fewer than three
    /// points, which leave no degrees of freedom.
    pub fn confidence_interval(&self, x: f64, coverage: f64) -> Option<(f64, f64)> {
        if self.n < 3 || !(coverage > 0.0 && coverage < 1.0) {
            return None;
        }
        let n = self.n as f64;
        let standard_error = (self.residual_variance
            * (1.0 / n + (x - self.mean_x) * (x - self.mean_x) / self.sxx))
            .sqrt();
        let t = super::dist::t_isf((1.0 - coverage) / 2.0, n - 2.0);
        let (centre, half) = (self.at(x), t * standard_error);
        Some((centre - half, centre + half))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    // Reference values are from SciPy 1.17 (`pearsonr`, `spearmanr`,
    // `linregress`).
    const X: [f64; 10] = [1.5, 2.0, 3.5, 4.0, 5.5, 6.0, 7.5, 9.0, 9.5, 12.0];
    const Y: [f64; 10] = [0.12, 0.30, 0.25, 0.41, 0.18, 0.52, 0.35, 0.48, 0.61, 0.56];

    /// Against R 4.5.3: `predict(lm(y ~ x), data.frame(x = ...), interval =
    /// "confidence", level = ...)`.
    #[test]
    fn confidence_band_matches_r() {
        let line = FittedLine::fit(&X, &Y).unwrap();
        let (slope, intercept) = least_squares(&X, &Y).unwrap();
        assert_eq!((line.slope, line.intercept, line.n), (slope, intercept, 10));
        for (at, coverage, lower, upper) in [
            (0.0, 0.95, -0.019104040885269929, 0.31992305712438485),
            (6.05, 0.95, 0.297604488415173396, 0.45839551158482639),
            (15.0, 0.95, 0.479729953429465894, 0.94963695643167778),
            (6.05, 0.8, 0.32930204681682684, 0.42669795318317294),
        ] {
            let (low, high) = line.confidence_interval(at, coverage).unwrap();
            close(low, lower);
            close(high, upper);
            // The line is in the middle of its band.
            close((low + high) / 2.0, line.at(at));
        }
        // Two points leave no degrees of freedom; a coverage of 0 or 1 no
        // interval.
        let two = FittedLine::fit(&X[..2], &Y[..2]).unwrap();
        assert!(two.confidence_interval(1.0, 0.95).is_none());
        assert!(line.confidence_interval(1.0, 1.0).is_none());
        assert!(line.confidence_interval(1.0, 0.0).is_none());
        // A perfect line has a band of no width.
        let exact = FittedLine::fit(&[1.0, 2.0, 3.0, 4.0], &[3.0, 5.0, 7.0, 9.0]).unwrap();
        let (low, high) = exact.confidence_interval(10.0, 0.95).unwrap();
        close(low, 21.0);
        close(high, 21.0);
    }

    #[test]
    fn pearson_matches_scipy() {
        let r = CorrelationMethod::Pearson.coefficient(&X, &Y).unwrap();
        close(r, 0.7792411393358121);
        close(correlation_p_value(r, X.len()), 0.007883406586610691);
    }

    /// Tiny values, whose sums of squares multiplied together underflow,
    /// have the coefficient of the same values at ordinary size.
    #[test]
    fn pearson_of_tiny_values() {
        let scale = |values: &[f64]| values.iter().map(|v| v * 1e-85).collect::<Vec<_>>();
        let r = pearson(&scale(&X), &scale(&Y)).unwrap();
        close(r, 0.7792411393358121);
        let r = pearson(&scale(&X), &scale(&Y.map(|v| -v))).unwrap();
        close(r, -0.7792411393358121);
        // And huge values, whose product overflows.
        let huge = |values: &[f64]| values.iter().map(|v| v * 1e85).collect::<Vec<_>>();
        close(pearson(&huge(&X), &huge(&Y)).unwrap(), 0.7792411393358121);
    }

    #[test]
    fn spearman_matches_scipy() {
        let rho = CorrelationMethod::Spearman.coefficient(&X, &Y).unwrap();
        close(rho, 0.8303030303030302);
        close(correlation_p_value(rho, X.len()), 0.002940227023279509);
        // With tied values.
        let tied = [0.1, 0.1, 0.3, 0.3, 0.3, 0.5, 0.2, 0.2, 0.9, 0.4];
        let rho = CorrelationMethod::Spearman.coefficient(&X, &tied).unwrap();
        close(rho, 0.6235637203686687);
        close(correlation_p_value(rho, X.len()), 0.05405599414751947);
    }

    #[test]
    fn ranks_share_ties() {
        assert_eq!(ranks(&[3.0, 1.0, 3.0, 2.0]), [3.5, 1.0, 3.5, 2.0]);
        assert!(ranks(&[]).is_empty());
    }

    #[test]
    fn degenerate_cases() {
        // Too few pairs, or nothing varying.
        assert_eq!(pearson(&[1.0, 2.0], &[1.0, 2.0]), None);
        assert_eq!(pearson(&[1.0, 2.0, 3.0], &[5.0, 5.0, 5.0]), None);
        assert_eq!(pearson(&[1.0, 2.0, 3.0], &[1.0, 2.0]), None);
        // A perfect line.
        let r = pearson(&[1.0, 2.0, 3.0, 4.0], &[2.0, 4.0, 6.0, 8.0]).unwrap();
        close(r, 1.0);
        assert_eq!(correlation_p_value(r, 4), 0.0);
        assert_eq!(correlation_p_value(0.5, 2), 1.0);
        close(correlation_p_value(0.0, 10), 1.0);
    }

    #[test]
    fn least_squares_matches_scipy() {
        let (slope, intercept) = least_squares(&X, &Y).unwrap();
        close(slope, 0.0376182631207343);
        close(intercept, 0.15040950811955747);
        assert_eq!(least_squares(&[2.0, 2.0], &[1.0, 3.0]), None);
    }

    #[test]
    fn names() {
        for method in CorrelationMethod::ALL {
            assert_eq!(CorrelationMethod::from_name(method.name()), Some(method));
        }
    }
}
