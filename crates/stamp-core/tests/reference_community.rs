//! The analyses of whole communities against R, vegan, permute and MASS:
//! alpha diversity, distances between samples, PCoA, PCA, NMDS, PERMANOVA,
//! ANOSIM, PERMDISP, the Mantel test, permutations within blocks, pairwise
//! tests, multi-factor PERMANOVA, db-RDA, CCA and rarefaction.
//!
//! The expected values are in `tests/reference/values/community.json`,
//! written by `tests/reference/cases_community.R`; the file names R and the
//! version of every package used, and a failure message repeats them with
//! the R call. Each method is run on ordinary data, on too few samples, on
//! data that break its requirements and on data with extreme outliers (see
//! `reference_support`).
//!
//! p-values. STAMP's come from seeded random permutations, which R cannot
//! repeat. Where the design is small, R gives the exact p-value (from every
//! permutation there is), and STAMP's estimate from `PERMUTATIONS`
//! permutations must lie within its sampling error of it
//! (`Suite::close_estimate`). Where it is not, R gives its own estimate from
//! 99,999 permutations, and the two must agree within the sampling error of
//! both (`close_estimates`).
//!
//! Where STAMP follows another rule than vegan and says so in its
//! documentation, the test asserts STAMP's rule against a value R computed
//! for that rule; each such place is marked `DELIBERATE`.

mod reference_support;

use std::collections::HashMap;

use reference_support::{Case, Suite, Tol};
use stamp_core::stats::community::{
    mantel, permanova_r2, CommunityTest, PairwiseRun, PermutationTest, ANOSIM_ONE_SAMPLE_EACH,
    PERMANOVA_NO_RESIDUAL, PERMANOVA_ONE_SAMPLE_EACH, PERMDISP_NO_VARIATION,
    PERMDISP_ONE_SAMPLE_EACH,
};
use stamp_core::stats::community_analysis::alpha_values;
use stamp_core::stats::constrained::{self, ConstrainedModel, Values, Variable};
use stamp_core::stats::correlation::CorrelationMethod;
use stamp_core::stats::diversity::{
    distances, nmds, pcoa, subsample, AlphaMetric, CommunityTable, Distance, DistanceMatrix,
    Normalisation,
};
use stamp_core::stats::pca::pca;
use stamp_core::stats::permanova::{permanova_model, Term};
use stamp_core::stats::rarefaction::{
    accumulation, chao1, chao2, expected_richness, richness_standard_error,
};
use stamp_core::stats::results::{Control, Step};
use stamp_core::stats::rng_from_seed;
use stamp_core::{ProfileTree, Unclassified};

const FILE: &str = "community.json";
/// Sums, ratios and logarithms of the data.
const EXACT: Tol = Tol::new(1e-12, 1e-14);
/// Statistics that are ratios of sums of squares.
const STATISTIC: Tol = Tol::new(1e-9, 1e-12);
/// The permutations of every STAMP test here. A p-value of 0.5 is then
/// estimated to within 0.008 (five standard errors).
const PERMUTATIONS: usize = 99_999;
const SEED: u64 = 20_261_130;

fn matrix(case: &Case, name: &str) -> DistanceMatrix {
    let rows = case.input_vecs(name);
    DistanceMatrix::from_fn(rows.len(), |i, j| rows[i][j])
}

fn indices(case: &Case, name: &str) -> Vec<usize> {
    case.input_vec(name).iter().map(|g| *g as usize).collect()
}

/// A value the reference may not have given.
fn expected_or_nan(case: &Case, name: &str) -> f64 {
    if case.ran() && case.has(name) {
        case.expected(name)
    } else {
        f64::NAN
    }
}

/// Two p-values, each estimated from random permutations, must agree
/// within five standard errors of their difference (and 2/n of each, for
/// values at or near 0 and 1).
fn close_estimates(
    suite: &mut Suite,
    case: &Case,
    what: &str,
    actual: f64,
    replicates: usize,
    reference: f64,
    reference_replicates: usize,
) {
    let (n, m) = (replicates as f64, reference_replicates as f64);
    let p = reference.clamp(0.0, 1.0);
    let margin = 5.0 * (p * (1.0 - p) * (1.0 / n + 1.0 / m)).sqrt() + 2.0 / n + 2.0 / m;
    suite.holds(
        case,
        &format!(
            "{what}: STAMP {actual} from {replicates} permutations, the reference {reference} \
             from {reference_replicates} (allowed {margin:.2e})"
        ),
        (actual - reference).abs() <= margin,
    );
}

/// STAMP's p-value from `PERMUTATIONS` permutations against the reference's
/// exact one (`<prefix>p_exact`) or its estimate (`<prefix>p_random`, from
/// `p_random_n` permutations).
fn check_p(suite: &mut Suite, case: &Case, what: &str, p: f64, prefix: &str) {
    let exact = format!("{prefix}p_exact");
    let random = format!("{prefix}p_random");
    if case.has(&exact) {
        suite.close_estimate(case, what, p, case.expected(&exact), PERMUTATIONS);
    } else if case.has(&random) {
        let n = case.expected("p_random_n") as usize;
        close_estimates(
            suite,
            case,
            what,
            p,
            PERMUTATIONS,
            case.expected(&random),
            n,
        );
    } else {
        suite.holds(
            case,
            &format!("{what}: the reference gives no p-value"),
            false,
        );
    }
}

/// The distances between every pair of points of a layout.
fn between(points: &[Vec<f64>]) -> Vec<f64> {
    let mut out = Vec::new();
    for i in 0..points.len() {
        for j in i + 1..points.len() {
            let squares: f64 = points[i]
                .iter()
                .zip(&points[j])
                .map(|(a, b)| (a - b) * (a - b))
                .sum();
            out.push(squares.sqrt());
        }
    }
    out
}

fn column(points: &[Vec<f64>], axis: usize) -> Vec<f64> {
    points.iter().map(|p| p[axis]).collect()
}

/// The sign that turns our axis into the reference's (the sign of an axis
/// is arbitrary).
fn sign_to(ours: &[f64], theirs: &[f64]) -> f64 {
    let dot: f64 = ours.iter().zip(theirs).map(|(a, b)| a * b).sum();
    if dot < 0.0 {
        -1.0
    } else {
        1.0
    }
}

fn largest(values: impl IntoIterator<Item = f64>) -> f64 {
    values.into_iter().fold(0.0, |a, b| a.max(b.abs()))
}

/// Coordinates on axes found by an eigen-decomposition: a part in 1e8 of
/// the largest coordinate. The error of an eigenvector is the rounding
/// error (1e-16) over the relative gap between its eigenvalue and the next,
/// and the cases keep gaps above 1e-6 of the largest eigenvalue.
fn coordinate_tol(scale: f64) -> Tol {
    Tol::new(1e-8, 1e-8 * scale)
}

/// Samples placed on axes, against the reference's: the distances between
/// the samples (which do not depend on how the axes are turned), and, if
/// no two axes have the same eigenvalue, each coordinate up to the sign of
/// its axis.
fn check_layout(
    suite: &mut Suite,
    case: &Case,
    ours: &[Vec<f64>],
    theirs: &[Vec<f64>],
    distinct: bool,
) {
    let scale = largest(theirs.iter().flatten().copied());
    let tol = coordinate_tol(scale);
    suite.close_all(
        case,
        "distance in the layout",
        &between(ours),
        &between(theirs),
        tol,
    );
    if !distinct {
        return;
    }
    for axis in 0..theirs.first().map_or(0, Vec::len) {
        let (a, b) = (column(ours, axis), column(theirs, axis));
        let sign = sign_to(&a, &b);
        let a: Vec<f64> = a.iter().map(|x| sign * x).collect();
        suite.close_all(case, &format!("axis {} coordinate", axis + 1), &a, &b, tol);
    }
}

// ------------------------------------------------------------ alpha diversity

#[test]
fn alpha_diversity() {
    let mut suite = Suite::load(FILE);
    suite.each("alpha_diversity", |suite, case| {
        let counts = case.input_vecs("counts");
        for (metric, name) in [
            (AlphaMetric::Observed, "observed"),
            (AlphaMetric::Shannon, "shannon"),
            (AlphaMetric::Simpson, "simpson"),
            // vegan's estimateR gives the bias-corrected Chao1, and refuses
            // values that are not counts; STAMP then gives no value.
            (AlphaMetric::Chao1, "chao1"),
        ] {
            let ours: Vec<f64> = counts.iter().map(|sample| metric.value(sample)).collect();
            let mut theirs = case.expected_vec(name);
            if metric == AlphaMetric::Simpson {
                // DELIBERATE: the Simpson index of a sample without
                // sequences is 0 in STAMP (no diversity). vegan gives 1, the
                // most there can be, which is what is left of 1 - sum(p^2)
                // when the undefined p are dropped from the sum.
                for (value, sample) in theirs.iter_mut().zip(&counts) {
                    if sample.iter().all(|c| *c == 0.0) {
                        suite.holds(
                            case,
                            "vegan: a Simpson index of 1 for an empty sample",
                            *value == 1.0,
                        );
                        *value = 0.0;
                    }
                }
            }
            suite.close_all(case, name, &ours, &theirs, EXACT);
        }
        // The same estimate from whole counts directly.
        let whole = |sample: &Vec<f64>| -> Vec<u64> { sample.iter().map(|c| *c as u64).collect() };
        if counts.iter().flatten().all(|c| c.fract() == 0.0) {
            let ours: Vec<f64> = counts.iter().map(|s| chao1(&whole(s))).collect();
            suite.close_all(
                case,
                "chao1 of counts",
                &ours,
                &case.expected_vec("chao1"),
                EXACT,
            );
        }
    });
    suite.finish();
}

// ------------------------------------------------------------------ distances

#[test]
fn distances_between_samples() {
    let mut suite = Suite::load(FILE);
    for (method, metric) in [
        ("distance_bray_curtis", Distance::BrayCurtis),
        ("distance_jaccard", Distance::Jaccard),
        ("distance_sorensen", Distance::Sorensen),
        ("distance_euclidean", Distance::Euclidean),
    ] {
        suite.each(method, |suite, case| {
            let counts = case.input_vecs("counts");
            let ours = distances(&counts, metric);
            let theirs = case.expected_vecs("distances");
            suite.holds(case, "one row for each sample", ours.size() == theirs.len());
            // The whole matrix: the upper triangle, and that the lower one
            // mirrors it and the diagonal is zero.
            for (i, row) in theirs.iter().enumerate() {
                suite.holds(case, "zero on the diagonal", ours.get(i, i) == 0.0);
                for (j, &distance) in row.iter().enumerate().skip(i + 1) {
                    let what = format!("distance of samples {} and {}", i + 1, j + 1);
                    let empty = |sample: &[f64]| sample.iter().all(|c| *c == 0.0);
                    if distance.is_nan() && empty(&counts[i]) && empty(&counts[j]) {
                        // DELIBERATE: two samples without sequences are at
                        // no distance from each other in STAMP (they do not
                        // differ). vegan divides nothing by nothing and
                        // warns that the dissimilarities of empty rows may
                        // be meaningless.
                        suite.holds(
                            case,
                            &format!("{what}: two empty samples, 0"),
                            ours.get(i, j) == 0.0,
                        );
                        continue;
                    }
                    suite.close(case, &what, ours.get(i, j), distance, EXACT);
                    suite.holds(case, "symmetric", ours.get(i, j) == ours.get(j, i));
                }
            }
        });
    }
    suite.finish();
}

// ----------------------------------------------------------------------- PCoA

#[test]
fn principal_coordinates() {
    let mut suite = Suite::load(FILE);
    suite.each("pcoa", |suite, case| {
        let ours = pcoa(&matrix(case, "distances"));
        if !case.ran() || case.expected("axes") == 0.0 {
            // One sample (cmdscale: "'k' must be in {1, 2, ..  n - 1}"), or
            // no positive eigenvalue (the samples are all the same).
            suite.holds(case, "no ordination", ours.is_none());
            return;
        }
        let Some(ours) = ours else {
            suite.holds(case, "an ordination", false);
            return;
        };
        // DELIBERATE: the share of an axis is its eigenvalue over the sum of
        // the positive eigenvalues (doc comment of `diversity::pcoa`: the
        // negative ones "are left out, as scikit-bio leaves them out"),
        // which is the second GOF of R's cmdscale. vegan's
        // summary(eigenvals()) divides by the sum of all eigenvalues, the
        // negative ones included ("fractions_all" in the reference file),
        // which gives larger shares for a distance that is not Euclidean.
        let fractions = case.expected_vec("fractions");
        suite.close_all(
            case,
            "share of the variation",
            &ours.variance_fractions,
            &fractions,
            STATISTIC,
        );
        if !case.expected("gof2").is_nan() {
            let two = ours.variance_fractions[0] + ours.variance_fractions[1];
            suite.close(
                case,
                "cmdscale GOF of two axes",
                two,
                case.expected("gof2"),
                STATISTIC,
            );
        }
        let points = case.expected_vecs("points");
        suite.holds(
            case,
            "as many axes as positive eigenvalues",
            ours.positions[0].len() == points[0].len(),
        );
        check_layout(
            suite,
            case,
            &ours.positions,
            &points,
            case.expected_flag("distinct"),
        );
    });
    suite.finish();
}

// ------------------------------------------------------------------------ PCA

#[test]
fn principal_components() {
    let mut suite = Suite::load(FILE);
    suite.each("pca", |suite, case| {
        let ours = pca(&case.input_vecs("data"));
        if !case.ran() || !case.expected_flag("varies") {
            // One sample (prcomp gives no variances), or samples that do
            // not vary.
            suite.holds(case, "no components", ours.is_none());
            return;
        }
        let Some(ours) = ours else {
            suite.holds(case, "components", false);
            return;
        };
        let fractions = case.expected_vec("fractions");
        suite.close_all(
            case,
            "share of the variance",
            &ours.variance_fractions,
            &fractions,
            STATISTIC,
        );
        let scores = case.expected_vecs("scores");
        suite.holds(
            case,
            "as many components as have variance",
            ours.positions[0].len() == scores[0].len(),
        );
        check_layout(
            suite,
            case,
            &ours.positions,
            &scores,
            case.expected_flag("distinct"),
        );
    });
    suite.finish();
}

// ----------------------------------------------------------------------- NMDS

/// How equal distances are treated by the monotone regression.
#[derive(Clone, Copy, PartialEq)]
enum Ties {
    /// Equal distances may be drawn apart (Kruskal's primary approach;
    /// monoMDS's `weakties = TRUE`).
    Primary,
    /// Equal distances are fitted by one value (the secondary approach;
    /// `weakties = FALSE`, and STAMP).
    Secondary,
}

/// Kruskal's stress-1 of a layout from its definition (Kruskal 1964):
/// sqrt(sum (d - dhat)^2 / sum d^2), with d the distances in the layout
/// and dhat their monotone (isotonic) regression on the given distances.
/// Written for this test, independently of STAMP's, and checked below
/// against the stress vegan's monoMDS and MASS's isoMDS report for their
/// own layouts.
fn stress(points: &[Vec<f64>], given: &DistanceMatrix, ties: Ties) -> f64 {
    let n = points.len();
    let layout = between(points);
    let mut pairs: Vec<(f64, f64)> = Vec::new();
    let mut k = 0;
    for i in 0..n {
        for j in i + 1..n {
            pairs.push((given.get(i, j), layout[k]));
            k += 1;
        }
    }
    // By given distance; among equal ones, by distance in the layout.
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    // Blocks to be fitted by one value: (sum, count).
    let mut blocks: Vec<(f64, f64)> = Vec::new();
    let mut sizes: Vec<usize> = Vec::new();
    let mut start = 0;
    while start < pairs.len() {
        let mut end = start + 1;
        if ties == Ties::Secondary {
            while end < pairs.len() && pairs[end].0 == pairs[start].0 {
                end += 1;
            }
        }
        blocks.push((
            pairs[start..end].iter().map(|p| p.1).sum(),
            (end - start) as f64,
        ));
        sizes.push(end - start);
        // Pool adjacent violators.
        while blocks.len() > 1 {
            let (last, before) = (blocks[blocks.len() - 1], blocks[blocks.len() - 2]);
            if before.0 / before.1 <= last.0 / last.1 {
                break;
            }
            blocks.pop();
            let size = sizes.pop().unwrap_or(0);
            let top = blocks.len() - 1;
            blocks[top] = (before.0 + last.0, before.1 + last.1);
            sizes[top] += size;
        }
        start = end;
    }
    let (mut raw, mut total) = (0.0, 0.0);
    let mut at = 0;
    for (block, size) in blocks.iter().zip(&sizes) {
        let fit = block.0 / block.1;
        for pair in &pairs[at..at + size] {
            raw += (pair.1 - fit) * (pair.1 - fit);
            total += pair.1 * pair.1;
        }
        at += size;
    }
    if total > 0.0 {
        (raw / total).sqrt()
    } else {
        0.0
    }
}

/// STAMP's layout may be this much worse (in stress) than the best the
/// reference found from 61 starts. STAMP, as `metaMDS`, keeps the best of
/// the PCoA layout and 20 random starts, each run until an iteration lowers
/// its stress by less than a part in a million; on the cases here it
/// reaches the best of monoMDS to within 8e-7 (on `ordinary_gradient`,
/// 0.0728958 against 0.0728950, from its 17th start; the PCoA start alone
/// stops in a local minimum at 0.07461).
const STRESS_MARGIN: f64 = 1e-5;
/// A stress below this is zero to STAMP (monoMDS's `smin`): a start stops
/// there, so where a layout without stress exists (`ordinary_bray_curtis`,
/// `ordinary_euclidean`, `outlier_sample`, ...), STAMP's stress is between
/// it and zero, after 1254, 1276 and 618 iterations from the PCoA layout.
const STRESS_ZERO: f64 = 1e-4;
/// monoMDS and isoMDS stop when the stress no longer falls by a part in
/// 1e12, and report the stress of their layout before it is scaled and
/// turned to its principal axes.
const STRESS_REPORTED: Tol = Tol::new(1e-6, 1e-7);

/// The comparison of an NMDS, which has no closed form: its stress is a
/// function of the layout alone, so
/// 1. `stress` (above, from the definition) must give vegan's and MASS's own
///    stress for the layouts they return, with ties treated either way,
///    which shows it computes what they minimise;
/// 2. the stress STAMP reports must be that function of STAMP's layout;
/// 3. STAMP's stress must not exceed the best the reference reached (from
///    the classical-scaling start and 60 random ones, with the same
///    treatment of ties) by more than `STRESS_MARGIN`, a stress below
///    `STRESS_ZERO` counting as zero.
#[test]
fn nonmetric_scaling() {
    let mut suite = Suite::load(FILE);
    suite.each("nmds", |suite, case| {
        let given = matrix(case, "distances");
        let n = given.size();
        let ours = nmds(&given, 2);
        let all_zero = (0..n).all(|i| (0..n).all(|j| given.get(i, j) == 0.0));
        if n < 3 || all_zero {
            // monoMDS: "'k' must be in {1, 2, ..  n - 1}" for two samples.
            // With no differences at all there is nothing to order, though
            // monoMDS returns a layout.
            suite.holds(case, "no layout", ours.is_none());
            return;
        }
        let Some(ours) = ours else {
            suite.holds(case, "a layout", false);
            return;
        };
        let reference = case.expected("stress");
        let points = case.expected_vecs("points");
        suite.close(
            case,
            "the definition's stress of monoMDS's layout (ties kept equal)",
            stress(&points, &given, Ties::Secondary),
            reference,
            STRESS_REPORTED,
        );
        suite.close(
            case,
            "the definition's stress of monoMDS's layout (ties may differ)",
            stress(
                &case.expected_vecs("points_weak_ties"),
                &given,
                Ties::Primary,
            ),
            case.expected("stress_weak_ties"),
            STRESS_REPORTED,
        );
        suite.close(
            case,
            "the stress STAMP reports is that of its layout",
            ours.stress,
            stress(&ours.positions, &given, Ties::Secondary),
            Tol::new(1e-9, 1e-12),
        );
        suite.holds(
            case,
            &format!(
                "STAMP's stress {} is within {STRESS_MARGIN} of the best of monoMDS, {reference} (below {STRESS_ZERO} counting as zero)",
                ours.stress
            ),
            ours.stress <= reference.max(STRESS_ZERO) + STRESS_MARGIN,
        );
        let iso = case.expected("isomds_stress");
        if !iso.is_nan() && !case.expected_flag("has_ties") {
            // Without ties the two treatments are the same, and isoMDS
            // minimises the same stress.
            suite.close(
                case,
                "the definition's stress of isoMDS's layout",
                stress(
                    &case.expected_vecs("isomds_points"),
                    &given,
                    Ties::Secondary,
                ),
                iso,
                STRESS_REPORTED,
            );
            suite.holds(
                case,
                &format!(
                    "STAMP's stress {} is within {STRESS_MARGIN} of isoMDS's, {iso}",
                    ours.stress
                ),
                ours.stress <= iso.max(STRESS_ZERO) + STRESS_MARGIN,
            );
        }
    });
    suite.finish();
}

// ------------------------------------------------ PERMANOVA, ANOSIM, PERMDISP

fn run_test(
    test: CommunityTest,
    given: &DistanceMatrix,
    groups: &[usize],
    blocks: Option<&[usize]>,
) -> PermutationTest {
    let mut run = test.start_within(given, groups, PERMUTATIONS, None, blocks);
    match run.advance(&mut rng_from_seed(SEED), &mut |_, _| Control::Continue) {
        Step::Done(result) => result,
        Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
    }
}

/// The F ratio of a PERMDISP against `anova(betadisper(d, g, type =
/// "centroid"))` on the distances as they are: for a distance that is not
/// Euclidean, the axes with negative eigenvalues count (Anderson 2006).
/// The distances to the centroids are differences of sums of squared
/// distances, which keeps eight digits or so of a small F ratio.
fn check_permdisp_statistic(suite: &mut Suite, case: &Case, what: &str, ours: f64, vegan: f64) {
    suite.close(case, what, ours, vegan, Tol::new(1e-8, 1e-10));
}

fn check_one_way(suite: &mut Suite, method: &str, test: CommunityTest, within: bool) {
    suite.each(method, |suite, case| {
        let given = matrix(case, "distances");
        let groups = indices(case, "groups");
        let blocks = within.then(|| indices(case, "blocks"));
        // DELIBERATE: a group number that no sample has is not allowed
        // (doc comment of `CommunityTest::run`: "samples of every group must
        // be present"; `CommunityDesign::dense_groups` numbers the groups
        // in use before the tests are run). R drops a level without
        // samples, so the groups are numbered in the same way here. Given
        // the gap, STAMP counts the empty group in the degrees of freedom
        // without saying so.
        let present: std::collections::BTreeSet<usize> = groups.iter().copied().collect();
        let groups: Vec<usize> = groups
            .iter()
            .map(|g| present.iter().position(|p| p == g).unwrap_or(0))
            .collect();
        let ours = run_test(test, &given, &groups, blocks.as_deref());
        let n = groups.len();
        let declined = ours.statistic.is_nan() && ours.p_value.is_nan();
        let reference = expected_or_nan(case, "statistic");
        if n <= present.len() && present.len() >= 2 {
            // Every group a single sample: the groups take every degree of
            // freedom. adonis2 gives the model alone ("No residual
            // component"), anosim stops ("there should be replicates within
            // groups") and betadisper gives F = NaN. DELIBERATE: STAMP
            // refuses to run the test, saying why.
            let message = match test {
                CommunityTest::Permanova => PERMANOVA_ONE_SAMPLE_EACH,
                CommunityTest::Anosim => ANOSIM_ONE_SAMPLE_EACH,
                CommunityTest::Permdisp => PERMDISP_ONE_SAMPLE_EACH,
            };
            suite.holds(
                case,
                &format!(
                    "a group per sample: the reference has no statistic ({reference}); STAMP \
                     refuses ({:?})",
                    ours.refused
                ),
                reference.is_nan() && declined && ours.refused == Some(message),
            );
            return;
        }
        match test {
            CommunityTest::Permanova => {
                let definition = expected_or_nan(case, "statistic_definition");
                if definition == f64::INFINITY || (reference.is_nan() && n > present.len()) {
                    // No spread within any group: the pseudo-F ratio has
                    // nothing below the line (the definition's is infinite,
                    // or 0/0 if nothing differs at all). adonis2 divides by
                    // a rounding error instead (an F of 1e32 or so, of
                    // either sign, and a p-value to match).
                    // DELIBERATE: STAMP refuses to run the test on such
                    // data, saying why (`PERMANOVA_NO_RESIDUAL`).
                    suite.holds(
                        case,
                        &format!(
                            "no spread within the groups: refused ({:?}), no statistic ({}) or \
                             p-value",
                            ours.refused, ours.statistic
                        ),
                        declined && ours.refused == Some(PERMANOVA_NO_RESIDUAL),
                    );
                    return;
                }
                if reference.is_nan() {
                    // Fewer than two groups.
                    suite.holds(
                        case,
                        &format!("no statistic ({}) and no p-value", ours.statistic),
                        declined,
                    );
                    return;
                }
                suite.close(case, "pseudo-F", ours.statistic, reference, STATISTIC);
                let r2 = permanova_r2(ours.statistic, n, present.len());
                suite.close(case, "R2", r2, case.expected("r2"), STATISTIC);
            }
            CommunityTest::Anosim => {
                if reference.is_nan() {
                    // anosim: "there should be replicates within groups".
                    suite.holds(
                        case,
                        &format!("no statistic ({}) and no p-value", ours.statistic),
                        declined,
                    );
                    return;
                }
                suite.close(case, "R", ours.statistic, reference, EXACT);
            }
            CommunityTest::Permdisp => {
                if !case.ran() || case.expected_flag("no_variation_within_groups") {
                    // The distances to the centroid do not vary within any
                    // group (groups of one or two samples, groups of
                    // identical samples, samples all equally far apart), or
                    // nothing differs at all (betadisper fails). The F
                    // ratio then has nothing below the line; what
                    // betadisper gives is a ratio of rounding errors, so
                    // the reference is the definition: no statistic.
                    // DELIBERATE: STAMP refuses to run the test, saying
                    // why (`PERMDISP_NO_VARIATION`; a group per sample is
                    // refused above).
                    suite.holds(
                        case,
                        &format!(
                            "no variation within the groups: no statistic (STAMP: F = {}, p = {}, \
                             refused {:?})",
                            ours.statistic, ours.p_value, ours.refused
                        ),
                        declined && ours.refused == Some(PERMDISP_NO_VARIATION),
                    );
                    return;
                }
                check_permdisp_statistic(suite, case, "F", ours.statistic, reference);
            }
        }
        // DELIBERATE (PERMDISP): the p-value is that of moving samples
        // between groups and computing the statistic again (module
        // documentation of `stats::community`: "get their p-values by
        // permuting which group each sample belongs to"), as scikit-bio
        // does; the reference p-value is of that test, by enumeration, the
        // statistic of every grouping from betadisper. vegan's permutest
        // permutes the residuals of the analysis of variance instead
        // ("p_vegan_residuals" in the reference file).
        check_p(suite, case, "p", ours.p_value, "");
    });
}

#[test]
fn tests_of_groups() {
    let mut suite = Suite::load(FILE);
    check_one_way(&mut suite, "permanova", CommunityTest::Permanova, false);
    check_one_way(&mut suite, "anosim", CommunityTest::Anosim, false);
    check_one_way(&mut suite, "permdisp", CommunityTest::Permdisp, false);
    suite.finish();
}

#[test]
fn tests_of_groups_permuted_within_blocks() {
    let mut suite = Suite::load(FILE);
    check_one_way(
        &mut suite,
        "permanova_within_blocks",
        CommunityTest::Permanova,
        true,
    );
    check_one_way(
        &mut suite,
        "anosim_within_blocks",
        CommunityTest::Anosim,
        true,
    );
    check_one_way(
        &mut suite,
        "permdisp_within_blocks",
        CommunityTest::Permdisp,
        true,
    );
    suite.finish();
}

// ------------------------------------------------------------- pairwise tests

/// Holm's correction from its definition, of the p-values that are numbers.
fn holm(p: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..p.len()).filter(|&i| !p[i].is_nan()).collect();
    order.sort_by(|&a, &b| p[a].total_cmp(&p[b]));
    let mut out = p.to_vec();
    let mut running: f64 = 0.0;
    for (rank, &i) in order.iter().enumerate() {
        running = running.max(((order.len() - rank) as f64 * p[i]).min(1.0));
        out[i] = running;
    }
    out
}

fn check_pairwise(suite: &mut Suite, method: &str, test: CommunityTest) {
    suite.each(method, |suite, case| {
        let given = matrix(case, "distances");
        let groups = indices(case, "groups");
        // Empty unless the permutations stay within subjects.
        let blocks = Some(indices(case, "blocks")).filter(|b| !b.is_empty());
        let mut run = PairwiseRun::of(test, &groups, PERMUTATIONS).within(blocks.as_deref());
        let ours = match run.advance(&given, &mut rng_from_seed(SEED), &mut |_, _| {
            Control::Continue
        }) {
            Step::Done(tests) => tests,
            Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
        };
        let (first, second) = (case.expected_vec("first"), case.expected_vec("second"));
        suite.holds(case, "every pair of groups", ours.len() == first.len());
        if ours.len() != first.len() {
            return;
        }
        let statistics = case.expected_vec("statistic");
        let exact = case.expected_vec("p_exact");
        let corrected = case.expected_vec("p_holm");
        let tested = exact.iter().filter(|p| !p.is_nan()).count();
        // The widest margin of `Suite::close_estimate` among the p-values.
        let widest = exact
            .iter()
            .filter(|p| !p.is_nan())
            .map(|p| 5.0 * (p * (1.0 - p) / PERMUTATIONS as f64).sqrt() + 2.0 / PERMUTATIONS as f64)
            .fold(0.0, f64::max);
        let raw: Vec<f64> = ours.iter().map(|t| t.test.p_value).collect();
        let own = holm(&raw);
        let size = |g: usize| groups.iter().filter(|&&s| s == g).count();
        for (k, pair) in ours.iter().enumerate() {
            let what = format!("groups {} and {}", pair.first + 1, pair.second + 1);
            suite.holds(
                case,
                &format!("{what}: the pair the reference has"),
                pair.first == first[k] as usize && pair.second == second[k] as usize,
            );
            if size(pair.first) == 1 && size(pair.second) == 1 {
                // Two groups of a single sample. DELIBERATE: STAMP refuses
                // the test of the pair, saying why.
                let message = match test {
                    CommunityTest::Permanova => PERMANOVA_ONE_SAMPLE_EACH,
                    CommunityTest::Anosim => ANOSIM_ONE_SAMPLE_EACH,
                    CommunityTest::Permdisp => PERMDISP_ONE_SAMPLE_EACH,
                };
                suite.holds(
                    case,
                    &format!("{what}: a sample each, no statistic; refused ({:?})", pair.test.refused),
                    statistics[k].is_nan()
                        && pair.test.statistic.is_nan()
                        && pair.p_value_corrected.is_nan()
                        && pair.test.refused == Some(message),
                );
                continue;
            }
            if statistics[k].is_nan() {
                // Two samples; or (PERMDISP) no variation of the distances
                // to the centroid within either group, where the reference
                // script sets betadisper's ratio of rounding errors aside.
                suite.holds(
                    case,
                    &format!("{what}: no statistic (STAMP: {}, p = {})", pair.test.statistic, pair.test.p_value),
                    pair.test.statistic.is_nan() && pair.test.p_value.is_nan() && pair.p_value_corrected.is_nan(),
                );
                continue;
            }
            match test {
                CommunityTest::Permanova => {
                    suite.close(
                        case,
                        &format!("{what}: pseudo-F"),
                        pair.test.statistic,
                        statistics[k],
                        STATISTIC,
                    );
                }
                CommunityTest::Anosim => {
                    suite.close(
                        case,
                        &format!("{what}: R"),
                        pair.test.statistic,
                        statistics[k],
                        EXACT,
                    );
                }
                CommunityTest::Permdisp => {
                    check_permdisp_statistic(
                        suite,
                        case,
                        &format!("{what}: F"),
                        pair.test.statistic,
                        statistics[k]);
                }
            }
            suite.close_estimate(
                case,
                &format!("{what}: p"),
                pair.test.p_value,
                exact[k],
                PERMUTATIONS,
            );
            // Holm's correction of STAMP's own p-values, exactly; and
            // against p.adjust of the exact ones: a corrected p-value is one
            // of the p-values times at most the number of tests, so it is
            // within that many times the largest sampling error among them.
            suite.close(case, &format!("{what}: Holm of STAMP's p-values"), pair.p_value_corrected, own[k], EXACT);
            let margin = tested as f64 * widest;
            suite.holds(
                case,
                &format!(
                    "{what}: corrected p: STAMP {}, p.adjust of the exact p-values {} (allowed {margin:.2e})",
                    pair.p_value_corrected, corrected[k]
                ),
                (pair.p_value_corrected - corrected[k]).abs() <= margin,
            );
        }
    });
}

#[test]
fn pairwise_tests_of_groups() {
    let mut suite = Suite::load(FILE);
    check_pairwise(&mut suite, "pairwise_permanova", CommunityTest::Permanova);
    check_pairwise(&mut suite, "pairwise_anosim", CommunityTest::Anosim);
    check_pairwise(&mut suite, "pairwise_permdisp", CommunityTest::Permdisp);
    suite.finish();
}

// ---------------------------------------------------------------- Mantel test

#[test]
fn mantel_test() {
    let mut suite = Suite::load(FILE);
    suite.each("mantel", |suite, case| {
        let (x, y) = (matrix(case, "x"), matrix(case, "y"));
        for (method, name) in [
            (CorrelationMethod::Pearson, "pearson"),
            (CorrelationMethod::Spearman, "spearman"),
        ] {
            let ours = mantel(&x, &y, method, PERMUTATIONS, &mut rng_from_seed(SEED));
            let reference = expected_or_nan(case, name);
            if reference.is_nan() || x.size() < 3 {
                // Distances that do not vary have no correlation (vegan:
                // NA). Two samples have one distance, and no correlation
                // either; vegan's cor refuses them.
                suite.holds(
                    case,
                    &format!(
                        "{name}: no correlation, so no statistic ({})",
                        ours.statistic
                    ),
                    ours.statistic.is_nan() && ours.p_value.is_nan(),
                );
                continue;
            }
            suite.close(
                case,
                &format!("{name} r"),
                ours.statistic,
                reference,
                Tol::new(1e-10, 1e-12),
            );
            // DELIBERATE: the p-value is two-sided, the share of
            // permutations with |r| at least the observed |r| (doc comment
            // of `community::mantel`: "its two-sided p-value ... as
            // scikit-bio does"). vegan's is one-sided
            // ("<method>_p_one_sided" in the reference file); the two-sided
            // one is computed in R from the statistics of vegan's own
            // permutations.
            check_p(
                suite,
                case,
                &format!("{name} two-sided p"),
                ours.p_value,
                &format!("{name}_"),
            );
        }
    });
    suite.finish();
}

// ------------------------------ explanatory variables: PERMANOVA, db-RDA, CCA

enum Column {
    Numbers(Vec<f64>),
    Categories(Vec<String>),
}

fn variables(case: &Case) -> Vec<(String, Column)> {
    case.input_texts("variables")
        .into_iter()
        .zip(case.input_texts("kinds"))
        .map(|(name, kind)| {
            let key = format!("values_{name}");
            let column = if kind == "number" {
                Column::Numbers(case.input_vec(&key))
            } else {
                Column::Categories(case.input_texts(&key))
            };
            (name, column)
        })
        .collect()
}

/// The sorted categories of a variable (the order of R's factor levels).
fn levels(values: &[String]) -> Vec<String> {
    let mut levels = values.to_vec();
    levels.sort();
    levels.dedup();
    levels
}

/// The value of a term's row of vegan's table; `NaN` if vegan left the term
/// out.
fn term_value(case: &Case, name: &str, k: usize) -> f64 {
    case.expected_vec(name).get(k).copied().unwrap_or(f64::NAN)
}

/// The variables as `permanova::Term` asks for them: a number is one
/// column; a category an indicator for each level but the first.
fn terms(case: &Case) -> Vec<Term> {
    variables(case)
        .into_iter()
        .map(|(name, column)| Term {
            name,
            columns: match column {
                Column::Numbers(values) => vec![values],
                Column::Categories(values) => levels(&values)[1..]
                    .iter()
                    .map(|level| {
                        values
                            .iter()
                            .map(|v| f64::from(u8::from(v == level)))
                            .collect()
                    })
                    .collect(),
            },
        })
        .collect()
}

#[test]
fn permanova_of_several_variables() {
    let mut suite = Suite::load(FILE);
    suite.each("permanova_model", |suite, case| {
        let given = matrix(case, "distances");
        let ours = permanova_model(&given, terms(case), PERMUTATIONS, &mut rng_from_seed(SEED));
        if !case.ran() {
            // The variables fit the samples exactly. adonis2 divides by
            // what rounding leaves (an F of 1e31, or -5) and gives a
            // p-value to match (the reference script's refusal message
            // says what); the definition's pseudo-F has nothing below the
            // line. DELIBERATE: STAMP refuses to run the test, saying why.
            suite.holds(
                case,
                &format!(
                    "the variables fit exactly ({:?}): STAMP refuses ({ours:?})",
                    case.refused
                ),
                ours.is_err(),
            );
            return;
        }
        let total = case.expected("total_ss");
        if case.expected("residual_df") == 0.0 {
            // A saturated design: the variables take every degree of
            // freedom of the samples. adonis2 gives the model alone ("No
            // residual component"). DELIBERATE: STAMP refuses to run the
            // test, saying why.
            suite.holds(
                case,
                &format!("no residual degrees of freedom: STAMP refuses ({ours:?})"),
                matches!(&ours, Err(refusal) if refusal.starts_with("PERMANOVA cannot be run: with ")
                    && refusal.contains("no residual degrees of freedom to test")),
            );
            return;
        }
        if case.expected_flag("no_test") || total == 0.0 {
            // No residual degrees of freedom, no variable that varies, or
            // no differences between the samples to account for (which
            // STAMP refuses: nothing varies within the groups).
            suite.holds(
                case,
                &format!("nothing can be tested: no statistics ({ours:?})"),
                match &ours {
                    Ok(tests) => tests
                        .terms
                        .iter()
                        .all(|t| t.statistic.is_nan() && t.p_value.is_nan()),
                    Err(_) => total == 0.0,
                },
            );
            return;
        }
        let ours = match ours {
            Ok(tests) => tests,
            Err(refusal) => {
                suite.holds(
                    case,
                    &format!("the reference tests; STAMP: {refusal}"),
                    false,
                );
                return;
            }
        };
        suite.close(
            case,
            "total sum of squares",
            ours.total_sum_of_squares,
            total,
            STATISTIC,
        );
        suite.holds(
            case,
            "residual degrees of freedom",
            ours.residual_df as f64 == case.expected("residual_df"),
        );
        suite.close(
            case,
            "residual sum of squares",
            ours.residual_sum_of_squares,
            case.expected("residual_ss"),
            STATISTIC,
        );
        // Where the reference script gives the definition, from every order
        // ("..._definition"), it is the reference: vegan gets the p-value
        // wrong when the model fits nearly exactly, or some orders fit
        // exactly, and the degrees of freedom and statistic of a variable
        // whose partner explains nothing (README.md).
        let definition = case.has("p_exact_definition");
        let reference = |field: &str, k: usize| {
            let defined = format!("{field}_definition");
            if case.has(&defined) {
                term_value(case, &defined, k)
            } else {
                term_value(case, field, k)
            }
        };
        for (k, term) in ours.terms.iter().enumerate() {
            let name = &term.name;
            let df = reference("df", k);
            if df.is_nan() || df == 0.0 {
                // A variable that adds nothing to the others (constant, or
                // a combination of them). vegan's table gives it no degrees
                // of freedom and an F of 0/0 written as -Inf or Inf.
                suite.holds(
                    case,
                    &format!("{name} adds nothing: no degrees of freedom, statistic or p-value"),
                    term.df == 0 && term.statistic.is_nan() && term.p_value.is_nan(),
                );
                continue;
            }
            suite.holds(
                case,
                &format!("{name}: degrees of freedom"),
                term.df as f64 == df,
            );
            let ss = reference("ss", k);
            suite.close(
                case,
                &format!("{name}: sum of squares"),
                term.sum_of_squares,
                ss,
                STATISTIC,
            );
            suite.close(case, &format!("{name}: R2"), term.r2, ss / total, STATISTIC);
            if definition {
                check_definition(
                    suite,
                    case,
                    name,
                    (term.statistic, term.p_value),
                    (
                        term_value(case, "statistic_definition", k),
                        term_value(case, "p_exact_definition", k),
                    ),
                );
                continue;
            }
            suite.close(
                case,
                &format!("{name}: pseudo-F"),
                term.statistic,
                term_value(case, "statistic", k),
                STATISTIC,
            );
            check_term_p(suite, case, &format!("{name}: p"), term.p_value, "", k);
        }
    });
    suite.finish();
}

/// A test against the definition, from every order of the samples (the
/// reference script's `definition_by_orders`): `ours` is STAMP's
/// (statistic, p); `reference` the definition's statistic and exact
/// p-value. The definition decides which orders tie with the observed one
/// by what the statistic depends on, not by the computed values, whose
/// rounding grows with the statistic; an order that fits exactly has an
/// infinite statistic, more extreme than any other.
/// DELIBERATE: where some orders fit exactly or the model nearly does, the
/// p-value is the definition's, not vegan's (vegan decides such orders by
/// the sign of a rounding error, and ties by an absolute tolerance that the
/// rounding of a large statistic exceeds).
fn check_definition(
    suite: &mut Suite,
    case: &Case,
    name: &str,
    ours: (f64, f64),
    reference: (f64, f64),
) {
    let (statistic, p) = ours;
    let (definition, p_definition) = reference;
    if definition.is_nan() {
        suite.holds(
            case,
            &format!("{name} adds nothing: no statistic ({statistic}) or p-value ({p})"),
            statistic.is_nan() && p.is_nan(),
        );
        return;
    }
    suite.close(
        case,
        &format!("{name}: pseudo-F of the definition"),
        statistic,
        definition,
        STATISTIC,
    );
    suite.close_estimate(
        case,
        &format!("{name}: p of the definition"),
        p,
        p_definition,
        PERMUTATIONS,
    );
}

/// As `check_p`, for the p-value of term `k` of a list.
fn check_term_p(suite: &mut Suite, case: &Case, what: &str, p: f64, prefix: &str, k: usize) {
    let exact = format!("{prefix}p_exact");
    if case.has(&exact) {
        suite.close_estimate(case, what, p, term_value(case, &exact, k), PERMUTATIONS);
    } else {
        let reference = term_value(case, &format!("{prefix}p_random"), k);
        let n = case.expected("p_random_n") as usize;
        close_estimates(suite, case, what, p, PERMUTATIONS, reference, n);
    }
}

fn constrained_variables(case: &Case) -> Vec<Variable> {
    variables(case)
        .into_iter()
        .map(|(name, column)| Variable {
            name,
            values: match column {
                Column::Numbers(values) => Values::Numbers(values),
                Column::Categories(values) => Values::Categories(values),
            },
        })
        .collect()
}

/// The axes kept for a plot, as in the reference script.
const AXES: usize = 3;

fn check_constrained(
    suite: &mut Suite,
    method: &str,
    fit: fn(&Case, &[Variable]) -> Result<ConstrainedModel, String>,
) {
    suite.each(method, |suite, case| {
        let given = constrained_variables(case);
        let model = fit(case, &given);
        if !case.ran() {
            // vegan: no constrained component (the variables do not vary),
            // no residual component (as many columns as samples allow), an
            // empty sample, or too few samples to fit anything.
            suite.holds(
                case,
                &format!("the reference refuses ({:?}), so does STAMP", case.refused),
                model.is_err(),
            );
            if case.refused.as_deref() == Some("No residual component") {
                // A saturated design. vegan fits the ordination ("overfitted
                // with no unconstrained (residual) component") and its
                // anova declines. DELIBERATE: STAMP refuses the analysis,
                // saying why (with fewer than three samples, that it needs
                // three).
                let input = if method == "db_rda" {
                    "distances"
                } else {
                    "counts"
                };
                let samples = case.input_vecs(input).len();
                let error = model.as_ref().err().cloned().unwrap_or_default();
                suite.holds(
                    case,
                    &format!("a saturated design is refused, saying why ({error})"),
                    if samples >= 3 {
                        error.contains("cannot be run: with ")
                            && error.contains("no residual degrees of freedom to test")
                    } else {
                        error.contains("needs at least 3 samples")
                    },
                );
            }
            return;
        }
        let model = match model {
            Ok(model) => model,
            Err(error) => {
                suite.holds(
                    case,
                    &format!("the reference fits a model; STAMP: {error}"),
                    false,
                );
                return;
            }
        };
        let o = &model.ordination;
        suite.holds(
            case,
            "constrained axes",
            o.constrained_axes as f64 == case.expected("rank"),
        );
        suite.close(
            case,
            "share explained",
            o.explained,
            case.expected("explained"),
            STATISTIC,
        );
        if let Some(adjusted) = o.adjusted {
            // Ezekiel's formula on that share, and vegan's RsquareAdj.
            suite.close(
                case,
                "adjusted R2",
                adjusted,
                case.expected("adjusted"),
                STATISTIC,
            );
            suite.close(
                case,
                "RsquareAdj: R2",
                o.explained,
                case.expected("vegan_r2"),
                STATISTIC,
            );
            suite.close(
                case,
                "RsquareAdj: adjusted R2",
                adjusted,
                case.expected("vegan_adjusted"),
                STATISTIC,
            );
        }
        suite.close_all(
            case,
            "share of an axis",
            &o.axis_fractions,
            &case.expected_vec("fractions"),
            STATISTIC,
        );
        // Site scores in vegan's scaling 1, their scale included; the sign
        // of each axis is arbitrary.
        let sites = case.expected_vecs("sites");
        let plotted = sites[0].len();
        suite.holds(case, "plotted axes", o.positions[0].len() == plotted);
        if o.positions[0].len() != plotted {
            return;
        }
        let scale = largest(sites.iter().flatten().copied());
        let tol = coordinate_tol(scale);
        let signs: Vec<f64> = (0..plotted)
            .map(|k| sign_to(&column(&o.positions, k), &column(&sites, k)))
            .collect();
        for (k, sign) in signs.iter().enumerate() {
            let ours: Vec<f64> = column(&o.positions, k).iter().map(|x| sign * x).collect();
            suite.close_all(
                case,
                &format!("site score on axis {}", k + 1),
                &ours,
                &column(&sites, k),
                tol,
            );
        }
        // Centroids of categories (vegan's "cn" scores, in the same
        // scaling), which the reference names by the place of the variable
        // and of the category among its sorted categories.
        let named = variables(case);
        let (of_variable, of_level) = (
            case.expected_vec("centroid_variable"),
            case.expected_vec("centroid_level"),
        );
        let positions = case.expected_vecs("centroid_positions");
        // vegan gives no centroid to a category whose indicator column
        // repeats those of another variable (nested categories); STAMP
        // draws every category at the centroid of its samples.
        suite.holds(
            case,
            "a centroid for every category",
            o.centroids.len() >= positions.len(),
        );
        for (at, position) in positions.iter().enumerate() {
            let (variable, column) = &named[of_variable[at] as usize];
            let Column::Categories(values) = column else {
                unreachable!("a centroid of a number");
            };
            let category = &levels(values)[of_level[at] as usize];
            let name = format!("{variable} = {category}");
            let Some(centroid) = o
                .centroids
                .iter()
                .find(|c| c.variable == *variable && c.category == *category)
            else {
                suite.holds(case, &format!("a centroid for {name}"), false);
                continue;
            };
            let ours: Vec<f64> = centroid
                .position
                .iter()
                .zip(&signs)
                .map(|(x, s)| s * x)
                .collect();
            suite.close_all(case, &format!("centroid of {name}"), &ours, position, tol);
        }
        // Arrows of numbers: correlations with the constrained axes, and
        // the arrow's end, which STAMP scales like the samples: the
        // correlation times the square root of the eigenvalue.
        let eigenvalues = case.expected_vec("eigenvalues");
        for (at, of_variable) in case.expected_vec("arrow_variable").iter().enumerate() {
            let name = &named[*of_variable as usize].0;
            let Some(arrow) = o.arrows.iter().find(|a| a.name == *name) else {
                suite.holds(case, &format!("an arrow for {name}"), false);
                continue;
            };
            let correlations = &case.expected_vecs("arrow_correlations")[at];
            for (k, &r) in correlations.iter().enumerate().take(plotted) {
                let what = format!("{name}: correlation with axis {}", k + 1);
                suite.close(
                    case,
                    &what,
                    signs[k] * arrow.correlations[k],
                    r,
                    Tol::new(1e-8, 1e-8),
                );
                let what = format!("{name}: arrow on axis {}", k + 1);
                suite.close(
                    case,
                    &what,
                    signs[k] * arrow.position[k],
                    r * eigenvalues[k].sqrt(),
                    coordinate_tol(scale),
                );
            }
        }
        // The permutation tests.
        let tests = model.tests(PERMUTATIONS, &mut rng_from_seed(SEED));
        if case.has("no_residual_component") && case.expected_flag("no_residual_component") {
            // The model fits the data exactly: vegan's anova declines to
            // test it or its variables ("No residual component"), and STAMP
            // refuses to, saying why.
            suite.holds(
                case,
                &format!("no residual component: the tests are refused ({tests:?})"),
                tests.is_err(),
            );
            return;
        }
        let tests = match tests {
            Ok(tests) => tests,
            Err(refusal) => {
                suite.holds(
                    case,
                    &format!("the reference tests; STAMP: {refusal}"),
                    false,
                );
                return;
            }
        };
        suite.holds(
            case,
            "degrees of freedom of the model",
            tests.overall.df as f64 == case.expected("df"),
        );
        if case.has("p_exact_definition") {
            // The definition, from every order (see `check_definition`):
            // some orders fit exactly, the model nearly does, or a
            // variable's partner explains nothing.
            check_definition(
                suite,
                case,
                "the model",
                (tests.overall.statistic, tests.overall.p_value),
                (
                    case.expected("statistic_definition"),
                    case.expected("p_exact_definition"),
                ),
            );
            for (k, test) in tests.variables.iter().enumerate() {
                let df = term_value(case, "term_df_definition", k);
                suite.holds(
                    case,
                    &format!(
                        "{}: degrees of freedom ({} where the definition has {df})",
                        test.name, test.df
                    ),
                    test.df as f64 == df,
                );
                check_definition(
                    suite,
                    case,
                    &test.name,
                    (test.statistic, test.p_value),
                    (
                        term_value(case, "term_statistic_definition", k),
                        term_value(case, "term_p_exact_definition", k),
                    ),
                );
            }
            return;
        }
        suite.close(
            case,
            "pseudo-F of the model",
            tests.overall.statistic,
            case.expected("statistic"),
            STATISTIC,
        );
        check_p(suite, case, "p of the model", tests.overall.p_value, "");
        if given.len() < 2 {
            suite.holds(
                case,
                "one variable: no tests of variables",
                tests.variables.is_empty(),
            );
            return;
        }
        suite.holds(
            case,
            "a test of every variable",
            tests.variables.len() == given.len(),
        );
        for (k, test) in tests.variables.iter().enumerate() {
            let name = &test.name;
            let df = term_value(case, "term_df", k);
            if df.is_nan() || df == 0.0 {
                suite.holds(
                    case,
                    &format!("{name} adds nothing: no degrees of freedom, statistic or p-value"),
                    test.df == 0 && test.statistic.is_nan() && test.p_value.is_nan(),
                );
                continue;
            }
            suite.holds(
                case,
                &format!("{name}: degrees of freedom"),
                test.df as f64 == df,
            );
            suite.close(
                case,
                &format!("{name}: pseudo-F"),
                test.statistic,
                term_value(case, "term_statistic", k),
                STATISTIC,
            );
            check_term_p(suite, case, &format!("{name}: p"), test.p_value, "term_", k);
        }
    });
}

#[test]
fn constrained_ordinations() {
    let mut suite = Suite::load(FILE);
    // db-RDA as vegan's capscale: the axes with negative eigenvalues are
    // left out, and shares are of the positive part.
    check_constrained(&mut suite, "db_rda", |case, variables| {
        constrained::db_rda(&matrix(case, "distances"), variables, AXES)
    });
    check_constrained(&mut suite, "cca", |case, variables| {
        constrained::cca(&case.input_vecs("counts"), variables, AXES)
    });
    suite.finish();
}

// ---------------------------------------------------------------- rarefaction

#[test]
fn rarefaction() {
    let mut suite = Suite::load(FILE);
    suite.each("expected_richness", |suite, case| {
        let counts: Vec<u64> = case.input_vec("counts").iter().map(|c| *c as u64).collect();
        let depths: Vec<u64> = case.input_vec("depths").iter().map(|d| *d as u64).collect();
        let ours = expected_richness(&counts, counts.iter().sum(), &depths);
        // Hurlbert's expectation from its definition, as a product (base
        // R), which is exact to rounding. STAMP takes the product for up to
        // 64 factors and differences of log-factorials beyond, which keep
        // eleven digits or so here.
        let definition = case.expected_vec("richness_definition");
        suite.close_all(
            case,
            "expected features",
            &ours,
            &definition,
            Tol::new(1e-10, 1e-12),
        );
        // vegan's rarefy, which works through differences of
        // log-factorials (lchoose): of the order of a million for samples
        // of millions of sequences, so that their difference keeps ten
        // digits or so; hence 1e-9. Beyond the sample vegan warns and gives
        // the features observed, as STAMP does.
        let vegan = case.expected_vec("richness");
        suite.close_all(
            case,
            "expected features (rarefy)",
            &ours,
            &vegan,
            Tol::new(1e-9, 1e-12),
        );
        // The standard error of that number, from vegan's rarefy(se =
        // TRUE), compared as its square, the variance. The variance is a
        // sum of small differences of probabilities, which vegan takes
        // through log-factorials: the two agree to six digits or so where
        // one feature dominates millions of sequences, and far more
        // closely elsewhere. Where nothing varies (one sequence drawn,
        // which is always one feature; a sample of singletons, every one
        // of which is a new feature) the sum is zero but for rounding of
        // the order of 1e-13 in either program, which a square root
        // would turn into 1e-7; hence the absolute tolerance of 1e-11 on
        // the variance.
        let square = |values: &[f64]| -> Vec<f64> { values.iter().map(|v| v * v).collect() };
        let error = richness_standard_error(&counts, counts.iter().sum(), &depths);
        suite.close_all(
            case,
            "variance of the expected features (rarefy, se squared)",
            &square(&error),
            &square(&case.expected_vec("richness_se")),
            Tol::new(1e-6, 1e-11),
        );
    });
    suite.each("accumulation", |suite, case| {
        let presence = case.input_vecs("presence");
        let (samples, features) = (presence.len(), presence[0].len());
        let absent: Vec<Vec<f64>> = (0..features)
            .map(|f| presence.iter().map(|sample| 1.0 - sample[f]).collect())
            .collect();
        let ours = accumulation(&absent, samples);
        suite.holds(case, "no features in no samples", ours[0] == 0.0);
        if !case.ran() {
            // specaccum: "no actual accumulation since only one site
            // provided". STAMP gives the features of the one sample.
            let found = presence[0].iter().filter(|p| **p > 0.0).count() as f64;
            suite.holds(
                case,
                "one sample: its features",
                ours.len() == 2 && ours[1] == found,
            );
            return;
        }
        suite.close_all(
            case,
            "features in k samples",
            &ours[1..],
            &case.expected_vec("richness"),
            Tol::new(1e-11, 1e-12),
        );
    });
    suite.each("chao2", |suite, case| {
        let presence = case.input_vecs("presence");
        let incidence: Vec<usize> = (0..presence[0].len())
            .map(|f| presence.iter().filter(|sample| sample[f] > 0.0).count())
            .collect();
        let ours = chao2(&incidence, presence.len());
        suite.close(
            case,
            "bias-corrected Chao2",
            ours,
            case.expected("bias_corrected"),
            EXACT,
        );
        if case.expected("q2") == 0.0 {
            suite.close(case, "specpool", ours, case.expected("vegan"), EXACT);
        } else {
            // DELIBERATE: STAMP uses the bias-corrected form throughout
            // (doc comment of `rarefaction::chao2`; docs/design/NEW_FEATURES.md, "both
            // in the bias-corrected form"). vegan's specpool uses the
            // classic form S + (N - 1)/N Q1^2 / (2 Q2) when a feature is
            // found in exactly two samples, which is larger.
            suite.close(
                case,
                "specpool is the classic form",
                case.expected("vegan"),
                case.expected("classic"),
                EXACT,
            );
            suite.holds(
                case,
                "the bias-corrected form is no larger",
                ours <= case.expected("vegan"),
            );
        }
    });
    suite.finish();
}

/// Rarefying: a draw without replacement cannot be compared value by
/// value, so `DRAWS` draws are compared in distribution with what R gives
/// for the hypergeometric distribution: the mean count of every feature
/// (within five standard errors), its variance (within 10%, where the
/// feature is expected five times or more), and the mean number of
/// features found against `rarefy(se = TRUE)` (within five standard
/// errors).
#[test]
fn rarefying_subsample() {
    const DRAWS: usize = 20_000;
    let mut suite = Suite::load(FILE);
    suite.each("subsample", |suite, case| {
        let counts: Vec<u64> = case.input_vec("counts").iter().map(|c| *c as u64).collect();
        let depth = case.input("depth") as u64;
        let total: u64 = counts.iter().sum();
        let mut rng = rng_from_seed(SEED);
        let features = counts.len();
        let (mut sums, mut squares) = (vec![0.0; features], vec![0.0; features]);
        let (mut found, mut valid) = (0.0, true);
        for _ in 0..DRAWS {
            let drawn = subsample(&counts, depth, &mut rng);
            valid &= drawn.len() == features
                && drawn.iter().sum::<u64>() == depth.min(total)
                && drawn.iter().zip(&counts).all(|(d, c)| d <= c);
            for (f, &d) in drawn.iter().enumerate() {
                sums[f] += d as f64;
                squares[f] += (d * d) as f64;
            }
            found += drawn.iter().filter(|d| **d > 0).count() as f64;
        }
        suite.holds(
            case,
            "every draw has the depth asked for, of sequences the sample has",
            valid,
        );
        let n = DRAWS as f64;
        let (means, variances) = (case.expected_vec("mean"), case.expected_vec("variance"));
        for f in 0..features {
            let mean = sums[f] / n;
            let margin = 5.0 * (variances[f] / n).sqrt() + 1e-12;
            suite.holds(
                case,
                &format!(
                    "feature {}: mean count {mean}, expected {} (allowed {margin:.2e})",
                    f + 1,
                    means[f]
                ),
                (mean - means[f]).abs() <= margin,
            );
            if means[f] >= 5.0 && variances[f] > 0.0 {
                let variance = (squares[f] - n * mean * mean) / (n - 1.0);
                suite.close(
                    case,
                    &format!("feature {}: variance of the count", f + 1),
                    variance,
                    variances[f],
                    Tol::rel(0.1),
                );
            }
        }
        let margin = 5.0 * case.expected("richness_se") / n.sqrt() + 1e-12;
        let richness = found / n;
        suite.holds(
            case,
            &format!(
                "mean features found {richness}, expected {} (allowed {margin:.2e})",
                case.expected("richness")
            ),
            (richness - case.expected("richness")).abs() <= margin,
        );
    });
    suite.finish();
}

// ------------------------------------------------- a real data set: glaciers

/// The 158 glacier-fed stream samples of `examples/GlacierFedStreams` as
/// families, read and tabled by STAMP (unclassified sequences count in the
/// total of a sample but are not a feature, STAMP's default); R builds the
/// same table from the same file in `cases_community.R`.
struct Glacier {
    table: CommunityTable,
    sample: HashMap<String, usize>,
    bray_curtis: DistanceMatrix,
}

fn glacier() -> Glacier {
    let path = format!(
        "{}/../../examples/GlacierFedStreams/glacier_streams.spf.gz",
        env!("CARGO_MANIFEST_DIR")
    );
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    // The profile is kept gzip-compressed.
    let text =
        stamp_core::text::decode(&stamp_core::text::decompress(&bytes).unwrap()).into_owned();
    let tree = ProfileTree::read(&text).unwrap();
    let names: Vec<&str> = tree.sample_names().iter().map(String::as_str).collect();
    let profile = tree
        .profile(&names, None, "Family", Unclassified::ProportionsOnly)
        .unwrap();
    let table = CommunityTable::new(
        &profile,
        Normalisation::Proportions,
        &mut rng_from_seed(SEED),
    )
    .unwrap();
    let sample = profile
        .sample_names
        .iter()
        .enumerate()
        .map(|(i, name)| (name.clone(), i))
        .collect();
    let bray_curtis = table.distances(Distance::BrayCurtis);
    Glacier {
        table,
        sample,
        bray_curtis,
    }
}

impl Glacier {
    /// Where STAMP has the samples a case names.
    fn samples(&self, case: &Case) -> Vec<usize> {
        case.input_texts("samples")
            .iter()
            .map(|name| {
                *self
                    .sample
                    .get(name)
                    .unwrap_or_else(|| panic!("STAMP has no sample '{name}'"))
            })
            .collect()
    }

    /// The Bray-Curtis distances between the samples of a case.
    fn distances(&self, case: &Case) -> DistanceMatrix {
        let samples = self.samples(case);
        DistanceMatrix::from_fn(samples.len(), |i, j| {
            self.bray_curtis.get(samples[i], samples[j])
        })
    }
}

/// The permutations of STAMP's tests of the glacier data, where the
/// reference's p-values are themselves from 199 to 9,999 permutations.
const GLACIER_PERMUTATIONS: usize = 9_999;

/// PERMANOVA, ANOSIM and PERMDISP of one grouping of the glacier samples
/// against `groups_ref` of the reference script.
fn check_glacier_groups(
    suite: &mut Suite,
    glacier: &Glacier,
    case: &Case,
    blocks: Option<&[usize]>,
) {
    let given = glacier.distances(case);
    let groups = indices(case, "groups");
    let count = groups.iter().copied().max().map_or(0, |g| g + 1);
    let reference_n = case.expected("permutations") as usize;
    for (test, name) in [
        (CommunityTest::Permanova, "permanova"),
        (CommunityTest::Anosim, "anosim"),
        (CommunityTest::Permdisp, "permdisp"),
    ] {
        let mut run = test.start_within(&given, &groups, GLACIER_PERMUTATIONS, None, blocks);
        let ours = match run.advance(&mut rng_from_seed(SEED), &mut |_, _| Control::Continue) {
            Step::Done(result) => result,
            Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
        };
        let p = case.expected(&format!("{name}_p"));
        match test {
            CommunityTest::Permanova => {
                suite.close(
                    case,
                    "pseudo-F",
                    ours.statistic,
                    case.expected(name),
                    STATISTIC,
                );
                let r2 = permanova_r2(ours.statistic, groups.len(), count);
                suite.close(case, "R2", r2, case.expected("permanova_r2"), STATISTIC);
                close_estimates(
                    suite,
                    case,
                    "PERMANOVA p",
                    ours.p_value,
                    GLACIER_PERMUTATIONS,
                    p,
                    reference_n,
                );
            }
            CommunityTest::Anosim => {
                // Ranks of thousands of distances: the statistic does not
                // depend on the last digits of the distances unless two of
                // them differ only there.
                suite.close(
                    case,
                    "ANOSIM R",
                    ours.statistic,
                    case.expected(name),
                    STATISTIC,
                );
                close_estimates(
                    suite,
                    case,
                    "ANOSIM p",
                    ours.p_value,
                    GLACIER_PERMUTATIONS,
                    p,
                    reference_n,
                );
            }
            CommunityTest::Permdisp => {
                check_permdisp_statistic(
                    suite,
                    case,
                    "PERMDISP F",
                    ours.statistic,
                    case.expected(name),
                );
                // DELIBERATE: the p-value of moving samples between groups
                // (see `check_one_way`), against the same in R.
                let n = case.expected("groupings") as usize;
                close_estimates(
                    suite,
                    case,
                    "PERMDISP p",
                    ours.p_value,
                    GLACIER_PERMUTATIONS,
                    p,
                    n,
                );
            }
        }
    }
}

#[test]
fn glacier_data_set() {
    let glacier = glacier();
    let mut suite = Suite::load(FILE);
    suite.each("glacier_alpha", |suite, case| {
        let samples = glacier.samples(case);
        for (metric, name) in [
            (AlphaMetric::Observed, "observed"),
            (AlphaMetric::Shannon, "shannon"),
            (AlphaMetric::Simpson, "simpson"),
        ] {
            let all = alpha_values(&glacier.table, metric);
            let ours: Vec<f64> = samples.iter().map(|&s| all[s]).collect();
            suite.close_all(case, name, &ours, &case.expected_vec(name), EXACT);
        }
    });
    suite.each("glacier_distances", |suite, case| {
        let samples = glacier.samples(case);
        for (metric, name) in [
            (Distance::BrayCurtis, "bray_curtis"),
            (Distance::Jaccard, "jaccard"),
            (Distance::Sorensen, "sorensen"),
            (Distance::Euclidean, "euclidean"),
        ] {
            let matrix = glacier.table.distances(metric);
            // The pairs in the order of R's `dist`.
            let mut ours = Vec::new();
            for (i, &a) in samples.iter().enumerate() {
                for &b in &samples[i + 1..] {
                    ours.push(matrix.get(a, b));
                }
            }
            suite.close_all(case, name, &ours, &case.expected_vec(name), EXACT);
        }
    });
    suite.each("glacier_pcoa", |suite, case| {
        let Some(ours) = pcoa(&glacier.distances(case)) else {
            suite.holds(case, "an ordination", false);
            return;
        };
        // DELIBERATE: shares of the positive eigenvalues (see
        // `principal_coordinates`).
        let fractions = case.expected_vec("fractions");
        suite.close_all(
            case,
            "share of the variation",
            &ours.variance_fractions,
            &fractions,
            STATISTIC,
        );
        let points = case.expected_vecs("points");
        let three: Vec<Vec<f64>> = ours.positions.iter().map(|p| p[..3].to_vec()).collect();
        check_layout(suite, case, &three, &points, true);
    });
    suite.each("glacier_groups", |suite, case| {
        check_glacier_groups(suite, &glacier, case, None)
    });
    suite.each("glacier_paired", |suite, case| {
        let blocks = indices(case, "blocks");
        suite.holds(
            case,
            "two samples of every glacier",
            blocks.len() as f64 == 2.0 * case.expected("pairs"),
        );
        check_glacier_groups(suite, &glacier, case, Some(&blocks));
    });
    suite.each("glacier_pairwise", |suite, case| {
        let given = glacier.distances(case);
        let groups = indices(case, "groups");
        let (first, second) = (case.expected_vec("first"), case.expected_vec("second"));
        for (test, name) in [
            (CommunityTest::Permanova, "permanova"),
            (CommunityTest::Anosim, "anosim"),
            (CommunityTest::Permdisp, "permdisp"),
        ] {
            let mut run = PairwiseRun::of(test, &groups, GLACIER_PERMUTATIONS);
            let ours = match run.advance(&given, &mut rng_from_seed(SEED), &mut |_, _| {
                Control::Continue
            }) {
                Step::Done(tests) => tests,
                Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
            };
            suite.holds(case, "every pair of ranges", ours.len() == first.len());
            if ours.len() != first.len() {
                continue;
            }
            let statistics = case.expected_vec(name);
            let p = case.expected_vec(&format!("{name}_p"));
            let corrected = case.expected_vec(&format!("{name}_p_holm"));
            let reference_n = if test == CommunityTest::Permdisp {
                case.expected("groupings")
            } else {
                case.expected("permutations")
            };
            // The margin of `close_estimates`, and the widest of them: a
            // corrected p-value is one of the p-values times at most the
            // number of pairs.
            let margin = |p: f64| {
                let (n, m) = (GLACIER_PERMUTATIONS as f64, reference_n);
                5.0 * (p * (1.0 - p) * (1.0 / n + 1.0 / m)).sqrt() + 2.0 / n + 2.0 / m
            };
            let widest = p.iter().map(|p| margin(*p)).fold(0.0, f64::max);
            let own = holm(&ours.iter().map(|t| t.test.p_value).collect::<Vec<_>>());
            for (k, pair) in ours.iter().enumerate() {
                let what = format!("{name}, ranges {} and {}", pair.first + 1, pair.second + 1);
                suite.holds(
                    case,
                    &format!("{what}: the pair the reference has"),
                    pair.first == first[k] as usize && pair.second == second[k] as usize,
                );
                match test {
                    CommunityTest::Permdisp => {
                        check_permdisp_statistic(
                            suite,
                            case,
                            &what,
                            pair.test.statistic,
                            statistics[k],
                        );
                    }
                    _ => suite.close(case, &what, pair.test.statistic, statistics[k], STATISTIC),
                }
                suite.holds(
                    case,
                    &format!(
                        "{what}: p: STAMP {}, the reference {} (allowed {:.2e})",
                        pair.test.p_value,
                        p[k],
                        margin(p[k])
                    ),
                    (pair.test.p_value - p[k]).abs() <= margin(p[k]),
                );
                suite.close(
                    case,
                    &format!("{what}: Holm of STAMP's p-values"),
                    pair.p_value_corrected,
                    own[k],
                    EXACT,
                );
                let allowed = p.len() as f64 * widest;
                suite.holds(
                    case,
                    &format!(
                        "{what}: corrected p: STAMP {}, the reference {} (allowed {allowed:.2e})",
                        pair.p_value_corrected, corrected[k]
                    ),
                    (pair.p_value_corrected - corrected[k]).abs() <= allowed,
                );
            }
        }
    });
    suite.each("glacier_mantel", |suite, case| {
        let x = glacier.distances(case);
        let values = case.input_vec("values");
        let y = DistanceMatrix::from_fn(values.len(), |i, j| (values[i] - values[j]).abs());
        let n = case.expected("permutations") as usize;
        for (method, name) in [
            (CorrelationMethod::Pearson, "pearson"),
            (CorrelationMethod::Spearman, "spearman"),
        ] {
            let ours = mantel(
                &x,
                &y,
                method,
                GLACIER_PERMUTATIONS,
                &mut rng_from_seed(SEED),
            );
            suite.close(
                case,
                &format!("{name} r"),
                ours.statistic,
                case.expected(name),
                Tol::new(1e-9, 1e-12),
            );
            // DELIBERATE: two-sided (see `mantel_test`).
            let p = case.expected(&format!("{name}_p"));
            close_estimates(
                suite,
                case,
                &format!("{name} two-sided p"),
                ours.p_value,
                GLACIER_PERMUTATIONS,
                p,
                n,
            );
        }
    });
    suite.each("glacier_model", |suite, case| {
        let given = glacier.distances(case);
        let n = case.expected("permutations") as usize;
        let ours = permanova_model(
            &given,
            terms(case),
            GLACIER_PERMUTATIONS,
            &mut rng_from_seed(SEED),
        )
        .expect("the glacier data leave residual variation");
        suite.close(
            case,
            "total sum of squares",
            ours.total_sum_of_squares,
            case.expected("total_ss"),
            STATISTIC,
        );
        suite.close(
            case,
            "residual sum of squares",
            ours.residual_sum_of_squares,
            case.expected("residual_ss"),
            STATISTIC,
        );
        suite.holds(
            case,
            "residual degrees of freedom",
            ours.residual_df as f64 == case.expected("residual_df"),
        );
        for (k, term) in ours.terms.iter().enumerate() {
            let name = &term.name;
            suite.holds(
                case,
                &format!("{name}: degrees of freedom"),
                term.df as f64 == term_value(case, "df", k),
            );
            suite.close(
                case,
                &format!("{name}: sum of squares"),
                term.sum_of_squares,
                term_value(case, "ss", k),
                STATISTIC,
            );
            suite.close(
                case,
                &format!("{name}: R2"),
                term.r2,
                term_value(case, "r2", k),
                STATISTIC,
            );
            suite.close(
                case,
                &format!("{name}: pseudo-F"),
                term.statistic,
                term_value(case, "statistic", k),
                STATISTIC,
            );
            let p = term_value(case, "p", k);
            close_estimates(
                suite,
                case,
                &format!("{name}: p"),
                term.p_value,
                GLACIER_PERMUTATIONS,
                p,
                n,
            );
        }
        // db-RDA of the same model (capscale).
        let model = match constrained::db_rda(&given, &constrained_variables(case), AXES) {
            Ok(model) => model,
            Err(error) => {
                suite.holds(
                    case,
                    &format!("the reference fits a db-RDA; STAMP: {error}"),
                    false,
                );
                return;
            }
        };
        let o = &model.ordination;
        suite.holds(
            case,
            "db-RDA: constrained axes",
            o.constrained_axes as f64 == case.expected("dbrda_rank"),
        );
        suite.close(
            case,
            "db-RDA: share explained",
            o.explained,
            case.expected("dbrda_explained"),
            STATISTIC,
        );
        let adjusted = o.adjusted.unwrap_or(f64::NAN);
        suite.close(
            case,
            "db-RDA: adjusted R2",
            adjusted,
            case.expected("dbrda_adjusted"),
            STATISTIC,
        );
        let fractions = case.expected_vec("dbrda_fractions");
        suite.close_all(
            case,
            "db-RDA: share of an axis",
            &o.axis_fractions,
            &fractions,
            STATISTIC,
        );
        let sites = case.expected_vecs("dbrda_sites");
        let tol = coordinate_tol(largest(sites.iter().flatten().copied()));
        for k in 0..AXES {
            let (a, b) = (column(&o.positions, k), column(&sites, k));
            let sign = sign_to(&a, &b);
            let a: Vec<f64> = a.iter().map(|x| sign * x).collect();
            suite.close_all(
                case,
                &format!("db-RDA: site score on axis {}", k + 1),
                &a,
                &b,
                tol,
            );
        }
        let tests = model
            .tests(n, &mut rng_from_seed(SEED))
            .expect("the glacier data leave residual variation");
        suite.holds(
            case,
            "db-RDA: degrees of freedom",
            tests.overall.df as f64 == case.expected("dbrda_df"),
        );
        let f = case.expected("dbrda_statistic");
        suite.close(
            case,
            "db-RDA: pseudo-F of the model",
            tests.overall.statistic,
            f,
            STATISTIC,
        );
        close_estimates(
            suite,
            case,
            "db-RDA: p of the model",
            tests.overall.p_value,
            n,
            case.expected("dbrda_p"),
            n,
        );
        for (k, test) in tests.variables.iter().enumerate() {
            let name = &test.name;
            let df = term_value(case, "dbrda_term_df", k);
            suite.holds(
                case,
                &format!("db-RDA, {name}: degrees of freedom"),
                test.df as f64 == df,
            );
            let f = term_value(case, "dbrda_term_statistic", k);
            suite.close(
                case,
                &format!("db-RDA, {name}: pseudo-F"),
                test.statistic,
                f,
                STATISTIC,
            );
            let p = term_value(case, "dbrda_term_p", k);
            close_estimates(
                suite,
                case,
                &format!("db-RDA, {name}: p"),
                test.p_value,
                n,
                p,
                n,
            );
        }
    });
    suite.finish();
}

/// Every method with reference cases is compared by a test above.
#[test]
fn every_reference_method_is_tested() {
    const TESTED: &[&str] = &[
        "alpha_diversity",
        "distance_bray_curtis",
        "distance_jaccard",
        "distance_sorensen",
        "distance_euclidean",
        "pcoa",
        "pca",
        "nmds",
        "permanova",
        "anosim",
        "permdisp",
        "permanova_within_blocks",
        "anosim_within_blocks",
        "permdisp_within_blocks",
        "pairwise_permanova",
        "pairwise_anosim",
        "pairwise_permdisp",
        "mantel",
        "permanova_model",
        "db_rda",
        "cca",
        "expected_richness",
        "accumulation",
        "chao2",
        "subsample",
        "glacier_alpha",
        "glacier_distances",
        "glacier_pcoa",
        "glacier_groups",
        "glacier_paired",
        "glacier_pairwise",
        "glacier_mantel",
        "glacier_model",
    ];
    let suite = Suite::load(FILE);
    let missing: Vec<&str> = suite
        .cases
        .iter()
        .map(|c| c.method.as_str())
        .filter(|m| !TESTED.contains(m))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert!(
        missing.is_empty(),
        "reference cases that no test compares: {missing:?}"
    );
}
