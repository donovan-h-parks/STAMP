//! The analyses that share their work among threads give exactly the same
//! results on one thread as on several, random numbers included: each
//! feature or permutation draws on a stream of its own, and the pieces are
//! put together in order. Run on the glacier-fed streams of `examples`
//! (158 samples, their 537 families).

use std::sync::Arc;

use stamp_core::stats::adjusted::Covariates;
use stamp_core::stats::ci::SampleCi;
use stamp_core::stats::community::{mantel, pairwise_permanova, CommunityTest};
use stamp_core::stats::community_analysis::{
    community_analysis, CommunityDesign, CommunitySettings,
};
use stamp_core::stats::constrained::{cca, db_rda, Values, Variable};
use stamp_core::stats::correction::Correction;
use stamp_core::stats::correlation::CorrelationMethod;
use stamp_core::stats::diversity::{distances, CommunityTable, Distance, Normalisation};
use stamp_core::stats::multi_group::MultiGroupTest;
use stamp_core::stats::parallel::{thread_pool, with_pool};
use stamp_core::stats::permanova::{permanova_model, Term};
use stamp_core::stats::results::{
    run_correlation_analysis, run_group_analysis, run_multi_group_analysis, run_sample_analysis,
    CorrelationAnalysis, GroupAnalysis, MultiGroupAnalysis, SampleAnalysis, Transform,
};
use stamp_core::stats::two_group::GroupTest;
use stamp_core::stats::two_sample::SampleTest;
use stamp_core::stats::{rng_from_seed, StatsSettings, TestType};
use stamp_core::{Metadata, ProfileTree, SecondGroup, Unclassified};

const LEVEL: &str = "Family";
const UNCLASSIFIED: Unclassified = Unclassified::ProportionsOnly;

fn glacier() -> (ProfileTree, Metadata) {
    let read = |name: &str| {
        let path = format!(
            "{}/../../examples/GlacierFedStreams/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        // The profile is kept gzip-compressed.
        stamp_core::text::decode(&stamp_core::text::decompress(&bytes).unwrap()).into_owned()
    };
    let tree = ProfileTree::read(&read("glacier_streams.spf.gz")).unwrap();
    let (metadata, _) = Metadata::read(&read("glacier_streams.metadata.tsv"), &tree).unwrap();
    (tree, metadata)
}

/// `run` on one thread, and the same on 2, 3 and 8 threads (in a pool
/// it runs in, and in one it hands its work to), which must equal it. The
/// results are compared as written out in full (`{:?}`), which tells every
/// number apart that differs (in sign of zero too) and takes `NaN` as equal
/// to itself.
fn same_on_any_threads<T: std::fmt::Debug + Send>(
    what: &str,
    run: impl Fn() -> T + Sync + Send,
) -> T {
    let one = thread_pool(1).install(&run);
    let written = format!("{one:?}");
    for threads in [2, 3] {
        let other = format!("{:?}", thread_pool(threads).install(&run));
        assert!(
            other == written,
            "{what}: {threads} threads differ from one"
        );
    }
    let pool = Arc::new(thread_pool(8));
    let other = format!("{:?}", with_pool(&pool, &run));
    assert!(
        other == written,
        "{what}: 8 threads, given, differ from one"
    );
    one
}

/// Settings with few replicates, which keep the test quick.
fn settings() -> StatsSettings {
    StatsSettings {
        replicates: 200,
        ..StatsSettings::default()
    }
}

#[test]
fn feature_tests_are_the_same_on_any_number_of_threads() {
    let (tree, metadata) = glacier();
    let settings = settings();

    let samples = tree
        .sample_profile("GL5_DN", "GL5_UP", None, LEVEL, UNCLASSIFIED)
        .unwrap();
    for test in [
        SampleTest::Bootstrap,
        SampleTest::Permutation,
        SampleTest::Fisher,
    ] {
        let analysis = SampleAnalysis {
            test,
            test_type: TestType::TwoSided,
            ci_method: SampleCi::NewcombeWilson,
            coverage: 0.95,
            correction: Correction::Storey,
        };
        same_on_any_threads(&format!("{test:?}"), || {
            run_sample_analysis(
                &samples,
                analysis,
                &settings,
                &mut rng_from_seed(4),
                &mut |_, _| true,
            )
            .unwrap()
        });
    }

    let reach = metadata.groups("Reach").unwrap();
    let mountains = metadata.groups("Mountain_range").unwrap();
    let two = tree
        .group_profile(
            &reach,
            "Upstream",
            SecondGroup::Named("Downstream"),
            None,
            LEVEL,
            UNCLASSIFIED,
        )
        .unwrap();
    // Groups of fewer than eight samples: White's test pools the null
    // statistics of the features.
    let small = tree
        .group_profile(
            &mountains,
            "Greenland",
            SecondGroup::Named("Rwenzori"),
            None,
            LEVEL,
            UNCLASSIFIED,
        )
        .unwrap();
    // Adjusted for pH, leaving out the samples without it.
    let ph = ["pH".to_string()];
    let (kept, left_out) = metadata.leave_out_missing(&ph);
    let mut adjusted = tree
        .group_profile(
            &kept.groups("Reach").unwrap(),
            "Upstream",
            SecondGroup::Named("Downstream"),
            None,
            LEVEL,
            UNCLASSIFIED,
        )
        .unwrap();
    adjusted.covariates = Covariates::from_metadata(&kept, &ph, &adjusted.profile.sample_names)
        .unwrap()
        .with_left_out(left_out.len());
    let cases = [
        (&two, GroupTest::Welch, Transform::CentredLogRatio),
        (&two, GroupTest::MannWhitney, Transform::None),
        (&two, GroupTest::White, Transform::None),
        (&small, GroupTest::White, Transform::None),
        (&two, GroupTest::FisherPresence, Transform::None),
        (&adjusted, GroupTest::TTest, Transform::None),
        (&adjusted, GroupTest::MannWhitney, Transform::None),
    ];
    for (profile, test, transform) in cases {
        let analysis = GroupAnalysis {
            test,
            test_type: TestType::TwoSided,
            coverage: 0.95,
            correction: Correction::BenjaminiHochberg,
            transform,
        };
        let results = same_on_any_threads(&format!("{test:?}"), || {
            run_group_analysis(
                profile,
                analysis,
                &settings,
                &mut rng_from_seed(4),
                &mut |_, _| true,
            )
            .unwrap()
        });
        assert_eq!(results.rows.len(), profile.profile.features().len());
    }

    let several = tree
        .multi_group_profile(&mountains, None, None, LEVEL, UNCLASSIFIED)
        .unwrap();
    for test in [MultiGroupTest::Anova, MultiGroupTest::KruskalWallis] {
        let analysis = MultiGroupAnalysis {
            test,
            correction: Correction::Storey,
            transform: Transform::None,
        };
        same_on_any_threads(&format!("{test:?}"), || {
            run_multi_group_analysis(&several, analysis, &mut rng_from_seed(4), &mut |_, _| true)
                .unwrap()
        });
    }

    let latitude = tree
        .correlation_profile(&metadata, "Latitude", None, LEVEL, UNCLASSIFIED)
        .unwrap();
    let analysis = CorrelationAnalysis {
        method: CorrelationMethod::Spearman,
        correction: Correction::BenjaminiHochberg,
    };
    same_on_any_threads("correlation", || {
        run_correlation_analysis(&latitude, analysis, &mut rng_from_seed(4), &mut |_, _| true)
            .unwrap()
    });
}

#[test]
fn community_tests_are_the_same_on_any_number_of_threads() {
    let (tree, metadata) = glacier();
    let mountains = metadata.groups("Mountain_range").unwrap();
    let several = tree
        .multi_group_profile(&mountains, None, None, LEVEL, UNCLASSIFIED)
        .unwrap();
    let profile = &several.profile;
    let table =
        CommunityTable::new(profile, Normalisation::Proportions, &mut rng_from_seed(1)).unwrap();
    let matrix = same_on_any_threads("distances", || {
        distances(&table.dense_abundances(), Distance::BrayCurtis)
    });
    let of_sample: Vec<usize> = several
        .group_sizes()
        .iter()
        .enumerate()
        .flat_map(|(group, &size)| std::iter::repeat_n(group, size))
        .collect();

    for test in CommunityTest::ALL {
        same_on_any_threads(test.name(), || {
            test.run(&matrix, &of_sample, 199, &mut rng_from_seed(7))
        });
    }
    // Within blocks: samples 2k and 2k + 1 together.
    let blocks: Vec<usize> = (0..of_sample.len()).map(|i| i / 2).collect();
    same_on_any_threads("PERMANOVA within blocks", || {
        let mut run =
            CommunityTest::Permanova.start_within(&matrix, &of_sample, 199, None, Some(&blocks));
        run.advance(&mut rng_from_seed(7), &mut |_, _| {
            stamp_core::stats::results::Control::Continue
        })
    });
    same_on_any_threads("pairwise PERMANOVA", || {
        pairwise_permanova(&matrix, &of_sample, 99, &mut rng_from_seed(7))
    });

    let latitude: Vec<f64> = profile
        .sample_names
        .iter()
        .map(|sample| {
            metadata
                .value(sample, "Latitude")
                .and_then(|v| v.parse().ok())
                .unwrap()
        })
        .collect();
    let differences =
        stamp_core::stats::diversity::DistanceMatrix::from_fn(latitude.len(), |i, j| {
            (latitude[i] - latitude[j]).abs()
        });
    for method in [CorrelationMethod::Pearson, CorrelationMethod::Spearman] {
        same_on_any_threads("Mantel", || {
            mantel(&differences, &matrix, method, 199, &mut rng_from_seed(7))
        });
    }

    let group_columns: Vec<Vec<f64>> = (1..several.group_sizes().len())
        .map(|g| {
            of_sample
                .iter()
                .map(|&s| f64::from(u8::from(s == g)))
                .collect()
        })
        .collect();
    let terms = vec![
        Term {
            name: "Mountain_range".to_string(),
            columns: group_columns,
        },
        Term {
            name: "Latitude".to_string(),
            columns: vec![latitude.clone()],
        },
    ];
    let model = same_on_any_threads("multi-factor PERMANOVA", || {
        permanova_model(&matrix, terms.clone(), 199, &mut rng_from_seed(7))
    });
    assert!(model.is_ok());

    let variables = [
        Variable {
            name: "Mountain_range".to_string(),
            values: Values::Categories(
                of_sample
                    .iter()
                    .map(|&g| several.group_names[g].clone())
                    .collect(),
            ),
        },
        Variable {
            name: "Latitude".to_string(),
            values: Values::Numbers(latitude.clone()),
        },
    ];
    let rda = db_rda(&matrix, &variables, 2).unwrap();
    let tests = same_on_any_threads("db-RDA", || rda.tests(99, &mut rng_from_seed(7)));
    assert_eq!(tests.unwrap().variables.len(), 2);
    let ca = cca(&table.dense_abundances(), &variables, 2).unwrap();
    let tests = same_on_any_threads("CCA", || ca.tests(99, &mut rng_from_seed(7)));
    assert_eq!(tests.unwrap().variables.len(), 2);

    // The whole analysis, as the GUI and the command line run it.
    let settings = CommunitySettings {
        permutations: 99,
        ..CommunitySettings::default()
    };
    let design = CommunityDesign::groups(
        "Mountain_range",
        several.group_names.clone(),
        of_sample.clone(),
    );
    same_on_any_threads("community analysis", || {
        community_analysis(
            &table,
            design.clone(),
            Covariates::none(),
            settings,
            rng_from_seed(7),
        )
    });
}

/// ANCOM shares its features among the threads: through the ANOVA shortcut
/// (blocks of features) and through the p-value of every pair (one feature
/// at a time), on the families present in at least 10% of the samples.
#[test]
fn ancom_is_the_same_on_any_number_of_threads() {
    use stamp_core::stats::ancom::{ancom, Detection, DEFAULT_MIN_PREVALENCE};
    let (tree, metadata) = glacier();
    let mountains = metadata.groups("Mountain_range").unwrap();
    let several = tree
        .multi_group_profile(&mountains, None, None, LEVEL, UNCLASSIFIED)
        .unwrap();
    let samples = several.profile.counts_by_sample();
    let groups: Vec<usize> = several
        .group_sizes()
        .iter()
        .enumerate()
        .flat_map(|(group, &size)| std::iter::repeat_n(group, size))
        .collect();
    for test in [MultiGroupTest::Anova, MultiGroupTest::KruskalWallis] {
        let result = same_on_any_threads(test.name(), || {
            ancom(
                &samples,
                &groups,
                test,
                0.05,
                Detection::Share70,
                DEFAULT_MIN_PREVALENCE,
            )
            .unwrap()
        });
        assert!(result.left_out() > 0 && result.rows.len() > 100, "{test:?}");
    }
}
