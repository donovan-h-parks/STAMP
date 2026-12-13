//! End-to-end tests: run the `stamp-cli` binary on the example data and
//! compare its output with the Python reference tables.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use serde::Deserialize;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A file as text, decompressed if it is gzip-compressed (as the reference
/// tables and test data in `tests/` are).
fn read_text(path: PathBuf) -> String {
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    String::from_utf8(stamp_core::text::decompress(&bytes).unwrap().into_owned()).unwrap()
}

fn stamp(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_stamp-cli"))
        .args(args)
        .current_dir(repo())
        .output()
        .expect("stamp-cli runs")
}

fn stdout(args: &[&str]) -> String {
    let output = stamp(args);
    assert!(
        output.status.success(),
        "stamp-cli {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn failure(args: &[&str]) -> String {
    let output = stamp(args);
    assert!(!output.status.success(), "stamp-cli {args:?} should fail");
    assert!(
        output.stdout.is_empty(),
        "nothing is written to stdout on failure"
    );
    String::from_utf8(output.stderr).unwrap()
}

struct Table {
    headings: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Table {
    fn parse(text: &str) -> Table {
        let mut lines = text.split('\n').filter(|l| !l.is_empty());
        let headings = lines
            .next()
            .unwrap()
            .split('\t')
            .map(str::to_string)
            .collect();
        let rows = lines
            .map(|l| l.split('\t').map(str::to_string).collect())
            .collect();
        Table { headings, rows }
    }

    fn column(&self, name: &str) -> usize {
        self.headings
            .iter()
            .position(|h| h == name)
            .unwrap_or_else(|| panic!("no column {name}"))
    }

    fn column_ending(&self, suffix: &str) -> usize {
        self.headings
            .iter()
            .position(|h| h.ends_with(suffix))
            .unwrap()
    }

    fn by_key(&self, key_columns: usize) -> HashMap<Vec<String>, &Vec<String>> {
        self.rows
            .iter()
            .map(|r| (r[..key_columns].to_vec(), r))
            .collect()
    }
}

#[derive(Deserialize)]
struct Manifest {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    file: String,
    mode: String,
    key_columns: usize,
    stochastic: bool,
    profile: Option<String>,
    metadata: Option<String>,
    group_field: Option<String>,
    sample1: Option<String>,
    sample2: Option<String>,
    group1: Option<String>,
    group2: Option<String>,
    groups: Option<Vec<String>>,
    parent_level: Option<String>,
    profile_level: Option<String>,
    unclassified: Option<String>,
    test: Option<String>,
    test_type: Option<String>,
    ci_method: Option<String>,
    coverage: Option<f64>,
}

/// Command-line spelling of the names used in the reference manifest.
fn option_value(name: &str) -> &'static str {
    match name {
        "Chi-square test" => "chi-square",
        "Chi-square test (w/ Yates')" => "chi-square-yates",
        "Difference between proportions" => "diff-between-prop",
        "Fisher's exact test" => "fisher",
        "G-test" => "g-test",
        "G-test (w/ Yates')" => "g-test-yates",
        "G-test (w/ Yates') + Fisher's" => "g-test-fisher",
        "Hypergeometric" => "hypergeometric",
        "DP: Asymptotic" => "dp-asymptotic",
        "DP: Asymptotic-CC" => "dp-asymptotic-cc",
        "DP: Newcombe-Wilson" => "dp-newcombe-wilson",
        "OR: Haldane adjustment" => "odds-ratio",
        "RP: Asymptotic" => "ratio-proportions",
        "t-test (equal variance)" => "t-test",
        "Welch's t-test" => "welch",
        "ANOVA" => "anova",
        "Kruskal-Wallis H test" | "Kruskal-Wallis H-test" => "kruskal-wallis",
        "One-sided" => "one-sided",
        "Two-sided" => "two-sided",
        "Retain unclassified reads" => "retain",
        "Remove unclassified reads" => "remove",
        "Use only for calculating frequency profiles" => "proportions-only",
        other => panic!("no command-line value for {other}"),
    }
}

fn close(context: &str, expected: &str, actual: &str) {
    let (e, a): (f64, f64) = (expected.parse().unwrap(), actual.parse().unwrap());
    let ok = if e.is_nan() || a.is_nan() {
        e.is_nan() && a.is_nan()
    } else if e.is_infinite() || a.is_infinite() {
        e == a
    } else {
        (e - a).abs() <= 1e-7 + 1e-6 * e.abs()
    };
    assert!(ok, "{context}: expected {expected}, got {actual}");
}

/// Every deterministic reference case, run through the command line.
#[test]
fn analyses_reproduce_the_python_reference_tables() {
    let manifest: Manifest =
        serde_json::from_str(&read_text(repo().join("tests/golden/manifest.json.gz"))).unwrap();
    let mut checked = 0;
    for case in manifest.cases.iter().filter(|c| !c.stochastic) {
        let mut args: Vec<String> = Vec::new();
        let mut arg = |name: &str, value: &str| {
            args.push(name.to_string());
            args.push(value.to_string());
        };
        match case.mode.as_str() {
            "two_samples" => {
                args.push("two-samples".to_string());
                let mut arg = |name: &str, value: &str| {
                    args.push(name.to_string());
                    args.push(value.to_string());
                };
                arg("--sample1", case.sample1.as_deref().unwrap());
                arg("--sample2", case.sample2.as_deref().unwrap());
                arg("--ci", option_value(case.ci_method.as_deref().unwrap()));
                arg("--type", option_value(case.test_type.as_deref().unwrap()));
                arg("--coverage", &case.coverage.unwrap().to_string());
            }
            "two_groups" => {
                arg("--metadata", case.metadata.as_deref().unwrap());
                arg("--field", case.group_field.as_deref().unwrap());
                arg("--group1", case.group1.as_deref().unwrap());
                if case.group2.as_deref() != Some("<All other samples>") {
                    arg("--group2", case.group2.as_deref().unwrap());
                }
                arg("--type", option_value(case.test_type.as_deref().unwrap()));
                arg("--coverage", &case.coverage.unwrap().to_string());
                args.insert(0, "two-groups".to_string());
            }
            "multiple_groups" => {
                arg("--metadata", case.metadata.as_deref().unwrap());
                arg("--field", case.group_field.as_deref().unwrap());
                for group in case.groups.as_ref().unwrap() {
                    arg("--group", group);
                }
                args.insert(0, "multi-groups".to_string());
            }
            _ => continue,
        }
        let mut arg = |name: &str, value: &str| {
            args.push(name.to_string());
            args.push(value.to_string());
        };
        // The case whose reference table has features STAMP v2 counted twice
        // (bug 38 in docs/design/CHANGES_FROM_PYTHON.md) is run on v2's own counts,
        // taken from the reference table (see `golden_stats.rs`).
        let reference_counts;
        let profile = if case.id == "s_cowrumen_function_chi2" {
            let text = read_text(repo().join("tests/golden").join(&case.file));
            let mut spf = String::new();
            for line in text.lines() {
                let cells: Vec<&str> = line.split('\t').collect();
                spf.push_str(&cells[..6].join("\t"));
                spf.push('\n');
            }
            reference_counts = std::env::temp_dir()
                .join(format!("stamp-cli-v2-counts-{}.spf", std::process::id()));
            fs::write(&reference_counts, spf).unwrap();
            reference_counts.to_str().unwrap()
        } else {
            case.profile.as_deref().unwrap()
        };
        arg("--profile", profile);
        arg("--profile-level", case.profile_level.as_deref().unwrap());
        if case.parent_level.as_deref() != Some("Entire sample") {
            arg("--parent-level", case.parent_level.as_deref().unwrap());
        }
        arg(
            "--unclassified",
            option_value(case.unclassified.as_deref().unwrap()),
        );
        arg("--test", option_value(case.test.as_deref().unwrap()));

        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        // STAMP v2 reported an infinite p-value when a one-sided result was
        // requested from a test that has none; the command line refuses.
        let two_sided_only = [
            "Chi-square test",
            "Chi-square test (w/ Yates')",
            "G-test",
            "G-test (w/ Yates')",
        ];
        if case.test_type.as_deref() == Some("One-sided")
            && two_sided_only.contains(&case.test.as_deref().unwrap())
        {
            assert!(
                failure(&args).contains("no one-sided p-value"),
                "{}",
                case.id
            );
            continue;
        }
        let mut actual = Table::parse(&stdout(&args));
        let expected = Table::parse(&read_text(repo().join("tests/golden").join(&case.file)));
        // The multiple-group table ends with the Brown-Forsythe p-values,
        // which STAMP v2 did not have.
        if case.mode == "multiple_groups" {
            assert_eq!(
                actual.headings.pop().as_deref(),
                Some(stamp_core::stats::table::SPREAD_HEADING),
                "{}",
                case.id
            );
        }

        // The command line writes STAMP's own columns; the reference tables
        // have extra correction and effect-size columns after them.
        let own_columns = actual.headings.len();
        // The effect size of several groups goes with the test, and its
        // column is named for the measure. v2 gave eta-squared whatever
        // the test, headed "Effect size"; ANOVA and Welch's ANOVA still
        // give it, and the other tests their own measure (see
        // docs/design/CHANGES_FROM_PYTHON.md). The core's golden_stats.rs checks
        // how those values relate to v2's.
        let measure =
            (case.mode == "multiple_groups").then(|| match case.test.as_deref().unwrap() {
                "Kruskal-Wallis H-test" => "Eta-squared (H)",
                "ANOVA" | "Welch's ANOVA" => "Eta-squared",
                other => panic!("{}: no effect size is known for {other}", case.id),
            });
        let own_measure = measure.filter(|m| *m != "Eta-squared");
        let effect_size = if case.mode == "two_groups" {
            "Difference between means"
        } else {
            measure.unwrap_or("Effect size")
        };
        // STAMP v2's "rel. freq. (%)" is "proportion (%)".
        let v2_headings: Vec<String> = expected.headings[..own_columns]
            .iter()
            .map(|h| match h.as_str() {
                "Effect size" if measure.is_some() => effect_size.to_string(),
                h => h.replace("rel. freq. (%)", "proportion (%)"),
            })
            .collect();
        assert_eq!(actual.headings[..], v2_headings[..], "{}", case.id);
        assert_eq!(actual.rows.len(), expected.rows.len(), "{}", case.id);

        let mut columns = vec![actual.column("p-values"), actual.column(effect_size)];
        // v2's "DP: Asymptotic-CC" limits had a bug, fixed here; the core's
        // golden_stats.rs checks the corrected limits against v2's. White's
        // test uses that interval for sparse features too.
        // v2's Newcombe-Wilson limits were approximate (found by scanning);
        // they are exact now, and golden_stats.rs compares them with v2's
        // at a tolerance suited to the approximation.
        let fixed_cc = matches!(
            case.ci_method.as_deref(),
            Some("DP: Asymptotic-CC" | "DP: Newcombe-Wilson")
        );
        if case.mode != "multiple_groups" && !fixed_cc {
            columns.push(actual.column_ending("% lower CI"));
            columns.push(actual.column_ending("% upper CI"));
        }
        let note = actual.column("Note");
        // Two v2 bugs in the chi-square tests and in Yates' correction are
        // fixed (a feature that is the whole of one sample; a correction
        // that moved counts past their expected values). The core's
        // golden_stats.rs checks how those p-values relate to v2's.
        let fixed_chi_square = matches!(
            case.test.as_deref(),
            Some(
                "Chi-square test"
                    | "Chi-square test (w/ Yates')"
                    | "G-test (w/ Yates')"
                    | "G-test (w/ Yates') + Fisher's"
            )
        );

        let expected_rows = expected.by_key(case.key_columns);
        for row in &actual.rows {
            let reference = expected_rows[&row[..case.key_columns]];
            if reference[note] == "float division by zero" {
                continue; // a documented fix; see docs/design/CHANGES_FROM_PYTHON.md
            }
            // v2 refused Kruskal-Wallis H tests with groups of fewer than
            // five samples (p = 1); the port computes them as R does. The
            // core's golden_stats.rs checks those p-values.
            let small_kruskal = reference[note]
                == "degenerate case: at least one group contains less than 5 samples";
            if small_kruskal {
                // Computed now; a feature with the same value everywhere
                // still has no test (R gives NaN).
                assert!(
                    ["", "Invalid input data for Kruskal-Wallis H test."]
                        .contains(&row[note].as_str()),
                    "{}: {}",
                    case.id,
                    row[note]
                );
            } else if !fixed_chi_square {
                // v2 named the test "Kruskal-Wallis H-test".
                let expected = reference[note].replace("H-test", "H test");
                assert_eq!(row[note], expected, "{}", case.id);
            }
            let white_fisher =
                reference[note] == "heuristic: statistics calculated with Fisher's test";
            for &column in &columns {
                let context = format!(
                    "{} {:?} {}",
                    case.id,
                    &row[..case.key_columns],
                    actual.headings[column]
                );
                if (small_kruskal || fixed_chi_square) && column == columns[0] {
                    continue;
                }
                if own_measure.is_some() && column == columns[1] {
                    // Not v2's eta-squared: between 0 and 1, or undefined.
                    let value: f64 = row[column].parse().unwrap();
                    assert!(value.is_nan() || (0.0..=1.0).contains(&value), "{context}");
                    continue;
                }
                if white_fisher && actual.headings[column].contains("% ") {
                    continue; // the fixed "DP: Asymptotic-CC" interval, as above
                }
                let mut reference = reference[column].clone();
                if case.test.as_deref() == Some("Hypergeometric") && column == columns[0] {
                    // v2 doubled the one-sided p-value without capping it at
                    // one; the port caps it (see docs/design/CHANGES_FROM_PYTHON.md).
                    let p: f64 = reference.parse().unwrap();
                    reference = p.min(1.0).to_string();
                }
                if case.mode == "two_samples" && actual.headings[column].contains("% ") {
                    // v2 let the limits of a difference between proportions
                    // run past -100% and 100%; they stop there now.
                    let limit: f64 = reference.parse().unwrap();
                    if case
                        .ci_method
                        .as_deref()
                        .is_some_and(|m| m.starts_with("DP:"))
                    {
                        reference = limit.clamp(-100.0, 100.0).to_string();
                    }
                }
                if case.mode == "multiple_groups" && column == columns[1] && reference == "-1.0" {
                    // v2 wrote -1 for an undefined eta-squared; the port
                    // writes nan (see docs/design/CHANGES_FROM_PYTHON.md).
                    reference = "nan".to_string();
                }
                close(&context, &reference, &row[column]);
            }
        }
        checked += 1;
    }
    assert!(checked >= 80, "only {checked} cases were run");
}

const ENTEROTYPES: [&str; 6] = [
    "--profile",
    "examples/EnterotypesArumugam/Enterotypes.profile.spf",
    "--metadata",
    "examples/EnterotypesArumugam/Enterotypes.metadata.tsv",
    "--field",
    "Enterotype",
];

fn with<'a>(command: &'a str, base: &[&'a str], extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![command];
    args.extend_from_slice(base);
    args.extend_from_slice(extra);
    args
}

#[test]
fn info_describes_profile_and_metadata() {
    let out = stdout(&with("info", &ENTEROTYPES[..4], &[]));
    assert!(out.contains("Hierarchical levels: Phyla, Genera"));
    assert!(out.contains("Samples (39):"));
    assert!(out.contains("Enterotype: Enterotype 1 (8), Enterotype 2 (6), Enterotype 3 (18)"));
}

#[test]
fn samples_are_chosen_by_their_metadata() {
    let info = stdout(&with(
        "info",
        &ENTEROTYPES[..4],
        &["--where", "Nationality=japanese"],
    ));
    assert!(
        info.contains("Sample filter: Nationality = japanese (13 of 39 samples kept)"),
        "{info}"
    );
    assert!(
        info.contains("Enterotype: Enterotype 1 (6), Enterotype 3 (3), Infant (4)"),
        "{info}"
    );
    assert!(info.contains("Nationality: japanese (13)"), "{info}");

    // The filter gives the same results as leaving out every other sample
    // by name.
    let metadata =
        fs::read_to_string(repo().join("examples/EnterotypesArumugam/Enterotypes.metadata.tsv"))
            .unwrap();
    let others: Vec<String> = metadata
        .lines()
        .skip(1)
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            (!matches!(cells[2], "japanese" | "french")).then(|| cells[0].to_string())
        })
        .collect();
    let mut excluded = with("multi-groups", &ENTEROTYPES, &[]);
    for sample in &others {
        excluded.extend(["--exclude-sample", sample.as_str()]);
    }
    let output = stamp(&with(
        "multi-groups",
        &ENTEROTYPES,
        &[
            "--where",
            "Nationality=japanese",
            "--where",
            "Nationality = french",
        ],
    ));
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(
            "Sample filter (Nationality is one of japanese, french): kept 21 of 39 samples."
        ),
        "{stderr}"
    );
    let filtered = String::from_utf8(output.stdout).unwrap();
    // Leaving the samples out by name keeps their groups, empty; the filter
    // drops groups it empties, so compare the tables, not the group lists.
    assert_eq!(filtered, stdout(&excluded));

    // --where-not leaves samples out; different fields must all match.
    let table = |extra: &[&str]| Table::parse(&stdout(&with("multi-groups", &ENTEROTYPES, extra)));
    let not = table(&[
        "--where-not",
        "Enterotype=Infant",
        "--where",
        "Nationality=japanese",
    ]);
    let only = table(&[
        "--where",
        "Enterotype=Enterotype 1",
        "--where",
        "Enterotype=Enterotype 3",
        "--where",
        "Nationality=japanese",
    ]);
    assert_eq!(not.rows, only.rows);

    // The two-group and correlation commands take the same options.
    let two = stdout(&with(
        "two-groups",
        &ENTEROTYPES,
        &[
            "--group1",
            "Enterotype 1",
            "--group2",
            "Enterotype 3",
            "--where",
            "Nationality=japanese",
        ],
    ));
    assert!(Table::parse(&two).rows.len() > 5);

    // Mistakes are reported.
    let misspelled = failure(&with(
        "multi-groups",
        &ENTEROTYPES,
        &["--where", "Nationality=japan"],
    ));
    assert!(
        misspelled.contains("No sample has the value 'japan' in the metadata field 'Nationality'"),
        "{misspelled}"
    );
    assert!(failure(&with(
        "multi-groups",
        &ENTEROTYPES,
        &["--where", "Natonality=japanese"]
    ))
    .contains("Unknown metadata field 'Natonality'"));
    assert!(failure(&with(
        "multi-groups",
        &ENTEROTYPES,
        &[
            "--where",
            "Nationality=japanese",
            "--where-not",
            "Nationality=japanese"
        ]
    ))
    .contains("the sample filter leaves no samples"));
    assert!(failure(&with(
        "multi-groups",
        &ENTEROTYPES,
        &["--where", "Nationality"]
    ))
    .contains("FIELD=VALUE"));
    assert!(failure(&[
        "info",
        "--profile",
        ENTEROTYPES[1],
        "--where",
        "Nationality=japanese"
    ])
    .contains("need a metadata file"));
}

#[test]
fn unclassified_categories_are_used_only_for_frequencies_by_default() {
    let run = |extra: &[&str]| {
        let mut args = vec!["--group1", "Enterotype 1", "--group2", "Enterotype 3"];
        args.extend_from_slice(extra);
        stdout(&with("two-groups", &ENTEROTYPES, &args))
    };
    let default = run(&[]);
    assert_eq!(default, run(&["--unclassified", "proportions-only"]));
    // "Unclassified" is a row only when retained; the other genera have
    // the same proportions either way, and so the same p-values.
    let default = Table::parse(&default);
    let retained = Table::parse(&run(&["--unclassified", "retain"]));
    assert_eq!(retained.rows.len(), 248);
    assert!(default.rows.len() < retained.rows.len());
    let genus = default.column("Genera");
    let p_value = default.column("p-values");
    assert!(default.rows.iter().all(|r| r[genus] != "Unclassified"));
    assert!(retained.rows.iter().any(|r| r[genus] == "Unclassified"));
    for row in &default.rows {
        let same = retained
            .rows
            .iter()
            .find(|r| r[genus] == row[genus])
            .unwrap();
        assert_eq!(row[p_value], same[p_value], "{}", row[genus]);
    }
}

#[test]
fn every_analysis_follows_the_treatment_of_unclassified_features() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-unclassified-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let groups = ["--group1", "Enterotype 1", "--group2", "Enterotype 3"];
    // The table of features, and the PERMANOVA line of the PCoA plot.
    let run = |treatment: &str| {
        let mut extra = groups.to_vec();
        extra.extend(["--unclassified", treatment]);
        let table = Table::parse(&stdout(&with("two-groups", &ENTEROTYPES, &extra)));
        extra.extend(["--plot-type", "ordination"]);
        let svg = svg_plot("two-groups", &ENTEROTYPES, &extra, &directory, treatment);
        let start = svg
            .find("PERMANOVA: pseudo-F = ")
            .expect("the PCoA has its test");
        let permanova = svg[start..].split('<').next().unwrap().to_string();
        (table, permanova)
    };
    let (retain, retain_test) = run("retain");
    let (remove, remove_test) = run("remove");
    let (proportions, proportions_test) = run("proportions-only");
    let (pool, pool_test) = run("pool");
    let _ = fs::remove_dir_all(&directory);

    // Features: the unclassified genera are rows when retained, one row
    // when pooled, and no row otherwise.
    let genus = retain.column("Genera");
    let unclassified = |t: &Table| {
        t.rows
            .iter()
            .filter(|r| r[genus].to_lowercase().contains("unclassified"))
            .count()
    };
    let per_phylum = unclassified(&retain);
    assert!(per_phylum >= 1);
    assert_eq!(unclassified(&pool), 1);
    assert!(pool.rows.iter().any(|r| r[genus] == "Unclassified"));
    assert_eq!(pool.rows.len(), retain.rows.len() - per_phylum + 1);
    assert_eq!(unclassified(&remove), 0);
    assert_eq!(unclassified(&proportions), 0);
    assert_eq!(remove.rows.len(), proportions.rows.len());
    // Removing them changes the proportions of the others; setting them
    // aside does not.
    let mean = retain.column_ending("Enterotype 1: mean proportion (%)");
    let bacteroides = |t: &Table| -> f64 {
        let row = t.rows.iter().find(|r| r[genus] == "Bacteroides").unwrap();
        row[mean].parse().unwrap()
    };
    assert_eq!(bacteroides(&proportions), bacteroides(&retain));
    assert_eq!(bacteroides(&pool), bacteroides(&retain));
    assert!(bacteroides(&remove) > bacteroides(&retain));

    // The community tests are of the same profiles, so they differ with
    // the treatment as well.
    assert_ne!(remove_test, proportions_test);
    assert_ne!(pool_test, proportions_test);
    assert_ne!(pool_test, remove_test);
    assert!(retain_test.starts_with("PERMANOVA: pseudo-F = "));

    // The earlier name of proportions-only is not accepted.
    let mut old = groups.to_vec();
    old.extend(["--unclassified", "frequency-only"]);
    assert!(failure(&with("two-groups", &ENTEROTYPES, &old)).contains("invalid value"));
}

#[test]
fn filters_and_corrections_reduce_the_table() {
    let base = with(
        "two-groups",
        &ENTEROTYPES,
        &[
            "--group1",
            "Enterotype 1",
            "--group2",
            "Enterotype 3",
            "--unclassified",
            "retain",
        ],
    );
    let all = Table::parse(&stdout(&base));
    assert_eq!(all.rows.len(), 248);

    let corrected = Table::parse(&stdout(&with(
        base[0],
        &base[1..],
        &["--correction", "bonferroni"],
    )));
    let (p, q) = (
        corrected.column("p-values"),
        corrected.column("p-values (corrected)"),
    );
    for row in &corrected.rows {
        let (p, q): (f64, f64) = (row[p].parse().unwrap(), row[q].parse().unwrap());
        assert!((q - (p * 248.0).min(1.0)).abs() < 1e-12);
    }

    let filtered = Table::parse(&stdout(&with(
        base[0],
        &base[1..],
        &[
            "--correction",
            "benjamini-hochberg",
            "--significance",
            "0.05",
            "--effect-size-filter",
            "diff-between-prop=1",
            "--sequence-filter",
            "maximum=100",
        ],
    )));
    assert!(
        !filtered.rows.is_empty() && filtered.rows.len() < 20,
        "{}",
        filtered.rows.len()
    );
    let (q, effect) = (
        filtered.column("p-values (corrected)"),
        filtered.column("Difference between means"),
    );
    for row in &filtered.rows {
        assert!(row[q].parse::<f64>().unwrap() <= 0.05);
        assert!(row[effect].parse::<f64>().unwrap().abs() >= 1.0);
    }
}

#[test]
fn excluding_samples_and_default_second_group() {
    let out = Table::parse(&stdout(&with(
        "two-groups",
        &ENTEROTYPES,
        &[
            "--group1",
            "Infant",
            "--exclude-sample",
            "AM-AD-1",
            "--profile-level",
            "Phyla",
        ],
    )));
    assert!(out
        .headings
        .contains(&"<All other samples>: mean proportion (%)".to_string()));
    assert!(!out.headings.contains(&"AM-AD-1".to_string()));
    assert!(out.headings.contains(&"AM-AD-2".to_string()));
}

#[test]
fn groups_that_cannot_be_compared_are_refused() {
    // A group compared with itself.
    let error = failure(&with(
        "two-groups",
        &ENTEROTYPES,
        &["--group1", "Infant", "--group2", "Infant"],
    ));
    assert!(error.contains("cannot be compared with itself"), "{error}");
    // A named group whose only sample is excluded: it used to be tested,
    // and every feature came out with p = 1.
    let error = failure(&with(
        "multi-groups",
        &ENTEROTYPES,
        &[
            "--group",
            "Enterotype 1",
            "--group",
            "Enterotype 2",
            "--group",
            "Enterotype 3 - twin",
            "--exclude-sample",
            "AM-F10-T1",
        ],
    ));
    assert!(
        error.contains("'Enterotype 3 - twin' has no samples"),
        "{error}"
    );
    let error = failure(&with(
        "two-groups",
        &ENTEROTYPES,
        &[
            "--group1",
            "Enterotype 3 - twin",
            "--exclude-sample",
            "AM-F10-T1",
        ],
    ));
    assert!(error.contains("at least one sample"), "{error}");
}

#[test]
fn the_multi_group_seed_reaches_the_community_tests() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-seed-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let pcoa = |seed: &str| {
        let svg = svg_plot(
            "multi-groups",
            &ENTEROTYPES,
            &["--plot-type", "ordination", "--seed", seed],
            &directory,
            &format!("pcoa{seed}"),
        );
        let start = svg
            .find("PERMANOVA")
            .expect("the community tests are reported");
        svg[start..start + 400].to_string()
    };
    let first = pcoa("1");
    assert_eq!(first, pcoa("1"));
    // A seed whose PERMDISP p-value (0.004) differs from seed 1's (0.005)
    // where the plot shows it; seed 7 gives 0.005 too.
    assert_ne!(first, pcoa("3"));
    fs::remove_dir_all(&directory).ok();
}

#[cfg(target_os = "linux")]
#[test]
fn a_failed_write_to_standard_output_is_an_error() {
    let full = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_stamp-cli"))
        .args(with("two-groups", &ENTEROTYPES, &["--group1", "Infant"]))
        .current_dir(repo())
        .stdout(full)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("cannot write to standard output"), "{error}");
}

#[test]
fn resampling_is_reproducible_for_a_seed() {
    let args = |seed: &'static str| {
        with(
            "two-groups",
            &ENTEROTYPES,
            &[
                "--group1",
                "Enterotype 1",
                "--group2",
                "Enterotype 2",
                "--profile-level",
                "Phyla",
                "--test",
                "white",
                "--replicates",
                "200",
                "--seed",
                seed,
            ],
        )
    };
    let first = stdout(&args("11"));
    assert_eq!(first, stdout(&args("11")));
    assert_ne!(first, stdout(&args("12")));
}

#[test]
fn post_hoc_lists_every_pair() {
    let out = Table::parse(&stdout(&with(
        "post-hoc",
        &ENTEROTYPES,
        &[
            "--group",
            "Enterotype 1",
            "--group",
            "Enterotype 2",
            "--group",
            "Enterotype 3",
            "--feature",
            "Bacteroides",
            "--feature",
            "Prevotella",
            "--test",
            "scheffe",
        ],
    )));
    assert_eq!(out.rows.len(), 6);
    assert_eq!(
        out.rows[0][..2],
        ["Bacteroides", "Enterotype 1 : Enterotype 2"]
    );
    assert!(out.rows[0][2].parse::<f64>().unwrap() < 0.001);
}

#[test]
fn convert_and_output_file() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-test-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let target = directory.join("picrust.spf");
    let out = stdout(&[
        "convert",
        "biom",
        "tests/data/BIOM-test/predicted_metagenomes.L3.biom.gz",
        "--output",
        target.to_str().unwrap(),
    ]);
    assert!(
        out.is_empty(),
        "nothing goes to stdout when --output is given"
    );

    let converted = fs::read_to_string(&target).unwrap();
    let expected =
        read_text(repo().join("tests/data/BIOM-test/predicted_metagenomes.L3.ground_truth.spf.gz"));
    assert_eq!(converted.lines().next(), expected.lines().next());
    assert_eq!(converted.lines().count(), expected.lines().count());

    // The converted file is directly usable.
    let table = Table::parse(&stdout(&[
        "two-samples",
        "--profile",
        target.to_str().unwrap(),
        "--sample1",
        "staggered",
        "--sample2",
        "even",
    ]));
    assert_eq!(table.rows.len(), expected.lines().count() - 1);
    fs::remove_dir_all(&directory).unwrap();

    let cog = stdout(&[
        "convert",
        "cog",
        "tests/data/Assign_COGs_Example.tsv.gz",
        "--assign-to-each-code",
    ]);
    assert_eq!(cog.lines().count(), 5);
    assert!(cog.contains("\tCOG0059: anything - #1\t"));
    // An IMG/M function table is also read as it is.
    let table = stdout(&[
        "info",
        "--profile",
        "examples/MouseGut-IMG-M/MouseGut.COG.profile.tsv",
    ]);
    assert!(table.contains("COGs"), "{table}");
}

#[test]
fn convert_singlem_and_sandpiper_profiles() {
    let data = "crates/stamp-core/tests/data/singlem";
    let runs = ["SRR28772463", "ERR4084076"];
    let files: Vec<String> = runs.iter().map(|r| format!("{data}/{r}.json")).collect();
    let mut args = vec!["convert", "sandpiper"];
    args.extend(files.iter().map(String::as_str));
    let sandpiper = stdout(&args);
    let header = "Domain\tPhylum\tClass\tOrder\tFamily\tGenus\tSpecies\tSRR28772463\tERR4084076";
    assert_eq!(sandpiper.lines().next().unwrap(), header);
    assert!(sandpiper
        .contains("\tunclassified f__Oscillospiraceae\tunclassified f__Oscillospiraceae\t"));

    let singlem_file = format!("{data}/singlem_condensed.tsv");
    let singlem = stdout(&["convert", "singlem", &singlem_file]);
    assert_eq!(singlem.lines().next().unwrap(), header);
    assert_eq!(singlem.lines().count(), sandpiper.lines().count());

    // The converted profile can be analysed at once.
    let directory = std::env::temp_dir().join(format!("stamp-cli-singlem-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let target = directory.join("sandpiper.spf");
    let mut args = vec!["convert", "sandpiper", "--output", target.to_str().unwrap()];
    args.extend(files.iter().map(String::as_str));
    stdout(&args);
    let table = Table::parse(&stdout(&[
        "two-samples",
        "--profile",
        target.to_str().unwrap(),
        "--sample1",
        "SRR28772463",
        "--sample2",
        "ERR4084076",
        "--profile-level",
        "Phylum",
    ]));
    assert!(table.rows.len() > 5);
    fs::remove_dir_all(&directory).unwrap();

    assert!(
        failure(&["convert", "singlem", "tests/data/heatmap.spf.gz"])
            .contains("does not appear to be a SingleM condensed profile")
    );
    assert!(
        failure(&["convert", "sandpiper", "tests/data/heatmap.spf.gz"])
            .contains("does not appear to be a Sandpiper condensed profile")
    );
}

#[test]
fn singlem_and_sandpiper_profiles_are_read_without_converting() {
    let data = "crates/stamp-core/tests/data/singlem";
    // The condensed profile split into one file per sample, in a directory
    // with Sandpiper files and a file of another kind.
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-singlem-dir-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let text = fs::read_to_string(repo().join(data).join("singlem_condensed.tsv")).unwrap();
    let header = text.lines().next().unwrap();
    for sample in ["SRR28772463", "ERR4084076"] {
        let mut file = format!("{header}\n");
        for line in text
            .lines()
            .filter(|l| l.starts_with(&format!("{sample}\t")))
        {
            file.push_str(line);
            file.push('\n');
        }
        fs::write(directory.join(format!("{sample}.profile.tsv")), file).unwrap();
    }
    fs::write(directory.join("notes.txt"), "trimmed reads\n").unwrap();
    let dir = directory.to_str().unwrap();

    // `convert` takes the directory and keeps the files of its format.
    let converted = stdout(&["convert", "singlem", dir]);
    let whole = stdout(&[
        "convert",
        "singlem",
        &format!("{data}/singlem_condensed.tsv"),
    ]);
    assert_eq!(converted.lines().count(), whole.lines().count());
    // With progress shown, the note about the file skipped is on a line of
    // its own, not written over the progress, and only the conversion's
    // progress is drawn (not also the reading of the directory within it).
    let output = Command::new(env!("CARGO_BIN_EXE_stamp-cli"))
        .args(["convert", "singlem", dir])
        .current_dir(repo())
        .env("STAMP_FORCE_PROGRESS", "1")
        .output()
        .expect("stamp-cli runs");
    assert!(output.status.success());
    let err = String::from_utf8(output.stderr).unwrap();
    let note = err
        .split(['\n', '\r'])
        .find(|l| l.contains("note: skipped"))
        .unwrap_or_else(|| panic!("{err:?}"));
    assert!(note.starts_with("\x1b[2Knote: skipped"), "{note:?}");
    assert!(err.contains("Converting..."), "{err:?}");
    assert!(!err.contains("Reading "), "{err:?}");
    assert!(failure(&["convert", "sandpiper", dir]).contains("holds no Sandpiper profiles"));

    // Analyses read the directory, or a SingleM file, as a profile.
    let samples = ["--sample1", "SRR28772463", "--sample2", "ERR4084076"];
    let level = ["--profile-level", "Phylum"];
    let mut args = vec!["two-samples", "--profile", dir];
    args.extend(samples);
    args.extend(level);
    let from_directory = stdout(&args);
    let file = format!("{data}/singlem_condensed.tsv");
    let mut args = vec!["two-samples", "--profile", &file];
    args.extend(samples);
    args.extend(level);
    // The same results, but for the last digit: the rows come in another
    // order, so coverages are added up in another order.
    let (a, b) = (Table::parse(&from_directory), Table::parse(&stdout(&args)));
    assert_eq!(a.headings, b.headings);
    assert_eq!(a.rows.len(), b.rows.len());
    for (x, y) in a.rows.iter().flatten().zip(b.rows.iter().flatten()) {
        match (x.parse::<f64>(), y.parse::<f64>()) {
            (Ok(x), Ok(y)) => assert!((x - y).abs() <= 1e-9 * x.abs().max(1.0), "{x} {y}"),
            _ => assert_eq!(x, y),
        }
    }

    // A Sandpiper file beside the SingleM ones: the kind must be chosen.
    fs::copy(
        repo().join(data).join("SRR28771658.json"),
        directory.join("SRR28771658.json"),
    )
    .unwrap();
    let error = failure(&["info", "--profile", dir]);
    assert!(
        error.contains("holds profiles of several kinds (2 SingleM, 1 Sandpiper)"),
        "{error}"
    );
    let info = stdout(&["info", "--profile", dir, "--profile-format", "singlem"]);
    assert!(info.contains("Samples (2)"), "{info}");
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn problems_are_reported_clearly() {
    assert!(failure(&[
        "two-samples",
        "--profile",
        "missing.spf",
        "--sample1",
        "a",
        "--sample2",
        "b"
    ])
    .contains("cannot read missing.spf"));
    assert!(failure(&[
        "two-samples",
        "--profile",
        "tests/data/FinegoldAutism/Autism.spf.gz",
        "--sample1",
        "a",
        "--sample2",
        "b"
    ])
    .contains("Data does not form a strict hierarchy"));
    assert!(
        failure(&with("two-groups", &ENTEROTYPES, &["--group1", "Nope"]))
            .contains("Groups of 'Enterotype': Enterotype 1, Enterotype 2")
    );
    assert!(failure(&with(
        "two-groups",
        &ENTEROTYPES[..4],
        &["--field", "Nope", "--group1", "x"]
    ))
    .contains("Fields in the metadata file: Enterotype, Nationality"));
    let iron = [
        "--profile",
        "examples/IronMineEdwards/EdwardsIronMine.spf.gz",
        "--sample1",
        "Red",
        "--sample2",
        "Black",
    ];
    assert!(failure(&with(
        "two-samples",
        &iron,
        &["--test", "g-test", "--type", "one-sided"]
    ))
    .contains("no one-sided p-value"));
    assert!(failure(&with("two-samples", &iron, &["--coverage", "95"])).contains("between 0 and 1"));
    assert!(failure(&with(
        "two-samples",
        &iron,
        &["--sequence-filter", "biggest=3"]
    ))
    .contains("unknown filter 'biggest'"));
    assert!(failure(&with(
        "two-samples",
        &iron,
        &["--effect-size-filter", "odds-ratio"]
    ))
    .contains("NAME=VALUE"));
    assert!(
        failure(&with("two-samples", &iron, &["--profile-level", "Genus"]))
            .contains("Unknown hierarchical level 'Genus'")
    );
}

/// A figure is never larger than `--plot-width` and `--plot-height`: a
/// plot that cannot be drawn in the size asked is replaced by a message
/// naming the least size it needs, which is also printed as a warning;
/// given that size, the plot is drawn, exactly that wide.
#[test]
fn a_plot_too_large_for_its_size_says_what_it_needs() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-fit-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let iron = [
        "--profile",
        "examples/IronMineEdwards/EdwardsIronMine.spf.gz",
        "--sample1",
        "Black",
        "--sample2",
        "Red",
        "--profile-level",
        "Classification",
        "--correction",
        "bonferroni",
        "--significance",
        "0.05",
    ];
    let path = directory.join("narrow.svg");
    let plot = |width: &str| {
        let output = stamp(&with(
            "two-samples",
            &iron,
            &["--plot", path.to_str().unwrap(), "--plot-width", width],
        ));
        assert!(output.status.success());
        (
            fs::read_to_string(&path).unwrap(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    };
    let (svg, warnings) = plot("2");
    assert!(svg.contains(">The plot does not fit in the figure size set.</text>"));
    let needs = "It needs a width of at least ";
    let warning = warnings
        .lines()
        .find(|line| line.starts_with("warning: the plot is empty: "))
        .unwrap_or_else(|| panic!("no warning in {warnings}"));
    assert!(
        warning.contains(&format!(
            "The plot does not fit in the figure size set. {needs}"
        )),
        "{warning}"
    );
    let width = warning
        .split_once(needs)
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .unwrap();
    let inches: f64 = width.parse().unwrap();
    assert!(inches > 2.0 && inches < 7.0, "{warning}");
    assert!(svg.contains(&format!(">{needs}{width} in.</text>")));

    // At that width the plot is drawn, and the figure is that wide.
    let (svg, warnings) = plot(width);
    assert!(!warnings.contains("the plot is empty"), "{warnings}");
    assert!(svg.contains(">95% confidence intervals</text>"));
    let points = inches * 72.0;
    assert!(
        svg.contains(&format!("width=\"{points}pt\"")),
        "{}",
        &svg[..svg.len().min(300)]
    );
    // A twentieth of an inch less is too little.
    let (_, warnings) = plot(&format!("{:.2}", inches - 0.05));
    assert!(warnings.contains(needs), "{warnings}");
    fs::remove_dir_all(&directory).ok();
}

#[test]
fn plots_are_written_in_each_format() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-plots-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let iron = [
        "--profile",
        "examples/IronMineEdwards/EdwardsIronMine.spf.gz",
        "--sample1",
        "Black",
        "--sample2",
        "Red",
        "--profile-level",
        "Classification",
        "--correction",
        "bonferroni",
        "--significance",
        "0.05",
    ];

    let svg_path = directory.join("iron.svg");
    let table = Table::parse(&stdout(&with(
        "two-samples",
        &iron,
        &["--plot", svg_path.to_str().unwrap()],
    )));
    let svg = fs::read_to_string(&svg_path).unwrap();
    // One label per row of the filtered table, plus the titles.
    assert_eq!(table.rows.len(), 8);
    for row in &table.rows {
        assert!(
            svg.contains(&format!(">{}</text>", row[0])),
            "{} is not in the plot",
            row[0]
        );
    }
    assert!(svg.contains(">95% confidence intervals</text>"));
    // Bonferroni: corrected p-values.
    assert!(svg.contains(">Corrected p-value</text>"));
    assert!(svg.contains(">Difference in proportions (%)</text>"));
    // 7 inches wide; 8 rows of 0.2 inches, the titles and the axis, and
    // the margin of a tenth of an inch that every plot leaves all round.
    assert!(svg.contains("width=\"504pt\" height=\"163.806pt\""));

    let png_path = directory.join("iron.png");
    stdout(&with(
        "two-samples",
        &iron,
        &["--plot", png_path.to_str().unwrap(), "--plot-dpi", "100"],
    ));
    let png = fs::read(&png_path).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let dimension = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    assert_eq!((dimension(16), dimension(20)), (700, 228));

    let pdf_path = directory.join("groups.pdf");
    stdout(&with(
        "two-groups",
        &ENTEROTYPES,
        &[
            "--group1",
            "Enterotype 1",
            "--group2",
            "Enterotype 3",
            "--profile-level",
            "Phyla",
            "--plot",
            pdf_path.to_str().unwrap(),
            "--plot-legend",
            "lower-center",
            "--plot-sort-by",
            "effect-sizes",
        ],
    ));
    assert!(fs::read(&pdf_path).unwrap().starts_with(b"%PDF-"));

    let bad = directory.join("plot.eps");
    assert!(failure(&with(
        "two-samples",
        &iron,
        &["--plot", bad.to_str().unwrap()]
    ))
    .contains("use a .png, .svg or .pdf extension"));
    fs::remove_dir_all(&directory).unwrap();
}

/// Render one plot as SVG and return its text.
fn svg_plot(
    command: &str,
    base: &[&str],
    extra: &[&str],
    directory: &std::path::Path,
    name: &str,
) -> String {
    let path = directory.join(format!("{name}.svg"));
    let mut args = with(command, base, extra);
    // The table goes to a file too, so that the test also runs on Windows.
    let table = directory.join(format!("{name}.tsv"));
    args.extend_from_slice(&[
        "--plot",
        path.to_str().unwrap(),
        "--output",
        table.to_str().unwrap(),
    ]);
    stdout(&args);
    fs::read_to_string(&path).unwrap()
}

#[test]
fn every_plot_type_can_be_drawn() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-plot-types-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let has = |svg: &str, label: &str| svg.contains(&format!(">{label}</text>"));

    let iron = [
        "--profile",
        "examples/IronMineEdwards/EdwardsIronMine.spf.gz",
        "--sample1",
        "Black",
        "--sample2",
        "Red",
        "--profile-level",
        "Classification",
        "--correction",
        "benjamini-hochberg",
    ];
    for (kind, label) in [
        ("bar", "Proportions (%)"),
        ("profile-bar", "Proportions (%)"),
        ("scatter", "Black (%)"),
        ("sequence-histogram", "Sequences"),
        // Benjamini-Hochberg: q-values.
        ("p-value-histogram", "q-value"),
        ("multiple-comparison", "# significant features"),
    ] {
        let svg = svg_plot(
            "two-samples",
            &iron,
            &["--plot-type", kind],
            &directory,
            kind,
        );
        assert!(has(&svg, label), "two-samples {kind}: no {label:?}");
    }

    let two = [
        "--group1",
        "Enterotype 1",
        "--group2",
        "Enterotype 3",
        "--significance",
        "0.05",
    ];
    let groups: Vec<&str> = ENTEROTYPES.iter().chain(&two).copied().collect();
    for (kind, label) in [
        ("bar", "Proportions (%)"),
        ("box", "Enterotype 3"),
        ("scatter", "Enterotype 1 (%)"),
        ("heatmap", "Enterotype 3"),
    ] {
        let svg = svg_plot(
            "two-groups",
            &groups,
            &["--plot-type", kind],
            &directory,
            &format!("g-{kind}"),
        );
        assert!(has(&svg, label), "two-groups {kind}: no {label:?}");
    }
    // The bar plot names the samples, or with --bar-labels the groups.
    let bar = |extra: &[&str], name: &str| {
        let options: Vec<&str> = ["--plot-type", "bar"]
            .iter()
            .chain(extra)
            .copied()
            .collect();
        svg_plot("two-groups", &groups, &options, &directory, name)
    };
    assert!(!has(&bar(&[], "g-bar-samples"), "Enterotype 1"));
    assert!(has(
        &bar(
            &["--bar-labels", "groups", "--bar-width", "90"],
            "g-bar-groups"
        ),
        "Enterotype 1"
    ));
    let heatmap = svg_plot(
        "two-groups",
        &groups,
        &["--plot-type", "heatmap", "--heatmap-labels", "groups"],
        &directory,
        "g-heatmap-groups",
    );
    assert!(has(&heatmap, "Enterotype 1"));
    // A PCoA of Euclidean distances, which is what the PCA plot showed.
    let euclidean = svg_plot(
        "two-groups",
        &groups,
        &["--plot-type", "ordination", "--distance", "euclidean"],
        &directory,
        "g-euclidean",
    );
    assert!(euclidean.contains(">PCo1 (") && euclidean.contains(">PCo3 ("));
    assert!(has(&euclidean, "Euclidean distance"));
    let chosen = svg_plot(
        "two-groups",
        &groups,
        &["--plot-type", "box", "--plot-feature", "Prevotella"],
        &directory,
        "g-box-feature",
    );
    assert!(has(&chosen, "Prevotella"));

    let three = [
        "--group",
        "Enterotype 1",
        "--group",
        "Enterotype 2",
        "--group",
        "Enterotype 3",
    ];
    let multi: Vec<&str> = ENTEROTYPES.iter().chain(&three).copied().collect();
    let filtered = [
        "--correction",
        "benjamini-hochberg",
        "--significance",
        "0.05",
    ];
    let heatmap = svg_plot("multi-groups", &multi, &filtered, &directory, "m-heatmap");
    assert!(has(&heatmap, "Bacteroides") && has(&heatmap, "Enterotype 2"));
    for kind in ["ordination", "bar", "box"] {
        let svg = svg_plot(
            "multi-groups",
            &multi,
            &["--plot-type", kind],
            &directory,
            &format!("m-{kind}"),
        );
        assert!(svg.len() > 2000, "multi-groups {kind}");
    }
    let post_hoc = svg_plot(
        "post-hoc",
        &multi,
        &["--feature", "Bacteroides"],
        &directory,
        "post-hoc",
    );
    // p-values are computed; STAMP v2 showed bounds such as "< 0.001".
    assert!(has(&post_hoc, "Enterotype 1 : Enterotype 2") && !has(&post_hoc, "&lt; 0.001"));
    // Tukey-Kramer allows for the number of pairs.
    assert!(has(&post_hoc, "Corrected p-value"));

    // The volcano and composition plots, for groups and for samples.
    let volcano = svg_plot(
        "multi-groups",
        &multi,
        &["--plot-type", "volcano"],
        &directory,
        "m-volcano",
    );
    // No correction was chosen.
    assert!(has(&volcano, "Eta-squared") && has(&volcano, "\u{2212}log10(Uncorrected p-value)"));
    // Grid lines and the names of the most significant features.
    let named = svg_plot(
        "multi-groups",
        &multi,
        &[
            "--plot-type",
            "volcano",
            "--plot-grid",
            "--volcano-label-top",
            "3",
        ],
        &directory,
        "m-volcano-named",
    );
    let texts = |svg: &str| svg.matches("</text>").count();
    assert_eq!(texts(&named), texts(&volcano) + 3, "three names");
    let grid = "#e4e4e4";
    assert!(named.contains(grid) && !volcano.contains(grid));
    let composition = svg_plot(
        "multi-groups",
        &multi,
        &["--plot-type", "composition"],
        &directory,
        "m-composition",
    );
    assert!(has(&composition, "Proportions (%)") && has(&composition, "Other"));

    // Rarefaction curves need counts of sequences; the coal-seam profile
    // has them and the enterotype profile does not.
    let coal = [
        "--profile",
        "examples/CoalSeamGas/coal.spf.gz",
        "--metadata",
        "examples/CoalSeamGas/coal.metadata.tsv",
        "--field",
        "Core vs. Water",
    ];
    let rarefaction = svg_plot(
        "multi-groups",
        &coal,
        &["--plot-type", "rarefaction"],
        &directory,
        "rarefaction",
    );
    assert!(
        rarefaction.contains(">Expected features (") && has(&rarefaction, "Number of sequences")
    );
    let pooled = svg_plot(
        "multi-groups",
        &coal,
        &[
            "--plot-type",
            "rarefaction",
            "--rarefaction-curves",
            "pooled",
        ],
        &directory,
        "rarefaction-pooled",
    );
    assert!(has(&pooled, "Number of sequences") && pooled.len() < rarefaction.len());
    let accumulated = svg_plot(
        "multi-groups",
        &coal,
        &[
            "--plot-type",
            "rarefaction",
            "--rarefaction-curves",
            "accumulated",
        ],
        &directory,
        "rarefaction-accumulated",
    );
    assert!(has(&accumulated, "Number of samples"));
    // The community plots: diversity, ordination by distance, distances.
    let alpha = svg_plot(
        "multi-groups",
        &coal,
        &[
            "--plot-type",
            "alpha-diversity",
            "--alpha-metric",
            "observed",
            "--rarefy",
        ],
        &directory,
        "alpha",
    );
    // The value axis names the measure and the level; the title only says
    // that the samples were rarefied.
    assert!(has(&alpha, "Observed features (Species)"));
    assert!(alpha.contains(">Samples rarefied to "));
    // The samples of each group as violins or swarms of points instead of
    // boxes: for the alpha diversity plot and the box plot of features.
    for plot_type in ["alpha-diversity", "box"] {
        let draw = |style: &str| {
            let args = ["--plot-type", plot_type, "--box-style", style];
            svg_plot("multi-groups", &coal, &args, &directory, style)
        };
        let (boxes, violins, swarm) = (draw("box"), draw("violin"), draw("swarm"));
        assert!(!boxes.contains("<circle"), "{plot_type}");
        assert!(swarm.matches("<circle").count() >= 30, "{plot_type}");
        assert!(violins.contains("<path") && violins != boxes, "{plot_type}");
    }
    assert!(failure(&with(
        "multi-groups",
        &coal,
        &["--plot-type", "alpha-diversity", "--box-style", "strip"]
    ))
    .contains("invalid value"));
    let pcoa = svg_plot(
        "multi-groups",
        &coal,
        &["--plot-type", "ordination", "--distance", "jaccard"],
        &directory,
        "pcoa",
    );
    assert!(has(&pcoa, "Jaccard distance") && pcoa.contains("PERMANOVA: pseudo-F = "));
    // Sørensen, written `sorensen` on the command line, is named with its
    // letter in the plot.
    let sorensen = svg_plot(
        "multi-groups",
        &coal,
        &["--plot-type", "ordination", "--distance", "sorensen"],
        &directory,
        "pcoa_sorensen",
    );
    assert!(
        has(&sorensen, "Sørensen distance") && sorensen.contains("PERMANOVA: pseudo-F = "),
        "{}",
        &sorensen[..sorensen.len().min(2000)]
    );
    assert_ne!(sorensen, pcoa);
    // Each group within an ellipse, or within its convex hull.
    for outline in ["ellipses", "hulls"] {
        let outlined = svg_plot(
            "multi-groups",
            &coal,
            &[
                "--plot-type",
                "ordination",
                "--distance",
                "jaccard",
                "--group-outline",
                outline,
            ],
            &directory,
            outline,
        );
        assert!(
            outlined.matches("<polygon").count() > pcoa.matches("<polygon").count(),
            "{outline}"
        );
    }
    // With three or more groups, every pair of them is tested too.
    assert!(!pcoa.contains("Pairwise PERMANOVA"));
    let pairwise = svg_plot(
        "multi-groups",
        &[
            "--profile",
            "examples/CoalSeamGas/coal.spf.gz",
            "--metadata",
            "examples/CoalSeamGas/coal.metadata.tsv",
            "--field",
            "Simplified Environment",
        ],
        &["--plot-type", "ordination"],
        &directory,
        "pairwise",
    );
    assert!(pairwise.contains("Pairwise PERMANOVA (Holm-corrected p-values)"));
    // The p-values of a group analysis as a histogram.
    let histogram = svg_plot(
        "multi-groups",
        &coal,
        &[
            "--plot-type",
            "p-value-histogram",
            "--correction",
            "bonferroni",
        ],
        &directory,
        "m-histogram",
    );
    assert!(has(&histogram, "Corrected p-value"));
    let boxes = svg_plot(
        "two-groups",
        &[
            "--profile",
            "examples/CoalSeamGas/coal.spf.gz",
            "--metadata",
            "examples/CoalSeamGas/coal.metadata.tsv",
            "--field",
            "Core vs. Water",
            "--group1",
            "Core",
        ],
        &["--plot-type", "distance-box"],
        &directory,
        "distance-box",
    );
    assert!(has(&boxes, "Core") && has(&boxes, "Between groups"));
    // The samples clustered by the same distances, by Ward linkage.
    let tree = svg_plot(
        "multi-groups",
        &coal,
        &[
            "--plot-type",
            "dendrogram",
            "--dendrogram-linkage",
            "ward",
            "--dendrogram-vertical",
        ],
        &directory,
        "dendrogram",
    );
    assert!(has(&tree, "Ward linkage") && has(&tree, "Bray-Curtis distance"));
    assert!(has(&tree, "573894") && has(&tree, "Produced water"));
    // The same distances between every pair of groups.
    let square = svg_plot(
        "multi-groups",
        &coal,
        &[
            "--plot-type",
            "distance-heatmap",
            "--distance-heatmap-groups",
        ],
        &directory,
        "distance-heatmap",
    );
    assert!(has(&square, "Core") && has(&square, "Produced water"));
    assert!(square.contains("between groups (mean)"));

    let unwritten = directory.join("rarefaction-fractions.svg");
    assert!(failure(&with(
        "multi-groups",
        &multi,
        &[
            "--plot-type",
            "rarefaction",
            "--plot",
            unwritten.to_str().unwrap()
        ]
    ))
    .contains("Rarefaction needs counts"));
    assert!(!unwritten.exists());
    // Curves of each group by number of samples only need to know which
    // features each sample has, so fractional values will do.
    let by_samples = svg_plot(
        "multi-groups",
        &multi,
        &[
            "--plot-type",
            "rarefaction",
            "--rarefaction-curves",
            "accumulated",
        ],
        &directory,
        "rarefaction-by-samples",
    );
    assert!(has(&by_samples, "Number of samples"));
    assert!(by_samples.contains(">Expected features ("), "{by_samples}");

    // Plot types that do not apply are refused, with nothing written.
    let refused = directory.join("refused.svg");
    let message = failure(&with(
        "two-samples",
        &iron,
        &[
            "--plot-type",
            "ordination",
            "--plot",
            refused.to_str().unwrap(),
        ],
    ));
    assert!(
        message.contains("the ordination plot is not available for two samples"),
        "{message}"
    );
    assert!(!refused.exists());
    // The PCA plot is gone: a PCoA of Euclidean distances replaces it.
    let message = failure(&with(
        "two-groups",
        &groups,
        &["--plot-type", "pca", "--plot", refused.to_str().unwrap()],
    ));
    assert!(message.contains("invalid value 'pca'"), "{message}");
    assert!(!refused.exists());
    let message = failure(&with(
        "two-groups",
        &groups,
        &[
            "--plot-type",
            "box",
            "--plot-feature",
            "Nope",
            "--plot",
            refused.to_str().unwrap(),
        ],
    ));
    assert!(message.contains("unknown feature 'Nope'"));
    fs::remove_dir_all(&directory).unwrap();
}

/// A small profile with metadata that pairs the samples of two groups and
/// gives each a number, written to a directory of its own.
fn paired_example(name: &str) -> (PathBuf, String, String) {
    let directory = std::env::temp_dir().join(format!("stamp-cli-{name}-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let profile = directory.join("profile.spf");
    fs::write(
        &profile,
        "Phylum\tGenus\tA1\tA2\tA3\tA4\tB1\tB2\tB3\tB4\n\
         P1\tx\t10\t12\t11\t14\t30\t33\t31\t29\n\
         P1\ty\t50\t48\t52\t47\t50\t49\t51\t50\n\
         P2\tz\t40\t40\t37\t39\t20\t18\t18\t21\n",
    )
    .unwrap();
    let metadata = directory.join("metadata.tsv");
    fs::write(
        &metadata,
        "Id\tGroup\tSubject\tDepth\n\
         A1\tA\ts1\t1.0\nA2\tA\ts2\t2.5\nA3\tA\ts3\t4.0\nA4\tA\ts4\t5.5\n\
         B1\tB\ts4\t6.0\nB2\tB\ts3\t7.5\nB3\tB\ts2\t9.0\nB4\tB\ts9\tdeep\n",
    )
    .unwrap();
    (
        directory,
        profile.to_str().unwrap().to_string(),
        metadata.to_str().unwrap().to_string(),
    )
}

#[test]
fn the_friedman_test_matches_subjects_across_groups() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-friedman-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let profile = directory.join("profile.spf");
    // x rises from A to B to C in every subject; y does not change.
    fs::write(
        &profile,
        "Phylum\tGenus\tA1\tA2\tA3\tA4\tB1\tB2\tB3\tB4\tC1\tC2\tC3\tC4\tC5\n\
         P1\tx\t10\t12\t11\t14\t20\t23\t21\t19\t30\t33\t31\t29\t5\n\
         P1\ty\t50\t48\t52\t47\t50\t49\t51\t50\t50\t48\t52\t47\t50\n\
         P2\tz\t40\t40\t37\t39\t30\t28\t28\t31\t20\t19\t17\t24\t45\n",
    )
    .unwrap();
    let metadata = directory.join("metadata.tsv");
    // C5 is a fifth subject, sampled only once.
    fs::write(
        &metadata,
        "Id\tTime\tSubject\n\
         A1\tA\ts1\nA2\tA\ts2\nA3\tA\ts3\nA4\tA\ts4\n\
         B1\tB\ts4\nB2\tB\ts3\nB3\tB\ts2\nB4\tB\ts1\n\
         C1\tC\ts2\nC2\tC\ts1\nC3\tC\ts4\nC4\tC\ts3\nC5\tC\ts5\n",
    )
    .unwrap();
    let (profile, metadata) = (profile.to_str().unwrap(), metadata.to_str().unwrap());
    let base = [
        "--profile",
        profile,
        "--metadata",
        metadata,
        "--field",
        "Time",
    ];
    let output = stamp(&with(
        "multi-groups",
        &base,
        &["--test", "friedman", "--pair-field", "Subject"],
    ));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains(
        "Matched by Subject: 4 subjects sampled in each of the 3 groups; 1 other sample left out."
    ));
    let table = Table::parse(&String::from_utf8_lossy(&output.stdout));
    // The unmatched sample takes no part.
    assert!(!table.headings.iter().any(|h| h == "C5"));
    // The effect size of the Friedman test is Kendall's W, and is named.
    let w = table.column("Kendall's W");
    assert!(!table.headings.iter().any(|h| h == "Effect size"));
    let values: Vec<f64> = table.rows.iter().map(|r| r[w].parse().unwrap()).collect();
    assert!(values.iter().any(|v| *v > 0.0));
    assert!(values.iter().all(|v| v.is_nan() || (0.0..=1.0).contains(v)));
    let (genus, p) = (table.column("Genus"), table.column("p-values"));
    let value = |feature: &str| -> f64 {
        table.rows.iter().find(|r| r[genus] == feature).unwrap()[p]
            .parse()
            .unwrap()
    };
    // Four subjects ranked the same way in three groups: chi-square = 8 on
    // two degrees of freedom, p = exp(-4).
    assert!(
        (value("x") - (-4.0f64).exp()).abs() < 1e-9,
        "{}",
        value("x")
    );
    assert!(value("y") > 0.3);

    // The post-hoc test of matched groups.
    let post_hoc = stdout(&with(
        "post-hoc",
        &base,
        &[
            "--feature",
            "x",
            "--test",
            "wilcoxon",
            "--pair-field",
            "Subject",
        ],
    ));
    assert!(post_hoc.contains("A : B") && post_hoc.contains("B : C"));

    let fails = |command: &str, extra: &[&str]| failure(&with(command, &base, extra));
    assert!(fails("multi-groups", &["--test", "friedman"]).contains("--pair-field"));
    assert!(fails("multi-groups", &["--pair-field", "Subject"]).contains("Friedman"));
    assert!(fails(
        "multi-groups",
        &["--test", "friedman", "--pair-field", "Time"]
    )
    .contains("fewer than two values"));
    assert!(fails("post-hoc", &["--feature", "x", "--test", "wilcoxon"]).contains("--pair-field"));
    fs::remove_dir_all(&directory).ok();
}

#[test]
fn presence_or_absence_is_tested_between_groups() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-presence-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let profile = directory.join("profile.spf");
    // w is in every sample of A and in none of B; x is in all of them.
    fs::write(
        &profile,
        "Phylum\tGenus\tA1\tA2\tA3\tA4\tB1\tB2\tB3\tB4\n\
         P1\tw\t3\t1\t2\t4\t0\t0\t0\t0\n\
         P1\tx\t10\t12\t11\t14\t30\t33\t31\t29\n\
         P2\tz\t40\t40\t37\t39\t20\t18\t18\t21\n",
    )
    .unwrap();
    let metadata = directory.join("metadata.tsv");
    fs::write(
        &metadata,
        "Id\tGroup\tSubject\n\
         A1\tA\ts1\nA2\tA\ts2\nA3\tA\ts3\nA4\tA\ts4\n\
         B1\tB\ts4\nB2\tB\ts3\nB3\tB\ts2\nB4\tB\ts9\n",
    )
    .unwrap();
    let (profile, metadata) = (profile.to_str().unwrap(), metadata.to_str().unwrap());
    let base = [
        "--profile",
        profile,
        "--metadata",
        metadata,
        "--field",
        "Group",
    ];
    let two = ["--group1", "A", "--group2", "B"];
    let p_of = |command: &str, extra: &[&str], feature: &str| -> f64 {
        let table = Table::parse(&stdout(&with(command, &base, extra)));
        let (genus, p) = (table.column("Genus"), table.column("p-values"));
        table.rows.iter().find(|r| r[genus] == feature).unwrap()[p]
            .parse()
            .unwrap()
    };
    let close = |value: f64, expected: f64| {
        assert!(
            (value - expected).abs() < 1e-9,
            "{value} against {expected}"
        )
    };
    // Fisher's exact test: one table of 70 is as extreme, in each direction.
    let fisher = [&two[..], &["--test", "fisher-presence"]].concat();
    close(p_of("two-groups", &fisher, "w"), 2.0 / 70.0);
    close(p_of("two-groups", &fisher, "x"), 1.0);
    // McNemar's test on the three pairs, all with w in A only.
    let mcnemar = [&two[..], &["--test", "mcnemar", "--pair-field", "Subject"]].concat();
    close(p_of("two-groups", &mcnemar, "w"), 0.25);
    // Chi-square = 8 on one degree of freedom.
    close(
        p_of("multi-groups", &["--test", "chi-square-presence"], "w"),
        0.004677734981047266,
    );
    assert!(failure(&with(
        "two-groups",
        &base,
        &[&fisher[..], &["--transform", "clr"]].concat()
    ))
    .contains("presence or absence"));
    assert!(failure(&with(
        "two-groups",
        &base,
        &[&two[..], &["--test", "mcnemar"]].concat()
    ))
    .contains("--pair-field"));
    fs::remove_dir_all(&directory).ok();
}

#[test]
fn paired_tests_and_the_transform() {
    let (directory, profile, metadata) = paired_example("paired");
    let base = [
        "--profile",
        &profile,
        "--metadata",
        &metadata,
        "--field",
        "Group",
        "--group1",
        "A",
        "--group2",
        "B",
    ];
    let run = |extra: &[&str]| {
        let output = stamp(&with("two-groups", &base, extra));
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        (
            Table::parse(&String::from_utf8_lossy(&output.stdout)),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    };
    let p_of = |table: &Table, feature: &str| -> f64 {
        let (genus, p) = (table.column("Genus"), table.column("p-values"));
        table.rows.iter().find(|r| r[genus] == feature).unwrap()[p]
            .parse()
            .unwrap()
    };

    // Three subjects have a sample in each group; A1 and B4 have no partner.
    let (paired, messages) = run(&["--test", "paired-t", "--pair-field", "Subject"]);
    assert!(
        messages.contains("3 pairs; 2 samples without a partner left out"),
        "{messages}"
    );
    assert!(paired.headings.iter().any(|h| h == "A2"));
    assert!(!paired.headings.iter().any(|h| h == "A1" || h == "B4"));
    let (unpaired, _) = run(&[]);
    assert!(unpaired.headings.iter().any(|h| h == "A1"));
    assert_ne!(p_of(&paired, "x"), p_of(&unpaired, "x"));
    let (wilcoxon, _) = run(&["--test", "wilcoxon", "--pair-field", "Subject"]);
    // Three pairs all one way: the smallest two-sided p-value is 2/8.
    assert!((p_of(&wilcoxon, "x") - 0.25).abs() < 1e-9);

    // The transform changes p-values but not effect sizes.
    let (transformed, _) = run(&["--transform", "clr"]);
    assert_ne!(p_of(&transformed, "y"), p_of(&unpaired, "y"));
    let effect = unpaired.column("Difference between means");
    let genus = unpaired.column("Genus");
    for row in &unpaired.rows {
        let other = transformed
            .rows
            .iter()
            .find(|r| r[genus] == row[genus])
            .unwrap();
        assert_eq!(row[effect], other[effect]);
    }
    let multi = |extra: &[&str]| {
        let base = [
            "--profile",
            &profile,
            "--metadata",
            &metadata,
            "--field",
            "Group",
        ];
        Table::parse(&stdout(&with("multi-groups", &base, extra)))
    };
    assert_ne!(
        p_of(&multi(&["--transform", "clr"]), "y"),
        p_of(&multi(&[]), "y")
    );

    // The box plot of a paired test can join each pair with a line: three
    // pairs, so six more points than without.
    let boxes = |name: &str, extra: &[&str]| {
        let mut args = vec![
            "--test",
            "wilcoxon",
            "--pair-field",
            "Subject",
            "--plot-type",
            "box",
            "--plot-feature",
            "x",
        ];
        args.extend_from_slice(extra);
        svg_plot("two-groups", &base, &args, &directory, name)
    };
    let joined = boxes("pairs", &["--box-pairs"]);
    let plain = boxes("no-pairs", &[]);
    assert_eq!(
        joined.matches("<circle").count(),
        plain.matches("<circle").count() + 6
    );
    assert!(joined.contains("stroke-opacity"));

    // What cannot be done is said plainly.
    let fails = |extra: &[&str]| failure(&with("two-groups", &base, extra));
    assert!(fails(&["--plot", "x.svg", "--plot-type", "box", "--box-pairs"]).contains("paired"));
    assert!(fails(&["--test", "paired-t"]).contains("--pair-field"));
    assert!(fails(&["--pair-field", "Subject"]).contains("paired tests"));
    assert!(fails(&["--test", "white", "--transform", "clr"]).contains("White"));
    assert!(fails(&["--test", "wilcoxon", "--pair-field", "Nothing"]).contains("Nothing"));
    let one_group = [
        "--profile",
        &profile,
        "--metadata",
        &metadata,
        "--field",
        "Group",
        "--group1",
        "A",
        "--test",
        "paired-t",
        "--pair-field",
        "Subject",
    ];
    assert!(failure(&with("two-groups", &one_group, &[])).contains("--group2"));
    fs::remove_dir_all(&directory).ok();
}

#[test]
fn correlation_with_a_numeric_field() {
    let (directory, profile, metadata) = paired_example("correlation");
    let base = [
        "--profile",
        &profile,
        "--metadata",
        &metadata,
        "--field",
        "Depth",
    ];
    let output = stamp(&with("correlation", &base, &[]));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // B4 has no number.
    assert!(String::from_utf8_lossy(&output.stderr).contains("1 of the samples have no number"));
    let table = Table::parse(&String::from_utf8_lossy(&output.stdout));
    assert_eq!(table.rows.len(), 3);
    assert!(!table.headings.iter().any(|h| h == "B4"));
    let (genus, rho, p) = (
        table.column("Genus"),
        table.column("Spearman rank correlation (rho)"),
        table.column("p-values"),
    );
    let value = |feature: &str, column: usize| -> f64 {
        table.rows.iter().find(|r| r[genus] == feature).unwrap()[column]
            .parse()
            .unwrap()
    };
    // x rises with depth and z falls.
    assert!(value("x", rho) > 0.7 && value("z", rho) < -0.7);
    assert!(value("x", p) < 0.05);
    // Ordered by p-value.
    let ps: Vec<f64> = table.rows.iter().map(|r| r[p].parse().unwrap()).collect();
    assert!(ps.windows(2).all(|w| w[0] <= w[1]));

    // The samples have no groups to be the heatmap's columns.
    let grouped = directory.join("grouped.svg");
    assert!(failure(&with(
        "correlation",
        &base,
        &[
            "--plot",
            grouped.to_str().unwrap(),
            "--plot-type",
            "heatmap",
            "--heatmap-columns",
            "groups"
        ],
    ))
    .contains("--heatmap-columns groups needs groups"));

    let pearson = Table::parse(&stdout(&with(
        "correlation",
        &base,
        &["--method", "pearson"],
    )));
    assert!(pearson
        .headings
        .iter()
        .any(|h| h == "Pearson correlation (r)"));
    let filtered = Table::parse(&stdout(&with(
        "correlation",
        &base,
        &["--min-correlation", "0.7", "--correction", "bonferroni"],
    )));
    assert_eq!(filtered.rows.len(), 2);

    // The plots of a correlation.
    let has = |svg: &str, label: &str| svg.contains(&format!(">{label}</text>"));
    let scatter = svg_plot(
        "correlation",
        &base,
        &["--plot-feature", "z", "--group-field", "Group"],
        &directory,
        "scatter",
    );
    assert!(has(&scatter, "z") && has(&scatter, "Depth") && has(&scatter, "A"));
    assert!(scatter.contains("rho = -"));
    let volcano = svg_plot(
        "correlation",
        &base,
        &["--plot-type", "volcano"],
        &directory,
        "volcano",
    );
    assert!(has(&volcano, "Spearman rank correlation (rho)"));
    svg_plot(
        "correlation",
        &base,
        &["--plot-type", "p-value-histogram"],
        &directory,
        "histogram",
    );
    // The diversity of each sample against the field.
    let alpha = svg_plot(
        "correlation",
        &base,
        &[
            "--plot-type",
            "alpha-diversity",
            "--alpha-metric",
            "shannon",
        ],
        &directory,
        "alpha",
    );
    assert!(has(&alpha, "Depth") && alpha.contains("Spearman rho = "));
    // The ordination's Mantel test correlates as the analysis does (it
    // was always Spearman's).
    let ordination = svg_plot(
        "correlation",
        &base,
        &["--method", "pearson", "--plot-type", "ordination"],
        &directory,
        "ordination-pearson",
    );
    assert!(
        ordination.contains("Mantel test against Depth: r = "),
        "Pearson Mantel test"
    );
    assert!(!ordination.contains("rho = "));

    let fails = |base: &[&str], extra: &[&str]| failure(&with("correlation", base, extra));
    assert!(fails(
        &base,
        &["--plot", "x.svg", "--plot-type", "extended-error-bar"]
    )
    .contains("not available"));
    let text_field = [
        "--profile",
        &profile,
        "--metadata",
        &metadata,
        "--field",
        "Subject",
    ];
    assert!(fails(&text_field, &[]).contains("at least three samples"));
    let unknown = [
        "--profile",
        &profile,
        "--metadata",
        &metadata,
        "--field",
        "Nothing",
    ];
    assert!(fails(&unknown, &[]).contains("Fields in the metadata file"));
    fs::remove_dir_all(&directory).ok();
}

#[test]
fn ancom_matches_scikit_bio_and_new_plots_are_drawn() {
    // The table scikit-bio 0.7.4's `ancom` was run on: W was 7, 7, 2, 2, 2,
    // 2, 2, 2 for three groups, with the first two features different, and
    // 7, 1, 1, 1, 1, 1, 1, 0 for the first two groups.
    let rows = [
        [57.0, 45.0, 47.0, 55.0, 43.0, 51.0, 53.0, 29.0],
        [22.0, 32.0, 31.0, 54.0, 56.0, 20.0, 39.0, 52.0],
        [25.0, 51.0, 24.0, 38.0, 52.0, 32.0, 33.0, 31.0],
        [48.0, 30.0, 59.0, 37.0, 39.0, 40.0, 43.0, 42.0],
        [160.0, 59.0, 52.0, 51.0, 48.0, 44.0, 33.0, 59.0],
        [152.0, 28.0, 53.0, 26.0, 54.0, 44.0, 24.0, 21.0],
        [148.0, 21.0, 25.0, 40.0, 58.0, 38.0, 52.0, 56.0],
        [208.0, 45.0, 37.0, 40.0, 30.0, 39.0, 35.0, 29.0],
        [472.0, 4.0, 23.0, 27.0, 58.0, 47.0, 55.0, 28.0],
        [384.0, 6.8, 39.0, 20.0, 44.0, 53.0, 46.0, 26.0],
        [328.0, 6.0, 58.0, 55.0, 27.0, 40.0, 57.0, 53.0],
        [384.0, 9.0, 21.0, 49.0, 38.0, 23.0, 29.0, 41.0],
    ];
    let directory = std::env::temp_dir().join(format!("stamp-cli-ancom-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let samples: Vec<String> = (1..=12).map(|i| format!("S{i:02}")).collect();
    let mut spf = format!("Feature\t{}\n", samples.join("\t"));
    for f in 0..8 {
        let values: Vec<String> = rows.iter().map(|r| r[f].to_string()).collect();
        spf.push_str(&format!("f{f}\t{}\n", values.join("\t")));
    }
    let mut metadata = "Id\tGroup\tDepth\n".to_string();
    for (i, sample) in samples.iter().enumerate() {
        let group = ["A", "B", "C"][i / 4];
        metadata.push_str(&format!(
            "{sample}\t{group}\t{}\n",
            (i * 5 % 12) as f64 + 0.5
        ));
    }
    let (profile, meta) = (
        directory.join("input.spf"),
        directory.join("input-metadata.tsv"),
    );
    fs::write(&profile, spf).unwrap();
    fs::write(&meta, metadata).unwrap();
    let base = [
        "--profile",
        profile.to_str().unwrap(),
        "--metadata",
        meta.to_str().unwrap(),
        "--field",
        "Group",
    ];
    let w_of = |table: &Table| -> Vec<(String, String, String)> {
        let (feature, w, reject) = (
            table.column("Feature"),
            table.column("W"),
            table.column("Reject null hypothesis"),
        );
        let mut rows: Vec<(String, String, String)> = table
            .rows
            .iter()
            .map(|r| (r[feature].clone(), r[w].clone(), r[reject].clone()))
            .collect();
        rows.sort();
        rows
    };
    let output = stamp(&with("ancom", &base, &[]));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("2 of 8 features differ"));
    let table = Table::parse(&String::from_utf8_lossy(&output.stdout));
    let expected: Vec<(String, String, String)> = [7, 7, 2, 2, 2, 2, 2, 2]
        .iter()
        .enumerate()
        .map(|(f, w)| {
            (
                format!("f{f}"),
                w.to_string(),
                if f < 2 { "True" } else { "False" }.to_string(),
            )
        })
        .collect();
    assert_eq!(w_of(&table), expected);
    // Most different first.
    assert_eq!(table.rows[0][table.column("W")], "7");
    assert!(table.headings.iter().any(|h| h == "Eta-squared of CLR"));

    let two = Table::parse(&stdout(&with(
        "ancom",
        &base,
        &["--group", "A", "--group", "B"],
    )));
    let ws: Vec<String> = w_of(&two).into_iter().map(|r| r.1).collect();
    assert_eq!(ws, ["7", "1", "1", "1", "1", "1", "1", "0"]);
    assert!(two.headings.iter().any(|h| h == "Difference in mean CLR"));
    assert!(failure(&with("ancom", &base, &["--alpha", "2"])).contains("--alpha"));
    // The detection threshold: 70% of the other features by default (W of 5
    // or more out of 7); 90% needs W of 7, which f0 and f1 still reach.
    let message = |extra: &[&str]| {
        let output = stamp(&with("ancom", &base, extra));
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    assert!(message(&[]).contains("(W above 0.7 of the other features)"));
    assert!(message(&["--detection", "0.9"]).contains("2 of 8 features differ"));
    assert!(message(&["--detection", "empirical"]).contains("empirical cut-off"));
    assert!(failure(&with("ancom", &base, &["--detection", "0.5"])).contains("--detection"));
    // Only tests of a measured value in independent groups suit a log ratio.
    for test in ["friedman", "chi-square-presence"] {
        assert!(failure(&with("ancom", &base, &["--test", test])).contains("does not apply"));
    }
    assert!(stamp(&with("ancom", &base, &["--test", "welch-anova"]))
        .status
        .success());

    // Plots: the ANCOM plot, NMDS, shared features, rank-abundance curves.
    let has = |svg: &str, label: &str| svg.contains(&format!(">{label}</text>"));
    let ancom_svg = svg_plot("ancom", &base, &[], &directory, "ancom");
    assert!(has(&ancom_svg, "W") && ancom_svg.contains("2 of 8 features differ"));
    let nmds = svg_plot(
        "multi-groups",
        &base,
        &["--plot-type", "ordination", "--ordination", "nmds"],
        &directory,
        "nmds",
    );
    assert!(has(&nmds, "NMDS1") && nmds.contains("Stress = "));
    let venn = svg_plot(
        "multi-groups",
        &base,
        &[
            "--plot-type",
            "shared-features",
            "--shared-style",
            "venn",
            "--min-prevalence",
            "100",
        ],
        &directory,
        "venn",
    );
    assert!(has(&venn, "A (8)"), "{venn}");
    // The numbers of features can be left out: those of the groups, after
    // their names, and those of the combinations.
    let texts = |svg: &str| svg.matches("</text>").count();
    let named = svg_plot(
        "multi-groups",
        &base,
        &[
            "--plot-type",
            "shared-features",
            "--shared-style",
            "venn",
            "--min-prevalence",
            "100",
            "--no-shared-group-counts",
        ],
        &directory,
        "venn-names",
    );
    assert!(has(&named, "A") && !has(&named, "A (8)"), "{named}");
    assert_eq!(texts(&named), texts(&venn));
    let bare = svg_plot(
        "multi-groups",
        &base,
        &[
            "--plot-type",
            "shared-features",
            "--shared-style",
            "venn",
            "--min-prevalence",
            "100",
            "--no-shared-counts",
        ],
        &directory,
        "venn-bare",
    );
    assert!(has(&bare, "A (8)") && texts(&bare) < texts(&venn), "{bare}");
    let upset = svg_plot(
        "two-groups",
        &base,
        &[
            "--group1",
            "A",
            "--group2",
            "B",
            "--plot-type",
            "shared-features",
        ],
        &directory,
        "upset",
    );
    // The axis of the bars is titled with the level of the features: here
    // the heading of the file's one column of names.
    assert!(has(&upset, "Feature") && !has(&upset, "Features"));
    // Grid lines, when asked for, run across the bars.
    let gridded = svg_plot(
        "two-groups",
        &base,
        &[
            "--group1",
            "A",
            "--group2",
            "B",
            "--plot-type",
            "shared-features",
            "--plot-grid",
        ],
        &directory,
        "upset-grid",
    );
    let grid = "#e4e4e4";
    assert!(gridded.contains(grid) && !upset.contains(grid));
    let ranks = svg_plot(
        "multi-groups",
        &base,
        &["--plot-type", "rank-abundance", "--rank-curves", "groups"],
        &directory,
        "ranks",
    );
    assert!(has(&ranks, "Rank") && has(&ranks, "C"));
    // The medians of the groups in place of their means: other curves.
    let medians = svg_plot(
        "multi-groups",
        &base,
        &[
            "--plot-type",
            "rank-abundance",
            "--rank-curves",
            "group-medians",
        ],
        &directory,
        "rank-medians",
    );
    assert!(has(&medians, "Rank") && has(&medians, "C"));
    assert_ne!(medians, ranks);
    // As it starts: ranks as they are, proportions on a log10 scale. Each
    // axis takes a scale of its own.
    assert!(has(&ranks, "Proportions (%) (log10 scale)"), "{ranks}");
    let scaled = svg_plot(
        "multi-groups",
        &base,
        &[
            "--plot-type",
            "rank-abundance",
            "--rank-curves",
            "groups",
            "--rank-x-scale",
            "log2",
            "--rank-y-scale",
            "linear",
        ],
        &directory,
        "ranks-scaled",
    );
    assert!(has(&scaled, "Rank (log2 scale)"), "{scaled}");
    assert!(has(&scaled, "Proportions (%)"), "{scaled}");
    let log_log = svg_plot(
        "multi-groups",
        &base,
        &["--plot-type", "rank-abundance", "--rank-x-scale", "log10"],
        &directory,
        "ranks-log-log",
    );
    assert!(
        has(&log_log, "Rank (log10 scale)") && has(&log_log, "Proportions (%) (log10 scale)"),
        "{log_log}"
    );
    let ancom_groups = svg_plot(
        "two-groups",
        &base,
        &["--group1", "A", "--group2", "C", "--plot-type", "ancom"],
        &directory,
        "ancom-two",
    );
    assert!(has(&ancom_groups, "Difference in mean CLR"));
    let two_samples = [
        "--profile",
        profile.to_str().unwrap(),
        "--sample1",
        "S01",
        "--sample2",
        "S12",
    ];
    let ranks = svg_plot(
        "two-samples",
        &two_samples,
        &["--plot-type", "rank-abundance"],
        &directory,
        "ranks-two",
    );
    assert!(has(&ranks, "S12"));

    // The Mantel test, with correlations.
    let correlation = [
        "--profile",
        profile.to_str().unwrap(),
        "--metadata",
        meta.to_str().unwrap(),
        "--field",
        "Depth",
    ];
    let mantel = svg_plot(
        "correlation",
        &correlation,
        &["--plot-type", "mantel"],
        &directory,
        "mantel",
    );
    assert!(mantel.contains("Mantel test: rho = "), "mantel plot");
    assert!(has(&mantel, "Difference in Depth"));
    let mut args = with("correlation", &correlation, &["--plot-type", "mantel"]);
    let path = directory.join("mantel2.svg");
    args.extend_from_slice(&["--plot", path.to_str().unwrap()]);
    let output = stamp(&args);
    assert!(String::from_utf8_lossy(&output.stderr).contains("Mantel test of Bray-Curtis distance"));
    assert!(failure(&with(
        "multi-groups",
        &base,
        &["--plot", "x.svg", "--plot-type", "mantel"]
    ))
    .contains("not available"));
    fs::remove_dir_all(&directory).ok();
}

#[test]
fn plot_font_sizes_can_be_chosen() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-fonts-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let font = |svg: &str, label: &str| -> String {
        let end = svg.find(&format!(">{label}</text>")).unwrap();
        let start = svg[..end].rfind("font-size=\"").unwrap() + 11;
        svg[start..start + svg[start..].find('"').unwrap()].to_string()
    };
    let base = &ENTEROTYPES;
    let extra = [
        "--plot-type",
        "box",
        "--group",
        "Enterotype 1",
        "--group",
        "Enterotype 2",
    ];
    let plain = svg_plot("multi-groups", base, &extra, &directory, "plain");
    assert_eq!(font(&plain, "Enterotype 1"), "8");
    assert_eq!(font(&plain, "Proportions (%)"), "9");
    let mut sized = extra.to_vec();
    sized.extend_from_slice(&["--tick-font-size", "12", "--axis-label-font-size", "14"]);
    let svg = svg_plot("multi-groups", base, &sized, &directory, "sized");
    assert_eq!(font(&svg, "Enterotype 1"), "12");
    assert_eq!(font(&svg, "Proportions (%)"), "14");
    assert!(plain.contains("font-family=\"Arial, Helvetica, Liberation Sans, sans-serif\""));
    let mut times = extra.to_vec();
    times.extend_from_slice(&["--font", "times-new-roman"]);
    let svg = svg_plot("multi-groups", base, &times, &directory, "times");
    assert!(svg.contains("font-family=\"Times New Roman, Times, Liberation Serif, serif\""));
    let mut bad = with("multi-groups", base, &extra);
    bad.extend_from_slice(&["--plot", "x.svg", "--legend-font-size", "0"]);
    assert!(failure(&bad).contains("font sizes"));
    fs::remove_dir_all(&directory).ok();
}

const COAL: [&str; 8] = [
    "--profile",
    "examples/CoalSeamGas/coal.spf.gz",
    "--metadata",
    "examples/CoalSeamGas/coal.metadata.tsv",
    "--field",
    "Environment",
    "--profile-level",
    "Genus",
];

#[test]
fn group_heatmap_summarises_each_group() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-group-heatmap-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let table_path = directory.join("summary.tsv");
    let svg = svg_plot(
        "multi-groups",
        &COAL,
        &[
            "--unclassified",
            "retain",
            // The heatmap with groups for columns.
            "--plot-type",
            "heatmap",
            "--heatmap-columns",
            "groups",
            "--heatmap-statistic",
            "prevalence",
            "--heatmap-top",
            "12",
            "--heatmap-order-field",
            "Core vs. Water",
            "--heatmap-values",
            "--heatmap-table",
            table_path.to_str().unwrap(),
        ],
        &directory,
        "prevalence",
    );
    for text in [
        ">Core (8)</text>",
        ">Produced water (15)</text>",
        ">Prevalence (% of samples)</text>",
    ] {
        assert!(svg.contains(text), "{text} is not in the plot");
    }
    let summary = Table::parse(&fs::read_to_string(&table_path).unwrap());
    assert_eq!(
        summary.headings,
        [
            "Feature (Prevalence)",
            "Core",
            "Deep cutting",
            "Produced water",
            "Shallow cutting"
        ]
    );
    assert_eq!(summary.rows.len(), 12);
    // Prevalences are percentages of a group's samples: multiples of
    // 100/8 for the eight Core samples.
    for row in &summary.rows {
        let core: f64 = row[1].parse().unwrap();
        let eighths = core / 12.5;
        assert!((eighths - eighths.round()).abs() < 1e-9, "{core}");
        for cell in &row[1..] {
            let value: f64 = cell.parse().unwrap();
            assert!((0.0..=100.0).contains(&value));
        }
    }

    // The sample filter leaves out the produced water; the maximum is at
    // least the mean.
    let filtered = |statistic: &str, name: &str| {
        let path = directory.join(format!("{name}_cells.tsv"));
        svg_plot(
            "multi-groups",
            &COAL,
            &[
                "--where",
                "Core vs. Water=Core",
                "--plot-type",
                "group-heatmap",
                "--heatmap-statistic",
                statistic,
                "--heatmap-top",
                "0",
                "--heatmap-scale",
                "log10",
                "--heatmap-table",
                path.to_str().unwrap(),
            ],
            &directory,
            name,
        );
        Table::parse(&fs::read_to_string(&path).unwrap())
    };
    let (max, mean) = (filtered("max", "max"), filtered("mean", "mean"));
    assert_eq!(max.headings.len(), 4);
    assert!(!max.headings.iter().any(|h| h == "Produced water"));
    assert_eq!(max.rows.len(), mean.rows.len());
    for (a, b) in max.rows.iter().zip(&mean.rows) {
        assert_eq!(a[0], b[0]);
        for (x, y) in a[1..].iter().zip(&b[1..]) {
            assert!(x.parse::<f64>().unwrap() >= y.parse::<f64>().unwrap() - 1e-12);
        }
    }

    // Two groups.
    let svg = svg_plot(
        "two-groups",
        &ENTEROTYPES,
        &[
            "--group1",
            "Enterotype 1",
            "--group2",
            "Enterotype 3",
            "--plot-type",
            "heatmap",
            "--heatmap-columns",
            "groups",
            "--heatmap-statistic",
            "median",
        ],
        &directory,
        "two_groups",
    );
    assert!(svg.contains(">Median proportion (%)</text>"));
    assert!(svg.contains(">Enterotype 1 (8)</text>"));

    // Mistakes are explained.
    let plot = directory.join("bad.svg");
    let base = with(
        "multi-groups",
        &COAL,
        &[
            "--plot",
            plot.to_str().unwrap(),
            "--plot-type",
            "group-heatmap",
        ],
    );
    let mut no_field = base.clone();
    no_field.extend(["--heatmap-column-order", "category"]);
    assert!(failure(&no_field).contains("needs --heatmap-order-field"));
    let mut unknown = base.clone();
    unknown.extend(["--heatmap-order-field", "Nope"]);
    assert!(failure(&unknown).contains("unknown metadata field 'Nope'"));
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn co_occurrence_correlates_features() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-co-occurrence-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let base = [
        "--unclassified",
        "retain",
        "--profile",
        "examples/CoalSeamGas/coal.spf.gz",
        "--profile-level",
        "Genus",
    ];
    let svg = svg_plot(
        "co-occurrence",
        &base,
        &["--top", "12", "--clr", "--feature", "g__Methanobacterium"],
        &directory,
        "matrix",
    );
    assert!(svg.contains(">Spearman rho (centred log-ratios)</text>"));
    assert!(svg.contains(">g__Methanobacterium</text>"));
    let table = Table::parse(&fs::read_to_string(directory.join("matrix.tsv")).unwrap());
    assert_eq!(
        table.headings,
        [
            "Feature 1",
            "Feature 2",
            "rho",
            "p-value",
            "q-value (Benjamini-Hochberg)"
        ]
    );
    // 13 features: 78 pairs, with q-values no smaller than p-values and
    // sorted by q-value.
    assert_eq!(table.rows.len(), 78);
    let q: Vec<f64> = table.rows.iter().map(|r| r[4].parse().unwrap()).collect();
    assert!(q.windows(2).all(|w| w[0] <= w[1]));
    for row in &table.rows {
        let (rho, p, q): (f64, f64, f64) = (
            row[2].parse().unwrap(),
            row[3].parse().unwrap(),
            row[4].parse().unwrap(),
        );
        assert!((-1.0..=1.0).contains(&rho) && q >= p);
    }

    // Pearson on proportions, within one group of samples.
    let mut args = vec!["co-occurrence"];
    args.extend_from_slice(&base);
    args.extend([
        "--metadata",
        "examples/CoalSeamGas/coal.metadata.tsv",
        "--field",
        "Environment",
        "--group",
        "Produced water",
        "--method",
        "pearson",
        "--top",
        "5",
    ]);
    let table = Table::parse(&stdout(&args));
    assert_eq!(table.headings[2], "r");
    assert_eq!(table.rows.len(), 10);

    // The correlations of one feature with every other.
    let svg = svg_plot(
        "co-occurrence",
        &base,
        &["--with", "g__Methanobacterium", "--partners", "8"],
        &directory,
        "partners",
    );
    assert!(svg.contains(">Correlations with g__Methanobacterium</text>"));
    let table = Table::parse(&fs::read_to_string(directory.join("partners.tsv")).unwrap());
    assert!(table.rows.len() > 100);
    assert!(table.rows.iter().all(|r| r[0] == "g__Methanobacterium"));
    let strength: Vec<f64> = table
        .rows
        .iter()
        .map(|r| r[2].parse::<f64>().unwrap().abs())
        .collect();
    assert!(strength.windows(2).all(|w| w[0] >= w[1]));

    // Two features against each other, a point for each sample.
    let svg = svg_plot(
        "co-occurrence",
        &base,
        &[
            "--with",
            "g__Methanobacterium",
            "--against",
            "g__Methanosarcina",
        ],
        &directory,
        "pair",
    );
    assert!(svg.contains(">g__Methanosarcina against g__Methanobacterium</text>"));
    assert!(svg.contains(">g__Methanobacterium (%)</text>"));
    assert!(svg.contains("Spearman rho (proportions) = "));
    let mut alone = vec!["co-occurrence"];
    alone.extend_from_slice(&base);
    alone.extend(["--against", "g__Methanosarcina"]);
    assert!(failure(&alone).contains("--against needs --with"));

    // Mistakes are explained.
    let mut unknown = vec!["co-occurrence"];
    unknown.extend_from_slice(&base);
    unknown.extend(["--feature", "g__Nothing"]);
    assert!(failure(&unknown).contains("Unknown feature 'g__Nothing'"));
    let mut no_metadata = vec!["co-occurrence"];
    no_metadata.extend_from_slice(&base);
    no_metadata.extend(["--where", "Environment=Core"]);
    assert!(failure(&no_metadata).contains("need --metadata"));
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn plots_put_their_groups_in_the_order_asked_for() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-group-order-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let names = ["Core", "Deep cutting", "Produced water", "Shallow cutting"];
    // The groups' names (texts starting with them) by where they are drawn:
    // row by row, then left to right.
    let order = |svg: &str| -> Vec<&str> {
        let number = |tag: &str, attribute: &str| -> f64 {
            let start = tag.find(&format!(" {attribute}=\"")).unwrap() + attribute.len() + 3;
            let end = start + tag[start..].find('"').unwrap();
            tag[start..end].parse().unwrap()
        };
        let mut found: Vec<(i64, f64, &str)> = names
            .into_iter()
            .map(|name| {
                let at = svg.find(&format!(">{name}")).unwrap();
                let tag = &svg[svg[..at].rfind("<text").unwrap()..at];
                (number(tag, "y").round() as i64, number(tag, "x"), name)
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        found.into_iter().map(|(_, _, name)| name).collect()
    };
    // The command line's groups are in the metadata's order, here
    // alphabetical; each plot also has an order that depends on the data.
    for (plot_type, flag, by_data, expected, extra) in [
        (
            "composition",
            "--composition-group-order",
            "dominant-feature",
            ["Core", "Shallow cutting", "Produced water", "Deep cutting"],
            &[][..],
        ),
        (
            "bar",
            "--bar-group-order",
            "median",
            ["Shallow cutting", "Produced water", "Core", "Deep cutting"],
            &["--plot-feature", "g__Thauera", "--bar-labels", "groups"][..],
        ),
        (
            "shared-features",
            "--shared-group-order",
            "most-features",
            ["Deep cutting", "Core", "Produced water", "Shallow cutting"],
            &[][..],
        ),
        (
            "prevalence-abundance",
            "--prevalence-group-order",
            "most-features",
            ["Produced water", "Deep cutting", "Shallow cutting", "Core"],
            &[][..],
        ),
    ] {
        let mut args = vec!["--plot-type", plot_type];
        args.extend_from_slice(extra);
        let svg = svg_plot("multi-groups", &COAL, &args, &directory, plot_type);
        assert_eq!(order(&svg), names, "{plot_type}, as given");
        assert_ne!(expected, names);
        let mut alphabetical = args.clone();
        alphabetical.extend([flag, "alphabetical"]);
        let name = format!("{plot_type}-alphabetical");
        let svg = svg_plot("multi-groups", &COAL, &alphabetical, &directory, &name);
        assert_eq!(order(&svg), names, "{plot_type}, alphabetical");
        args.extend([flag, by_data]);
        let name = format!("{plot_type}-{by_data}");
        let svg = svg_plot("multi-groups", &COAL, &args, &directory, &name);
        assert_eq!(order(&svg), expected, "{plot_type}, {by_data}");
    }
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn box_plots_of_several_features_on_a_logarithmic_axis() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-multi-box-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let has = |svg: &str, label: &str| svg.contains(&format!(">{label}</text>"));
    let features = [
        "--plot-type",
        "box",
        "--plot-feature",
        "g__Methanobacterium",
        "--plot-feature",
        "g__Pseudomonas",
        "--plot-feature",
        "g__Thauera",
    ];
    let mut extra = features.to_vec();
    extra.extend(["--box-log", "--box-points", "--box-counts"]);
    let svg = svg_plot("multi-groups", &COAL, &extra, &directory, "grouped");
    for label in [
        "g__Methanobacterium",
        "g__Thauera",
        "Core (8)",
        "Produced water (15)",
        "0",
        "0.01",
        "1",
    ] {
        assert!(has(&svg, label), "grouped: no {label:?}");
    }
    // A point per sample of each feature: 44 samples, three features.
    assert!(svg.matches("<circle").count() >= 3 * 44);

    // One panel per feature, groups ordered by another field: the three
    // core groups before the produced water.
    extra.extend([
        "--box-layout",
        "panels",
        "--box-order-field",
        "Core vs. Water",
        "--box-horizontal",
    ]);
    let svg = svg_plot("multi-groups", &COAL, &extra, &directory, "panels");
    assert_eq!(svg.matches(">Produced water (15)</text>").count(), 3);
    let at = |label: &str| svg.find(&format!(">{label}</text>")).unwrap();
    assert!(at("Shallow cutting (11)") < at("Produced water (15)"));

    // The most significant features when none is named; two groups too.
    let svg = svg_plot(
        "multi-groups",
        &COAL,
        &[
            "--plot-type",
            "box",
            "--box-top",
            "4",
            "--box-group-order",
            "median",
        ],
        &directory,
        "top",
    );
    assert!(has(&svg, "g__Thauera"));
    let two = svg_plot(
        "two-groups",
        &ENTEROTYPES,
        &[
            "--group1",
            "Enterotype 1",
            "--group2",
            "Enterotype 3",
            "--plot-type",
            "box",
            "--plot-feature",
            "Prevotella",
            "--plot-feature",
            "Bacteroides",
            "--box-log",
        ],
        &directory,
        "two",
    );
    assert!(has(&two, "Prevotella") && has(&two, "Bacteroides") && has(&two, "0.1"));

    // The bar plot of one feature on a logarithmic axis.
    let bar = svg_plot(
        "multi-groups",
        &COAL,
        &[
            "--plot-type",
            "bar",
            "--plot-feature",
            "g__Thauera",
            "--bar-log",
        ],
        &directory,
        "bar",
    );
    assert!(has(&bar, "0.01") && has(&bar, "g__Thauera"));

    let mut args = with("multi-groups", &COAL, &features);
    args.extend(["--plot", "x.svg", "--box-group-order", "field"]);
    assert!(failure(&args).contains("--box-order-field"));
    let mut args = with("multi-groups", &COAL, &features);
    args.extend(["--plot", "x.svg", "--box-order-field", "Nope"]);
    assert!(failure(&args).contains("unknown metadata field 'Nope'"));
    let mut args = with(
        "multi-groups",
        &COAL,
        &[
            "--plot-type",
            "bar",
            "--plot-feature",
            "g__Thauera",
            "--plot-feature",
            "g__Pseudomonas",
        ],
    );
    args.extend(["--plot", "x.svg"]);
    assert!(failure(&args).contains("shows one feature"));
}

#[test]
fn prevalence_against_mean_abundance() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-prevalence-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let table_path = directory.join("prevalence.tsv");
    let svg = svg_plot(
        "multi-groups",
        &COAL,
        &[
            "--unclassified",
            "retain",
            "--plot-type",
            "prevalence-abundance",
            "--highlight",
            "g__Methanobacterium",
            "--prevalence-table",
            table_path.to_str().unwrap(),
        ],
        &directory,
        "panels",
    );
    for text in [
        ">Core (8)</text>",
        ">Produced water (15)</text>",
        ">Prevalence (% of samples)</text>",
        ">Mean proportion (%) (log scale)</text>",
        ">g__Methanobacterium</text>",
    ] {
        assert!(svg.contains(text), "{text} is not in the plot");
    }
    let table = Table::parse(&fs::read_to_string(&table_path).unwrap());
    assert_eq!(
        table.headings,
        [
            "Feature",
            "Group",
            "Samples",
            "Samples where present",
            "Prevalence (%)",
            "Mean abundance (%)",
            "Mean abundance where present (%)"
        ]
    );
    // Four groups and all samples for each of the 631 genera.
    assert_eq!(table.rows.len(), 631 * 5);
    for row in &table.rows {
        let samples: f64 = row[2].parse().unwrap();
        let present: f64 = row[3].parse().unwrap();
        let prevalence: f64 = row[4].parse().unwrap();
        assert!((prevalence - 100.0 * present / samples).abs() < 1e-9);
        if present > 0.0 {
            let all: f64 = row[5].parse().unwrap();
            let where_present: f64 = row[6].parse().unwrap();
            assert!((where_present * present - all * samples).abs() < 1e-6 * samples.max(1.0));
        }
    }
    let water = table
        .rows
        .iter()
        .find(|r| r[0] == "g__Methanobacterium" && r[1] == "Produced water")
        .unwrap();
    assert_eq!(water[2], "15");

    // The other views, the mean where present and the sample filter.
    let svg = svg_plot(
        "multi-groups",
        &COAL,
        &[
            "--where-not",
            "Environment=Core",
            "--plot-type",
            "prevalence-abundance",
            "--prevalence-view",
            "specificity",
            "--prevalence-mean",
            "present",
            "--prevalence-min-abundance",
            "0.1",
        ],
        &directory,
        "specificity",
    );
    assert!(
        svg.contains(">Shared (specificity &lt; 50)</text>")
            || svg.contains(">Shared (specificity < 50)</text>")
    );
    assert!(svg.contains(">Mean proportion where present (%) (log scale)</text>"));
    assert!(svg.contains("0.1%)</text>"));
    let svg = svg_plot(
        "two-groups",
        &COAL,
        &[
            "--group1",
            "Core",
            "--plot-type",
            "prevalence-abundance",
            "--prevalence-view",
            "combined",
            "--prevalence-group",
            "Core",
        ],
        &directory,
        "combined",
    );
    assert!(svg.contains(">Core (8)</text>"));

    let mut args = with(
        "multi-groups",
        &COAL,
        &[
            "--plot-type",
            "prevalence-abundance",
            "--highlight",
            "g__Nothing",
        ],
    );
    args.extend(["--plot", "x.svg"]);
    assert!(failure(&args).contains("unknown feature 'g__Nothing'"));
    let mut args = with(
        "multi-groups",
        &COAL,
        &[
            "--plot-type",
            "prevalence-abundance",
            "--prevalence-group",
            "Ocean",
        ],
    );
    args.extend(["--plot", "x.svg"]);
    assert!(failure(&args).contains("not a group of the analysis"));
}

/// The ordination plot colored by a number, a category or a
/// feature's abundance, and shaped by another field.
#[test]
fn ordinations_are_colored_and_shaped_by_other_fields() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-ordination-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let has = |svg: &str, label: &str| svg.contains(&format!(">{label}</text>"));
    // The coal metadata with a number for every sample but the first.
    let text = fs::read_to_string(repo().join("examples/CoalSeamGas/coal.metadata.tsv")).unwrap();
    let mut metadata = String::new();
    for (i, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let depth = match i {
            0 => "Depth".to_string(),
            1 => "NA".to_string(),
            _ => format!("{}", 100 + 13 * i),
        };
        metadata.push_str(&format!("{line}\t{depth}\n"));
    }
    let metadata_path = directory.join("coal.metadata.tsv");
    fs::write(&metadata_path, metadata).unwrap();
    let coal = [
        "--profile",
        "examples/CoalSeamGas/coal.spf.gz",
        "--metadata",
        metadata_path.to_str().unwrap(),
        "--field",
        "Environment",
        "--profile-level",
        "Phylum",
    ];

    let depth = svg_plot(
        "multi-groups",
        &coal,
        &[
            "--plot-type",
            "ordination",
            "--color-by",
            "field:Depth",
            "--shape-by",
            "Company",
            "--color-map",
            "magma",
        ],
        &directory,
        "pcoa-depth",
    );
    assert!(has(&depth, "Depth") && has(&depth, "No value (1)") && has(&depth, "Company"));

    let pcoa = svg_plot(
        "multi-groups",
        &coal,
        &[
            "--plot-type",
            "ordination",
            "--color-by",
            "feature:p__Proteobacteria",
            "--color-scale",
            "log10",
            "--opacity",
            "0.7",
            "--draw-order",
            "low-on-top",
        ],
        &directory,
        "pcoa-feature",
    );
    assert!(has(&pcoa, "p__Proteobacteria (%)") && has(&pcoa, "log10 scale"));
    assert!(has(
        &pcoa,
        "The tests compare the groups of Environment, not the colors"
    ));
    // The groups keep their shapes, listed under the group field.
    assert!(has(&pcoa, "Environment"));

    let nmds = svg_plot(
        "two-groups",
        &[
            "--profile",
            "examples/CoalSeamGas/coal.spf.gz",
            "--metadata",
            metadata_path.to_str().unwrap(),
            "--field",
            "Core vs. Water",
            "--group1",
            "Core",
        ],
        &[
            "--plot-type",
            "ordination",
            "--ordination",
            "nmds",
            "--color-by",
            "category:Company",
            "--group-sizes",
        ],
        &directory,
        "nmds-company",
    );
    assert!(has(&nmds, "Company") && nmds.contains(">CP ("));

    // Mistakes are reported.
    let refused = directory.join("refused.svg");
    for (extra, message) in [
        (["--color-by", "Depth"], "expected group, field:NAME"),
        (
            ["--color-by", "field:Nothing"],
            "unknown metadata field 'Nothing'",
        ),
        (
            ["--shape-by", "Nothing"],
            "unknown metadata field 'Nothing'",
        ),
        (
            ["--color-by", "feature:Nothing"],
            "unknown feature 'Nothing'",
        ),
        (["--opacity", "2"], "--opacity"),
    ] {
        let mut args = with("multi-groups", &coal, &["--plot-type", "ordination"]);
        args.extend_from_slice(&extra);
        args.extend_from_slice(&["--plot", refused.to_str().unwrap()]);
        let text = failure(&args);
        assert!(text.contains(message), "{text}");
        assert!(!refused.exists());
    }
    fs::remove_dir_all(&directory).ok();
}

/// db-RDA and CCA: the samples related to several metadata fields, with
/// the tests reported on standard error and written above the plot.
#[test]
fn constrained_ordinations_explain_samples_by_metadata() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-constrained-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let has = |svg: &str, label: &str| svg.contains(&format!(">{label}</text>"));
    // The coal metadata with a number for every sample but the first.
    let text = fs::read_to_string(repo().join("examples/CoalSeamGas/coal.metadata.tsv")).unwrap();
    let mut metadata = String::new();
    for (i, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let depth = match i {
            0 => "Depth".to_string(),
            1 => "NA".to_string(),
            _ => format!("{}", 100 + 13 * ((i * 7) % 44)),
        };
        metadata.push_str(&format!("{line}\t{depth}\n"));
    }
    let metadata_path = directory.join("coal.metadata.tsv");
    fs::write(&metadata_path, metadata).unwrap();
    let coal = [
        "--profile",
        "examples/CoalSeamGas/coal.spf.gz",
        "--metadata",
        metadata_path.to_str().unwrap(),
        "--field",
        "Environment",
        "--profile-level",
        "Phylum",
    ];
    for (method, axis) in [("db-rda", "dbRDA1"), ("cca", "CCA1")] {
        let plot = directory.join(format!("{method}.svg"));
        let table = directory.join(format!("{method}.tsv"));
        let args = with(
            "multi-groups",
            &coal,
            &[
                "--plot-type",
                "ordination",
                "--ordination",
                method,
                "--constrain",
                "Depth,Company",
                "--plot",
                plot.to_str().unwrap(),
                "--output",
                table.to_str().unwrap(),
            ],
        );
        let output = stamp(&args);
        assert!(output.status.success());
        let report = String::from_utf8(output.stderr).unwrap();
        for line in [
            "1 sample without a value for every variable left out",
            "Depth + Company explain ",
            "Model: pseudo-F = ",
            "Depth given the others: ",
            "Company given the others: ",
        ] {
            assert!(
                report.contains(line),
                "{method}: missing {line} in {report}"
            );
        }
        let svg = fs::read_to_string(&plot).unwrap();
        assert!(svg.contains(&format!(">{axis} (")), "{method}");
        assert!(has(&svg, "Depth"), "{method}");
    }
    // Without --constrain, the field of the analysis.
    let svg = svg_plot(
        "multi-groups",
        &coal,
        &["--plot-type", "ordination", "--ordination", "db-rda"],
        &directory,
        "db-rda-default",
    );
    assert!(svg.contains(">Environment explain "));
    // A field that is not there is refused.
    let refused = directory.join("refused.svg");
    let message = failure(&with(
        "multi-groups",
        &coal,
        &[
            "--plot-type",
            "ordination",
            "--ordination",
            "cca",
            "--constrain",
            "Nothing",
            "--plot",
            refused.to_str().unwrap(),
        ],
    ));
    assert!(message.contains("no field \"Nothing\""), "{message}");
    fs::remove_dir_all(&directory).ok();
}

/// Progress is drawn on standard error only when it is a terminal (here it
/// is a pipe, as in scripts, logs and tests), never with --quiet, and when
/// forced (for this test) it is drawn over one line and cleared.
#[test]
fn progress_is_shown_only_on_a_terminal() {
    let dir = std::env::temp_dir().join(format!("stamp-progress-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let plot = dir.join("pcoa.svg");
    let table = dir.join("table.tsv");
    let args = [
        "multi-groups",
        "-p",
        "examples/CoalSeamGas/coal.spf.gz",
        "-m",
        "examples/CoalSeamGas/coal.metadata.tsv",
        "-f",
        "Environment",
        "--profile-level",
        "Phylum",
        "--plot",
        plot.to_str().unwrap(),
        "--plot-type",
        "ordination",
        "-o",
        table.to_str().unwrap(),
    ];
    let run = |force: bool, quiet: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_stamp-cli"));
        command.args(args).current_dir(repo());
        if quiet {
            command.arg("--quiet");
        }
        if force {
            command.env("STAMP_FORCE_PROGRESS", "1");
        } else {
            command.env_remove("STAMP_FORCE_PROGRESS");
        }
        let output = command.output().expect("stamp-cli runs");
        assert!(output.status.success());
        (
            String::from_utf8(output.stderr).unwrap(),
            fs::read(&table).unwrap(),
        )
    };
    let (plain, plain_table) = run(false, false);
    assert!(!plain.contains('\r'), "{plain:?}");
    assert!(!plain.contains('\x1b'), "{plain:?}");
    assert!(plain.contains("PERMANOVA: pseudo-F"), "{plain:?}");

    let (forced, forced_table) = run(true, false);
    assert!(forced.contains("\r\x1b[2K"), "{forced:?}");
    assert!(forced.contains("Reading examples/CoalSeamGas/coal.spf.gz..."));
    assert!(forced.contains("Writing the results table"));
    // The report is the same, once the progress is taken out, and so is
    // the table.
    let cleaned: String = forced
        .split('\n')
        .map(|line| line.rsplit("\r\x1b[2K").next().unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(cleaned, plain);
    assert_eq!(forced_table, plain_table);

    let (quiet, _) = run(true, true);
    assert_eq!(quiet, plain);
    let _ = fs::remove_dir_all(&dir);
}

const ENTEROTYPES_LOCATIONS: [&str; 6] = [
    "--profile",
    "examples/EnterotypesArumugam/Enterotypes.profile.spf",
    "--metadata",
    "examples/EnterotypesArumugam/Enterotypes.metadata.locations.tsv",
    "--field",
    "Enterotype",
];

#[test]
fn samples_are_drawn_on_a_map() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-map-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let svg = svg_plot(
        "multi-groups",
        &ENTEROTYPES_LOCATIONS,
        &[
            "--plot-type",
            "map",
            "--color-by",
            "feature:Bacteroides",
            "--color-scale",
            "log10",
        ],
        &directory,
        "world",
    );
    assert!(svg.contains(">39 samples at 7 sites (within 2°)</text>"));
    assert!(svg.contains(">Bacteroides (%), mean at site</text>"));
    assert!(svg.contains(">Samples</text>"));
    // The land, filled.
    assert!(svg.matches("<path d=").count() > 100);

    let svg = svg_plot(
        "two-groups",
        &ENTEROTYPES_LOCATIONS,
        &[
            "--group1",
            "Enterotype 1",
            "--plot-type",
            "map",
            "--map-extent",
            "europe",
            "--map-projection",
            "robinson",
            "--map-resolution",
            "50m",
            "--no-map-aggregate",
            "--map-jitter",
            "--map-size-by",
            "fixed",
            "--shape-by",
            "Gender",
        ],
        &directory,
        "europe",
    );
    assert!(svg.contains("outside the area shown</text>"), "{svg}");
    assert!(svg.contains(">10°E</text>") && svg.contains(">50°N</text>"));
    assert!(svg.contains(">Gender</text>"));
    assert!(!svg.contains(">Samples</text>"));

    // A custom area, and the correlation analysis (sized by a number).
    let svg = svg_plot(
        "correlation",
        &[
            "--profile",
            "examples/EnterotypesArumugam/Enterotypes.profile.spf",
            "--metadata",
            "examples/EnterotypesArumugam/Enterotypes.metadata.locations.tsv",
            "--field",
            "Latitude",
        ],
        &[
            "--plot-type",
            "map",
            "--map-extent",
            "-130,20,20,60",
            "--map-projection",
            "mercator",
            "--map-size-by",
            "field:Longitude",
            "--group-field",
            "Nationality",
            "--no-map-graticule",
            "--no-map-ocean",
        ],
        &directory,
        "custom",
    );
    // The groups are listed without a heading.
    assert!(!svg.contains(">Nationality</text>"));
    assert!(svg.contains(">french (") && svg.contains(">american ("));
    assert!(svg.contains(">Longitude, mean at site</text>"));
    assert!(!svg.contains("°W</text>"));

    // Mistakes are explained.
    let base = with(
        "multi-groups",
        &ENTEROTYPES_LOCATIONS,
        &["--plot", "x.svg", "--plot-type", "map"],
    );
    let mut args = base.clone();
    args.extend(["--map-extent", "mars"]);
    assert!(failure(&args).contains("--map-extent 'mars'"));
    let mut args = base.clone();
    args.extend(["--map-lat-field", "Nope"]);
    assert!(failure(&args).contains("unknown metadata field 'Nope'"));
    let mut args = base;
    args.extend(["--map-size-by", "field:Gender"]);
    assert!(failure(&args).contains("does not hold numbers"));
    let message = failure(&with(
        "multi-groups",
        &ENTEROTYPES,
        &["--plot", "x.svg", "--plot-type", "map"],
    ));
    assert!(message.contains("no latitude field"), "{message}");
    fs::remove_dir_all(&directory).ok();
}

#[test]
fn profiler_outputs_and_directories_of_them_are_read() {
    let examples = "tests/data/input_file_formats";
    let samples = [
        "H01", "H02", "H03", "H04", "H05", "I01", "I02", "I03", "I04", "I05",
    ];
    for (directory, levels) in [
        (
            "Kraken2",
            "Domain, Phylum, Class, Order, Family, Genus, Species, Strain",
        ),
        ("Bracken", "Species"),
        (
            "Bracken/reports",
            "Domain, Phylum, Class, Order, Family, Genus, Species",
        ),
        (
            "MetaPhlAn",
            "Kingdom, Phylum, Class, Order, Family, Genus, Species, SGB",
        ),
        (
            "MetaPhlAn/merged",
            "Kingdom, Phylum, Class, Order, Family, Genus, Species, SGB",
        ),
        (
            "mOTUs",
            "Kingdom, Phylum, Class, Order, Family, Genus, Species",
        ),
        (
            "mOTUs/merged",
            "Kingdom, Phylum, Class, Order, Family, Genus, Species",
        ),
    ] {
        let info = stdout(&["info", "--profile", &format!("{examples}/{directory}")]);
        assert!(
            info.contains(&format!("Hierarchical levels: {levels}\n")),
            "{directory}: {info}"
        );
        assert!(info.contains("Samples (10):"), "{directory}: {info}");
        for sample in samples {
            assert!(
                info.contains(&format!("  {sample}\t")),
                "{directory}: {info}"
            );
        }
    }

    // HUMAnN writes three tables per sample: the kind must be chosen.
    let humann = format!("{examples}/HUMAnN");
    let error = failure(&["info", "--profile", &humann]);
    assert!(
        error.contains("choose the kind to load with --profile-format"),
        "{error}"
    );
    let info = stdout(&[
        "info",
        "--profile",
        &humann,
        "--profile-format",
        "humann-genefamilies",
    ]);
    assert!(info.contains("Hierarchical levels: Gene family, Genus, Species\n"));
    let error = failure(&["info", "--profile", &humann, "--profile-format", "kraken3"]);
    assert!(
        error.contains("unknown profile format 'kraken3'"),
        "{error}"
    );
    let error = failure(&[
        "info",
        "--profile",
        &format!("{examples}/Kraken2/H01.k2report.gz"),
        "--profile-format",
        "motus",
    ]);
    assert!(error.contains("is not a mOTUs profile"), "{error}");

    // A test of two groups on the Kraken reports finds what the example
    // data were drawn with: more E. coli in IBD.
    let table = Table::parse(&stdout(&[
        "two-groups",
        "--profile",
        &format!("{examples}/Kraken2"),
        "--metadata",
        &format!("{examples}/metadata.tsv.gz"),
        "--field",
        "Group",
        "--group1",
        "Healthy",
        "--group2",
        "IBD",
        "--profile-level",
        "Species",
    ]));
    let species = table.headings.iter().position(|h| h == "Species").unwrap();
    assert!(table
        .rows
        .iter()
        .any(|row| row[species] == "Escherichia coli"));

    // convert profiles combines files of one format and refuses a mixture.
    let converted = stdout(&[
        "convert",
        "profiles",
        &format!("{examples}/Bracken/H01.bracken.gz"),
        &format!("{examples}/Bracken/I01.bracken.gz"),
    ]);
    assert!(converted.starts_with("Species\tH01\tI01\n"));
    let converted = stdout(&[
        "convert",
        "profiles",
        &humann,
        "--format",
        "humann-pathcoverage",
    ]);
    assert!(converted.starts_with("Pathway\tH01\t"));
    let error = failure(&[
        "convert",
        "profiles",
        &format!("{examples}/Bracken/H01.bracken.gz"),
        &format!("{examples}/MetaPhlAn/H01_profile.txt.gz"),
    ]);
    assert!(
        error.contains("mixture of Bracken and MetaPhlAn profiles"),
        "{error}"
    );
    let error = failure(&[
        "convert",
        "profiles",
        &format!("{examples}/metadata.tsv.gz"),
    ]);
    assert!(error.contains("is not a profile written by"), "{error}");
}

#[test]
fn gzip_compressed_profiles_and_metadata_are_read() {
    use std::io::Write;
    let directory = std::env::temp_dir().join(format!("stamp-cli-gzip-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let compress = |from: &str, to: &str| {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder
            .write_all(&fs::read(repo().join(from)).unwrap())
            .unwrap();
        let path = directory.join(to);
        fs::write(&path, encoder.finish().unwrap()).unwrap();
        path.to_string_lossy().into_owned()
    };
    let profile = compress(ENTEROTYPES[1], "Enterotypes.profile.spf.gz");
    let metadata = compress(ENTEROTYPES[3], "Enterotypes.metadata.tsv.gz");
    // The same analysis on the plain and the compressed files.
    let extra = ["--test", "kruskal-wallis"];
    let plain = stdout(&with("multi-groups", &ENTEROTYPES, &extra));
    let compressed = stdout(&with(
        "multi-groups",
        &[
            "--profile",
            &profile,
            "--metadata",
            &metadata,
            "--field",
            "Enterotype",
        ],
        &extra,
    ));
    assert_eq!(plain, compressed);

    // A compressed file cut short is reported as such.
    let bytes = fs::read(&profile).unwrap();
    let cut = directory.join("cut.spf.gz");
    fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
    let error = failure(&["info", "--profile", &cut.to_string_lossy()]);
    assert!(error.contains("could not be decompressed"), "{error}");
    fs::remove_dir_all(&directory).ok();
}

/// Welch's ANOVA, and the Brown-Forsythe test of equal spread reported for
/// every multiple-group analysis: a summary on stderr and a last column.
#[test]
fn welch_anova_and_equal_spread() {
    let groups = [
        "--unclassified",
        "retain",
        "--group",
        "Enterotype 1",
        "--group",
        "Enterotype 2",
        "--group",
        "Enterotype 3",
    ];
    let run = |test: &str| {
        let mut extra = groups.to_vec();
        extra.extend(["--test", test]);
        let output = stamp(&with("multi-groups", &ENTEROTYPES, &extra));
        assert!(output.status.success(), "{test}");
        (
            Table::parse(&String::from_utf8(output.stdout).unwrap()),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    let (anova, anova_err) = run("anova");
    let (welch, welch_err) = run("welch-anova");
    // The spread does not depend on the test; here it differs about as
    // often as chance gives, so there is no caution.
    let summary = "Brown-Forsythe test: the spread differs between the groups for 14 of 248 \
                   features (6%; p < 0.05, 5% expected by chance).";
    for err in [&anova_err, &welch_err] {
        assert!(err.contains(summary), "{err}");
        assert!(!err.contains("consider --test welch-anova"), "{err}");
    }
    let spread = |t: &Table| -> Vec<(String, String)> {
        let genus = t.column("Genera");
        let p = t.headings.len() - 1;
        assert_eq!(t.headings[p], stamp_core::stats::table::SPREAD_HEADING);
        let mut v: Vec<(String, String)> = t
            .rows
            .iter()
            .map(|r| (r[genus].clone(), r[p].clone()))
            .collect();
        v.sort();
        v
    };
    assert_eq!(spread(&anova), spread(&welch));
    // Welch's ANOVA allows Prevotella's very spread-out group its own
    // variance, and so is more cautious about it than ANOVA.
    let p_of = |t: &Table, genus: &str| -> f64 {
        let (g, p) = (t.column("Genera"), t.column("p-values"));
        t.rows.iter().find(|r| r[g] == genus).unwrap()[p]
            .parse()
            .unwrap()
    };
    assert!(p_of(&anova, "Prevotella") < 1e-7);
    assert!(p_of(&welch, "Prevotella") > 1e-4);

    // Glacier-fed streams by mountain range: the spread of many families
    // differs, and the ANOVA run is cautioned.
    let glacier = [
        "multi-groups",
        "--profile",
        "examples/GlacierFedStreams/glacier_streams.spf.gz",
        "--metadata",
        "examples/GlacierFedStreams/glacier_streams.metadata.tsv",
        "--field",
        "Mountain_range",
        "--profile-level",
        "Family",
    ];
    let output = stamp(&glacier);
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(err.contains("for 272 of 537 features (51%"), "{err}");
    assert!(err.contains("consider --test welch-anova"), "{err}");

    // A group of one sample: no feature can be tested.
    let output = stamp(&with("multi-groups", &ENTEROTYPES, &[]));
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(
        err.contains("not possible, as every group needs at least 2 samples"),
        "{err}"
    );
    // The test of presence has nothing to do with spread.
    let output = stamp(&with(
        "multi-groups",
        &ENTEROTYPES,
        &["--test", "chi-square-presence"],
    ));
    assert!(!String::from_utf8(output.stderr)
        .unwrap()
        .contains("Brown-Forsythe"));
}

#[test]
fn picrust2_outputs_are_read() {
    let chemerin = "tests/data/input_file_formats/PICRUSt2/chemerin";
    // A directory as PICRUSt2 writes it holds two kinds of table.
    let ec = format!("{chemerin}/EC_metagenome_out");
    let error = failure(&["info", "--profile", &ec]);
    assert!(
        error.contains("choose the kind to load with --profile-format"),
        "{error}"
    );
    let info = stdout(&[
        "info",
        "--profile",
        &ec,
        "--profile-format",
        "picrust2-contributions",
    ]);
    assert!(
        info.contains("Hierarchical levels: EC, Sequence\n"),
        "{info}"
    );
    assert!(info.contains("Samples (24):"), "{info}");

    // The pathways of chemerin knockout against wild-type mice.
    let table = Table::parse(&stdout(&[
        "two-groups",
        "--profile",
        &format!("{chemerin}/pathways_out/path_abun_unstrat.tsv.gz"),
        "--metadata",
        &format!("{chemerin}/metadata.tsv.gz"),
        "--field",
        "Genotype",
        "--group1",
        "KO",
        "--group2",
        "WT",
    ]));
    assert!(table.headings.iter().any(|h| h == "Pathway"));
    assert_eq!(table.rows.len(), 280);

    let converted = stdout(&[
        "convert",
        "profiles",
        &format!("{chemerin}/pathways_out/path_cov_unstrat.tsv.gz"),
    ]);
    assert!(converted.starts_with("Pathway\t100CHE6KO\t"), "{converted}");
    // The normalised sequence table is no profile of functions; it is a
    // valid STAMP profile of the sequences, though.
    let error = failure(&[
        "convert",
        "profiles",
        &format!("{chemerin}/EC_metagenome_out/seqtab_norm.tsv.gz"),
    ]);
    assert!(error.contains("is not a profile written by"), "{error}");
    let info = stdout(&[
        "info",
        "--profile",
        &format!("{chemerin}/EC_metagenome_out/seqtab_norm.tsv.gz"),
    ]);
    assert!(info.contains("Hierarchical levels: normalized\n"), "{info}");
}

const GLACIER: [&str; 6] = [
    "--profile",
    "examples/GlacierFedStreams/glacier_streams.spf.gz",
    "--metadata",
    "examples/GlacierFedStreams/glacier_streams.metadata.tsv",
    "--profile-level",
    "Family",
];

#[test]
fn tests_can_be_adjusted_for_other_fields() {
    let reach = [
        "--field",
        "Reach",
        "--group1",
        "Upstream",
        "--group2",
        "Downstream",
    ];
    let two = |extra: &[&str]| {
        let mut args = with("two-groups", &GLACIER, &reach);
        args.extend_from_slice(extra);
        stamp(&args)
    };

    // The t-test as a linear model: samples with no conductivity are left
    // out, and the effect size is the adjusted difference.
    let output = two(&[
        "--test",
        "t-test",
        "--adjust-for",
        "Water_temp_C,Conductivity_uS_cm,Hemisphere",
    ]);
    assert!(output.status.success());
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(
        err.contains("of the samples have no value for a field of --adjust-for"),
        "{err}"
    );
    assert!(
        err.contains(
            "Test: Linear model, adjusted for Water_temp_C, Conductivity_uS_cm, Hemisphere; it \
             replaces the t-test (equal variance)."
        ),
        "{err}"
    );
    let table = Table::parse(&String::from_utf8(output.stdout).unwrap());
    table.column("Difference between means (adjusted)");

    // Fisher's test as logistic regression reports odds ratios.
    let output = two(&["--test", "fisher-presence", "--adjust-for", "Hemisphere"]);
    let table = Table::parse(&String::from_utf8(output.stdout).unwrap());
    let odds = table.column("Odds ratio");
    assert!(table
        .rows
        .iter()
        .all(|r| r[odds].parse::<f64>().unwrap() > 0.0));

    // One categorical field: the stratified Wilcoxon test.
    let output = two(&["--test", "mann-whitney", "--adjust-for", "Hemisphere"]);
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(
        err.contains(
            "Test: Stratified Wilcoxon test, adjusted for Hemisphere; it replaces the \
             Mann-Whitney U test."
        ),
        "{err}"
    );

    // Tests with no adjusted form, and the grouping field itself, are refused.
    let err = failure(
        &[
            with("two-groups", &GLACIER, &reach),
            vec!["--test", "welch", "--adjust-for", "pH"],
        ]
        .concat(),
    );
    assert!(err.contains("cannot be adjusted for other fields"), "{err}");
    let err = failure(
        &[
            with("two-groups", &GLACIER, &reach),
            vec!["--test", "t-test", "--adjust-for", "Reach"],
        ]
        .concat(),
    );
    assert!(err.contains("is the field being analysed"), "{err}");
    let err = failure(
        &[
            with("two-groups", &GLACIER, &reach),
            vec!["--test", "t-test", "--adjust-for", "Altitude"],
        ]
        .concat(),
    );
    assert!(err.contains("unknown metadata field 'Altitude'"), "{err}");

    // Multiple groups: partial eta-squared.
    let output = stamp(
        &[
            with("multi-groups", &GLACIER, &["--field", "Mountain_range"]),
            vec!["--test", "kruskal-wallis", "--adjust-for", "Reach"],
        ]
        .concat(),
    );
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(
        err.contains("Test: Stratified Kruskal-Wallis H test, adjusted for Reach"),
        "{err}"
    );
    let table = Table::parse(&String::from_utf8(output.stdout).unwrap());
    table.column("Partial eta-squared");

    // Correlation: Pearson's r becomes the partial correlation.
    let correlate = |method: &'static str| {
        [
            with("correlation", &GLACIER, &["--field", "Elevation_m"]),
            vec!["--method", method, "--adjust-for", "Hemisphere"],
        ]
        .concat()
    };
    let table = Table::parse(&stdout(&correlate("pearson")));
    table.column("Partial correlation (r)");
    let err = failure(&correlate("spearman"));
    assert!(
        err.contains("--adjust-for works with --method pearson"),
        "{err}"
    );
}

#[test]
fn adjusted_odds_ratios_are_plotted_as_ratios() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-adjusted-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let extra = [
        "--field",
        "Reach",
        "--group1",
        "Upstream",
        "--group2",
        "Downstream",
        "--test",
        "fisher-presence",
        "--adjust-for",
        "Hemisphere",
        "--significance",
        "0.05",
    ];
    let svg = svg_plot("two-groups", &GLACIER, &extra, &directory, "odds");
    assert!(svg.contains(">Odds ratio (larger / smaller)</text>"));
    let mut volcano = extra.to_vec();
    volcano.extend_from_slice(&["--plot-type", "volcano"]);
    let svg = svg_plot("two-groups", &GLACIER, &volcano, &directory, "volcano");
    assert!(svg.contains("log2(Odds ratio)"));
    fs::remove_dir_all(&directory).ok();
}

/// The community command reports the tests of whole communities without a
/// plot: of the groups together and in pairs and of diversity, or the
/// Mantel test and diversity against a numeric field, with a multi-factor
/// PERMANOVA when adjusted for other fields. The ordination plot shows the
/// same tests.
#[test]
fn the_community_command_tests_whole_communities() {
    let base = with("community", &COAL, &["--permutations", "99"]);
    let table = Table::parse(&stdout(&base));
    let (measure, test, comparison, value, p, holm) = (
        table.column("Measure"),
        table.column("Test"),
        table.column("Comparison"),
        table.column("Value"),
        table.column("p-value"),
        table.column("p-value (Holm)"),
    );
    let row = |t: &str, c: &str| {
        table
            .rows
            .iter()
            .find(|r| r[test] == t && r[comparison] == c)
            .unwrap_or_else(|| panic!("no {t} of {c}"))
    };
    for name in ["PERMANOVA", "ANOSIM", "PERMDISP"] {
        let all = row(name, "All groups");
        assert_eq!(all[measure], "Bray-Curtis distance");
        assert!(all[value].parse::<f64>().is_ok(), "{all:?}");
        let p: f64 = all[p].parse().unwrap();
        assert!(p > 0.0 && p <= 1.0);
    }
    // Every pair of groups, by each test, with Holm's correction.
    let pairs: Vec<&Vec<String>> = table
        .rows
        .iter()
        .filter(|r| r[comparison].contains(" vs "))
        .collect();
    assert!(!pairs.is_empty() && pairs.len().is_multiple_of(3));
    assert!(pairs.iter().all(|r| r[holm].parse::<f64>().is_ok()));
    // A test of every diversity measure (Chao1 too: the profile holds
    // counts), with the rank test by default.
    for metric in [
        "Observed features",
        "Shannon index",
        "Simpson index",
        "Chao1 estimate",
    ] {
        let found = table
            .rows
            .iter()
            .find(|r| r[measure] == metric)
            .unwrap_or_else(|| panic!("no {metric}"));
        assert_eq!(found[test], "Kruskal-Wallis H test");
    }

    // The ordination plot shows the tests of the table.
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-community-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let plot = directory.join("pcoa.svg");
    let output = stamp(&with(
        "multi-groups",
        &COAL,
        &[
            "--permutations",
            "99",
            "--plot-type",
            "ordination",
            "--plot",
            plot.to_str().unwrap(),
        ],
    ));
    assert!(output.status.success());
    let report = String::from_utf8(output.stderr).unwrap();
    let permanova = row("PERMANOVA", "All groups");
    let statistic: f64 = permanova[value].parse().unwrap();
    assert!(
        report.contains(&format!("PERMANOVA: pseudo-F = {statistic:.3}")),
        "{report}"
    );
    let svg = fs::read_to_string(&plot).unwrap();
    assert!(svg.contains("PERMANOVA: pseudo-F = "));
    fs::remove_dir_all(&directory).ok();

    // Another distance and diversity test.
    let mut args = base.clone();
    args.extend_from_slice(&["--distance", "jaccard", "--diversity-test", "welch"]);
    let jaccard = Table::parse(&stdout(&args));
    assert!(jaccard
        .rows
        .iter()
        .any(|r| r[measure] == "Jaccard distance"));
    assert!(jaccard.rows.iter().any(|r| r[test] == "Welch's ANOVA"));

    // A numeric field: the Mantel test, and diversity correlated with it.
    let numeric = ["--field", "pH", "--numeric", "--permutations", "99"];
    let table = Table::parse(&stdout(&with("community", &GLACIER, &numeric)));
    let mantel = table
        .rows
        .iter()
        .find(|r| r[test] == "Mantel test")
        .expect("a Mantel test");
    assert_eq!(mantel[comparison], "Difference in pH");
    assert!(table
        .rows
        .iter()
        .all(|r| !r[comparison].contains(" vs ") && r[test] != "PERMANOVA"));
    assert!(table
        .rows
        .iter()
        .any(|r| r[measure] == "Shannon index" && r[test] == "Spearman rank correlation"));

    // Adjusted for another field: a PERMANOVA of each field given the
    // other, and the diversity correlation adjusted.
    let mut adjusted = with("community", &GLACIER, &numeric);
    adjusted.extend_from_slice(&["--adjust-for", "Hemisphere"]);
    let table = Table::parse(&stdout(&adjusted));
    for label in ["pH, given Hemisphere", "Hemisphere, given pH"] {
        assert!(
            table
                .rows
                .iter()
                .any(|r| r[test] == "PERMANOVA (multi-factor)" && r[comparison] == label),
            "no {label}"
        );
    }
    assert!(table.rows.iter().any(|r| r[measure] == "Shannon index"
        && r[test] == "Partial correlation (Pearson), adjusted for Hemisphere"));

    // A numeric field cannot be divided into groups.
    let mut wrong = with("community", &GLACIER, &numeric);
    wrong.extend_from_slice(&["--group", "x"]);
    assert!(failure(&wrong).contains("--group"));
    // Two groups, as the two-groups command names them: one against all
    // other samples, or two named groups, which the table names.
    let others = Table::parse(&stdout(&with(
        "community",
        &COAL,
        &["--group1", "Core", "--permutations", "99"],
    )));
    assert!(others
        .rows
        .iter()
        .any(|r| r[test] == "PERMANOVA" && r[comparison] == "Core vs <All other samples>"));
    assert!(others.rows.iter().all(|r| r[holm].is_empty()), "no pairs");
    assert!(failure(&with("community", &COAL, &["--group2", "Core"])).contains("--group1"));

    // Paired groups: six subjects sampled before and after. The groups are
    // permuted within subjects, and diversity compared within them.
    let directory = std::env::temp_dir().join(format!("stamp-cli-paired-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let mut profile = "Feature".to_string();
    let mut metadata = "Sample\tTime\tSubject\tBatch\n".to_string();
    for subject in 1..=6 {
        for time in ["before", "after"] {
            profile.push_str(&format!("\t{time}{subject}"));
            metadata.push_str(&format!(
                "{time}{subject}\t{time}\tS{subject}\tb{}\n",
                subject % 2
            ));
        }
    }
    profile.push('\n');
    for (feature, base) in [("a", 40), ("b", 25), ("c", 10), ("d", 5)] {
        profile.push_str(feature);
        for subject in 1..=6 {
            // Each subject has its own level, and "after" shifts it.
            let before = base + 3 * subject;
            let after = if feature == "a" {
                before + 12
            } else {
                before - 2 + subject % 3
            };
            profile.push_str(&format!("\t{before}\t{after}"));
        }
        profile.push('\n');
    }
    let (spf, meta) = (directory.join("p.spf"), directory.join("m.tsv"));
    fs::write(&spf, profile).unwrap();
    fs::write(&meta, metadata).unwrap();
    let paired = [
        "community",
        "--profile",
        spf.to_str().unwrap(),
        "--metadata",
        meta.to_str().unwrap(),
        "--field",
        "Time",
        "--group1",
        "after",
        "--group2",
        "before",
        "--permutations",
        "99",
    ];
    let mut with_pairs = paired.to_vec();
    with_pairs.extend_from_slice(&["--pair-field", "Subject"]);
    let output = stamp(&with_pairs);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("Paired by Subject: 6 pairs"));
    let table = Table::parse(&String::from_utf8(output.stdout).unwrap());
    let (test, note, value) = (
        table.column("Test"),
        table.column("Note"),
        table.column("Value"),
    );
    let permanova = table.rows.iter().find(|r| r[test] == "PERMANOVA").unwrap();
    assert_eq!(permanova[note], "Permuted within subjects");
    assert!(table
        .rows
        .iter()
        .any(|r| r[test] == "Wilcoxon signed-rank test"));
    // The statistic is that of the unpaired test; only what it is compared
    // with differs.
    let unpaired = Table::parse(&stdout(&paired));
    let free = unpaired
        .rows
        .iter()
        .find(|r| r[test] == "PERMANOVA")
        .unwrap();
    assert_eq!(permanova[value], free[value]);
    assert_eq!(free[note], "");
    assert!(unpaired
        .rows
        .iter()
        .any(|r| r[test] == "Mann-Whitney U test"));
    // Pairing and adjusting exclude each other.
    let mut both = with_pairs.clone();
    both.extend_from_slice(&["--adjust-for", "Batch"]);
    assert!(failure(&both).contains("cannot be used with"));
    fs::remove_dir_all(&directory).ok();
}

/// Fixes to the adjusted tests and the community tests: a feature absent
/// from one group is tested, not reported as a failed fit; a stray "NA" in
/// a numeric field is a missing value; only the samples of the analysis
/// are counted as left out; a field partly nested in another keeps a
/// usable p-value; and options that make no sense are refused.
#[test]
fn adjusted_and_community_tests_handle_awkward_data() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-awkward-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    // Ordinal regression: many genera are absent from one hemisphere, and
    // the coefficient of the groups then has no finite maximum.
    let hemisphere = [
        "--field",
        "Hemisphere",
        "--group1",
        "Northern",
        "--group2",
        "Southern",
        "--test",
        "mann-whitney",
        "--adjust-for",
        "pH",
    ];
    let table = Table::parse(&stdout(&with("two-groups", &GLACIER, &hemisphere)));
    let (note, p) = (table.column("Note"), table.column("p-values"));
    assert!(
        table
            .rows
            .iter()
            .all(|r| !r[note].contains("did not converge")),
        "a fit failed to converge"
    );
    let smallest = table
        .rows
        .iter()
        .map(|r| r[p].parse::<f64>().unwrap())
        .fold(1.0, f64::min);
    assert!(smallest < 1e-10, "{smallest}");

    // One "NA" among the water temperatures: the field is still numeric
    // (ordinal regression, not a test stratified by temperature), and the
    // sample is left out.
    let text = fs::read_to_string(repo().join(GLACIER[3])).unwrap();
    let mut lines: Vec<Vec<String>> = text
        .lines()
        .map(|l| l.split('\t').map(str::to_string).collect())
        .collect();
    let column = lines[0].iter().position(|h| h == "Water_temp_C").unwrap();
    lines[5][column] = "NA".to_string();
    let metadata = directory.join("na.metadata.tsv");
    let joined: Vec<String> = lines.iter().map(|l| l.join("\t")).collect();
    fs::write(&metadata, joined.join("\n") + "\n").unwrap();
    let reach = [
        "two-groups",
        "--profile",
        GLACIER[1],
        "--profile-level",
        "Phylum",
        "--metadata",
        metadata.to_str().unwrap(),
        "--field",
        "Reach",
        "--group1",
        "Upstream",
        "--group2",
        "Downstream",
        "--test",
        "mann-whitney",
        "--adjust-for",
        "Water_temp_C",
    ];
    let output = stamp(&reach);
    assert!(output.status.success());
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(err.contains("1 of the samples have no value"), "{err}");
    assert!(
        err.contains("Test: Ordinal regression, adjusted for Water_temp_C"),
        "{err}"
    );

    // Samples without a conductivity that are in neither group compared
    // are not "left out" of the comparison.
    let ranges = [
        "--field",
        "Mountain_range",
        "--group1",
        "Himalaya",
        "--group2",
        "Tien Shan",
        "--test",
        "t-test",
        "--adjust-for",
        "Conductivity_uS_cm",
    ];
    let output = stamp(&with("two-groups", &GLACIER, &ranges));
    assert!(output.status.success());
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(!err.contains("are left out"), "{err}");

    // Each company sampled one or two of the environments: the environment
    // has one degree of freedom given the company, and its p-value is not
    // pinned at one (vegan's adonis2 gives 0.065, anova of capscale 0.063).
    let nested = with(
        "community",
        &COAL,
        &["--adjust-for", "Company", "--permutations", "999"],
    );
    let table = Table::parse(&stdout(&nested));
    let (test, comparison, p, r2) = (
        table.column("Test"),
        table.column("Comparison"),
        table.column("p-value"),
        table.column("R-squared"),
    );
    let row = table
        .rows
        .iter()
        .find(|r| r[test] == "PERMANOVA (multi-factor)" && r[comparison].starts_with("Environment"))
        .expect("the environment given the company");
    let value: f64 = row[p].parse().unwrap();
    assert!(value > 0.02 && value < 0.2, "{value}");
    assert!(table.rows.iter().all(|r| !r[r2].starts_with('-')));
    let plot = directory.join("db_rda.svg");
    let output = stamp(&with(
        "multi-groups",
        &COAL,
        &[
            "--plot-type",
            "ordination",
            "--ordination",
            "db-rda",
            "--constrain",
            "Environment,Company",
            "--plot",
            plot.to_str().unwrap(),
        ],
    ));
    assert!(output.status.success());
    let err = String::from_utf8(output.stderr).unwrap();
    let line = err
        .lines()
        .find(|l| l.starts_with("Environment given the others"))
        .unwrap_or_else(|| panic!("{err}"));
    assert!(!line.contains("p = 1.000"), "{line}");

    // Refused: no permutations, and a field given twice.
    let none = with(
        "multi-groups",
        &COAL,
        &[
            "--permutations",
            "0",
            "--plot-type",
            "ordination",
            "--plot",
            "x.svg",
        ],
    );
    assert!(failure(&none).contains("at least 1"));
    let twice = with("community", &COAL, &["--adjust-for", "Company,Company"]);
    assert!(failure(&twice).contains("given twice"));
    fs::remove_dir_all(&directory).ok();
}

/// Samples that do not vary within their groups: PERMANOVA and PERMDISP
/// cannot be run, and say so (an error on standard error, and the note of
/// their rows); ANOSIM and the diversity tests still run. With a covariate
/// the multi-factor PERMANOVA is refused too.
#[test]
fn community_tests_that_the_data_do_not_suit_are_refused() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-no-residual-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    // Two profiles, each in four identical samples, the group of a sample
    // its profile.
    let a = [30, 20, 10, 5, 5, 2, 1, 0];
    let b = [10, 25, 5, 15, 2, 6, 1, 2];
    let samples: Vec<String> = (1..=8).map(|i| format!("S{i}")).collect();
    let mut profile = format!("Phylum\tGenus\t{}\n", samples.join("\t"));
    for feature in 0..a.len() {
        let counts: Vec<String> = (0..8)
            .map(|s| if s < 4 { a[feature] } else { b[feature] }.to_string())
            .collect();
        profile += &format!("P{}\tG{feature}\t{}\n", feature % 3, counts.join("\t"));
    }
    let ph = [4.9, 5.6, 5.4, 6.3, 6.1, 7.2, 7.0, 6.6];
    let mut metadata = "Sample\tSite\tpH\n".to_string();
    for (i, sample) in samples.iter().enumerate() {
        metadata += &format!("{sample}\t{}\t{}\n", if i < 4 { "A" } else { "B" }, ph[i]);
    }
    let (profile_file, metadata_file) = (directory.join("p.spf"), directory.join("m.tsv"));
    fs::write(&profile_file, profile).unwrap();
    fs::write(&metadata_file, metadata).unwrap();
    let mut args = vec![
        "community",
        "--profile",
        profile_file.to_str().unwrap(),
        "--metadata",
        metadata_file.to_str().unwrap(),
        "--field",
        "Site",
        "--profile-level",
        "Genus",
        "--permutations",
        "99",
    ];
    for adjusted in [false, true] {
        if adjusted {
            args.extend(["--adjust-for", "pH"]);
        }
        let output = stamp(&args);
        // The table is written, but the exit status says not every test ran.
        assert_eq!(output.status.code(), Some(1));
        let err = String::from_utf8(output.stderr).unwrap();
        let refused = if adjusted { 3 } else { 2 };
        assert!(
            err.contains(&format!(
                "error: {refused} tests could not be run on these data; the other results were \
                 written"
            )),
            "{err}"
        );
        let table = Table::parse(&String::from_utf8(output.stdout).unwrap());
        let (test, value, permutations, note) = (
            table.column("Test"),
            table.column("Value"),
            table.column("Permutations"),
            table.column("Note"),
        );
        let row = |name: &str| {
            table
                .rows
                .iter()
                .find(|r| r[test] == name)
                .unwrap_or_else(|| panic!("no {name}"))
        };
        for (name, message) in [
            (
                "PERMANOVA",
                "PERMANOVA cannot be run: the samples do not vary within groups, so there is no \
                 residual variation to compare the groups with.",
            ),
            (
                "PERMDISP",
                "PERMDISP cannot be run: within every group the samples are all equally far \
                 from the group's centre",
            ),
        ] {
            assert!(err.contains(&format!("error: {message}")), "{err}");
            assert!(row(name)[note].starts_with(message), "{:?}", row(name));
            assert!(row(name)[value].is_empty());
            assert!(row(name)[permutations].is_empty(), "none are run");
        }
        // ANOSIM: every distance within the groups is smaller than every
        // distance between them.
        assert_eq!(row("ANOSIM")[value], "1");
        let model = "PERMANOVA cannot be run: the samples do not vary within groups once pH is \
                     taken into account, so there is no residual variation to compare the \
                     groups with.";
        assert_eq!(err.contains(model), adjusted, "{err}");
        if adjusted {
            assert_eq!(row("PERMANOVA (multi-factor)")[note], model);
            assert!(row("PERMANOVA (multi-factor)")[permutations].is_empty());
        }
    }
    fs::remove_dir_all(&directory).ok();
}

/// Saturated designs, whose groups or variables take every degree of
/// freedom of the samples: a group per sample leaves PERMANOVA, ANOSIM and
/// PERMDISP nothing within the groups to compare them with, and two
/// covariates of four samples in two groups leave the multi-factor
/// PERMANOVA no residual degrees of freedom. Each is refused, saying why,
/// as the tests of data without variation within groups are.
#[test]
fn community_tests_of_saturated_designs_are_refused() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-saturated-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let rows = [
        [30, 20, 10, 5],
        [12, 25, 5, 15],
        [8, 3, 30, 10],
        [20, 9, 14, 6],
    ];
    let samples: Vec<String> = (1..=4).map(|i| format!("S{i}")).collect();
    let mut profile = format!("Phylum\tGenus\t{}\n", samples.join("\t"));
    for feature in 0..4 {
        let counts: Vec<String> = rows.iter().map(|r| r[feature].to_string()).collect();
        profile += &format!("P{}\tG{feature}\t{}\n", feature % 2, counts.join("\t"));
    }
    let mut metadata = "Sample\tSite\tEach\tpH\tTemp\n".to_string();
    for (i, sample) in samples.iter().enumerate() {
        metadata += &format!(
            "{sample}\t{}\t{}\t{}\t{}\n",
            ["A", "A", "B", "B"][i],
            ["w", "x", "y", "z"][i],
            [4.9, 5.6, 6.4, 6.3][i],
            [14, 9, 17, 12][i]
        );
    }
    let (profile_file, metadata_file) = (directory.join("p.spf"), directory.join("m.tsv"));
    fs::write(&profile_file, profile).unwrap();
    fs::write(&metadata_file, metadata).unwrap();
    let run = |field: &str, extra: &[&str]| {
        let mut args = vec![
            "community",
            "--profile",
            profile_file.to_str().unwrap(),
            "--metadata",
            metadata_file.to_str().unwrap(),
            "--field",
            field,
            "--profile-level",
            "Genus",
            "--permutations",
            "99",
        ];
        args.extend(extra);
        let output = stamp(&args);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        (
            String::from_utf8(output.stderr).unwrap(),
            Table::parse(&String::from_utf8(output.stdout).unwrap()),
        )
    };
    // A group per sample: the three tests of all the groups, and each of
    // them for each of the six pairs.
    let (err, table) = run("Each", &[]);
    assert!(
        err.contains("error: 21 tests could not be run on these data"),
        "{err}"
    );
    assert!(err.contains("error: w vs x: PERMANOVA cannot be run: each group has a single sample"));
    let (test, note) = (table.column("Test"), table.column("Note"));
    for name in ["PERMANOVA", "ANOSIM", "PERMDISP"] {
        let message = format!("{name} cannot be run: each group has a single sample");
        assert!(err.contains(&format!("error: {message}")), "{err}");
        let row = table.rows.iter().find(|r| r[test] == name).unwrap();
        assert!(row[note].starts_with(&message), "{row:?}");
    }
    // Two groups of two samples, adjusted for two numbers.
    let (err, table) = run("Site", &["--adjust-for", "pH,Temp"]);
    let model = "PERMANOVA cannot be run: with 4 samples, Site, pH and Temp leave no residual \
                 degrees of freedom to test them against (4 samples have 3, and they take 3: one \
                 for each number and one for each category but the first); at least 5 samples \
                 are needed, or fewer variables or categories.";
    assert!(err.contains(&format!("error: {model}")), "{err}");
    let row = table
        .rows
        .iter()
        .find(|r| r[test] == "PERMANOVA (multi-factor)")
        .unwrap();
    assert_eq!(row[note], model);
    fs::remove_dir_all(&directory).ok();
}

/// Numbers out of range are refused when the arguments are read, with the
/// window's ranges, rather than giving meaningless results.
#[test]
fn numbers_out_of_range_are_refused() {
    let two = |extra: &[&str]| {
        with(
            "two-groups",
            &ENTEROTYPES,
            &[
                &["--group1", "Enterotype 1", "--group2", "Enterotype 2"],
                extra,
            ]
            .concat(),
        )
        .into_iter()
        .map(str::to_string)
        .collect::<Vec<String>>()
    };
    for (extra, expected) in [
        (&["--replicates", "0"][..], "from 10 to 1000000"),
        (&["--significance", "NaN"], "from 0 to 1"),
        (&["--significance", "2"], "from 0 to 1"),
        (&["--coverage", "1"], "between 0 and 1"),
        (&["--pseudocount=-1"], "from 0.01 to 10"),
        (
            &["--pseudocount", "0"],
            "the pseudocount must be a number from 0.01 to 10",
        ),
        (&["--pseudocount", "0.001"], "from 0.01 to 10"),
        (&["--plot-width", "inf"], "above 0"),
        (&["--plot-dpi", "0"], "above 0"),
        (&["--tick-font-size=-3"], "from 1 to 72"),
        (
            &["--effect-size-filter", "diff-between-prop=nan"],
            "finite number",
        ),
        (&["--sequence-filter", "maximum=inf"], "finite number"),
        (&["--sequence-filter", "independent=5,NaN"], "finite number"),
    ] {
        let args = two(extra);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let error = failure(&args);
        assert!(error.contains(expected), "{extra:?}: {error}");
    }
    let error = failure(&with("ancom", &ENTEROTYPES, &["--alpha", "0.9"]));
    assert!(error.contains("from 0.0001 to 0.5"), "{error}");
    // STAMP v2's smallest pseudocount is accepted.
    let args = two(&["--pseudocount", "0.01"]);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    assert!(stdout(&args).contains("p-values"));
}

/// Flags that a command would pass over are refused, or (the p-values of
/// the bar and box plots) followed.
#[test]
fn flags_that_would_be_ignored_are_refused() {
    let error = failure(&with(
        "multi-groups",
        &ENTEROTYPES,
        &["--test", "chi-square-presence", "--transform", "clr"],
    ));
    assert!(error.contains("leave out --transform"), "{error}");
    let error = failure(&with(
        "multi-groups",
        &ENTEROTYPES,
        &[
            "--plot",
            "x.svg",
            "--plot-type",
            "alpha-diversity",
            "--box-pairs",
        ],
    ));
    assert!(error.contains("--box-pairs"), "{error}");
    let error = failure(&with(
        "two-groups",
        &ENTEROTYPES,
        &[
            "--group1",
            "Enterotype 1",
            "--group2",
            "Enterotype 2",
            "--plot",
            "x.svg",
            "--plot-type",
            "alpha-diversity",
            "--box-pairs",
        ],
    ));
    assert!(error.contains("--box-pairs"), "{error}");
    let error = failure(&with(
        "community",
        &ENTEROTYPES,
        &["--parent-level", "Phyla"],
    ));
    assert!(error.contains("--parent-level"), "{error}");
    let error = failure(&[
        "co-occurrence",
        "--profile",
        "examples/EnterotypesArumugam/Enterotypes.profile.spf",
        "--metadata",
        "examples/EnterotypesArumugam/Enterotypes.metadata.tsv",
        "--field",
        "Enterotype",
    ]);
    assert!(error.contains("give --group too"), "{error}");
    // Nor is --field passed over without metadata.
    let error = failure(&[
        "co-occurrence",
        "--profile",
        "examples/EnterotypesArumugam/Enterotypes.profile.spf",
        "--field",
        "Enterotype",
    ]);
    assert!(error.contains("--field, --group"), "{error}");
    assert!(error.contains("need --metadata"), "{error}");

    // The box plot shows the p-value asked for.
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-uncorrected-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let base = [
        "--group1",
        "Enterotype 1",
        "--group2",
        "Enterotype 2",
        "--correction",
        "bonferroni",
        "--profile-level",
        "Phyla",
        "--plot-type",
        "box",
        "--plot-feature",
        "Firmicutes",
    ];
    let corrected = svg_plot("two-groups", &ENTEROTYPES, &base, &directory, "corrected");
    assert!(corrected.contains("Corrected p-value"), "corrected");
    let uncorrected = svg_plot(
        "two-groups",
        &ENTEROTYPES,
        &[&base[..], &["--plot-uncorrected-p-values"]].concat(),
        &directory,
        "uncorrected",
    );
    assert!(uncorrected.contains("Uncorrected p-value"), "uncorrected");
    fs::remove_dir_all(&directory).unwrap();
}

/// A group named twice with --group is refused, by every command that
/// takes --group, rather than run as an analysis of one group compared
/// with itself.
#[test]
fn a_group_named_twice_is_refused() {
    let twice = ["--group", "Enterotype 1", "--group", "Enterotype 1"];
    for (command, extra) in [
        ("multi-groups", &[][..]),
        (
            "multi-groups",
            &["--test", "friedman", "--pair-field", "Gender"][..],
        ),
        ("community", &[]),
        ("ancom", &[]),
        ("post-hoc", &["--feature", "Bacteroides"]),
    ] {
        let args = with(command, &ENTEROTYPES, &[&twice[..], extra].concat());
        let error = failure(&args);
        assert!(
            error.contains("'Enterotype 1' is given twice in --group"),
            "{command}: {error}"
        );
    }
}

/// Eta-squared of a feature with the same proportion in every sample is
/// undefined: the table says "nan" (STAMP v2 wrote -1), an effect-size
/// filter removes the feature, and the volcano plot leaves it out rather
/// than stretching its axis to -1.
#[test]
fn an_undefined_eta_squared_is_nan_and_not_plotted() {
    let directory = std::env::temp_dir().join(format!("stamp-cli-eta-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let profile = directory.join("profile.spf");
    let metadata = directory.join("metadata.tsv");
    // Every sample has 100 sequences, ten of them Steady.
    fs::write(
        &profile,
        "Feature\tA1\tA2\tB1\tB2\tC1\tC2\n\
         Steady\t10\t10\t10\t10\t10\t10\n\
         Rising\t10\t20\t40\t50\t70\t80\n\
         Falling\t80\t70\t50\t40\t20\t10\n",
    )
    .unwrap();
    fs::write(
        &metadata,
        "Id\tSite\nA1\tA\nA2\tA\nB1\tB\nB2\tB\nC1\tC\nC2\tC\n",
    )
    .unwrap();
    let base = [
        "--profile",
        profile.to_str().unwrap(),
        "--metadata",
        metadata.to_str().unwrap(),
        "--field",
        "Site",
    ];
    let table = Table::parse(&stdout(&with("multi-groups", &base, &[])));
    let (feature, effect) = (table.column("Feature"), table.column("Eta-squared"));
    let effect_of = |table: &Table, name: &str| {
        table
            .rows
            .iter()
            .find(|r| r[feature] == name)
            .map(|r| r[effect].clone())
    };
    assert_eq!(effect_of(&table, "Steady").as_deref(), Some("nan"));
    let rising: f64 = effect_of(&table, "Rising").unwrap().parse().unwrap();
    assert!((0.0..=1.0).contains(&rising), "{rising}");

    let filtered = Table::parse(&stdout(&with(
        "multi-groups",
        &base,
        &["--min-effect-size", "0"],
    )));
    assert_eq!(effect_of(&filtered, "Steady"), None);
    assert!(effect_of(&filtered, "Rising").is_some());

    let volcano = svg_plot(
        "multi-groups",
        &base,
        &["--plot-type", "volcano", "--volcano-label-top", "3"],
        &directory,
        "volcano",
    );
    assert!(volcano.contains("Rising") && !volcano.contains("Steady"));
    // No tick below zero on the eta-squared axis.
    assert!(!volcano.contains(">\u{2212}1<") && !volcano.contains(">\u{2212}0."));
    fs::remove_dir_all(&directory).ok();
}

/// `--group-sizes` writes the number of samples of each group after its
/// name in the plots that name groups; the plots that give the numbers
/// unasked (the map, the heatmap of groups, the prevalence plot) leave
/// them out with `--no-group-sizes`.
#[test]
fn plots_give_the_sizes_of_their_groups_when_asked() {
    let directory =
        std::env::temp_dir().join(format!("stamp-cli-group-sizes-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let has = |svg: &str, label: &str| svg.contains(&format!(">{label}</text>"));
    let coal = [
        "--profile",
        "examples/CoalSeamGas/coal.spf.gz",
        "--metadata",
        "examples/CoalSeamGas/coal.metadata.tsv",
        "--field",
        "Environment",
        "--profile-level",
        "Phylum",
    ];
    // Plots of several groups that name them in a legend or along an axis.
    for (plot_type, extra) in [
        ("ordination", &[][..]),
        ("rank-abundance", &[][..]),
        ("dendrogram", &[][..]),
        ("composition", &[][..]),
        ("box", &[][..]),
        ("bar", &["--bar-labels", "groups"][..]),
    ] {
        let mut args = vec!["--plot-type", plot_type];
        args.extend_from_slice(extra);
        let plain = svg_plot("multi-groups", &coal, &args, &directory, plot_type);
        assert!(has(&plain, "Core"), "{plot_type}");
        assert!(!has(&plain, "Core (8)"), "{plot_type}");
        args.push("--group-sizes");
        let name = format!("{plot_type}-sized");
        let sized = svg_plot("multi-groups", &coal, &args, &directory, &name);
        assert!(has(&sized, "Core (8)"), "{plot_type}");
        assert!(has(&sized, "Produced water (15)"), "{plot_type}");
    }
    // Two groups: the legend of the extended error bar plot and the
    // titles of the scatter plot's axes.
    let two = [
        "--profile",
        "examples/CoalSeamGas/coal.spf.gz",
        "--metadata",
        "examples/CoalSeamGas/coal.metadata.tsv",
        "--field",
        "Environment",
        "--group1",
        "Core",
        "--group2",
        "Produced water",
        "--profile-level",
        "Phylum",
    ];
    let bars = svg_plot(
        "two-groups",
        &two,
        &["--plot-legend", "below", "--group-sizes"],
        &directory,
        "error-bar-sized",
    );
    assert!(has(&bars, "Core (8)") && has(&bars, "Produced water (15)"));
    let scatter = svg_plot(
        "two-groups",
        &two,
        &["--plot-type", "scatter", "--group-sizes"],
        &directory,
        "scatter-sized",
    );
    assert!(has(&scatter, "Core (8) (%)") && has(&scatter, "Produced water (15) (%)"));

    // The heatmap of groups gives the sizes unless told not to.
    let groups = ["--plot-type", "group-heatmap"];
    let sized = svg_plot("multi-groups", &coal, &groups, &directory, "groups");
    assert!(has(&sized, "Core (8)"));
    let plain = svg_plot(
        "multi-groups",
        &coal,
        &["--plot-type", "group-heatmap", "--no-group-sizes"],
        &directory,
        "groups-plain",
    );
    assert!(has(&plain, "Core") && !has(&plain, "Core (8)"));
    // So does the map.
    let places = [
        "--profile",
        "examples/EnterotypesArumugam/Enterotypes.profile.spf",
        "--metadata",
        "examples/EnterotypesArumugam/Enterotypes.metadata.locations.tsv",
        "--field",
        "Enterotype",
    ];
    let sized = svg_plot(
        "multi-groups",
        &places,
        &["--plot-type", "map"],
        &directory,
        "map",
    );
    assert!(sized.contains(">Enterotype 1 (") && !has(&sized, "Enterotype 1"));
    let plain = svg_plot(
        "multi-groups",
        &places,
        &["--plot-type", "map", "--no-group-sizes"],
        &directory,
        "map-plain",
    );
    assert!(has(&plain, "Enterotype 1") && !plain.contains(">Enterotype 1 ("));
    // The two cannot both be asked for.
    let mut both = with(
        "multi-groups",
        &coal,
        &["--plot-type", "box", "--group-sizes", "--no-group-sizes"],
    );
    let path = directory.join("both.svg");
    both.extend_from_slice(&["--plot", path.to_str().unwrap()]);
    assert!(failure(&both).contains("--no-group-sizes"));
    let _ = fs::remove_dir_all(&directory);
}

/// The effect size of several groups goes with the test, and the table
/// names it (STAMP v2 headed its eta-squared "Effect size").
#[test]
fn the_effect_size_of_multiple_groups_is_named_for_its_test() {
    for (test, heading) in [
        ("anova", "Eta-squared"),
        ("welch-anova", "Eta-squared"),
        ("kruskal-wallis", "Eta-squared (H)"),
        ("chi-square-presence", "Cram\u{e9}r's V"),
    ] {
        let table = Table::parse(&stdout(&with(
            "multi-groups",
            &ENTEROTYPES,
            &["--test", test],
        )));
        let column = table.column(heading);
        assert!(!table.headings.iter().any(|h| h == "Effect size"), "{test}");
        // One effect size column, after the corrected p-values.
        assert_eq!(table.headings[column - 1], "p-values (corrected)", "{test}");
        assert_eq!(table.headings[column + 1], "Note", "{test}");
        let values: Vec<f64> = table
            .rows
            .iter()
            .map(|r| r[column].parse().unwrap())
            .collect();
        assert!(values.iter().any(|v| *v > 0.0), "{test}");
        assert!(
            values.iter().all(|v| v.is_nan() || (0.0..=1.0).contains(v)),
            "{test}"
        );
    }
    // The least effect size kept is of the measure of the test.
    let kept = |test: &str| -> usize {
        Table::parse(&stdout(&with(
            "multi-groups",
            &ENTEROTYPES,
            &["--test", test, "--min-effect-size", "0.5"],
        )))
        .rows
        .len()
    };
    assert!(kept("kruskal-wallis") < kept("anova"));
}

#[test]
fn biom_tables_open_directly_and_mothur_points_to_convert() {
    for biom in [
        "tests/data/input_file_formats/BIOM/otu_table.biom.gz",
        "tests/data/input_file_formats/BIOM/otu_table_hdf5.biom.gz",
    ] {
        let path = repo().join(biom);
        let info = stdout(&["info", "--profile", path.to_str().unwrap()]);
        assert!(info.contains("Samples (10):"), "{biom}: {info}");
    }
    let mothur =
        repo().join("tests/data/input_file_formats/mothur/stool.unique.rdp.wang.taxonomy.gz");
    let err = failure(&["info", "--profile", mothur.to_str().unwrap()]);
    assert!(
        err.contains("mothur taxonomy file") && err.contains("stamp-cli convert mothur"),
        "{err}"
    );
}
