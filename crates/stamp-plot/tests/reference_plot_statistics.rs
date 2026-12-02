//! The statistics that plots compute for themselves, against Matplotlib,
//! SciPy and NumPy: the box plot's quartiles, whiskers and outliers, the
//! scatter plot's R squared, and the aggregates of custom plots.
//!
//! The expected values are in `tests/reference/values/python_plot.json`,
//! written by `tests/reference/cases_python.py`; the file names the version
//! of every package, and a failure message repeats them with the call.
//! Each statistic is computed on ordinary data, on too few values, on data
//! that break its requirements and on data with extreme outliers.
//!
//! The violin's density estimate and the scatter plot's percentiles are
//! not public, so their comparisons with the same file are tests inside
//! `src/multi_box.rs` and `src/scatter.rs`.

#[path = "../../stamp-core/tests/reference_support/mod.rs"]
mod reference_support;

use reference_support::{Suite, Tol};
use stamp_plot::custom::data::{aggregate, Cell};
use stamp_plot::feature_plots::{box_stats, notch};
use stamp_plot::scatter::{r_squared, Point};
use std::collections::BTreeSet;

const FILE: &str = "python_plot.json";
/// Sums and interpolations of a few values, which differ from NumPy's only
/// in the order of the additions.
const EXACT: Tol = Tol::new(1e-12, 1e-12);

#[test]
fn box_plot_statistics() {
    let mut suite = Suite::load(FILE);
    suite.each("box_stats", |suite, case| {
        let values = case.input_vec("values");
        let ours = box_stats(&values);
        if values.is_empty() {
            // Matplotlib: NaN for every statistic.
            suite.holds(
                case,
                "no values: no box",
                ours.is_none() && case.expected("median").is_nan(),
            );
            return;
        }
        let Some(ours) = ours else {
            suite.holds(case, "STAMP gives no box", false);
            return;
        };
        suite.close(case, "first quartile", ours.q1, case.expected("q1"), EXACT);
        suite.close(case, "median", ours.median, case.expected("median"), EXACT);
        suite.close(case, "third quartile", ours.q3, case.expected("q3"), EXACT);
        suite.close(
            case,
            "lower whisker",
            ours.whisker_low,
            case.expected("whisker_low"),
            EXACT,
        );
        suite.close(
            case,
            "upper whisker",
            ours.whisker_high,
            case.expected("whisker_high"),
            EXACT,
        );
        // The notch of the box, which Matplotlib calls the confidence
        // interval of the median.
        match notch(&values) {
            Some((low, high)) => {
                suite.close(
                    case,
                    "notch, lower end",
                    low,
                    case.expected("notch_low"),
                    EXACT,
                );
                suite.close(
                    case,
                    "notch, upper end",
                    high,
                    case.expected("notch_high"),
                    EXACT,
                );
            }
            None => suite.holds(case, "STAMP gives no notch", false),
        }
        let mut outliers = ours.outliers.clone();
        outliers.sort_by(f64::total_cmp);
        let expected = case.expected_vec("outliers");
        suite.holds(
            case,
            &format!("outliers: STAMP {outliers:?}, Matplotlib {expected:?}"),
            outliers == expected,
        );
    });
    suite.finish();
}

#[test]
fn scatter_plot_r_squared() {
    let mut suite = Suite::load(FILE);
    suite.each("r_squared", |suite, case| {
        let points: Vec<Point> = case
            .input_vec("x")
            .into_iter()
            .zip(case.input_vec("y"))
            .map(|(x, y)| Point {
                feature: String::new(),
                x,
                y,
                x_spread: None,
                y_spread: None,
                tooltip: String::new(),
            })
            .collect();
        let ours = r_squared(&points);
        let expected = case.expected("r_squared");
        if expected.is_nan() {
            // A single point, or no variation in x or in y.
            suite.holds(
                case,
                "SciPy gives no correlation: nor does STAMP",
                ours.is_none(),
            );
        } else {
            suite.close(
                case,
                "R squared",
                ours.unwrap_or(f64::NAN),
                expected,
                Tol::new(1e-11, 1e-12),
            );
        }
    });
    suite.finish();
}

#[test]
fn aggregates_of_custom_plots() {
    let mut suite = Suite::load(FILE);
    suite.each("aggregate", |suite, case| {
        let values: Vec<Cell> = case
            .input_vec("values")
            .into_iter()
            .map(Cell::Num)
            .collect();
        for op in [
            "sum",
            "mean",
            "min",
            "max",
            "median",
            "q1",
            "q3",
            "stdev",
            "stdevp",
            "variance",
            "variancep",
            "stderr",
        ] {
            let ours = match aggregate(op, &values) {
                Ok(Cell::Num(value)) => value,
                Ok(Cell::Null) => f64::NAN,
                other => {
                    suite.holds(case, &format!("{op}: STAMP gives {other:?}"), false);
                    continue;
                }
            };
            if !case.ran() {
                // No values: nothing to summarise (a sum of zero).
                suite.holds(
                    case,
                    &format!("{op} of no values: none ({ours})"),
                    if op == "sum" {
                        ours == 0.0
                    } else {
                        ours.is_nan()
                    },
                );
                continue;
            }
            // One value: NumPy has no sample deviation (NaN), nor has STAMP.
            suite.close(case, op, ours, case.expected(op), EXACT);
        }
    });
    suite.finish();
}

/// Every method with reference cases is compared by a test above or in the
/// source file named.
#[test]
fn every_reference_method_is_tested() {
    const TESTED: &[&str] = &[
        "box_stats",
        "r_squared",
        "aggregate",
        // src/multi_box.rs
        "violin_profile",
        // src/scatter.rs
        "mquantile",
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
