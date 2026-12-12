//! The methods whose best trusted source is a Python package: the
//! studentized range distribution and the tests built on it (SciPy; R's
//! `ptukey` is good to four or five digits only), the Sidak correction
//! (statsmodels), the rules for when a rank test is exact (SciPy, which
//! STAMP follows), the Friedman test and correlations (SciPy), ANCOM, the
//! centred log ratio and principal coordinates (scikit-bio) and
//! hierarchical clustering (SciPy).
//!
//! The expected values are in `tests/reference/values/python.json`,
//! written by `tests/reference/cases_python.py`; the file names the version
//! of every package, and a failure message repeats them with the call.
//! Each method is run on ordinary data, on too few samples, on data that
//! break its requirements and on data with extreme outliers (see
//! `reference_support`); the grids of a distribution function are exempt.
//!
//! Where STAMP deliberately differs from the reference, the comparison
//! says so in a comment that starts `DELIBERATE` and names where STAMP
//! documents it.

mod reference_support;

use reference_support::{Case, Suite, Tol};
use stamp_core::stats::ancom;
use stamp_core::stats::cluster::{cluster, cluster_distances, Dendrogram, Linkage};
use stamp_core::stats::co_occurrence::co_occurrence;
use stamp_core::stats::correction::Correction;
use stamp_core::stats::correlation::{correlation_p_value, CorrelationMethod};
use stamp_core::stats::dist;
use stamp_core::stats::diversity::{self, centred_log_ratio, Distance, DistanceMatrix};
use stamp_core::stats::multi_group::MultiGroupTest;
use stamp_core::stats::post_hoc::{PostHocP, PostHocTest};
use stamp_core::stats::rng_from_seed;
use stamp_core::stats::two_group;
use std::collections::BTreeSet;

const FILE: &str = "python.json";
/// p-values and statistics computed in closed form.
const EXACT: Tol = Tol::new(1e-9, 1e-13);
const COVERAGES: [(f64, &str); 3] = [(0.90, "ci90"), (0.95, "ci95"), (0.99, "ci99")];

/// The studentized range distribution function, against SciPy and against
/// the closed form for two groups. STAMP integrates a tabulated range
/// distribution of normal values (cubic interpolation, step 1/128) over the
/// distribution of the standard deviation by Gauss-Legendre quadrature.
/// Its largest error on the grid, from 5 to 20000 degrees of freedom and
/// for up to 100 groups, is 6.5e-9 (2e-9 for up to 50 groups, bar one
/// point); SciPy itself is good to about 2e-11 there (checked by an
/// independent quadrature). Outside that region STAMP is less accurate, and
/// those comparisons fail: see `studentized_range_distribution`.
const RANGE_CDF: Tol = Tol::new(0.0, 1e-8);
/// Its quantiles (relative): the error of the distribution function
/// divided by the density, largest far in the tail (2.2e-7 at 99.9% for
/// 100 groups).
const RANGE_PPF: Tol = Tol::new(3e-7, 0.0);
/// p-values of the tests that use the studentized range: the error of the
/// distribution function.
const RANGE_P: Tol = Tol::new(0.0, 1e-8);
/// Limits of their confidence intervals, as a share of the width of the
/// interval (the error of the quantile).
const RANGE_CI: f64 = 3e-7;

fn slices(groups: &[Vec<f64>]) -> Vec<&[f64]> {
    groups.iter().map(Vec::as_slice).collect()
}

/// True if a test declined to answer: an undefined p-value, or p = 1.
fn declined(p: f64) -> bool {
    p.is_nan() || p == 1.0
}

#[test]
fn studentized_range_distribution() {
    let mut suite = Suite::load(FILE);
    // Two groups: the range of two means is |t| * sqrt(2), so the
    // distribution is Student's t, which SciPy computes to full precision.
    //
    // NOT DELIBERATE, left failing: (1) for two groups and three degrees of
    // freedom or fewer STAMP is off by up to 2.3e-5 at small q (the table
    // of the range of normal values is interpolated near zero as if the
    // function were even there, which it is not for two groups); (2) above
    // 25000 degrees of freedom STAMP takes the standard error as known,
    // an error of 1e-5 at 30000 (SciPy does the same from 100000 on, 3e-6);
    // (3) at 1.5 degrees of freedom the 99.9% quantile is off by up to
    // 3.5e-5 (relative) for 100 groups.
    suite.each("studentized_range_two_groups", |suite, case| {
        let df = case.input("df");
        let (cdf, sf) = (case.expected_vec("cdf"), case.expected_vec("sf"));
        for (i, q) in case.input_vec("q").into_iter().enumerate() {
            let ours = dist::studentized_range_cdf(q, 2.0, df);
            suite.close(case, &format!("cdf at q = {q}"), ours, cdf[i], RANGE_CDF);
            suite.close(
                case,
                &format!("upper tail at q = {q}"),
                1.0 - ours,
                sf[i],
                RANGE_CDF,
            );
        }
        let quantiles = case.expected_vec("q");
        for (i, p) in case.input_vec("p").into_iter().enumerate() {
            let ours = dist::studentized_range_ppf(p, 2.0, df);
            suite.close(
                case,
                &format!("quantile at p = {p}"),
                ours,
                quantiles[i],
                RANGE_PPF,
            );
        }
    });
    suite.each("studentized_range_cdf", |suite, case| {
        let (k, df) = (case.input("k"), case.input("df"));
        let (cdf, sf) = (case.expected_vec("cdf"), case.expected_vec("sf"));
        for (i, q) in case.input_vec("q").into_iter().enumerate() {
            let ours = dist::studentized_range_cdf(q, k, df);
            suite.close(case, &format!("cdf at q = {q}"), ours, cdf[i], RANGE_CDF);
            suite.close(
                case,
                &format!("upper tail at q = {q}"),
                1.0 - ours,
                sf[i],
                RANGE_CDF,
            );
        }
    });
    suite.each("studentized_range_ppf", |suite, case| {
        let (k, df) = (case.input("k"), case.input("df"));
        let quantiles = case.expected_vec("q");
        for (i, p) in case.input_vec("p").into_iter().enumerate() {
            let ours = dist::studentized_range_ppf(p, k, df);
            suite.close(
                case,
                &format!("quantile at p = {p}"),
                ours,
                quantiles[i],
                RANGE_PPF,
            );
        }
    });
    suite.finish();
}

/// p-value, difference and limits of each pair the reference lists.
fn post_hoc(
    case: &Case,
    test: PostHocTest,
    coverage: f64,
) -> Result<Vec<(f64, f64, f64, f64)>, String> {
    let groups = case.input_vecs("groups");
    let names: Vec<String> = (1..=groups.len()).map(|i| format!("g{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let result = test
        .run(&slices(&groups), coverage, &names)
        .map_err(|e| e.to_string())?;
    case.input_vecs("pairs")
        .iter()
        .map(|pair| {
            let label = format!("g{} : g{}", pair[0], pair[1]);
            let found = result
                .comparisons
                .iter()
                .find(|c| c.label == label)
                .ok_or_else(|| format!("no comparison '{label}'"))?;
            let PostHocP::Value(p) = found.p_value;
            Ok((p, found.effect_size, found.lower_ci, found.upper_ci))
        })
        .collect()
}

/// Tukey-Kramer or Games-Howell against `scipy.stats.tukey_hsd`.
fn check_studentized_post_hoc(suite: &mut Suite, method: &str, test: PostHocTest) {
    suite.each(method, |suite, case| {
        let groups = case.input_vecs("groups");
        let ours = match post_hoc(case, test, 0.95) {
            Ok(ours) => ours,
            Err(message) => {
                suite.holds(case, &format!("STAMP gave an error: {message}"), false);
                return;
            }
        };
        if !case.ran() {
            // SciPy takes no group of a single sample. Tukey-Kramer has an
            // answer there (the pooled variance comes from the other
            // groups; compared with R in reference_features.rs) unless
            // every group is single; Games-Howell has none for the pairs
            // with the single sample.
            let single = |k: usize| {
                let pair = &case.input_vecs("pairs")[k];
                groups[pair[0] as usize - 1].len() < 2 || groups[pair[1] as usize - 1].len() < 2
            };
            let degrees = groups.iter().map(Vec::len).sum::<usize>() - groups.len();
            for (k, (p, ..)) in ours.iter().enumerate() {
                let fine = if test == PostHocTest::TukeyKramer {
                    if degrees == 0 {
                        declined(*p)
                    } else {
                        (0.0..=1.0).contains(p)
                    }
                } else if single(k) {
                    declined(*p)
                } else {
                    (0.0..=1.0).contains(p)
                };
                suite.holds(
                    case,
                    &format!("pair {k} with a group of one sample: p = {p}"),
                    fine,
                );
            }
            return;
        }
        let (p, d) = (
            case.expected_vec("p"),
            case.expected_vec("difference_i_minus_j"),
        );
        let constant = |g: &[f64]| g.iter().all(|v| *v == g[0]);
        let every_group_constant = groups.iter().all(|g| constant(g));
        // Which pairs STAMP gives a made-up variance of 1e-6: every pair of
        // Tukey-Kramer when no group varies, and a pair of Games-Howell in
        // which a group does not vary.
        let no_variance = |k: usize| {
            let pair = &case.input_vecs("pairs")[k];
            let (a, b) = (&groups[pair[0] as usize - 1], &groups[pair[1] as usize - 1]);
            if test == PostHocTest::TukeyKramer {
                every_group_constant
            } else {
                constant(a) && constant(b)
            }
        };
        for (k, (ours_p, ours_d, ..)) in ours.iter().enumerate() {
            suite.close(
                case,
                &format!("difference of pair {k}"),
                *ours_d,
                d[k],
                EXACT,
            );
            if no_variance(k) {
                // DELIBERATE: no variation within the groups compared, so
                // the variance is set to 1e-6 (the notes "degenerate case:
                // within group variance is zero; set to 1e-6" and "two
                // groups with zero variance; variance set to 1e-6" of
                // post_hoc.rs): a difference is then certain (SciPy: 0 or
                // NaN), and no difference is no evidence (SciPy: NaN).
                let wanted = if d[k] != 0.0 {
                    *ours_p < 1e-6
                } else {
                    *ours_p == 1.0
                };
                suite.holds(
                    case,
                    &format!("pair {k} of constant groups: p = {ours_p} (SciPy {})", p[k]),
                    wanted,
                );
            } else {
                suite.close(case, &format!("p of pair {k}"), *ours_p, p[k], RANGE_P);
            }
        }
        for (coverage, name) in COVERAGES {
            let Ok(ours) = post_hoc(case, test, coverage) else {
                continue;
            };
            for (k, limits) in case.expected_vecs(name).iter().enumerate() {
                if no_variance(k) {
                    continue;
                }
                let tol = Tol::new(0.0, RANGE_CI * (limits[1] - limits[0]));
                suite.close(
                    case,
                    &format!("{name} lower of pair {k}"),
                    ours[k].2,
                    limits[0],
                    tol,
                );
                suite.close(
                    case,
                    &format!("{name} upper of pair {k}"),
                    ours[k].3,
                    limits[1],
                    tol,
                );
            }
        }
    });
}

#[test]
fn studentized_range_post_hoc_tests() {
    let mut suite = Suite::load(FILE);
    check_studentized_post_hoc(&mut suite, "tukey_kramer", PostHocTest::TukeyKramer);
    check_studentized_post_hoc(&mut suite, "games_howell", PostHocTest::GamesHowell);
    suite.finish();
}

#[test]
fn sidak_correction() {
    let mut suite = Suite::load(FILE);
    suite.each("sidak", |suite, case| {
        let p = case.input_vec("p");
        let ours = Correction::Sidak
            .correct(&p, 0.05, &mut rng_from_seed(0))
            .values;
        // statsmodels computes -expm1(n * log1p(-p)), as STAMP does, which
        // keeps a p-value far below 1e-16 (the textbook 1 - (1 - p)^n gives
        // zero there). The two differ only in the last digits of the
        // library functions.
        suite.close_all(
            case,
            "adjusted",
            &ours,
            &case.expected_vec("adjusted"),
            Tol::new(1e-14, 0.0),
        );
        // The textbook form agrees where it has the digits: its error is
        // the rounding of 1 - p, up to 1.1e-16 * n.
        let n = p.len() as f64;
        for (i, textbook) in case.expected_vec("textbook").into_iter().enumerate() {
            suite.close(
                case,
                &format!("textbook[{i}]"),
                ours[i],
                textbook,
                Tol::new(0.0, 2.3e-16 * n),
            );
        }
    });
    suite.finish();
}

#[test]
fn rank_tests_follow_scipys_choice_of_method() {
    let mut suite = Suite::load(FILE);
    suite.each("mann_whitney", |suite, case| {
        let (a, b) = (case.input_vec("group1"), case.input_vec("group2"));
        let out = two_group::mann_whitney(&a, &b, 0.95, 200, &mut rng_from_seed(1));
        if a.is_empty() || b.is_empty() {
            // SciPy: NaN.
            suite.holds(
                case,
                "an empty group: declined",
                out.two_sided == 1.0 && !out.note.is_empty(),
            );
            return;
        }
        let (two, greater) = (case.expected("p_two_sided"), case.expected("p_greater"));
        if two.is_nan() {
            // Every value the same: the normal approximation has no
            // variance. SciPy gives NaN for the two-sided p-value and 1 for
            // the one-sided one; STAMP gives 1 for both.
            suite.holds(
                case,
                "no variation at all: p = 1",
                out.two_sided == 1.0 && out.one_sided == 1.0,
            );
            return;
        }
        // The exact distribution when there are no ties and a group has
        // eight values or fewer, otherwise the normal approximation with
        // the corrections for ties and continuity: where the two differ,
        // agreement with SciPy's default shows STAMP made the same choice.
        suite.close(case, "two-sided p", out.two_sided, two, EXACT);
        suite.close(case, "one-sided p", out.one_sided, greater, EXACT);
        let other = case.expected(if case.expected_flag("exact") {
            "p_two_sided_asymptotic"
        } else {
            "p_two_sided_exact"
        });
        if (other - two).abs() > 1e-6 {
            suite.holds(
                case,
                "the p-value is not that of the method SciPy did not choose",
                (out.two_sided - other).abs() > 1e-7,
            );
        }
    });
    suite.each("wilcoxon_signed_rank", |suite, case| {
        let (a, b) = (case.input_vec("group1"), case.input_vec("group2"));
        let out = two_group::wilcoxon_signed_rank(&a, &b, 0.95, 200, &mut rng_from_seed(1));
        let differing = case.expected("pairs_that_differ") as usize;
        if a.len() < 2 {
            // DELIBERATE: SciPy answers for a single pair (p = 1). STAMP
            // asks for two pairs ("degenerate case" note; a single pair
            // can only give p = 1).
            suite.holds(
                case,
                "a single pair: p = 1 with a note",
                out.two_sided == 1.0 && !out.note.is_empty(),
            );
            return;
        }
        if differing == 0 {
            suite.holds(
                case,
                "no pair differs: p = 1",
                out.two_sided == 1.0 && case.expected("p_two_sided") == 1.0,
            );
            return;
        }
        let scipy_exact =
            case.expected_flag("used_exact") || case.expected_flag("used_permutation");
        let stamp_exact = differing <= 50;
        let (two, greater) = if stamp_exact == scipy_exact {
            // The same choice as SciPy's default: the exact distribution
            // (by counting every assignment of signs when there are ties or
            // zeros and 13 pairs or fewer), or the normal approximation
            // without a continuity correction.
            ("p_two_sided", "p_greater")
        } else if case.has("p_two_sided_all_signs") {
            // DELIBERATE: with ties or pairs that do not differ, SciPy's
            // default is exact only up to 13 pairs and then falls back on
            // the normal approximation; STAMP stays exact, ties included,
            // for 50 pairs that differ or fewer (documented on
            // `signed_rank_tails` in two_group.rs, and compared with R's
            // exactRankTests in reference_features.rs). The reference is
            // SciPy's permutation method over every assignment of signs.
            ("p_two_sided_all_signs", "p_greater_all_signs")
        } else {
            // DELIBERATE: SciPy counts the pairs that do not differ when it
            // decides that there are more than 50 pairs; STAMP leaves them
            // out first (same documentation). The reference is SciPy's
            // exact method on the pairs that differ, which have no ties.
            (
                "p_two_sided_exact_of_differing",
                "p_greater_exact_of_differing",
            )
        };
        suite.close(case, two, out.two_sided, case.expected(two), EXACT);
        suite.close(case, greater, out.one_sided, case.expected(greater), EXACT);
    });
    suite.finish();
}

#[test]
fn friedman_test() {
    let mut suite = Suite::load(FILE);
    suite.each("friedman", |suite, case| {
        let groups = case.input_vecs("groups");
        let (p, note) = MultiGroupTest::Friedman.run(&slices(&groups));
        let subjects = groups[0].len();
        if groups.iter().any(|g| g.len() != subjects) {
            suite.holds(
                case,
                "groups of different lengths: declined with a note",
                p == 1.0 && !note.is_empty() && !case.ran(),
            );
        } else if groups.len() == 2 {
            // SciPy asks for three groups. The statistic is defined for
            // two (R's friedman.test gives it; see reference_features.rs).
            suite.holds(
                case,
                "two groups: a p-value",
                (0.0..=1.0).contains(&p) && !case.ran(),
            );
        } else if subjects < 2 {
            // DELIBERATE: SciPy answers for a single subject (the
            // chi-square approximation of one ranking). STAMP asks for two
            // subjects (the note "the Friedman test needs at least 2 groups
            // and 2 subjects" of multi_group.rs).
            suite.holds(
                case,
                "one subject: p = 1 with a note",
                p == 1.0 && !note.is_empty(),
            );
        } else if case.expected("p").is_nan() {
            suite.holds(
                case,
                "no subject differs between the groups: p = 1 with a note",
                p == 1.0 && !note.is_empty(),
            );
        } else {
            suite.close(case, "p", p, case.expected("p"), EXACT);
        }
    });
    suite.finish();
}

/// p-values of correlation coefficients: 1 - r^2 loses digits as r nears
/// one, so the p-value of r = 0.9999 is known to four digits fewer.
const CORRELATION_P: Tol = Tol::new(1e-9, 1e-13);

#[test]
fn correlation_coefficients() {
    let mut suite = Suite::load(FILE);
    for (name, method) in [
        ("pearson", CorrelationMethod::Pearson),
        ("spearman", CorrelationMethod::Spearman),
    ] {
        suite.each(name, |suite, case| {
            let (x, y) = (case.input_vec("x"), case.input_vec("y"));
            let ours = method.coefficient(&x, &y);
            if !case.ran() || case.expected("coefficient").is_nan() {
                suite.holds(
                    case,
                    "SciPy gives no coefficient: nor does STAMP",
                    ours.is_none(),
                );
                return;
            }
            if x.len() < 3 {
                // DELIBERATE: two points always lie on a line (SciPy: r =
                // 1 or -1 with p = 1). STAMP gives no coefficient for
                // fewer than three pairs (documented on
                // `CorrelationMethod::coefficient`).
                suite.holds(case, "two pairs: no coefficient", ours.is_none());
                return;
            }
            let Some(r) = ours else {
                suite.holds(case, "STAMP gives no coefficient", false);
                return;
            };
            suite.close(case, "coefficient", r, case.expected("coefficient"), EXACT);
            suite.close(
                case,
                "p",
                correlation_p_value(r, x.len()),
                case.expected("p"),
                CORRELATION_P,
            );
        });
    }
    suite.each("co_occurrence", |suite, case| {
        let values = case.input_vecs("values");
        let method = match case.input_text("method").as_str() {
            "pearson" => CorrelationMethod::Pearson,
            _ => CorrelationMethod::Spearman,
        };
        let names: Vec<String> = (0..values.len()).map(|i| format!("f{i}")).collect();
        let ours = co_occurrence(names, &values, method);
        let (r, p, q) = (
            case.expected_vecs("coefficients"),
            case.expected_vecs("p"),
            case.expected_vecs("q"),
        );
        let samples = values[0].len();
        for i in 0..values.len() {
            suite.holds(case, "the diagonal holds 1", ours.coefficients[i][i] == 1.0);
            for j in (0..values.len()).filter(|&j| j != i) {
                let pair = format!("of features {i} and {j}");
                if samples < 3 {
                    // DELIBERATE: as for a single correlation, nothing for
                    // fewer than three samples (SciPy: r = 1 or -1, p = 1).
                    suite.holds(
                        case,
                        &format!("two samples: no coefficient {pair}"),
                        ours.coefficients[i][j].is_nan()
                            && ours.p_values[i][j].is_nan()
                            && ours.q_values[i][j].is_nan(),
                    );
                    continue;
                }
                suite.close(
                    case,
                    &format!("coefficient {pair}"),
                    ours.coefficients[i][j],
                    r[i][j],
                    EXACT,
                );
                if r[i][j].abs() == 1.0 && samples == 3 {
                    // A perfect correlation of three samples: the p-value
                    // is zero, and with one degree of freedom it grows as
                    // the square root of 1 - r^2, so a coefficient one
                    // rounding error short of 1 gives 1.3e-8.
                    suite.holds(
                        case,
                        &format!("p {pair} is zero to within rounding"),
                        ours.p_values[i][j] < 2e-8,
                    );
                    continue;
                }
                suite.close(
                    case,
                    &format!("p {pair}"),
                    ours.p_values[i][j],
                    p[i][j],
                    CORRELATION_P,
                );
                suite.close(
                    case,
                    &format!("q {pair}"),
                    ours.q_values[i][j],
                    q[i][j],
                    CORRELATION_P,
                );
            }
        }
    });
    suite.finish();
}

fn ancom_test(name: &str) -> MultiGroupTest {
    match name {
        "anova" => MultiGroupTest::Anova,
        "welch_anova" => MultiGroupTest::WelchAnova,
        "kruskal_wallis" => MultiGroupTest::KruskalWallis,
        other => panic!("no test '{other}'"),
    }
}

/// ANCOM of the features present in at least `prv_cut` of the samples, as
/// ANCOMBC leaves out the others, against scikit-bio's ancom of those
/// features.
#[test]
fn ancom_of_the_features_in_enough_samples() {
    let mut suite = Suite::load(FILE);
    suite.each("ancom_prevalence", |suite, case| {
        let table = case.input_vecs("table");
        let groups: Vec<usize> = case
            .input_vec("groups")
            .iter()
            .map(|g| *g as usize)
            .collect();
        let test = ancom_test(&case.input_text("test"));
        let cut = case.input("prv_cut");
        let result = ancom::ancom(&table, &groups, test, 0.05, ancom::Detection::Share70, cut);
        if !case.ran() {
            // Fewer than two features in enough samples.
            suite.holds(
                case,
                "too few features in enough samples: STAMP gives no result",
                matches!(result, Err(ancom::AncomRefusal::Features { .. })),
            );
            return;
        }
        let Ok(result) = result else {
            suite.holds(case, "STAMP gives no result", false);
            return;
        };
        let prevalence: Vec<f64> = (0..table[0].len())
            .map(|f| ancom::prevalence(&table, f))
            .collect();
        suite.close_all(
            case,
            "prevalence",
            &prevalence,
            &case.expected_vec("prevalence"),
            EXACT,
        );
        let kept: Vec<f64> = result.rows.iter().map(|r| r.feature as f64).collect();
        let expected_kept = case.expected_vec("kept");
        suite.holds(
            case,
            &format!("features tested: STAMP {kept:?}, ANCOMBC's rule {expected_kept:?}"),
            kept == expected_kept,
        );
        suite.holds(
            case,
            "the features given are counted",
            result.features == table[0].len(),
        );
        let w: Vec<f64> = result.rows.iter().map(|r| r.w as f64).collect();
        let expected_w = case.expected_vec("W");
        suite.holds(
            case,
            &format!("W: STAMP {w:?}, scikit-bio {expected_w:?}"),
            w == expected_w,
        );
        // ANCOMBC's detected_0.7 among the features tested.
        let n = expected_w.len() as f64;
        let ours: Vec<bool> = result.rows.iter().map(|r| r.reject).collect();
        let ancombc: Vec<bool> = expected_w.iter().map(|&w| w > 0.7 * (n - 1.0)).collect();
        suite.holds(
            case,
            &format!("detected_0.7: STAMP {ours:?}, ANCOMBC's rule {ancombc:?}"),
            ours == ancombc,
        );
    });
}

#[test]
fn ancom_against_scikit_bio() {
    let mut suite = Suite::load(FILE);
    suite.each("ancom", |suite, case| {
        let table = case.input_vecs("table");
        let groups: Vec<usize> = case
            .input_vec("groups")
            .iter()
            .map(|g| *g as usize)
            .collect();
        let test = ancom_test(&case.input_text("test"));
        let result = ancom::ancom(
            &table,
            &groups,
            test,
            case.input("alpha"),
            ancom::Detection::Empirical,
            0.0,
        );
        if !case.ran() {
            // One group, or no group with two samples.
            suite.holds(
                case,
                "scikit-bio refuses: STAMP gives no result",
                result.is_err(),
            );
            return;
        }
        let Ok(result) = result else {
            suite.holds(case, "STAMP gives no result", false);
            return;
        };
        let features = table[0].len();

        // The p-value of the log ratio of every pair of features between
        // the groups, before any adjustment: STAMP's test of the
        // difference of two centred log ratios (zeros replaced), against
        // the test scikit-bio ran on the logarithms of the ratios.
        let clr: Vec<Vec<f64>> = table.iter().map(|s| centred_log_ratio(s)).collect();
        let group_count = groups.iter().max().unwrap() + 1;
        // A rank test depends on which log ratios are tied; where rounding
        // broke ties in scikit-bio's log ratios, the reference is the test
        // with the ties restored.
        let pairwise = case.expected_vecs(if test == MultiGroupTest::KruskalWallis {
            "pairwise_p_ties_restored"
        } else {
            "pairwise_p"
        });
        let single_sample_group =
            (0..group_count).any(|g| groups.iter().filter(|x| **x == g).count() == 1);
        for i in 0..features {
            for j in i + 1..features {
                let ratios: Vec<Vec<f64>> = (0..group_count)
                    .map(|g| {
                        (0..table.len())
                            .filter(|&s| groups[s] == g)
                            // Rounded to ten decimals, as ANCOM rounds them
                            // before a test, so that equal log ratios tie.
                            .map(|s| ((clr[s][i] - clr[s][j]) * 1e10).round() / 1e10)
                            .collect()
                    })
                    .collect();
                let (p, _) = test.run(&slices(&ratios));
                let what = format!("p of the log ratio of features {i} and {j}");
                if test == MultiGroupTest::Anova && single_sample_group {
                    // DELIBERATE: STAMP's ANOVA takes no group of a single
                    // sample (the note "at least one group contains less
                    // than 2 samples" of multi_group.rs; R's oneway.test
                    // refuses it too). SciPy's f_oneway computes F with
                    // the within-group variance of the other groups.
                    suite.holds(
                        case,
                        &format!("{what}: no test with a group of one sample"),
                        p == 1.0,
                    );
                } else if pairwise[i][j].is_nan() {
                    // A ratio that never varies, or a group of one sample
                    // under Welch's ANOVA: no test.
                    suite.holds(case, &format!("{what}: no test, p = 1 ({p})"), declined(p));
                } else {
                    suite.close(case, &what, p, pairwise[i][j], Tol::new(1e-8, 1e-13));
                }
            }
        }

        let w: Vec<f64> = result.rows.iter().map(|r| r.w as f64).collect();
        let expected_w = case.expected_vec("W");
        suite.holds(
            case,
            &format!("W: STAMP {w:?}, scikit-bio {expected_w:?}"),
            w == expected_w,
        );
        let reject: Vec<f64> = result
            .rows
            .iter()
            .map(|r| f64::from(u8::from(r.reject)))
            .collect();
        let expected_reject = case.expected_vec("reject");
        let expected_cutoff = case.expected("cutoff");
        if expected_cutoff <= 0.0 {
            // DELIBERATE: scikit-bio's rule can choose a cut at or below
            // zero, which calls every feature different, W = 0 included;
            // STAMP takes the smallest positive cut instead (see
            // docs/design/CHANGES_FROM_PYTHON.md and the README).
            let cutoff = result.cutoff.unwrap_or(f64::NAN);
            suite.holds(
                case,
                &format!("cut-off on W positive ({cutoff}; scikit-bio {expected_cutoff})"),
                cutoff > 0.0,
            );
            suite.holds(
                case,
                "features called different are those with W at the cut-off or above",
                result
                    .rows
                    .iter()
                    .all(|r| r.reject == (r.w as f64 >= cutoff)),
            );
        } else {
            suite.holds(
                case,
                &format!(
                    "features called different: STAMP {reject:?}, scikit-bio {expected_reject:?}"
                ),
                reject == expected_reject,
            );
            suite.close(
                case,
                "cut-off on W",
                result.cutoff.unwrap_or(f64::NAN),
                expected_cutoff,
                EXACT,
            );
        }
        // The fixed cut-offs of ANCOM's authors (ANCOM 2.1, and `ancom()`
        // of the R package ANCOMBC, whose `detected_0.6` to `detected_0.9`
        // are `W > share * (n_taxa - 1)`), applied to scikit-bio's W.
        // ANCOMBC itself is not in this environment; its rule is one line.
        let n = expected_w.len() as f64;
        for detection in ancom::Detection::ALL {
            let Some(share) = detection.share() else {
                continue;
            };
            let fixed = result.clone().with_detection(detection);
            let ours: Vec<bool> = fixed.rows.iter().map(|r| r.reject).collect();
            let ancombc: Vec<bool> = expected_w.iter().map(|&w| w > share * (n - 1.0)).collect();
            suite.holds(
                case,
                &format!("detected_{share}: STAMP {ours:?}, ANCOMBC's rule {ancombc:?}"),
                ours == ancombc,
            );
        }
        if case.has("difference_in_mean_clr") {
            let ours: Vec<f64> = result.rows.iter().map(|r| r.clr_effect).collect();
            suite.close_all(
                case,
                "difference in mean CLR",
                &ours,
                &case.expected_vec("difference_in_mean_clr"),
                Tol::new(1e-9, 1e-11),
            );
        }
    });
    suite.finish();
}

#[test]
fn centred_log_ratio_and_aitchison_distance() {
    let mut suite = Suite::load(FILE);
    suite.each("clr_aitchison", |suite, case| {
        let table = case.input_vecs("table");
        if !case.ran() {
            // scikit-bio takes no sample without any feature. STAMP gives
            // such a sample a transform of zeros and transforms the rest.
            for sample in &table {
                let ours = centred_log_ratio(sample);
                let empty = sample.iter().all(|v| *v == 0.0);
                suite.holds(
                    case,
                    "a sample of zeros: zeros; the others: finite values",
                    if empty {
                        ours.iter().all(|v| *v == 0.0)
                    } else {
                        ours.iter().all(|v| v.is_finite())
                    },
                );
            }
            return;
        }
        // Logarithms of values up to 1e12 next to 1e-9: relative to the
        // largest value of the row.
        let tol = Tol::new(1e-12, 1e-12);
        for (s, expected) in case.expected_vecs("clr").iter().enumerate() {
            suite.close_all(
                case,
                &format!("clr of sample {s}"),
                &centred_log_ratio(&table[s]),
                expected,
                tol,
            );
        }
        let ours = diversity::distances(&table, Distance::Aitchison);
        for (i, row) in case.expected_vecs("aitchison").iter().enumerate() {
            for (j, expected) in row.iter().enumerate() {
                suite.close(
                    case,
                    &format!("distance between samples {i} and {j}"),
                    ours.get(i, j),
                    *expected,
                    Tol::new(1e-12, 1e-12),
                );
            }
        }
    });
    suite.finish();
}

/// The sets of items joined by the merges of a clustering of `n` items.
fn clusters_of(n: usize, merges: &[(usize, usize)]) -> BTreeSet<Vec<usize>> {
    let mut members: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
    for &(left, right) in merges {
        let mut joined = members[left].clone();
        joined.extend(&members[right]);
        joined.sort_unstable();
        members.push(joined);
    }
    members.into_iter().skip(n).collect()
}

#[test]
fn hierarchical_clustering() {
    let mut suite = Suite::load(FILE);
    suite.each("cluster", |suite, case| {
        let items = case.input_vecs("items");
        check_clustering(suite, case, items.len(), |linkage| cluster(&items, linkage));
    });
    suite.finish();
}

/// The sample dendrogram clusters the distances between samples.
#[test]
fn hierarchical_clustering_of_distances() {
    let mut suite = Suite::load(FILE);
    suite.each("cluster_distances", |suite, case| {
        let d = case.input_vecs("distances");
        let distances = DistanceMatrix::from_fn(d.len(), |i, j| d[i][j]);
        check_clustering(suite, case, d.len(), |linkage| {
            cluster_distances(&distances, linkage)
        });
    });
    suite.finish();
}

/// STAMP's clustering of `n` items by each linkage, `ours`, against
/// SciPy's.
fn check_clustering(
    suite: &mut Suite,
    case: &Case,
    n: usize,
    ours: impl Fn(Linkage) -> Option<Dendrogram>,
) {
    for (name, linkage) in [
        ("average", Linkage::Average),
        ("centroid", Linkage::Centroid),
        ("nearest", Linkage::Nearest),
        ("furthest", Linkage::Furthest),
        ("ward", Linkage::Ward),
    ] {
        let ours = ours(linkage);
        if !case.ran() {
            suite.holds(case, "a single item: no clustering", ours.is_none());
            continue;
        }
        let Some(ours) = ours else {
            suite.holds(case, &format!("{name}: STAMP gives no clustering"), false);
            continue;
        };
        // Heights: distances of values up to 1e6 summed and squared.
        let heights: Vec<f64> = ours.merges.iter().map(|m| m.height).collect();
        let expected = case.expected_vec(&format!("{name}_heights"));
        let scale = expected.iter().fold(0.0f64, |a, b| a.max(b.abs()));
        let tol = Tol::new(1e-9, 1e-12 * scale);
        let open_order = case.expected_flag("tied_distances")
            || (name == "centroid" && case.expected_flag("centroid_inversions"));
        let pairs = |merges: &[Vec<f64>]| -> Vec<(usize, usize)> {
            merges
                .iter()
                .map(|m| (m[0] as usize, m[1] as usize))
                .collect()
        };
        let ours_merges: Vec<(usize, usize)> =
            ours.merges.iter().map(|m| (m.left, m.right)).collect();
        let theirs = pairs(&case.expected_vecs(&format!("{name}_merges")));
        if open_order {
            // Tied distances (or a centroid merge below the one
            // before): which of two equally close pairs is joined
            // first is a matter of choice, and the choice can change
            // the clusters and, except for the nearest neighbour, the
            // later heights. So: every item is a leaf once, the first
            // merge is of the closest pair, the heights are SciPy's
            // when the clusters are (or, for the nearest neighbour,
            // always: they are the edges of the shortest spanning
            // tree).
            let mut order = ours.order.clone();
            order.sort_unstable();
            suite.holds(
                case,
                &format!("{name}: every item is a leaf once"),
                order == (0..n).collect::<Vec<_>>(),
            );
            let lowest = |h: &[f64]| h.iter().copied().fold(f64::INFINITY, f64::min);
            suite.close(
                case,
                &format!("{name}: lowest merge"),
                lowest(&heights),
                lowest(&expected),
                tol,
            );
            if name == "nearest" || clusters_of(n, &ours_merges) == clusters_of(n, &theirs) {
                let (mut a, mut b) = (heights.clone(), expected.clone());
                a.sort_by(f64::total_cmp);
                b.sort_by(f64::total_cmp);
                suite.close_all(case, &format!("{name}: sorted heights"), &a, &b, tol);
            }
            continue;
        }
        suite.close_all(case, &format!("{name}: heights"), &heights, &expected, tol);
        suite.holds(
            case,
            &format!("{name}: the same clusters (STAMP {ours_merges:?}, SciPy {theirs:?})"),
            clusters_of(n, &ours_merges) == clusters_of(n, &theirs),
        );
        let leaves: Vec<usize> = case
            .expected_vec(&format!("{name}_leaves"))
            .iter()
            .map(|l| *l as usize)
            .collect();
        suite.holds(
            case,
            &format!(
                "{name}: leaf order (STAMP {:?}, SciPy {leaves:?})",
                ours.order
            ),
            ours.order == leaves,
        );
    }
}

#[test]
fn principal_coordinates() {
    let mut suite = Suite::load(FILE);
    suite.each("pcoa", |suite, case| {
        let d = case.input_vecs("distances");
        let n = d.len();
        let ours = diversity::pcoa(&DistanceMatrix::from_fn(n, |i, j| d[i][j]));
        let shares = case.expected_vec("proportion_explained");
        if shares.iter().all(|s| s.is_nan()) {
            // One sample, or no distance at all: scikit-bio's shares are
            // 0 / 0.
            suite.holds(case, "nothing to place: no ordination", ours.is_none());
            return;
        }
        let Some(ours) = ours else {
            suite.holds(case, "STAMP gives no ordination", false);
            return;
        };
        // scikit-bio keeps every axis, with zero for those of negative
        // eigenvalues; STAMP keeps the axes with positive ones. The shares
        // are of the sum of the positive eigenvalues in both.
        let axes = ours.variance_fractions.len();
        let tol = Tol::new(1e-9, 1e-11);
        suite.close_all(
            case,
            "share of the variation",
            &ours.variance_fractions,
            &shares[..axes.min(shares.len())],
            tol,
        );
        suite.holds(
            case,
            "the axes STAMP leaves out have no share",
            shares[axes.min(shares.len())..]
                .iter()
                .all(|s| s.abs() < 1e-11),
        );
        let theirs = case.expected_vecs("coordinates");
        let scale = theirs.iter().flatten().fold(0.0f64, |a, b| a.max(b.abs()));
        let position = Tol::new(0.0, 1e-9 * scale);
        // Distances between the samples in the space of the axes kept:
        // these do not depend on the sign or, for equal eigenvalues, the
        // choice of the axes.
        let distance = |positions: &[Vec<f64>], i: usize, j: usize| {
            (0..axes)
                .map(|a| (positions[i][a] - positions[j][a]).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        for i in 0..n {
            for j in i + 1..n {
                suite.close(
                    case,
                    &format!("distance between samples {i} and {j} on the axes"),
                    distance(&ours.positions, i, j),
                    distance(&theirs, i, j),
                    position,
                );
            }
        }
        // Coordinates, up to the sign of each axis, for the axes whose
        // eigenvalue is not shared with another.
        let eigenvalues = case.expected_vec("eigenvalues");
        for axis in 0..axes {
            let alone = (0..eigenvalues.len())
                .filter(|&other| other != axis)
                .all(|other| {
                    (eigenvalues[other] - eigenvalues[axis]).abs() > 1e-6 * eigenvalues[0]
                });
            if !alone {
                continue;
            }
            let dot: f64 = (0..n)
                .map(|s| ours.positions[s][axis] * theirs[s][axis])
                .sum();
            let sign = if dot < 0.0 { -1.0 } else { 1.0 };
            for (s, (ours, theirs)) in ours.positions.iter().zip(&theirs).enumerate() {
                suite.close(
                    case,
                    &format!("coordinate of sample {s} on axis {axis}"),
                    sign * ours[axis],
                    theirs[axis],
                    position,
                );
            }
        }
    });
    suite.finish();
}

/// Every method with reference cases is compared by a test above.
#[test]
fn every_reference_method_is_tested() {
    const TESTED: &[&str] = &[
        "studentized_range_two_groups",
        "studentized_range_cdf",
        "studentized_range_ppf",
        "tukey_kramer",
        "games_howell",
        "sidak",
        "mann_whitney",
        "wilcoxon_signed_rank",
        "friedman",
        "pearson",
        "spearman",
        "co_occurrence",
        "ancom",
        "ancom_prevalence",
        "clr_aitchison",
        "cluster",
        "cluster_distances",
        "pcoa",
    ];
    let suite = Suite::load(FILE);
    let missing: Vec<&str> = suite
        .cases
        .iter()
        .map(|c| c.method.as_str())
        .filter(|m| !TESTED.contains(m))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    assert!(
        missing.is_empty(),
        "reference cases that no test compares: {missing:?}"
    );
}
