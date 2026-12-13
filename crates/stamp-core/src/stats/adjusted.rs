//! Tests adjusted for covariates: other metadata fields that may differ
//! between the groups (or vary with the numeric field) and would otherwise
//! be mistaken for an effect of the groups.
//!
//! Each test compares a model with the variable of interest (group
//! membership, or the numeric field of a correlation) and the covariates
//! against the model with the covariates alone:
//!
//! - the **linear model** (least squares), which with no covariates is the
//!   t-test, ANOVA or Pearson correlation;
//! - **logistic regression** of presence or absence, with Firth's
//!   penalised likelihood so that a feature present in every sample of a
//!   group still has a finite odds ratio, tested by the penalised
//!   likelihood-ratio test (as R's `logistf`);
//! - a **rank-based test**: for a single categorical covariate, the
//!   stratified Wilcoxon or Kruskal-Wallis H test, which compares the ranks
//!   of the groups within each stratum (as R's `coin` with `| block`);
//!   otherwise the
//!   proportional-odds (ordinal) regression model, tested by the
//!   likelihood-ratio test (as R's `ordinal::clm`).

// The small dense matrices of the model fits are indexed by row and column
// together.
#![allow(clippy::needless_range_loop)]

use super::correlation::{ranks as mid_ranks, CorrelationMethod};
use super::dist::{chi2_sf, f_sf, normal_cdf, t_cdf, t_isf, z_score};
use super::multi_group::MultiGroupTest;
use super::two_group::GroupTest;
use crate::error::{Result, StampError};
use crate::metadata::Metadata;
use crate::text;

/// How an adjusted test is carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdjustedMethod {
    LinearModel,
    /// Firth's penalised logistic regression of presence or absence.
    LogisticRegression,
    /// Wilcoxon rank-sum test within the strata of one categorical
    /// covariate (two groups).
    StratifiedWilcoxon,
    /// Kruskal-Wallis H test within the strata of one categorical covariate
    /// (more than two groups).
    StratifiedKruskalWallis,
    /// Proportional-odds regression on the values as ordered categories.
    OrdinalRegression,
}

impl AdjustedMethod {
    pub fn name(self) -> &'static str {
        match self {
            AdjustedMethod::LinearModel => "Linear model",
            AdjustedMethod::LogisticRegression => "Logistic regression (Firth)",
            AdjustedMethod::StratifiedWilcoxon => "Stratified Wilcoxon test",
            AdjustedMethod::StratifiedKruskalWallis => "Stratified Kruskal-Wallis H test",
            AdjustedMethod::OrdinalRegression => "Ordinal regression",
        }
    }

    /// Name of the confidence-interval method of a two-group test adjusted
    /// in this way: the interval of the linear model's adjusted difference,
    /// or the profile-likelihood interval of the odds ratio.
    pub fn ci_method(self) -> &'static str {
        match self {
            AdjustedMethod::LogisticRegression => "OR: profile likelihood",
            _ => "DP: linear model",
        }
    }

    /// The rank-based method: a stratified test if the covariates are a
    /// single categorical field (`stratified`), ordinal regression
    /// otherwise.
    pub fn rank_based(stratified: bool, two_groups: bool) -> AdjustedMethod {
        match (stratified, two_groups) {
            (true, true) => AdjustedMethod::StratifiedWilcoxon,
            (true, false) => AdjustedMethod::StratifiedKruskalWallis,
            (false, _) => AdjustedMethod::OrdinalRegression,
        }
    }
}

/// How an analysis was adjusted, for its results.
#[derive(Debug, Clone, PartialEq)]
pub struct Adjustment {
    pub method: AdjustedMethod,
    /// The covariates, in the order given.
    pub covariates: Vec<String>,
    /// Active samples left out because a covariate has no value for them.
    pub left_out: usize,
}

/// The name of Pearson's correlation adjusted for covariates, in place of
/// the method's own name.
pub const PARTIAL_CORRELATION: &str = "Partial correlation (Pearson)";

impl Adjustment {
    /// The name of the test that was run, such as "Linear model, adjusted
    /// for Age, Sex".
    pub fn test_name(&self) -> String {
        self.named(self.method.name())
    }

    /// `name`, adjusted for the covariates.
    pub fn named(&self, name: &str) -> String {
        format!("{name}, adjusted for {}", self.covariates.join(", "))
    }
}

/// True if adjusting for `fields` uses the stratified rank tests: there is
/// exactly one field and it is categorical (see [`is_numeric_covariate`]).
pub fn stratifies(metadata: &Metadata, fields: &[String]) -> bool {
    matches!(fields, [field] if !is_numeric_covariate(metadata, field))
}

impl GroupTest {
    /// The form of the test adjusted for these covariates: the t-test
    /// becomes the linear model, Fisher's test logistic regression and the
    /// Mann-Whitney U test a rank-based adjusted test. `None` for a test
    /// with no adjusted form.
    pub fn adjusted_method(self, covariates: &Covariates) -> Option<AdjustedMethod> {
        self.adjusted_method_for(covariates.strata().is_some())
    }

    /// As [`GroupTest::adjusted_method`], given whether the covariates are
    /// a single categorical field (see [`stratifies`]).
    pub fn adjusted_method_for(self, stratified: bool) -> Option<AdjustedMethod> {
        match self {
            GroupTest::TTest => Some(AdjustedMethod::LinearModel),
            GroupTest::FisherPresence => Some(AdjustedMethod::LogisticRegression),
            GroupTest::MannWhitney => Some(AdjustedMethod::rank_based(stratified, true)),
            _ => None,
        }
    }

    /// True if the test can be adjusted for covariates.
    pub fn can_be_adjusted(self) -> bool {
        self.adjusted_method_for(false).is_some()
    }

    /// The test to use in place of this one when the analysis is adjusted
    /// for covariates: the test itself if it can be adjusted, the t-test
    /// for Welch's and White's tests, and `None` for the tests of paired
    /// samples, whose pairing an adjusted test would drop.
    pub fn nearest_adjustable(self) -> Option<GroupTest> {
        match self {
            _ if self.can_be_adjusted() => Some(self),
            GroupTest::Welch | GroupTest::White => Some(GroupTest::TTest),
            _ => None,
        }
    }
}

impl MultiGroupTest {
    /// The form of the test adjusted for these covariates: ANOVA becomes
    /// the linear model, the chi-square test logistic regression and the
    /// Kruskal-Wallis H test a rank-based adjusted test. `None` for a test
    /// with no adjusted form.
    pub fn adjusted_method(self, covariates: &Covariates) -> Option<AdjustedMethod> {
        self.adjusted_method_for(covariates.strata().is_some())
    }

    /// As [`MultiGroupTest::adjusted_method`], given whether the
    /// covariates are a single categorical field (see [`stratifies`]).
    pub fn adjusted_method_for(self, stratified: bool) -> Option<AdjustedMethod> {
        match self {
            MultiGroupTest::Anova => Some(AdjustedMethod::LinearModel),
            MultiGroupTest::ChiSquarePresence => Some(AdjustedMethod::LogisticRegression),
            MultiGroupTest::KruskalWallis => Some(AdjustedMethod::rank_based(stratified, false)),
            _ => None,
        }
    }

    /// True if the test can be adjusted for covariates.
    pub fn can_be_adjusted(self) -> bool {
        self.adjusted_method_for(false).is_some()
    }

    /// The test to use in place of this one when the analysis is adjusted
    /// for covariates: the test itself if it can be adjusted, ANOVA for
    /// Welch's ANOVA, and `None` for the Friedman test, whose matching an
    /// adjusted test would drop.
    pub fn nearest_adjustable(self) -> Option<MultiGroupTest> {
        match self {
            _ if self.can_be_adjusted() => Some(self),
            MultiGroupTest::WelchAnova => Some(MultiGroupTest::Anova),
            _ => None,
        }
    }
}

impl CorrelationMethod {
    /// The form of the measure adjusted for covariates: Pearson's r
    /// becomes the partial correlation of the linear model. `None` for
    /// Spearman's rho.
    pub fn adjusted_method(self) -> Option<AdjustedMethod> {
        match self {
            CorrelationMethod::Pearson => Some(AdjustedMethod::LinearModel),
            CorrelationMethod::Spearman => None,
        }
    }

    /// True if the measure can be adjusted for covariates.
    pub fn can_be_adjusted(self) -> bool {
        self.adjusted_method().is_some()
    }

    /// The name of the measure when adjusted for covariates: the partial
    /// correlation for Pearson's r; `None` for Spearman's rho.
    pub fn adjusted_name(self) -> Option<&'static str> {
        self.can_be_adjusted().then_some(PARTIAL_CORRELATION)
    }

    /// The measure to use in place of this one when the analysis is
    /// adjusted for covariates: Pearson's r, the one that can be.
    pub fn nearest_adjustable(self) -> Option<CorrelationMethod> {
        Some(CorrelationMethod::Pearson)
    }
}

// ------------------------------------------------------------ covariates

/// One covariate, with a value for each sample of a profile.
#[derive(Debug, Clone, PartialEq)]
enum Covariate {
    Numeric(Vec<f64>),
    /// The level of each sample (0 is the first level in sorted order) and
    /// the number of levels.
    Categorical(Vec<usize>, usize),
}

/// The covariates of an analysis, with their values for each sample of the
/// profile in the profile's order. Empty for an unadjusted analysis.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Covariates {
    names: Vec<String>,
    columns: Vec<Covariate>,
    /// Samples left out of the analysis (they would otherwise have been
    /// in it) because a covariate has no value for them.
    pub left_out: usize,
}

/// True if the field is a numeric covariate: it holds numbers
/// ([`Metadata::holds_numbers`]: at least three, making up at least 90% of its
/// values; a value that is not a number then counts as missing). Any other
/// field is categorical.
pub fn is_numeric_covariate(metadata: &Metadata, field: &str) -> bool {
    metadata.holds_numbers(field)
}

impl Covariates {
    /// No covariates.
    pub fn none() -> Covariates {
        Covariates::default()
    }

    /// The covariates named by `fields`, for `samples` (the samples of a
    /// profile, in its order), each of which must have a value for every
    /// field (see [`Metadata::leave_out_missing`]). A field is numeric if
    /// it holds numbers ([`is_numeric_covariate`]), and categorical
    /// otherwise; the levels of a categorical field are those of these
    /// samples.
    pub fn from_metadata(
        metadata: &Metadata,
        fields: &[String],
        samples: &[String],
    ) -> Result<Covariates> {
        let mut columns = Vec::with_capacity(fields.len());
        for field in fields {
            if !metadata.fields().iter().any(|f| f == field) {
                return Err(StampError::new(format!(
                    "Unknown metadata field '{field}'."
                )));
            }
            let numeric = is_numeric_covariate(metadata, field);
            let values: Vec<&str> = samples
                .iter()
                .map(|s| {
                    metadata
                        .value(s, field)
                        .map(text::strip)
                        .filter(|v| {
                            !crate::metadata::is_missing(v)
                                && (!numeric || crate::metadata::number(v).is_some())
                        })
                        .ok_or_else(|| {
                            StampError::new(format!(
                                "Sample '{s}' has no value for the covariate '{field}'."
                            ))
                        })
                })
                .collect::<Result<_>>()?;
            if numeric {
                columns.push(Covariate::Numeric(
                    values
                        .iter()
                        .map(|v| text::parse_float(v).unwrap_or(f64::NAN))
                        .collect(),
                ));
            } else {
                let mut levels: Vec<&str> = values.clone();
                levels.sort_unstable();
                levels.dedup();
                let codes = values
                    .iter()
                    .map(|v| levels.binary_search(v).unwrap_or(0))
                    .collect();
                columns.push(Covariate::Categorical(codes, levels.len()));
            }
        }
        Ok(Covariates {
            names: fields.to_vec(),
            columns,
            left_out: 0,
        })
    }

    /// The same covariates for the samples in another order: sample `i` of
    /// the result is sample `order[i]` of these.
    pub fn with_samples_in_order(&self, order: &[usize]) -> Covariates {
        let columns = self
            .columns
            .iter()
            .map(|column| match column {
                Covariate::Numeric(values) => {
                    Covariate::Numeric(order.iter().map(|&i| values[i]).collect())
                }
                Covariate::Categorical(codes, levels) => {
                    Covariate::Categorical(order.iter().map(|&i| codes[i]).collect(), *levels)
                }
            })
            .collect();
        Covariates {
            names: self.names.clone(),
            columns,
            left_out: self.left_out,
        }
    }

    /// The same covariates, recording that `left_out` samples that would
    /// have been in the analysis were left out for want of a value.
    pub fn with_left_out(mut self, left_out: usize) -> Covariates {
        self.left_out = left_out;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }

    /// Names of the covariates, in the order given.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The stratum of each sample if there is exactly one covariate and it
    /// is categorical: the case for the stratified rank tests.
    pub fn strata(&self) -> Option<&[usize]> {
        match self.columns.as_slice() {
            [Covariate::Categorical(codes, _)] => Some(codes),
            _ => None,
        }
    }

    /// Restrict to some samples, by their positions.
    pub fn select(&self, keep: &[usize]) -> Covariates {
        let columns = self
            .columns
            .iter()
            .map(|c| match c {
                Covariate::Numeric(v) => Covariate::Numeric(keep.iter().map(|&i| v[i]).collect()),
                Covariate::Categorical(codes, levels) => {
                    Covariate::Categorical(keep.iter().map(|&i| codes[i]).collect(), *levels)
                }
            })
            .collect();
        Covariates {
            names: self.names.clone(),
            columns,
            left_out: self.left_out,
        }
    }

    /// Columns of the design matrix for the covariates: a numeric
    /// covariate centred on its mean and divided by its standard deviation,
    /// a categorical one as an indicator for each level but the first. An
    /// intercept is not included.
    ///
    /// Centring and scaling change no test of the variable of interest (the
    /// columns span the same space with the intercept), but keep the fits
    /// well conditioned whatever the units of the covariate: a year, a date
    /// written as a number or a concentration in tiny units would otherwise
    /// be nearly indistinguishable from the intercept, and the iterative
    /// fits could not reach their coefficients.
    fn design_columns(&self) -> Vec<Vec<f64>> {
        let mut out = Vec::new();
        for column in &self.columns {
            match column {
                Covariate::Numeric(values) => out.push(standardised(values)),
                Covariate::Categorical(codes, levels) => {
                    for level in 1..*levels {
                        out.push(
                            codes
                                .iter()
                                .map(|&c| if c == level { 1.0 } else { 0.0 })
                                .collect(),
                        );
                    }
                }
            }
        }
        out
    }

    /// The design columns of each covariate (as
    /// [`design_columns`](Self::design_columns) makes them), with its name.
    pub fn term_columns(&self) -> Vec<(String, Vec<Vec<f64>>)> {
        self.names
            .iter()
            .zip(&self.columns)
            .map(|(name, column)| {
                let one = Covariates {
                    names: vec![name.clone()],
                    columns: vec![column.clone()],
                    left_out: 0,
                };
                (name.clone(), one.design_columns())
            })
            .collect()
    }

    /// The adjustment of results computed with these covariates.
    pub fn adjustment(&self, method: AdjustedMethod) -> Adjustment {
        Adjustment {
            method,
            covariates: self.names.clone(),
            left_out: self.left_out,
        }
    }
}

/// The values less their mean, over their standard deviation; as they are
/// if they do not vary (the column is then left out as a copy of the
/// intercept).
fn standardised(values: &[f64]) -> Vec<f64> {
    let n = values.len() as f64;
    if values.is_empty() {
        return Vec::new();
    }
    let mean = values.iter().sum::<f64>() / n;
    let spread = (values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / n).sqrt();
    if !(spread > 1e-12 * mean.abs().max(f64::MIN_POSITIVE) && spread.is_finite()) {
        return values.to_vec();
    }
    values.iter().map(|v| (v - mean) / spread).collect()
}

// ------------------------------------------------------- linear algebra

/// Householder QR decomposition of a design matrix, taking the columns in
/// order and leaving out any column that is (nearly) a combination of the
/// columns before it, as R's `lm` does.
#[derive(Debug, Clone)]
struct Qr {
    /// The Householder vectors, each acting on rows `k..n`.
    vectors: Vec<Vec<f64>>,
    taus: Vec<f64>,
    /// Column `k` of R (its first `k + 1` entries) for each kept column.
    r: Vec<Vec<f64>>,
    /// Indices of the kept columns.
    kept: Vec<usize>,
}

/// A column is left out if what is left of it after removing the columns
/// before it is below this fraction of its length (the tolerance of R's
/// `lm`).
const ALIAS_TOLERANCE: f64 = 1e-7;

impl Qr {
    fn new(columns: &[Vec<f64>], n: usize) -> Qr {
        let mut qr = Qr {
            vectors: Vec::new(),
            taus: Vec::new(),
            r: Vec::new(),
            kept: Vec::new(),
        };
        for (index, column) in columns.iter().enumerate() {
            let original = column.iter().map(|x| x * x).sum::<f64>().sqrt();
            let mut x = column.clone();
            qr.apply(&mut x);
            let k = qr.kept.len();
            if k >= n {
                continue;
            }
            let norm = x[k..].iter().map(|v| v * v).sum::<f64>().sqrt();
            if original == 0.0 || norm <= ALIAS_TOLERANCE * original {
                continue;
            }
            let alpha = if x[k] > 0.0 { -norm } else { norm };
            let mut v = x[k..].to_vec();
            v[0] -= alpha;
            let vv: f64 = v.iter().map(|a| a * a).sum();
            let mut r_column = x[..k].to_vec();
            r_column.push(alpha);
            qr.vectors.push(v);
            qr.taus.push(2.0 / vv);
            qr.r.push(r_column);
            qr.kept.push(index);
        }
        qr
    }

    fn rank(&self) -> usize {
        self.kept.len()
    }

    /// Replace `y` by Q'y.
    fn apply(&self, y: &mut [f64]) {
        for (k, (v, tau)) in self.vectors.iter().zip(&self.taus).enumerate() {
            let dot: f64 = v.iter().zip(&y[k..]).map(|(a, b)| a * b).sum();
            let scale = tau * dot;
            for (yi, vi) in y[k..].iter_mut().zip(v) {
                *yi -= scale * vi;
            }
        }
    }

    /// The diagonal entry of R for kept column `k`.
    fn r_diag(&self, k: usize) -> f64 {
        self.r[k][k]
    }
}

/// Solve a symmetric positive-definite system by Cholesky decomposition;
/// `None` if the matrix is not positive definite.
fn cholesky(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let p = a.len();
    let mut l = vec![vec![0.0; p]; p];
    for i in 0..p {
        for j in 0..=i {
            let mut sum = a[i][j];
            for k in 0..j {
                sum -= l[i][k] * l[j][k];
            }
            if i == j {
                if sum <= 0.0 || !sum.is_finite() {
                    return None;
                }
                l[i][i] = sum.sqrt();
            } else {
                l[i][j] = sum / l[j][j];
            }
        }
    }
    Some(l)
}

fn cholesky_solve(l: &[Vec<f64>], b: &[f64]) -> Vec<f64> {
    let p = l.len();
    let mut y = b.to_vec();
    for i in 0..p {
        for k in 0..i {
            y[i] -= l[i][k] * y[k];
        }
        y[i] /= l[i][i];
    }
    for i in (0..p).rev() {
        for k in i + 1..p {
            y[i] -= l[k][i] * y[k];
        }
        y[i] /= l[i][i];
    }
    y
}

fn cholesky_inverse(l: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let p = l.len();
    let mut inverse = vec![vec![0.0; p]; p];
    for j in 0..p {
        let mut e = vec![0.0; p];
        e[j] = 1.0;
        let column = cholesky_solve(l, &e);
        for i in 0..p {
            inverse[i][j] = column[i];
        }
    }
    inverse
}

fn log_det(l: &[Vec<f64>]) -> f64 {
    2.0 * (0..l.len()).map(|i| l[i][i].ln()).sum::<f64>()
}

// ---------------------------------------------------------------- design

const GROUPS_ALIASED: &str = "degenerate case: the groups cannot be told apart from the covariates";
const FIELD_ALIASED: &str = "degenerate case: the field cannot be told apart from the covariates";
/// Every adjusted method declines (p = 1 with this note) when the samples
/// are no more than the columns of the design: the groups, the covariates
/// and the intercept. Such a model is saturated, with nothing left over to
/// judge the groups by. R's `lm` gives no test there either; `logistf` and
/// `ordinal::clm` do return a number (the penalty, or the ordering of the
/// values, still gives a likelihood), which rests on the model alone.
const TOO_FEW_FOR_MODEL: &str = "degenerate case: too few samples for the number of covariates";
const NO_RESIDUAL_VARIANCE: &str =
    "degenerate case: no variance is left once the covariates are taken into account";
const NO_VARIATION: &str = "degenerate case: the feature has the same value in every sample";
const NOT_CONVERGED: &str = "degenerate case: the model fit did not converge";
const NOT_COMPARABLE_IN_STRATA: &str =
    "degenerate case: the groups cannot be compared within the levels of the covariate";
const PRESENT_EVERYWHERE: &str = "degenerate case: the feature is present in every sample";
const ABSENT_EVERYWHERE: &str = "degenerate case: the feature is absent from every sample";

/// The design of an adjusted analysis: the covariates, and after them the
/// variable of interest (an indicator for each group but the first, or the
/// numeric field). The same design serves every feature.
#[derive(Debug, Clone)]
pub struct Design {
    n: usize,
    /// All columns: intercept, covariates, variable of interest.
    columns: Vec<Vec<f64>>,
    /// Number of columns of the variable of interest (at the end).
    interest: usize,
    qr: Qr,
    /// Columns kept by the QR decomposition that belong to the covariates
    /// (and intercept).
    rank_reduced: usize,
    strata: Option<Vec<usize>>,
    /// Group of each sample (empty for a numeric field).
    groups: Vec<usize>,
    group_count: usize,
    /// True for a numeric field (correlation).
    numeric: bool,
}

/// Linear-model statistics of one feature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearFit {
    /// Coefficient of the variable of interest (two groups or a numeric
    /// field): the adjusted difference between the group means, or slope.
    pub estimate: f64,
    pub std_error: f64,
    /// Residual degrees of freedom.
    pub df: f64,
    /// Lower-tail probability of the t statistic of the coefficient
    /// (one column of interest) or NaN.
    pub t: f64,
    /// p-value of the F test of the variable of interest.
    pub p_value: f64,
    /// Share of the variance left by the covariates that the variable of
    /// interest explains: partial eta-squared, or the squared partial
    /// correlation.
    pub partial_r2: f64,
    pub note: &'static str,
}

impl LinearFit {
    fn degenerate(note: &'static str) -> LinearFit {
        LinearFit {
            estimate: 0.0,
            std_error: 0.0,
            df: 0.0,
            t: 0.0,
            p_value: 1.0,
            partial_r2: 0.0,
            note,
        }
    }

    /// The note, if it is about the design (the groups or field aliased
    /// with the covariates, too few samples) and so holds for any values
    /// fitted to it; empty if it is about the values of this fit (no
    /// residual variance), which other values, such as the centred
    /// log-ratios or the ranks a p-value was taken from, need not share.
    pub fn design_note(&self) -> &'static str {
        if self.note == NO_RESIDUAL_VARIANCE {
            ""
        } else {
            self.note
        }
    }

    /// One-sided p-value (the variable of interest raises the value) and
    /// two-sided p-value of the coefficient.
    pub fn p_values(&self) -> (f64, f64) {
        if !self.note.is_empty() && self.std_error == 0.0 {
            return match self.estimate.partial_cmp(&0.0) {
                Some(std::cmp::Ordering::Greater) => (0.0, 0.0),
                Some(std::cmp::Ordering::Less) => (1.0, 0.0),
                _ => (0.5, 1.0),
            };
        }
        (
            t_cdf(-self.t, self.df),
            (2.0 * t_cdf(-self.t.abs(), self.df)).min(1.0),
        )
    }

    /// Half the width of the confidence interval of the coefficient.
    pub fn half_width(&self, coverage: f64) -> f64 {
        if self.std_error == 0.0 {
            0.0
        } else {
            t_isf(0.5 * (1.0 - coverage), self.df) * self.std_error
        }
    }

    /// The partial correlation coefficient, with the sign of the slope.
    pub fn partial_r(&self) -> f64 {
        self.partial_r2.max(0.0).sqrt().copysign(self.estimate)
    }
}

/// Logistic-regression statistics of one feature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogisticFit {
    /// Coefficient of the variable of interest (one column): the log of
    /// the adjusted odds ratio.
    pub estimate: f64,
    /// Profile penalised-likelihood confidence interval of the coefficient.
    pub lower: f64,
    pub upper: f64,
    /// Penalised likelihood-ratio statistic and its degrees of freedom.
    pub statistic: f64,
    pub df: f64,
    pub p_value: f64,
    pub note: &'static str,
}

impl LogisticFit {
    /// One-sided p-value (presence more likely in the first group, from
    /// the signed root of the statistic) and two-sided p-value.
    pub fn p_values(&self) -> (f64, f64) {
        let z = self.statistic.max(0.0).sqrt().copysign(self.estimate);
        (normal_cdf(-z), self.p_value)
    }
}

/// Statistics of a rank-based adjusted test of one feature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RankFit {
    /// The standardised statistic of a stratified Wilcoxon test, or the
    /// signed root of the likelihood-ratio statistic of an ordinal
    /// regression with one column of interest; NaN otherwise.
    pub z: f64,
    pub statistic: f64,
    pub df: f64,
    pub p_value: f64,
    pub note: &'static str,
}

impl RankFit {
    fn degenerate(note: &'static str) -> RankFit {
        RankFit {
            z: 0.0,
            statistic: 0.0,
            df: 0.0,
            p_value: 1.0,
            note,
        }
    }

    /// One-sided p-value (the first group has larger values) and
    /// two-sided p-value.
    pub fn p_values(&self) -> (f64, f64) {
        if self.z.is_nan() {
            (f64::NAN, self.p_value)
        } else {
            (normal_cdf(-self.z), self.p_value)
        }
    }
}

impl Design {
    fn new(
        covariates: &Covariates,
        interest: Vec<Vec<f64>>,
        groups: Vec<usize>,
        group_count: usize,
        numeric: bool,
    ) -> Design {
        let n = interest.first().map_or(0, Vec::len);
        let mut columns = vec![vec![1.0; n]];
        columns.extend(covariates.design_columns());
        let reduced = columns.len();
        let interest_count = interest.len();
        columns.extend(interest);
        let qr = Qr::new(&columns, n);
        let rank_reduced = qr.kept.iter().filter(|&&k| k < reduced).count();
        Design {
            n,
            columns,
            interest: interest_count,
            qr,
            rank_reduced,
            strata: covariates.strata().map(<[usize]>::to_vec),
            groups,
            group_count,
            numeric,
        }
    }

    /// Two groups: the first `size1` samples are the first group.
    pub fn two_groups(covariates: &Covariates, size1: usize, n: usize) -> Design {
        let indicator = (0..n).map(|i| if i < size1 { 1.0 } else { 0.0 }).collect();
        let groups = (0..n).map(|i| usize::from(i >= size1)).collect();
        Design::new(covariates, vec![indicator], groups, 2, false)
    }

    /// Several groups, the samples ordered by group with these sizes.
    pub fn groups(covariates: &Covariates, sizes: &[usize]) -> Design {
        let groups: Vec<usize> = sizes
            .iter()
            .enumerate()
            .flat_map(|(g, &size)| std::iter::repeat_n(g, size))
            .collect();
        let interest = (1..sizes.len())
            .map(|g| {
                groups
                    .iter()
                    .map(|&s| if s == g { 1.0 } else { 0.0 })
                    .collect()
            })
            .collect();
        Design::new(covariates, interest, groups, sizes.len(), false)
    }

    /// A numeric field. It is centred on its mean, which changes no test
    /// and not the slope (the intercept takes up the shift), but keeps a
    /// field such as a year from being nearly indistinguishable from the
    /// intercept and the thresholds of the ordinal model. It is not scaled,
    /// so the slope stays in the field's units.
    pub fn numeric(covariates: &Covariates, values: &[f64]) -> Design {
        let centre = super::mean(values);
        let centred = values.iter().map(|v| v - centre).collect();
        Design::new(covariates, vec![centred], Vec::new(), 0, true)
    }

    /// Number of columns of the variable of interest that are not
    /// combinations of the covariates.
    fn interest_rank(&self) -> usize {
        self.qr.rank() - self.rank_reduced
    }

    fn aliased_note(&self) -> &'static str {
        if self.numeric {
            FIELD_ALIASED
        } else {
            GROUPS_ALIASED
        }
    }

    /// The linear model of `y` on the design.
    pub fn linear_model(&self, y: &[f64]) -> LinearFit {
        let rank = self.qr.rank();
        let q = self.interest_rank();
        if q == 0 {
            return LinearFit::degenerate(self.aliased_note());
        }
        if self.n <= rank {
            return LinearFit::degenerate(TOO_FEW_FOR_MODEL);
        }
        let mut qty = y.to_vec();
        self.qr.apply(&mut qty);
        let rss: f64 = qty[rank..].iter().map(|v| v * v).sum();
        let explained: f64 = qty[self.rank_reduced..rank].iter().map(|v| v * v).sum();
        let df = (self.n - rank) as f64;
        // The coefficient of the last column, if it is the only column of
        // interest and was kept.
        let single = self.interest == 1;
        let estimate = if single {
            qty[rank - 1] / self.qr.r_diag(rank - 1)
        } else {
            f64::NAN
        };
        // A residual sum of squares this small compared with the values
        // is rounding error: the model fits exactly.
        let scale: f64 = y.iter().map(|v| v * v).sum();
        if rss <= 1e-26 * scale || scale == 0.0 {
            // Any difference the variable of interest explains is then
            // taken as real; none (a feature with the same value in every
            // sample, say) is no difference at all.
            let mut fit = LinearFit::degenerate(NO_RESIDUAL_VARIANCE);
            fit.df = df;
            if explained > 1e-26 * scale {
                fit.p_value = 0.0;
                fit.partial_r2 = 1.0;
                if single {
                    fit.estimate = estimate;
                }
            }
            return fit;
        }
        let sigma = (rss / df).sqrt();
        let f = explained / q as f64 / (rss / df);
        let partial_r2 = explained / (explained + rss);
        if single {
            let std_error = sigma / self.qr.r_diag(rank - 1).abs();
            let t = estimate / std_error;
            LinearFit {
                estimate,
                std_error,
                df,
                t,
                p_value: (2.0 * t_cdf(-t.abs(), df)).min(1.0),
                partial_r2,
                note: "",
            }
        } else {
            LinearFit {
                estimate,
                std_error: f64::NAN,
                df,
                t: f64::NAN,
                p_value: f_sf(f, q as f64, df),
                partial_r2,
                note: "",
            }
        }
    }

    /// Columns kept by the QR decomposition, and how many of them belong
    /// to the covariates.
    fn kept_columns(&self) -> (Vec<&[f64]>, usize) {
        (
            self.qr
                .kept
                .iter()
                .map(|&k| self.columns[k].as_slice())
                .collect(),
            self.rank_reduced,
        )
    }

    /// Firth's logistic regression of presence (`true`) on the design,
    /// with a confidence interval of the given coverage for a single
    /// column of interest.
    pub fn logistic(&self, present: &[bool], coverage: f64) -> LogisticFit {
        let degenerate = |note| LogisticFit {
            estimate: 0.0,
            lower: 0.0,
            upper: 0.0,
            statistic: 0.0,
            df: 0.0,
            p_value: 1.0,
            note,
        };
        let q = self.interest_rank();
        if q == 0 {
            return degenerate(self.aliased_note());
        }
        if self.n <= self.qr.rank() {
            return degenerate(TOO_FEW_FOR_MODEL);
        }
        // Present in every sample, or in none: nothing to compare (as
        // Fisher's test finds), though Firth's estimates would not be one.
        if present.iter().all(|&p| p == present[0]) {
            let mut fit = degenerate(if present[0] {
                PRESENT_EVERYWHERE
            } else {
                ABSENT_EVERYWHERE
            });
            fit.df = q as f64;
            return fit;
        }
        let (x, reduced) = self.kept_columns();
        let y: Vec<f64> = present.iter().map(|&p| f64::from(u8::from(p))).collect();
        let p = x.len();
        let Some(full) = firth(&x, &y, &[], &vec![0.0; p]) else {
            return degenerate(NOT_CONVERGED);
        };
        let fixed: Vec<(usize, f64)> = (reduced..p).map(|j| (j, 0.0)).collect();
        // From the full fit, or failing that from zero.
        let Some(restricted) =
            firth(&x, &y, &fixed, &full.beta).or_else(|| firth(&x, &y, &fixed, &vec![0.0; p]))
        else {
            return degenerate(NOT_CONVERGED);
        };
        let statistic = (2.0 * (full.loglik - restricted.loglik)).max(0.0);
        let df = q as f64;
        let mut fit = LogisticFit {
            estimate: f64::NAN,
            lower: f64::NAN,
            upper: f64::NAN,
            statistic,
            df,
            p_value: chi2_sf(statistic, df),
            note: "",
        };
        if self.interest == 1 {
            let j = p - 1;
            fit.estimate = full.beta[j];
            let critical = z_score(coverage).powi(2);
            match (
                profile_bound(&x, &y, &full, j, critical, -1.0),
                profile_bound(&x, &y, &full, j, critical, 1.0),
            ) {
                (Some(lower), Some(upper)) => {
                    fit.lower = lower;
                    fit.upper = upper;
                }
                _ => fit.note = NOT_CONVERGED,
            }
        }
        fit
    }

    /// The rank-based adjusted test of `y`: stratified if the design has
    /// strata, ordinal regression otherwise.
    pub fn rank_test(&self, y: &[f64]) -> RankFit {
        if y.iter().all(|&v| v == y[0]) {
            return RankFit::degenerate(NO_VARIATION);
        }
        match &self.strata {
            Some(strata) if !self.numeric => self.stratified(y, strata),
            _ => self.ordinal(y),
        }
    }

    /// The stratified Wilcoxon (two groups) or Kruskal-Wallis H test, as
    /// R's `coin` computes it: the values are ranked over all samples, and
    /// the rank sum of each group is compared with its expectation given
    /// the samples of each stratum (a permutation of the ranks within each
    /// stratum).
    fn stratified(&self, y: &[f64], strata: &[usize]) -> RankFit {
        let k = self.group_count;
        let strata_count = strata.iter().copied().max().map_or(0, |m| m + 1);
        let all_ranks = mid_ranks(y);
        // Deviation of each group's rank sum from its expectation, and the
        // covariance matrix of the rank sums, summed over the strata.
        let mut deviation = vec![0.0; k];
        let mut covariance = vec![vec![0.0; k]; k];
        for stratum in 0..strata_count {
            let members: Vec<usize> = (0..self.n).filter(|&i| strata[i] == stratum).collect();
            let size = members.len();
            if size < 2 {
                continue;
            }
            let ranks: Vec<f64> = members.iter().map(|&i| all_ranks[i]).collect();
            let mean_rank = ranks.iter().sum::<f64>() / size as f64;
            let spread =
                ranks.iter().map(|r| (r - mean_rank).powi(2)).sum::<f64>() / (size as f64 - 1.0);
            let mut counts = vec![0.0; k];
            for (&i, &rank) in members.iter().zip(&ranks) {
                let g = self.groups[i];
                counts[g] += 1.0;
                deviation[g] += rank - mean_rank;
            }
            for a in 0..k {
                for b in 0..k {
                    let diagonal = if a == b { counts[a] } else { 0.0 };
                    covariance[a][b] += spread * (diagonal - counts[a] * counts[b] / size as f64);
                }
            }
        }
        if k == 2 {
            // The first group's rank sum, standardised.
            let variance = covariance[0][0];
            if variance <= 0.0 {
                // The values vary (or the test would not have got here), so
                // it is the strata that leave nothing to compare: each
                // holds one group, or one sample, or equal values.
                return RankFit::degenerate(NOT_COMPARABLE_IN_STRATA);
            }
            let z = deviation[0] / variance.sqrt();
            return RankFit {
                z,
                statistic: z * z,
                df: 1.0,
                p_value: (2.0 * normal_cdf(-z.abs())).min(1.0),
                note: "",
            };
        }
        // Quadratic form with a generalised inverse of the covariance
        // matrix, whose rank is the degrees of freedom.
        match quadratic_form(&covariance, &deviation) {
            Some((statistic, df)) if df > 0 => RankFit {
                z: f64::NAN,
                statistic,
                df: df as f64,
                p_value: chi2_sf(statistic, df as f64),
                note: "",
            },
            _ => RankFit::degenerate(NOT_COMPARABLE_IN_STRATA),
        }
    }

    /// Proportional-odds regression of the values, as ordered categories,
    /// on the design; the likelihood-ratio test of the variable of
    /// interest.
    fn ordinal(&self, y: &[f64]) -> RankFit {
        let q = self.interest_rank();
        if q == 0 {
            return RankFit::degenerate(self.aliased_note());
        }
        if self.n <= self.qr.rank() {
            return RankFit::degenerate(TOO_FEW_FOR_MODEL);
        }
        // Without the intercept, which the thresholds take the place of.
        let (kept, reduced) = self.kept_columns();
        let x: Vec<&[f64]> = kept[1..].to_vec();
        let reduced = reduced - 1;
        let mut levels: Vec<f64> = y.to_vec();
        levels.sort_by(f64::total_cmp);
        levels.dedup();
        let codes: Vec<usize> = y
            .iter()
            .map(|v| levels.partition_point(|l| l < v))
            .collect();
        let Some(full) = ordinal_fit(&x, &codes, levels.len()) else {
            return RankFit::degenerate(NOT_CONVERGED);
        };
        let Some(restricted) = ordinal_fit(&x[..reduced], &codes, levels.len()) else {
            return RankFit::degenerate(NOT_CONVERGED);
        };
        let statistic = (2.0 * (full.loglik - restricted.loglik)).max(0.0);
        let z = if self.interest == 1 {
            statistic.sqrt().copysign(full.beta[x.len() - 1])
        } else {
            f64::NAN
        };
        RankFit {
            z,
            statistic,
            df: q as f64,
            p_value: chi2_sf(statistic, q as f64),
            note: "",
        }
    }
}

/// `x' V⁻ x` for a positive semi-definite `V`, with the generalised inverse
/// from a Cholesky decomposition that passes over (near) zero pivots, and
/// the rank of `V`.
fn quadratic_form(v: &[Vec<f64>], x: &[f64]) -> Option<(f64, usize)> {
    let k = v.len();
    let largest = (0..k).map(|i| v[i][i]).fold(0.0, f64::max);
    if largest <= 0.0 {
        return None;
    }
    let tolerance = 1e-10 * largest;
    // Keep the variables one at a time, as long as each adds a dimension.
    let mut kept: Vec<usize> = Vec::new();
    for i in 0..k {
        let mut trial = kept.clone();
        trial.push(i);
        let sub: Vec<Vec<f64>> = trial
            .iter()
            .map(|&a| trial.iter().map(|&b| v[a][b]).collect())
            .collect();
        if let Some(l) = cholesky(&sub) {
            if l[trial.len() - 1][trial.len() - 1].powi(2) > tolerance {
                kept = trial;
            }
        }
    }
    let sub: Vec<Vec<f64>> = kept
        .iter()
        .map(|&a| kept.iter().map(|&b| v[a][b]).collect())
        .collect();
    let l = cholesky(&sub)?;
    let rhs: Vec<f64> = kept.iter().map(|&a| x[a]).collect();
    let solved = cholesky_solve(&l, &rhs);
    Some((
        rhs.iter().zip(&solved).map(|(a, b)| a * b).sum(),
        kept.len(),
    ))
}

// --------------------------------------------------- Firth's regression

/// A fitted logistic regression: the coefficients and the penalised log
/// likelihood.
#[derive(Debug, Clone)]
struct FirthFit {
    beta: Vec<f64>,
    loglik: f64,
    /// Inverse of the Fisher information.
    covariance: Vec<Vec<f64>>,
}

/// log(1 + e^x), without overflow.
fn softplus(x: f64) -> f64 {
    if x > 0.0 {
        x + (-x).exp().ln_1p()
    } else {
        x.exp().ln_1p()
    }
}

fn logistic(x: f64) -> f64 {
    if x >= 0.0 {
        1.0 / (1.0 + (-x).exp())
    } else {
        let e = x.exp();
        e / (1.0 + e)
    }
}

/// The penalised log likelihood, the Fisher information's Cholesky factor
/// and the fitted probabilities with their weights `pi (1 - pi)`, at
/// `beta`.
#[allow(clippy::type_complexity)]
fn firth_state(
    x: &[&[f64]],
    y: &[f64],
    beta: &[f64],
) -> Option<(f64, Vec<Vec<f64>>, Vec<(f64, f64)>)> {
    let (n, p) = (y.len(), x.len());
    let mut loglik = 0.0;
    let mut probabilities = Vec::with_capacity(n);
    let mut information = vec![vec![0.0; p]; p];
    for i in 0..n {
        let eta: f64 = (0..p).map(|j| x[j][i] * beta[j]).sum();
        let pi = logistic(eta);
        loglik -= if y[i] > 0.5 {
            softplus(-eta)
        } else {
            softplus(eta)
        };
        // Beyond eta = 37 the probability rounds to one; the weight is
        // then the probability of the other outcome rather than zero.
        let w = if pi < 1.0 {
            pi * (1.0 - pi)
        } else {
            logistic(-eta)
        };
        for a in 0..p {
            for b in 0..=a {
                information[a][b] += w * x[a][i] * x[b][i];
            }
        }
        probabilities.push((pi, w));
    }
    for a in 0..p {
        for b in 0..a {
            information[b][a] = information[a][b];
        }
    }
    let l = cholesky(&information)?;
    Some((loglik + 0.5 * log_det(&l), l, probabilities))
}

/// The most steps a Firth fit takes.
const FIRTH_ITERATIONS: usize = 20_000;

/// Firth's penalised logistic regression, with the coefficients in
/// `fixed` held at their values (the penalty is always that of the whole
/// model, as in R's `logistf`). Newton-Raphson on the modified score, with
/// steps no longer than 5 and halved while the penalised likelihood falls.
fn firth(x: &[&[f64]], y: &[f64], fixed: &[(usize, f64)], start: &[f64]) -> Option<FirthFit> {
    let (n, p) = (y.len(), x.len());
    let mut beta = start.to_vec();
    for &(j, value) in fixed {
        beta[j] = value;
    }
    let free: Vec<usize> = (0..p)
        .filter(|j| !fixed.iter().any(|f| f.0 == *j))
        .collect();
    // Modified score: X'(y - pi + h (1/2 - pi)), h the leverages.
    let modified_score = |l: &[Vec<f64>], probabilities: &[(f64, f64)]| -> Vec<f64> {
        let covariance = cholesky_inverse(l);
        let mut score = vec![0.0; p];
        for i in 0..n {
            let (pi, w) = probabilities[i];
            let mut h = 0.0;
            for a in 0..p {
                for b in 0..p {
                    h += x[a][i] * covariance[a][b] * x[b][i];
                }
            }
            h *= w;
            let residual = y[i] - pi + h * (0.5 - pi);
            for (a, s) in score.iter_mut().enumerate() {
                *s += x[a][i] * residual;
            }
        }
        score
    };
    let size_of = |score: &[f64]| free.iter().fold(0.0f64, |m, &a| m.max(score[a].abs()));
    let (mut loglik, mut l, mut probabilities) = firth_state(x, y, &beta)?;
    // Each step raises the penalised likelihood, so that if the limit is
    // reached on a nearly flat likelihood (as R's logistf can) the fit is
    // the best found. A fit still gaining when the iterations run out has
    // not converged, and is not given.
    let mut gain = f64::INFINITY;
    let mut exhausted = true;
    // The steps use the information of the unpenalised likelihood, so on a
    // nearly flat likelihood each closes only a part of the remaining
    // distance: such fits take thousands of steps (a limit of 1000 left
    // estimates 7e-4 short of logistf's).
    for _ in 0..FIRTH_ITERATIONS {
        let covariance = cholesky_inverse(&l);
        let score = modified_score(&l, &probabilities);
        // Step for the free coefficients.
        let information: Vec<Vec<f64>> = {
            let full = cholesky_full(&l);
            free.iter()
                .map(|&a| free.iter().map(|&b| full[a][b]).collect())
                .collect()
        };
        let lf = cholesky(&information)?;
        let free_score: Vec<f64> = free.iter().map(|&a| score[a]).collect();
        let mut delta = cholesky_solve(&lf, &free_score);
        let largest = delta.iter().fold(0.0f64, |m, d| m.max(d.abs()));
        if largest > 5.0 {
            for d in &mut delta {
                *d *= 5.0 / largest;
            }
        }
        let score_size = free_score.iter().fold(0.0f64, |m, s| m.max(s.abs()));
        let size = beta.iter().fold(1.0f64, |m, b| m.max(b.abs()));
        // Converged when the step is negligible. (A looser rule, a step
        // under 1e-8 of the largest coefficient, left small coefficients
        // 1e-6 short beside a large intercept.)
        if largest <= 1e-12 * size && score_size <= 1e-8 * size {
            return Some(FirthFit {
                beta,
                loglik,
                covariance,
            });
        }
        let mut step = 1.0;
        let mut accepted = false;
        for _ in 0..30 {
            let mut trial = beta.clone();
            for (&j, d) in free.iter().zip(&delta) {
                trial[j] += step * d;
            }
            if let Some((trial_loglik, trial_l, trial_p)) = firth_state(x, y, &trial) {
                // The step must raise the penalised likelihood or, once
                // the likelihood no longer tells two points apart, bring
                // the score nearer zero. (Taking any step that lowered the
                // likelihood by less than rounding might allow let the fit
                // bounce for ever between two points either side of the
                // maximum of a flat likelihood, a full step being twice
                // too long there; it then stopped 2e-4 from the estimate.)
                let level = trial_loglik >= loglik - 1e-12 * loglik.abs().max(1.0);
                if trial_loglik > loglik
                    || (level && size_of(&modified_score(&trial_l, &trial_p)) < 0.9 * score_size)
                {
                    let change = trial_loglik - loglik;
                    beta = trial;
                    loglik = trial_loglik;
                    l = trial_l;
                    probabilities = trial_p;
                    accepted = true;
                    gain = change.abs() / loglik.abs().max(1.0);
                    break;
                }
            }
            step /= 2.0;
        }
        if !accepted {
            // No step improves the fit: it is at its maximum, to rounding.
            exhausted = false;
            break;
        }
    }
    if exhausted && gain > 1e-8 {
        return None;
    }
    let covariance = cholesky_inverse(&l);
    Some(FirthFit {
        beta,
        loglik,
        covariance,
    })
}

/// L L' from a Cholesky factor.
fn cholesky_full(l: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let p = l.len();
    let mut a = vec![vec![0.0; p]; p];
    for i in 0..p {
        for j in 0..=i {
            let v: f64 = (0..=j).map(|k| l[i][k] * l[j][k]).sum();
            a[i][j] = v;
            a[j][i] = v;
        }
    }
    a
}

/// One end of the profile penalised-likelihood confidence interval of
/// coefficient `j`: where twice the fall in the penalised log likelihood,
/// with the coefficient held there and the others refitted, reaches
/// `critical`. `direction` is -1 for the lower end and 1 for the upper.
///
/// With the coefficient held, the penalised likelihood of the others can
/// have more than one maximum when the data are separated or nearly so,
/// and the profile likelihood is the highest. Each refit is tried from the
/// last fit and from the estimates, and the better kept. A maximum that
/// neither start reaches is missed: seen for 99% upper limits of odds
/// ratios of e^9 and more, where the limit is then that of R's logistf,
/// which follows the fit from the estimates, and lies inside the limit of
/// the definition (24.07 for 25.00).
fn profile_bound(
    x: &[&[f64]],
    y: &[f64],
    full: &FirthFit,
    j: usize,
    critical: f64,
    direction: f64,
) -> Option<f64> {
    let target = full.loglik - critical / 2.0;
    let mut start = full.beta.clone();
    let value_at = |c: f64, start: &mut Vec<f64>| -> Option<f64> {
        // The better of the fits from the last fit and from the estimates.
        // With the coefficient held, the likelihood of the others can have
        // two maxima (under separation): following only the last fit, the
        // search stayed on the branch it met at the far end of its bracket
        // and gave a limit that was the root of the lower one.
        let warm = firth(x, y, &[(j, c)], start);
        let cold = firth(x, y, &[(j, c)], &full.beta);
        let fit = match (warm, cold) {
            (Some(a), Some(b)) => {
                if a.loglik >= b.loglik {
                    a
                } else {
                    b
                }
            }
            (a, b) => a.or(b)?,
        };
        *start = fit.beta;
        Some(fit.loglik - target)
    };
    let estimate = full.beta[j];
    let se = full.covariance[j][j].sqrt().max(1e-3);
    // Bracket the root, moving outward from the estimate.
    let (mut near, mut near_value) = (estimate, critical / 2.0);
    let mut far = estimate + direction * se;
    let mut far_value = value_at(far, &mut start)?;
    let mut tries = 0;
    while far_value > 0.0 {
        near = far;
        near_value = far_value;
        far = estimate + direction * se * 2f64.powi(tries + 1);
        far_value = value_at(far, &mut start)?;
        tries += 1;
        if tries > 40 {
            return None;
        }
    }
    // Illinois (modified regula falsi) between near (> 0) and far (<= 0).
    let mut side = 0;
    for _ in 0..200 {
        let c = (near * far_value - far * near_value) / (far_value - near_value);
        let value = value_at(c, &mut start)?;
        if value.abs() < 1e-12 || (far - near).abs() < 1e-12 * (1.0 + c.abs()) {
            return Some(c);
        }
        if value > 0.0 {
            near = c;
            near_value = value;
            if side == 1 {
                far_value /= 2.0;
            }
            side = 1;
        } else {
            far = c;
            far_value = value;
            if side == -1 {
                near_value /= 2.0;
            }
            side = -1;
        }
    }
    None
}

// ------------------------------------------------- ordinal regression

/// A fitted proportional-odds model.
#[derive(Debug, Clone)]
struct OrdinalFit {
    beta: Vec<f64>,
    loglik: f64,
}

/// The logistic distribution function at `x` and at `-x`, and its density.
fn logistic_parts(x: f64) -> (f64, f64, f64) {
    if x == f64::INFINITY {
        (1.0, 0.0, 0.0)
    } else if x == f64::NEG_INFINITY {
        (0.0, 1.0, 0.0)
    } else {
        let (lower, upper) = (logistic(x), logistic(-x));
        (lower, upper, lower * upper)
    }
}

/// Log likelihood, gradient and Hessian of the proportional-odds model
/// `logit P(Y <= j) = theta_j - x'beta` for categories `codes` (0 to
/// `levels - 1`). The Hessian is returned in parts: the tridiagonal block
/// of the thresholds (diagonal, then the entries below it), the block of
/// thresholds against coefficients, and that of the coefficients.
#[allow(clippy::type_complexity)]
fn ordinal_state(
    x: &[&[f64]],
    codes: &[usize],
    levels: usize,
    theta: &[f64],
    beta: &[f64],
) -> Option<(
    f64,
    Vec<f64>,
    (Vec<f64>, Vec<f64>, Vec<Vec<f64>>, Vec<Vec<f64>>),
)> {
    let (m, p) = (levels - 1, x.len());
    let mut loglik = 0.0;
    let mut gradient = vec![0.0; m + p];
    let mut diagonal = vec![0.0; m];
    let mut below = vec![0.0; m.saturating_sub(1)];
    let mut cross = vec![vec![0.0; p]; m];
    let mut coefficients = vec![vec![0.0; p]; p];
    for (i, &y) in codes.iter().enumerate() {
        let eta: f64 = (0..p).map(|j| x[j][i] * beta[j]).sum();
        let a = if y < m { theta[y] - eta } else { f64::INFINITY };
        let b = if y > 0 {
            theta[y - 1] - eta
        } else {
            f64::NEG_INFINITY
        };
        let (fa_lower, fa_upper, fa) = logistic_parts(a);
        let (fb_lower, fb_upper, fb) = logistic_parts(b);
        // P = F(a) - F(b), from the upper tails when both are large.
        let probability = if b > 0.0 {
            fb_upper - fa_upper
        } else {
            fa_lower - fb_lower
        };
        if probability <= 0.0 || !probability.is_finite() {
            return None;
        }
        loglik += probability.ln();
        let dfa = fa * (fa_upper - fa_lower);
        let dfb = fb * (fb_upper - fb_lower);
        let pp = probability * probability;
        let d = fa - fb;
        let g_eta = -d / probability;
        let h_aa = dfa / probability - fa * fa / pp;
        let h_bb = -dfb / probability - fb * fb / pp;
        let h_ab = fa * fb / pp;
        let h_a_eta = -dfa / probability + fa * d / pp;
        let h_b_eta = dfb / probability - fb * d / pp;
        let h_eta_eta = (dfa - dfb) / probability - d * d / pp;
        if y < m {
            gradient[y] += fa / probability;
            diagonal[y] += h_aa;
            for j in 0..p {
                cross[y][j] += h_a_eta * x[j][i];
            }
        }
        if y > 0 {
            gradient[y - 1] -= fb / probability;
            diagonal[y - 1] += h_bb;
            for j in 0..p {
                cross[y - 1][j] += h_b_eta * x[j][i];
            }
        }
        if y > 0 && y < m {
            below[y - 1] += h_ab;
        }
        for j in 0..p {
            gradient[m + j] += g_eta * x[j][i];
            for k in 0..=j {
                coefficients[j][k] += h_eta_eta * x[j][i] * x[k][i];
            }
        }
    }
    for j in 0..p {
        for k in 0..j {
            coefficients[k][j] = coefficients[j][k];
        }
    }
    Some((loglik, gradient, (diagonal, below, cross, coefficients)))
}

/// Solve `T z = r` for a symmetric tridiagonal `T` (diagonal, entries
/// below it) by the Thomas algorithm.
fn tridiagonal_solve(diagonal: &[f64], below: &[f64], r: &[f64]) -> Vec<f64> {
    let m = diagonal.len();
    let mut c = vec![0.0; m];
    let mut z = vec![0.0; m];
    let mut denominator = diagonal[0];
    z[0] = r[0] / denominator;
    for i in 1..m {
        c[i - 1] = below[i - 1] / denominator;
        denominator = diagonal[i] - below[i - 1] * c[i - 1];
        z[i] = (r[i] - below[i - 1] * z[i - 1]) / denominator;
    }
    for i in (0..m - 1).rev() {
        z[i] -= c[i] * z[i + 1];
    }
    z
}

/// Maximum-likelihood fit of the proportional-odds model by Newton's
/// method, using the structure of the Hessian (tridiagonal in the
/// thresholds) so that a step costs time in proportion to the number of
/// categories.
///
/// When a column separates the values (every sample of one group at or
/// below every sample of the other, as for a feature absent from a group)
/// the likelihood has no maximum: a coefficient grows without end while
/// the likelihood rises to a limit. The fit then stops once the likelihood
/// no longer changes, which gives the likelihood-ratio statistic its
/// limit, as `ordinal::clm` reports it.
fn ordinal_fit(x: &[&[f64]], codes: &[usize], levels: usize) -> Option<OrdinalFit> {
    let (n, m, p) = (codes.len(), levels - 1, x.len());
    let mut counts = vec![0.0; levels];
    for &c in codes {
        counts[c] += 1.0;
    }
    // Without covariates, the thresholds are the logits of the
    // cumulative shares, which maximise the likelihood.
    let mut cumulative = 0.0;
    let mut theta = Vec::with_capacity(m);
    for &count in &counts[..m] {
        cumulative += count;
        let share = cumulative / n as f64;
        theta.push((share / (1.0 - share)).ln());
    }
    let mut beta = vec![0.0; p];
    let null_loglik: f64 = counts
        .iter()
        .filter(|&&c| c > 0.0)
        .map(|&c| c * (c / n as f64).ln())
        .sum();
    if p == 0 {
        return Some(OrdinalFit {
            beta,
            loglik: null_loglik,
        });
    }
    let (mut loglik, mut gradient, mut hessian) = ordinal_state(x, codes, levels, &theta, &beta)?;
    // The gain in the likelihood of the last step, relative to its size.
    let mut gain = f64::INFINITY;
    // A gain this small has settled the likelihood-ratio statistic to more
    // digits than are reported.
    const SETTLED: f64 = 1e-12;
    for iteration in 0..200 {
        let (diagonal, below, cross, coefficients) = &hessian;
        // Newton step: solve (-H) delta = gradient through the Schur
        // complement of the threshold block.
        let neg_diagonal: Vec<f64> = diagonal.iter().map(|v| -v).collect();
        let neg_below: Vec<f64> = below.iter().map(|v| -v).collect();
        let g_theta = &gradient[..m];
        let g_beta = &gradient[m..];
        let solved_g = tridiagonal_solve(&neg_diagonal, &neg_below, g_theta);
        let solved_cross: Vec<Vec<f64>> = (0..p)
            .map(|j| {
                let column: Vec<f64> = cross.iter().map(|row| -row[j]).collect();
                tridiagonal_solve(&neg_diagonal, &neg_below, &column)
            })
            .collect();
        let mut schur = vec![vec![0.0; p]; p];
        let mut rhs = vec![0.0; p];
        for j in 0..p {
            rhs[j] = g_beta[j] - (0..m).map(|t| -cross[t][j] * solved_g[t]).sum::<f64>();
            for k in 0..p {
                schur[j][k] = -coefficients[j][k]
                    - (0..m)
                        .map(|t| -cross[t][j] * solved_cross[k][t])
                        .sum::<f64>();
            }
        }
        let Some(l) = cholesky(&schur) else {
            // Far out along a separating column the Hessian is singular
            // to rounding; the likelihood has by then reached its limit.
            return (iteration > 0 && gain <= 1e-6).then_some(OrdinalFit { beta, loglik });
        };
        let delta_beta = cholesky_solve(&l, &rhs);
        let delta_theta: Vec<f64> = (0..m)
            .map(|t| {
                solved_g[t]
                    - (0..p)
                        .map(|k| solved_cross[k][t] * delta_beta[k])
                        .sum::<f64>()
            })
            .collect();
        let largest = delta_theta
            .iter()
            .chain(&delta_beta)
            .fold(0.0f64, |a, d| a.max(d.abs()));
        let gradient_size = gradient.iter().fold(0.0f64, |a, g| a.max(g.abs()));
        if gradient_size <= 1e-9 && largest <= 1e-9 {
            return Some(OrdinalFit { beta, loglik });
        }
        let mut step = 1.0;
        let mut accepted = false;
        for _ in 0..40 {
            let trial_theta: Vec<f64> = theta
                .iter()
                .zip(&delta_theta)
                .map(|(t, d)| t + step * d)
                .collect();
            let ordered = trial_theta.windows(2).all(|w| w[0] < w[1]);
            let trial_beta: Vec<f64> = beta
                .iter()
                .zip(&delta_beta)
                .map(|(b, d)| b + step * d)
                .collect();
            if ordered {
                if let Some(state) = ordinal_state(x, codes, levels, &trial_theta, &trial_beta) {
                    if state.0 >= loglik - 1e-12 * loglik.abs().max(1.0) {
                        let change = state.0 - loglik;
                        theta = trial_theta;
                        beta = trial_beta;
                        (loglik, gradient, hessian) = state;
                        accepted = true;
                        gain = change.abs() / loglik.abs().max(1.0);
                        if gain < 1e-15 && largest * step <= 1e-8 {
                            return Some(OrdinalFit { beta, loglik });
                        }
                        break;
                    }
                }
            }
            step /= 2.0;
        }
        // A small gain counts as settled only after a full Newton step: one
        // cut short by the line search can gain little while still far
        // from the maximum.
        if !accepted || (gain < SETTLED && step == 1.0) {
            return Some(OrdinalFit { beta, loglik });
        }
    }
    // Still climbing slowly: close enough only if the likelihood has all
    // but stopped changing.
    (gain <= 1e-6).then_some(OrdinalFit { beta, loglik })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The data of the covariate-adjustment section of
    // tests/reference/reference_values.R: 9 samples in group 1, then 11
    // in group 2 (or three groups of 6, 7 and 7).
    const Y: [f64; 20] = [
        0.12, 0.08, 0.15, 0.00, 0.22, 0.10, 0.18, 0.09, 0.14, 0.05, 0.07, 0.00, 0.03, 0.11, 0.06,
        0.00, 0.04, 0.09, 0.02, 0.08,
    ];
    const AGE: [f64; 20] = [
        34.0, 45.0, 29.0, 51.0, 38.0, 60.0, 42.0, 55.0, 47.0, 31.0, 58.0, 44.0, 36.0, 62.0, 49.0,
        40.0, 53.0, 28.0, 57.0, 46.0,
    ];
    // F = 0, M = 1.
    const SEX: [usize; 20] = [0, 1, 0, 1, 1, 0, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1];
    const SITE: [usize; 20] = [0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1];
    const PRESENT: [u8; 20] = [1, 1, 1, 0, 1, 1, 1, 1, 1, 0, 1, 0, 0, 1, 0, 0, 1, 1, 0, 1];
    /// Present in every sample of group 1.
    const SEPARATED: [u8; 20] = [1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 0, 0, 1, 0, 0, 1, 1, 0, 1];

    enum C {
        Age,
        Sex,
        Site,
    }

    fn covariates(list: &[C]) -> Covariates {
        let mut out = Covariates::none();
        for c in list {
            let (name, column) = match c {
                C::Age => ("Age", Covariate::Numeric(AGE.to_vec())),
                C::Sex => ("Sex", Covariate::Categorical(SEX.to_vec(), 2)),
                C::Site => ("Site", Covariate::Categorical(SITE.to_vec(), 3)),
            };
            out.names.push(name.to_string());
            out.columns.push(column);
        }
        out
    }

    fn two(list: &[C]) -> Design {
        Design::two_groups(&covariates(list), 9, 20)
    }

    fn three(list: &[C]) -> Design {
        Design::groups(&covariates(list), &[6, 7, 7])
    }

    fn present(values: &[u8]) -> Vec<bool> {
        values.iter().map(|&v| v == 1).collect()
    }

    #[track_caller]
    fn close(actual: f64, expected: f64, tolerance: f64) {
        let error = (actual - expected).abs() / expected.abs().max(1e-300);
        assert!(
            error <= tolerance,
            "{actual} != {expected} (relative error {error:e})"
        );
    }

    /// Checks a linear model against R's lm: the coefficient, its standard
    /// error, p-values, 95% interval and partial correlation, then the F
    /// test of the variable of interest and partial eta-squared.
    #[track_caller]
    fn check_lm(fit: &LinearFit, expected: [f64; 8], f_p: f64, eta2: f64) {
        const TOLERANCE: f64 = 1e-9;
        let [estimate, se, two_sided, one_sided, low, high, partial_r, _] = expected;
        close(fit.estimate, estimate, TOLERANCE);
        close(fit.std_error, se, TOLERANCE);
        let (one, two) = fit.p_values();
        close(two, two_sided, TOLERANCE);
        close(one, one_sided, TOLERANCE);
        close(fit.estimate - fit.half_width(0.95), low, TOLERANCE);
        close(fit.estimate + fit.half_width(0.95), high, TOLERANCE);
        close(fit.partial_r(), partial_r, TOLERANCE);
        close(fit.p_value, f_p, TOLERANCE);
        close(fit.partial_r2, eta2, TOLERANCE);
    }

    #[test]
    fn linear_model_matches_r_lm() {
        // R 4.5.3 lm, summary.lm, confint and anova.
        check_lm(
            &two(&[]).linear_model(&Y),
            [
                0.069999999999999979,
                0.022523214112595932,
                0.0060733717479542568,
                0.0030366858739771284,
                0.022680483053779191,
                0.11731951694622077,
                0.59094747543614556,
                0.0,
            ],
            0.0060733717479542456,
            0.34921891872435384,
        );
        check_lm(
            &two(&[C::Age, C::Sex]).linear_model(&Y),
            [
                0.067201065112540204,
                0.023300077516358705,
                0.010789881345655216,
                0.0053949406728276078,
                0.017807107313345387,
                0.11659502291173501,
                0.58485966518714838,
                0.0,
            ],
            0.010789881345655249,
            0.34206082796282328,
        );
        check_lm(
            &two(&[C::Site]).linear_model(&Y),
            [
                0.069565217391304321,
                0.022232446188309284,
                0.0064742582790536501,
                0.003237129139526825,
                0.022434536902056094,
                0.11669589788055254,
                0.61613244882534912,
                0.0,
            ],
            0.0064742582790536405,
            0.37961919449552156,
        );
        // Three groups: the F test of both group indicators.
        let fit = three(&[C::Age, C::Sex]).linear_model(&Y);
        close(fit.p_value, 0.39706695770044803, 1e-9);
        close(fit.partial_r2, 0.11587195579045406, 1e-9);
        // A numeric field (age) given sex and site: the partial correlation.
        let design = Design::numeric(&covariates(&[C::Sex, C::Site]), &AGE);
        check_lm(
            &design.linear_model(&Y),
            [
                -0.0027178441326926052,
                0.0014251658662290533,
                0.07585297305367357,
                0.96207351347316328,
                -0.005755513270613825,
                0.00031982500522861413,
                -0.44174696482582054,
                0.0,
            ],
            0.075852973053673459,
            0.1951403809328249,
        );
    }

    #[test]
    fn linear_model_without_covariates_is_the_t_test_anova_and_pearson() {
        use crate::stats::correlation::correlation_p_value;
        use crate::stats::two_group::t_test;
        let (group1, group2) = Y.split_at(9);
        let t = t_test(group1, group2, 0.95);
        let fit = two(&[]).linear_model(&Y);
        let (one, two_sided) = fit.p_values();
        close(one, t.one_sided, 1e-10);
        close(two_sided, t.two_sided, 1e-10);
        close(fit.estimate * 100.0, t.effect_size, 1e-10);
        close(
            (fit.estimate - fit.half_width(0.95)) * 100.0,
            t.lower_ci,
            1e-10,
        );
        close(
            (fit.estimate + fit.half_width(0.95)) * 100.0,
            t.upper_ci,
            1e-10,
        );

        let groups: Vec<&[f64]> = vec![&Y[..6], &Y[6..13], &Y[13..]];
        let anova = MultiGroupTest::Anova.run(&groups).0;
        let fit = three(&[]).linear_model(&Y);
        close(fit.p_value, anova, 1e-10);
        close(
            fit.partial_r2,
            crate::stats::effect_size::eta_squared(&groups),
            1e-10,
        );

        let r = CorrelationMethod::Pearson.coefficient(&Y, &AGE).unwrap();
        let fit = Design::numeric(&Covariates::none(), &AGE).linear_model(&Y);
        close(fit.partial_r(), r, 1e-10);
        close(fit.p_value, correlation_p_value(r, 20), 1e-10);
    }

    /// Checks Firth's regression with one coefficient of interest against
    /// logistf: estimate, profile interval and penalised likelihood-ratio
    /// statistic and p-value.
    #[track_caller]
    fn check_firth(fit: &LogisticFit, expected: [f64; 5]) {
        const TOLERANCE: f64 = 1e-8;
        assert_eq!(fit.note, "");
        close(fit.estimate, expected[0], TOLERANCE);
        close(fit.lower, expected[1], 1e-7);
        close(fit.upper, expected[2], 1e-7);
        close(fit.statistic, expected[3], TOLERANCE);
        close(fit.p_value, expected[4], TOLERANCE);
    }

    #[test]
    fn firth_regression_matches_logistf() {
        // logistf 1.26.1 (logistf, logistftest) with tight convergence.
        check_firth(
            &two(&[C::Age, C::Sex]).logistic(&present(&PRESENT), 0.95),
            [
                1.7594089651802882,
                -0.075788682777927524,
                4.1555866040045206,
                3.5139254997288063,
                0.060855105459494463,
            ],
        );
        // Complete separation: ordinary logistic regression would fail.
        check_firth(
            &two(&[C::Age, C::Sex]).logistic(&present(&SEPARATED), 0.95),
            [
                3.2592985818020641,
                0.71899971792406359,
                8.480510255458956,
                7.1454851477051431,
                0.0075152941083637126,
            ],
        );
        check_firth(
            &two(&[]).logistic(&present(&PRESENT), 0.95),
            [
                1.9016551400512731,
                -0.0015310705377165996,
                4.3631078098443954,
                3.8349140149728242,
                0.050195565632227268,
            ],
        );
        // Three groups: both indicators tested together.
        let fit = three(&[C::Age, C::Sex]).logistic(&present(&PRESENT), 0.95);
        close(fit.statistic, 1.1132808481650791, 1e-8);
        assert_eq!(fit.df, 2.0);
        close(fit.p_value, 0.57313131122355676, 1e-8);
        // The signed root of the statistic gives the one-sided p-value.
        let fit = two(&[]).logistic(&present(&PRESENT), 0.95);
        let (one, _) = fit.p_values();
        close(one, normal_cdf(-3.8349140149728242f64.sqrt()), 1e-8);
    }

    #[test]
    fn stratified_tests_match_coin() {
        // coin 1.4.5, wilcox_test and kruskal_test with "| block",
        // distribution = "asymptotic". coin standardises the rank sum of
        // the first factor level, group 2 there, so its z has the
        // opposite sign.
        let fit = covariates(&[C::Site]);
        let design = Design::two_groups(&fit, 9, 20);
        let rank = design.rank_test(&Y);
        close(rank.z, 2.597630115977839, 1e-12);
        close(rank.p_value, 0.0093869548638794882, 1e-12);
        let rank = two(&[C::Sex]).rank_test(&Y);
        close(rank.z, 2.536131886288536, 1e-12);
        close(rank.p_value, 0.011208451306300988, 1e-12);
        let rank = three(&[C::Sex]).rank_test(&Y);
        close(rank.statistic, 2.3130505876628966, 1e-12);
        assert_eq!(rank.df, 2.0);
        close(rank.p_value, 0.31457734789358804, 1e-12);
        let rank = three(&[C::Site]).rank_test(&Y);
        close(rank.statistic, 2.738569320140865, 1e-12);
        close(rank.p_value, 0.25428879743754518, 1e-12);
    }

    #[test]
    fn strata_that_hold_one_group_each_leave_nothing_to_compare() {
        // The covariate's levels are the groups: within a level there is
        // nothing to compare, which is not that the feature does not vary.
        let mut covariates = Covariates::none();
        covariates.names.push("Batch".to_string());
        let strata: Vec<usize> = (0..20).map(|i| usize::from(i >= 9) + i % 2 * 2).collect();
        // Levels 0 and 2 hold group 1 only, levels 1 and 3 group 2 only.
        covariates.columns.push(Covariate::Categorical(strata, 4));
        let fit = Design::two_groups(&covariates, 9, 20).rank_test(&Y);
        assert_eq!(fit.p_value, 1.0);
        assert_eq!(fit.note, NOT_COMPARABLE_IN_STRATA);
    }

    #[test]
    fn ordinal_regression_matches_clm() {
        // ordinal::clm (logit link), likelihood-ratio test of the model
        // with the groups against the model without them.
        let rank = two(&[C::Age, C::Sex]).rank_test(&Y);
        close(rank.statistic, 9.0354110614652399, 1e-8);
        close(rank.p_value, 0.0026479950505109953, 1e-8);
        assert!(
            rank.z > 0.0,
            "the coefficient of group 1 (2.81) is positive"
        );
        let rank = two(&[C::Age]).rank_test(&Y);
        close(rank.statistic, 9.2841045692778295, 1e-8);
        close(rank.p_value, 0.0023115088743091406, 1e-8);
        let rank = three(&[C::Age, C::Sex]).rank_test(&Y);
        close(rank.statistic, 2.1274942892792552, 1e-8);
        assert_eq!(rank.df, 2.0);
        close(rank.p_value, 0.34516001957140185, 1e-8);
    }

    #[test]
    fn ordinal_regression_of_separated_values_reaches_the_limit_of_the_likelihood() {
        // A feature absent from every sample of group 2: the coefficient of
        // the groups has no finite maximum, and ordinal::clm reports the
        // likelihood-ratio statistic at the limit of the likelihood (with a
        // warning that the Hessian is singular).
        let mut y = Y;
        y[9..].iter_mut().for_each(|v| *v = 0.0);
        let rank = two(&[C::Age]).rank_test(&y);
        assert_eq!(rank.note, "");
        close(rank.statistic, 22.49748657162, 1e-6);
        close(rank.p_value, 2.1041873795745e-06, 1e-10);
        assert!(rank.z > 0.0, "group 1 has the larger values");
        let rank = two(&[C::Age, C::Sex]).rank_test(&y);
        close(rank.statistic, 22.6613624304326, 1e-6);
        // Three groups, the feature absent from the first.
        let mut y = Y;
        y[..6].iter_mut().for_each(|v| *v = 0.0);
        let rank = three(&[C::Age]).rank_test(&y);
        assert_eq!(rank.note, "");
        close(rank.statistic, 15.3532535173094, 1e-6);
        assert_eq!(rank.df, 2.0);
    }

    #[test]
    fn the_units_of_a_numeric_covariate_do_not_change_a_test() {
        // Age as it is, in millionths, and with a million added (a year or
        // a date written as a number): the same model, and so the same
        // tests. Unscaled, the iterative fits could not reach the
        // coefficients of the last two (Firth's estimate came out as 0.40,
        // p = 0.31, for logistf's 1.877, p = 0.050).
        let design = |age: Vec<f64>| {
            let mut covariates = Covariates::none();
            covariates.names.push("Age".to_string());
            covariates.columns.push(Covariate::Numeric(age));
            Design::two_groups(&covariates, 9, 20)
        };
        let plain = design(AGE.to_vec());
        let logistic = plain.logistic(&present(&PRESENT), 0.95);
        // logistf, presence on age and the groups.
        close(logistic.estimate, 1.8771901331250935, 1e-7);
        close(logistic.p_value, 0.050317715392196649, 1e-7);
        let rank = plain.rank_test(&Y);
        let linear = plain.linear_model(&Y);
        for age in [
            AGE.iter().map(|a| a * 1e-6).collect::<Vec<f64>>(),
            AGE.iter().map(|a| a + 1e6).collect(),
            AGE.iter().map(|a| a + 1e9).collect(),
        ] {
            let other = design(age);
            let fit = other.logistic(&present(&PRESENT), 0.95);
            assert_eq!(fit.note, "");
            close(fit.estimate, logistic.estimate, 1e-6);
            close(fit.p_value, logistic.p_value, 1e-6);
            close(fit.lower, logistic.lower, 1e-5);
            close(fit.upper, logistic.upper, 1e-5);
            let fit = other.rank_test(&Y);
            assert_eq!(fit.note, "");
            close(fit.statistic, rank.statistic, 1e-6);
            let fit = other.linear_model(&Y);
            close(fit.estimate, linear.estimate, 1e-6);
            close(fit.p_value, linear.p_value, 1e-6);
        }
        // A covariate that does not vary is left out, as before.
        let constant = design(vec![0.1; 20]);
        close(
            constant.linear_model(&Y).p_value,
            two(&[]).linear_model(&Y).p_value,
            1e-12,
        );
    }

    #[test]
    fn the_units_of_a_numeric_field_of_interest_do_not_change_a_test() {
        // A numeric field written as a year (or a date as a number) is
        // nearly indistinguishable from the thresholds of the ordinal
        // model unless it is centred; centred, it gives the same test, and
        // the linear model the same slope.
        let design = |age: &[f64]| Design::numeric(&covariates(&[C::Sex]), age);
        let plain = design(&AGE);
        let rank = plain.rank_test(&Y);
        let linear = plain.linear_model(&Y);
        assert_eq!(rank.note, "");
        for shift in [1e3, 1e6, 1e9] {
            let age: Vec<f64> = AGE.iter().map(|a| a + shift).collect();
            let other = design(&age);
            let fit = other.rank_test(&Y);
            assert_eq!(fit.note, "", "{shift}");
            close(fit.statistic, rank.statistic, 1e-6);
            close(fit.p_value, rank.p_value, 1e-6);
            close(fit.z, rank.z, 1e-6);
            let fit = other.linear_model(&Y);
            close(fit.estimate, linear.estimate, 1e-9);
            close(fit.p_value, linear.p_value, 1e-9);
            close(fit.partial_r(), linear.partial_r(), 1e-9);
        }
    }

    #[test]
    fn firth_weights_do_not_vanish_far_out() {
        // At eta = 40 the probability rounds to one, but the weight
        // pi (1 - pi) is about 4e-18, not zero.
        let one = [1.0; 4];
        let z = [40.0, 0.5, -1.0, -40.0];
        let x: Vec<&[f64]> = vec![&one, &z];
        let (_, _, fitted) = firth_state(&x, &[1.0, 1.0, 0.0, 0.0], &[0.0, 1.0]).unwrap();
        assert_eq!(fitted[0].0, 1.0);
        for (i, &(pi, w)) in fitted.iter().enumerate() {
            let expected = logistic(z[i]) * logistic(-z[i]);
            assert!(
                w > 0.0 && (w - expected).abs() <= 1e-15 * expected,
                "{i}: {pi} {w}"
            );
        }
    }

    #[test]
    fn firth_profile_limits_on_a_nearly_flat_likelihood() {
        // Age nearly separates presence from absence, so the profile
        // likelihood is very flat and the fits run far out. logistf
        // 1.26.1 gives -6.93653 and 3.31599 (warning that its search
        // reached its iteration limit).
        let one = [1.0; 10];
        let age = [34.0, 51.0, 29.0, 60.0, 42.0, 55.0, 31.0, 58.0, 44.0, 36.0];
        let site = [0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0];
        let group = [1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let y = [1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0];
        let x: Vec<&[f64]> = vec![&one, &age, &site, &group];
        let full = firth(&x, &y, &[], &[0.0; 4]).unwrap();
        close(full.beta[3], 0.05395232, 1e-6);
        let critical = z_score(0.95).powi(2);
        close(
            profile_bound(&x, &y, &full, 3, critical, -1.0).unwrap(),
            -6.9365336,
            1e-6,
        );
        close(
            profile_bound(&x, &y, &full, 3, critical, 1.0).unwrap(),
            3.3159946,
            1e-6,
        );
    }

    #[test]
    fn groups_that_are_the_covariate_are_degenerate() {
        // A covariate equal to the groups leaves nothing to test.
        let groups = Covariate::Categorical((0..20).map(|i| usize::from(i < 9)).collect(), 2);
        let mut c = Covariates::none();
        c.names.push("Same".to_string());
        c.columns.push(groups);
        let design = Design::two_groups(&c, 9, 20);
        assert_eq!(design.linear_model(&Y).note, GROUPS_ALIASED);
        // A feature with the same value everywhere differs in nothing.
        let constant = two(&[C::Age]).linear_model(&[0.25; 20]);
        assert_eq!(constant.note, NO_RESIDUAL_VARIANCE);
        assert_eq!(constant.p_values(), (0.5, 1.0));
        assert_eq!(constant.p_value, 1.0);
        assert_eq!(
            design.logistic(&present(&PRESENT), 0.95).note,
            GROUPS_ALIASED
        );
        // Every stratum has samples of one group only.
        assert_eq!(design.rank_test(&Y).p_value, 1.0);
    }

    #[test]
    fn qr_leaves_out_aliased_columns() {
        let n = 5;
        let columns = vec![
            vec![1.0; n],
            vec![1.0, 2.0, 3.0, 4.0, 5.0],
            vec![2.0, 4.0, 6.0, 8.0, 10.0],
            vec![0.0, 1.0, 0.0, 1.0, 1.0],
        ];
        let qr = Qr::new(&columns, n);
        assert_eq!(qr.kept, [0, 1, 3]);
    }
}
