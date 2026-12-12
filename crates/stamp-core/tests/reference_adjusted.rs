//! The tests adjusted for covariates, Storey's q-values, White's
//! non-parametric t-test and the bootstrap confidence interval against R.
//!
//! The expected values are in `tests/reference/values/adjusted.json`,
//! written by `tests/reference/cases_adjusted.R`; the file names R and the
//! version of every package used (logistf, coin, ordinal, MASS, ppcor,
//! qvalue, boot, DescTools), and a failure message repeats them with the R
//! call. Each method is run on ordinary data, on too few samples, on data
//! that break its requirements and on data with extreme outliers (see
//! `reference_support`), and the adjusted tests also on every family of
//! the 158 glacier-fed stream samples (`glacier_fed_streams`).
//!
//! Where the source refuses to give a result, STAMP must not invent one:
//! it reports p = 1 with a note saying why. The places where STAMP
//! deliberately answers differently from its source are marked
//! `DELIBERATE`, with where STAMP documents them.

mod reference_support;

use reference_support::{Case, Suite, Tol};
use stamp_core::metadata::Metadata;
use stamp_core::profile_tree::ProfileTree;
use stamp_core::stats::adjusted::{is_numeric_covariate, Covariates, Design};
use stamp_core::stats::correction::Correction;
use stamp_core::stats::two_group::{self, FeatureCounts, GroupOutcome, GroupTest};
use stamp_core::stats::{rng_from_seed, StatsSettings};
use stamp_core::Unclassified;
use std::collections::HashMap;

const FILE: &str = "adjusted.json";
/// p-values and statistics computed in closed form.
const EXACT: Tol = Tol::new(1e-9, 1e-13);
/// Limits of confidence intervals from t quantiles.
const LIMIT: Tol = Tol::new(1e-8, 1e-10);
/// Statistics and estimates of the models fitted by iteration (Firth's
/// logistic regression, ordinal regression): the sources were run with
/// convergence limits of 1e-12 and tighter, and agree with STAMP to eight
/// digits wherever both reach the maximum of the likelihood.
const FITTED: Tol = Tol::new(1e-8, 1e-10);
/// Limits of profile-likelihood intervals, each the root of an equation in
/// a fitted likelihood (R: uniroot to 1e-11).
const PROFILE: Tol = Tol::new(1e-7, 1e-9);
const COVERAGES: [(f64, &str); 3] = [(0.90, "90"), (0.95, "95"), (0.99, "99")];

/// True if a test declined to answer: p = 1 with a note that says why.
fn declined(p: f64, note: &str) -> bool {
    p == 1.0 && !note.is_empty()
}

/// The covariates of a case, read as STAMP reads them: from a metadata
/// table, one row for each sample.
fn covariates(case: &Case) -> Covariates {
    let names = case.input_texts("cov_names");
    if names.is_empty() {
        return Covariates::none();
    }
    let kinds = case.input_texts("cov_kinds");
    let n = if case.category == "dataset" {
        case.input_texts("samples").len()
    } else {
        case.input_vec("y").len()
    };
    let columns: Vec<Vec<String>> = names
        .iter()
        .zip(&kinds)
        .map(|(name, kind)| {
            let key = format!("cov_{name}");
            if kind == "numeric" {
                case.input_vec(&key).iter().map(f64::to_string).collect()
            } else {
                case.input_texts(&key)
            }
        })
        .collect();
    let samples: Vec<String> = (1..=n).map(|i| format!("S{i}")).collect();
    let profile = format!(
        "Feature\t{}\nx\t{}\n",
        samples.join("\t"),
        vec!["1"; n].join("\t")
    );
    let tree = ProfileTree::read(&profile).expect("a profile");
    let mut table = format!("Sample\t{}\n", names.join("\t"));
    for (i, sample) in samples.iter().enumerate() {
        table.push_str(sample);
        for column in &columns {
            table.push('\t');
            table.push_str(&column[i]);
        }
        table.push('\n');
    }
    let (metadata, warnings) = Metadata::read(&table, &tree).expect("metadata");
    assert!(warnings.is_empty(), "{}: {warnings:?}", case.id);
    for (name, kind) in names.iter().zip(&kinds) {
        assert_eq!(
            is_numeric_covariate(&metadata, name),
            kind == "numeric",
            "{}: the kind of covariate '{name}'",
            case.id
        );
    }
    Covariates::from_metadata(&metadata, &names, &samples).expect("covariates")
}

/// The design of a case: groups of the sizes given (the samples in the
/// order of their groups), or a numeric field.
fn design(case: &Case) -> Design {
    let covariates = covariates(case);
    if case.method.ends_with("partial_correlation") || case.id.contains("/numeric_field_") {
        return Design::numeric(&covariates, &case.input_vec("x"));
    }
    let sizes: Vec<usize> = case
        .input_vec("sizes")
        .iter()
        .map(|s| *s as usize)
        .collect();
    if sizes.len() == 2 {
        Design::two_groups(&covariates, sizes[0], sizes[0] + sizes[1])
    } else {
        Design::groups(&covariates, &sizes)
    }
}

fn two_groups(case: &Case) -> bool {
    case.input_vec("sizes").len() == 2
}

/// True if every value is the same.
fn constant(values: &[f64]) -> bool {
    values.iter().all(|v| *v == values[0])
}

#[test]
fn linear_model_matches_lm() {
    let mut suite = Suite::load(FILE);
    suite.each("linear_model", |suite, case| {
        let y = case.input_vec("y");
        let fit = design(case).linear_model(&y);
        if !case.ran() {
            // R: the coefficient is NA (the groups or the field are a
            // combination of the covariates), or no residual degrees of
            // freedom are left.
            suite.holds(
                case,
                &format!(
                    "R gives no result, so STAMP declines (p = {}, note '{}')",
                    fit.p_value, fit.note
                ),
                declined(fit.p_value, fit.note),
            );
            return;
        }
        let single = case.has("estimate");
        let perfect = case.warnings.iter().any(|w| w.contains("perfect fit"));
        if constant(&y) {
            // R: NaN for values that are all zero; for other constant
            // values an F statistic of rounding errors, with the warning
            // "essentially perfect fit".
            suite.holds(
                case,
                "a response that does not vary",
                case.expected("p_f").is_nan() || perfect,
            );
            suite.holds(
                case,
                &format!(
                    "no variation, so STAMP declines (p = {}, note '{}')",
                    fit.p_value, fit.note
                ),
                declined(fit.p_value, fit.note) && fit.p_values() == (0.5, 1.0),
            );
            return;
        }
        if perfect {
            // DELIBERATE: no residual variance, and the variable of
            // interest explains some. R's statistic is a division by
            // rounding error (F of 1e31 here) and it warns that the fit is
            // "essentially perfect"; STAMP reports p = 0 with a note
            // (`Design::linear_model`: "Any difference the variable of
            // interest explains is then taken as real").
            suite.holds(
                case,
                &format!(
                    "a perfect fit: p = 0 with a note (p = {}, note '{}')",
                    fit.p_value, fit.note
                ),
                fit.p_value == 0.0 && !fit.note.is_empty() && fit.partial_r2 == 1.0,
            );
            suite.holds(
                case,
                "R's p-value is as good as zero",
                case.expected("p_f") < 1e-100,
            );
            if single {
                suite.close(
                    case,
                    "estimate",
                    fit.estimate,
                    case.expected("estimate"),
                    EXACT,
                );
            }
            return;
        }
        let mut p_f = case.expected("p_f");
        if p_f.is_nan() && single {
            // The variable of interest explains nothing at all, and the
            // difference between anova's two residual sums of squares came
            // out below zero, which leaves anova without an F: the same test
            // from summary.lm.
            suite.holds(
                case,
                "anova's difference is a rounding error",
                case.expected("partial_eta2").abs() < 1e-12,
            );
            p_f = case.expected("p_two_sided");
        }
        suite.close(case, "F test p", fit.p_value, p_f, EXACT);
        suite.close(
            case,
            "residual df",
            fit.df,
            case.expected("df_residual"),
            EXACT,
        );
        suite.close(
            case,
            "partial eta-squared",
            fit.partial_r2,
            case.expected("partial_eta2"),
            EXACT,
        );
        let second = case.expected("partial_eta2_desctools");
        if !second.is_nan() {
            suite.close(
                case,
                "partial eta-squared (DescTools)",
                fit.partial_r2,
                second,
                EXACT,
            );
        }
        if !single {
            suite.holds(case, "no single coefficient", fit.estimate.is_nan());
            return;
        }
        let (greater, two_sided) = fit.p_values();
        suite.close(
            case,
            "estimate",
            fit.estimate,
            case.expected("estimate"),
            EXACT,
        );
        suite.close(
            case,
            "standard error",
            fit.std_error,
            case.expected("std_error"),
            EXACT,
        );
        suite.close(
            case,
            "two-sided p",
            two_sided,
            case.expected("p_two_sided"),
            EXACT,
        );
        suite.close(
            case,
            "one-sided p",
            greater,
            case.expected("p_greater"),
            EXACT,
        );
        for (coverage, label) in COVERAGES {
            let limits = case.expected_vec(&format!("ci{label}"));
            let half = fit.half_width(coverage);
            suite.close(
                case,
                &format!("{label}% lower limit"),
                fit.estimate - half,
                limits[0],
                LIMIT,
            );
            suite.close(
                case,
                &format!("{label}% upper limit"),
                fit.estimate + half,
                limits[1],
                LIMIT,
            );
        }
    });
    suite.finish();
}

/// The partial correlation is the linear model with a numeric field as the
/// variable of interest. ppcor computes it another way (from the inverse of
/// the covariance matrix of the response, the field and the covariates).
#[test]
fn partial_correlation_matches_ppcor() {
    let mut suite = Suite::load(FILE);
    suite.each("partial_correlation", |suite, case| {
        let y = case.input_vec("y");
        let fit = design(case).linear_model(&y);
        let (lm_r, lm_p) = (case.expected("lm_partial_r"), case.expected("lm_p_value"));
        let generalised = case.warnings.iter().any(|w| w.contains("Moore-Penrose"));
        let refused = case.expected_flag("ppcor_refused");
        if !generalised && !refused {
            suite.close(
                case,
                "partial r",
                fit.partial_r(),
                case.expected("estimate"),
                EXACT,
            );
            suite.close(case, "p", fit.p_value, case.expected("p_value"), EXACT);
            suite.close(case, "partial r (lm)", fit.partial_r(), lm_r, EXACT);
            suite.close(case, "p (lm)", fit.p_value, lm_p, EXACT);
            return;
        }
        // The covariance matrix cannot be inverted: pcor.test stops
        // ("computationally singular") or goes on with a generalised
        // inverse, whose results are not partial correlations (r = -0.22,
        // p = 0.38 for a field that is one of the covariates in other
        // units; r = -1 where the response rises exactly with the field;
        // r = 0.07 with no residual degrees of freedom). The reference is
        // then R's lm.
        let perfect = case.warnings.iter().any(|w| w.contains("perfect fit"));
        if lm_r.is_nan() || constant(&y) {
            // lm: the coefficient is NA, there are no residual degrees of
            // freedom, or the response does not vary.
            suite.holds(
                case,
                &format!(
                    "lm gives no result, so STAMP declines (p = {}, note '{}')",
                    fit.p_value, fit.note
                ),
                declined(fit.p_value, fit.note) && fit.partial_r() == 0.0,
            );
        } else if perfect {
            // DELIBERATE: as for the linear model, a perfect fit is r = 1
            // or -1 with p = 0 and a note (`Design::linear_model`).
            suite.close(case, "partial r", fit.partial_r(), lm_r, EXACT);
            suite.holds(
                case,
                "a perfect fit: p = 0 with a note",
                fit.p_value == 0.0 && !fit.note.is_empty(),
            );
        } else {
            // DELIBERATE: a covariate that is a combination of the others
            // is left out, "as R's `lm` does" (`Qr` in adjusted.rs), where
            // pcor.test stops.
            suite.holds(
                case,
                "a covariate is a combination of the others",
                case.expected("columns_independent") < case.expected("columns_given"),
            );
            suite.close(case, "partial r (lm)", fit.partial_r(), lm_r, EXACT);
            suite.close(case, "p (lm)", fit.p_value, lm_p, EXACT);
        }
    });
    suite.finish();
}

#[test]
fn firth_logistic_regression_matches_logistf() {
    let mut suite = Suite::load(FILE);
    suite.each("firth_logistic", |suite, case| {
        let present: Vec<bool> = case.input_vec("present").iter().map(|v| *v > 0.5).collect();
        let design = design(case);
        let fit = design.logistic(&present, 0.95);
        if !case.ran() {
            // The groups are a combination of the covariates.
            suite.holds(
                case,
                &format!(
                    "no model to fit, so STAMP declines (p = {}, note '{}')",
                    fit.p_value, fit.note
                ),
                declined(fit.p_value, fit.note),
            );
            return;
        }
        if present.iter().all(|p| *p == present[0]) {
            // DELIBERATE: present in every sample, or in none. Firth's
            // penalty still gives estimates (logistf: p of 0.94 to 0.998
            // here), but there is nothing to compare, as Fisher's test
            // finds: p = 1 with a note (`Design::logistic`; the user
            // documentation, statistics.rst: "A feature present in every
            // sample, or in none, cannot be tested and has a p-value of
            // 1").
            suite.holds(
                case,
                &format!(
                    "present in all samples or none: p = 1 with a note (p = {}, note '{}')",
                    fit.p_value, fit.note
                ),
                declined(fit.p_value, fit.note),
            );
            return;
        }
        let statistic = case.expected("statistic");
        if case.expected("columns") >= case.input_vec("y").len() as f64 {
            // DELIBERATE: no more samples than columns of the design (the
            // intercept, the covariates and the groups). logistf still
            // returns a number for such a saturated model; STAMP declines,
            // as lm does (`TOO_FEW_FOR_MODEL` in adjusted.rs).
            suite.holds(
                case,
                &format!(
                    "as many columns as samples: declined (p = {}, note '{}')",
                    fit.p_value, fit.note
                ),
                declined(fit.p_value, fit.note) && fit.note.contains("too few samples"),
            );
            return;
        }
        suite.close(case, "statistic", fit.statistic, statistic, FITTED);
        suite.close(case, "df", fit.df, case.expected("df"), EXACT);
        // Near p = 1 the p-value changes as the square root of the
        // statistic, so a statistic of rounding error (1e-13) moves it by
        // 1e-7.
        let p_tolerance = if statistic < 1e-9 {
            Tol::new(1e-8, 1e-4)
        } else {
            FITTED
        };
        suite.close(
            case,
            "p",
            fit.p_value,
            case.expected("p_value"),
            p_tolerance,
        );
        if !case.has("estimate") {
            suite.holds(case, "no single coefficient", fit.estimate.is_nan());
            return;
        }
        suite.close(
            case,
            "estimate",
            fit.estimate,
            case.expected("estimate"),
            FITTED,
        );
        // The one-sided p-value is from the signed root of the statistic.
        suite.close(
            case,
            "one-sided p",
            fit.p_values().0,
            case.expected("p_greater"),
            p_tolerance,
        );
        for (coverage, label) in COVERAGES {
            let fit = design.logistic(&present, coverage);
            let own = case.expected_vec(&format!("ci{label}"));
            let confirmed = case.expected_vec(&format!("ci{label}_confirmed"));
            let defined = case.expected_vec(&format!("ci{label}_by_definition"));
            for (side, name, actual) in [(0, "lower", fit.lower), (1, "upper", fit.upper)] {
                if confirmed[side] > 0.5 {
                    // logistf's own limit, which its own test of the
                    // coefficient held there confirms.
                    suite.close(
                        case,
                        &format!("{label}% {name} limit"),
                        actual,
                        own[side],
                        PROFILE,
                    );
                } else {
                    // logistf's search (logistpl) stops short of some
                    // limits: -17.87 where the fall in the penalised
                    // likelihood reaches the 99% quantile only at -23.21.
                    // The reference is then the limit from Firth's
                    // penalised likelihood written out and maximised with
                    // optim, which is good to about six digits.
                    //
                    // With the coefficient held, the penalised likelihood
                    // of the others can have several maxima, and the
                    // profile likelihood is the highest of them. logistf
                    // follows the one that continues from the estimates
                    // (limits of -9.69 and 24.07 where the definition gives
                    // -11.61 and 25.00). STAMP takes the higher of the
                    // maxima it reaches from the estimates and from its
                    // last fit, which is the definition's limit in most
                    // cases.
                    //
                    // KNOWN LIMITATION: three 99% upper limits (a feature
                    // in 29 of 30 samples, or complete separation; odds
                    // ratios of e^9 to e^25) have a still higher maximum
                    // far from the estimates, which only starts away from
                    // them find. There STAMP gives logistf's limit, the
                    // inner of the two (`profile_bound` documents it).
                    let by_definition =
                        (actual - defined[side]).abs() <= 1e-8 + 1e-6 * defined[side].abs();
                    let as_logistf = label == "99"
                        && name == "upper"
                        && (actual - own[side]).abs() <= 1e-8 + 1e-6 * own[side].abs()
                        && own[side] < defined[side];
                    suite.holds(
                        case,
                        &format!(
                            "{label}% {name} limit: STAMP {actual}, the definition {}, logistf {}",
                            defined[side], own[side]
                        ),
                        by_definition || as_logistf,
                    );
                }
            }
        }
    });
    suite.finish();
}

#[test]
fn stratified_rank_tests_match_coin() {
    let mut suite = Suite::load(FILE);
    for method in ["stratified_wilcoxon", "stratified_kruskal_wallis"] {
        suite.each(method, |suite, case| {
            let fit = design(case).rank_test(&case.input_vec("y"));
            let p_name = if method == "stratified_wilcoxon" {
                "p_two_sided"
            } else {
                "p_value"
            };
            // coin: no stratum has two samples (an error), or no rank sum
            // can vary within the strata (NaN, or, for several groups, a
            // statistic of rounding error with the warning "The
            // conditional covariance matrix has zero diagonal elements").
            let nothing_to_compare = !case.ran()
                || case.expected(p_name).is_nan()
                || (method == "stratified_kruskal_wallis"
                    && !case.warnings.is_empty()
                    && case.expected("statistic").abs() < 1e-9);
            if nothing_to_compare {
                suite.holds(
                    case,
                    &format!(
                        "coin gives no result, so STAMP declines (p = {}, note '{}')",
                        fit.p_value, fit.note
                    ),
                    declined(fit.p_value, fit.note),
                );
                return;
            }
            // With a stratum of one sample (which coin's wilcox_test and
            // kruskal_test refuse) the reference is coin's
            // independence_test of the ranks over all samples, which is
            // what they compute, on the samples of the other strata.
            if method == "stratified_wilcoxon" {
                let (greater, two_sided) = fit.p_values();
                suite.close(case, "z", fit.z, case.expected("z"), EXACT);
                suite.close(case, "two-sided p", two_sided, case.expected(p_name), EXACT);
                suite.close(
                    case,
                    "one-sided p",
                    greater,
                    case.expected("p_greater"),
                    EXACT,
                );
            } else {
                suite.close(
                    case,
                    "statistic",
                    fit.statistic,
                    case.expected("statistic"),
                    EXACT,
                );
                suite.close(case, "df", fit.df, case.expected("df"), EXACT);
                suite.close(case, "p", fit.p_value, case.expected(p_name), EXACT);
                suite.holds(case, "no z for several groups", fit.z.is_nan());
            }
        });
    }
    suite.finish();
}

#[test]
fn ordinal_regression_matches_clm() {
    let mut suite = Suite::load(FILE);
    suite.each("ordinal_regression", |suite, case| {
        let fit = design(case).rank_test(&case.input_vec("y"));
        if !case.ran() {
            // The response has one value only (clm: an error), or the
            // groups are a combination of the covariates.
            suite.holds(
                case,
                &format!(
                    "no model to fit, so STAMP declines (p = {}, note '{}')",
                    fit.p_value, fit.note
                ),
                declined(fit.p_value, fit.note),
            );
            return;
        }
        // Where the groups separate the values the likelihood has no
        // maximum, and clm stops with "Hessian is numerically singular";
        // its likelihood-ratio statistic is then that of the limit of the
        // likelihood, which STAMP reports too (`ordinal_fit` in
        // adjusted.rs) and MASS::polr confirms.
        let statistic = case.expected("statistic");
        if case.expected("columns") >= case.input_vec("y").len() as f64 {
            // DELIBERATE: no more samples than columns of the design (the
            // intercept, the covariates and the groups). clm still
            // returns a number for such a saturated model; STAMP declines,
            // as lm does (`TOO_FEW_FOR_MODEL` in adjusted.rs).
            suite.holds(
                case,
                &format!(
                    "as many columns as samples: declined (p = {}, note '{}')",
                    fit.p_value, fit.note
                ),
                declined(fit.p_value, fit.note) && fit.note.contains("too few samples"),
            );
            return;
        }
        suite.close(case, "statistic", fit.statistic, statistic, FITTED);
        suite.close(case, "df", fit.df, case.expected("df"), EXACT);
        // Near p = 1 the p-value changes as the square root of the
        // statistic, so a statistic of rounding error (1e-13) moves it by
        // 1e-7.
        let p_tolerance = if statistic < 1e-9 {
            Tol::new(1e-8, 1e-4)
        } else {
            FITTED
        };
        suite.close(
            case,
            "p",
            fit.p_value,
            case.expected("p_value"),
            p_tolerance,
        );
        // The second source: MASS::polr, or R's glm for a response of two
        // values. polr's optimiser (optim) leaves the log likelihood about
        // 1e-6 short, in absolute terms.
        let second = case.expected("second_statistic");
        if !second.is_nan() {
            suite.close(
                case,
                if case.expected_flag("second_is_polr") {
                    "statistic (polr)"
                } else {
                    "statistic (glm)"
                },
                fit.statistic,
                second,
                Tol::new(1e-5, 1e-5),
            );
        }
        if two_groups(case) && statistic > 1e-9 {
            // The sign of z is that of the coefficient of the first group.
            suite.holds(
                case,
                &format!(
                    "z ({}) has the sign of clm's coefficient ({})",
                    fit.z,
                    case.expected("beta")
                ),
                (fit.z > 0.0) == (case.expected("beta") > 0.0),
            );
            suite.close(case, "z squared", fit.z * fit.z, statistic, FITTED);
        }
    });
    suite.finish();
}

/// Storey's q-values and estimate of pi_0 against Bioconductor's qvalue.
///
/// STAMP estimates pi_0 as `pi0est(p, lambda = seq(0.05, 0.95, 0.05),
/// pi0.method = "bootstrap")` does, which draws nothing: the lambda whose
/// estimate has the smallest mean squared error about the 10% quantile of
/// the estimates. The lambda, the estimate there and the q-values must be
/// qvalue's; what STAMP adds is that an estimate it cannot trust is not
/// used.
#[test]
fn storey_q_values_match_qvalue() {
    let mut suite = Suite::load(FILE);
    suite.each("storey", |suite, case| {
        let p = case.input_vec("p");
        let lambdas = case.input_vec("lambda");
        let result = Correction::Storey.correct(&p, 0.05, &mut rng_from_seed(1));
        let info = |name: &str| {
            result
                .info
                .iter()
                .find(|(n, _)| *n == name)
                .unwrap_or_else(|| panic!("no '{name}'"))
                .1
        };
        let (lambda, pi0, used) = (info("Lambda"), info("Estimated pi_0"), info("pi_0 used"));
        let again = Correction::Storey.correct(&p, 0.05, &mut rng_from_seed(2));
        suite.holds(
            case,
            "the result does not depend on the seed",
            again.values == result.values && again.info == result.info,
        );
        let Some(index) = lambdas.iter().position(|l| *l == lambda) else {
            suite.holds(
                case,
                &format!("lambda ({lambda}) is one of 0.05, 0.10, ..., 0.95"),
                false,
            );
            return;
        };

        if case.expected_flag("pi0est_refused") {
            // No p-value reaches the largest lambda, 0.95: pi0est's table
            // of the p-values by lambda comes out short and it stops
            // ("missing values and NaN's not allowed"). STAMP's estimate
            // is then compared at its lambda alone (where pi0est refuses
            // an estimate of zero), and is not used (below).
            let at_lambda = case.expected_vec("pi0_at_lambda")[index];
            suite.close(
                case,
                &format!("pi_0 at lambda = {lambda}"),
                pi0,
                if at_lambda.is_nan() { 0.0 } else { at_lambda },
                EXACT,
            );
            suite.holds(
                case,
                "no p-value reaches 0.95, so the estimate is not used",
                case.expected("largest_p") < 0.95 && used == 1.0 && used != pi0,
            );
        } else {
            suite.close(
                case,
                "pi_0 (pi0est, bootstrap)",
                pi0,
                case.expected("qvalue_pi0"),
                EXACT,
            );
            suite.holds(
                case,
                &format!("lambda = {lambda} is the one pi0est chose"),
                case.expected_vec("qvalue_chose")[index] > 0.5,
            );
            suite.close(
                case,
                &format!("pi_0 at lambda = {lambda}"),
                pi0,
                case.expected_vec("pi0_at_lambda")[index],
                EXACT,
            );
        }

        if used == pi0 {
            suite.close_all(
                case,
                "q-value",
                &result.values,
                &case.expected_vecs("q_at_lambda")[index],
                EXACT,
            );
            if !case.expected_flag("qvalue_refused") {
                suite.close_all(
                    case,
                    "q-value (qvalue with the bootstrap estimate)",
                    &result.values,
                    &case.expected_vec("qvalue_q"),
                    EXACT,
                );
            }
        } else {
            // DELIBERATE: an estimate that cannot be trusted is not used
            // (`storey` in correction.rs; docs/design/CHANGES_FROM_PYTHON.md, bug
            // 28): no p-value at or above lambda, none that reaches 0.95,
            // or a standard error above a quarter of the estimate. pi_0 =
            // 1 then, which gives the Benjamini-Hochberg q-values
            // (`qvalue(p, pi0 = 1)`), with a warning.
            let above = p.iter().filter(|v| **v >= lambda).count() as f64;
            let share = above / p.len() as f64;
            let error = (share * (1.0 - share) / p.len() as f64).sqrt() / (1.0 - lambda);
            suite.holds(
                case,
                &format!(
                    "pi_0 = {pi0} is not used: no p-value at or above lambda ({above}), none reaches 0.95 (largest {}), or its standard error ({error}) is above a quarter of it",
                    case.expected("largest_p")
                ),
                used == 1.0
                    && result.warning.is_some()
                    && (above == 0.0 || case.expected("largest_p") < 0.95 || error > 0.25 * pi0),
            );
            suite.close_all(
                case,
                "q-value (pi_0 = 1)",
                &result.values,
                &case.expected_vec("q_pi0_1"),
                EXACT,
            );
        }
    });
    suite.finish();
}

/// White's test of the features of a case: the rows are counts of the
/// features in the samples, those of the first group first, and the
/// parent of every feature is the sample's total.
fn white_outcomes(case: &Case) -> Vec<GroupOutcome> {
    let counts = case.input_vecs("counts");
    let n1 = case.input("size1") as usize;
    let samples = counts[0].len();
    let totals: Vec<f64> = (0..samples)
        .map(|j| counts.iter().map(|row| row[j]).sum())
        .collect();
    let features: Vec<FeatureCounts<'_>> = counts
        .iter()
        .map(|row| FeatureCounts {
            seq1: &row[..n1],
            seq2: &row[n1..],
            parent1: &totals[..n1],
            parent2: &totals[n1..],
        })
        .collect();
    let settings = StatsSettings {
        replicates: case.input("replicates") as usize,
        ..StatsSettings::default()
    };
    GroupTest::White
        .run_all(
            &features,
            0.95,
            &settings,
            &mut rng_from_seed(1),
            &mut |_, _| true,
        )
        .expect("not cancelled")
}

/// `actual` must lie in the band of the reference distribution (see
/// "the bootstrap interval" in cases_adjusted.R).
fn in_band(suite: &mut Suite, case: &Case, what: &str, actual: f64, band: &[f64]) {
    // The exact distributions are rounded to twelve digits.
    let slack = 1e-10 * band[0].abs().max(band[1].abs()) + 1e-15;
    suite.holds(
        case,
        &format!(
            "{what}: STAMP {actual:e}, the reference between {:e} and {:e}",
            band[0], band[1]
        ),
        actual >= band[0] - slack && actual <= band[1] + slack,
    );
}

/// White's non-parametric t-test against the method of Metastats (White,
/// Nagarajan and Pop 2009) with every relabelling of the samples
/// enumerated, which gives the exact p-values that STAMP's random
/// relabellings estimate. With a group of fewer than eight samples the
/// null statistics of all frequently observed features are pooled.
/// Sparse features are tested by Fisher's exact test (`fisher.test`), with
/// the interval of DescTools `BinomDiffCI(method = "waldcc")`.
#[test]
fn whites_test_matches_metastats_enumerated() {
    let mut suite = Suite::load(FILE);
    suite.each("white", |suite, case| {
        let outcomes = white_outcomes(case);
        let replicates = case.input("replicates") as usize;
        if !case.ran() {
            // A group of one sample: R's t.test has "not enough
            // observations" and Metastats gives NA
            // (docs/design/CHANGES_FROM_PYTHON.md, bug 31).
            for (r, out) in outcomes.iter().enumerate() {
                suite.holds(
                    case,
                    &format!("feature {r}: declined"),
                    declined(out.two_sided, out.note),
                );
            }
            return;
        }
        let sparse = case.expected_vec("is_sparse");
        let value = |name: &str, r: usize| case.expected_vec(name)[r];
        let counts = case.input_vecs("counts");
        let samples = counts[0].len();
        let totals: Vec<f64> = (0..samples)
            .map(|j| counts.iter().map(|row| row[j]).sum())
            .collect();
        for (r, out) in outcomes.iter().enumerate() {
            let what = |name: &str| format!("feature {r}: {name}");
            if sparse[r] > 0.5 {
                suite.holds(
                    case,
                    &what("Fisher's test is noted"),
                    out.note.contains("Fisher"),
                );
                suite.close(
                    case,
                    &what("Fisher two-sided p"),
                    out.two_sided,
                    value("fisher_two_sided", r),
                    EXACT,
                );
                suite.close(
                    case,
                    &what("Fisher one-sided p"),
                    out.one_sided,
                    value("fisher_one_sided", r),
                    EXACT,
                );
                suite.close(
                    case,
                    &what("difference"),
                    out.effect_size,
                    value("waldcc_estimate", r),
                    EXACT,
                );
                suite.close(
                    case,
                    &what("lower limit"),
                    out.lower_ci,
                    value("waldcc_lower", r),
                    LIMIT,
                );
                suite.close(
                    case,
                    &what("upper limit"),
                    out.upper_ci,
                    value("waldcc_upper", r),
                    LIMIT,
                );
                continue;
            }
            suite.close(
                case,
                &what("difference"),
                out.effect_size,
                value("effect", r),
                EXACT,
            );
            let proportions: Vec<f64> = counts[r].iter().zip(&totals).map(|(c, t)| c / t).collect();
            let constant = proportions.iter().all(|&p| p == proportions[0]);
            if constant {
                // DELIBERATE: a feature with the same proportion in every
                // sample gives the statistic 0 under every relabelling,
                // none more extreme, so Metastats (and STAMP v2) give it
                // p = 0 (1/(B + 1) when sampled), and with pooled null
                // statistics the share of the other features' statistics
                // above 0 (0 when all are constant); STAMP gives two-sided
                // 1 and one-sided 0.5 either way, keeping its statistics in
                // the pool, so the other features' p-values are still
                // compared with Metastats (docs/design/CHANGES_FROM_PYTHON.md).
                suite.holds(
                    case,
                    &what("no difference: two-sided p 1, one-sided 0.5"),
                    out.two_sided == 1.0 && out.one_sided == 0.5,
                );
                continue;
            }
            // With pooled null statistics the p-value is a share of
            // `replicates` x (frequent features) statistics, but those of
            // one relabelling are not independent: it is as precise as
            // `replicates` draws. Otherwise it is (more extreme + 1) /
            // (replicates + 1), within 1 / replicates of the share.
            suite.close_estimate(
                case,
                &what("two-sided p"),
                out.two_sided,
                value("exact_two_sided", r),
                replicates,
            );
            suite.close_estimate(
                case,
                &what("one-sided p"),
                out.one_sided,
                value("exact_greater", r),
                replicates,
            );
            // The bootstrap interval of the difference (see
            // `bootstrap_intervals_match_boot`).
            in_band(
                suite,
                case,
                &what("95% lower limit"),
                out.lower_ci / 100.0,
                &case.expected_vecs("ci95_lower_band")[r],
            );
            in_band(
                suite,
                case,
                &what("95% upper limit"),
                out.upper_ci / 100.0,
                &case.expected_vecs("ci95_upper_band")[r],
            );
        }
    });
    suite.finish();
}

/// The interval "DP: bootstrap" of the Mann-Whitney, White, Wilcoxon and
/// presence tests: the percentile interval of the difference between the
/// mean proportions, each group resampled with replacement (the pairs, for
/// paired samples), against `boot::boot` and `boot.ci(type = "perc")`, or
/// every bootstrap sample enumerated for tiny groups.
///
/// Limits from different random draws differ by chance, so STAMP's limit
/// (from 200,000 draws) must lie in a band of the reference distribution:
/// between its values at q - d and q + d, where q is the tail of the
/// coverage and d five standard errors of the share of draws below a value
/// (binomial; for both sets of draws) plus two draws for the convention of
/// which ordered value is the limit. For a 95% interval that is the values
/// at 2.25% and 2.75%.
#[test]
fn bootstrap_intervals_match_boot() {
    let mut suite = Suite::load(FILE);
    for (method, paired) in [("bootstrap_ci", false), ("bootstrap_ci_paired", true)] {
        suite.each(method, |suite, case| {
            let (a, b) = (case.input_vec("group1"), case.input_vec("group2"));
            let replicates = case.input("replicates") as usize;
            for (coverage, label) in COVERAGES {
                let mut rng = rng_from_seed(1);
                let out = if paired {
                    two_group::wilcoxon_signed_rank(&a, &b, coverage, replicates, &mut rng)
                } else {
                    two_group::mann_whitney(&a, &b, coverage, replicates, &mut rng)
                };
                suite.close(
                    case,
                    "difference",
                    out.effect_size,
                    100.0 * case.expected("difference"),
                    EXACT,
                );
                for (name, limit) in [("lower", out.lower_ci), ("upper", out.upper_ci)] {
                    in_band(
                        suite,
                        case,
                        &format!("{label}% {name} limit"),
                        limit / 100.0,
                        &case.expected_vec(&format!("{name}_band{label}")),
                    );
                }
                // The presence tests report the interval of the rank test
                // of the same design.
                let ones = vec![1.0; a.len().max(b.len())];
                let features = [FeatureCounts {
                    seq1: &a,
                    seq2: &b,
                    parent1: &ones[..a.len()],
                    parent2: &ones[..b.len()],
                }];
                let settings = StatsSettings {
                    replicates,
                    ..StatsSettings::default()
                };
                let test = if paired {
                    GroupTest::McNemar
                } else {
                    GroupTest::FisherPresence
                };
                let presence = &test
                    .run_all(
                        &features,
                        coverage,
                        &settings,
                        &mut rng_from_seed(1),
                        &mut |_, _| true,
                    )
                    .expect("not cancelled")[0];
                suite.holds(
                    case,
                    &format!("{label}%: {} reports the same interval", test.name()),
                    presence.lower_ci == out.lower_ci && presence.upper_ci == out.upper_ci,
                );
            }
        });
    }
    suite.finish();
}

/// The percentages of every family of the glacier-fed stream samples
/// (`examples/GlacierFedStreams`), as STAMP builds them by default, by
/// lineage ("Domain|...|Family"), and the position of each sample.
fn glacier() -> (HashMap<String, Vec<f64>>, HashMap<String, usize>) {
    let path = format!(
        "{}/../../examples/GlacierFedStreams/glacier_streams.spf.gz",
        env!("CARGO_MANIFEST_DIR")
    );
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    // The profile is kept gzip-compressed.
    let text =
        stamp_core::text::decode(&stamp_core::text::decompress(&bytes).unwrap()).into_owned();
    let tree = ProfileTree::read(&text).expect("the profile");
    let names: Vec<&str> = tree.sample_names().iter().map(String::as_str).collect();
    let profile = tree
        .profile(&names, None, "Family", Unclassified::ProportionsOnly)
        .expect("families");
    let percent = profile
        .features()
        .iter()
        .map(|f| (f.hierarchy.join("|"), profile.percentages(f)))
        .collect();
    let sample = profile
        .sample_names
        .iter()
        .enumerate()
        .map(|(i, name)| (name.clone(), i))
        .collect();
    (percent, sample)
}

/// Comparisons of one quantity over the families of a data set, reported
/// as one line: how many families disagree, and the worst of them.
struct Families {
    what: &'static str,
    tol: Tol,
    checked: usize,
    failed: usize,
    worst: (f64, String),
}

impl Families {
    fn new(what: &'static str, tol: Tol) -> Families {
        Families {
            what,
            tol,
            checked: 0,
            failed: 0,
            worst: (0.0, String::new()),
        }
    }

    /// As `Suite::close`.
    fn close(&mut self, family: &str, actual: f64, expected: f64) {
        self.checked += 1;
        let (agree, error) = if expected.is_nan() || actual.is_nan() {
            (expected.is_nan() && actual.is_nan(), f64::INFINITY)
        } else if expected.is_infinite() || actual.is_infinite() {
            (expected == actual, f64::INFINITY)
        } else {
            let difference = (actual - expected).abs();
            (
                difference <= self.tol.abs.max(self.tol.rel * expected.abs()),
                difference / expected.abs().max(1e-300),
            )
        };
        if !agree {
            self.failed += 1;
            if error >= self.worst.0 {
                self.worst = (
                    error,
                    format!("{family}: STAMP {actual:e}, reference {expected:e}"),
                );
            }
        }
    }

    /// Something that must hold for a family.
    fn holds(&mut self, family: &str, holds: bool, otherwise: String) {
        self.checked += 1;
        if !holds {
            self.failed += 1;
            self.worst = (f64::INFINITY, format!("{family}: {otherwise}"));
        }
    }

    fn report(self, suite: &mut Suite, case: &Case) {
        suite.holds(
            case,
            &format!(
                "{}: {} of {} families disagree; the worst is {}",
                self.what, self.failed, self.checked, self.worst.1
            ),
            self.failed == 0 && self.checked > 0,
        );
    }
}

/// The tests adjusted for covariates on a real data set: the 158 samples
/// of glacier-fed streams, every family (the 200 most abundant for ordinal
/// regression), the upstream against the downstream reaches and the nine
/// mountain ranges. R reads the profile and metadata files itself, so the
/// table is built twice. The tolerances are those of the made-up data.
#[test]
fn glacier_fed_streams() {
    let (percent, position) = glacier();
    let mut suite = Suite::load(FILE);
    let values = |case: &Case| -> Vec<(String, Vec<f64>)> {
        let samples = case.input_texts("samples");
        case.input_texts("features")
            .into_iter()
            .map(|feature| {
                let all = percent
                    .get(&feature)
                    .unwrap_or_else(|| panic!("STAMP has no family '{feature}'"));
                let y = samples.iter().map(|s| all[position[s]]).collect();
                (feature, y)
            })
            .collect()
    };

    suite.each("glacier_linear_model", |suite, case| {
        let design = design(case);
        let single = case.has("estimate");
        let expected = |name: &str| case.expected_vec(name);
        let (ran, p_f, eta2) = (expected("ran"), expected("p_f"), expected("partial_eta2"));
        let mut declines = Families::new("no variation: declined", EXACT);
        let mut p = Families::new("F test p", EXACT);
        let mut effect = Families::new("partial eta-squared", EXACT);
        let mut estimate = Families::new("estimate", EXACT);
        let mut error = Families::new("standard error", EXACT);
        let mut two_sided = Families::new("two-sided p", EXACT);
        let mut greater = Families::new("one-sided p", EXACT);
        let mut limits = Families::new("95% limits", LIMIT);
        for (i, (family, y)) in values(case).iter().enumerate() {
            let fit = design.linear_model(y);
            if ran[i] < 0.5 || constant(y) || p_f[i].is_nan() {
                declines.holds(
                    family,
                    declined(fit.p_value, fit.note),
                    format!("p = {}, note '{}'", fit.p_value, fit.note),
                );
                continue;
            }
            p.close(family, fit.p_value, p_f[i]);
            effect.close(family, fit.partial_r2, eta2[i]);
            if single {
                let (one, two) = fit.p_values();
                estimate.close(family, fit.estimate, expected("estimate")[i]);
                error.close(family, fit.std_error, expected("std_error")[i]);
                two_sided.close(family, two, expected("p_two_sided")[i]);
                greater.close(family, one, expected("p_greater")[i]);
                let ci = &case.expected_vecs("ci95")[i];
                let half = fit.half_width(0.95);
                limits.close(family, fit.estimate - half, ci[0]);
                limits.close(family, fit.estimate + half, ci[1]);
            }
        }
        let mut all = vec![p, effect];
        if declines.checked > 0 {
            all.push(declines);
        }
        if single {
            all.extend([estimate, error, two_sided, greater, limits]);
        }
        for families in all {
            families.report(suite, case);
        }
    });

    suite.each("glacier_firth_logistic", |suite, case| {
        let design = design(case);
        let single = case.has("estimate");
        let expected = |name: &str| case.expected_vec(name);
        let (ran, reference, df) = (expected("ran"), expected("statistic"), expected("df"));
        let mut declines = Families::new("present in every sample or none: declined", EXACT);
        let mut answers = Families::new("a result where logistf gives one", EXACT);
        let mut statistic = Families::new("statistic", FITTED);
        let mut freedom = Families::new("df", EXACT);
        // The tolerance of the p-value for a statistic of rounding error,
        // as in `firth_logistic_regression_matches_logistf`.
        let mut p = Families::new("p", FITTED);
        let mut p_of_nothing = Families::new("p of a statistic below 1e-9", Tol::new(1e-8, 1e-4));
        let mut estimate = Families::new("estimate", FITTED);
        // The limits are logistf's own where its test confirms them, and
        // otherwise from the definition (see
        // `firth_logistic_regression_matches_logistf`).
        let mut limits = Families::new("95% limits", PROFILE);
        let mut defined = Families::new("95% limits (from the definition)", Tol::new(1e-6, 1e-8));
        for (i, (family, y)) in values(case).iter().enumerate() {
            let present: Vec<bool> = y.iter().map(|v| *v > 0.0).collect();
            let fit = design.logistic(&present, 0.95);
            if ran[i] < 0.5 {
                declines.holds(
                    family,
                    declined(fit.p_value, fit.note),
                    format!("p = {}, note '{}'", fit.p_value, fit.note),
                );
                continue;
            }
            answers.holds(
                family,
                fit.note.is_empty(),
                format!(
                    "note '{}' where logistf gives p = {}",
                    fit.note,
                    expected("p_value")[i]
                ),
            );
            if !fit.note.is_empty() {
                continue;
            }
            statistic.close(family, fit.statistic, reference[i]);
            freedom.close(family, fit.df, df[i]);
            if reference[i] < 1e-9 {
                p_of_nothing.close(family, fit.p_value, expected("p_value")[i]);
            } else {
                p.close(family, fit.p_value, expected("p_value")[i]);
            }
            if single {
                estimate.close(family, fit.estimate, expected("estimate")[i]);
                let ci = &case.expected_vecs("ci95")[i];
                let confirmed = &case.expected_vecs("ci95_confirmed")[i];
                let by_definition = &case.expected_vecs("ci95_by_definition")[i];
                for (side, actual) in [(0, fit.lower), (1, fit.upper)] {
                    if confirmed[side] > 0.5 {
                        limits.close(family, actual, ci[side]);
                    } else {
                        defined.close(family, actual, by_definition[side]);
                    }
                }
            }
        }
        let mut all = vec![answers, statistic, freedom, p];
        if single {
            all.extend([estimate, limits]);
        }
        for optional in [declines, p_of_nothing, defined] {
            if optional.checked > 0 {
                all.push(optional);
            }
        }
        for families in all {
            families.report(suite, case);
        }
    });

    suite.each("glacier_stratified_wilcoxon", |suite, case| {
        let design = design(case);
        let (ran, z, p_two) = (
            case.expected_vec("ran"),
            case.expected_vec("z"),
            case.expected_vec("p_two_sided"),
        );
        let mut declines = Families::new("no variation: declined", EXACT);
        let mut statistic = Families::new("z", EXACT);
        let mut p = Families::new("two-sided p", EXACT);
        for (i, (family, y)) in values(case).iter().enumerate() {
            let fit = design.rank_test(y);
            if ran[i] < 0.5 || p_two[i].is_nan() {
                declines.holds(
                    family,
                    declined(fit.p_value, fit.note),
                    format!("p = {}, note '{}'", fit.p_value, fit.note),
                );
                continue;
            }
            statistic.close(family, fit.z, z[i]);
            p.close(family, fit.p_value, p_two[i]);
        }
        if declines.checked > 0 {
            declines.report(suite, case);
        }
        statistic.report(suite, case);
        p.report(suite, case);
    });

    suite.each("glacier_ordinal_regression", |suite, case| {
        let design = design(case);
        let expected = |name: &str| case.expected_vec(name);
        let (ran, reference, df) = (expected("ran"), expected("statistic"), expected("df"));
        // clm does not converge for a few families (code -1, with a
        // gradient of 3.9 where it stops, or an error): the reference is
        // then MASS::polr, whose optimiser leaves the log likelihood about
        // 1e-6 short.
        let by_polr = expected("by_polr");
        let mut answers = Families::new("a result", EXACT);
        let mut statistic = Families::new("statistic", FITTED);
        let mut second = Families::new("statistic (polr, where clm fails)", Tol::new(1e-6, 1e-5));
        let mut freedom = Families::new("df", EXACT);
        let mut p = Families::new("p", FITTED);
        for (i, (family, y)) in values(case).iter().enumerate() {
            let fit = design.rank_test(y);
            answers.holds(
                family,
                ran[i] > 0.5 && fit.note.is_empty(),
                format!("note '{}', R ran: {}", fit.note, ran[i] > 0.5),
            );
            if ran[i] < 0.5 || !fit.note.is_empty() {
                continue;
            }
            freedom.close(family, fit.df, df[i]);
            if by_polr[i] > 0.5 {
                second.close(family, fit.statistic, reference[i]);
            } else {
                statistic.close(family, fit.statistic, reference[i]);
                p.close(family, fit.p_value, expected("p_value")[i]);
            }
        }
        let mut all = vec![answers, statistic, freedom, p];
        if second.checked > 0 {
            all.push(second);
        }
        for families in all {
            families.report(suite, case);
        }
    });

    suite.each("glacier_partial_correlation", |suite, case| {
        let design = design(case);
        let (ran, r, p_value) = (
            case.expected_vec("ran"),
            case.expected_vec("estimate"),
            case.expected_vec("p_value"),
        );
        let mut declines = Families::new("no variation: declined", EXACT);
        let mut coefficient = Families::new("partial r", EXACT);
        let mut p = Families::new("p", EXACT);
        for (i, (family, y)) in values(case).iter().enumerate() {
            let fit = design.linear_model(y);
            if ran[i] < 0.5 {
                declines.holds(
                    family,
                    declined(fit.p_value, fit.note),
                    format!("p = {}, note '{}'", fit.p_value, fit.note),
                );
                continue;
            }
            coefficient.close(family, fit.partial_r(), r[i]);
            p.close(family, fit.p_value, p_value[i]);
        }
        if declines.checked > 0 {
            declines.report(suite, case);
        }
        coefficient.report(suite, case);
        p.report(suite, case);
    });
    suite.finish();
}

/// Every method with reference cases is compared by a test above.
#[test]
fn every_reference_method_is_tested() {
    const TESTED: &[&str] = &[
        "linear_model",
        "partial_correlation",
        "firth_logistic",
        "stratified_wilcoxon",
        "stratified_kruskal_wallis",
        "ordinal_regression",
        "storey",
        "white",
        "bootstrap_ci",
        "bootstrap_ci_paired",
        "glacier_linear_model",
        "glacier_firth_logistic",
        "glacier_stratified_wilcoxon",
        "glacier_ordinal_regression",
        "glacier_partial_correlation",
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
