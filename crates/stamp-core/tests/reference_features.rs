//! The tests of features against R: every test, confidence interval, effect
//! size, correction and distribution function of two samples, two groups,
//! multiple groups and correlation.
//!
//! The expected values are in `tests/reference/values/features.json`,
//! written by `tests/reference/cases_features.R`; the file names R and the
//! version of every package used, and a failure message repeats them with
//! the R call. Each method is run on ordinary data, on too few samples, on
//! data that break its assumptions and on data with extreme outliers (see
//! `reference_support`).
//!
//! Where R refuses to give a result (an error, or `NaN`), STAMP must not
//! invent one: it reports p = 1 with a note saying why, or an undefined
//! value. The few places where STAMP deliberately answers when R does not,
//! or follows another rule than R's default, are listed in `DELIBERATE`
//! and in `tests/reference/README.md`.

mod reference_support;

use reference_support::{Case, Suite, Tol};
use stamp_core::stats::ci::SampleCi;
use stamp_core::stats::correction::Correction;
use stamp_core::stats::correlation::{self, CorrelationMethod};
use stamp_core::stats::dist;
use stamp_core::stats::effect_size::{eta_squared, GroupEffectSize};
use stamp_core::stats::multi_group::{brown_forsythe, MultiGroupEffectSize, MultiGroupTest};
use stamp_core::stats::post_hoc::{PostHocP, PostHocTest};
use stamp_core::stats::presence;
use stamp_core::stats::two_group::{self, GroupOutcome};
use stamp_core::stats::two_sample::SampleTest;
use stamp_core::stats::wilson::wilson_interval;
use stamp_core::stats::{rng_from_seed, StatsSettings};

const FILE: &str = "features.json";
/// p-values and statistics computed in closed form.
const EXACT: Tol = Tol::new(1e-9, 1e-13);
/// Limits of confidence intervals from t and F quantiles.
const LIMIT: Tol = Tol::new(1e-8, 1e-10);
const COVERAGES: [(f64, &str); 3] = [(0.90, "ci90"), (0.95, "ci95"), (0.99, "ci99")];

/// True if a test declined to answer: an undefined p-value, or p = 1 with
/// a note that says why.
fn declined(p: f64, note: &str) -> bool {
    p.is_nan() || (p == 1.0 && !note.is_empty())
}

fn slices(groups: &[Vec<f64>]) -> Vec<&[f64]> {
    groups.iter().map(Vec::as_slice).collect()
}

/// A t-test of two groups against `t.test`.
fn check_t_test(suite: &mut Suite, method: &str, test: fn(&[f64], &[f64], f64) -> GroupOutcome) {
    suite.each(method, |suite, case| {
        let (a, b) = (case.input_vec("group1"), case.input_vec("group2"));
        let out = test(&a, &b, 0.95);
        if a.len().min(b.len()) == 1 && method == "t_test_equal_variance" {
            // DELIBERATE: R tests one sample against a group, taking the
            // spread of the group for both. STAMP asks for two samples in
            // each group, as Welch's test must.
            suite.holds(
                case,
                "a group of one sample: declined",
                declined(out.two_sided, out.note),
            );
            return;
        }
        if !case.ran() || case.expected("p_two_sided").is_nan() {
            // R: "not enough observations" or "data are essentially
            // constant".
            let constant = |v: &[f64]| v.len() > 1 && v.iter().all(|x| *x == v[0]);
            let constant_and_different = if method == "paired_t_test" {
                let d: Vec<f64> = a.iter().zip(&b).map(|(x, y)| x - y).collect();
                a.len() == b.len() && constant(&d) && d[0] != 0.0
            } else {
                constant(&a) && constant(&b) && a[0] != b[0]
            };
            if constant_and_different {
                // DELIBERATE: no variation within either group and
                // different means; STAMP reports p = 0 with a note.
                suite.holds(
                    case,
                    "two constant groups that differ: p = 0 with a note",
                    out.two_sided == 0.0 && !out.note.is_empty(),
                );
            } else {
                suite.holds(
                    case,
                    &format!(
                        "R gives no result, so STAMP declines (p = {}, note '{}')",
                        out.two_sided, out.note
                    ),
                    declined(out.two_sided, out.note),
                );
            }
            return;
        }
        suite.close(
            case,
            "two-sided p",
            out.two_sided,
            case.expected("p_two_sided"),
            EXACT,
        );
        suite.close(
            case,
            "one-sided p",
            out.one_sided,
            case.expected("p_greater"),
            EXACT,
        );
        // The tests take proportions and report differences in percent.
        suite.close(
            case,
            "difference",
            out.effect_size,
            100.0 * case.expected("difference"),
            EXACT,
        );
        for (coverage, name) in COVERAGES {
            let out = test(&a, &b, coverage);
            let limits = case.expected_vec(name);
            suite.close(
                case,
                &format!("{name} lower"),
                out.lower_ci,
                100.0 * limits[0],
                LIMIT,
            );
            suite.close(
                case,
                &format!("{name} upper"),
                out.upper_ci,
                100.0 * limits[1],
                LIMIT,
            );
        }
    });
}

#[test]
fn t_tests_of_two_groups() {
    let mut suite = Suite::load(FILE);
    check_t_test(&mut suite, "t_test_equal_variance", two_group::t_test);
    check_t_test(&mut suite, "welch_t_test", two_group::welch);
    check_t_test(&mut suite, "paired_t_test", two_group::paired_t);
    suite.each("group_effect_sizes", |suite, case| {
        let (a, b) = (case.input_vec("group1"), case.input_vec("group2"));
        if !case.ran() {
            return;
        }
        let difference = GroupEffectSize::DiffBetweenProp.run(&a, &b, 0.5);
        suite.close(
            case,
            "difference",
            difference,
            case.expected("difference"),
            EXACT,
        );
        let ratio = GroupEffectSize::RatioProportions.run(&a, &b, 0.5);
        let expected = case.expected("ratio");
        if expected.is_finite() && expected != 0.0 {
            suite.close(case, "ratio", ratio, expected, EXACT);
        } else {
            // A mean of zero: the ratio is undefined (0, infinite or NaN in
            // R). DELIBERATE: STAMP uses a pseudocount, and gives a finite
            // ratio on the side of the group that has the feature.
            suite.holds(
                case,
                "a finite ratio when a mean is zero",
                ratio.is_finite(),
            );
        }
    });
    suite.finish();
}

#[test]
fn rank_tests_of_two_groups() {
    let mut suite = Suite::load(FILE);
    suite.each("mann_whitney", |suite, case| {
        let (a, b) = (case.input_vec("group1"), case.input_vec("group2"));
        let out = two_group::mann_whitney(&a, &b, 0.95, 200, &mut rng_from_seed(1));
        if !case.ran() {
            suite.holds(
                case,
                "an empty group: declined",
                declined(out.two_sided, out.note),
            );
            return;
        }
        // The exact distribution without ties when either group has eight
        // samples or fewer, otherwise the normal approximation with
        // corrections for ties and continuity (SciPy's rule; R's own choice
        // is the exact distribution below 50 samples).
        let exact = !case.expected_flag("has_ties_or_zeros") && a.len().min(b.len()) <= 8;
        let (two, greater) = if exact {
            ("p_exact", "p_exact_greater")
        } else {
            ("p_normal", "p_normal_greater")
        };
        if case.expected(two).is_nan() {
            // Every value equal: no ranks to compare.
            suite.holds(
                case,
                "no variation: p = 1",
                out.two_sided == 1.0 || out.two_sided.is_nan(),
            );
            return;
        }
        suite.close(case, two, out.two_sided, case.expected(two), EXACT);
        suite.close(case, greater, out.one_sided, case.expected(greater), EXACT);
    });
    suite.each("wilcoxon_signed_rank", |suite, case| {
        let (a, b) = (case.input_vec("group1"), case.input_vec("group2"));
        let out = two_group::wilcoxon_signed_rank(&a, &b, 0.95, 200, &mut rng_from_seed(1));
        let differing = case.expected("pairs_that_differ") as usize;
        if differing == 0 || a.len() < 2 {
            suite.holds(
                case,
                &format!("too few pairs that differ: p = 1 ({})", out.two_sided),
                out.two_sided == 1.0 || out.two_sided.is_nan(),
            );
            return;
        }
        // The exact distribution of the signed ranks (tied ranks included)
        // for 50 pairs that differ or fewer, otherwise the normal
        // approximation without a continuity correction (SciPy's default;
        // R's default corrects for continuity).
        let (two, greater) = if differing <= 50 {
            ("p_exact", "p_exact_greater")
        } else {
            ("p_normal_uncorrected", "p_normal_uncorrected_greater")
        };
        suite.close(case, two, out.two_sided, case.expected(two), EXACT);
        suite.close(case, greater, out.one_sided, case.expected(greater), EXACT);
    });
    suite.finish();
}

#[test]
fn presence_tests() {
    let mut suite = Suite::load(FILE);
    suite.each("fisher_presence", |suite, case| {
        let n = |name: &str| case.input(name) as usize;
        let (one, two) =
            presence::fisher_presence(n("present1"), n("total1"), n("present2"), n("total2"));
        if !case.ran() {
            suite.holds(case, "an empty group: p = 1", one == 1.0 && two == 1.0);
            return;
        }
        suite.close(
            case,
            "two-sided p",
            two,
            case.expected("p_two_sided"),
            EXACT,
        );
        suite.close(case, "one-sided p", one, case.expected("p_greater"), EXACT);
    });
    suite.each("mcnemar_exact", |suite, case| {
        let (one, two) = presence::mcnemar(
            case.input("first_only") as usize,
            case.input("second_only") as usize,
        );
        if !case.ran() {
            suite.holds(case, "no pair differs: p = 1", one == 1.0 && two == 1.0);
            return;
        }
        suite.close(
            case,
            "two-sided p",
            two,
            case.expected("p_two_sided"),
            EXACT,
        );
        suite.close(case, "one-sided p", one, case.expected("p_greater"), EXACT);
    });
    suite.each("chi_square_presence", |suite, case| {
        let groups: Vec<(usize, usize)> = case
            .input_vec("present")
            .iter()
            .zip(case.input_vec("total"))
            .map(|(p, t)| (*p as usize, t as usize))
            .collect();
        let (p, note) = presence::chi_square_presence(&groups);
        let expected = case.expected("p");
        if expected.is_nan() {
            // Present in every sample or in none: no table to test.
            suite.holds(
                case,
                "nothing to compare: p = 1 with a note",
                declined(p, note),
            );
            return;
        }
        suite.close(case, "p", p, expected, EXACT);
        if case.expected("smallest_expected") < 5.0 {
            suite.holds(case, "a note about small expected counts", !note.is_empty());
        }
        // Cramer's V (DescTools::CramerV), from samples that hold the
        // feature or do not.
        let samples: Vec<Vec<f64>> = groups
            .iter()
            .map(|&(present, total)| (0..total).map(|i| f64::from(i < present)).collect())
            .collect();
        check_effect_size(
            suite,
            case,
            "Cramer's V",
            MultiGroupEffectSize::CramerV.run(&slices(&samples)),
            case.expected("cramer_v"),
        );
    });
    suite.finish();
}

/// An effect size against its reference. Where R gives no number (a sample
/// in each group, so nothing varies within them), STAMP gives none either.
fn check_effect_size(suite: &mut Suite, case: &Case, what: &str, actual: f64, expected: f64) {
    if expected.is_finite() {
        suite.close(case, what, actual, expected, EXACT);
    } else {
        suite.holds(
            case,
            &format!("{what}: undefined (STAMP gives {actual})"),
            actual.is_nan(),
        );
    }
}

fn check_multi_group(suite: &mut Suite, method: &str, test: MultiGroupTest) {
    suite.each(method, |suite, case| {
        let groups = case.input_vecs("groups");
        let (p, note) = test.run(&slices(&groups));
        let smallest = groups.iter().map(Vec::len).min().unwrap_or(0);
        if smallest < 2 && matches!(test, MultiGroupTest::Anova | MultiGroupTest::WelchAnova) {
            // DELIBERATE: R leaves out an empty group, and its ANOVA takes
            // a group of one sample. STAMP asks for two samples in every
            // group it is given (the window leaves smaller groups out and
            // says so).
            suite.holds(
                case,
                "a group of fewer than two samples: declined",
                declined(p, note),
            );
            return;
        }
        if test == MultiGroupTest::WelchAnova
            && case.expected("p").is_nan()
            && groups.iter().any(|g| g.iter().any(|v| *v != g[0]))
            && groups.iter().any(|g| g.iter().all(|v| *v == g[0]))
        {
            // DELIBERATE: a group without spread has infinite weight in
            // Welch's statistic, which R gives up on. STAMP takes the limit
            // as that group's spread goes to zero.
            suite.holds(
                case,
                "a constant group: the limiting p-value",
                p > 0.0 && p < 1.0,
            );
            return;
        }
        if !case.ran() || case.expected("p").is_nan() {
            let within: f64 = groups
                .iter()
                .filter(|g| !g.is_empty())
                .map(|g| g.iter().map(|v| (v - g[0]).abs()).sum::<f64>())
                .sum();
            let between = groups
                .iter()
                .filter(|g| !g.is_empty())
                .any(|g| g[0] != groups.iter().find(|g| !g.is_empty()).unwrap()[0]);
            if within == 0.0 && between && groups.iter().all(|g| g.len() > 1) {
                // DELIBERATE: no variation within any group and different
                // means; STAMP reports p = 0 with a note.
                suite.holds(
                    case,
                    &format!("constant groups that differ: p = 0 with a note (p = {p}, '{note}')"),
                    p == 0.0 && !note.is_empty(),
                );
            } else {
                suite.holds(
                    case,
                    &format!("R gives no result, so STAMP declines (p = {p}, note '{note}')"),
                    declined(p, note),
                );
            }
            return;
        }
        suite.close(case, "p", p, case.expected("p"), EXACT);
        if test == MultiGroupTest::KruskalWallis {
            // The H statistic that is shown with the p-value, and the
            // effect size computed from it (rstatix::kruskal_effsize).
            let (_, h) = test.run_with_statistic(&slices(&groups));
            match h {
                Some(h) => suite.close(case, "H", h, case.expected("statistic"), EXACT),
                None => suite.holds(case, "the H statistic of a test that ran", false),
            }
            assert_eq!(test.effect_size(), MultiGroupEffectSize::EtaSquaredH);
            check_effect_size(
                suite,
                case,
                "eta-squared from H",
                MultiGroupEffectSize::EtaSquaredH.run(&slices(&groups)),
                case.expected("eta_squared_h"),
            );
        }
        if test == MultiGroupTest::Friedman {
            // Kendall's W (rstatix::friedman_effsize).
            assert_eq!(test.effect_size(), MultiGroupEffectSize::KendallW);
            check_effect_size(
                suite,
                case,
                "Kendall's W",
                MultiGroupEffectSize::KendallW.run(&slices(&groups)),
                case.expected("kendall_w"),
            );
        }
        if case.has("eta_squared") {
            let eta = eta_squared(&slices(&groups));
            suite.close(
                case,
                "eta-squared",
                eta,
                case.expected("eta_squared"),
                EXACT,
            );
        }
    });
}

#[test]
fn tests_of_multiple_groups() {
    let mut suite = Suite::load(FILE);
    check_multi_group(&mut suite, "anova", MultiGroupTest::Anova);
    check_multi_group(&mut suite, "welch_anova", MultiGroupTest::WelchAnova);
    check_multi_group(&mut suite, "kruskal_wallis", MultiGroupTest::KruskalWallis);
    check_multi_group(&mut suite, "friedman", MultiGroupTest::Friedman);
    suite.each("brown_forsythe", |suite, case| {
        let groups = case.input_vecs("groups");
        let (p, _) = brown_forsythe(&slices(&groups));
        let expected = case.expected("p");
        if groups.iter().any(|g| g.len() < 2) {
            // DELIBERATE: a group of one sample has no spread to compare
            // (R counts it as a spread of zero).
            suite.holds(
                case,
                "a group of fewer than two samples: undefined",
                p.is_nan(),
            );
        } else if expected.is_nan() {
            // No spread in any group: nothing says the spreads differ.
            suite.holds(
                case,
                "no spread anywhere: p = 1 or undefined",
                p == 1.0 || p.is_nan(),
            );
        } else {
            suite.close(case, "p", p, expected, EXACT);
        }
    });
    suite.finish();
}

/// The comparisons of a post-hoc test, in the order of the reference's
/// pairs (1-2, 1-3, 2-3, ...).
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

/// A post-hoc test whose reference gives, for each pair, the difference
/// (`sign` times STAMP's, which is group i minus group j), a p-value and
/// intervals at three coverages.
fn check_post_hoc(
    suite: &mut Suite,
    method: &str,
    test: PostHocTest,
    difference: &str,
    sign: f64,
    p_tol: Tol,
    ci_tol: Tol,
) {
    suite.each(method, |suite, case| {
        let groups = case.input_vecs("groups");
        if groups.iter().any(Vec::is_empty) {
            // R leaves a group without samples out; STAMP is never given
            // one. It must only not fail.
            suite.holds(
                case,
                "an empty group: no failure",
                post_hoc(case, test, 0.95).is_ok(),
            );
            return;
        }
        let all_equal = groups.iter().flatten().all(|v| *v == groups[0][0]);
        let every_group_constant = groups.iter().all(|g| g.iter().all(|v| *v == g[0]));
        let ours = match post_hoc(case, test, 0.95) {
            Ok(ours) => ours,
            Err(message) => {
                suite.holds(
                    case,
                    &format!("STAMP gave an error: {message}"),
                    !case.ran(),
                );
                return;
            }
        };
        if !case.ran() {
            // R could not fit the model (a single sample in every group,
            // an empty group).
            suite.holds(
                case,
                "R gives no result: every p-value is undefined or 1",
                ours.iter().all(|(p, ..)| p.is_nan() || *p == 1.0),
            );
            return;
        }
        let (p, d) = (case.expected_vec("p"), case.expected_vec(difference));
        if all_equal {
            // Every value the same: R's p-values are of differences of
            // 1e-16 left by rounding (0.42, say). STAMP: no difference.
            suite.holds(
                case,
                &format!("no variation at all: p = 1 for every pair ({ours:?})"),
                ours.iter()
                    .all(|(p, d, ..)| (*p == 1.0 || p.is_nan()) && *d == 0.0),
            );
            return;
        }
        for (k, (ours_p, ours_d, ..)) in ours.iter().enumerate() {
            if p[k].is_nan() {
                let pair = &case.input_vecs("pairs")[k];
                let (a, b) = (&groups[pair[0] as usize - 1], &groups[pair[1] as usize - 1]);
                let constant = |g: &[f64]| g.len() > 1 && g.iter().all(|v| *v == g[0]);
                if a.len() < 2 || b.len() < 2 {
                    suite.holds(
                        case,
                        &format!("pair {k} with a single sample: undefined or 1 ({ours_p})"),
                        ours_p.is_nan() || *ours_p == 1.0,
                    );
                } else if every_group_constant || (constant(a) && constant(b)) {
                    // DELIBERATE: no variation within the groups compared;
                    // a difference between them is taken as real (p near
                    // 0), none as no difference (p = 1).
                    let differ = a[0] != b[0];
                    suite.holds(
                        case,
                        &format!(
                            "pair {k} of constant groups: p near {} ({ours_p})",
                            if differ { 0 } else { 1 }
                        ),
                        if differ {
                            *ours_p < 1e-6
                        } else {
                            *ours_p == 1.0
                        },
                    );
                } else {
                    // R's ptukey is undefined below two degrees of freedom
                    // (two groups of two samples); the distribution is not.
                    suite.holds(
                        case,
                        &format!("pair {k}: a p-value where R's ptukey has none ({ours_p})"),
                        (0.0..=1.0).contains(ours_p),
                    );
                }
                continue;
            }
            suite.close(case, &format!("p of pair {k}"), *ours_p, p[k], p_tol);
            suite.close(
                case,
                &format!("difference of pair {k}"),
                *ours_d,
                sign * d[k],
                EXACT,
            );
        }
        for (coverage, name) in COVERAGES {
            let Ok(ours) = post_hoc(case, test, coverage) else {
                continue;
            };
            for (k, limits) in case.expected_vecs(name).iter().enumerate() {
                if limits.iter().any(|l| l.is_nan()) || p[k].is_nan() {
                    continue;
                }
                // The reference's interval is of j - i when sign is -1.
                let (low, high) = if sign < 0.0 {
                    (-limits[1], -limits[0])
                } else {
                    (limits[0], limits[1])
                };
                if test == PostHocTest::Scheffe && every_group_constant {
                    // DELIBERATE: with no variation within the groups,
                    // DescTools (as STAMP v2) gives intervals of no width;
                    // STAMP takes them from the variance the p-value uses
                    // (1e-6, as Tukey-Kramer does), so they are centred on
                    // the reference's, with a half-width of
                    // sqrt(critical * (1/n_i + 1/n_j)) * 1e-3.
                    let middle = (ours[k].2 + ours[k].3) / 2.0;
                    let half = (ours[k].3 - ours[k].2) / 2.0;
                    suite.holds(
                        case,
                        &format!(
                            "{name} of pair {k} without variation: centred on the \
                             reference's [{low}, {high}], of half-width 1e-3 or so \
                             ({}, {})",
                            ours[k].2, ours[k].3
                        ),
                        low == high
                            && (middle - low).abs() <= 1e-12 * low.abs().max(1.0)
                            && half > 1e-4
                            && half < 1e-2,
                    );
                    continue;
                }
                suite.close(
                    case,
                    &format!("{name} lower of pair {k}"),
                    ours[k].2,
                    low,
                    ci_tol,
                );
                suite.close(
                    case,
                    &format!("{name} upper of pair {k}"),
                    ours[k].3,
                    high,
                    ci_tol,
                );
            }
        }
    });
}

#[test]
fn post_hoc_tests() {
    let mut suite = Suite::load(FILE);
    // The studentized range: R's ptukey is good to four or five digits (it
    // is three for two degrees of freedom; see reference_python.rs, which
    // compares the distribution itself and Tukey's test with SciPy).
    let range_p = Tol::new(2e-4, 2e-5);
    let range_ci = Tol::new(1e-3, 2e-3);
    check_post_hoc(
        &mut suite,
        "tukey_kramer",
        PostHocTest::TukeyKramer,
        "difference_j_minus_i",
        -1.0,
        range_p,
        range_ci,
    );
    check_post_hoc(
        &mut suite,
        "scheffe",
        PostHocTest::Scheffe,
        "difference_j_minus_i",
        -1.0,
        EXACT,
        LIMIT,
    );
    check_post_hoc(
        &mut suite,
        "games_howell",
        PostHocTest::GamesHowell,
        "difference_j_minus_i",
        -1.0,
        range_p,
        range_ci,
    );
    check_post_hoc(
        &mut suite,
        "welch_uncorrected",
        PostHocTest::WelchUncorrected,
        "difference_i_minus_j",
        1.0,
        EXACT,
        LIMIT,
    );
    suite.each("dunn", |suite, case| {
        if case.input_vecs("groups").iter().any(Vec::is_empty) {
            // R leaves the empty group out, and so counts fewer pairs.
            suite.holds(
                case,
                "an empty group: no failure",
                post_hoc(case, PostHocTest::Dunn, 0.95).is_ok(),
            );
            return;
        }
        let ours = match post_hoc(case, PostHocTest::Dunn, 0.95) {
            Ok(ours) => ours,
            Err(message) => {
                suite.holds(
                    case,
                    &format!("STAMP gave an error: {message}"),
                    !case.ran(),
                );
                return;
            }
        };
        if !case.ran() {
            return;
        }
        for (k, expected) in case.expected_vec("p").iter().enumerate() {
            if expected.is_nan() {
                suite.holds(
                    case,
                    "no variation: p = 1",
                    ours[k].0 == 1.0 || ours[k].0.is_nan(),
                );
            } else {
                suite.close(case, &format!("p of pair {k}"), ours[k].0, *expected, EXACT);
            }
        }
    });
    suite.each("wilcoxon_holm", |suite, case| {
        let ours = match post_hoc(case, PostHocTest::WilcoxonHolm, 0.95) {
            Ok(ours) => ours,
            Err(message) => {
                suite.holds(
                    case,
                    &format!("STAMP gave an error: {message}"),
                    !case.ran(),
                );
                return;
            }
        };
        if !case.ran() {
            return;
        }
        let subjects = case.input_vecs("groups")[0].len();
        let name = if subjects <= 50 {
            "p_exact_holm"
        } else {
            "p_normal_holm"
        };
        for (k, expected) in case.expected_vec(name).iter().enumerate() {
            if expected.is_nan() || subjects < 2 {
                suite.holds(
                    case,
                    &format!("pair {k}: nothing to compare, p = 1 ({})", ours[k].0),
                    ours[k].0 == 1.0 || ours[k].0.is_nan(),
                );
            } else {
                suite.close(
                    case,
                    &format!("{name} of pair {k}"),
                    ours[k].0,
                    *expected,
                    EXACT,
                );
            }
        }
    });
    suite.finish();
}

#[test]
fn correlations() {
    let mut suite = Suite::load(FILE);
    suite.each("pearson", |suite, case| {
        let (x, y) = (case.input_vec("x"), case.input_vec("y"));
        let r = correlation::pearson(&x, &y);
        if !case.ran() || case.expected("r").is_nan() {
            suite.holds(case, "no correlation is defined", r.is_none());
            return;
        }
        let Some(r) = r else {
            suite.holds(case, "STAMP gives no correlation, R does", false);
            return;
        };
        suite.close(case, "r", r, case.expected("r"), EXACT);
        let p = correlation::correlation_p_value(r, x.len());
        suite.close(case, "p", p, case.expected("p"), EXACT);
    });
    suite.each("spearman", |suite, case| {
        let (x, y) = (case.input_vec("x"), case.input_vec("y"));
        let rho = CorrelationMethod::Spearman.coefficient(&x, &y);
        if !case.ran() || case.expected("rho").is_nan() {
            suite.holds(case, "no correlation is defined", rho.is_none());
            return;
        }
        let Some(rho) = rho else {
            // R gives rho for two points; STAMP needs three.
            suite.holds(case, "fewer than three points: no correlation", x.len() < 3);
            return;
        };
        suite.close(case, "rho", rho, case.expected("rho"), EXACT);
        // The t approximation (cor.test(exact = FALSE)); R's own choice
        // for fewer than 1290 points without ties is an exact p-value.
        let p = correlation::correlation_p_value(rho, x.len());
        suite.close(case, "p", p, case.expected("p"), EXACT);
    });
    suite.each("least_squares", |suite, case| {
        let (x, y) = (case.input_vec("x"), case.input_vec("y"));
        let Some((slope, intercept)) = correlation::least_squares(&x, &y) else {
            suite.holds(case, "STAMP fits no line, R does", !case.ran());
            return;
        };
        suite.close(
            case,
            "slope",
            slope,
            case.expected("slope"),
            Tol::new(1e-9, 1e-9),
        );
        suite.close(
            case,
            "intercept",
            intercept,
            case.expected("intercept"),
            Tol::new(1e-9, 1e-7),
        );
    });
    suite.each("least_squares_band", |suite, case| {
        let (x, y) = (case.input_vec("x"), case.input_vec("y"));
        let at = case.input_vec("at");
        let line = correlation::FittedLine::fit(&x, &y);
        let band = |coverage: f64| -> Option<Vec<(f64, f64)>> {
            at.iter()
                .map(|&a| line?.confidence_interval(a, coverage))
                .collect()
        };
        for (coverage, lower, upper) in [
            (0.95, "lower_95", "upper_95"),
            (0.8, "lower_80", "upper_80"),
        ] {
            let Some(ours) = band(coverage) else {
                // No line (constant x, a single point) or no degrees of
                // freedom (two points): R gives no finite band either.
                suite.holds(
                    case,
                    "STAMP gives no band: nor does R, or fewer than three points",
                    x.len() < 3
                        || !case.ran()
                        || case.expected_vec(lower).iter().any(|v| !v.is_finite()),
                );
                return;
            };
            let (low, high) = (case.expected_vec(lower), case.expected_vec(upper));
            for (i, (ours_low, ours_high)) in ours.into_iter().enumerate() {
                // To the size of the values: outliers reach thousands.
                let tolerance = Tol::new(1e-8, 1e-8);
                suite.close(
                    case,
                    &format!("{lower} at {}", at[i]),
                    ours_low,
                    low[i],
                    tolerance,
                );
                suite.close(
                    case,
                    &format!("{upper} at {}", at[i]),
                    ours_high,
                    high[i],
                    tolerance,
                );
            }
        }
    });
    suite.finish();
}

fn table(case: &Case) -> (f64, f64, f64, f64) {
    (
        case.input("seq1"),
        case.input("seq2"),
        case.input("total1"),
        case.input("total2"),
    )
}

fn run_sample(
    test: SampleTest,
    case: &Case,
    replicates: usize,
) -> stamp_core::stats::two_sample::TestOutcome {
    let (s1, s2, t1, t2) = table(case);
    let settings = StatsSettings {
        pseudocount: 0.5,
        replicates,
    };
    test.run(s1, s2, t1, t2, &settings, &mut rng_from_seed(7))
}

#[test]
fn tests_of_two_samples() {
    let mut suite = Suite::load(FILE);
    for (method, test) in [
        ("chi_square", SampleTest::ChiSquare),
        ("chi_square_yates", SampleTest::ChiSquareYates),
        ("g_test", SampleTest::GTest),
        ("g_test_yates", SampleTest::GTestYates),
    ] {
        suite.each(method, |suite, case| {
            let out = run_sample(test, case, 10);
            // The G-tests: the upper tail of the statistic (GTest's own
            // p-value is 0 below about 1e-16).
            let expected = if case.has("p_upper_tail") {
                case.expected("p_upper_tail")
            } else {
                case.expected("p")
            };
            // Yates' correction never moves a count past its expected
            // value: counts within half a sequence of it give p = 1.
            // chisq.test does the same; DELIBERATE for the G-test, where
            // DescTools moves the full half (and has no result at all when
            // that makes a count negative).
            let (s1, s2, t1, t2) = table(case);
            let nearly_expected = (s1 - (s1 + s2) * t1 / (t1 + t2)).abs() <= 0.5;
            if test == SampleTest::GTestYates && nearly_expected {
                suite.holds(
                    case,
                    &format!(
                        "counts within a half of expected: p = 1 ({})",
                        out.two_sided
                    ),
                    (out.two_sided - 1.0).abs() < 1e-12,
                );
            } else if expected.is_nan() {
                suite.holds(
                    case,
                    &format!(
                        "R's p is undefined: STAMP declines (p = {}, '{}')",
                        out.two_sided, out.note
                    ),
                    declined(out.two_sided, out.note),
                );
            } else {
                // Far tails: R's pchisq keeps its relative accuracy.
                suite.close(case, "p", out.two_sided, expected, Tol::new(1e-8, 1e-300));
            }
        });
    }
    suite.each("fisher", |suite, case| {
        let out = run_sample(SampleTest::Fisher, case, 10);
        // Sums of terms that are differences of logarithms of factorials:
        // about six digits for samples of a hundred million sequences.
        let tol = Tol::new(1e-6, 1e-300);
        suite.close(
            case,
            "two-sided p",
            out.two_sided,
            case.expected("p_two_sided"),
            tol,
        );
        // One-sided: towards the side the data lie on.
        let (s1, s2, t1, t2) = table(case);
        let side = if s1 / t1.max(1.0) >= s2 / t2.max(1.0) {
            "p_greater"
        } else {
            "p_less"
        };
        suite.close(case, "one-sided p", out.one_sided, case.expected(side), tol);
    });
    suite.each("difference_between_proportions", |suite, case| {
        let out = run_sample(SampleTest::DiffBetweenProp, case, 10);
        if !case.ran() || case.expected("p_two_sided").is_nan() {
            suite.holds(
                case,
                &format!(
                    "R gives no result: STAMP declines (p = {}, '{}')",
                    out.two_sided, out.note
                ),
                declined(out.two_sided, out.note),
            );
            return;
        }
        suite.close(
            case,
            "two-sided p",
            out.two_sided,
            case.expected("p_two_sided"),
            Tol::new(1e-8, 1e-300),
        );
        let (s1, s2, t1, t2) = table(case);
        let side = if s1 / t1 >= s2 / t2 {
            "p_greater"
        } else {
            "p_less"
        };
        suite.close(
            case,
            "one-sided p",
            out.one_sided,
            case.expected(side),
            Tol::new(1e-8, 1e-300),
        );
    });
    suite.each("hypergeometric", |suite, case| {
        let out = run_sample(SampleTest::Hypergeometric, case, 10);
        let (lower, upper) = (case.expected("lower_tail"), case.expected("upper_tail"));
        let tail = lower.min(upper);
        let tol = Tol::new(1e-6, 1e-12);
        suite.close(case, "one-sided p", out.one_sided, tail, tol);
        suite.close(
            case,
            "two-sided p (twice the smaller tail)",
            out.two_sided,
            (2.0 * tail).min(1.0),
            tol,
        );
    });
    for (method, test) in [
        ("permutation_exact", SampleTest::Permutation),
        ("bootstrap_exact", SampleTest::Bootstrap),
    ] {
        suite.each(method, |suite, case| {
            let replicates = 40_000;
            let out = run_sample(test, case, replicates);
            if !case.ran() {
                suite.holds(
                    case,
                    "a sample with no sequences: declined",
                    declined(out.two_sided, out.note),
                );
                return;
            }
            suite.close_estimate(
                case,
                "two-sided p",
                out.two_sided,
                case.expected("p_two_sided"),
                replicates,
            );
        });
    }
    suite.finish();
}

#[test]
fn confidence_intervals_of_two_samples() {
    let mut suite = Suite::load(FILE);
    for (method, ci, effect, percent) in [
        (
            "ci_difference_wald",
            SampleCi::DiffBetweenPropAsymptotic,
            "difference",
            100.0,
        ),
        (
            "ci_difference_waldcc",
            SampleCi::DiffBetweenPropAsymptoticCc,
            "difference",
            100.0,
        ),
        (
            "ci_difference_score",
            SampleCi::NewcombeWilson,
            "difference",
            100.0,
        ),
        ("ci_odds_ratio", SampleCi::OddsRatio, "odds_ratio", 1.0),
        (
            "ci_ratio_of_proportions",
            SampleCi::RatioProportions,
            "ratio",
            1.0,
        ),
    ] {
        suite.each(method, |suite, case| {
            let (s1, s2, t1, t2) = table(case);
            let zero_cell = s1 == 0.0 || s2 == 0.0 || s1 == t1 || s2 == t2;
            for (coverage, name) in COVERAGES {
                let out = ci.run(s1, s2, t1, t2, coverage, 0.5);
                let limits = case.expected_vec(name);
                let estimate = case.expected(effect);
                if percent == 1.0 && (zero_cell || !estimate.is_finite()) {
                    // A ratio with a zero count is 0, infinite or undefined.
                    // DELIBERATE: STAMP adds the pseudocount to both
                    // counts and gives a finite ratio and interval.
                    suite.holds(
                        case,
                        "a zero count: a finite ratio and interval from the pseudocount",
                        out.effect_size.is_finite()
                            && out.lower.is_finite()
                            && out.upper.is_finite()
                            && out.lower <= out.upper,
                    );
                    continue;
                }
                if t1 == 0.0 || t2 == 0.0 {
                    suite.holds(
                        case,
                        "an empty sample: a finite interval",
                        out.lower.is_finite() && out.upper.is_finite(),
                    );
                    continue;
                }
                let tol = Tol::new(1e-8, 1e-11);
                suite.close(case, effect, out.effect_size, percent * estimate, tol);
                suite.close(
                    case,
                    &format!("{name} lower"),
                    out.lower,
                    percent * limits[0],
                    tol,
                );
                suite.close(
                    case,
                    &format!("{name} upper"),
                    out.upper,
                    percent * limits[1],
                    tol,
                );
            }
        });
    }
    suite.each("wilson_interval", |suite, case| {
        let (positive, total) = (case.input("positive"), case.input("total"));
        for (coverage, name) in COVERAGES {
            let (lower, upper, _) = wilson_interval(positive, total, dist::z_score(coverage));
            if !case.ran() {
                suite.holds(
                    case,
                    "no trials: limits between 0 and 1",
                    (0.0..=1.0).contains(&lower) && (0.0..=1.0).contains(&upper),
                );
                continue;
            }
            let limits = case.expected_vec(name);
            suite.close(
                case,
                &format!("{name} lower"),
                lower,
                limits[0],
                Tol::new(1e-9, 1e-15),
            );
            suite.close(
                case,
                &format!("{name} upper"),
                upper,
                limits[1],
                Tol::new(1e-9, 1e-15),
            );
        }
    });
    suite.finish();
}

#[test]
fn multiple_test_corrections() {
    let mut suite = Suite::load(FILE);
    for (method, correction) in [
        ("bonferroni", Correction::Bonferroni),
        ("holm_bonferroni", Correction::HolmBonferroni),
        ("benjamini_hochberg", Correction::BenjaminiHochberg),
        ("sidak", Correction::Sidak),
    ] {
        suite.each(method, |suite, case| {
            let p = case.input_vec("p");
            let ours = correction.correct(&p, 0.05, &mut rng_from_seed(1));
            suite.close_all(
                case,
                "adjusted",
                &ours.values,
                &case.expected_vec("adjusted"),
                Tol::new(1e-12, 1e-300),
            );
        });
    }
    suite.finish();
}

#[test]
fn distribution_functions() {
    let mut suite = Suite::load(FILE);
    let tight = Tol::new(1e-12, 1e-300);
    suite.each("normal_cdf", |suite, case| {
        let ours: Vec<f64> = case
            .input_vec("z")
            .iter()
            .map(|z| dist::normal_cdf(*z))
            .collect();
        suite.close_all(case, "pnorm", &ours, &case.expected_vec("value"), tight);
    });
    suite.each("z_score", |suite, case| {
        let ours: Vec<f64> = case
            .input_vec("coverage")
            .iter()
            .map(|c| dist::z_score(*c))
            .collect();
        suite.close_all(
            case,
            "qnorm",
            &ours,
            &case.expected_vec("value"),
            Tol::rel(1e-11),
        );
    });
    suite.each("chi_square_distribution", |suite, case| {
        let (x, df) = (case.input_vec("x"), case.input_vec("df"));
        let cdf: Vec<f64> = x
            .iter()
            .zip(&df)
            .map(|(x, df)| dist::chi2_cdf(*x, *df))
            .collect();
        let sf: Vec<f64> = x
            .iter()
            .zip(&df)
            .map(|(x, df)| dist::chi2_sf(*x, *df))
            .collect();
        suite.close_all(
            case,
            "pchisq",
            &cdf,
            &case.expected_vec("cdf"),
            Tol::rel(1e-10),
        );
        suite.close_all(
            case,
            "pchisq upper",
            &sf,
            &case.expected_vec("sf"),
            Tol::rel(1e-10),
        );
    });
    suite.each("t_distribution_cdf", |suite, case| {
        let (t, df) = (case.input_vec("t"), case.input_vec("df"));
        let ours: Vec<f64> = t
            .iter()
            .zip(&df)
            .map(|(t, df)| dist::t_cdf(*t, *df))
            .collect();
        suite.close_all(
            case,
            "pt",
            &ours,
            &case.expected_vec("cdf"),
            Tol::rel(1e-10),
        );
    });
    suite.each("t_distribution_isf", |suite, case| {
        let (p, df) = (case.input_vec("p"), case.input_vec("df"));
        let ours: Vec<f64> = p
            .iter()
            .zip(&df)
            .map(|(p, df)| dist::t_isf(*p, *df))
            .collect();
        suite.close_all(
            case,
            "qt",
            &ours,
            &case.expected_vec("value"),
            Tol::rel(1e-10),
        );
    });
    suite.each("f_distribution", |suite, case| {
        let (f, d1, d2) = (
            case.input_vec("f"),
            case.input_vec("df1"),
            case.input_vec("df2"),
        );
        let cdf: Vec<f64> = (0..f.len())
            .map(|i| dist::f_cdf(f[i], d1[i], d2[i]))
            .collect();
        let sf: Vec<f64> = (0..f.len())
            .map(|i| dist::f_sf(f[i], d1[i], d2[i]))
            .collect();
        suite.close_all(case, "pf", &cdf, &case.expected_vec("cdf"), Tol::rel(1e-10));
        suite.close_all(
            case,
            "pf upper",
            &sf,
            &case.expected_vec("sf"),
            Tol::rel(1e-10),
        );
    });
    suite.each("f_distribution_ppf", |suite, case| {
        let (p, d1, d2) = (
            case.input_vec("p"),
            case.input_vec("df1"),
            case.input_vec("df2"),
        );
        let ours: Vec<f64> = (0..p.len())
            .map(|i| dist::f_ppf(p[i], d1[i], d2[i]))
            .collect();
        suite.close_all(
            case,
            "qf",
            &ours,
            &case.expected_vec("value"),
            Tol::rel(1e-10),
        );
    });
    suite.finish();
}

/// Every method with reference cases is compared by a test above.
#[test]
fn every_reference_method_is_tested() {
    const TESTED: &[&str] = &[
        "t_test_equal_variance",
        "welch_t_test",
        "paired_t_test",
        "group_effect_sizes",
        "mann_whitney",
        "wilcoxon_signed_rank",
        "fisher_presence",
        "mcnemar_exact",
        "chi_square_presence",
        "anova",
        "welch_anova",
        "kruskal_wallis",
        "friedman",
        "brown_forsythe",
        "tukey_kramer",
        "scheffe",
        "games_howell",
        "welch_uncorrected",
        "dunn",
        "wilcoxon_holm",
        "pearson",
        "spearman",
        "least_squares",
        "least_squares_band",
        "chi_square",
        "chi_square_yates",
        "g_test",
        "g_test_yates",
        "fisher",
        "difference_between_proportions",
        "hypergeometric",
        "permutation_exact",
        "bootstrap_exact",
        "ci_difference_wald",
        "ci_difference_waldcc",
        "ci_difference_score",
        "ci_odds_ratio",
        "ci_ratio_of_proportions",
        "wilson_interval",
        "bonferroni",
        "holm_bonferroni",
        "benjamini_hochberg",
        "sidak",
        "normal_cdf",
        "z_score",
        "chi_square_distribution",
        "t_distribution_cdf",
        "t_distribution_isf",
        "f_distribution",
        "f_distribution_ppf",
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
