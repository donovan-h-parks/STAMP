//! Diversity of communities: within a sample (alpha diversity) and between
//! samples (distances, also called beta diversity), and the ordination of
//! samples by their distances.

use rand::RngExt;

use super::parallel::{current_threads, for_each_mut, in_chunks};
use super::pca::symmetric_eigen;
use super::rarefaction::{chao1, whole_counts};
use super::results::{Control, Pace, Step};
use super::{dist, StampRng};
use crate::counts::Counts;
use crate::profile::Profile;

/// Measures of the diversity within one sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum AlphaMetric {
    /// The number of features present.
    Observed,
    /// Shannon's index, with natural logarithms.
    Shannon,
    /// Simpson's index of diversity: the chance that two sequences drawn at
    /// random belong to different features.
    Simpson,
    /// The Chao1 estimate of the number of features in the community.
    Chao1,
}

impl AlphaMetric {
    pub const ALL: [AlphaMetric; 4] = [
        AlphaMetric::Observed,
        AlphaMetric::Shannon,
        AlphaMetric::Simpson,
        AlphaMetric::Chao1,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AlphaMetric::Observed => "Observed features",
            AlphaMetric::Shannon => "Shannon index",
            AlphaMetric::Simpson => "Simpson index",
            AlphaMetric::Chao1 => "Chao1 estimate",
        }
    }

    /// True if the measure needs counts of sequences, not just proportions.
    pub fn needs_counts(self) -> bool {
        self == AlphaMetric::Chao1
    }

    /// The diversity of a sample from the abundance of each of its features
    /// (counts or proportions; only their ratios matter, except to Chao1,
    /// which needs whole counts and is `NaN` without them).
    pub fn value(self, abundances: &[f64]) -> f64 {
        let total: f64 = abundances.iter().filter(|a| **a > 0.0).sum();
        let proportions = || {
            abundances
                .iter()
                .filter(|a| **a > 0.0)
                .map(move |a| a / total)
        };
        match self {
            AlphaMetric::Observed => abundances.iter().filter(|a| **a > 0.0).count() as f64,
            // `+ 0.0` turns the -0 of a single feature into 0, and Simpson's
            // index of a single feature can be rounding error below zero.
            AlphaMetric::Shannon => -proportions().map(|p| p * p.ln()).sum::<f64>() + 0.0,
            AlphaMetric::Simpson => {
                if total > 0.0 {
                    (1.0 - proportions().map(|p| p * p).sum::<f64>()).max(0.0)
                } else {
                    0.0
                }
            }
            AlphaMetric::Chao1 => match whole_counts(abundances) {
                Some(counts) => chao1(&counts),
                None => f64::NAN,
            },
        }
    }
}

/// How samples are made comparable before their diversity is measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Normalisation {
    /// Use every sequence, as proportions. Deeper samples show more rare
    /// features, which affects the measures that count features.
    Proportions,
    /// Draw the same number of sequences from every sample at random, as
    /// many as the smallest sample has (of those with any: a sample
    /// without sequences stays empty). Needs counts of sequences.
    Rarefy,
}

impl Normalisation {
    pub const ALL: [Normalisation; 2] = [Normalisation::Proportions, Normalisation::Rarefy];

    pub fn name(self) -> &'static str {
        match self {
            Normalisation::Proportions => "Proportions",
            Normalisation::Rarefy => "Rarefy to the smallest sample",
        }
    }
}

/// Why a profile cannot be rarefied.
pub const NEEDS_COUNTS: &str = "Rarefying needs counts of sequences, and this profile holds \
                                fractional values. Use proportions, or a profile of raw counts.";

/// The abundance of every feature in each sample of a community, ready for
/// the diversity measures.
#[derive(Debug, Clone, PartialEq)]
pub struct CommunityTable {
    /// `abundances[sample][feature]`: each sample's abundance of every
    /// feature, of which only those that are not zero are kept (most
    /// features are absent from most samples of a large profile).
    pub abundances: Vec<Counts>,
    /// The abundance in each sample of what is part of the sample but is
    /// not one of its features: the unclassified sequences, when they are
    /// used only for calculating proportions. Zero otherwise.
    pub set_aside: Vec<f64>,
    /// The number of sequences every sample was rarefied to, if they were.
    pub depth: Option<u64>,
}

impl CommunityTable {
    /// The community table of a profile: its features, as the treatment of
    /// unclassified features it was made with left them
    /// ([`crate::Unclassified`]). Whatever of a sample is in none of its
    /// features (the unclassified sequences, when they are used only for
    /// calculating proportions) is set aside: it is no feature, but it
    /// stays part of the sample, and so takes part in rarefying.
    pub fn new(
        profile: &Profile,
        normalisation: Normalisation,
        rng: &mut StampRng,
    ) -> Result<CommunityTable, &'static str> {
        let samples = profile.sample_names.len();
        let totals = profile.sample_totals();
        match normalisation {
            Normalisation::Proportions => {
                // Only the counts that are not zero are gone through.
                let mut rows: Vec<Vec<(usize, f64)>> = vec![Vec::new(); samples];
                for (f, feature) in profile.features().iter().enumerate() {
                    for (s, count) in feature.counts.nonzero() {
                        rows[s].push((f, count.max(0.0)));
                    }
                }
                let abundances: Vec<Counts> = rows
                    .into_iter()
                    .map(|row| Counts::from_nonzero(profile.num_features(), row))
                    .collect();
                let set_aside = abundances
                    .iter()
                    .zip(&totals)
                    .map(|(sample, &total)| {
                        let rest = total - sample.sum();
                        // Rounding in the sums is not a part of the sample.
                        if rest > 1e-9 * total.abs() {
                            rest
                        } else {
                            0.0
                        }
                    })
                    .collect();
                Ok(CommunityTable {
                    abundances,
                    set_aside,
                    depth: None,
                })
            }
            Normalisation::Rarefy => {
                // Each sample as the features it has, in order, with their
                // counts: a feature without sequences takes no random number
                // in the draw (and none of the draw), so drawing from these
                // alone draws exactly what drawing from every feature would.
                let mut present: Vec<Vec<usize>> = vec![Vec::new(); samples];
                let mut columns: Vec<Vec<u64>> = vec![Vec::new(); samples];
                for (f, feature) in profile.features().iter().enumerate() {
                    let counts =
                        whole_counts(feature.counts.nonzero_values()).ok_or(NEEDS_COUNTS)?;
                    for ((s, _), count) in feature.counts.nonzero().zip(counts) {
                        present[s].push(f);
                        columns[s].push(count);
                    }
                }
                // What is set aside is drawn from like a feature, last.
                let totals = whole_counts(&totals).ok_or(NEEDS_COUNTS)?;
                for (column, total) in columns.iter_mut().zip(totals) {
                    let features: u64 = column.iter().sum();
                    column.push(total.saturating_sub(features));
                }
                // The depth of the smallest sample with any sequences: one
                // with none has nothing to draw, and stays empty, as it is
                // in proportions, rather than taking every other sample
                // down to nothing with it.
                let depth = columns
                    .iter()
                    .map(|column| column.iter().sum::<u64>())
                    .filter(|&total| total > 0)
                    .min()
                    .unwrap_or(0);
                let mut abundances = Vec::with_capacity(samples);
                let mut set_aside = Vec::with_capacity(samples);
                for (column, present) in columns.iter().zip(&present) {
                    let mut drawn = subsample(column, depth, rng);
                    set_aside.push(drawn.pop().unwrap_or(0) as f64);
                    let drawn = present.iter().zip(drawn).map(|(&f, n)| (f, n as f64));
                    abundances.push(Counts::from_nonzero(profile.num_features(), drawn));
                }
                Ok(CommunityTable {
                    abundances,
                    set_aside,
                    depth: Some(depth),
                })
            }
        }
    }

    /// A table of features alone, with nothing set aside, from the
    /// abundance of every feature in each sample (`[sample][feature]`).
    pub fn of_features(abundances: Vec<Vec<f64>>) -> CommunityTable {
        CommunityTable {
            set_aside: vec![0.0; abundances.len()],
            abundances: abundances
                .iter()
                .map(|row| Counts::from_dense(row))
                .collect(),
            depth: None,
        }
    }

    /// The abundance of every feature in each sample, zeros included
    /// (`[sample][feature]`), for what needs them all.
    pub fn dense_abundances(&self) -> Vec<Vec<f64>> {
        self.abundances.iter().map(Counts::to_vec).collect()
    }

    /// The number of samples with nothing in them: nothing in any feature,
    /// and nothing set aside.
    pub fn empty_samples(&self) -> usize {
        (0..self.abundances.len())
            .filter(|&s| self.abundances[s].sum() <= 0.0 && self.set_aside_of(s) <= 0.0)
            .count()
    }

    /// What of a sample is set aside (zero for a table without any).
    pub fn set_aside_of(&self, sample: usize) -> f64 {
        self.set_aside.get(sample).copied().unwrap_or(0.0)
    }

    /// A sample as the alpha diversity measures are given it. They are
    /// defined for a whole sample, so what is set aside counts as one more
    /// category, as if the unclassified features had been pooled into one.
    pub fn alpha_abundances(&self, sample: usize) -> Vec<f64> {
        let mut abundances = self.abundances[sample].to_vec();
        let set_aside = self.set_aside_of(sample);
        if set_aside > 0.0 {
            abundances.push(set_aside);
        }
        abundances
    }

    /// The distances between the samples. Bray-Curtis and Euclidean
    /// distances compare the features as proportions of the whole sample,
    /// what is set aside included in the whole, so the proportions of a
    /// sample need not add up to one.
    pub fn distances(&self, metric: Distance) -> DistanceMatrix {
        match self
            .distance_run(metric)
            .advance(&mut |_, _| Control::Continue)
        {
            Step::Done(matrix) => matrix,
            Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
        }
    }

    /// [`CommunityTable::distances`], computed a row at a time.
    pub fn distance_run(&self, metric: Distance) -> DistanceRun {
        DistanceRun::of_counts(&self.abundances, &self.set_aside, metric)
    }
}

/// Draw `depth` sequences at random, without replacement, from a sample
/// given as the number of sequences of each feature. Returns how many of
/// each feature were drawn. A depth of the whole sample or more returns it
/// unchanged.
///
/// The draw is a multivariate hypergeometric one, taken as a chain of
/// univariate ones: feature by feature, in order, how many of the places
/// still to fill go to this feature, of the sequences not yet gone through
/// (a hypergeometric draw). Each feature takes one random number, and none
/// where its count is already certain (no sequences, no places left, or
/// the last feature, which takes what is left), so the time grows with the
/// number of features, and with no more than the square root of the number
/// of sequences.
pub fn subsample(counts: &[u64], depth: u64, rng: &mut StampRng) -> Vec<u64> {
    let total: u64 = counts.iter().sum();
    if depth >= total {
        return counts.to_vec();
    }
    let (mut remaining, mut places) = (total, depth);
    counts
        .iter()
        .map(|&count| {
            let drawn = hypergeometric(count, remaining, places, rng);
            remaining -= count;
            places -= drawn;
            drawn
        })
        .collect()
}

/// One draw from the hypergeometric distribution: how many of `draws`
/// items, taken at random without replacement from `total`, are among the
/// `marked` ones. Exact, by inversion of the distribution function with
/// one uniform random number: the probabilities are added up from the
/// mode outwards, the more likely of the two neighbouring values first,
/// each from the last by the ratio of successive probabilities, starting
/// from the probability of the mode ([`dist::ln_hypergeometric_pmf`],
/// accurate to about the last digit). The values gone through before the
/// draw is found are about twice its standard deviation, which is at most
/// a quarter of the square root of `total`. No random number is taken when
/// the result is certain.
fn hypergeometric(marked: u64, total: u64, draws: u64, rng: &mut StampRng) -> u64 {
    debug_assert!(marked <= total && draws <= total);
    let others = total - marked;
    let low = draws.saturating_sub(others);
    let high = draws.min(marked);
    if low == high {
        return low;
    }
    let mode =
        ((u128::from(draws) + 1) * (u128::from(marked) + 1) / (u128::from(total) + 2)) as u64;
    let mode = mode.clamp(low, high);
    let p_mode = dist::ln_hypergeometric_pmf(mode, marked, total, draws).exp();
    let mut u: f64 = rng.random();
    u -= p_mode;
    if u < 0.0 {
        return mode;
    }
    // P(x + 1) / P(x) = (marked - x)(draws - x) / ((x + 1)(others - draws + x + 1)),
    // where others - draws + x + 1 > 0 for every x of at least `low`.
    let up = |x: u64| {
        ((marked - x) as f64 * (draws - x) as f64)
            / ((x + 1) as f64 * (others + x + 1 - draws) as f64)
    };
    let (mut below, mut p_below) = (mode, p_mode);
    let (mut above, mut p_above) = (mode, p_mode);
    loop {
        let next_above = if above < high {
            p_above * up(above)
        } else {
            0.0
        };
        let next_below = if below > low {
            p_below / up(below - 1)
        } else {
            0.0
        };
        if next_above <= 0.0 && next_below <= 0.0 {
            // Every probability has been added up, short of one by
            // rounding alone (a chance of the order of 1e-15).
            return mode;
        }
        if next_above >= next_below {
            above += 1;
            p_above = next_above;
            u -= p_above;
            if u < 0.0 {
                return above;
            }
        } else {
            below -= 1;
            p_below = next_below;
            u -= p_below;
            if u < 0.0 {
                return below;
            }
        }
    }
}

/// Measures of how different two samples are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Distance {
    /// Bray-Curtis dissimilarity: the share of the abundances that the two
    /// samples do not have in common.
    BrayCurtis,
    /// Jaccard distance: the share of the features found in either sample
    /// that are found in only one. Abundances are ignored.
    Jaccard,
    /// Sørensen (Sørensen-Dice) dissimilarity: Bray-Curtis of presence and
    /// absence, the number of features found in only one of the two
    /// samples over the sum of the numbers of features of each. Like
    /// Jaccard (J) it ignores abundances and puts the pairs of samples in
    /// the same order, being J / (2 - J), but a shared feature counts
    /// twice, so it is the smaller of the two.
    Sorensen,
    /// Aitchison distance: Euclidean distance after the centred log-ratio
    /// transform, which respects that proportions are compositional.
    Aitchison,
    /// Euclidean distance between the proportions of the two samples. A
    /// principal coordinates analysis of it places samples as a principal
    /// component analysis of their proportions would.
    Euclidean,
}

impl Distance {
    pub const ALL: [Distance; 5] = [
        Distance::BrayCurtis,
        Distance::Jaccard,
        Distance::Sorensen,
        Distance::Aitchison,
        Distance::Euclidean,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Distance::BrayCurtis => "Bray-Curtis",
            Distance::Jaccard => "Jaccard",
            Distance::Sorensen => "Sørensen",
            Distance::Aitchison => "Aitchison",
            Distance::Euclidean => "Euclidean",
        }
    }

    /// The largest the distance can be, if it has a bound: 1 for
    /// Bray-Curtis, Jaccard and Sørensen, √2 for the Euclidean distance between
    /// proportions (two samples with nothing in common, each all of one
    /// feature). The Aitchison distance has none.
    pub fn upper_bound(self) -> Option<f64> {
        match self {
            Distance::BrayCurtis | Distance::Jaccard | Distance::Sorensen => Some(1.0),
            Distance::Euclidean => Some(std::f64::consts::SQRT_2),
            Distance::Aitchison => None,
        }
    }
}

/// A sample (kept as what is not zero) as proportions of its total, with
/// `set_aside` counted in the total; all zeros if it has none. Negative
/// abundances count as none.
fn sparse_proportions(sample: &Counts, set_aside: f64) -> Counts {
    let total: f64 = sample
        .nonzero_values()
        .iter()
        .filter(|a| **a > 0.0)
        .sum::<f64>()
        + set_aside.max(0.0);
    Counts::from_nonzero(
        sample.len(),
        sample
            .nonzero()
            .map(|(f, a)| (f, if total > 0.0 { a.max(0.0) / total } else { 0.0 })),
    )
}

/// Distances between every pair of a set of samples.
#[derive(Debug, Clone, PartialEq)]
pub struct DistanceMatrix {
    size: usize,
    /// Row by row, the full square.
    values: Vec<f64>,
}

impl DistanceMatrix {
    pub fn size(&self) -> usize {
        self.size
    }

    pub fn get(&self, i: usize, j: usize) -> f64 {
        self.values[i * self.size + j]
    }

    /// A matrix from a function giving the distance between two items.
    pub fn from_fn(size: usize, distance: impl Fn(usize, usize) -> f64) -> DistanceMatrix {
        let mut values = vec![0.0; size * size];
        for i in 0..size {
            for j in i + 1..size {
                let d = distance(i, j);
                values[i * size + j] = d;
                values[j * size + i] = d;
            }
        }
        DistanceMatrix { size, values }
    }
}

/// The centred log-ratio transform of a sample's abundances. Zeros have no
/// logarithm, so they are first replaced by a small proportion, taken
/// evenly from the features that are present (multiplicative replacement,
/// with the proportion scikit-bio uses: one over the squared number of
/// features).
pub fn centred_log_ratio(abundances: &[f64]) -> Vec<f64> {
    let total: f64 = abundances.iter().filter(|a| **a > 0.0).sum();
    let features = abundances.len() as f64;
    if total <= 0.0 || abundances.is_empty() {
        return vec![0.0; abundances.len()];
    }
    let small = 1.0 / (features * features);
    let zeros = abundances.iter().filter(|a| **a <= 0.0).count() as f64;
    let logs: Vec<f64> = abundances
        .iter()
        .map(|&a| {
            if a > 0.0 {
                (a / total * (1.0 - zeros * small)).ln()
            } else {
                small.ln()
            }
        })
        .collect();
    let mean = logs.iter().sum::<f64>() / features;
    logs.into_iter().map(|l| l - mean).collect()
}

/// Distances between samples, each given as the abundance of every feature
/// (in the same order). Bray-Curtis is computed on proportions, so that it
/// does not depend on how deeply each sample was sequenced.
pub fn distances(samples: &[Vec<f64>], metric: Distance) -> DistanceMatrix {
    match DistanceRun::new(samples, metric).advance(&mut |_, _| Control::Continue) {
        Step::Done(matrix) => matrix,
        Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
    }
}

/// [`distances`], computed a row of the matrix at a time, so that whatever
/// runs it can show its progress, attend to other things in between, or
/// give up. The matrix does not depend on where it pauses.
#[derive(Debug, Clone)]
pub struct DistanceRun {
    metric: Distance,
    /// Each sample as Bray-Curtis, Jaccard, Sørensen and Euclidean distances use it
    /// (proportions or presence), of which only what is not zero is kept:
    /// profiles are mostly zeros, and a feature neither sample has adds
    /// nothing to any of their sums, so only the features present in one or
    /// the other are visited, in the same order as all of them would be,
    /// and the result is exactly the same.
    sparse: Vec<Counts>,
    /// Each sample's centred log ratios (Aitchison), which are never zero.
    dense: Vec<Vec<f64>>,
    values: Vec<f64>,
    /// The next row to compute.
    row: usize,
}

impl DistanceRun {
    pub fn new(samples: &[Vec<f64>], metric: Distance) -> DistanceRun {
        DistanceRun::with_set_aside(samples, &[], metric)
    }

    /// As [`DistanceRun::new`], for samples of which a part (`set_aside`,
    /// one abundance per sample, on the scale of the features) is in none
    /// of the features: the proportions that Bray-Curtis and Euclidean
    /// distances compare are of the whole sample, that part included. The
    /// other distances do not depend on it.
    pub fn with_set_aside(
        samples: &[Vec<f64>],
        set_aside: &[f64],
        metric: Distance,
    ) -> DistanceRun {
        let samples: Vec<Counts> = samples.iter().map(|s| Counts::from_dense(s)).collect();
        DistanceRun::of_counts(&samples, set_aside, metric)
    }

    /// As [`DistanceRun::with_set_aside`], for samples kept as the
    /// abundances that are not zero.
    pub fn of_counts(samples: &[Counts], set_aside: &[f64], metric: Distance) -> DistanceRun {
        let (mut sparse, mut dense) = (Vec::new(), Vec::new());
        for (index, sample) in samples.iter().enumerate() {
            match metric {
                Distance::BrayCurtis | Distance::Euclidean => sparse.push(sparse_proportions(
                    sample,
                    set_aside.get(index).copied().unwrap_or(0.0),
                )),
                Distance::Jaccard | Distance::Sorensen => sparse.push(Counts::from_nonzero(
                    sample.len(),
                    sample
                        .nonzero()
                        .map(|(f, a)| (f, if a > 0.0 { 1.0 } else { 0.0 })),
                )),
                Distance::Aitchison => dense.push(centred_log_ratio(&sample.to_vec())),
            }
        }
        let n = samples.len();
        DistanceRun {
            metric,
            sparse,
            dense,
            values: vec![0.0; n * n],
            row: 0,
        }
    }

    /// The number of rows, each a piece of work.
    pub fn rows(&self) -> usize {
        self.sparse.len().max(self.dense.len())
    }

    /// Compute further rows; `pace` is asked before each chunk of rows,
    /// with the number of rows done and the number of rows.
    pub fn advance(&mut self, pace: Pace<'_>) -> Step<DistanceMatrix> {
        let n = self.rows();
        let (mut values, mut row) = (std::mem::take(&mut self.values), self.row);
        let this = &*self;
        let distances = |i: usize| -> (usize, Vec<f64>) {
            (i, (i + 1..n).map(|j| this.distance(i, j)).collect())
        };
        let made = in_chunks(&mut row, n, pace, distances, |rows| {
            for (i, row) in rows {
                for (j, d) in (i + 1..n).zip(row) {
                    values[i * n + j] = d;
                    values[j * n + i] = d;
                }
            }
        });
        (self.values, self.row) = (values, row);
        match made {
            Ok(()) => {}
            Err(Control::Pause) => return Step::Paused,
            Err(_) => return Step::Cancelled,
        }
        Step::Done(DistanceMatrix {
            size: n,
            values: std::mem::take(&mut self.values),
        })
    }

    fn distance(&self, i: usize, j: usize) -> f64 {
        let metric = self.metric;
        if metric == Distance::Aitchison {
            return squared_difference(&self.dense[i], &self.dense[j]).sqrt();
        }
        let (a, b) = (&self.sparse[i], &self.sparse[j]);
        if metric == Distance::Euclidean {
            return sparse_squared_difference(a, b).sqrt();
        }
        let (mut first, mut second) = (0.0, 0.0);
        a.union_with(b, |_, u, v| {
            if metric == Distance::BrayCurtis {
                first += (u - v).abs();
                // In this order, as rounding depends on it.
                second = second + u + v;
            } else {
                first += f64::max(u, v);
                second += u * v;
            }
        });
        match metric {
            // first: difference, second: sum
            Distance::BrayCurtis if second > 0.0 => first / second,
            // first: in either, second: in both
            Distance::Jaccard if first > 0.0 => 1.0 - second / first,
            // In only one, over the features of the one and of the other:
            // whole numbers, so the quotient is exact however it is put.
            Distance::Sorensen if first > 0.0 => (first - second) / (first + second),
            _ => 0.0,
        }
    }
}

/// [`squared_difference`] of two vectors kept as what is not zero: the
/// same four running sums, given the same terms in the same order (a
/// feature in neither adds zero, which changes no sum), so the same
/// result to the last bit.
fn sparse_squared_difference(a: &Counts, b: &Counts) -> f64 {
    let chunked = a.len() / 4 * 4;
    let mut sums = [0.0; 4];
    let mut rest = Vec::new();
    a.union_with(b, |f, u, v| {
        let d = u - v;
        if f < chunked {
            sums[f % 4] += d * d;
        } else {
            rest.push(d * d);
        }
    });
    let mut total = (sums[0] + sums[1]) + (sums[2] + sums[3]);
    for term in rest {
        total += term;
    }
    total
}

/// The sum of squared differences of two vectors, in four running sums,
/// which lets the compiler use vector instructions.
fn squared_difference(a: &[f64], b: &[f64]) -> f64 {
    let mut sums = [0.0; 4];
    let ((a4, a_rest), (b4, b_rest)) = (a.as_chunks::<4>(), b.as_chunks::<4>());
    for (x, y) in a4.iter().zip(b4) {
        for lane in 0..4 {
            let d = x[lane] - y[lane];
            sums[lane] += d * d;
        }
    }
    let mut total = (sums[0] + sums[1]) + (sums[2] + sums[3]);
    for (x, y) in a_rest.iter().zip(b_rest) {
        total += (x - y) * (x - y);
    }
    total
}

/// Samples placed in space so that the distances between them are kept as
/// well as possible.
#[derive(Debug, Clone, PartialEq)]
pub struct Ordination {
    /// Coordinates of each sample: `positions[sample][axis]`, on every axis
    /// or, from [`pcoa_leading`], the first few.
    pub positions: Vec<Vec<f64>>,
    /// Share of the variation each axis accounts for, largest first.
    pub variance_fractions: Vec<f64>,
}

/// Principal coordinates analysis (classical multidimensional scaling) of a
/// distance matrix. Axes are those with positive eigenvalues; a distance
/// that is not Euclidean, such as Bray-Curtis, can also give negative ones,
/// which are left out, as scikit-bio leaves them out.
///
/// Returns `None` for fewer than two samples or if all distances are zero.
pub fn pcoa(distances: &DistanceMatrix) -> Option<Ordination> {
    pcoa_leading(distances, usize::MAX)
}

/// [`pcoa`] with the coordinates of only the first `axes` axes (the shares
/// of the variation of all of them are still given), which is much faster
/// for many samples: a plot needs two or three.
pub fn pcoa_leading(distances: &DistanceMatrix, axes: usize) -> Option<Ordination> {
    let n = distances.size();
    if n < 2 {
        return None;
    }
    // Gower's centring of -d^2 / 2: subtract row and column means, add the
    // overall mean.
    let mut centred: Vec<f64> = distances.values.iter().map(|d| -0.5 * d * d).collect();
    super::pca::double_centre(&mut centred, n);
    let (positions, variance_fractions) = super::pca::coordinates(&centred, n, axes)?;
    Some(Ordination {
        positions,
        variance_fractions,
    })
}

/// A non-metric multidimensional scaling of samples.
#[derive(Debug, Clone, PartialEq)]
pub struct Nmds {
    /// Coordinates of each sample: `positions[sample][axis]`.
    pub positions: Vec<Vec<f64>>,
    /// Kruskal's stress-1 of the layout: how far the order of the distances
    /// in the layout departs from the order of the distances given, from 0
    /// (not at all) upwards. Below 0.1 is usually taken as a good layout,
    /// above 0.2 as a poor one.
    pub stress: f64,
}

/// Random starts of an NMDS by default, besides the start from the PCoA
/// layout: as many as vegan's `metaMDS` tries.
pub const NMDS_RANDOM_STARTS: usize = 20;

/// Most iterations from each start.
const NMDS_ITERATIONS: usize = 2_000;

/// A start has converged when an iteration lowers its stress by less than
/// this share of it (monoMDS stops at the same ratio, `sratmax = 0.999999`).
const NMDS_CONVERGED: f64 = 1e-6;

/// A stress below this is taken as zero, a perfect layout: its start stops
/// there, and so do the starts, as none can do better (monoMDS's `smin`).
const NMDS_ZERO_STRESS: f64 = 1e-4;

/// Iterations a random start is given before it can be given up as unable
/// to beat the best layout so far.
const NMDS_SETTLING: usize = 100;

/// The seed of the random starts, fixed, so that the layout depends on the
/// distances alone.
const NMDS_SEED: u64 = 1964;

/// Non-metric multidimensional scaling (Kruskal 1964) in `dimensions`
/// dimensions: a layout of the samples whose distances follow the order of
/// the given distances as closely as possible, whatever their size. Each
/// layout is improved by the SMACOF method (de Leeuw 1977) with monotone
/// regression until its stress no longer falls; equal distances are kept
/// equal (Kruskal's secondary approach to ties). As vegan's `metaMDS`, it
/// starts from the PCoA layout and from [`NMDS_RANDOM_STARTS`] random
/// layouts (drawn from a fixed seed, so the result is the same every time),
/// and keeps the layout of lowest stress, since one descent can stop in a
/// local minimum. To save time, a random start is given up once it is
/// settling above the best stress so far, and the starts end at a stress
/// that counts as zero. The axes are rotated to the principal axes of the
/// layout, the first spreading the samples most, each with its largest
/// coordinate positive.
///
/// `None` for fewer than three samples or if all distances are zero.
pub fn nmds(distances: &DistanceMatrix, dimensions: usize) -> Option<Nmds> {
    nmds_with_starts(distances, dimensions, NMDS_RANDOM_STARTS)
}

/// [`nmds`] with `random_starts` random starts besides the PCoA layout
/// (none: the PCoA layout alone).
pub fn nmds_with_starts(
    distances: &DistanceMatrix,
    dimensions: usize,
    random_starts: usize,
) -> Option<Nmds> {
    match NmdsRun::with_starts(dimensions, random_starts)
        .advance(distances, &mut |_, _| Control::Continue)
    {
        Step::Done(result) => result,
        Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
    }
}

/// [`nmds`], carried out an iteration at a time, so that whatever runs it
/// can show its progress, attend to other things in between, or give up.
/// The layout does not depend on where it pauses.
#[derive(Debug, Clone)]
pub struct NmdsRun {
    dimensions: usize,
    random_starts: usize,
    /// Everything kept between iterations, from the first piece of work.
    state: Option<NmdsState>,
}

#[derive(Debug, Clone)]
struct NmdsState {
    /// What every start shares.
    shared: NmdsShared,
    /// The PCoA layout, until the first start takes it.
    pcoa: Option<Vec<f64>>,
    /// Draws the random starts, in order of the starts.
    rng: StampRng,
    /// How many starts have been settled, in order: their stopping point
    /// worked out as if they had been run one after another.
    settled: usize,
    /// The next start to begin.
    begun: usize,
    /// The starts begun and not yet settled, in order, the first being
    /// start `settled`.
    under_way: Vec<NmdsStart>,
    /// The layout of lowest stress among the settled starts, and its
    /// stress.
    best: Option<(Vec<f64>, f64)>,
}

/// What the starts of an NMDS share.
#[derive(Debug, Clone)]
struct NmdsShared {
    n: usize,
    dims: usize,
    /// Where each pair's samples start in the layout, in the order of
    /// their given distance, in four bytes each, as the pairs are visited
    /// many times.
    pairs: Vec<[u32; 2]>,
    /// Blocks of pairs of equal given distance, each given by where it
    /// ends.
    block_ends: Vec<usize>,
    /// The sum of squares the disparities are scaled to.
    target: f64,
}

/// Why a start stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NmdsStop {
    /// For a reason of its own: its stress no longer falls, is zero, or
    /// it has taken the most iterations.
    Finished,
    /// Given up as unable to beat a stress already reached by an earlier
    /// start.
    Hopeless,
}

/// One start of an NMDS: a descent from its starting layout.
#[derive(Debug, Clone)]
struct NmdsStart {
    /// The layout it started from, kept in case it has to be taken again
    /// to an earlier iteration.
    initial: Vec<f64>,
    /// The layout, one sample after another.
    layout: Vec<f64>,
    /// Working space, while it runs.
    work: Option<NmdsWork>,
    /// Its stress at each iteration so far.
    stresses: Vec<f64>,
    stopped: Option<NmdsStop>,
}

#[derive(Debug, Clone)]
struct NmdsWork {
    /// The layout distances in pair order.
    d: Vec<f64>,
    /// The pools of the monotone regression, kept between iterations to
    /// save allocating them.
    pools: Vec<Pool>,
    moved: Vec<f64>,
    weights: Vec<f64>,
}

/// Whether a start whose stress has gone from `previous` to `current` at
/// `iteration` should be given up, `lowest` being the lowest stress
/// reached by the starts before it: when it is above that and its last
/// fall in stress, kept up for every iteration it has left, would not take
/// it below, as the falls only slow down as a start settles.
fn nmds_hopeless(iteration: usize, previous: f64, current: f64, lowest: Option<f64>) -> bool {
    lowest.is_some_and(|lowest| {
        iteration >= NMDS_SETTLING
            && (previous - current) * ((NMDS_ITERATIONS - iteration) as f64) < current - lowest
    })
}

impl NmdsStart {
    fn new(shared: &NmdsShared, initial: Vec<f64>) -> NmdsStart {
        NmdsStart {
            layout: initial.clone(),
            initial,
            work: Some(NmdsWork {
                d: vec![0.0; shared.pairs.len()],
                pools: vec![
                    Pool {
                        sum: 0.0,
                        weight: 0.0,
                        end: 0,
                    };
                    shared.block_ends.len()
                ],
                moved: vec![0.0; shared.n * shared.dims],
                weights: vec![0.0; shared.n],
            }),
            stresses: Vec::new(),
            stopped: None,
        }
    }

    /// The iteration it is at.
    fn iteration(&self) -> usize {
        self.stresses.len()
    }

    /// Up to `iterations` more iterations, stopping early if it finishes
    /// or is hopeless against `lowest`, a stress that some earlier start
    /// reaches. It can be given up later than if it had been run after
    /// all the starts before it, against the lowest of their stresses,
    /// but not sooner, since the lowest of them is no higher than any one.
    fn run(&mut self, shared: &NmdsShared, lowest: Option<f64>, iterations: usize) {
        for _ in 0..iterations {
            if self.stopped.is_some() {
                break;
            }
            self.iterate(shared, lowest);
        }
        if self.stopped.is_some() {
            self.work = None;
        }
    }

    /// One iteration: the stress of the layout, and unless the start stops
    /// there, the next layout.
    fn iterate(&mut self, shared: &NmdsShared, lowest: Option<f64>) {
        let NmdsShared {
            n,
            dims,
            pairs,
            block_ends,
            target,
        } = shared;
        let (n, dims) = (*n, *dims);
        let Some(NmdsWork {
            d,
            pools,
            moved,
            weights,
        }) = self.work.as_mut()
        else {
            return;
        };
        let layout = &mut self.layout;
        let iteration = self.stresses.len();
        let previous = self.stresses.last().copied().unwrap_or(f64::INFINITY);
        // Distances in the layout, and the sum of their squares; the
        // passes over the pairs are compiled separately for two
        // dimensions, the usual case, to save the loops over the axes.
        let total = if dims == 2 {
            layout_distances(layout, pairs, d, 2)
        } else {
            layout_distances(layout, pairs, d, dims)
        };
        let pool_count = monotone_fit(d, block_ends, pools);
        let pools = &pools[..pool_count];
        // Kruskal's stress against the fit (the disparities), the sum of
        // squares of the disparities and, for the Guttman transform below,
        // X <- B X / n with B[i][j] = -f/d for i != j (zero where d is
        // zero) and each row of B summing to zero: row i of B X is the sum
        // over j of (f/d)(X_i - X_j). Taken pair by pair, without forming
        // B, and before the disparities are scaled.
        let (raw, sum_sq) = if dims == 2 {
            guttman_sums(layout, pairs, d, pools, moved, weights, 2)
        } else {
            guttman_sums(layout, pairs, d, pools, moved, weights, dims)
        };
        let current = if total > 0.0 {
            (raw / total).sqrt()
        } else {
            0.0
        };
        self.stresses.push(current);
        // Disparities are scaled to a fixed total below, so the layout
        // cannot shrink to nothing; that needs some.
        if iteration == NMDS_ITERATIONS
            || current < NMDS_ZERO_STRESS
            || previous - current < NMDS_CONVERGED * previous
            || sum_sq <= 0.0
        {
            self.stopped = Some(NmdsStop::Finished);
            return;
        }
        if nmds_hopeless(iteration, previous, current, lowest) {
            self.stopped = Some(NmdsStop::Hopeless);
            return;
        }
        let scale = (target / sum_sq).sqrt() / n as f64;
        for ((point, shift), weight) in layout
            .chunks_exact_mut(dims)
            .zip(moved.chunks_exact(dims))
            .zip(weights.iter())
        {
            for (x, m) in point.iter_mut().zip(shift) {
                *x = scale * (weight * *x + m);
            }
        }
    }

    /// Where the start stops when run after the starts before it, whose
    /// lowest stress is `lowest`: the iteration, and its stress. It has
    /// stopped by then, at that iteration or a later one.
    fn settle(&self, lowest: Option<f64>) -> (usize, f64) {
        let last = self.stresses.len() - 1;
        for (iteration, &current) in self.stresses.iter().enumerate() {
            let previous = match iteration {
                0 => f64::INFINITY,
                _ => self.stresses[iteration - 1],
            };
            if (iteration == last && self.stopped == Some(NmdsStop::Finished))
                || nmds_hopeless(iteration, previous, current, lowest)
            {
                return (iteration, current);
            }
        }
        // Given up against a stress no lower than `lowest`, so hopeless
        // against `lowest` too, at the latest where it stopped.
        unreachable!("a start stops where it settles or later");
    }

    /// The layout at `iteration`, which is no later than where it stopped.
    fn layout_at(&self, shared: &NmdsShared, iteration: usize) -> Vec<f64> {
        if iteration + 1 == self.stresses.len() {
            return self.layout.clone();
        }
        let mut again = NmdsStart::new(shared, self.initial.clone());
        while again.iteration() < iteration {
            again.iterate(shared, None);
        }
        again.layout
    }
}

impl NmdsRun {
    /// An NMDS with the usual [`NMDS_RANDOM_STARTS`].
    pub fn new(dimensions: usize) -> NmdsRun {
        NmdsRun::with_starts(dimensions, NMDS_RANDOM_STARTS)
    }

    /// An NMDS with `random_starts` random starts besides the PCoA layout.
    pub fn with_starts(dimensions: usize, random_starts: usize) -> NmdsRun {
        NmdsRun {
            dimensions,
            random_starts,
            state: None,
        }
    }

    /// The most iterations from each start.
    pub fn iterations_per_start() -> usize {
        NMDS_ITERATIONS
    }

    /// The most pieces of work there can be: the iterations of every
    /// start (each start usually stops much sooner, once its stress no
    /// longer falls, and the starts stop at a perfect layout).
    pub fn steps(&self) -> usize {
        (self.random_starts + 1) * NMDS_ITERATIONS
    }
}

impl NmdsRun {
    /// Carry the layout further, from `distances`, which must be the same
    /// on every call. `pace` is asked between pieces of work, with the
    /// number of steps done (the iterations each start could have taken,
    /// for the starts before, and the iterations of this one) and the most
    /// there can be ([`NmdsRun::steps`]); before the first, the starting
    /// layout is found by PCoA in one piece. The result is `None` for fewer
    /// than three samples or if all distances are zero.
    ///
    /// The starts are shared among the threads of the current pool, as
    /// many at a time as there are threads. A start can be given up only
    /// against the starts before it, which may not have finished, so each
    /// start runs until it finishes or is hopeless against the starts
    /// before it that have; then, in order, each is settled at the point
    /// where it would have stopped had the starts been run one after
    /// another. The layout is the same whatever the number of threads.
    pub fn advance(&mut self, distances: &DistanceMatrix, pace: Pace<'_>) -> Step<Option<Nmds>> {
        let dims = self.dimensions;
        let steps = self.steps();
        if self.state.is_none() {
            match pace(0, steps) {
                Control::Continue => {}
                Control::Pause => return Step::Paused,
                Control::Cancel => return Step::Cancelled,
            }
            match nmds_start(distances, dims) {
                Some(state) => self.state = Some(state),
                None => return Step::Done(None),
            }
        }
        let Some(state) = self.state.as_mut() else {
            return Step::Done(None);
        };
        let threads = current_threads().max(1);
        // Iterations of each start between asking `pace`: about two million
        // pairs' worth, so that a pause or cancel is noticed soon.
        let iterations = (2_000_000 / state.shared.pairs.len().max(1)).max(1);
        loop {
            // Settle the starts that have stopped, in order.
            while state
                .under_way
                .first()
                .is_some_and(|start| start.stopped.is_some())
            {
                let start = state.under_way.remove(0);
                let lowest = state.best.as_ref().map(|(_, stress)| *stress);
                let (iteration, stress) = start.settle(lowest);
                // The first start of lowest stress is kept.
                if lowest.is_none_or(|lowest| stress < lowest) {
                    state.best = Some((start.layout_at(&state.shared, iteration), stress));
                }
                state.settled += 1;
                let lowest = state
                    .best
                    .as_ref()
                    .map_or(f64::INFINITY, |(_, stress)| *stress);
                if state.settled > self.random_starts || lowest < NMDS_ZERO_STRESS {
                    let Some((layout, stress)) = state.best.take() else {
                        unreachable!("a start has just been settled");
                    };
                    let positions = layout.chunks_exact(dims).map(<[f64]>::to_vec).collect();
                    pace(steps, steps);
                    return Step::Done(Some(Nmds {
                        positions: principal_axes(positions, dims),
                        stress,
                    }));
                }
            }
            // Begin starts while threads are free.
            while state.begun <= self.random_starts
                && state
                    .under_way
                    .iter()
                    .filter(|start| start.stopped.is_none())
                    .count()
                    < threads
            {
                let initial = match state.pcoa.take() {
                    Some(layout) => layout,
                    // Every coordinate uniform between -1 and 1, as
                    // monoMDS's random starts; their scale is set by the
                    // first iteration.
                    None => (0..state.shared.n * dims)
                        .map(|_| 2.0 * state.rng.random::<f64>() - 1.0)
                        .collect(),
                };
                state.under_way.push(NmdsStart::new(&state.shared, initial));
                state.begun += 1;
            }
            let done = state.settled * NMDS_ITERATIONS
                + state.under_way.first().map_or(0, NmdsStart::iteration);
            match pace(done, steps) {
                Control::Continue => {}
                Control::Pause => return Step::Paused,
                Control::Cancel => return Step::Cancelled,
            }
            let lowest = state.best.as_ref().map(|(_, stress)| *stress);
            let shared = &state.shared;
            let running: Vec<&mut NmdsStart> = state
                .under_way
                .iter_mut()
                .filter(|start| start.stopped.is_none())
                .collect();
            for_each_mut(running, |start| start.run(shared, lowest, iterations));
        }
    }
}

/// The first start of an NMDS layout: the PCoA layout, and the pairs of
/// samples in order of their given distance.
fn nmds_start(distances: &DistanceMatrix, dimensions: usize) -> Option<NmdsState> {
    let n = distances.size();
    if n < 3 || dimensions == 0 {
        return None;
    }
    let start = pcoa_leading(distances, dimensions)?;
    let positions: Vec<Vec<f64>> = start
        .positions
        .iter()
        .enumerate()
        .map(|(i, row)| {
            (0..dimensions)
                .map(|k| match row.get(k) {
                    Some(value) => *value,
                    // A deterministic nudge where the PCoA has no axis.
                    None => 1e-3 * (((i * 7919 + k * 104_729) % 97) as f64 / 97.0 - 0.5),
                })
                .collect()
        })
        .collect();

    // Pairs of samples in order of their given distance, in blocks of
    // equal distances (each block given by where it ends).
    let mut pairs: Vec<(usize, usize)> = (0..n)
        .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
        .collect();
    pairs.sort_by(|a, b| distances.get(a.0, a.1).total_cmp(&distances.get(b.0, b.1)));
    let mut block_ends: Vec<usize> = Vec::new();
    for k in 1..=pairs.len() {
        let same = k < pairs.len()
            && distances.get(pairs[k].0, pairs[k].1)
                == distances.get(pairs[k - 1].0, pairs[k - 1].1);
        if !same {
            block_ends.push(k);
        }
    }
    let pairs: Vec<[u32; 2]> = pairs
        .iter()
        .map(|&(i, j)| [(i * dimensions) as u32, (j * dimensions) as u32])
        .collect();
    Some(NmdsState {
        shared: NmdsShared {
            n,
            dims: dimensions,
            pairs,
            block_ends,
            target: (n * (n - 1) / 2) as f64,
        },
        pcoa: Some(positions.iter().flatten().copied().collect()),
        rng: super::rng_from_seed(NMDS_SEED),
        settled: 0,
        begun: 0,
        under_way: Vec::new(),
        best: None,
    })
}
/// The distances between the pairs of samples of a layout (`dims`
/// coordinates per sample; `pairs` holds where each pair's samples start),
/// into `d`, returning the sum of their squares.
#[inline(always)]
fn layout_distances(layout: &[f64], pairs: &[[u32; 2]], d: &mut [f64], dims: usize) -> f64 {
    let mut total = 0.0;
    for (out, &[i, j]) in d.iter_mut().zip(pairs) {
        let (a, b) = (&layout[i as usize..][..dims], &layout[j as usize..][..dims]);
        let mut squares = 0.0;
        for c in 0..dims {
            squares += (a[c] - b[c]) * (a[c] - b[c]);
        }
        let distance = f64::sqrt(squares);
        *out = distance;
        total += distance * distance;
    }
    total
}

/// Kruskal's raw stress of layout distances `d` against their monotone fit
/// (the disparities, from `pools`) and the sum of squares of the
/// disparities; and, for the Guttman transform X <- B X / n, with B[i][j] =
/// -f/d for i != j (zero where d is zero) and each row of B summing to
/// zero, so that row i of B X is the sum over j of (f/d)(X_i - X_j): the
/// sums of f/d for each sample (`weights`) and of -(f/d) X_j (`moved`).
/// Taken pair by pair, without forming B, and before the disparities are
/// scaled.
#[inline(always)]
fn guttman_sums(
    layout: &[f64],
    pairs: &[[u32; 2]],
    d: &[f64],
    pools: &[Pool],
    moved: &mut [f64],
    weights: &mut [f64],
    dims: usize,
) -> (f64, f64) {
    let (mut raw, mut sum_sq) = (0.0, 0.0);
    moved.fill(0.0);
    weights.fill(0.0);
    let mut begin = 0;
    for pool in pools {
        let f = pool.mean();
        for (&dk, &[i, j]) in d[begin..pool.end].iter().zip(&pairs[begin..pool.end]) {
            raw += (dk - f) * (dk - f);
            sum_sq += f * f;
            if dk > 0.0 {
                let w = f / dk;
                let (i, j) = (i as usize, j as usize);
                weights[i / dims] += w;
                weights[j / dims] += w;
                for c in 0..dims {
                    moved[i + c] -= w * layout[j + c];
                    moved[j + c] -= w * layout[i + c];
                }
            }
        }
        begin = pool.end;
    }
    (raw, sum_sq)
}

/// A pool of the monotone regression: blocks of pairs fitted by one value,
/// their mean.
#[derive(Debug, Clone, Copy)]
struct Pool {
    /// The sum of the layout distances of its pairs.
    sum: f64,
    /// The number of its pairs.
    weight: f64,
    /// Where its last block ends.
    end: usize,
}

impl Pool {
    fn mean(&self) -> f64 {
        self.sum / self.weight
    }
}

/// The monotone (non-decreasing) fit to the layout distances `d`, in pair
/// order, as pools of adjacent blocks of equal given distances, by pooling
/// adjacent violators. Writes the pools to the start of `pools` (as long
/// as there are blocks) and returns how many there are.
///
/// Written for speed, as it runs on every pair at every iteration: pools
/// are kept as sums and compared without dividing, the last pool is kept
/// apart in registers, and whether a block starts a new pool or joins the
/// last is worked out by arithmetic rather than a branch, which the
/// processor could not predict.
fn monotone_fit(d: &[f64], block_ends: &[usize], pools: &mut [Pool]) -> usize {
    debug_assert!(pools.len() >= block_ends.len());
    let Some(&first_end) = block_ends.first() else {
        return 0;
    };
    let block = |begin: usize, end: usize| -> (f64, f64) {
        if end - begin == 1 {
            (d[begin], 1.0)
        } else {
            (d[begin..end].iter().sum::<f64>(), (end - begin) as f64)
        }
    };
    // The last pool, and how many come before it.
    let (mut sum, mut weight) = block(0, first_end);
    let mut end = first_end;
    let mut before = 0;
    for &next_end in &block_ends[1..] {
        let (block_sum, block_weight) = block(end, next_end);
        // In order (the last pool's mean at most the block's): the block
        // starts a new pool; otherwise it joins the last one.
        let in_order = sum * block_weight <= block_sum * weight;
        pools[before] = Pool { sum, weight, end };
        before += usize::from(in_order);
        let joins = f64::from(u8::from(!in_order));
        sum = block_sum + joins * sum;
        weight = block_weight + joins * weight;
        end = next_end;
        // The last pool may now have to join those before it.
        while before > 0 {
            let previous = &pools[before - 1];
            if previous.sum * weight <= sum * previous.weight {
                break;
            }
            sum += previous.sum;
            weight += previous.weight;
            before -= 1;
        }
    }
    pools[before] = Pool { sum, weight, end };
    before + 1
}

/// A layout centred and rotated to its principal axes, largest spread
/// first, each with its largest coordinate positive.
fn principal_axes(positions: Vec<Vec<f64>>, dimensions: usize) -> Vec<Vec<f64>> {
    let n = positions.len() as f64;
    let means: Vec<f64> = (0..dimensions)
        .map(|k| positions.iter().map(|p| p[k]).sum::<f64>() / n)
        .collect();
    let centred: Vec<Vec<f64>> = positions
        .iter()
        .map(|p| p.iter().zip(&means).map(|(v, m)| v - m).collect())
        .collect();
    let covariance: Vec<Vec<f64>> = (0..dimensions)
        .map(|a| {
            (0..dimensions)
                .map(|b| centred.iter().map(|p| p[a] * p[b]).sum::<f64>())
                .collect()
        })
        .collect();
    let (values, vectors) = symmetric_eigen(covariance);
    let mut order: Vec<usize> = (0..dimensions).collect();
    order.sort_by(|&a, &b| values[b].total_cmp(&values[a]));
    let mut rotated = vec![Vec::with_capacity(dimensions); centred.len()];
    for &k in &order {
        let column: Vec<f64> = centred
            .iter()
            .map(|p| (0..dimensions).map(|a| p[a] * vectors[a][k]).sum())
            .collect();
        let extreme = column
            .iter()
            .copied()
            .fold(0.0f64, |a, b| if b.abs() > a.abs() { b } else { a });
        let sign = if extreme < 0.0 { -1.0 } else { 1.0 };
        for (row, value) in rotated.iter_mut().zip(column) {
            row.push(sign * value);
        }
    }
    rotated
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A sample of a single feature has a diversity of 0, not -0 (which
    /// was written "-0"), and no index is below zero.
    #[test]
    fn single_feature_diversity_is_zero() {
        for abundances in [&[5.0][..], &[0.0, 0.3, 0.0], &[7.0, 0.0]] {
            for metric in [AlphaMetric::Shannon, AlphaMetric::Simpson] {
                let value = metric.value(abundances);
                assert!(
                    value == 0.0 && value.is_sign_positive(),
                    "{metric:?}: {value}"
                );
            }
        }
        for abundances in [&[1.0, 1e-17][..], &[0.1, 0.2, 0.7], &[3.0, 1e-300]] {
            assert!(AlphaMetric::Simpson.value(abundances) >= 0.0);
        }
    }

    /// Seven samples of five features; reference values below are from
    /// scikit-bio 0.7.4 on the same table.
    pub(crate) fn table() -> Vec<Vec<f64>> {
        vec![
            vec![10.0, 20.0, 0.0, 5.0, 1.0],
            vec![12.0, 18.0, 2.0, 4.0, 0.0],
            vec![9.0, 25.0, 1.0, 6.0, 2.0],
            vec![30.0, 5.0, 10.0, 0.0, 3.0],
            vec![28.0, 7.0, 12.0, 1.0, 1.0],
            vec![35.0, 4.0, 9.0, 0.0, 6.0],
            vec![20.0, 10.0, 5.0, 3.0, 2.0],
        ]
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-10 * expected.abs().max(1.0),
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn alpha_diversity_matches_scikit_bio() {
        let expected = [
            (AlphaMetric::Observed, [4.0, 4.0, 5.0, 4.0, 5.0, 4.0, 5.0]),
            (
                AlphaMetric::Shannon,
                [
                    1.0560832172563661,
                    1.1174899594231538,
                    1.1476241158279994,
                    1.0294343690749754,
                    1.101167703707588,
                    1.0166148316012495,
                    1.2971340243560612,
                ],
            ),
            (
                AlphaMetric::Simpson,
                [
                    0.5941358024691357,
                    0.6234567901234568,
                    0.5959978366684694,
                    0.5512152777777778,
                    0.592253227821741,
                    0.5342935528120714,
                    0.6637500000000001,
                ],
            ),
            (AlphaMetric::Chao1, [4.0, 4.0, 5.0, 4.0, 6.0, 4.0, 5.0]),
        ];
        for (metric, values) in expected {
            for (sample, value) in table().iter().zip(values) {
                close(metric.value(sample), value);
            }
        }
        // Proportions give the same answers, except to Chao1.
        let proportions: Vec<f64> = table()[0].iter().map(|c| c / 36.0).collect();
        close(AlphaMetric::Shannon.value(&proportions), 1.0560832172563661);
        assert!(AlphaMetric::Chao1.value(&proportions).is_nan());
        assert!(AlphaMetric::Chao1.needs_counts() && !AlphaMetric::Shannon.needs_counts());
        assert_eq!(AlphaMetric::Simpson.value(&[0.0, 0.0]), 0.0);
        assert_eq!(AlphaMetric::Shannon.value(&[7.0]), 0.0);
    }

    #[test]
    fn distances_match_scikit_bio() {
        let expected = [
            (
                Distance::BrayCurtis,
                [
                    0.0,
                    0.1111111111111111,
                    0.06847545219638243,
                    0.5902777777777779,
                    0.5385487528344672,
                    0.6203703703703703,
                    0.3694444444444444,
                ],
            ),
            (Distance::Jaccard, [0.0, 0.4, 0.2, 0.4, 0.2, 0.4, 0.2]),
            // Sørensen is J / (2 - J) of the Jaccard distances J above
            // (SciPy's `pdist(x > 0, "dice")`): 0.4 gives a quarter and
            // 0.2 a ninth.
            (
                Distance::Sorensen,
                [0.0, 0.25, 1.0 / 9.0, 0.25, 1.0 / 9.0, 0.25, 1.0 / 9.0],
            ),
            (
                Distance::Aitchison,
                [
                    0.0,
                    0.5305317063085867,
                    0.8184689169104635,
                    2.851715715241645,
                    3.0060182938056013,
                    3.1684003133665875,
                    1.6635774589938441,
                ],
            ),
            // SciPy 1.17 `scipy.spatial.distance.pdist(p, "euclidean")` of
            // the proportions p, which scikit-bio 0.7.4's
            // `beta_diversity("euclidean", p)` matches.
            (
                Distance::Euclidean,
                [
                    0.0,
                    0.10393492741038726,
                    0.07904928717555415,
                    0.6230680015599431,
                    0.5749937151223583,
                    0.650392938105035,
                    0.4036675994728801,
                ],
            ),
        ];
        for (metric, row) in expected {
            let matrix = distances(&table(), metric);
            assert_eq!(matrix.size(), 7);
            for (j, value) in row.into_iter().enumerate() {
                close(matrix.get(0, j), value);
                close(matrix.get(j, 0), value);
            }
        }
        // Samples with nothing in them are no distance from each other.
        for metric in [Distance::Jaccard, Distance::Sorensen] {
            let empty = distances(&[vec![0.0, 0.0], vec![0.0, 0.0]], metric);
            assert_eq!(empty.get(0, 1), 0.0);
            // Nothing in common: as far apart as can be. The same
            // features, whatever their abundances: no distance.
            let apart = distances(&[vec![3.0, 0.0], vec![0.0, 8.0]], metric);
            assert_eq!(apart.get(0, 1), 1.0);
            let same = distances(&[vec![3.0, 1.0], vec![40.0, 8.0]], metric);
            assert_eq!(same.get(0, 1), 0.0);
        }
        // Three features, one shared and one each of their own: two of
        // the three are in only one sample (Jaccard), and two of the four
        // counted sample by sample (Sørensen).
        let pair = [vec![5.0, 2.0, 0.0], vec![1.0, 0.0, 7.0]];
        close(distances(&pair, Distance::Jaccard).get(0, 1), 2.0 / 3.0);
        close(distances(&pair, Distance::Sorensen).get(0, 1), 0.5);
        // A centred log-ratio sums to zero.
        let clr = centred_log_ratio(&[4.0, 0.0, 1.0]);
        assert!(clr.iter().sum::<f64>().abs() < 1e-12);
    }

    /// A PCoA of Euclidean distances between proportions is a PCA of the
    /// proportions: the same share of variation on each axis and the same
    /// positions, up to the sign of each axis.
    #[test]
    fn euclidean_pcoa_is_a_pca_of_the_proportions() {
        let proportions: Vec<Vec<f64>> = table().iter().map(|s| as_proportions(s, 0.0)).collect();
        let pca = crate::stats::pca::pca(&proportions).unwrap();
        let pcoa = pcoa(&distances(&table(), Distance::Euclidean)).unwrap();
        for axis in 0..3 {
            assert!(
                (pca.variance_fractions[axis] - pcoa.variance_fractions[axis]).abs() < 1e-9,
                "axis {axis}"
            );
            let sign = (pca.positions[0][axis] * pcoa.positions[0][axis]).signum();
            for (a, b) in pca.positions.iter().zip(&pcoa.positions) {
                assert!((a[axis] - sign * b[axis]).abs() < 1e-9, "axis {axis}");
            }
        }
    }

    #[test]
    fn pcoa_matches_scikit_bio() {
        let ordination = pcoa(&distances(&table(), Distance::BrayCurtis)).unwrap();
        let fractions = [
            0.9577343245481587,
            0.033423021927304904,
            0.006245088344442225,
            0.0025975651800942295,
        ];
        for (actual, expected) in ordination.variance_fractions.iter().zip(fractions) {
            assert!(
                (actual - expected).abs() < 1e-9,
                "{actual} against {expected}"
            );
        }
        // Axes are defined up to their sign.
        let first = [
            0.3092992420730119,
            0.015047888722263964,
            0.009533545339388742,
        ];
        let fourth = [
            0.2789370273243144,
            0.014938517401571845,
            0.030202966806821968,
        ];
        for axis in 0..3 {
            assert!((ordination.positions[0][axis].abs() - first[axis]).abs() < 1e-9);
            assert!((ordination.positions[3][axis].abs() - fourth[axis]).abs() < 1e-9);
        }
        // Euclidean distances are reproduced exactly by all the axes.
        let aitchison = distances(&table(), Distance::Aitchison);
        let full = pcoa(&aitchison).unwrap();
        let rebuilt = |i: usize, j: usize| {
            full.positions[i]
                .iter()
                .zip(&full.positions[j])
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f64>()
                .sqrt()
        };
        assert!((rebuilt(0, 5) - aitchison.get(0, 5)).abs() < 1e-9);
        assert!((full.variance_fractions.iter().sum::<f64>() - 1.0).abs() < 1e-12);

        assert!(pcoa(&DistanceMatrix::from_fn(1, |_, _| 0.0)).is_none());
        assert!(pcoa(&DistanceMatrix::from_fn(3, |_, _| 0.0)).is_none());
    }

    #[test]
    fn subsampling_draws_the_depth_asked_for() {
        use crate::stats::rng_from_seed;
        let counts = [500, 300, 150, 40, 9, 1, 0];
        let mut rng = rng_from_seed(4);
        for depth in [0, 1, 10, 499, 500, 501, 990, 1000, 5000] {
            let drawn = subsample(&counts, depth, &mut rng);
            assert_eq!(drawn.iter().sum::<u64>(), depth.min(1000));
            assert!(drawn.iter().zip(&counts).all(|(d, c)| d <= c));
        }
        // Repeatable for a seed, and on average in proportion.
        let once = subsample(&counts, 100, &mut rng_from_seed(9));
        assert_eq!(once, subsample(&counts, 100, &mut rng_from_seed(9)));
        let mut rng = rng_from_seed(2);
        let mean_of_first: f64 = (0..400)
            .map(|_| subsample(&counts, 100, &mut rng)[0] as f64)
            .sum::<f64>()
            / 400.0;
        assert!((mean_of_first - 50.0).abs() < 1.0, "{mean_of_first}");
    }

    /// Single hypergeometric draws, from few items to ten million, have the
    /// distribution's mean and variance, and where the values are few,
    /// its probabilities (a chi-square test of goodness of fit).
    #[test]
    fn hypergeometric_draws_follow_the_distribution() {
        use crate::stats::dist::{chi2_sf, ln_hypergeometric_pmf};
        use crate::stats::rng_from_seed;
        const DRAWS: usize = 20_000;
        // (marked, total, draws)
        let cases: [(u64, u64, u64); 8] = [
            (40, 100, 57),
            (5, 15, 6),
            (3, 10_000_000, 4_000_000),
            (5_000, 10_000_000, 5_000_000),
            (5_000_000, 10_000_000, 5_000_000),
            (9_000_000, 10_000_000, 9_999_000),
            (700, 1_000, 999),
            (1, 2, 1),
        ];
        let mut rng = rng_from_seed(11);
        for (marked, total, draws) in cases {
            let values: Vec<u64> = (0..DRAWS)
                .map(|_| hypergeometric(marked, total, draws, &mut rng))
                .collect();
            let low = draws.saturating_sub(total - marked);
            assert!(values.iter().all(|&v| v >= low && v <= draws.min(marked)));
            let share = marked as f64 / total as f64;
            let mean = draws as f64 * share;
            let variance =
                draws as f64 * share * (1.0 - share) * (total - draws) as f64 / (total - 1) as f64;
            let n = DRAWS as f64;
            let found_mean = values.iter().map(|&v| v as f64).sum::<f64>() / n;
            let found_variance = values
                .iter()
                .map(|&v| (v as f64 - found_mean).powi(2))
                .sum::<f64>()
                / (n - 1.0);
            let case = format!("{marked} of {total}, {draws} drawn");
            assert!(
                (found_mean - mean).abs() <= 5.0 * (variance / n).sqrt(),
                "{case}: mean {found_mean}, expected {mean}"
            );
            // The variance of a sample variance is about 2 s^4 / n for a
            // distribution near the normal; five standard errors, or a
            // little more for the skewed ones with a small mean.
            assert!(
                (found_variance - variance).abs() <= 0.1 * variance,
                "{case}: variance {found_variance}, expected {variance}"
            );
            if total <= 1_000 {
                // Values expected fewer than five times are pooled.
                let mut observed = std::collections::BTreeMap::new();
                for &v in &values {
                    *observed.entry(v).or_insert(0.0) += 1.0;
                }
                let (mut statistic, mut cells) = (0.0, 0);
                let (mut pooled_expected, mut pooled_observed) = (0.0, 0.0);
                for x in low..=draws.min(marked) {
                    let expected = n * ln_hypergeometric_pmf(x, marked, total, draws).exp();
                    let found = observed.get(&x).copied().unwrap_or(0.0);
                    if expected < 5.0 {
                        pooled_expected += expected;
                        pooled_observed += found;
                    } else {
                        statistic += (found - expected).powi(2) / expected;
                        cells += 1;
                    }
                }
                if pooled_expected > 0.0 {
                    statistic += (pooled_observed - pooled_expected).powi(2) / pooled_expected;
                    cells += 1;
                }
                let p = chi2_sf(statistic, (cells - 1) as f64);
                assert!(
                    p > 1e-4,
                    "{case}: chi-square {statistic} on {cells} cells, p = {p}"
                );
            }
        }
    }

    /// Rarefying takes a random number per feature, not per sequence, so a
    /// sample of nine million sequences in 5,000 features is rarefied in
    /// one or two milliseconds (selection sampling, a random number per
    /// sequence, took 50 ms for each depth here).
    #[test]
    fn rarefying_a_large_sample_is_quick() {
        use crate::stats::rng_from_seed;
        // 5,000 features, from a few sequences to hundreds of thousands,
        // about 1e7 in all.
        let counts: Vec<u64> = (1..=5_000u64)
            .map(|i| 4_000_000 / (i * i) + (i * 7_919) % 1_000)
            .collect();
        let total: u64 = counts.iter().sum();
        let started = std::time::Instant::now();
        let mut rng = rng_from_seed(3);
        for depth in [10, total / 1000, total / 2, total - 1000] {
            let drawn = subsample(&counts, depth, &mut rng);
            assert_eq!(drawn.iter().sum::<u64>(), depth);
            assert!(drawn.iter().zip(&counts).all(|(d, c)| d <= c));
        }
        let seconds = started.elapsed().as_secs_f64();
        assert!(seconds < 0.5, "{seconds} s");
    }

    #[test]
    fn community_tables_follow_the_treatment_of_unclassified_features() {
        use crate::stats::rng_from_seed;
        use crate::{ProfileTree, Unclassified};
        let spf = "Phylum\tGenus\tS1\tS2\n\
            P1\ta\t50\t5\n\
            P1\tb\t30\t5\n\
            P1\tunclassified\t40\t0\n\
            P1\tunclassified P1\t60\t0\n\
            P2\tc\t20\t10\n";
        let tree = ProfileTree::read(spf).unwrap();
        let mut rng = rng_from_seed(1);
        let mut table = |unclassified, normalisation| {
            let profile = tree
                .profile(&["S1", "S2"], None, "Genus", unclassified)
                .unwrap();
            CommunityTable::new(&profile, normalisation, &mut rng).unwrap()
        };
        let proportions = Normalisation::Proportions;

        // Retained: features like any other. Pooled: one feature.
        let retained = table(Unclassified::Retain, proportions);
        assert_eq!(
            retained.abundances,
            [[50.0, 30.0, 40.0, 60.0, 20.0], [5.0, 5.0, 0.0, 0.0, 10.0]]
        );
        assert_eq!(retained.set_aside, [0.0, 0.0]);
        let pooled = table(Unclassified::Pool, proportions);
        assert_eq!(
            pooled.abundances,
            [[50.0, 30.0, 100.0, 20.0], [5.0, 5.0, 0.0, 10.0]]
        );
        assert_eq!(pooled.set_aside, [0.0, 0.0]);
        // Removed: gone. Used only for proportions: no feature, but still
        // part of the sample.
        let removed = table(Unclassified::Remove, proportions);
        assert_eq!(removed.abundances, [[50.0, 30.0, 20.0], [5.0, 5.0, 10.0]]);
        assert_eq!(removed.set_aside, [0.0, 0.0]);
        let set_aside = table(Unclassified::ProportionsOnly, proportions);
        assert_eq!(set_aside.abundances, removed.abundances);
        assert_eq!(set_aside.set_aside, [100.0, 0.0]);
        assert_eq!(set_aside.depth, None);

        // Bray-Curtis compares proportions of the whole sample. S1 is a
        // 0.25, b 0.15, c 0.1 with the unclassified half set aside, and
        // S2 is a 0.25, b 0.25, c 0.5: |differences| 0.5 over a sum of 1.5.
        let bray = |t: &CommunityTable| t.distances(Distance::BrayCurtis).get(0, 1);
        assert!((bray(&set_aside) - 0.5 / 1.5).abs() < 1e-12);
        // Removed, S1 is a 0.5, b 0.3, c 0.2: 0.6 over 2.
        assert!((bray(&removed) - 0.3).abs() < 1e-12);
        // Pooled, the unclassified half is a feature that S2 lacks: 1 over 2.
        assert!((bray(&pooled) - 0.5).abs() < 1e-12);
        // Retained, the two unclassified features differ as much together.
        assert!((bray(&retained) - 0.5).abs() < 1e-12);
        // Presence and log-ratios of the features do not depend on what is
        // set aside.
        for metric in [Distance::Jaccard, Distance::Sorensen, Distance::Aitchison] {
            assert_eq!(
                set_aside.distances(metric).get(0, 1),
                removed.distances(metric).get(0, 1)
            );
        }

        // The alpha diversity measures are of a whole sample: what is set
        // aside counts as one more category, as when pooled.
        assert_eq!(set_aside.alpha_abundances(0), [50.0, 30.0, 20.0, 100.0]);
        assert_eq!(set_aside.alpha_abundances(1), [5.0, 5.0, 10.0]);
        for metric in [
            AlphaMetric::Observed,
            AlphaMetric::Shannon,
            AlphaMetric::Simpson,
        ] {
            let of = |t: &CommunityTable| metric.value(&t.alpha_abundances(0));
            assert!((of(&set_aside) - of(&pooled)).abs() < 1e-12, "{metric:?}");
            assert!(of(&set_aside) > of(&removed), "{metric:?}");
        }

        // Rarefied to the 20 sequences of the smaller sample. Sequences
        // set aside are drawn like the others, so the three genera of the
        // larger sample hold what is left of its 20; removed, they are not
        // there to be drawn.
        let rarefied = table(Unclassified::ProportionsOnly, Normalisation::Rarefy);
        assert_eq!(rarefied.depth, Some(20));
        assert_eq!(rarefied.abundances[1], [5.0, 5.0, 10.0]);
        let first: f64 = rarefied.abundances[0].iter().sum();
        assert_eq!(first + rarefied.set_aside[0], 20.0);
        assert!(rarefied.set_aside[0] > 0.0);
        let rarefied = table(Unclassified::Remove, Normalisation::Rarefy);
        assert_eq!(rarefied.abundances[0].iter().sum::<f64>(), 20.0);
        assert_eq!(rarefied.set_aside, [0.0, 0.0]);

        let fractional = ProfileTree::read("F\tS1\tS2\nx\t1.5\t2\ny\t3\t4\n").unwrap();
        let profile = fractional
            .profile(&["S1", "S2"], None, "F", Unclassified::Retain)
            .unwrap();
        assert!(CommunityTable::new(&profile, Normalisation::Proportions, &mut rng).is_ok());
        assert_eq!(
            CommunityTable::new(&profile, Normalisation::Rarefy, &mut rng),
            Err(NEEDS_COUNTS)
        );

        // A sample without sequences cannot be rarefied: the others are
        // rarefied to the smallest of them, and it stays empty, as it is
        // in proportions, rather than taking them all down to nothing.
        let with_empty = ProfileTree::read("F\tS1\tS2\tS3\nx\t10\t0\t3\ny\t20\t0\t4\n").unwrap();
        let profile = with_empty
            .profile(&["S1", "S2", "S3"], None, "F", Unclassified::Retain)
            .unwrap();
        let rarefied = CommunityTable::new(&profile, Normalisation::Rarefy, &mut rng).unwrap();
        assert_eq!(rarefied.depth, Some(7));
        assert_eq!(rarefied.abundances[0].sum(), 7.0);
        assert_eq!(rarefied.abundances[1].sum(), 0.0);
        assert_eq!(rarefied.abundances[2], [3.0, 4.0]);
        assert_eq!(rarefied.empty_samples(), 1);
        let proportions =
            CommunityTable::new(&profile, Normalisation::Proportions, &mut rng).unwrap();
        assert_eq!(proportions.empty_samples(), 1);
        // With every sample empty there is nothing to draw.
        let all_empty = ProfileTree::read("F\tS1\tS2\nx\t0\t0\n").unwrap();
        let profile = all_empty
            .profile(&["S1", "S2"], None, "F", Unclassified::Retain)
            .unwrap();
        let rarefied = CommunityTable::new(&profile, Normalisation::Rarefy, &mut rng).unwrap();
        assert_eq!((rarefied.depth, rarefied.empty_samples()), (Some(0), 2));
    }

    fn euclidean(points: &[[f64; 2]]) -> DistanceMatrix {
        DistanceMatrix::from_fn(points.len(), |i, j| {
            let (a, b) = (points[i], points[j]);
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
        })
    }

    const POINTS: [[f64; 2]; 8] = [
        [0.0, 0.0],
        [3.0, 1.0],
        [1.0, 4.0],
        [5.0, 5.0],
        [2.0, 2.5],
        [6.0, 0.5],
        [4.0, 3.0],
        [0.5, 6.0],
    ];

    use crate::stats::pca::symmetric_eigen;

    fn pcoa_reference(distances: &DistanceMatrix) -> Option<Ordination> {
        let n = distances.size();
        if n < 2 {
            return None;
        }
        // Gower's centring of -d^2 / 2: subtract row and column means, add the
        // overall mean.
        let squared = |i: usize, j: usize| -0.5 * distances.get(i, j) * distances.get(i, j);
        let row_means: Vec<f64> = (0..n)
            .map(|i| (0..n).map(|j| squared(i, j)).sum::<f64>() / n as f64)
            .collect();
        let mean = row_means.iter().sum::<f64>() / n as f64;
        let centred: Vec<Vec<f64>> = (0..n)
            .map(|i| {
                (0..n)
                    .map(|j| squared(i, j) - row_means[i] - row_means[j] + mean)
                    .collect()
            })
            .collect();
        let (values, vectors) = symmetric_eigen(centred);

        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| values[b].total_cmp(&values[a]));
        let total: f64 = values.iter().map(|v| v.max(0.0)).sum();
        if total <= 0.0 {
            return None;
        }
        let tolerance = total * 1e-12;
        let kept: Vec<usize> = order
            .into_iter()
            .filter(|&k| values[k] > tolerance)
            .collect();
        let mut positions = vec![Vec::with_capacity(kept.len()); n];
        let mut variance_fractions = Vec::with_capacity(kept.len());
        for &k in &kept {
            let scale = values[k].sqrt();
            let column: Vec<f64> = (0..n).map(|i| vectors[i][k] * scale).collect();
            // The sign of an axis is arbitrary; fix it so results are stable.
            let extreme =
                column
                    .iter()
                    .copied()
                    .fold(0.0f64, |a, b| if b.abs() > a.abs() { b } else { a });
            let sign = if extreme < 0.0 { -1.0 } else { 1.0 };
            for (row, value) in positions.iter_mut().zip(column) {
                row.push(sign * value);
            }
            variance_fractions.push(values[k] / total);
        }
        Some(Ordination {
            positions,
            variance_fractions,
        })
    }

    fn nmds_reference(distances: &DistanceMatrix, dimensions: usize) -> Option<Nmds> {
        let n = distances.size();
        if n < 3 || dimensions == 0 {
            return None;
        }
        let start = pcoa_reference(distances)?;
        let mut positions: Vec<Vec<f64>> = start
            .positions
            .iter()
            .enumerate()
            .map(|(i, row)| {
                (0..dimensions)
                    .map(|k| match row.get(k) {
                        Some(value) => *value,
                        // A deterministic nudge where the PCoA has no axis.
                        None => 1e-3 * (((i * 7919 + k * 104_729) % 97) as f64 / 97.0 - 0.5),
                    })
                    .collect()
            })
            .collect();

        // Pairs of samples in order of their given distance, in blocks of
        // equal distances.
        let mut pairs: Vec<(usize, usize)> = (0..n)
            .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
            .collect();
        pairs.sort_by(|a, b| distances.get(a.0, a.1).total_cmp(&distances.get(b.0, b.1)));
        let mut blocks: Vec<std::ops::Range<usize>> = Vec::new();
        let mut begin = 0;
        for k in 1..=pairs.len() {
            let same = k < pairs.len()
                && distances.get(pairs[k].0, pairs[k].1)
                    == distances.get(pairs[begin].0, pairs[begin].1);
            if !same {
                blocks.push(begin..k);
                begin = k;
            }
        }

        let layout_distances = |positions: &[Vec<f64>]| -> Vec<f64> {
            pairs
                .iter()
                .map(|&(i, j)| {
                    positions[i]
                        .iter()
                        .zip(&positions[j])
                        .map(|(a, b)| (a - b) * (a - b))
                        .sum::<f64>()
                        .sqrt()
                })
                .collect()
        };
        // The monotone (non-decreasing) fit to layout distances, in pair order.
        let disparities = |d: &[f64]| -> Vec<f64> {
            // Pool adjacent violators over the blocks, each weighted by its size.
            let mut pools: Vec<(f64, f64, usize)> = Vec::new(); // (mean, weight, blocks)
            for block in &blocks {
                let weight = block.len() as f64;
                let mut mean = d[block.clone()].iter().sum::<f64>() / weight;
                let (mut total, mut count) = (weight, 1);
                while let Some(&(last, last_weight, last_count)) = pools.last() {
                    if last <= mean {
                        break;
                    }
                    mean = (mean * total + last * last_weight) / (total + last_weight);
                    total += last_weight;
                    count += last_count;
                    pools.pop();
                }
                pools.push((mean, total, count));
            }
            let mut fitted = Vec::with_capacity(d.len());
            let mut block = 0;
            for (mean, _, count) in pools {
                for _ in 0..count {
                    fitted.extend(std::iter::repeat_n(mean, blocks[block].len()));
                    block += 1;
                }
            }
            fitted
        };
        let stress = |d: &[f64], fitted: &[f64]| -> f64 {
            let raw: f64 = d.iter().zip(fitted).map(|(a, b)| (a - b) * (a - b)).sum();
            let total: f64 = d.iter().map(|a| a * a).sum();
            if total > 0.0 {
                (raw / total).sqrt()
            } else {
                0.0
            }
        };

        let target = (n * (n - 1) / 2) as f64;
        let mut previous = f64::INFINITY;
        for _ in 0..NMDS_ITERATIONS {
            let d = layout_distances(&positions);
            let mut fitted = disparities(&d);
            let current = stress(&d, &fitted);
            if current < NMDS_ZERO_STRESS || previous - current < NMDS_CONVERGED * previous {
                break;
            }
            previous = current;
            // Disparities scaled to a fixed total, so the layout cannot shrink
            // to nothing.
            let sum_sq: f64 = fitted.iter().map(|f| f * f).sum();
            if sum_sq <= 0.0 {
                break;
            }
            let scale = (target / sum_sq).sqrt();
            fitted.iter_mut().for_each(|f| *f *= scale);
            // The Guttman transform.
            let mut b = vec![vec![0.0; n]; n];
            for (k, &(i, j)) in pairs.iter().enumerate() {
                if d[k] > 0.0 {
                    let value = -fitted[k] / d[k];
                    b[i][j] = value;
                    b[j][i] = value;
                }
            }
            for (i, row) in b.iter_mut().enumerate() {
                row[i] = -row.iter().sum::<f64>();
            }
            positions = (0..n)
                .map(|i| {
                    (0..dimensions)
                        .map(|k| (0..n).map(|j| b[i][j] * positions[j][k]).sum::<f64>() / n as f64)
                        .collect()
                })
                .collect();
        }
        let d = layout_distances(&positions);
        let final_stress = stress(&d, &disparities(&d));
        Some(Nmds {
            positions: principal_axes(positions, dimensions),
            stress: final_stress,
        })
    }

    /// A sample as proportions of its total, as the distances first did.
    fn as_proportions(sample: &[f64], set_aside: f64) -> Vec<f64> {
        let total: f64 = sample.iter().filter(|a| **a > 0.0).sum::<f64>() + set_aside.max(0.0);
        sample
            .iter()
            .map(|&a| if total > 0.0 { a.max(0.0) / total } else { 0.0 })
            .collect()
    }

    /// The distances as first written: every feature of every pair.
    fn distances_reference(samples: &[Vec<f64>], metric: Distance) -> DistanceMatrix {
        let prepared: Vec<Vec<f64>> = samples
            .iter()
            .map(|sample| match metric {
                Distance::BrayCurtis | Distance::Euclidean => as_proportions(sample, 0.0),
                Distance::Jaccard | Distance::Sorensen => sample
                    .iter()
                    .map(|&a| if a > 0.0 { 1.0 } else { 0.0 })
                    .collect(),
                Distance::Aitchison => centred_log_ratio(sample),
            })
            .collect();
        DistanceMatrix::from_fn(samples.len(), |i, j| {
            let pairs = prepared[i].iter().zip(&prepared[j]);
            match metric {
                Distance::BrayCurtis => {
                    let (difference, sum) =
                        pairs.fold((0.0, 0.0), |(d, s), (a, b)| (d + (a - b).abs(), s + a + b));
                    if sum > 0.0 {
                        difference / sum
                    } else {
                        0.0
                    }
                }
                Distance::Jaccard => {
                    let (either, both) = pairs.fold((0.0, 0.0), |(e, b), (x, y)| {
                        (e + f64::max(*x, *y), b + x * y)
                    });
                    if either > 0.0 {
                        1.0 - both / either
                    } else {
                        0.0
                    }
                }
                Distance::Sorensen => {
                    // Bray-Curtis of presence and absence.
                    let (difference, sum) =
                        pairs.fold((0.0, 0.0), |(d, s), (a, b)| (d + (a - b).abs(), s + a + b));
                    if sum > 0.0 {
                        difference / sum
                    } else {
                        0.0
                    }
                }
                Distance::Aitchison | Distance::Euclidean => {
                    pairs.map(|(a, b)| (a - b) * (a - b)).sum::<f64>().sqrt()
                }
            }
        })
    }

    /// A sparse random community with some structure.
    fn random_community(samples: usize, features: usize, seed: u64) -> Vec<Vec<f64>> {
        let mut state = seed.max(1);
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        (0..samples)
            .map(|i| {
                (0..features)
                    .map(|f| {
                        let v = next();
                        if v < 0.6 {
                            0.0
                        } else {
                            (v * 100.0 * (1.0 + ((i / 10 + f) % 5) as f64)).round()
                        }
                    })
                    .collect()
            })
            .collect()
    }

    /// The distances skip features absent from both samples, which changes
    /// nothing: Bray-Curtis and Jaccard are exactly as before, Aitchison
    /// (summed in four parts) the same but for rounding.
    #[test]
    fn distances_match_the_first_implementation() {
        let mut samples = random_community(40, 70, 17);
        samples.push(vec![0.0; 70]); // an empty sample
        samples.push(samples[3].clone()); // a duplicate
        for metric in Distance::ALL {
            let fast = distances(&samples, metric);
            let reference = distances_reference(&samples, metric);
            for i in 0..samples.len() {
                for j in 0..samples.len() {
                    let (a, b) = (fast.get(i, j), reference.get(i, j));
                    if matches!(metric, Distance::Aitchison | Distance::Euclidean) {
                        assert!((a - b).abs() < 1e-12, "{a} vs {b}");
                    } else {
                        assert_eq!(a.to_bits(), b.to_bits(), "{metric:?} {i} {j}");
                    }
                }
            }
        }
    }

    /// Kept as what is not zero, samples give Euclidean distances that are
    /// the dense four running sums to the last bit, and proportions that
    /// count a set-aside part as the dense ones do.
    #[test]
    fn sparse_distances_are_the_dense_ones_to_the_bit() {
        for features in [70, 72, 3] {
            let mut samples = random_community(25, features, 5);
            samples.push(vec![0.0; features]);
            let set_aside: Vec<f64> = (0..samples.len()).map(|i| (i % 3) as f64 * 7.0).collect();
            let run = |metric| match DistanceRun::with_set_aside(&samples, &set_aside, metric)
                .advance(&mut |_, _| Control::Continue)
            {
                Step::Done(matrix) => matrix,
                _ => unreachable!(),
            };
            let euclidean = run(Distance::Euclidean);
            let bray_curtis = run(Distance::BrayCurtis);
            let dense: Vec<Vec<f64>> = samples
                .iter()
                .zip(&set_aside)
                .map(|(s, &a)| as_proportions(s, a))
                .collect();
            // Each pair is computed once, the first sample first.
            for i in 0..samples.len() {
                for j in i + 1..samples.len() {
                    let d = squared_difference(&dense[i], &dense[j]).sqrt();
                    assert_eq!(euclidean.get(i, j).to_bits(), d.to_bits(), "{i} {j}");
                    let (difference, sum) = dense[i]
                        .iter()
                        .zip(&dense[j])
                        .fold((0.0, 0.0), |(d, s), (a, b)| (d + (a - b).abs(), s + a + b));
                    let d = if sum > 0.0 { difference / sum } else { 0.0 };
                    assert_eq!(bray_curtis.get(i, j).to_bits(), d.to_bits(), "{i} {j}");
                }
            }
        }
    }

    fn assert_same_ordination(a: &[Vec<f64>], b: &[Vec<f64>], axes: usize) {
        for (x, y) in a.iter().zip(b) {
            for k in 0..axes {
                assert!((x[k] - y[k]).abs() < 1e-9, "{} vs {}", x[k], y[k]);
            }
        }
    }

    /// PCoA, on every axis and on the leading ones, and NMDS (its start from
    /// the PCoA layout) agree with the first implementations (cyclic Jacobi
    /// eigenvectors, the Guttman transform through the whole matrix) on a
    /// Bray-Curtis matrix with negative eigenvalues.
    #[test]
    fn ordinations_match_the_first_implementation() {
        let samples = random_community(90, 50, 5);
        let matrix = distances(&samples, Distance::BrayCurtis);
        let reference = pcoa_reference(&matrix).unwrap();
        let all = pcoa(&matrix).unwrap();
        let leading = pcoa_leading(&matrix, 3).unwrap();
        assert_eq!(
            all.variance_fractions.len(),
            reference.variance_fractions.len()
        );
        assert!(
            all.variance_fractions.len() < 89,
            "negative eigenvalues left out"
        );
        for (a, b) in all
            .variance_fractions
            .iter()
            .zip(&reference.variance_fractions)
        {
            assert!((a - b).abs() < 1e-12);
        }
        assert_eq!(leading.variance_fractions, all.variance_fractions);
        assert!(leading.positions.iter().all(|p| p.len() == 3));
        assert_same_ordination(&all.positions, &reference.positions, 10);
        assert_same_ordination(&leading.positions, &reference.positions, 3);

        for matrix in [matrix, distances(&table(), Distance::BrayCurtis)] {
            let fast = nmds_with_starts(&matrix, 2, 0).unwrap();
            let slow = nmds_reference(&matrix, 2).unwrap();
            assert!((fast.stress - slow.stress).abs() < 1e-9);
            assert_same_ordination(&fast.positions, &slow.positions, 2);
        }
    }

    #[test]
    fn nmds_recovers_a_layout_from_the_order_of_its_distances() {
        // Squared distances keep only the order of the distances; a
        // layout in two dimensions still fits them perfectly.
        let plain = euclidean(&POINTS);
        let squared = DistanceMatrix::from_fn(8, |i, j| plain.get(i, j).powi(2));
        let result = nmds(&squared, 2).unwrap();
        assert!(result.stress < 1e-3, "{}", result.stress);
        // So the layout's distances follow the original ones in order.
        let layout = DistanceMatrix::from_fn(8, |i, j| {
            let (a, b) = (&result.positions[i], &result.positions[j]);
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
        });
        let pairs: Vec<(usize, usize)> = (0..8)
            .flat_map(|i| (i + 1..8).map(move |j| (i, j)))
            .collect();
        let rho = crate::stats::correlation::CorrelationMethod::Spearman
            .coefficient(
                &pairs
                    .iter()
                    .map(|&(i, j)| plain.get(i, j))
                    .collect::<Vec<_>>(),
                &pairs
                    .iter()
                    .map(|&(i, j)| layout.get(i, j))
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        assert!(rho > 0.99, "{rho}");
        // Centred, with the first axis spreading the samples most.
        let spread = |k: usize| result.positions.iter().map(|p| p[k] * p[k]).sum::<f64>();
        assert!(spread(0) >= spread(1));
        let mean: f64 = result.positions.iter().map(|p| p[0]).sum::<f64>();
        assert!(mean.abs() < 1e-9);
    }

    /// The descent from the PCoA layout can stop in a local minimum; the
    /// random starts find a lower one. The starts are drawn in order from a
    /// fixed seed, so more starts never give a higher stress, and the
    /// layout is the same every time.
    #[test]
    fn random_starts_escape_a_local_minimum() {
        let matrix = distances(&random_community(15, 10, 23), Distance::BrayCurtis);
        let pcoa_start = nmds_with_starts(&matrix, 2, 0).unwrap();
        let best = nmds(&matrix, 2).unwrap();
        assert!(
            best.stress < pcoa_start.stress - 0.01,
            "{} {}",
            best.stress,
            pcoa_start.stress
        );
        assert!((best.stress - 0.12815).abs() < 1e-5, "{}", best.stress);
        let mut previous = pcoa_start.stress;
        for starts in [1, 5, 10, 20, 40] {
            let stress = nmds_with_starts(&matrix, 2, starts).unwrap().stress;
            assert!(stress <= previous, "{starts}: {stress} > {previous}");
            previous = stress;
        }
        assert_eq!(nmds_with_starts(&matrix, 2, 20), Some(best.clone()));
        // Its stress is that of its layout (at most: the brute-force stress
        // lets tied distances differ), which is centred, on its principal
        // axes, each with its largest coordinate positive.
        assert!(nmds_stress(&matrix, &best.positions) <= best.stress + 1e-9);
        for k in 0..2 {
            let column: Vec<f64> = best.positions.iter().map(|p| p[k]).collect();
            assert!(column.iter().sum::<f64>().abs() < 1e-9);
            let extreme =
                column
                    .iter()
                    .copied()
                    .fold(0.0f64, |a, b| if b.abs() > a.abs() { b } else { a });
            assert!(extreme > 0.0);
        }
        let cross: f64 = best.positions.iter().map(|p| p[0] * p[1]).sum();
        assert!(cross.abs() < 1e-9, "{cross}");
    }

    /// The starts are shared among threads, each given up only against the
    /// starts before it that have finished, and settled in order
    /// afterwards, so the layout is the one found by running them one after
    /// another, whatever the number of threads.
    #[test]
    fn nmds_is_the_same_on_any_number_of_threads() {
        use crate::stats::parallel::thread_pool;
        for matrix in [
            distances(&random_community(15, 10, 23), Distance::BrayCurtis),
            distances(&random_community(60, 40, 7), Distance::BrayCurtis),
            distances(&table(), Distance::BrayCurtis),
        ] {
            let one = thread_pool(1).install(|| nmds(&matrix, 2)).unwrap();
            for threads in [2, 3, 8] {
                let many = thread_pool(threads).install(|| nmds(&matrix, 2));
                assert_eq!(many.as_ref(), Some(&one), "{threads} threads");
            }
            let three = thread_pool(4).install(|| nmds(&matrix, 3));
            assert_eq!(thread_pool(1).install(|| nmds(&matrix, 3)), three);
        }
        // A start that ran on past where it settles gives the layout of
        // that earlier iteration, by taking it again from its start.
        let matrix = distances(&random_community(30, 20, 3), Distance::BrayCurtis);
        let state = nmds_start(&matrix, 2).unwrap();
        let initial = state.pcoa.clone().unwrap();
        let mut long = NmdsStart::new(&state.shared, initial.clone());
        long.run(&state.shared, None, 40);
        let mut short = NmdsStart::new(&state.shared, initial);
        short.run(&state.shared, None, 12);
        assert!(long.iteration() > 13 && long.stopped.is_none());
        assert_eq!(long.layout_at(&state.shared, 12), short.layout);
        assert_eq!(long.stresses[..12], short.stresses[..]);
    }

    #[test]
    fn nmds_improves_on_the_pcoa_layout() {
        let matrix = distances(&table(), Distance::BrayCurtis);
        let result = nmds(&matrix, 2).unwrap();
        assert!(result.positions.iter().all(|p| p.len() == 2));
        // Stress of the PCoA layout in two dimensions, measured the same way.
        let start = pcoa(&matrix).unwrap();
        let two: Vec<Vec<f64>> = start.positions.iter().map(|p| p[..2].to_vec()).collect();
        let pcoa_stress = {
            let again = nmds_stress(&matrix, &two);
            assert!(again > 0.0);
            again
        };
        assert!(
            result.stress <= pcoa_stress + 1e-12,
            "{} > {pcoa_stress}",
            result.stress
        );
        assert_eq!(nmds(&matrix, 2), Some(result));
        // Degenerate input.
        assert!(nmds(&DistanceMatrix::from_fn(2, |_, _| 1.0), 2).is_none());
        assert!(nmds(&DistanceMatrix::from_fn(5, |_, _| 0.0), 2).is_none());
    }

    /// Kruskal's stress-1 of a layout against distances, with the monotone
    /// fit computed by brute force: the best non-decreasing sequence.
    fn nmds_stress(matrix: &DistanceMatrix, positions: &[Vec<f64>]) -> f64 {
        let n = matrix.size();
        let mut pairs: Vec<(f64, f64)> = (0..n)
            .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
            .map(|(i, j)| {
                let d = positions[i]
                    .iter()
                    .zip(&positions[j])
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f64>()
                    .sqrt();
                (matrix.get(i, j), d)
            })
            .collect();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Pool adjacent violators, ignoring ties in the given distances.
        let mut pools: Vec<(f64, f64)> = Vec::new();
        for &(_, d) in &pairs {
            let (mut mean, mut weight) = (d, 1.0);
            while let Some(&(last, w)) = pools.last() {
                if last <= mean {
                    break;
                }
                mean = (mean * weight + last * w) / (weight + w);
                weight += w;
                pools.pop();
            }
            pools.push((mean, weight));
        }
        let fitted: Vec<f64> = pools
            .iter()
            .flat_map(|&(mean, weight)| std::iter::repeat_n(mean, weight as usize))
            .collect();
        let raw: f64 = pairs
            .iter()
            .zip(&fitted)
            .map(|(p, f)| (p.1 - f).powi(2))
            .sum();
        let total: f64 = pairs.iter().map(|p| p.1 * p.1).sum();
        (raw / total).sqrt()
    }
}
