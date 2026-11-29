//! Reads the reference values in `tests/reference/values/*.json.gz` and
//! compares STAMP's results with them.
//!
//! Each file is written by a script in `tests/reference` that runs a trusted
//! implementation (R and its packages first; then SciPy, scikit-bio, and the
//! reference implementation of a method's authors) on data of four kinds,
//! and records the versions used. The tests name the source and its version
//! in every failure message, and fail if a method lacks one of the four
//! kinds of data:
//!
//! * `ordinary`: data that meet the method's expectations;
//! * `too_few`: too few samples for the method;
//! * `violated`: data that break its requirements (ties, zeros, no
//!   variation, skew, separation);
//! * `outlier`: data with extreme outliers.
#![allow(dead_code)]

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The kinds of data every method must be tested on.
pub const CATEGORIES: [&str; 4] = ["ordinary", "too_few", "violated", "outlier"];

/// One call of a trusted function on one data set.
pub struct Case {
    pub id: String,
    pub method: String,
    pub category: String,
    /// The call that produced the expected values, as text.
    pub call: String,
    input: Value,
    expected: Value,
    /// The trusted function's error message, if it would not run.
    pub refused: Option<String>,
    pub warnings: Vec<String>,
}

/// A number as the scripts write it: non-finite values are text.
fn number(value: &Value, what: &str) -> f64 {
    match value {
        Value::Number(n) => n.as_f64().expect("a number"),
        Value::String(s) => match s.as_str() {
            "NaN" | "NA" | "nan" => f64::NAN,
            "Inf" | "inf" => f64::INFINITY,
            "-Inf" | "-inf" => f64::NEG_INFINITY,
            other => panic!("{what}: '{other}' is not a number"),
        },
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Null => f64::NAN,
        other => panic!("{what}: {other} is not a number"),
    }
}

fn numbers(value: &Value, what: &str) -> Vec<f64> {
    match value {
        Value::Array(items) => items.iter().map(|v| number(v, what)).collect(),
        other => vec![number(other, what)],
    }
}

impl Case {
    fn field<'a>(&'a self, part: &'a Value, name: &str) -> &'a Value {
        part.get(name)
            .unwrap_or_else(|| panic!("{}: no value '{name}'", self.id))
    }

    /// True if the trusted function ran.
    pub fn ran(&self) -> bool {
        self.refused.is_none()
    }

    pub fn has(&self, name: &str) -> bool {
        self.expected.get(name).is_some()
    }

    pub fn input(&self, name: &str) -> f64 {
        number(self.field(&self.input, name), &self.id)
    }

    pub fn input_text(&self, name: &str) -> String {
        self.field(&self.input, name)
            .as_str()
            .unwrap_or_else(|| panic!("{}: '{name}' is not text", self.id))
            .to_string()
    }

    pub fn input_vec(&self, name: &str) -> Vec<f64> {
        numbers(self.field(&self.input, name), &self.id)
    }

    /// A list of vectors (groups of samples, rows of a table).
    pub fn input_vecs(&self, name: &str) -> Vec<Vec<f64>> {
        match self.field(&self.input, name) {
            Value::Array(items) => items.iter().map(|v| numbers(v, &self.id)).collect(),
            other => panic!("{}: '{name}' is not a list: {other}", self.id),
        }
    }

    pub fn input_texts(&self, name: &str) -> Vec<String> {
        match self.field(&self.input, name) {
            Value::Array(items) => items
                .iter()
                .map(|v| v.as_str().expect("text").to_string())
                .collect(),
            Value::String(one) => vec![one.clone()],
            other => panic!("{}: '{name}' is not a list of text: {other}", self.id),
        }
    }

    /// A list of lists of text (the samples of each group).
    pub fn input_text_lists(&self, name: &str) -> Vec<Vec<String>> {
        match self.field(&self.input, name) {
            Value::Array(items) => items
                .iter()
                .map(|item| match item {
                    Value::Array(texts) => texts
                        .iter()
                        .map(|v| v.as_str().expect("text").to_string())
                        .collect(),
                    Value::String(one) => vec![one.clone()],
                    other => panic!("{}: '{name}' holds {other}", self.id),
                })
                .collect(),
            other => panic!("{}: '{name}' is not a list: {other}", self.id),
        }
    }

    pub fn expected(&self, name: &str) -> f64 {
        number(self.field(&self.expected, name), &self.id)
    }

    pub fn expected_vec(&self, name: &str) -> Vec<f64> {
        numbers(self.field(&self.expected, name), &self.id)
    }

    pub fn expected_vecs(&self, name: &str) -> Vec<Vec<f64>> {
        match self.field(&self.expected, name) {
            Value::Array(items) => items.iter().map(|v| numbers(v, &self.id)).collect(),
            other => panic!("{}: '{name}' is not a list: {other}", self.id),
        }
    }

    pub fn expected_flag(&self, name: &str) -> bool {
        self.field(&self.expected, name)
            .as_bool()
            .unwrap_or_else(|| panic!("{}: '{name}' is not true or false", self.id))
    }
}

/// How close a result must be to its reference: within `abs`, or within
/// `rel` of the reference's size.
#[derive(Clone, Copy)]
pub struct Tol {
    pub rel: f64,
    pub abs: f64,
}

impl Tol {
    pub const fn rel(rel: f64) -> Tol {
        Tol { rel, abs: 1e-300 }
    }
    pub const fn new(rel: f64, abs: f64) -> Tol {
        Tol { rel, abs }
    }
}

/// The reference cases of one file, and what was found comparing with them.
pub struct Suite {
    /// The trusted sources and their versions: "R 4.5.3, vegan 2.7.5".
    pub source: String,
    pub generated_by: String,
    pub cases: Vec<Case>,
    failures: Vec<String>,
    checked: usize,
    /// The methods a test asked for.
    used: BTreeSet<String>,
}

impl Suite {
    pub fn load(file: &str) -> Suite {
        let path = format!(
            "{}/../../tests/reference/values/{file}",
            env!("CARGO_MANIFEST_DIR")
        );
        // The files are kept compressed.
        let path = format!("{path}.gz");
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut text = String::new();
        std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&bytes[..]), &mut text)
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        let doc: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
        let source = doc["source"]
            .as_object()
            .expect("the versions of the sources")
            .iter()
            .map(|(name, version)| format!("{name} {}", version.as_str().unwrap_or("?")))
            .collect::<Vec<_>>()
            .join(", ");
        assert!(
            source.chars().any(|c| c.is_ascii_digit()),
            "{path} does not give the versions of its sources"
        );
        let cases = doc["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .map(|c| Case {
                id: c["id"].as_str().expect("id").to_string(),
                method: c["method"].as_str().expect("method").to_string(),
                category: c["category"].as_str().expect("category").to_string(),
                call: c["call"].as_str().unwrap_or("").to_string(),
                input: c["input"].clone(),
                expected: c.get("expected").cloned().unwrap_or(Value::Null),
                refused: c.get("refused").and_then(Value::as_str).map(str::to_string),
                warnings: c
                    .get("warnings")
                    .and_then(Value::as_array)
                    .map(|w| {
                        w.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect();
        Suite {
            source,
            generated_by: doc["generated_by"].as_str().unwrap_or("").to_string(),
            cases,
            failures: Vec::new(),
            checked: 0,
            used: BTreeSet::new(),
        }
    }

    /// Runs `check` on every case of a method. The cases are taken out
    /// while it runs, so `check` can record what it finds.
    pub fn each(&mut self, method: &str, mut check: impl FnMut(&mut Suite, &Case)) {
        self.used.insert(method.to_string());
        let cases = std::mem::take(&mut self.cases);
        let mut found = 0;
        for case in cases.iter().filter(|c| c.method == method) {
            found += 1;
            check(self, case);
        }
        self.cases = cases;
        assert!(found > 0, "no reference cases for '{method}'");
    }

    fn fail(&mut self, case: &Case, message: String) {
        self.failures.push(format!(
            "{} [{}]: {message}\n      reference: {}",
            case.id, case.category, case.call
        ));
    }

    /// `actual` must be the reference value `expected` to within `tol`;
    /// both undefined (NaN) also agree.
    pub fn close(&mut self, case: &Case, what: &str, actual: f64, expected: f64, tol: Tol) {
        self.checked += 1;
        let agree = if expected.is_nan() || actual.is_nan() {
            expected.is_nan() && actual.is_nan()
        } else if expected.is_infinite() || actual.is_infinite() {
            expected == actual
        } else {
            (actual - expected).abs() <= tol.abs.max(tol.rel * expected.abs())
        };
        if !agree {
            self.fail(
                case,
                format!("{what}: STAMP {actual:e}, reference {expected:e}"),
            );
        }
    }

    pub fn close_all(
        &mut self,
        case: &Case,
        what: &str,
        actual: &[f64],
        expected: &[f64],
        tol: Tol,
    ) {
        if actual.len() != expected.len() {
            self.checked += 1;
            self.fail(
                case,
                format!(
                    "{what}: STAMP gives {} values, the reference {}",
                    actual.len(),
                    expected.len()
                ),
            );
            return;
        }
        for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
            self.close(case, &format!("{what}[{i}]"), *a, *e, tol);
        }
    }

    /// A p-value estimated from `replicates` random draws must lie within
    /// five standard errors of the exact one (and within 2/replicates, for
    /// exact values at or near 0 and 1).
    pub fn close_estimate(
        &mut self,
        case: &Case,
        what: &str,
        actual: f64,
        exact: f64,
        replicates: usize,
    ) {
        self.checked += 1;
        let n = replicates as f64;
        let margin = 5.0 * (exact * (1.0 - exact) / n).sqrt() + 2.0 / n;
        if actual.is_nan() || (actual - exact).abs() > margin {
            self.fail(
                case,
                format!("{what}: STAMP {actual} from {replicates} replicates, exact {exact} (allowed {margin:.2e})"),
            );
        }
    }

    /// Something that must hold, said in words.
    pub fn holds(&mut self, case: &Case, what: &str, holds: bool) {
        self.checked += 1;
        if !holds {
            self.fail(case, what.to_string());
        }
    }

    /// Fails with every disagreement found, and if a method tested lacks one
    /// of the four kinds of data.
    pub fn finish(mut self) {
        let mut kinds: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for case in &self.cases {
            // Grids of a mathematical function and whole data sets are not
            // of one of the four kinds.
            if self.used.contains(&case.method)
                && case.category != "function"
                && case.category != "dataset"
            {
                kinds
                    .entry(&case.method)
                    .or_default()
                    .insert(&case.category);
            }
        }
        for (method, found) in kinds {
            for wanted in CATEGORIES {
                if !found.contains(wanted) {
                    self.failures.push(format!(
                        "{method}: no reference case of the kind '{wanted}'"
                    ));
                }
            }
        }
        assert!(self.checked > 0, "nothing was compared");
        assert!(
            self.failures.is_empty(),
            "{} of {} comparisons with {} ({}) failed:\n  {}",
            self.failures.len(),
            self.checked,
            self.source,
            self.generated_by,
            self.failures.join("\n  ")
        );
    }

    /// The methods with reference cases that no test has asked for.
    pub fn unused(&self) -> Vec<String> {
        let all: BTreeSet<&str> = self.cases.iter().map(|c| c.method.as_str()).collect();
        all.into_iter()
            .filter(|m| !self.used.contains(*m))
            .map(str::to_string)
            .collect()
    }
}
