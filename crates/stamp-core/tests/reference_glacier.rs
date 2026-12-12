//! The tests of features on a real data set, against R: the 158 samples of
//! glacier-fed streams in `examples/GlacierFedStreams`, every one of their
//! 537 named families.
//!
//! The expected values are in `tests/reference/values/glacier.json`,
//! written by `tests/reference/cases_glacier.R`, which reads the profile and
//! metadata files itself: the table of proportions is built twice, by STAMP
//! and by R, and the results of every test on it are compared. Real data
//! have what made-up data lack: families found in two samples of 158,
//! thousands of ties at zero, groups of two samples beside groups of 37.
//!
//! The community tests and the adjusted tests of the same data are in
//! `reference_community.rs` and `reference_adjusted.rs`.

mod reference_support;

use std::collections::HashMap;

use reference_support::{Suite, Tol};
use stamp_core::stats::ci::SampleCi;
use stamp_core::stats::correction::Correction;
use stamp_core::stats::correlation::{self, CorrelationMethod};
use stamp_core::stats::effect_size::eta_squared;
use stamp_core::stats::multi_group::{brown_forsythe, MultiGroupEffectSize, MultiGroupTest};
use stamp_core::stats::post_hoc::{PostHocP, PostHocTest};
use stamp_core::stats::presence;
use stamp_core::stats::two_group;
use stamp_core::stats::two_sample::SampleTest;
use stamp_core::stats::{rng_from_seed, StatsSettings};
use stamp_core::{Profile, ProfileTree, Unclassified};

const FILE: &str = "glacier.json";
const P: Tol = Tol::new(1e-8, 1e-300);
const LIMIT: Tol = Tol::new(1e-7, 1e-10);

/// The families of every sample, as STAMP builds them by default.
struct Glacier {
    profile: Profile,
    /// The percentages of each family by its lineage ("Domain|...|Family").
    percent: HashMap<String, Vec<f64>>,
    counts: HashMap<String, Vec<f64>>,
    sample: HashMap<String, usize>,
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
    let mut percent = HashMap::new();
    let mut counts = HashMap::new();
    for feature in profile.features() {
        let id = feature.hierarchy.join("|");
        percent.insert(id.clone(), profile.percentages(feature));
        counts.insert(id, feature.counts.to_vec());
    }
    let sample = profile
        .sample_names
        .iter()
        .enumerate()
        .map(|(i, name)| (name.clone(), i))
        .collect();
    Glacier {
        profile,
        percent,
        counts,
        sample,
    }
}

impl Glacier {
    /// The values of a family in the named samples.
    fn of(&self, feature: &str, samples: &[String]) -> Vec<f64> {
        let values = self
            .percent
            .get(feature)
            .unwrap_or_else(|| panic!("STAMP has no family '{feature}'"));
        samples.iter().map(|s| values[self.sample[s]]).collect()
    }
}

/// R and STAMP make the same table: the same families and totals.
#[test]
fn the_table_is_the_same() {
    let data = glacier();
    let mut suite = Suite::load(FILE);
    suite.each("glacier_two_groups", |suite, case| {
        let features = case.input_texts("features");
        suite.holds(
            case,
            &format!(
                "{} families in R, {} in STAMP",
                features.len(),
                data.percent.len()
            ),
            features.len() == data.percent.len()
                && features.iter().all(|f| data.percent.contains_key(f)),
        );
        let samples = case.input_texts("samples");
        let totals: Vec<f64> = samples
            .iter()
            .map(|s| data.profile.sample_totals()[data.sample[s]])
            .collect();
        suite.close_all(
            case,
            "sample totals",
            &totals,
            &case.input_vec("totals"),
            Tol::rel(1e-12),
        );
    });
    suite.finish();
}

#[test]
fn two_groups() {
    let data = glacier();
    let mut suite = Suite::load(FILE);
    suite.each("glacier_two_groups", |suite, case| {
        let (first, second) = (case.input_texts("group1"), case.input_texts("group2"));
        let expected = |name: &str| case.expected_vec(name);
        let (difference, t_p, welch_p, welch_greater, mw, fisher, fisher_greater) = (
            expected("difference"),
            expected("t_p"),
            expected("welch_p"),
            expected("welch_p_greater"),
            expected("mann_whitney_p_normal"),
            expected("fisher_presence_p"),
            expected("fisher_presence_p_greater"),
        );
        let (t_ci, welch_ci) = (
            case.expected_vecs("t_ci95"),
            case.expected_vecs("welch_ci95"),
        );
        for (i, feature) in case.input_texts("features").iter().enumerate() {
            let (a, b) = (data.of(feature, &first), data.of(feature, &second));
            let fraction = |v: &[f64]| v.iter().map(|x| x / 100.0).collect::<Vec<f64>>();
            let (fa, fb) = (fraction(&a), fraction(&b));
            let t = two_group::t_test(&fa, &fb, 0.95);
            let w = two_group::welch(&fa, &fb, 0.95);
            if t_p[i].is_nan() {
                // Absent from every sample.
                suite.holds(
                    case,
                    &format!("{feature}: no variation, p = 1"),
                    t.two_sided == 1.0 && w.two_sided == 1.0,
                );
            } else {
                suite.close(
                    case,
                    &format!("{feature}: t-test p"),
                    t.two_sided,
                    t_p[i],
                    P,
                );
                suite.close(
                    case,
                    &format!("{feature}: Welch p"),
                    w.two_sided,
                    welch_p[i],
                    P,
                );
                suite.close(
                    case,
                    &format!("{feature}: Welch one-sided p"),
                    w.one_sided,
                    welch_greater[i],
                    P,
                );
                suite.close(
                    case,
                    &format!("{feature}: difference"),
                    w.effect_size,
                    difference[i],
                    Tol::new(1e-9, 1e-13),
                );
                suite.close(
                    case,
                    &format!("{feature}: t-test lower"),
                    t.lower_ci,
                    t_ci[i][0],
                    LIMIT,
                );
                suite.close(
                    case,
                    &format!("{feature}: t-test upper"),
                    t.upper_ci,
                    t_ci[i][1],
                    LIMIT,
                );
                suite.close(
                    case,
                    &format!("{feature}: Welch lower"),
                    w.lower_ci,
                    welch_ci[i][0],
                    LIMIT,
                );
                suite.close(
                    case,
                    &format!("{feature}: Welch upper"),
                    w.upper_ci,
                    welch_ci[i][1],
                    LIMIT,
                );
            }
            // Groups of 77 and 81: the normal approximation.
            let u = two_group::mann_whitney(&a, &b, 0.95, 10, &mut rng_from_seed(1));
            if mw[i].is_nan() {
                suite.holds(
                    case,
                    &format!("{feature}: no variation, Mann-Whitney p = 1"),
                    u.two_sided == 1.0,
                );
            } else {
                suite.close(
                    case,
                    &format!("{feature}: Mann-Whitney p"),
                    u.two_sided,
                    mw[i],
                    P,
                );
            }
            let present = |v: &[f64]| v.iter().filter(|x| **x > 0.0).count();
            let (one, two) = presence::fisher_presence(present(&a), a.len(), present(&b), b.len());
            suite.close(
                case,
                &format!("{feature}: Fisher presence p"),
                two,
                fisher[i],
                P,
            );
            suite.close(
                case,
                &format!("{feature}: Fisher presence one-sided p"),
                one,
                fisher_greater[i],
                P,
            );
        }
    });
    suite.each("glacier_corrections", |suite, case| {
        let p = case.input_vec("p");
        for (name, correction) in [
            ("bonferroni", Correction::Bonferroni),
            ("holm", Correction::HolmBonferroni),
            ("benjamini_hochberg", Correction::BenjaminiHochberg),
            ("sidak", Correction::Sidak),
        ] {
            let ours = correction.correct(&p, 0.05, &mut rng_from_seed(1));
            suite.close_all(
                case,
                name,
                &ours.values,
                &case.expected_vec(name),
                Tol::new(1e-12, 1e-300),
            );
        }
    });
    suite.finish();
}

#[test]
fn paired_samples() {
    let data = glacier();
    let mut suite = Suite::load(FILE);
    suite.each("glacier_paired", |suite, case| {
        let (first, second) = (case.input_texts("group1"), case.input_texts("group2"));
        let expected = |name: &str| case.expected_vec(name);
        let (difference, t_p, differ, exact, normal, mcnemar) = (
            expected("difference"),
            expected("paired_t_p"),
            expected("pairs_that_differ"),
            expected("wilcoxon_p_exact"),
            expected("wilcoxon_p_normal_uncorrected"),
            expected("mcnemar_p"),
        );
        let t_ci = case.expected_vecs("paired_t_ci95");
        for (i, feature) in case.input_texts("features").iter().enumerate() {
            let (a, b) = (data.of(feature, &first), data.of(feature, &second));
            let fraction = |v: &[f64]| v.iter().map(|x| x / 100.0).collect::<Vec<f64>>();
            let t = two_group::paired_t(&fraction(&a), &fraction(&b), 0.95);
            if t_p[i].is_nan() {
                suite.holds(
                    case,
                    &format!("{feature}: no pair differs, p = 1"),
                    t.two_sided == 1.0,
                );
            } else {
                suite.close(
                    case,
                    &format!("{feature}: paired t p"),
                    t.two_sided,
                    t_p[i],
                    P,
                );
                suite.close(
                    case,
                    &format!("{feature}: mean difference"),
                    t.effect_size,
                    difference[i],
                    Tol::new(1e-9, 1e-13),
                );
                suite.close(
                    case,
                    &format!("{feature}: paired t lower"),
                    t.lower_ci,
                    t_ci[i][0],
                    LIMIT,
                );
                suite.close(
                    case,
                    &format!("{feature}: paired t upper"),
                    t.upper_ci,
                    t_ci[i][1],
                    LIMIT,
                );
            }
            let w = two_group::wilcoxon_signed_rank(&a, &b, 0.95, 10, &mut rng_from_seed(1));
            if differ[i] == 0.0 {
                suite.holds(
                    case,
                    &format!("{feature}: no pair differs, signed-rank p = 1"),
                    w.two_sided == 1.0,
                );
            } else if differ[i] <= 50.0 {
                // The exact distribution of the signed ranks, ties included.
                suite.close(
                    case,
                    &format!("{feature}: signed-rank p (exact)"),
                    w.two_sided,
                    exact[i],
                    P,
                );
            } else {
                suite.close(
                    case,
                    &format!("{feature}: signed-rank p (normal)"),
                    w.two_sided,
                    normal[i],
                    P,
                );
            }
            let first_only = a
                .iter()
                .zip(&b)
                .filter(|(x, y)| **x > 0.0 && **y == 0.0)
                .count();
            let second_only = a
                .iter()
                .zip(&b)
                .filter(|(x, y)| **x == 0.0 && **y > 0.0)
                .count();
            let (_, two) = presence::mcnemar(first_only, second_only);
            if mcnemar[i].is_nan() {
                suite.holds(
                    case,
                    &format!("{feature}: no discordant pair, McNemar p = 1"),
                    two == 1.0,
                );
            } else {
                suite.close(case, &format!("{feature}: McNemar p"), two, mcnemar[i], P);
            }
        }
    });
    suite.finish();
}

#[test]
fn multiple_groups() {
    let data = glacier();
    let mut suite = Suite::load(FILE);
    suite.each("glacier_multiple_groups", |suite, case| {
        let members = case.input_text_lists("groups");
        let expected = |name: &str| case.expected_vec(name);
        let (anova, eta, welch, kw, bf, chi) = (
            expected("anova_p"),
            expected("eta_squared"),
            expected("welch_anova_p"),
            expected("kruskal_wallis_p"),
            expected("brown_forsythe_p"),
            expected("chi_square_presence_p"),
        );
        // The effect sizes that go with the rank test and the test of
        // presence (rstatix::kruskal_effsize, DescTools::CramerV).
        let (kw_eta, cramer) = (
            expected("kruskal_wallis_eta_squared_h"),
            expected("cramer_v"),
        );
        for (i, feature) in case.input_texts("features").iter().enumerate() {
            let groups: Vec<Vec<f64>> = members.iter().map(|m| data.of(feature, m)).collect();
            let slices: Vec<&[f64]> = groups.iter().map(Vec::as_slice).collect();
            let all_zero = groups.iter().flatten().all(|v| *v == 0.0);
            let (p, _) = MultiGroupTest::Anova.run(&slices);
            if anova[i].is_nan() {
                suite.holds(
                    case,
                    &format!("{feature}: no variation, ANOVA declines"),
                    p == 1.0 || p.is_nan(),
                );
            } else {
                suite.close(case, &format!("{feature}: ANOVA p"), p, anova[i], P);
                suite.close(
                    case,
                    &format!("{feature}: eta-squared"),
                    eta_squared(&slices),
                    eta[i],
                    Tol::new(1e-9, 1e-13),
                );
            }
            let (p, _) = MultiGroupTest::WelchAnova.run(&slices);
            if welch[i].is_nan() {
                // A range in which the family does not vary (absent, mostly):
                // R gives no result; STAMP takes the limit (see
                // reference_features.rs).
                suite.holds(
                    case,
                    &format!("{feature}: a constant group, Welch's ANOVA p in [0, 1]"),
                    (0.0..=1.0).contains(&p),
                );
            } else {
                suite.close(case, &format!("{feature}: Welch's ANOVA p"), p, welch[i], P);
            }
            let (p, _) = MultiGroupTest::KruskalWallis.run(&slices);
            if kw[i].is_nan() {
                suite.holds(
                    case,
                    &format!("{feature}: no variation, Kruskal-Wallis p = 1"),
                    p == 1.0 || p.is_nan(),
                );
            } else {
                suite.close(case, &format!("{feature}: Kruskal-Wallis p"), p, kw[i], P);
            }
            let effect = MultiGroupEffectSize::EtaSquaredH.run(&slices);
            if kw_eta[i].is_finite() {
                suite.close(
                    case,
                    &format!("{feature}: eta-squared from H"),
                    effect,
                    kw_eta[i],
                    Tol::new(1e-9, 1e-13),
                );
            } else {
                suite.holds(
                    case,
                    &format!("{feature}: no variation, no eta-squared from H"),
                    effect.is_nan(),
                );
            }
            let (p, _) = brown_forsythe(&slices);
            if bf[i].is_nan() || all_zero {
                suite.holds(
                    case,
                    &format!("{feature}: no spread, Brown-Forsythe p = 1 or undefined"),
                    p == 1.0 || p.is_nan(),
                );
            } else {
                suite.close(case, &format!("{feature}: Brown-Forsythe p"), p, bf[i], P);
            }
            let (p, _) = MultiGroupTest::ChiSquarePresence.run(&slices);
            if chi[i].is_nan() {
                suite.holds(
                    case,
                    &format!("{feature}: present everywhere or nowhere, chi-square p = 1"),
                    p == 1.0,
                );
            } else {
                suite.close(
                    case,
                    &format!("{feature}: chi-square presence p"),
                    p,
                    chi[i],
                    P,
                );
            }
            let effect = MultiGroupEffectSize::CramerV.run(&slices);
            if cramer[i].is_finite() {
                suite.close(
                    case,
                    &format!("{feature}: Cramer's V"),
                    effect,
                    cramer[i],
                    Tol::new(1e-9, 1e-13),
                );
            } else {
                suite.holds(
                    case,
                    &format!("{feature}: present everywhere or nowhere, no Cramer's V"),
                    effect.is_nan(),
                );
            }
        }
    });
    suite.each("glacier_post_hoc", |suite, case| {
        let feature = case.input_text("feature");
        let members = case.input_text_lists("groups");
        let groups: Vec<Vec<f64>> = members.iter().map(|m| data.of(&feature, m)).collect();
        let slices: Vec<&[f64]> = groups.iter().map(Vec::as_slice).collect();
        let names: Vec<String> = (1..=groups.len()).map(|i| format!("g{i}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let pairs = case.input_vecs("pairs");
        let run = |test: PostHocTest| -> Vec<(f64, f64, f64, f64)> {
            let result = test.run(&slices, 0.95, &names).unwrap();
            pairs
                .iter()
                .map(|pair| {
                    let label = format!("g{} : g{}", pair[0], pair[1]);
                    let c = result
                        .comparisons
                        .iter()
                        .find(|c| c.label == label)
                        .unwrap();
                    let PostHocP::Value(p) = c.p_value;
                    (p, c.effect_size, c.lower_ci, c.upper_ci)
                })
                .collect()
        };
        // R's differences and intervals are of group j minus group i.
        let d = case.expected_vec("difference_j_minus_i");
        // ptukey: four or five digits (see reference_python.rs for SciPy).
        let range = Tol::new(2e-4, 2e-5);
        for (test, p_name, ci_name, p_tol, flip) in [
            (
                PostHocTest::TukeyKramer,
                "tukey_p",
                "tukey_ci95",
                range,
                true,
            ),
            (PostHocTest::Scheffe, "scheffe_p", "scheffe_ci95", P, true),
            (
                PostHocTest::GamesHowell,
                "games_howell_p",
                "games_howell_ci95",
                range,
                true,
            ),
            (
                PostHocTest::WelchUncorrected,
                "welch_p",
                "welch_ci95",
                P,
                false,
            ),
        ] {
            let ours = run(test);
            let (p, ci) = (case.expected_vec(p_name), case.expected_vecs(ci_name));
            for k in 0..pairs.len() {
                if p[k].is_nan() {
                    // A pair with the two samples of the Rwenzori: under
                    // two degrees of freedom, where R's ptukey has no value.
                    suite.holds(
                        case,
                        &format!("{p_name} of pair {k}: a p-value"),
                        (0.0..=1.0).contains(&ours[k].0),
                    );
                    continue;
                }
                suite.close(
                    case,
                    &format!("{p_name} of pair {k}"),
                    ours[k].0,
                    p[k],
                    p_tol,
                );
                suite.close(
                    case,
                    &format!("difference of pair {k}"),
                    ours[k].1,
                    -d[k],
                    Tol::new(1e-9, 1e-13),
                );
                let (low, high) = if flip {
                    (-ci[k][1], -ci[k][0])
                } else {
                    (ci[k][0], ci[k][1])
                };
                let ci_tol = if p_tol.rel > 1e-6 {
                    Tol::new(1e-3, 1e-6)
                } else {
                    LIMIT
                };
                suite.close(
                    case,
                    &format!("{ci_name} lower of pair {k}"),
                    ours[k].2,
                    low,
                    ci_tol,
                );
                suite.close(
                    case,
                    &format!("{ci_name} upper of pair {k}"),
                    ours[k].3,
                    high,
                    ci_tol,
                );
            }
        }
        let ours = run(PostHocTest::Dunn);
        for (k, expected) in case.expected_vec("dunn_p").iter().enumerate() {
            suite.close(
                case,
                &format!("Dunn p of pair {k}"),
                ours[k].0,
                *expected,
                P,
            );
        }
    });
    suite.finish();
}

#[test]
fn correlation_with_ph() {
    let data = glacier();
    let mut suite = Suite::load(FILE);
    suite.each("glacier_correlation", |suite, case| {
        let (samples, x) = (case.input_texts("with_value"), case.input_vec("value"));
        let expected = |name: &str| case.expected_vec(name);
        let (r, p, rho, rho_p, slope, intercept) = (
            expected("pearson_r"),
            expected("pearson_p"),
            expected("spearman_rho"),
            expected("spearman_p"),
            expected("slope"),
            expected("intercept"),
        );
        for (i, feature) in case.input_texts("features").iter().enumerate() {
            let y = data.of(feature, &samples);
            let ours = correlation::pearson(&x, &y);
            if r[i].is_nan() {
                suite.holds(
                    case,
                    &format!("{feature}: constant, no correlation"),
                    ours.is_none(),
                );
                continue;
            }
            let Some(ours) = ours else {
                suite.holds(
                    case,
                    &format!("{feature}: STAMP gives no correlation"),
                    false,
                );
                continue;
            };
            suite.close(
                case,
                &format!("{feature}: r"),
                ours,
                r[i],
                Tol::new(1e-9, 1e-12),
            );
            suite.close(
                case,
                &format!("{feature}: Pearson p"),
                correlation::correlation_p_value(ours, x.len()),
                p[i],
                Tol::new(1e-7, 1e-300),
            );
            let ours = CorrelationMethod::Spearman.coefficient(&x, &y).unwrap();
            suite.close(
                case,
                &format!("{feature}: rho"),
                ours,
                rho[i],
                Tol::new(1e-9, 1e-12),
            );
            suite.close(
                case,
                &format!("{feature}: Spearman p"),
                correlation::correlation_p_value(ours, x.len()),
                rho_p[i],
                Tol::new(1e-7, 1e-300),
            );
            let (ours_slope, ours_intercept) = correlation::least_squares(&x, &y).unwrap();
            suite.close(
                case,
                &format!("{feature}: slope"),
                ours_slope,
                slope[i],
                Tol::new(1e-8, 1e-12),
            );
            suite.close(
                case,
                &format!("{feature}: intercept"),
                ours_intercept,
                intercept[i],
                Tol::new(1e-8, 1e-11),
            );
        }
    });
    suite.finish();
}

#[test]
fn two_samples() {
    let data = glacier();
    let mut suite = Suite::load(FILE);
    suite.each("glacier_two_samples", |suite, case| {
        let (i1, i2) = (
            data.sample[&case.input_text("sample1")],
            data.sample[&case.input_text("sample2")],
        );
        let (t1, t2) = (case.input("total1"), case.input("total2"));
        let (seq1, seq2) = (case.input_vec("seq1"), case.input_vec("seq2"));
        let settings = StatsSettings::default();
        let expected = |name: &str| case.expected_vec(name);
        let tests = [
            (SampleTest::ChiSquare, expected("chi_square_p")),
            (SampleTest::ChiSquareYates, expected("chi_square_yates_p")),
            (SampleTest::GTest, expected("g_test_p")),
            (SampleTest::GTestYates, expected("g_test_yates_p")),
            (
                SampleTest::DiffBetweenProp,
                expected("difference_between_proportions_p"),
            ),
        ];
        let intervals = [
            (
                SampleCi::DiffBetweenPropAsymptotic,
                case.expected_vecs("ci_wald"),
                100.0,
            ),
            (
                SampleCi::DiffBetweenPropAsymptoticCc,
                case.expected_vecs("ci_waldcc"),
                100.0,
            ),
            (
                SampleCi::NewcombeWilson,
                case.expected_vecs("ci_score"),
                100.0,
            ),
            (
                SampleCi::RatioProportions,
                case.expected_vecs("ci_ratio"),
                1.0,
            ),
        ];
        for (i, feature) in case.input_texts("features").iter().enumerate() {
            // STAMP's counts are R's.
            let counts = &data.counts[feature];
            suite.close(
                case,
                &format!("{feature}: count in sample 1"),
                counts[i1],
                seq1[i],
                Tol::rel(1e-12),
            );
            suite.close(
                case,
                &format!("{feature}: count in sample 2"),
                counts[i2],
                seq2[i],
                Tol::rel(1e-12),
            );
            for (test, p) in &tests {
                let ours = test.run(seq1[i], seq2[i], t1, t2, &settings, &mut rng_from_seed(1));
                // Yates' correction stops at the expected count (see
                // reference_features.rs): a coverage within a half of it
                // gives p = 1, where GTest has no result or a p-value made
                // by the correction.
                let nearly_expected = (seq1[i] - (seq1[i] + seq2[i]) * t1 / (t1 + t2)).abs() <= 0.5;
                if *test == SampleTest::GTestYates && nearly_expected {
                    suite.holds(
                        case,
                        &format!(
                            "{feature}: within a half of expected, G-test with Yates' p = 1 ({})",
                            ours.two_sided
                        ),
                        (ours.two_sided - 1.0).abs() < 1e-12,
                    );
                } else if p[i].is_nan() {
                    suite.holds(
                        case,
                        &format!(
                            "{feature}: {} declines where R has no result (p = {})",
                            test.name(),
                            ours.two_sided
                        ),
                        ours.two_sided == 1.0,
                    );
                } else {
                    suite.close(
                        case,
                        &format!("{feature}: {} p", test.name()),
                        ours.two_sided,
                        p[i],
                        Tol::new(1e-7, 1e-300),
                    );
                }
            }
            for (ci, limits, scale) in &intervals {
                if limits[i].iter().any(|l| l.is_nan()) {
                    // A ratio with a count of zero (see reference_features.rs).
                    continue;
                }
                let ours = ci.run(seq1[i], seq2[i], t1, t2, 0.95, 0.5);
                let tol = Tol::new(1e-7, 1e-11);
                suite.close(
                    case,
                    &format!("{feature}: {} lower", ci.name()),
                    ours.lower,
                    scale * limits[i][0],
                    tol,
                );
                suite.close(
                    case,
                    &format!("{feature}: {} upper", ci.name()),
                    ours.upper,
                    scale * limits[i][1],
                    tol,
                );
            }
        }
    });
    suite.finish();
}
