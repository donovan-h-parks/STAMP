//! Hypothesis tests comparing the proportion of a feature in two groups of
//! samples.

use super::ci::SampleCi;
use super::dist::{normal_cdf, t_cdf, t_isf};
use super::parallel::{extend_in_chunks, in_chunks, shuffle, Streams};
use super::presence::{fisher_presence, mcnemar};
use super::results::Control;
use super::two_sample::{random_index, SampleTest};
use super::{sample_variance, StampRng, StatsSettings};
use rand_distr::{Binomial, Distribution};

/// Result of a two-group test on one feature. The effect size is the
/// difference between the mean proportions of the groups, in percent, and the
/// confidence interval is for that difference.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupOutcome {
    pub one_sided: f64,
    pub two_sided: f64,
    pub lower_ci: f64,
    pub upper_ci: f64,
    pub effect_size: f64,
    pub note: &'static str,
}

/// Statistical tests for two groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum GroupTest {
    /// Presence or absence of the feature in the samples of each group.
    FisherPresence,
    MannWhitney,
    /// Presence or absence, for samples in pairs.
    McNemar,
    PairedT,
    TTest,
    Welch,
    White,
    WilcoxonSignedRank,
}

const TOO_FEW_SAMPLES: &str = "degenerate case: both groups must contain at least 2 samples";
const NOT_PAIRED: &str =
    "degenerate case: a paired test needs the samples of the two groups in matching pairs";
const TOO_FEW_PAIRS: &str = "degenerate case: a paired test needs at least 2 pairs";
pub(crate) const ZERO_PARENT: &str = "degenerate case: parent group had a count of zero";
const ZERO_VARIANCE: &str = "degenerate case: variance of both groups is zero";
const WHITE_ZERO_VARIANCE: &str =
    "degenerate case: zero variance for both groups; variance set to 1e-6.";
const WHITE_FISHER: &str = "heuristic: statistics calculated with Fisher's test";

impl GroupTest {
    pub const ALL: [GroupTest; 8] = [
        GroupTest::FisherPresence,
        GroupTest::MannWhitney,
        GroupTest::McNemar,
        GroupTest::PairedT,
        GroupTest::TTest,
        GroupTest::Welch,
        GroupTest::White,
        GroupTest::WilcoxonSignedRank,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GroupTest::FisherPresence => "Fisher's exact test (presence/absence)",
            GroupTest::McNemar => "McNemar's test (presence/absence)",
            GroupTest::MannWhitney => "Mann-Whitney U test",
            GroupTest::PairedT => "Paired t-test",
            GroupTest::WilcoxonSignedRank => "Wilcoxon signed-rank test",
            GroupTest::TTest => "t-test (equal variance)",
            GroupTest::Welch => "Welch's t-test",
            GroupTest::White => "White's non-parametric t-test",
        }
    }

    pub fn from_name(name: &str) -> Option<GroupTest> {
        Self::ALL.into_iter().find(|t| t.name() == name)
    }

    /// Name of the confidence-interval method that goes with the test.
    pub fn ci_method(self) -> &'static str {
        match self {
            GroupTest::FisherPresence | GroupTest::McNemar => "DP: bootstrap",
            GroupTest::MannWhitney => "DP: bootstrap",
            GroupTest::PairedT => "DP: paired t-test inverted",
            GroupTest::WilcoxonSignedRank => "DP: bootstrap",
            GroupTest::TTest => "DP: t-test inverted",
            GroupTest::Welch => "DP: Welch's inverted",
            GroupTest::White => "DP: bootstrap",
        }
    }

    /// True if the result depends on the random seed.
    pub fn is_stochastic(self) -> bool {
        // The Mann-Whitney p-values are not random; its bootstrap
        // confidence intervals are.
        matches!(
            self,
            GroupTest::White
                | GroupTest::MannWhitney
                | GroupTest::WilcoxonSignedRank
                | GroupTest::FisherPresence
                | GroupTest::McNemar
        )
    }

    /// True if the test asks only in how many samples of each group the
    /// feature is present (above zero), not how abundant it is.
    pub fn is_presence(self) -> bool {
        matches!(self, GroupTest::FisherPresence | GroupTest::McNemar)
    }

    /// True if the test compares each sample of the first group with its
    /// partner in the second: the samples of the two groups must then be
    /// given in the same order, pair by pair.
    pub fn is_paired(self) -> bool {
        matches!(
            self,
            GroupTest::PairedT | GroupTest::WilcoxonSignedRank | GroupTest::McNemar
        )
    }

    /// The test of the same kind for samples in pairs: the paired t-test for
    /// the t-tests, the Wilcoxon signed-rank test for the rank and
    /// permutation tests, McNemar's test for Fisher's test of presence.
    pub fn paired_form(self) -> GroupTest {
        match self {
            GroupTest::TTest | GroupTest::Welch | GroupTest::PairedT => GroupTest::PairedT,
            GroupTest::MannWhitney | GroupTest::White | GroupTest::WilcoxonSignedRank => {
                GroupTest::WilcoxonSignedRank
            }
            GroupTest::FisherPresence | GroupTest::McNemar => GroupTest::McNemar,
        }
    }

    /// The test of the same kind for samples that are not in pairs.
    pub fn unpaired_form(self) -> GroupTest {
        match self {
            GroupTest::PairedT => GroupTest::Welch,
            GroupTest::WilcoxonSignedRank => GroupTest::MannWhitney,
            GroupTest::McNemar => GroupTest::FisherPresence,
            test => test,
        }
    }

    /// The one-sided and two-sided p-values of the test on values that are
    /// not proportions (transformed values, say), for which the effect
    /// size and confidence interval of [`GroupTest::run_all`] would mean
    /// nothing. `None` for White's test, which works on all features at
    /// once and on counts.
    pub fn p_values(self, values1: &[f64], values2: &[f64]) -> Option<(f64, f64)> {
        self.p_values_and_note(values1, values2)
            .map(|(one_sided, two_sided, _)| (one_sided, two_sided))
    }

    /// [`GroupTest::p_values`], with the note the test gives about them
    /// (empty, or a degenerate case such as zero variance).
    pub fn p_values_and_note(
        self,
        values1: &[f64],
        values2: &[f64],
    ) -> Option<(f64, f64, &'static str)> {
        let from_tails =
            |(lower, upper): (f64, f64)| (upper.min(1.0), (2.0 * lower.min(upper)).min(1.0), "");
        let of = |outcome: GroupOutcome| (outcome.one_sided, outcome.two_sided, outcome.note);
        match self {
            GroupTest::TTest => Some(of(t_test(values1, values2, 0.95))),
            GroupTest::Welch => Some(of(welch(values1, values2, 0.95))),
            GroupTest::PairedT => Some(of(paired_t(values1, values2, 0.95))),
            GroupTest::MannWhitney => {
                if values1.is_empty() || values2.is_empty() {
                    return Some(of(too_few_samples()));
                }
                Some(from_tails(mann_whitney_tails(values1, values2)))
            }
            GroupTest::WilcoxonSignedRank => {
                if let Some(degenerate) = unpaired_or_too_few_pairs(values1, values2) {
                    return Some(of(degenerate));
                }
                Some(from_tails(signed_rank_tails(values1, values2)))
            }
            // Counts, and presence, are not to be read from other values.
            GroupTest::White | GroupTest::FisherPresence | GroupTest::McNemar => None,
        }
    }

    /// Run the test on every feature. For each feature, `seq1` and `parent1`
    /// hold the feature and parent counts of the samples in group 1, and
    /// likewise for group 2.
    ///
    /// `progress(done, total)` is called as work proceeds; returning `false`
    /// cancels the run, in which case `None` is returned.
    pub fn run_all(
        self,
        features: &[FeatureCounts<'_>],
        coverage: f64,
        settings: &StatsSettings,
        rng: &mut StampRng,
        progress: &mut dyn FnMut(usize, usize) -> bool,
    ) -> Option<Vec<GroupOutcome>> {
        match self {
            GroupTest::TTest | GroupTest::Welch => {
                let mut out = Vec::with_capacity(features.len());
                for (i, f) in features.iter().enumerate() {
                    if !progress(i, features.len()) {
                        return None;
                    }
                    let (prop1, zero1) = proportions(f.seq1, f.parent1);
                    let (prop2, zero2) = proportions(f.seq2, f.parent2);
                    let mut outcome = if self == GroupTest::TTest {
                        t_test(&prop1, &prop2, coverage)
                    } else {
                        welch(&prop1, &prop2, coverage)
                    };
                    if (zero1 || zero2) && outcome.note.is_empty() {
                        outcome.note = ZERO_PARENT;
                    }
                    out.push(outcome);
                }
                Some(out)
            }
            GroupTest::MannWhitney | GroupTest::PairedT | GroupTest::WilcoxonSignedRank => {
                let mut out = Vec::with_capacity(features.len());
                for (i, f) in features.iter().enumerate() {
                    if !progress(i, features.len()) {
                        return None;
                    }
                    let (prop1, zero1) = proportions(f.seq1, f.parent1);
                    let (prop2, zero2) = proportions(f.seq2, f.parent2);
                    let mut outcome = match self {
                        GroupTest::PairedT => paired_t(&prop1, &prop2, coverage),
                        GroupTest::WilcoxonSignedRank => {
                            wilcoxon_signed_rank(&prop1, &prop2, coverage, settings.replicates, rng)
                        }
                        _ => mann_whitney(&prop1, &prop2, coverage, settings.replicates, rng),
                    };
                    if (zero1 || zero2) && outcome.note.is_empty() {
                        outcome.note = ZERO_PARENT;
                    }
                    out.push(outcome);
                }
                Some(out)
            }
            GroupTest::FisherPresence | GroupTest::McNemar => {
                let mut out = Vec::with_capacity(features.len());
                for (i, f) in features.iter().enumerate() {
                    if !progress(i, features.len()) {
                        return None;
                    }
                    let (prop1, zero1) = proportions(f.seq1, f.parent1);
                    let (prop2, zero2) = proportions(f.seq2, f.parent2);
                    // The test says nothing about the size of a difference:
                    // the effect size and its interval are those of the
                    // rank-based test of the same design.
                    let mut outcome = if self == GroupTest::McNemar {
                        wilcoxon_signed_rank(&prop1, &prop2, coverage, settings.replicates, rng)
                    } else {
                        mann_whitney(&prop1, &prop2, coverage, settings.replicates, rng)
                    };
                    if outcome.note.is_empty() {
                        let present = |seq: &[f64]| seq.iter().filter(|&&v| v > 0.0).count();
                        let (one_sided, two_sided) = if self == GroupTest::McNemar {
                            let only = |a: &[f64], b: &[f64]| {
                                a.iter()
                                    .zip(b)
                                    .filter(|(x, y)| **x > 0.0 && **y <= 0.0)
                                    .count()
                            };
                            mcnemar(only(f.seq1, f.seq2), only(f.seq2, f.seq1))
                        } else {
                            fisher_presence(
                                present(f.seq1),
                                f.seq1.len(),
                                present(f.seq2),
                                f.seq2.len(),
                            )
                        };
                        outcome.one_sided = one_sided;
                        outcome.two_sided = two_sided;
                        if zero1 || zero2 {
                            outcome.note = ZERO_PARENT;
                        }
                    }
                    out.push(outcome);
                }
                Some(out)
            }
            GroupTest::White => white(features, coverage, settings, rng, progress),
        }
    }
}

/// Counts of one feature, and of its parent category, in the samples of two
/// groups.
#[derive(Debug, Clone, Copy)]
pub struct FeatureCounts<'a> {
    pub seq1: &'a [f64],
    pub seq2: &'a [f64],
    pub parent1: &'a [f64],
    pub parent2: &'a [f64],
}

/// Proportions of a feature in each sample, and whether any parent was empty.
pub(crate) fn proportions(seq: &[f64], parent: &[f64]) -> (Vec<f64>, bool) {
    let mut any_zero = false;
    let values = seq
        .iter()
        .zip(parent)
        .map(|(&s, &p)| {
            if p > 0.0 {
                s / p
            } else {
                any_zero = true;
                0.0
            }
        })
        .collect();
    (values, any_zero)
}

fn mean(values: &[f64]) -> f64 {
    super::mean(values)
}

fn too_few_samples() -> GroupOutcome {
    GroupOutcome {
        one_sided: 0.5,
        two_sided: 1.0,
        lower_ci: 0.0,
        upper_ci: 0.0,
        effect_size: 0.0,
        note: TOO_FEW_SAMPLES,
    }
}

/// The outcome of a paired test whose samples are not in pairs or form
/// fewer than two pairs; `None` when the test can be run. Shared by the
/// paired tests and [`GroupTest::p_values_and_note`] so the note is the same
/// whichever way a paired test is reached.
fn unpaired_or_too_few_pairs(prop1: &[f64], prop2: &[f64]) -> Option<GroupOutcome> {
    let note = if prop1.len() != prop2.len() {
        NOT_PAIRED
    } else if prop1.len() < 2 {
        TOO_FEW_PAIRS
    } else {
        return None;
    };
    Some(GroupOutcome {
        note,
        ..too_few_samples()
    })
}

/// Outcome from the lower-tail probability of the statistic.
fn outcome(p_lower: f64, dp: f64, half_width: f64, note: &'static str) -> GroupOutcome {
    GroupOutcome {
        one_sided: 1.0 - p_lower,
        two_sided: 2.0 * p_lower.min(1.0 - p_lower),
        lower_ci: (dp - half_width) * 100.0,
        upper_ci: (dp + half_width) * 100.0,
        effect_size: dp * 100.0,
        note,
    }
}

/// Outcome of a t statistic with `df` degrees of freedom. The tails are
/// computed directly rather than as one minus the CDF, so that p-values far
/// below 1e-16 keep their value.
fn t_outcome(t: f64, df: f64, dp: f64, half_width: f64, note: &'static str) -> GroupOutcome {
    GroupOutcome {
        one_sided: t_cdf(-t, df),
        two_sided: (2.0 * t_cdf(-t.abs(), df)).min(1.0),
        lower_ci: (dp - half_width) * 100.0,
        upper_ci: (dp + half_width) * 100.0,
        effect_size: dp * 100.0,
        note,
    }
}

/// With no variance in either group, any difference in means is taken as
/// real. The statistic is then +inf when group 1 has the larger mean (lower
/// tail 1, one-sided p 0) and -inf when it has the smaller (one-sided p 1).
/// STAMP v2 gave a lower tail of 0 for any difference, so its one-sided p
/// was 1 exactly when group 1 had the larger mean.
fn zero_variance(mean1: f64, mean2: f64) -> GroupOutcome {
    let p_lower = if mean1 > mean2 {
        1.0
    } else if mean1 < mean2 {
        0.0
    } else {
        0.5
    };
    outcome(p_lower, mean1 - mean2, 0.0, ZERO_VARIANCE)
}

/// Student's t-test assuming equal variances, on proportions.
pub fn t_test(prop1: &[f64], prop2: &[f64], coverage: f64) -> GroupOutcome {
    let (n1, n2) = (prop1.len() as f64, prop2.len() as f64);
    if prop1.len() < 2 || prop2.len() < 2 {
        return too_few_samples();
    }
    let (mean1, mean2) = (mean(prop1), mean(prop2));
    let dof = n1 + n2 - 2.0;
    let pooled_var =
        ((n1 - 1.0) * sample_variance(prop1) + (n2 - 1.0) * sample_variance(prop2)) / dof;
    let denom = pooled_var.sqrt() * (1.0 / n1 + 1.0 / n2).sqrt();
    if denom == 0.0 {
        return zero_variance(mean1, mean2);
    }
    let dp = mean1 - mean2;
    let t = dp / denom;
    let t_critical = t_isf(0.5 * (1.0 - coverage), dof);
    t_outcome(t, dof, dp, t_critical * denom, "")
}

/// Welch's t-test (unequal variances), on proportions.
pub fn welch(prop1: &[f64], prop2: &[f64], coverage: f64) -> GroupOutcome {
    let (n1, n2) = (prop1.len() as f64, prop2.len() as f64);
    if prop1.len() < 2 || prop2.len() < 2 {
        return too_few_samples();
    }
    let (mean1, mean2) = (mean(prop1), mean(prop2));
    let norm_var1 = sample_variance(prop1) / n1;
    let norm_var2 = sample_variance(prop2) / n2;
    let unpooled_var = norm_var1 + norm_var2;
    if unpooled_var == 0.0 {
        return zero_variance(mean1, mean2);
    }
    let std_err = unpooled_var.sqrt();
    let dp = mean1 - mean2;
    let dof = unpooled_var * unpooled_var
        / (norm_var1 * norm_var1 / (n1 - 1.0) + norm_var2 * norm_var2 / (n2 - 1.0));
    let t = dp / std_err;
    let t_critical = t_isf(0.5 * (1.0 - coverage), dof);
    t_outcome(t, dof, dp, t_critical * std_err, "")
}

/// Ranks of the values of two groups taken together, ties sharing the
/// average of the ranks they span. Returns the sum of the ranks of the
/// first group and the sum of `t^3 - t` over the sizes `t` of the sets of
/// tied values.
fn rank_sum(first: &[f64], second: &[f64]) -> (f64, f64) {
    let mut values: Vec<(f64, bool)> = first
        .iter()
        .map(|&v| (v, true))
        .chain(second.iter().map(|&v| (v, false)))
        .collect();
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut sum, mut ties) = (0.0, 0.0);
    let mut start = 0;
    while start < values.len() {
        let mut end = start + 1;
        while end < values.len() && values[end].0 == values[start].0 {
            end += 1;
        }
        // Ranks start + 1 ..= end share their average.
        let rank = (start + 1 + end) as f64 / 2.0;
        let tied = (end - start) as f64;
        ties += tied * tied * tied - tied;
        sum += rank * values[start..end].iter().filter(|v| v.1).count() as f64;
        start = end;
    }
    (sum, ties)
}

/// Exact lower and upper tail probabilities of the Mann-Whitney statistic
/// `u` for groups of `n1` and `n2` values without ties: `P(U <= u)` and
/// `P(U >= u)`.
fn mann_whitney_exact(u: f64, n1: usize, n2: usize) -> (f64, f64) {
    let most = n1 * n2;
    let at = (u.round().max(0.0) as usize).min(most);
    // The distribution is that of the smaller group against the larger,
    // reflected when the first group is the larger: U counts the pairs in
    // which the first group's value is the larger.
    let (small, large) = (n1.min(n2), n1.max(n2));
    let counts = mann_whitney_counts(small, large);
    let count = |k: usize| {
        if n1 <= n2 {
            counts[k]
        } else {
            counts[most - k]
        }
    };
    let total: f64 = counts.iter().sum();
    (
        (0..=at).map(count).sum::<f64>() / total,
        (at..=most).map(count).sum::<f64>() / total,
    )
}

/// The number of arrangements of `m` values of one group and `n` of
/// another, without ties, for each value of the Mann-Whitney statistic
/// (0 to m * n). Every feature of an analysis has groups of the same sizes,
/// so the last counts are kept for the next feature.
fn mann_whitney_counts(m: usize, n: usize) -> std::rc::Rc<Vec<f64>> {
    /// The group sizes and their counts.
    type Counts = ((usize, usize), std::rc::Rc<Vec<f64>>);
    thread_local! {
        static LAST: std::cell::RefCell<Option<Counts>> = const { std::cell::RefCell::new(None) };
    }
    if let Some(counts) = LAST.with(|last| {
        last.borrow()
            .as_ref()
            .filter(|(key, _)| *key == (m, n))
            .map(|(_, counts)| std::rc::Rc::clone(counts))
    }) {
        return counts;
    }
    // ways[i][k], for j values of the second group so far: the number of
    // arrangements of i values of the first group and those j with
    // statistic k. The largest value is either from the first group, which
    // then exceeds all j of the second, or from the second, which adds
    // nothing: ways(i, j, k) = ways(i - 1, j, k - j) + ways(i, j - 1, k).
    // Only the rows of the current j are kept, (m + 1) * (m * n + 1)
    // numbers, where a table over i, j and k needed (n + 1) times as many.
    let most = m * n;
    let mut ways = vec![vec![0.0f64; most + 1]; m + 1];
    for row in ways.iter_mut() {
        row[0] = 1.0;
    }
    for j in 1..=n {
        for i in 1..=m {
            let (before, rest) = ways.split_at_mut(i);
            let (previous, row) = (&before[i - 1], &mut rest[0]);
            for k in j..=i * j {
                row[k] += previous[k - j];
            }
        }
    }
    let counts = std::rc::Rc::new(ways.swap_remove(m));
    LAST.with(|last| *last.borrow_mut() = Some(((m, n), std::rc::Rc::clone(&counts))));
    counts
}

/// Probabilities of a Mann-Whitney statistic at most, and at least, the
/// one observed. Neither group may be empty.
fn mann_whitney_tails(prop1: &[f64], prop2: &[f64]) -> (f64, f64) {
    let (n1, n2) = (prop1.len() as f64, prop2.len() as f64);
    let (rank_sum1, ties) = rank_sum(prop1, prop2);
    let u = rank_sum1 - n1 * (n1 + 1.0) / 2.0;
    let centre = n1 * n2 / 2.0;

    if ties == 0.0 && (prop1.len() <= 8 || prop2.len() <= 8) {
        mann_whitney_exact(u, prop1.len(), prop2.len())
    } else {
        let n = n1 + n2;
        let variance = n1 * n2 / 12.0 * ((n + 1.0) - ties / (n * (n - 1.0)));
        if variance <= 0.0 {
            // Every value is the same.
            (1.0, 1.0)
        } else {
            let sd = variance.sqrt();
            (
                normal_cdf((u - centre + 0.5) / sd),
                normal_cdf(-(u - centre - 0.5) / sd),
            )
        }
    }
}

/// The Mann-Whitney U test (Wilcoxon rank-sum test), on proportions: do
/// the values of one group tend to be larger than those of the other?
///
/// The p-value is exact when there are no ties and either group has eight
/// values or fewer, and otherwise from the normal approximation with
/// corrections for ties and for continuity, as in SciPy. The test itself
/// gives no interval for the difference between the mean proportions, so
/// that comes from the bootstrap, as for White's test.
pub fn mann_whitney(
    prop1: &[f64],
    prop2: &[f64],
    coverage: f64,
    replicates: usize,
    rng: &mut StampRng,
) -> GroupOutcome {
    if prop1.is_empty() || prop2.is_empty() {
        return too_few_samples();
    }
    let (lower, upper) = mann_whitney_tails(prop1, prop2);
    let (low, high) = bootstrap_ci(prop1, prop2, coverage, replicates.max(1), rng);
    GroupOutcome {
        one_sided: upper.min(1.0),
        two_sided: (2.0 * lower.min(upper)).min(1.0),
        lower_ci: low * 100.0,
        upper_ci: high * 100.0,
        effect_size: (mean(prop1) - mean(prop2)) * 100.0,
        note: "",
    }
}

/// Paired t-test on proportions: the samples of the two groups are taken
/// in pairs, in the order given, and the differences within the pairs are
/// tested against zero.
pub fn paired_t(prop1: &[f64], prop2: &[f64], coverage: f64) -> GroupOutcome {
    if let Some(degenerate) = unpaired_or_too_few_pairs(prop1, prop2) {
        return degenerate;
    }
    let differences: Vec<f64> = prop1.iter().zip(prop2).map(|(a, b)| a - b).collect();
    let n = differences.len() as f64;
    let dp = mean(&differences);
    let std_err = (sample_variance(&differences) / n).sqrt();
    if std_err == 0.0 {
        return zero_variance(dp, 0.0);
    }
    let dof = n - 1.0;
    let t = dp / std_err;
    let t_critical = t_isf(0.5 * (1.0 - coverage), dof);
    t_outcome(t, dof, dp, t_critical * std_err, "")
}

/// Most pairs for which the distribution of the signed-rank statistic is
/// worked out exactly, as in SciPy.
const SIGNED_RANK_EXACT_PAIRS: usize = 50;

/// Probabilities of a Wilcoxon signed-rank statistic (the sum of the ranks
/// of the pairs in which the first value is the larger) at most, and at
/// least, the one observed. Pairs with no difference are left out. With 50
/// pairs or fewer the distribution is exact, ties included; otherwise it
/// is the normal approximation with the correction for ties.
pub(super) fn signed_rank_tails(prop1: &[f64], prop2: &[f64]) -> (f64, f64) {
    let mut differences: Vec<f64> = prop1
        .iter()
        .zip(prop2)
        .map(|(a, b)| a - b)
        .filter(|d| *d != 0.0)
        .collect();
    if differences.is_empty() {
        return (1.0, 1.0);
    }
    differences.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
    let n = differences.len();
    // Twice the rank of each difference by size, so that the average rank
    // shared by tied differences is a whole number.
    let mut doubled = vec![0usize; n];
    let mut ties = 0.0;
    let mut start = 0;
    while start < n {
        let mut end = start + 1;
        while end < n && differences[end].abs() == differences[start].abs() {
            end += 1;
        }
        let tied = (end - start) as f64;
        ties += tied * tied * tied - tied;
        for rank in &mut doubled[start..end] {
            // Ranks start + 1 to end: their average, doubled.
            *rank = start + end + 1;
        }
        start = end;
    }
    let observed: usize = differences
        .iter()
        .zip(&doubled)
        .filter(|(d, _)| **d > 0.0)
        .map(|(_, rank)| rank)
        .sum();

    if n <= SIGNED_RANK_EXACT_PAIRS {
        // Probability of each (doubled) sum when every pair is as likely
        // to fall one way as the other.
        let total: usize = doubled.iter().sum();
        let mut probability = vec![0.0f64; total + 1];
        probability[0] = 1.0;
        let mut reached = 0;
        for &rank in &doubled {
            for sum in (0..=reached).rev() {
                let half = 0.5 * probability[sum];
                probability[sum] = half;
                probability[sum + rank] += half;
            }
            // Sums are filled from the top down, so each pair is counted
            // once.
            reached += rank;
        }
        let lower: f64 = probability[..=observed].iter().sum();
        let upper: f64 = probability[observed..].iter().sum();
        (lower.min(1.0), upper.min(1.0))
    } else {
        let n = n as f64;
        let centre = n * (n + 1.0) / 4.0;
        let variance = n * (n + 1.0) * (2.0 * n + 1.0) / 24.0 - ties / 48.0;
        let z = (observed as f64 / 2.0 - centre) / variance.sqrt();
        (normal_cdf(z), normal_cdf(-z))
    }
}

/// Wilcoxon signed-rank test on proportions: the rank-based test for
/// samples in pairs, taken in the order given.
///
/// Pairs with no difference are left out; the p-value is exact for 50
/// pairs that differ or fewer, tied differences included (the permutation
/// distribution of the tied ranks, as R's `exactRankTests::wilcox.exact`),
/// and otherwise from the normal approximation without a continuity
/// correction (SciPy's; R's `wilcox.test` corrects for continuity). SciPy's
/// default and R's `wilcox.test` fall back on the normal approximation as
/// soon as there are ties or zeros (SciPy from 14 pairs). The interval for the mean difference comes from the bootstrap,
/// resampling the pairs.
pub fn wilcoxon_signed_rank(
    prop1: &[f64],
    prop2: &[f64],
    coverage: f64,
    replicates: usize,
    rng: &mut StampRng,
) -> GroupOutcome {
    if let Some(degenerate) = unpaired_or_too_few_pairs(prop1, prop2) {
        return degenerate;
    }
    let (lower, upper) = signed_rank_tails(prop1, prop2);
    let differences: Vec<f64> = prop1.iter().zip(prop2).map(|(a, b)| a - b).collect();
    // The pairs are drawn with replacement.
    let pairs = Resample::new(&differences);
    let mut distribution: Vec<f64> = (0..replicates.max(1)).map(|_| pairs.mean(rng)).collect();
    distribution.sort_by(f64::total_cmp);
    let count = distribution.len();
    let tail = 0.5 * (1.0 - coverage);
    let low = (tail * count as f64).floor() as usize;
    let high = (((coverage + tail) * count as f64).ceil() as usize).min(count - 1);
    GroupOutcome {
        one_sided: upper.min(1.0),
        two_sided: (2.0 * lower.min(upper)).min(1.0),
        lower_ci: distribution[low] * 100.0,
        upper_ci: distribution[high] * 100.0,
        effect_size: mean(&differences) * 100.0,
        note: "",
    }
}

/// t statistic with unpooled variance for one feature.
fn white_statistic(prop1: &[f64], prop2: &[f64]) -> (f64, f64, &'static str) {
    let dp = mean(prop1) - mean(prop2);
    let denom = (sample_variance(prop1) / prop1.len() as f64
        + sample_variance(prop2) / prop2.len() as f64)
        .sqrt();
    if denom == 0.0 {
        (dp / 1e-6, dp, WHITE_ZERO_VARIANCE)
    } else {
        (dp / denom, dp, "")
    }
}

/// Values to draw bootstrap samples from: the mean of as many values as
/// there are, drawn at random with replacement.
///
/// Only the values that are not zero add anything to the sum, and most
/// values of a large profile are zero, so the draws are made from them
/// alone: each of the n draws lands on one of the k values that are not
/// zero with probability k / n, and is then equally likely to be any of
/// them, so the number of draws that land on them is binomial (n, k / n),
/// and those draws are drawn from them. The sum, and so the mean, has
/// exactly the distribution of drawing from every value (the zeros added
/// nothing to the sum, even in floating point), with about k draws in
/// place of n.
struct Resample {
    n: usize,
    nonzero: Vec<f64>,
    /// How many of the n draws land on a value that is not zero (none for
    /// no values).
    landing: Option<Binomial>,
}

impl Resample {
    fn new(values: &[f64]) -> Resample {
        let nonzero: Vec<f64> = values.iter().copied().filter(|&v| v != 0.0).collect();
        let n = values.len();
        let landing = (n > 0)
            .then(|| Binomial::new(n as u64, nonzero.len() as f64 / n as f64).ok())
            .flatten();
        Resample {
            n,
            nonzero,
            landing,
        }
    }

    /// The mean of one bootstrap sample.
    fn mean(&self, rng: &mut StampRng) -> f64 {
        let draws = self
            .landing
            .as_ref()
            .map_or(0, |landing| landing.sample(rng)) as usize;
        let k = self.nonzero.len();
        (0..draws)
            .map(|_| self.nonzero[random_index(rng, k)])
            .sum::<f64>()
            / self.n as f64
    }
}

/// Bootstrap confidence interval for the difference in mean proportion:
/// the samples of each group drawn with replacement ([`Resample`]).
fn bootstrap_ci(
    prop1: &[f64],
    prop2: &[f64],
    coverage: f64,
    replicates: usize,
    rng: &mut StampRng,
) -> (f64, f64) {
    let (first, second) = (Resample::new(prop1), Resample::new(prop2));
    let mut distribution: Vec<f64> = (0..replicates)
        .map(|_| first.mean(rng) - second.mean(rng))
        .collect();
    distribution.sort_by(f64::total_cmp);

    let n = distribution.len();
    let tail = 0.5 * (1.0 - coverage);
    let lower = (tail * n as f64).floor() as usize;
    let upper = (((coverage + tail) * n as f64).ceil() as usize).min(n - 1);
    (distribution[lower], distribution[upper])
}

/// White's non-parametric t-test (White et al., 2009): a permutation test on
/// the t statistic, with Fisher's exact test for sparse features and a
/// bootstrap confidence interval.
fn white(
    features: &[FeatureCounts<'_>],
    coverage: f64,
    settings: &StatsSettings,
    rng: &mut StampRng,
    progress: &mut dyn FnMut(usize, usize) -> bool,
) -> Option<Vec<GroupOutcome>> {
    let Some(first) = features.first() else {
        return Some(Vec::new());
    };
    let (n1, n2) = (first.seq1.len(), first.seq2.len());
    // A group of one sample has no variance, so there is no t statistic;
    // the comparisons with it used to come out as p = 1 for every feature
    // (p = 0 in STAMP v2).
    if n1 < 2 || n2 < 2 {
        return Some(vec![too_few_samples(); features.len()]);
    }
    let replicates = settings.replicates.max(1);
    let total_work = replicates + features.len();

    // Each feature's proportions, group 1 followed by group 2.
    let rows: Vec<Vec<f64>> = features
        .iter()
        .map(|f| {
            let mut row = proportions(f.seq1, f.parent1).0;
            row.extend(proportions(f.seq2, f.parent2).0);
            row
        })
        .collect();

    let observed: Vec<(f64, f64, &'static str)> = rows
        .iter()
        .map(|row| white_statistic(&row[..n1], &row[n1..]))
        .collect();

    // A permutation that reproduces the observed split of values gives the
    // observed statistic again, up to rounding. Such ties must not count as
    // more extreme, so comparisons allow for a few units of rounding error.
    const TIE_TOLERANCE: f64 = 1e-9;
    let above = |t: f64| t + TIE_TOLERANCE * t.abs();
    let sum = |values: &[f64]| values.iter().sum::<f64>();

    // With few samples the null statistics of all frequently observed
    // features are pooled to get enough resolution, and only theirs are
    // kept; otherwise each feature is compared with its own null
    // statistics as they are made, and none are kept. (Every statistic of
    // every permutation used to be kept: replicates x features numbers.)
    let pooling = n1 < 8 || n2 < 8;
    let frequent: Vec<usize> = if pooling {
        (0..features.len())
            .filter(|&r| sum(features[r].seq1) >= n1 as f64 || sum(features[r].seq2) >= n2 as f64)
            .collect()
    } else {
        Vec::new()
    };
    let mut pooled: Vec<f64> = Vec::with_capacity(replicates * frequent.len());
    // Per feature: how many permutations gave a statistic above the
    // observed one, and how many a magnitude above its magnitude.
    let mut more_extreme = vec![(0usize, 0usize); if pooling { 0 } else { features.len() }];

    // Null distribution of the t statistics under permutation of the
    // samples. Each permutation shuffles the samples as they are, with its
    // own random numbers, so the permutations can be made on any number of
    // threads; the pooled statistics are sorted and the counts added, which
    // takes no order.
    let permutations = Streams::new(rng);
    let resamples = Streams::new(rng);
    let permuted_statistic = |row: &[f64], order: &[usize], shuffled: &mut [f64]| {
        for (slot, &source) in shuffled.iter_mut().zip(order) {
            *slot = row[source];
        }
        white_statistic(&shuffled[..n1], &shuffled[n1..]).0
    };
    let order_of = |b: usize| {
        let mut order: Vec<usize> = (0..n1 + n2).collect();
        shuffle(&mut order, &mut permutations.get(b));
        order
    };
    let mut pace = |b: usize, _| {
        if progress(b, total_work) {
            Control::Continue
        } else {
            Control::Cancel
        }
    };
    let mut done = 0;
    let made = if pooling {
        // The statistics of the frequent features.
        let permutation = |b: usize| -> Vec<f64> {
            let (order, mut shuffled) = (order_of(b), vec![0.0; n1 + n2]);
            frequent
                .iter()
                .map(|&r| permuted_statistic(&rows[r], &order, &mut shuffled))
                .collect()
        };
        in_chunks(&mut done, replicates, &mut pace, permutation, |chunk| {
            pooled.extend(chunk.into_iter().flatten())
        })
    } else {
        // For every feature, whether the statistic is above the observed
        // one, and whether its magnitude is.
        let permutation = |b: usize| -> Vec<(bool, bool)> {
            let (order, mut shuffled) = (order_of(b), vec![0.0; n1 + n2]);
            rows.iter()
                .zip(&observed)
                .map(|(row, &(t, _, _))| {
                    let statistic = permuted_statistic(row, &order, &mut shuffled);
                    (statistic > above(t), statistic.abs() > above(t.abs()))
                })
                .collect()
        };
        in_chunks(&mut done, replicates, &mut pace, permutation, |chunk| {
            for found in chunk {
                for ((one, two), (above1, above2)) in more_extreme.iter_mut().zip(found) {
                    *one += usize::from(above1);
                    *two += usize::from(above2);
                }
            }
        })
    };
    if made.is_err() {
        return None;
    }

    let mut one_sided = vec![0.0; features.len()];
    let mut two_sided = vec![0.0; features.len()];
    if pooling {
        let greater =
            |sorted: &[f64], value: f64| sorted.len() - sorted.partition_point(|t| *t <= value);
        let pool_size = pooled.len() as f64;
        pooled.sort_by(f64::total_cmp);
        for &r in &frequent {
            one_sided[r] = greater(&pooled, above(observed[r].0)) as f64 / pool_size;
        }
        // The same numbers, as magnitudes, for the two-sided test.
        for t in pooled.iter_mut() {
            *t = t.abs();
        }
        pooled.sort_by(f64::total_cmp);
        for &r in &frequent {
            two_sided[r] = greater(&pooled, above(observed[r].0.abs())) as f64 / pool_size;
        }
    } else {
        for (r, &(one, two)) in more_extreme.iter().enumerate() {
            one_sided[r] = (one + 1) as f64 / (replicates + 1) as f64;
            two_sided[r] = (two + 1) as f64 / (replicates + 1) as f64;
        }
    }

    // Each feature's interval, from its own random numbers.
    let outcome = |r: usize| {
        let rng = &mut resamples.get(r);
        let feature = &features[r];
        // Sparse features are tested on their pooled counts instead, with
        // the interval of those counts. Nothing else draws on the feature's
        // random numbers, so the bootstrap, whose interval they would not
        // use, is not made.
        let (seq1, seq2) = (sum(feature.seq1), sum(feature.seq2));
        if seq1 < n1 as f64 && seq2 < n2 as f64 {
            let (parent1, parent2) = (sum(feature.parent1), sum(feature.parent2));
            let fisher = SampleTest::Fisher.run(seq1, seq2, parent1, parent2, settings, rng);
            let ci = SampleCi::DiffBetweenPropAsymptoticCc.run(
                seq1,
                seq2,
                parent1,
                parent2,
                coverage,
                settings.pseudocount,
            );
            return GroupOutcome {
                one_sided: fisher.one_sided,
                two_sided: fisher.two_sided,
                lower_ci: ci.lower,
                upper_ci: ci.upper,
                effect_size: ci.effect_size,
                note: WHITE_FISHER,
            };
        }
        let (lower, upper) =
            bootstrap_ci(&rows[r][..n1], &rows[r][n1..], coverage, replicates, rng);
        let mut outcome = GroupOutcome {
            one_sided: one_sided[r],
            two_sided: two_sided[r],
            lower_ci: lower * 100.0,
            upper_ci: upper * 100.0,
            effect_size: observed[r].1 * 100.0,
            note: observed[r].2,
        };
        // A feature with the same proportion in every sample gives the
        // statistic 0 in every permutation, none of them more extreme, so
        // when compared with its own null statistics its p-value came out
        // as 1/(replicates + 1) (as in STAMP v2 and Metastats). Compared
        // with pooled null statistics it got the share of the other
        // features' statistics above 0, and 0 when every pooled feature was
        // constant (a parent level whose children are each the whole of
        // it). It shows no difference at all, whichever way it is compared.
        // Its statistics stay in the pool, so the p-values of the other
        // features and the random numbers drawn are unchanged.
        if rows[r].iter().all(|&value| value == rows[r][0]) {
            outcome.one_sided = 0.5;
            outcome.two_sided = 1.0;
        }
        outcome
    };
    let mut out = Vec::with_capacity(features.len());
    let tested = extend_in_chunks(
        &mut out,
        features.len(),
        &mut |r, _| {
            if progress(replicates + r, total_work) {
                Control::Continue
            } else {
                Control::Cancel
            }
        },
        outcome,
    );
    if tested.is_err() {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws whose share of `count` should be `probability`: within five
    /// standard errors of it.
    fn assert_share(count: usize, draws: usize, probability: f64, what: &str) {
        let share = count as f64 / draws as f64;
        let error = (probability * (1.0 - probability) / draws as f64).sqrt();
        assert!(
            (share - probability).abs() <= 5.0 * error + 1e-12,
            "{what}: {share} drawn, {probability} expected"
        );
    }

    /// The number of draws that land on a value that is not zero is
    /// binomial: the sampler gives each count its binomial probability,
    /// for the small and large expected counts of its two algorithms and
    /// the certain cases.
    #[test]
    fn the_binomial_draws_have_their_probabilities() {
        let mut rng = crate::stats::rng_from_seed(3);
        let draws = 200_000;
        for (n, p) in [
            (158u64, 1.0 / 158.0),
            (102, 0.03),
            (260, 0.3),
            (5, 0.4),
            (40, 0.95),
        ] {
            let binomial = Binomial::new(n, p).unwrap();
            let mut counts = vec![0usize; n as usize + 1];
            for _ in 0..draws {
                counts[binomial.sample(&mut rng) as usize] += 1;
            }
            let ln_choose = |k: u64| {
                libm::lgamma((n + 1) as f64)
                    - libm::lgamma((k + 1) as f64)
                    - libm::lgamma((n - k + 1) as f64)
            };
            for (k, &count) in counts.iter().enumerate() {
                let k = k as u64;
                let probability =
                    (ln_choose(k) + k as f64 * p.ln() + (n - k) as f64 * (1.0 - p).ln()).exp();
                assert_share(
                    count,
                    draws,
                    probability,
                    &format!("n = {n}, p = {p}, k = {k}"),
                );
            }
        }
        for (p, certain) in [(0.0, 0), (1.0, 7)] {
            let binomial = Binomial::new(7, p).unwrap();
            assert!((0..100).all(|_| binomial.sample(&mut rng) == certain));
        }
    }

    /// Drawing only the values that are not zero gives the mean of a
    /// bootstrap sample its exact distribution: that of drawing from every
    /// value, found here by going through every bootstrap sample.
    #[test]
    fn bootstrap_means_drawn_from_the_values_that_are_not_zero_are_exact() {
        let mut rng = crate::stats::rng_from_seed(5);
        let draws = 200_000;
        for values in [
            vec![0.0, 0.0, 0.5, 0.0, 0.2],
            vec![0.0, 0.0, 0.0, 0.0, 0.7],
            vec![0.1, 0.4, 0.2, 0.3],
            vec![0.0, -0.25, 0.0, 0.5, 0.0, 0.0],
            vec![0.0, 0.0, 0.0],
        ] {
            let n = values.len();
            // Every bootstrap sample, as n indices, is equally likely.
            let key = |mean: f64| (mean * 1e9).round() as i64;
            let mut exact: std::collections::BTreeMap<i64, f64> = Default::default();
            let samples = n.pow(n as u32);
            for code in 0..samples {
                let (mut rest, mut sum) = (code, 0.0);
                for _ in 0..n {
                    sum += values[rest % n];
                    rest /= n;
                }
                *exact.entry(key(sum / n as f64)).or_default() += 1.0 / samples as f64;
            }
            let resample = Resample::new(&values);
            let mut drawn: std::collections::BTreeMap<i64, usize> = Default::default();
            for _ in 0..draws {
                *drawn.entry(key(resample.mean(&mut rng))).or_default() += 1;
            }
            for mean in drawn.keys() {
                assert!(
                    exact.contains_key(mean),
                    "{values:?}: impossible mean {mean}"
                );
            }
            for (mean, &probability) in &exact {
                let count = drawn.get(mean).copied().unwrap_or(0);
                assert_share(
                    count,
                    draws,
                    probability,
                    &format!("{values:?}, mean {mean}"),
                );
            }
        }
    }
    use crate::stats::rng_from_seed;

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= 1e-9 * expected.abs() + 1e-12,
            "expected {expected}, got {actual}"
        );
    }

    fn run(test: GroupTest, seq1: &[f64], seq2: &[f64], parent: f64) -> GroupOutcome {
        let (parent1, parent2) = (vec![parent; seq1.len()], vec![parent; seq2.len()]);
        let features = [FeatureCounts {
            seq1,
            seq2,
            parent1: &parent1,
            parent2: &parent2,
        }];
        test.run_all(
            &features,
            0.95,
            &StatsSettings::default(),
            &mut rng_from_seed(5),
            &mut |_, _| true,
        )
        .unwrap()
        .remove(0)
    }

    // Reference values from R 4.5.3: `t.test(a, b, var.equal = TRUE)` and
    // `var.equal = FALSE` (Welch), with `alternative = "greater"` for the
    // one-sided p-value. The parent count is one, so the proportions are
    // the values themselves; effect sizes and intervals are in percent.
    #[test]
    fn equal_variance_t_test() {
        let r = run(
            GroupTest::TTest,
            &[5.0, 4.0, 6.0, 4.0, 3.0],
            &[5.0, 2.0, 2.0, 5.0, 6.0, 7.0],
            1.0,
        );
        close(r.one_sided, 0.53714172631726331);
        close(r.two_sided, 0.92571654736547337);
        close(r.lower_ci, -245.93526827844681);
        close(r.upper_ci, 225.93526827844683);
        close(r.effect_size, -10.0);
    }

    #[test]
    fn exact_mann_whitney_needs_little_memory_and_matches_the_full_table() {
        // The full table over i, j and k, as it was computed before.
        fn full(u: f64, n1: usize, n2: usize) -> (f64, f64) {
            let most = n1 * n2;
            let mut ways = vec![vec![vec![0.0f64; most + 1]; n2 + 1]; n1 + 1];
            for (i, by_second) in ways.iter_mut().enumerate() {
                for (j, counts) in by_second.iter_mut().enumerate() {
                    if i == 0 || j == 0 {
                        counts[0] = 1.0;
                    }
                }
            }
            for i in 1..=n1 {
                for j in 1..=n2 {
                    for k in 0..=i * j {
                        let with_first = if k >= j { ways[i - 1][j][k - j] } else { 0.0 };
                        ways[i][j][k] = with_first + ways[i][j - 1][k];
                    }
                }
            }
            let counts = &ways[n1][n2];
            let total: f64 = counts.iter().sum();
            let at = (u.round() as usize).min(most);
            (
                counts[..=at].iter().sum::<f64>() / total,
                counts[at..].iter().sum::<f64>() / total,
            )
        }
        for (n1, n2) in [(1, 1), (3, 5), (5, 3), (8, 8), (2, 9), (9, 2), (7, 12)] {
            for u in 0..=n1 * n2 {
                let (a, b) = mann_whitney_exact(u as f64, n1, n2);
                let (c, d) = full(u as f64, n1, n2);
                assert!(
                    (a - c).abs() < 1e-15 && (b - d).abs() < 1e-15,
                    "{n1} {n2} {u}"
                );
            }
        }
        // 8 against 1,500 samples needed 1.3 GB per feature.
        let (lower, upper) = mann_whitney_exact(0.0, 8, 1500);
        let all = (1..=8)
            .map(|i| i as f64 / (1500 + i) as f64)
            .product::<f64>();
        assert!((lower / all - 1.0).abs() < 1e-9, "{lower} {all}");
        assert_eq!(upper, 1.0);
    }

    #[test]
    fn welch_t_test() {
        let r = run(
            GroupTest::Welch,
            &[5.0, 4.0, 6.0, 4.0, 3.0],
            &[5.0, 2.0, 2.0, 5.0, 6.0, 7.0],
            1.0,
        );
        close(r.one_sided, 0.5390501783737266);
        close(r.two_sided, 0.92189964325254681);
        close(r.lower_ci, -238.02317716945791);
        close(r.upper_ci, 218.02317716945794);
        close(r.effect_size, -10.0);

        let r = run(
            GroupTest::Welch,
            &[3.4, 6.3, 5.3, 1.4, 6.3, 6.3],
            &[3.5, 6.4, 5.2, 1.3, 6.4, 6.2],
            1.0,
        );
        close(r.two_sided, 0.99999999999999933);
        close(r.lower_ci, -262.66062012243707);
        close(r.upper_ci, 262.66062012243685);
        assert!(r.effect_size.abs() < 1e-12);

        let a: Vec<f64> = (1..=10).map(f64::from).collect();
        let b: Vec<f64> = (1..=10).map(|i| f64::from(i) * 10.0).collect();
        let r = run(GroupTest::Welch, &a, &b, 1.0);
        close(r.one_sided, 0.99971463308159636);
        close(r.two_sided, 0.00057073383680729482);
        close(r.lower_ci, -7120.165010028073);
        close(r.upper_ci, -2779.8349899719277);
        close(r.effect_size, -4950.0);
    }

    #[test]
    fn degenerate_groups() {
        for test in [GroupTest::TTest, GroupTest::Welch] {
            let r = run(test, &[1.0], &[2.0, 3.0], 10.0);
            assert_eq!(
                (r.two_sided, r.effect_size, r.note),
                (1.0, 0.0, TOO_FEW_SAMPLES)
            );

            // No variance but different means: taken as a real difference.
            let r = run(test, &[5.0, 5.0], &[6.0, 6.0, 6.0], 10.0);
            assert_eq!(r.note, ZERO_VARIANCE, "{test:?}");
            assert_eq!(r.two_sided, 0.0);
            // Group 1 is smaller: no evidence that it is larger.
            assert_eq!(r.one_sided, 1.0);
            // Group 1 is larger: the one-sided p-value is 0, as the
            // two-sided one (v2 gave 1 here).
            let larger = run(test, &[6.0, 6.0], &[5.0, 5.0, 5.0], 10.0);
            assert_eq!((larger.one_sided, larger.two_sided), (0.0, 0.0));
            close(r.effect_size, -10.0);
            close(r.lower_ci, -10.0);
            close(r.upper_ci, -10.0);

            let r = run(test, &[5.0, 5.0], &[5.0, 5.0], 10.0);
            assert_eq!((r.two_sided, r.effect_size), (1.0, 0.0));

            let r = run(test, &[1.0, 2.0], &[2.0, 5.0], 0.0);
            assert_eq!(r.note, ZERO_VARIANCE);
        }
        let features = [FeatureCounts {
            seq1: &[1.0, 2.0],
            seq2: &[2.0, 5.0],
            parent1: &[0.0, 10.0],
            parent2: &[10.0, 10.0],
        }];
        let r = GroupTest::Welch
            .run_all(
                &features,
                0.95,
                &StatsSettings::default(),
                &mut rng_from_seed(1),
                &mut |_, _| true,
            )
            .unwrap();
        assert_eq!(r[0].note, ZERO_PARENT);
    }

    // White's non-parametric t-test (White, Nagarajan and Pop 2009) is the
    // test of Metastats (detect_DA_features.r, 4/14/2009). Its permutation
    // p-values are random, so the reference values are the exact p-values
    // they estimate: R 4.5.3 enumerates every split of the samples into
    // the two groups (tests/reference/reference_values.R, "White's
    // non-parametric t-test"), each as likely as any other under a random
    // permutation. The statistic is checked against `t.test(var.equal =
    // FALSE)`, and sparse features against `fisher.test` and DescTools
    // 0.99.59 `BinomDiffCI(method = "waldcc")`.

    /// Counts of the two reference cases, one row per feature, the samples
    /// of group 1 first; a last row ("other") makes each sample's count up
    /// to its total, the parent of every feature, as in Metastats.
    struct WhiteCase {
        rows: Vec<Vec<f64>>,
        totals: Vec<f64>,
        n1: usize,
    }

    impl WhiteCase {
        fn new(features: &[&[f64]], totals: &[f64], n1: usize) -> WhiteCase {
            let mut rows: Vec<Vec<f64>> = features.iter().map(|f| f.to_vec()).collect();
            let other = (0..totals.len())
                .map(|j| totals[j] - features.iter().map(|f| f[j]).sum::<f64>())
                .collect();
            rows.push(other);
            WhiteCase {
                rows,
                totals: totals.to_vec(),
                n1,
            }
        }

        /// Four against five samples: null statistics are pooled.
        fn four_against_five() -> WhiteCase {
            WhiteCase::new(
                &[
                    &[120.0, 135.0, 110.0, 128.0, 80.0, 95.0, 70.0, 88.0, 92.0],
                    &[50.0, 62.0, 45.0, 58.0, 52.0, 60.0, 47.0, 49.0, 57.0],
                    &[10.0, 14.0, 3.0, 9.0, 18.0, 25.0, 12.0, 20.0, 16.0],
                    &[0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0],
                    &[3.0, 0.0, 7.0, 1.0, 0.0, 2.0, 0.0, 0.0, 1.0],
                ],
                &[
                    1000.0, 1200.0, 900.0, 1100.0, 1000.0, 1300.0, 950.0, 1050.0, 1150.0,
                ],
                4,
            )
        }

        /// Eight against nine samples: each feature has its own null
        /// distribution.
        fn eight_against_nine() -> WhiteCase {
            WhiteCase::new(
                &[
                    &[
                        130.0, 142.0, 118.0, 125.0, 150.0, 137.0, 121.0, 133.0, 101.0, 95.0, 112.0,
                        88.0, 104.0, 99.0, 107.0, 92.0, 110.0,
                    ],
                    &[
                        40.0, 52.0, 35.0, 47.0, 60.0, 38.0, 44.0, 51.0, 36.0, 42.0, 30.0, 39.0,
                        45.0, 33.0, 41.0, 37.0, 48.0,
                    ],
                    &[
                        20.0, 25.0, 18.0, 30.0, 22.0, 27.0, 19.0, 24.0, 23.0, 21.0, 28.0, 19.0,
                        26.0, 24.0, 20.0, 29.0, 22.0,
                    ],
                    &[
                        0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
                        0.0, 0.0,
                    ],
                    &[
                        5.0, 0.0, 3.0, 9.0, 0.0, 2.0, 7.0, 1.0, 0.0, 4.0, 0.0, 0.0, 6.0, 1.0, 0.0,
                        0.0, 2.0,
                    ],
                ],
                &[
                    1000.0, 1100.0, 950.0, 1050.0, 1200.0, 1020.0, 980.0, 1080.0, 1000.0, 990.0,
                    1010.0, 970.0, 1060.0, 1030.0, 1040.0, 960.0, 1100.0,
                ],
                8,
            )
        }

        fn run(&self, replicates: usize, seed: u64) -> Vec<GroupOutcome> {
            let n1 = self.n1;
            let features: Vec<FeatureCounts<'_>> = self
                .rows
                .iter()
                .map(|row| FeatureCounts {
                    seq1: &row[..n1],
                    seq2: &row[n1..],
                    parent1: &self.totals[..n1],
                    parent2: &self.totals[n1..],
                })
                .collect();
            let settings = StatsSettings {
                replicates,
                ..StatsSettings::default()
            };
            GroupTest::White
                .run_all(
                    &features,
                    0.95,
                    &settings,
                    &mut rng_from_seed(seed),
                    &mut |_, _| true,
                )
                .unwrap()
        }

        fn proportions(&self, r: usize) -> (Vec<f64>, Vec<f64>) {
            let p: Vec<f64> = self.rows[r]
                .iter()
                .zip(&self.totals)
                .map(|(s, t)| s / t)
                .collect();
            (p[..self.n1].to_vec(), p[self.n1..].to_vec())
        }
    }

    /// The statistic is Welch's t: R's `t.test(x, y, var.equal =
    /// FALSE)$statistic` on each feature's proportions, and the effect size
    /// is `100 * (mean(x) - mean(y))`.
    #[test]
    fn white_statistic_is_welchs_t() {
        let cases = [
            (
                WhiteCase::four_against_five(),
                [
                    (13.38911446329368, 3.9657333163912121),
                    (1.8448090771546033, 0.23266019640161562),
                    (-3.6495462825599936, -0.82691475953489668),
                    (-0.55783629009109081, -0.017610602593440123),
                    (1.3830579811639778, 0.2440111820546603),
                    (-11.621390648615005, -3.5978793327191561),
                ],
            ),
            (
                WhiteCase::eight_against_nine(),
                [
                    (10.600516986833425, 2.6977262184022646),
                    (2.2214942807093911, 0.52619030658892718),
                    (-0.61222059287891306, -0.11164925545316395),
                    (0.80794972885006455, 0.021872446144290805),
                    (1.4494244438214479, 0.19571016692936055),
                    (-11.226596973079925, -3.3298498826116796),
                ],
            ),
        ];
        for (case, expected) in cases {
            for (r, (t, effect)) in expected.into_iter().enumerate() {
                let (prop1, prop2) = case.proportions(r);
                let (statistic, difference, note) = white_statistic(&prop1, &prop2);
                close(statistic, t);
                close(difference * 100.0, effect);
                assert_eq!(note, "");
            }
        }
    }

    /// The Monte Carlo p-values estimate the exact permutation p-values
    /// from R (see above), and lie within four standard errors of them.
    /// With groups of fewer than eight samples, the null statistics of all
    /// frequently observed features are pooled, as in Metastats, and the
    /// p-value is the fraction of the pool beyond the observed statistic,
    /// so it estimates the average of the features' exact p-values.
    /// Otherwise each feature has its own null distribution and the
    /// p-value is (more extreme + 1) / (B + 1). The one-sided p-value is
    /// the upper tail (statistic greater than observed); Metastats gives
    /// only the two-sided one.
    #[test]
    fn white_test_estimates_the_exact_permutation_p_values() {
        const B: usize = 20_000;
        // Feature (0-based), exact one-sided and two-sided p-values, and
        // the effect size in percent.
        let pooled: [(usize, f64, f64, f64); 5] = [
            (0, 0.0, 0.0, 3.9657333163912121),
            (
                1,
                0.03650793650793651,
                0.080952380952380956,
                0.23266019640161562,
            ),
            (
                2,
                0.99206349206349209,
                0.014285714285714285,
                -0.82691475953489668,
            ),
            (
                4,
                0.09841269841269841,
                0.19047619047619047,
                0.2440111820546603,
            ),
            (
                5,
                0.99841269841269842,
                0.0015873015873015873,
                -3.5978793327191561,
            ),
        ];
        let separate: [(usize, f64, f64, f64); 5] = [
            (0, 0.0, 0.0, 2.6977262184022646),
            (
                1,
                0.022130810366104484,
                0.042945290004113533,
                0.52619030658892718,
            ),
            (
                2,
                0.72455779514603047,
                0.54574249280131637,
                -0.11164925545316395,
            ),
            (
                4,
                0.078280542986425339,
                0.16334841628959276,
                0.19571016692936055,
            ),
            (5, 0.99995886466474704, 0.0, -3.3298498826116796),
        ];
        let se = |p: f64| (p * (1.0 - p) / B as f64).sqrt();
        for (case, expected, is_pooled) in [
            (WhiteCase::four_against_five(), pooled, true),
            (WhiteCase::eight_against_nine(), separate, false),
        ] {
            let outcomes = case.run(B, 1);
            for (r, one_sided, two_sided, effect) in expected {
                let outcome = &outcomes[r];
                assert_eq!(outcome.note, "");
                close(outcome.effect_size, effect);
                for (estimate, exact) in [
                    (outcome.one_sided, one_sided),
                    (outcome.two_sided, two_sided),
                ] {
                    // (X + 1) / (B + 1) with X ~ Binomial(B, p) has mean
                    // (B p + 1) / (B + 1).
                    let mean = if is_pooled {
                        exact
                    } else {
                        (B as f64 * exact + 1.0) / (B + 1) as f64
                    };
                    assert!(
                        (estimate - mean).abs() <= 4.0 * se(exact) + 1e-12,
                        "feature {r}: {estimate} against the exact {exact}"
                    );
                }
            }
        }

        // Metastats divides the pooled count by B (H + 1) instead of B H,
        // H being the number of frequently observed features: its counter
        // ends one past their number. STAMP does not copy this; for the
        // second feature (exact 0.0810, H = 5) Metastats would estimate
        // 0.0675, which the estimate is well clear of.
        let estimate = WhiteCase::four_against_five().run(B, 1)[1].two_sided;
        let metastats = 0.067460317460317457;
        assert!(
            (estimate - metastats).abs() > 4.0 * se(metastats),
            "{estimate}"
        );
    }

    /// Features seen fewer times in each group than the group has samples
    /// are tested with Fisher's exact test on the counts summed over each
    /// group (R: `fisher.test(matrix(c(s1, N1 - s1, s2, N2 - s2), 2))`,
    /// the one-sided value the smaller of `alternative = "less"` and
    /// `"greater"`), with the asymptotic interval with continuity
    /// correction (DescTools `BinomDiffCI(s1, N1, s2, N2, method =
    /// "waldcc")`, in percent) and its estimate as the effect size.
    #[test]
    fn white_test_sparse_features_match_fisher_test() {
        let cases = [
            (
                WhiteCase::four_against_five(),
                [
                    1.0,
                    0.59661679937048107,
                    -0.012887723896898209,
                    -0.10298022578853687,
                    0.077204777994740445,
                ],
            ),
            (
                WhiteCase::eight_against_nine(),
                [
                    0.43460354826431119,
                    0.3030085613446073,
                    0.025898635762003526,
                    -0.041226759287089104,
                    0.093024030811096156,
                ],
            ),
        ];
        for (case, [two_sided, one_sided, effect, lower, upper]) in cases {
            let outcome = &case.run(200, 1)[3];
            assert_eq!(outcome.note, WHITE_FISHER);
            close(outcome.two_sided, two_sided);
            close(outcome.one_sided, one_sided);
            close(outcome.effect_size, effect);
            close(outcome.lower_ci, lower);
            close(outcome.upper_ci, upper);
        }
    }

    #[test]
    fn white_test_needs_two_samples_in_each_group() {
        for (seq1, seq2) in [(&[3.0][..], &[5.0, 9.0, 7.0][..]), (&[5.0, 9.0], &[3.0])] {
            let r = run(GroupTest::White, seq1, seq2, 100.0);
            assert_eq!((r.two_sided, r.note), (1.0, TOO_FEW_SAMPLES));
        }
    }

    #[test]
    fn white_test_constant_groups() {
        let r = run(GroupTest::White, &[5.0; 5], &[6.0; 8], 10.0);
        close(r.two_sided, 0.0);
        close(r.lower_ci, -10.0);
        close(r.upper_ci, -10.0);
        close(r.effect_size, -10.0);
    }

    /// A feature with the same proportion in every sample (here the whole
    /// of its parent, or 30% of it) shows no difference: in groups of eight
    /// or more, where each feature has its own null statistics, no
    /// permutation is more extreme, which used to give p = 1/(replicates +
    /// 1).
    #[test]
    fn white_test_feature_constant_in_every_sample() {
        for (seq, parent) in [(10.0, 10.0), (3.0, 10.0)] {
            let r = run(GroupTest::White, &[seq; 8], &[seq; 9], parent);
            assert_eq!((r.one_sided, r.two_sided), (0.5, 1.0), "{seq} of {parent}");
            close(r.effect_size, 0.0);
        }
    }

    /// The same with groups of fewer than eight samples, where the null
    /// statistics of all frequent features are pooled: a constant feature
    /// used to get the share of the pooled statistics above 0, and p = 0
    /// when every pooled feature was constant.
    #[test]
    fn white_test_feature_constant_in_every_sample_with_pooling() {
        // The only feature, constant: every pooled statistic is 0.
        for (seq, parent) in [(10.0, 10.0), (3.0, 10.0)] {
            let r = run(GroupTest::White, &[seq; 4], &[seq; 5], parent);
            assert_eq!((r.one_sided, r.two_sided), (0.5, 1.0), "{seq} of {parent}");
            close(r.effect_size, 0.0);
        }
        // Beside features that vary, which keep their pooled p-values.
        let case = WhiteCase::new(
            &[
                &[300.0; 9],
                &[120.0, 135.0, 110.0, 128.0, 80.0, 95.0, 70.0, 88.0, 92.0],
            ],
            &[1000.0; 9],
            4,
        );
        let outcomes = case.run(200, 3);
        assert_eq!((outcomes[0].one_sided, outcomes[0].two_sided), (0.5, 1.0));
        close(outcomes[0].effect_size, 0.0);
        assert!(outcomes[1].two_sided < 0.05, "{}", outcomes[1].two_sided);
        assert!(outcomes[2].two_sided < 0.05, "{}", outcomes[2].two_sided);
    }

    #[test]
    fn white_test_agrees_roughly_with_welch_and_is_reproducible() {
        let seq1 = [30.0, 35.0, 28.0, 33.0, 31.0, 36.0, 29.0, 34.0, 32.0, 30.0];
        let seq2 = [20.0, 24.0, 19.0, 25.0, 22.0, 21.0, 23.0, 18.0, 26.0, 22.0];
        let white = run(GroupTest::White, &seq1, &seq2, 100.0);
        let welch = run(GroupTest::Welch, &seq1, &seq2, 100.0);
        close(white.effect_size, welch.effect_size);
        assert!(white.two_sided < 0.01, "{}", white.two_sided);
        assert!((white.lower_ci - welch.lower_ci).abs() < 1.5);
        assert!((white.upper_ci - welch.upper_ci).abs() < 1.5);
        assert_eq!(white, run(GroupTest::White, &seq1, &seq2, 100.0));
    }

    #[test]
    fn white_test_uses_fisher_for_sparse_features_and_can_be_cancelled() {
        let r = run(
            GroupTest::White,
            &[0.0, 1.0, 0.0, 0.0, 1.0],
            &[0.0, 0.0, 1.0, 0.0, 0.0],
            100.0,
        );
        assert_eq!(r.note, WHITE_FISHER);
        assert!(r.two_sided > 0.5);

        let features = [FeatureCounts {
            seq1: &[1.0, 2.0],
            seq2: &[2.0, 5.0],
            parent1: &[10.0, 10.0],
            parent2: &[10.0, 10.0],
        }];
        let cancelled = GroupTest::White.run_all(
            &features,
            0.95,
            &StatsSettings::default(),
            &mut rng_from_seed(1),
            &mut |done, _| done < 10,
        );
        assert!(cancelled.is_none());
    }

    /// Reference values from SciPy 1.17 (`scipy.stats.mannwhitneyu`, with
    /// its default method choice and continuity correction).
    #[test]
    fn mann_whitney_matches_scipy() {
        let run = |a: &[f64], b: &[f64]| {
            mann_whitney(a, b, 0.95, 200, &mut crate::stats::rng_from_seed(1))
        };
        let check = |a: &[f64], b: &[f64], two_sided: f64, greater: f64| {
            let outcome = run(a, b);
            assert!(
                (outcome.two_sided - two_sided).abs() < 1e-12,
                "two-sided {} against {two_sided}",
                outcome.two_sided
            );
            assert!(
                (outcome.one_sided - greater).abs() < 1e-12,
                "one-sided {} against {greater}",
                outcome.one_sided
            );
        };
        // No ties and a small group: exact.
        check(
            &[1.1, 2.2, 3.3, 4.4, 9.9],
            &[5.5, 6.6, 7.7, 8.8, 10.1, 12.0],
            0.05194805194805195,
            0.9848484848484849,
        );
        check(
            &[1.0, 2.0, 3.0],
            &[4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0],
            0.00909090909090909,
            1.0,
        );
        // Ties: the normal approximation, corrected for them.
        check(
            &[1.0, 2.0, 2.0, 3.0, 5.0, 5.0, 7.0],
            &[2.0, 4.0, 5.0, 6.0, 8.0, 8.0, 9.0, 10.0],
            0.054224898519599225,
            0.9794095727612359,
        );
        // Both groups larger than eight: the normal approximation.
        check(
            &[
                0.12, 0.5, 0.33, 0.9, 0.41, 0.77, 0.05, 0.62, 0.38, 0.29, 0.81,
            ],
            &[
                0.55, 0.95, 0.61, 1.2, 0.72, 0.99, 0.48, 1.5, 0.67, 0.84, 1.1, 0.58,
            ],
            0.010644786560634337,
            0.9955476863951409,
        );
        // Nothing to tell apart.
        check(&[3.0, 3.0, 3.0, 3.0], &[3.0, 3.0, 3.0], 1.0, 1.0);

        // The effect is the difference in mean proportion, in percent, and
        // its bootstrap interval contains it.
        let outcome = run(&[0.10, 0.12, 0.14, 0.11], &[0.30, 0.33, 0.29, 0.31]);
        assert!((outcome.effect_size - (11.75 - 30.75)).abs() < 1e-9);
        assert!(outcome.lower_ci < outcome.effect_size && outcome.effect_size < outcome.upper_ci);
        assert!(outcome.upper_ci < 0.0);
        assert_eq!(
            GroupTest::from_name("Mann-Whitney U test"),
            Some(GroupTest::MannWhitney)
        );
        assert!(GroupTest::MannWhitney.is_stochastic());
    }

    // Reference values for the paired tests are from SciPy 1.17
    // (`ttest_rel`, `wilcoxon`).
    const PAIRED1: [f64; 10] = [0.12, 0.30, 0.25, 0.41, 0.18, 0.22, 0.35, 0.28, 0.31, 0.16];
    const PAIRED2: [f64; 10] = [0.10, 0.22, 0.27, 0.30, 0.11, 0.20, 0.25, 0.21, 0.33, 0.09];

    #[test]
    fn paired_t_matches_scipy() {
        let outcome = paired_t(&PAIRED1, &PAIRED2, 0.95);
        close(outcome.two_sided, 0.00824389416835759);
        close(outcome.one_sided, 0.004121947084178795);
        close(outcome.effect_size, 5.0);
        close(outcome.lower_ci, 1.6446786943366667);
        close(outcome.upper_ci, 8.355321305663332);
        // Swapping the groups swaps the direction.
        let swapped = paired_t(&PAIRED2, &PAIRED1, 0.95);
        close(swapped.one_sided, 1.0 - 0.004121947084178795);
        close(swapped.two_sided, outcome.two_sided);
    }

    #[test]
    fn wilcoxon_signed_rank_matches_scipy() {
        let mut rng = rng_from_seed(1);
        let outcome = wilcoxon_signed_rank(&PAIRED1, &PAIRED2, 0.95, 1000, &mut rng);
        close(outcome.two_sided, 0.03515625);
        close(outcome.one_sided, 0.017578125);
        close(outcome.effect_size, 5.0);
        assert!(outcome.lower_ci < 5.0 && outcome.upper_ci > 5.0);
        assert!(outcome.lower_ci > 0.0, "{}", outcome.lower_ci);
        let swapped = wilcoxon_signed_rank(&PAIRED2, &PAIRED1, 0.95, 1000, &mut rng);
        close(swapped.one_sided, 0.984375);

        // Pairs without a difference are dropped and tied differences share
        // a rank; the distribution is still exact.
        let first = [
            1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0,
        ];
        let second = [1.0, 1.0, 5.0, 2.0, 5.0, 3.0, 9.0, 6.0, 9.0, 7.0, 14.0, 9.0];
        let (one, two) = GroupTest::WilcoxonSignedRank
            .p_values(&first, &second)
            .unwrap();
        close(two, 0.37109375);
        close(one, 0.185546875);

        // No pair differs: no evidence either way.
        let same = wilcoxon_signed_rank(&PAIRED1, &PAIRED1, 0.95, 100, &mut rng);
        assert_eq!((same.one_sided, same.two_sided), (1.0, 1.0));
    }

    #[test]
    fn signed_rank_normal_approximation_for_many_pairs() {
        // 60 pairs, so past the exact distribution. With differences
        // 1, -2, 3, -4 ... the positive ranks are the odd ones: W+ = 900,
        // against a centre of 915 and a variance of 18452.5.
        let first: Vec<f64> = (1..=60)
            .map(|i| if i % 2 == 1 { i as f64 } else { 0.0 })
            .collect();
        let second: Vec<f64> = (1..=60)
            .map(|i| if i % 2 == 1 { 0.0 } else { i as f64 })
            .collect();
        let (lower, upper) = signed_rank_tails(&first, &second);
        let z = (900.0 - 915.0) / 18452.5f64.sqrt();
        close(lower, normal_cdf(z));
        close(upper, 1.0 - normal_cdf(z));
    }

    #[test]
    fn paired_tests_need_pairs() {
        let mut rng = rng_from_seed(1);
        assert!(GroupTest::PairedT.is_paired() && GroupTest::WilcoxonSignedRank.is_paired());
        assert!(!GroupTest::Welch.is_paired());
        let unequal = paired_t(&PAIRED1, &PAIRED2[..9], 0.95);
        assert_eq!(unequal.note, NOT_PAIRED);
        assert_eq!(unequal.two_sided, 1.0);
        let unequal = wilcoxon_signed_rank(&PAIRED1, &PAIRED2[..9], 0.95, 10, &mut rng);
        assert_eq!(unequal.note, NOT_PAIRED);
        let one = paired_t(&PAIRED1[..1], &PAIRED2[..1], 0.95);
        assert_eq!(one.note, TOO_FEW_PAIRS);
        // Through the interface used by the analyses.
        let outcome = run(
            GroupTest::PairedT,
            &[12.0, 30.0, 25.0],
            &[10.0, 22.0, 27.0],
            100.0,
        );
        assert!(outcome.note.is_empty() && outcome.two_sided < 1.0);
        // The same p-values are available for values that are not
        // proportions; White's test has no such form.
        let (one, two) = GroupTest::PairedT.p_values(&PAIRED1, &PAIRED2).unwrap();
        close(two, 0.00824389416835759);
        close(one, 0.004121947084178795);
        assert!(GroupTest::White.p_values(&PAIRED1, &PAIRED2).is_none());
        let direct = mann_whitney(&PAIRED1, &PAIRED2, 0.95, 10, &mut rng);
        let (one, two) = GroupTest::MannWhitney.p_values(&PAIRED1, &PAIRED2).unwrap();
        assert_eq!((one, two), (direct.one_sided, direct.two_sided));
    }

    /// One pair, or groups not in pairs, give the same note whether a
    /// paired test is run on proportions or through `p_values_and_note`.
    #[test]
    fn paired_tests_note_too_few_pairs_the_same_way() {
        let mut rng = rng_from_seed(1);
        let one = wilcoxon_signed_rank(&PAIRED1[..1], &PAIRED2[..1], 0.95, 10, &mut rng);
        assert_eq!((one.two_sided, one.note), (1.0, TOO_FEW_PAIRS));
        for test in [GroupTest::PairedT, GroupTest::WilcoxonSignedRank] {
            let (one, two, note) = test
                .p_values_and_note(&PAIRED1[..1], &PAIRED2[..1])
                .unwrap();
            assert_eq!((one, two, note), (0.5, 1.0, TOO_FEW_PAIRS), "{test:?}");
            let (_, two, note) = test.p_values_and_note(&PAIRED1, &PAIRED2[..9]).unwrap();
            assert_eq!((two, note), (1.0, NOT_PAIRED), "{test:?}");
        }
        let one = run(GroupTest::WilcoxonSignedRank, &[12.0], &[10.0], 100.0);
        assert_eq!(one.note, TOO_FEW_PAIRS);
    }
}
