//! Analysis of composition of microbiomes (ANCOM; Mandal et al. 2015): which
//! features differ in abundance between groups, judged by the ratios of
//! each feature to every other feature rather than by proportions.
//!
//! Proportions sum to one, so a feature that rises makes every other feature
//! seem to fall. The ratio of two features does not depend on the rest of
//! the sample, so ANCOM tests, for every pair of features, whether the
//! logarithm of their ratio differs between the groups. A feature whose
//! abundance really changes differs from most other features; its count of
//! such differences, W, is high.

use std::ops::Range;

use super::correction::Correction;
use super::dist::f_sf;
use super::diversity::centred_log_ratio;
use super::effect_size::eta_squared;
use super::multi_group::MultiGroupTest;
use super::parallel::in_chunks;
use super::results::{Control, Pace, Step};
use super::rng_from_seed;

/// Lower bound, as a share of the features, on the largest W for any
/// feature to be called different by the empirical rule (scikit-bio's
/// `theta`).
const THETA: f64 = 0.1;
/// Tolerance used in choosing the empirical cut-off (scikit-bio's `tau`).
const TAU: f64 = 0.02;

/// How the cut-off on W, above which a feature is called different, is
/// chosen.
///
/// The fixed shares are those of ANCOM's authors: ANCOM 2.1 and the
/// `ancom()` function of the ANCOMBC package call a feature different when
/// W > share x (n - 1), for n features (a feature is compared with the
/// n - 1 others), and report the shares 0.6, 0.7, 0.8 and 0.9 as
/// `detected_0.6` to `detected_0.9`; 0.7 is the usual choice. The empirical
/// rule is that of scikit-bio's `ancom`, which QIIME 2's `ancom` action
/// uses.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Detection {
    /// W above 60% of the other features (ANCOMBC's `detected_0.6`).
    Share60,
    /// W above 70% of the other features (ANCOMBC's `detected_0.7`).
    #[default]
    Share70,
    /// W above 80% of the other features (ANCOMBC's `detected_0.8`).
    Share80,
    /// W above 90% of the other features (ANCOMBC's `detected_0.9`).
    Share90,
    /// scikit-bio's empirical rule, which looks for a drop in the
    /// distribution of W below the largest. Where that rule would choose a
    /// cut-off of zero or below, calling every feature different, the
    /// smallest positive cut it considers is taken instead.
    Empirical,
}

impl Detection {
    pub const ALL: [Detection; 5] = [
        Detection::Share60,
        Detection::Share70,
        Detection::Share80,
        Detection::Share90,
        Detection::Empirical,
    ];

    /// The share of the other features W must exceed, for a fixed cut-off.
    pub fn share(self) -> Option<f64> {
        match self {
            Detection::Share60 => Some(0.6),
            Detection::Share70 => Some(0.7),
            Detection::Share80 => Some(0.8),
            Detection::Share90 => Some(0.9),
            Detection::Empirical => None,
        }
    }

    /// Name shown in the window and in saved tables.
    pub fn name(self) -> &'static str {
        match self {
            Detection::Share60 => "60% of the other features",
            Detection::Share70 => "70% of the other features",
            Detection::Share80 => "80% of the other features",
            Detection::Share90 => "90% of the other features",
            Detection::Empirical => "Empirical (scikit-bio)",
        }
    }

    /// Name on the command line.
    pub fn cli_name(self) -> &'static str {
        match self {
            Detection::Share60 => "0.6",
            Detection::Share70 => "0.7",
            Detection::Share80 => "0.8",
            Detection::Share90 => "0.9",
            Detection::Empirical => "empirical",
        }
    }
}

/// The tests that suit the log ratio of two features between groups: those
/// of a measured value in independent groups. (The Friedman test needs
/// matched subjects and the test of presence a feature that can be absent,
/// neither of which a log ratio has.)
pub const TESTS: [MultiGroupTest; 3] = [
    MultiGroupTest::Anova,
    MultiGroupTest::WelchAnova,
    MultiGroupTest::KruskalWallis,
];

/// The outcome of ANCOM for one feature.
#[derive(Debug, Clone, PartialEq)]
pub struct AncomRow {
    /// The feature, as an index into those given.
    pub feature: usize,
    /// Number of other features whose log ratio with this one differs
    /// significantly between the groups.
    pub w: usize,
    /// Whether the feature is called different: its W reaches the cut-off.
    pub reject: bool,
    /// How much the feature differs, on the centred log-ratio scale: the
    /// difference between the means of the first and second group for two
    /// groups, and eta-squared for more (NaN where it is undefined: the
    /// feature's log-ratio is the same in every sample).
    pub clr_effect: f64,
}

/// The outcome of ANCOM for every feature.
#[derive(Debug, Clone, PartialEq)]
pub struct AncomResult {
    /// One row per feature tested, in the order given.
    pub rows: Vec<AncomRow>,
    /// The number of features given, of which those in too few samples
    /// were left out.
    pub features: usize,
    /// The share of the samples (from 0 to 1) a feature had to be present
    /// in to be tested.
    pub min_prevalence: f64,
    /// The W a feature must reach to be called different, if any feature
    /// can be. For a fixed share it is the smallest whole number above
    /// share x (n - 1).
    pub cutoff: Option<f64>,
    /// How the cut-off was chosen.
    pub detection: Detection,
    /// The test applied to each log ratio.
    pub test: MultiGroupTest,
    pub alpha: f64,
}

impl AncomResult {
    /// Number of features left out, as present in too few samples.
    pub fn left_out(&self) -> usize {
        self.features - self.rows.len()
    }

    /// Number of features called different.
    pub fn rejected(&self) -> usize {
        self.rows.iter().filter(|r| r.reject).count()
    }

    /// The same result with the cut-off on W chosen another way. W does not
    /// depend on it, so the log ratios need not be tested again.
    pub fn with_detection(mut self, detection: Detection) -> AncomResult {
        let w: Vec<usize> = self.rows.iter().map(|r| r.w).collect();
        self.cutoff = cutoff(&w, detection);
        for row in &mut self.rows {
            row.reject = self.cutoff.is_some_and(|c| row.w as f64 >= c);
        }
        self.detection = detection;
        self
    }

    /// Name of the effect on the centred log-ratio scale.
    pub fn effect_name(groups: usize) -> &'static str {
        if groups == 2 {
            "Difference in mean CLR"
        } else {
            "Eta-squared of CLR"
        }
    }
}

/// Why ANCOM was not run.
#[derive(Debug, Clone, PartialEq)]
pub enum AncomRefusal {
    /// Fewer than two groups with samples, no group of more than one
    /// sample, or not one group for each sample.
    Groups,
    /// Fewer than two features left once those in too few samples are left
    /// out.
    Features { kept: usize, given: usize },
    /// Too many features to test every pair of them in reasonable time:
    /// at most `most` with these samples and this test.
    TooMany {
        features: usize,
        samples: usize,
        most: usize,
    },
}

impl AncomRefusal {
    /// What the window and the command line say.
    pub fn message(&self) -> String {
        match self {
            AncomRefusal::Groups => {
                "ANCOM needs two groups with samples and a group of more than one sample"
                    .to_string()
            }
            AncomRefusal::Features { kept, given } if kept < given => format!(
                "ANCOM needs two features, and {kept} of the {given} are in enough samples \
                 to be tested: lower the share of samples a feature must be in"
            ),
            AncomRefusal::Features { .. } => "ANCOM needs two features".to_string(),
            AncomRefusal::TooMany {
                features,
                samples,
                most,
            } => format!(
                "ANCOM tests the log ratio of every pair of features, and {} features in \
                 {samples} samples are too many (at most {} with this test). Raise the \
                 share of samples a feature must be in, or choose a higher level.",
                thousands(*features),
                thousands(*most)
            ),
        }
    }
}

/// A whole number with commas between thousands.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The share of samples a feature must be present in to be tested by
/// default: ANCOMBC's `prv_cut`.
pub const DEFAULT_MIN_PREVALENCE: f64 = 0.10;

/// How much work ANCOM may take on: the features squared times the
/// samples, weighted by how slow the test is ([`test_cost`]). About a
/// minute on eight cores (measured on 540 samples: 8,942 features take 3 s
/// with ANOVA and 35 s with Welch's ANOVA, 1,999 take 6 s with the
/// Kruskal-Wallis test), and the memory it needs stays small.
const MOST_WORK: f64 = 1e12;

/// The time a test of one log ratio takes, per sample, relative to ANOVA
/// (whose shortcut needs one product per sample).
fn test_cost(test: MultiGroupTest) -> f64 {
    match test {
        MultiGroupTest::Anova => 1.0,
        // A test of every pair from each side: each feature's p-values
        // are worked out on their own, so that they need not all be kept.
        MultiGroupTest::WelchAnova => 8.0,
        _ => 40.0,
    }
}

/// The most features ANCOM tests with `samples` samples and `test`.
pub fn most_features(samples: usize, test: MultiGroupTest) -> usize {
    (MOST_WORK / (samples.max(1) as f64 * test_cost(test))).sqrt() as usize
}

/// The share of samples (from 0 to 1) in which a feature is present (not
/// zero), as ANCOMBC works it out.
pub fn prevalence(samples: &[Vec<f64>], feature: usize) -> f64 {
    let present = samples.iter().filter(|s| s[feature] != 0.0).count();
    present as f64 / samples.len().max(1) as f64
}

/// Run ANCOM. `samples[s][f]` is the abundance (count or proportion) of
/// feature `f` in sample `s`, and `groups[s]` the group of sample `s`,
/// numbered from zero. Features present (not zero) in less than
/// `min_prevalence` of the samples (a share from 0 to 1) are left out, as
/// ANCOMBC's `prv_cut` leaves them out; the rest are tested. Zeros are
/// replaced as for the centred log-ratio transform ([`centred_log_ratio`]).
/// Each log ratio is compared between the groups with `test`, the p-values
/// of each feature are adjusted with the Holm-Bonferroni method, and W
/// counts those below `alpha`; the cut-off on W is chosen by `detection`.
pub fn ancom(
    samples: &[Vec<f64>],
    groups: &[usize],
    test: MultiGroupTest,
    alpha: f64,
    detection: Detection,
    min_prevalence: f64,
) -> Result<AncomResult, AncomRefusal> {
    let mut run = AncomRun::new(samples, groups, test, alpha, detection, min_prevalence)?;
    match run.advance(&mut |_, _| Control::Continue) {
        Step::Done(result) => Ok(result),
        Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
    }
}

/// [`ancom`] carried out a few features at a time (each feature's log
/// ratios with the others), shared among the threads of the current pool,
/// so that whatever runs it can show its progress, attend to other things
/// in between, or give up. The outcome does not depend on where it pauses
/// or on the number of threads.
#[derive(Debug, Clone)]
pub struct AncomRun {
    /// The number of features given.
    given: usize,
    /// The features tested, as indices into those given.
    kept: Vec<usize>,
    min_prevalence: f64,
    /// Each tested feature's centred log ratios, sample by sample, the
    /// samples of each group together, the groups in order.
    values: Vec<Vec<f64>>,
    /// Where each group's samples are in `values`.
    ranges: Vec<Range<usize>>,
    test: MultiGroupTest,
    alpha: f64,
    detection: Detection,
    /// ANOVA on groups of two or more samples has a shortcut.
    anova: Option<AnovaSums>,
    /// W of the features done so far.
    w: Vec<usize>,
}

/// Features worked on together by the ANOVA shortcut, which goes through
/// the other features once for all of them.
const BLOCK: usize = 16;

impl AncomRun {
    /// Arguments as for [`ancom`].
    pub fn new(
        samples: &[Vec<f64>],
        groups: &[usize],
        test: MultiGroupTest,
        alpha: f64,
        detection: Detection,
        min_prevalence: f64,
    ) -> Result<AncomRun, AncomRefusal> {
        let given = samples.first().map_or(0, Vec::len);
        let group_count = groups.iter().copied().max().map_or(0, |g| g + 1);
        let used = (0..group_count).filter(|g| groups.contains(g)).count();
        if used < 2 || used == samples.len() || samples.len() != groups.len() {
            return Err(AncomRefusal::Groups);
        }
        let kept: Vec<usize> = (0..given)
            .filter(|&f| prevalence(samples, f) >= min_prevalence)
            .collect();
        if kept.len() < 2 {
            return Err(AncomRefusal::Features {
                kept: kept.len(),
                given,
            });
        }
        let most = most_features(samples.len(), test);
        if kept.len() > most {
            return Err(AncomRefusal::TooMany {
                features: kept.len(),
                samples: samples.len(),
                most,
            });
        }
        let members: Vec<Vec<usize>> = (0..group_count)
            .map(|g| (0..samples.len()).filter(|&s| groups[s] == g).collect())
            .filter(|m: &Vec<usize>| !m.is_empty())
            .collect();
        let mut ranges = Vec::with_capacity(members.len());
        let mut begin = 0;
        for m in &members {
            ranges.push(begin..begin + m.len());
            begin += m.len();
        }
        // The log ratio of two features is the difference of their centred
        // log ratios: the sample's mean logarithm cancels. They are of the
        // features tested only, as ANCOMBC leaves the others out first.
        let order: Vec<usize> = members.iter().flatten().copied().collect();
        let clr: Vec<Vec<f64>> = super::parallel::map(order.len(), |k| {
            let sample = &samples[order[k]];
            centred_log_ratio(&kept.iter().map(|&f| sample[f]).collect::<Vec<f64>>())
        });
        let values: Vec<Vec<f64>> = (0..kept.len())
            .map(|f| clr.iter().map(|sample| sample[f]).collect())
            .collect();
        drop(clr);
        // ANOVA is defined with a group of a single sample too (it adds
        // nothing to the variation within groups), and scikit-bio's ancom
        // computes it. The general ANOVA of the tests of features declines
        // such a group, which here made every log ratio "not different":
        // ANCOM found nothing, without saying why.
        let anova =
            (test == MultiGroupTest::Anova).then(|| AnovaSums::new(&values, &ranges, alpha));
        Ok(AncomRun {
            given,
            w: Vec::with_capacity(kept.len()),
            kept,
            min_prevalence,
            values,
            ranges,
            test,
            alpha,
            detection,
            anova,
        })
    }

    /// The number of features tested, each a piece of work.
    pub fn features(&self) -> usize {
        self.kept.len()
    }

    /// The features worked on as one piece of work.
    fn block(&self) -> usize {
        if self.anova.is_some() {
            BLOCK
        } else {
            1
        }
    }

    /// Work on further features; `pace` is asked before each piece of
    /// work, with the number of features done and the number tested.
    pub fn advance(&mut self, pace: Pace<'_>) -> Step<AncomResult> {
        let (features, block) = (self.kept.len(), self.block());
        let mut done = self.w.len().div_ceil(block);
        let mut w = std::mem::take(&mut self.w);
        let this = &*self;
        let work = |piece: usize| -> Vec<usize> {
            let first = piece * block;
            let last = (first + block).min(features);
            match &this.anova {
                Some(sums) => sums.w(&this.values, &this.ranges, first..last),
                None => (first..last).map(|i| this.w_by_test(i)).collect(),
            }
        };
        let made = in_chunks(
            &mut done,
            features.div_ceil(block),
            &mut |piece, _| pace((piece * block).min(features), features),
            work,
            |pieces| w.extend(pieces.into_iter().flatten()),
        );
        self.w = w;
        match made {
            Ok(()) => {}
            Err(Control::Pause) => return Step::Paused,
            Err(_) => return Step::Cancelled,
        }
        let w = std::mem::take(&mut self.w);
        Step::Done(self.finish(w))
    }

    /// W of feature `i` through the p-value of its log ratio with every
    /// other feature, after the Holm-Bonferroni adjustment of its p-values.
    /// They are adjusted together with its comparison with itself (zero),
    /// as scikit-bio does; that one never counts.
    fn w_by_test(&self, i: usize) -> usize {
        let mut buffers: Vec<Vec<f64>> = vec![Vec::new(); self.ranges.len()];
        let mut p = vec![0.0; self.kept.len()];
        for j in (0..self.kept.len()).filter(|&j| j != i) {
            // Always the feature that comes first less the other, so that
            // a pair is tested alike from either side.
            let (a, b) = (&self.values[i.min(j)], &self.values[i.max(j)]);
            for (buffer, range) in buffers.iter_mut().zip(&self.ranges) {
                buffer.clear();
                // Rounded to ten decimals: samples with the same counts of
                // two features have the same log ratio, but their
                // differences of centred log ratios differ in the last
                // digit, and a rank test would not see the tie.
                buffer.extend(
                    a[range.clone()]
                        .iter()
                        .zip(&b[range.clone()])
                        .map(|(x, y)| ((x - y) * 1e10).round() / 1e10),
                );
            }
            let slices: Vec<&[f64]> = buffers.iter().map(Vec::as_slice).collect();
            p[j] = self.test.run(&slices).0;
        }
        // The Holm-Bonferroni method draws no random numbers.
        let adjusted = Correction::HolmBonferroni
            .correct(&p, self.alpha, &mut rng_from_seed(0))
            .values;
        adjusted
            .iter()
            .enumerate()
            .filter(|&(j, value)| j != i && *value < self.alpha)
            .count()
    }

    /// The outcome from W of every feature tested.
    fn finish(&self, w: Vec<usize>) -> AncomResult {
        let cutoff = cutoff(&w, self.detection);
        let rows = (0..self.kept.len())
            .map(|f| {
                let values: Vec<&[f64]> = self
                    .ranges
                    .iter()
                    .map(|r| &self.values[f][r.clone()])
                    .collect();
                let clr_effect = if values.len() == 2 {
                    mean(values[0]) - mean(values[1])
                } else {
                    eta_squared(&values)
                };
                AncomRow {
                    feature: self.kept[f],
                    w: w[f],
                    reject: cutoff.is_some_and(|c| w[f] as f64 >= c),
                    clr_effect,
                }
            })
            .collect();
        AncomResult {
            rows,
            features: self.given,
            min_prevalence: self.min_prevalence,
            cutoff,
            detection: self.detection,
            test: self.test,
            alpha: self.alpha,
        }
    }
}

/// The W a feature must reach to be called different, chosen by
/// `detection` (none when no feature can be).
fn cutoff(w: &[usize], detection: Detection) -> Option<f64> {
    match detection.share() {
        // W > share x (n - 1), with the product computed as R computes it
        // in ANCOMBC: the smallest whole W above it.
        Some(share) => Some((share * (w.len() as f64 - 1.0)).floor() + 1.0),
        None => empirical_cutoff(w),
    }
}

/// The cut-off by the empirical rule of scikit-bio's `ancom` (none when the
/// largest W is under THETA of the features).
fn empirical_cutoff(w: &[usize]) -> Option<f64> {
    let n = w.len() as f64;
    let start = w.iter().copied().max().unwrap_or(0) as f64 / n;
    (start >= THETA).then(|| {
        let cuts: Vec<f64> = (0..5).map(|k| start - (0.05 + 0.05 * k as f64)).collect();
        let shares: Vec<f64> = cuts
            .iter()
            .map(|cut| w.iter().filter(|&&x| x as f64 > n * cut).count() as f64 / n)
            .collect();
        let mut changes: Vec<f64> = (0..5)
            .map(|k| (shares[k] - shares[(k + 1) % 5]).abs())
            .collect();
        changes[4] = 0.0;
        let nu = if changes[0] < TAU && changes[1] < TAU && changes[2] < TAU {
            cuts[1]
        } else if changes[0] >= TAU && changes[1] < TAU && changes[2] < TAU {
            cuts[2]
        } else if changes[1] >= TAU && changes[2] < TAU && changes[3] < TAU {
            cuts[3]
        } else {
            cuts[4]
        };
        // With the largest W under a quarter of the features, the
        // chosen cut can be zero or negative, and then every feature,
        // even one with W = 0, was called different (as in scikit-bio
        // 0.7.4). The smallest positive cut is taken instead; the first
        // is always positive, since `start` is at least THETA.
        let nu = if nu > 0.0 {
            nu
        } else {
            cuts.iter()
                .rev()
                .copied()
                .find(|&cut| cut > 0.0)
                .unwrap_or(cuts[0])
        };
        nu * n
    })
}

/// W by one-way ANOVA, as the p-values of every pair give it, but faster.
/// Every pair has the same degrees of freedom, so a p-value passes the Holm
/// threshold for its rank exactly when the F statistic exceeds a critical
/// value that can be found once for each rank; the F statistics come from
/// sums kept for each feature and group, without the p-values themselves.
#[derive(Debug, Clone)]
struct AnovaSums {
    sizes: Vec<f64>,
    total: f64,
    dfn: f64,
    dfd: f64,
    /// Each feature's sum and sum of squares in each group.
    sums: Vec<Vec<f64>>,
    squares: Vec<Vec<f64>>,
    /// The F statistic above which a p-value passes the Holm threshold, by
    /// rank.
    critical: Vec<f64>,
}

impl AnovaSums {
    fn new(values: &[Vec<f64>], ranges: &[Range<usize>], alpha: f64) -> AnovaSums {
        let sizes: Vec<f64> = ranges.iter().map(|r| r.len() as f64).collect();
        let total: f64 = sizes.iter().sum();
        let (dfn, dfd) = (sizes.len() as f64 - 1.0, total - sizes.len() as f64);
        let sums: Vec<Vec<f64>> = values
            .iter()
            .map(|v| ranges.iter().map(|r| v[r.clone()].iter().sum()).collect())
            .collect();
        let squares: Vec<Vec<f64>> = values
            .iter()
            .map(|v| {
                ranges
                    .iter()
                    .map(|r| v[r.clone()].iter().map(|x| x * x).sum())
                    .collect()
            })
            .collect();
        // The Holm threshold at rank r of the m p-values of a feature (its
        // own, zero, first) is alpha / (m - r + 1); the F statistic above
        // which the p-value is smaller, found by bisection on the F
        // distribution.
        let m = values.len();
        let critical = super::parallel::map(m, |r| f_above(alpha / (m - r) as f64, dfn, dfd));
        AnovaSums {
            sizes,
            total,
            dfn,
            dfd,
            sums,
            squares,
            critical,
        }
    }

    /// W of the features `block`. Each other feature is read once for all
    /// of them, and the products of four of them with it are summed side by
    /// side, each sum in the order of the samples, as one at a time would.
    fn w(&self, values: &[Vec<f64>], ranges: &[Range<usize>], block: Range<usize>) -> Vec<usize> {
        let mut f_values: Vec<Vec<f64>> = vec![Vec::with_capacity(values.len()); block.len()];
        let firsts: Vec<usize> = block.clone().step_by(4).collect();
        let mut dots = vec![[0.0f64; 4]; ranges.len()];
        for (j, other) in values.iter().enumerate() {
            for &first in &firsts {
                let width = (block.end - first).min(4);
                let rows: [&[f64]; 4] =
                    std::array::from_fn(|k| values[(first + k).min(block.end - 1)].as_slice());
                for (g, range) in ranges.iter().enumerate() {
                    dots[g] = dot4(&rows, other, range.clone());
                }
                for (k, i) in (first..first + width).enumerate() {
                    if i != j {
                        let f = self.f(i, j, |g| dots[g][k]);
                        f_values[i - block.start].push(f);
                    }
                }
            }
        }
        f_values
            .into_iter()
            .map(|mut f_values| {
                // Largest F (smallest p-value) first; no value at all last.
                f_values.sort_by(|a, b| match (a.is_nan(), b.is_nan()) {
                    (false, false) => b.total_cmp(a),
                    (true, true) => std::cmp::Ordering::Equal,
                    (true, false) => std::cmp::Ordering::Greater,
                    (false, true) => std::cmp::Ordering::Less,
                });
                // The step-down procedure rejects a run of the smallest
                // p-values; the feature's own comparison takes rank one.
                f_values
                    .iter()
                    .zip(&self.critical[1..])
                    .take_while(|(f, c)| **f > **c)
                    .count()
            })
            .collect()
    }

    /// The F statistic of the log ratio of features `i` and `j`, with
    /// `dot(g)` the sum of the products of their values in group `g`.
    fn f(&self, i: usize, j: usize, dot: impl Fn(usize) -> f64) -> f64 {
        let (mut sum, mut square, mut between) = (0.0, 0.0, 0.0);
        for (g, size) in self.sizes.iter().enumerate() {
            let group_sum = self.sums[i][g] - self.sums[j][g];
            sum += group_sum;
            square += self.squares[i][g] + self.squares[j][g] - 2.0 * dot(g);
            between += group_sum * group_sum / size;
        }
        let correction = sum * sum / self.total;
        let spread = square - correction;
        let between = between - correction;
        let within = spread - between;
        // A log ratio that is the same in every sample tells nothing (ANOVA
        // gives no p-value there).
        if spread <= 1e-12 * square.max(f64::MIN_POSITIVE) {
            f64::NAN
        } else if within <= 0.0 {
            f64::INFINITY
        } else {
            (between / self.dfn) / (within / self.dfd)
        }
    }
}

/// The sums of the products of each of four rows with `other` over the
/// samples `range`, side by side, each in the order of the samples (and
/// from -0.0, as `Iterator::sum` starts), so each is the sum one row at a
/// time would give.
fn dot4(rows: &[&[f64]; 4], other: &[f64], range: Range<usize>) -> [f64; 4] {
    let mut sums = [-0.0f64; 4];
    let other = &other[range.clone()];
    let rows = rows.map(|row| &row[range.clone()]);
    for (s, &y) in other.iter().enumerate() {
        for k in 0..4 {
            sums[k] += rows[k][s] * y;
        }
    }
    sums
}

/// The value of an F(dfn, dfd) statistic above which the upper-tail
/// probability is below `p`.
fn f_above(p: f64, dfn: f64, dfd: f64) -> f64 {
    if p >= 1.0 {
        return 0.0;
    }
    let mut high = 1.0;
    while f_sf(high, dfn, dfd) >= p {
        high *= 2.0;
        if high > 1e300 {
            return f64::INFINITY;
        }
    }
    let mut low = 0.0;
    for _ in 0..200 {
        let middle = 0.5 * (low + high);
        if middle <= low || middle >= high {
            break;
        }
        if f_sf(middle, dfn, dfd) >= p {
            low = middle;
        } else {
            high = middle;
        }
    }
    // The smallest F whose p-value is below `p`; anything above `low`
    // passes.
    low
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len().max(1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    // Reference values are from scikit-bio 0.7.4 (`ancom` with its
    // defaults: alpha 0.05, Holm-Bonferroni, one-way ANOVA).
    fn table() -> Vec<Vec<f64>> {
        vec![
            vec![57.0, 45.0, 47.0, 55.0, 43.0, 51.0, 53.0, 29.0],
            vec![22.0, 32.0, 31.0, 54.0, 56.0, 20.0, 39.0, 52.0],
            vec![25.0, 51.0, 24.0, 38.0, 52.0, 32.0, 33.0, 31.0],
            vec![48.0, 30.0, 59.0, 37.0, 39.0, 40.0, 43.0, 42.0],
            vec![160.0, 59.0, 52.0, 51.0, 48.0, 44.0, 33.0, 59.0],
            vec![152.0, 28.0, 53.0, 26.0, 54.0, 44.0, 24.0, 21.0],
            vec![148.0, 21.0, 25.0, 40.0, 58.0, 38.0, 52.0, 56.0],
            vec![208.0, 45.0, 37.0, 40.0, 30.0, 39.0, 35.0, 29.0],
            vec![472.0, 4.0, 23.0, 27.0, 58.0, 47.0, 55.0, 28.0],
            vec![384.0, 6.8, 39.0, 20.0, 44.0, 53.0, 46.0, 26.0],
            vec![328.0, 6.0, 58.0, 55.0, 27.0, 40.0, 57.0, 53.0],
            vec![384.0, 9.0, 21.0, 49.0, 38.0, 23.0, 29.0, 41.0],
        ]
    }

    fn groups() -> Vec<usize> {
        vec![0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2]
    }

    fn ws(result: &AncomResult) -> Vec<usize> {
        result.rows.iter().map(|r| r.w).collect()
    }

    fn rejected(result: &AncomResult) -> Vec<bool> {
        result.rows.iter().map(|r| r.reject).collect()
    }

    #[test]
    fn three_groups_match_scikit_bio() {
        let result = ancom(
            &table(),
            &groups(),
            MultiGroupTest::Anova,
            0.05,
            Detection::Empirical,
            0.0,
        )
        .unwrap();
        assert_eq!(ws(&result), [7, 7, 2, 2, 2, 2, 2, 2]);
        assert_eq!(
            rejected(&result),
            [true, true, false, false, false, false, false, false]
        );
        assert_eq!(result.rejected(), 2);
        // Eta-squared lies between zero and one; the first feature differs
        // most.
        assert!(result
            .rows
            .iter()
            .all(|r| (0.0..=1.0).contains(&r.clr_effect)));
        assert!(result.rows[0].clr_effect > 0.8);

        // With four samples a group, the Kruskal-Wallis p-values do not
        // survive the Holm adjustment over eight features, so no W is above
        // zero.
        let ranks = ancom(
            &table(),
            &groups(),
            MultiGroupTest::KruskalWallis,
            0.05,
            Detection::Empirical,
            0.0,
        )
        .unwrap();
        assert_eq!(ws(&ranks), [0; 8]);
        assert_eq!(ranks.cutoff, None);
        assert_eq!(ranks.rejected(), 0);
    }

    /// Samples of the same composition have the same log-ratios: there is
    /// no variation for groups to explain, so eta-squared is undefined
    /// (NaN, not v2's -1, which plots drew as a value).
    #[test]
    fn eta_squared_of_log_ratios_that_do_not_vary_is_nan() {
        let samples: Vec<Vec<f64>> = (1..=6)
            .map(|k| [1.0, 2.0, 3.0, 4.0].map(|v| v * k as f64).to_vec())
            .collect();
        let result = ancom(
            &samples,
            &[0, 0, 1, 1, 2, 2],
            MultiGroupTest::Anova,
            0.05,
            Detection::Empirical,
            0.0,
        )
        .unwrap();
        assert!(result.rows.iter().all(|r| r.clr_effect.is_nan()));
    }

    #[test]
    fn two_groups_match_scikit_bio() {
        let table = table()[..8].to_vec();
        let result = ancom(
            &table,
            &groups()[..8],
            MultiGroupTest::Anova,
            0.05,
            Detection::Empirical,
            0.0,
        )
        .unwrap();
        assert_eq!(ws(&result), [7, 1, 1, 1, 1, 1, 1, 0]);
        assert_eq!(
            rejected(&result),
            [true, false, false, false, false, false, false, false]
        );
        // The first feature is more abundant in the second group.
        assert!(result.rows[0].clr_effect < -1.0);
    }

    /// With the largest W between a tenth and a quarter of the features,
    /// scikit-bio's rule can choose a negative cut, calling every feature
    /// different; the smallest positive cut is used instead.
    #[test]
    fn the_cutoff_is_never_negative() {
        // 100 features, one with W = 12 and the rest 0: the cuts are 0.07,
        // 0.02, -0.03, -0.08 and -0.13, and the rule picks -0.08.
        let mut w = vec![0; 100];
        w[0] = 12;
        let cut = empirical_cutoff(&w).unwrap();
        assert!((cut - 2.0).abs() < 1e-9, "{cut}");
        // A largest W of 22: the cuts are 0.17, 0.12, 0.07, 0.02 and
        // -0.03, and the rule's own choice, 0.12, is kept.
        w[0] = 22;
        assert!((empirical_cutoff(&w).unwrap() - 12.0).abs() < 1e-9);
        // Below THETA there is no cut-off.
        w[0] = 9;
        assert_eq!(empirical_cutoff(&w), None);
    }

    /// The fixed cut-offs of ANCOM 2.1 and ANCOMBC's `ancom()`: W above a
    /// share of the n - 1 other features. They are applied to W after the
    /// fact, without testing the log ratios again.
    #[test]
    fn fixed_cutoffs_on_the_other_features() {
        // Eight features: 0.7 x 7 = 4.9, so W of 5 or more.
        let result = ancom(
            &table(),
            &groups(),
            MultiGroupTest::Anova,
            0.05,
            Detection::Share70,
            0.0,
        )
        .unwrap();
        assert_eq!(result.cutoff, Some(5.0));
        assert_eq!(result.detection, Detection::Share70);
        assert_eq!(
            rejected(&result),
            [true, true, false, false, false, false, false, false]
        );
        // 0.9 x 7 = 6.3: W of 7.
        let strict = result.clone().with_detection(Detection::Share90);
        assert_eq!(strict.cutoff, Some(7.0));
        assert_eq!(strict.rejected(), 2);
        // 0.6 x 7 = 4.2 and 0.8 x 7 = 5.6; W = 2 is never enough.
        assert_eq!(
            result.clone().with_detection(Detection::Share60).cutoff,
            Some(5.0)
        );
        assert_eq!(
            result.clone().with_detection(Detection::Share80).cutoff,
            Some(6.0)
        );
        // W must exceed the share, not reach it: 0.7 x 10 = 7 needs W = 8.
        assert_eq!(cutoff(&[0; 11], Detection::Share70), Some(8.0));
        // Without any W above zero nothing is called different, where the
        // empirical rule has no cut-off at all.
        let ranks = ancom(
            &table(),
            &groups(),
            MultiGroupTest::KruskalWallis,
            0.05,
            Detection::Share70,
            0.0,
        )
        .unwrap();
        assert_eq!(ranks.rejected(), 0);
        assert_eq!(
            ranks.clone().with_detection(Detection::Empirical).cutoff,
            None
        );
        // Back to the empirical rule: as computed with it in the first place.
        let empirical = ancom(
            &table(),
            &groups(),
            MultiGroupTest::Anova,
            0.05,
            Detection::Empirical,
            0.0,
        )
        .unwrap();
        assert_eq!(result.with_detection(Detection::Empirical), empirical);
    }

    /// Where the empirical rule picks a cut-off at or below zero (every
    /// feature different), a fixed share calls only features with a high
    /// W different.
    #[test]
    fn fixed_cutoff_where_the_empirical_rule_fails() {
        let mut w = vec![0; 100];
        w[0] = 12;
        assert_eq!(cutoff(&w, Detection::Share70), Some(70.0));
        let empirical = cutoff(&w, Detection::Empirical).unwrap();
        assert!((empirical - 2.0).abs() < 1e-9, "{empirical}");
    }

    #[test]
    fn zeros_and_degenerate_input() {
        let mut table = table();
        table[0][3] = 0.0;
        table[5][6] = 0.0;
        let result = ancom(
            &table,
            &groups(),
            MultiGroupTest::Anova,
            0.05,
            Detection::Empirical,
            0.0,
        )
        .unwrap();
        assert!(result.rows[0].reject);
        assert!(result.rows.iter().all(|r| r.clr_effect.is_finite()));

        // One group, one feature, or a sample in every group of its own.
        assert!(ancom(
            &table,
            &[0; 12],
            MultiGroupTest::Anova,
            0.05,
            Detection::Empirical,
            0.0
        )
        .is_err());
        let single: Vec<Vec<f64>> = table.iter().map(|s| vec![s[0]]).collect();
        assert!(ancom(
            &single,
            &groups(),
            MultiGroupTest::Anova,
            0.05,
            Detection::Empirical,
            0.0
        )
        .is_err());
        let own: Vec<usize> = (0..12).collect();
        assert!(ancom(
            &table,
            &own,
            MultiGroupTest::Anova,
            0.05,
            Detection::Empirical,
            0.0
        )
        .is_err());
        assert!(ancom(
            &table,
            &groups()[..5],
            MultiGroupTest::Anova,
            0.05,
            Detection::Empirical,
            0.0
        )
        .is_err());
    }

    /// Each feature's centred log ratios, group after group, and where
    /// each group is.
    fn layout(clr: &[Vec<f64>], members: &[Vec<usize>]) -> (Vec<Vec<f64>>, Vec<Range<usize>>) {
        let order: Vec<usize> = members.iter().flatten().copied().collect();
        let values = (0..clr[0].len())
            .map(|f| order.iter().map(|&s| clr[s][f]).collect())
            .collect();
        let mut ranges = Vec::new();
        let mut begin = 0;
        for m in members {
            ranges.push(begin..begin + m.len());
            begin += m.len();
        }
        (values, ranges)
    }

    /// The ANOVA shortcut gives the W of the general path, on data with
    /// zeros, ties and a feature constant in every sample.
    fn w_by_anova(clr: &[Vec<f64>], members: &[Vec<usize>], alpha: f64) -> Vec<usize> {
        let (values, ranges) = layout(clr, members);
        let sums = AnovaSums::new(&values, &ranges, alpha);
        // A block at a time, as a run does, and all at once.
        let blocks: Vec<usize> = (0..values.len())
            .step_by(BLOCK)
            .flat_map(|first| sums.w(&values, &ranges, first..(first + BLOCK).min(values.len())))
            .collect();
        assert_eq!(blocks, sums.w(&values, &ranges, 0..values.len()));
        blocks
    }

    /// W through the p-value of every pair, whatever the test.
    fn w_by_test(
        clr: &[Vec<f64>],
        members: &[Vec<usize>],
        test: MultiGroupTest,
        alpha: f64,
    ) -> Vec<usize> {
        let (values, ranges) = layout(clr, members);
        let features = values.len();
        let mut run = AncomRun {
            given: features,
            kept: (0..features).collect(),
            min_prevalence: 0.0,
            values,
            ranges,
            test,
            alpha,
            detection: Detection::default(),
            anova: None,
            w: Vec::new(),
        };
        match run.advance(&mut |_, _| Control::Continue) {
            Step::Done(result) => result.rows.iter().map(|r| r.w).collect(),
            _ => unreachable!(),
        }
    }

    #[test]
    fn the_anova_shortcut_agrees_with_the_general_path() {
        let mut state: u64 = 7;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as f64 / (1u64 << 31) as f64
        };
        let samples: Vec<Vec<f64>> = (0..30)
            .map(|s| {
                // Not a whole number of blocks, nor of fours.
                (0..63)
                    .map(|f| {
                        let shift = if f % 5 == 0 && s % 3 == 1 { 6.0 } else { 1.0 };
                        let value = (next() * 40.0 * shift).floor();
                        // Some zeros, and one feature the same everywhere.
                        if f == 7 {
                            10.0
                        } else if value < 3.0 {
                            0.0
                        } else {
                            value
                        }
                    })
                    .collect()
            })
            .collect();
        let groups: Vec<usize> = (0..30).map(|s| s % 3).collect();
        let clr: Vec<Vec<f64>> = samples.iter().map(|s| centred_log_ratio(s)).collect();
        let members: Vec<Vec<usize>> = (0..3)
            .map(|g| (0..30).filter(|&s| groups[s] == g).collect())
            .collect();
        for alpha in [0.05, 0.01, 0.2] {
            let fast = w_by_anova(&clr, &members, alpha);
            let general = w_by_test(&clr, &members, MultiGroupTest::Anova, alpha);
            assert_eq!(fast, general, "alpha {alpha}");
            assert!(fast.iter().any(|&w| w > 0));
        }
        assert!(f_above(1.0, 2.0, 10.0) == 0.0);
        let c = f_above(0.05, 2.0, 27.0);
        assert!((f_sf(c, 2.0, 27.0) - 0.05).abs() < 1e-12);
    }
}
