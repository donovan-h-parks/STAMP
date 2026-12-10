//! The community analysis: tests of whole communities rather than of each
//! feature. For groups of samples: PERMANOVA, ANOSIM and PERMDISP of all the
//! groups and of every pair of them, and a test of each alpha diversity
//! measure between the groups. For a numeric metadata field: the Mantel
//! test of the distances against the differences in the field, and the
//! correlation of each diversity measure with it. With covariates, a
//! multi-factor PERMANOVA tests the groups (or the field) and each covariate
//! given the others, and the diversity tests are adjusted.
//!
//! [`CommunityAnalysisRun`] carries it out a piece at a time. Random
//! numbers are drawn in a fixed order (the tests of all the groups, then the
//! pairwise tests, then the multi-factor PERMANOVA; or the Mantel test, then
//! the multi-factor PERMANOVA), so the outcome does not depend on where it
//! pauses.

use super::adjusted::{AdjustedMethod, Covariates, Design, PARTIAL_CORRELATION};
use super::community::{
    permanova_r2, CommunityTest, MantelRun, PairwiseRun, PermutationRun, PermutationTest,
};
use super::correlation::{correlation_p_value, CorrelationMethod};
use super::diversity::Normalisation;
use super::diversity::{AlphaMetric, CommunityTable, Distance, DistanceMatrix, DistanceRun};
use super::multi_group::{h_and_effect_size, MultiGroupEffectSize, MultiGroupTest};
use super::permanova::{MarginalTest, ModelRun, ModelTests, Term};
use super::post_hoc::PostHocTest;
use super::results::{Control, Step};
use super::two_group::GroupTest;
use super::StampRng;

/// The test of a difference in alpha diversity between groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DiversityTest {
    /// The Mann-Whitney U test (two groups) or the Kruskal-Wallis H test.
    Rank,
    /// The t-test (two groups) or ANOVA.
    Means,
    /// Welch's t-test (two groups) or Welch's ANOVA.
    Welch,
}

impl DiversityTest {
    pub const ALL: [DiversityTest; 3] = [
        DiversityTest::Rank,
        DiversityTest::Means,
        DiversityTest::Welch,
    ];

    /// The test for two groups.
    pub fn two_groups(self) -> GroupTest {
        match self {
            DiversityTest::Rank => GroupTest::MannWhitney,
            DiversityTest::Means => GroupTest::TTest,
            DiversityTest::Welch => GroupTest::Welch,
        }
    }

    /// The test for more than two groups.
    pub fn multiple_groups(self) -> MultiGroupTest {
        match self {
            DiversityTest::Rank => MultiGroupTest::KruskalWallis,
            DiversityTest::Means => MultiGroupTest::Anova,
            DiversityTest::Welch => MultiGroupTest::WelchAnova,
        }
    }

    /// Its name for `groups` groups.
    pub fn name(self, groups: usize) -> &'static str {
        if groups == 2 {
            self.two_groups().name()
        } else {
            self.multiple_groups().name()
        }
    }

    /// The post-hoc test that compares each pair of groups after this test
    /// of more than two: Dunn's test after the Kruskal-Wallis test,
    /// Tukey-Kramer after ANOVA and Games-Howell after Welch's ANOVA, each
    /// the usual companion of its test; for groups matched by subject
    /// (`matched`, tested by the Friedman test whichever is chosen), the
    /// Wilcoxon signed-rank test of each pair corrected by Holm's method.
    /// The alpha diversity plot draws its brackets with it.
    pub fn post_hoc(self, matched: bool) -> PostHocTest {
        if matched {
            return PostHocTest::WilcoxonHolm;
        }
        match self {
            DiversityTest::Rank => PostHocTest::Dunn,
            DiversityTest::Means => PostHocTest::TukeyKramer,
            DiversityTest::Welch => PostHocTest::GamesHowell,
        }
    }

    /// Its name for `groups` groups whose samples are paired or matched by
    /// subject: the Wilcoxon signed-rank test or the paired t-test for two
    /// groups (Welch's test has no paired form of its own: the paired
    /// t-test), and the Friedman test for more, whichever is chosen.
    pub fn paired_name(self, groups: usize) -> &'static str {
        if groups == 2 {
            self.two_groups().paired_form().name()
        } else {
            MultiGroupTest::Friedman.name()
        }
    }

    /// Its name for two groups and for more, as one choice: "Mann-Whitney
    /// U test / Kruskal-Wallis H test".
    pub fn long_name(self) -> String {
        format!(
            "{} / {}",
            self.two_groups().name(),
            self.multiple_groups().name()
        )
    }
}

/// The fewest and most permutations of the community tests that the
/// window and the assistant accept: as many as the bootstrap replicates of
/// the confidence intervals, less one, so that the smallest p-value is one
/// in a million. The command line takes any number from one.
pub const PERMUTATIONS: std::ops::RangeInclusive<usize> = 9..=999_999;

/// [`PERMUTATIONS`] in words, for hover texts and messages: "9 to 999,999".
pub fn permutations_range_text() -> String {
    let group = |n: usize| {
        let digits = n.to_string();
        let mut text = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                text.push(',');
            }
            text.push(c);
        }
        text
    };
    format!(
        "{} to {}",
        group(*PERMUTATIONS.start()),
        group(*PERMUTATIONS.end())
    )
}

/// What the community analysis is run with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CommunitySettings {
    /// The distance between samples of the tests of composition.
    pub distance: Distance,
    /// How samples are made comparable before distances and diversity are
    /// measured.
    pub normalisation: Normalisation,
    /// Permutations of each permutation test.
    pub permutations: usize,
    /// The test of diversity between groups.
    pub diversity_test: DiversityTest,
    /// The correlation of the Mantel test and of diversity with a numeric
    /// field.
    pub correlation: CorrelationMethod,
}

impl Default for CommunitySettings {
    fn default() -> Self {
        CommunitySettings {
            distance: Distance::BrayCurtis,
            normalisation: Normalisation::Proportions,
            permutations: 999,
            diversity_test: DiversityTest::Rank,
            correlation: CorrelationMethod::Spearman,
        }
    }
}

/// What the samples are compared by.
#[derive(Debug, Clone, PartialEq)]
pub enum CommunityDesign {
    /// Groups: `of_sample[i]` is the group of sample `i`, an index into
    /// `names`. `field` is the metadata field that defines them. For paired
    /// or matched groups, `subjects[i]` is the subject sample `i` came
    /// from, numbered from zero, each subject having one sample in every
    /// group: the tests then compare the groups within subjects.
    Groups {
        field: String,
        names: Vec<String>,
        of_sample: Vec<usize>,
        subjects: Option<Vec<usize>>,
    },
    /// A number for each sample, from the metadata field `field`.
    Numeric { field: String, values: Vec<f64> },
}

impl CommunityDesign {
    /// The metadata field of the design.
    pub fn field(&self) -> &str {
        match self {
            CommunityDesign::Groups { field, .. } | CommunityDesign::Numeric { field, .. } => field,
        }
    }

    /// Groups that are not paired.
    pub fn groups(field: &str, names: Vec<String>, of_sample: Vec<usize>) -> CommunityDesign {
        CommunityDesign::Groups {
            field: field.to_string(),
            names,
            of_sample,
            subjects: None,
        }
    }

    /// The subject of each sample, for paired or matched groups.
    pub fn subjects(&self) -> Option<&[usize]> {
        match self {
            CommunityDesign::Groups { subjects, .. } => subjects.as_deref(),
            CommunityDesign::Numeric { .. } => None,
        }
    }

    /// The groups with samples, renumbered from zero in their order, and
    /// the group of each sample in that numbering.
    fn dense_groups(&self) -> (Vec<String>, Vec<usize>) {
        let CommunityDesign::Groups {
            names, of_sample, ..
        } = self
        else {
            return (Vec::new(), Vec::new());
        };
        let mut used: Vec<usize> = of_sample.clone();
        used.sort_unstable();
        used.dedup();
        let renumbered = of_sample
            .iter()
            .map(|g| used.iter().position(|u| u == g).unwrap_or(0))
            .collect();
        (used.iter().map(|&g| names[g].clone()).collect(), renumbered)
    }
}

/// A test of all the groups.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupsTest {
    pub test: CommunityTest,
    pub result: PermutationTest,
    /// For PERMANOVA, the share of the variation the groups account for.
    pub r2: Option<f64>,
}

/// A test between two of the groups.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairTest {
    /// The two groups, as indices into [`CommunityResults::groups`].
    pub first: usize,
    pub second: usize,
    pub test: CommunityTest,
    pub result: PermutationTest,
    /// The p-value corrected by Holm's method for the number of pairs.
    pub p_value_corrected: f64,
    /// For PERMANOVA, the share of the variation of the two groups' samples
    /// that the grouping accounts for.
    pub r2: Option<f64>,
}

/// The test of one alpha diversity measure.
#[derive(Debug, Clone, PartialEq)]
pub struct DiversityResult {
    pub metric: AlphaMetric,
    /// The test that was run, as named in results ("Kruskal-Wallis H test",
    /// "Linear model, adjusted for Age").
    pub test: String,
    /// The statistic the test reports, with its name: the coefficient of
    /// a correlation, or the H of the Kruskal-Wallis H test.
    pub statistic: Option<(&'static str, f64)>,
    /// Beside the H of the Kruskal-Wallis H test, the eta-squared computed
    /// from it ([`MultiGroupEffectSize::EtaSquaredH`], the effect size of
    /// that test of a feature too), where it is defined.
    pub eta_squared_h: Option<f64>,
    /// `NaN` if the test could not be run (see `note`).
    pub p_value: f64,
    /// Why the test could not be run or is unreliable, if it is.
    pub note: String,
}

/// What the community analysis finds.
#[derive(Debug, Clone, PartialEq)]
pub struct CommunityResults {
    pub settings: CommunitySettings,
    /// The metadata field of the design.
    pub field: String,
    pub samples: usize,
    /// The depth the samples were rarefied to, if they were.
    pub depth: Option<u64>,
    /// The number of samples with nothing in them (which rarefying leaves
    /// empty).
    pub empty_samples: usize,
    /// The groups compared, those with samples (empty for a numeric field).
    pub groups: Vec<String>,
    /// The distances between the samples.
    pub distances: DistanceMatrix,
    /// PERMANOVA, ANOSIM and PERMDISP of all the groups.
    pub tests: Vec<GroupsTest>,
    /// The same tests between every pair of groups, when there are more
    /// than two.
    pub pairwise: Vec<PairTest>,
    /// The Mantel test of the distances against the differences in the
    /// numeric field.
    pub mantel: Option<PermutationTest>,
    /// The multi-factor PERMANOVA, when there are covariates; `Err` holds
    /// why it cannot be run (the variables take every degree of freedom of
    /// the samples, or fit them exactly).
    pub model: Option<Result<ModelTests, String>>,
    pub diversity: Vec<DiversityResult>,
    /// The value of each diversity measure ([`AlphaMetric::ALL`]) for each
    /// sample, which the diversity tests were run on.
    pub alpha: Vec<Vec<f64>>,
    /// The covariates, and the samples of the analysis left out for want of
    /// a value.
    pub adjusted_for: Vec<String>,
    pub left_out: usize,
    /// For paired or matched groups, the number of subjects: the groups
    /// were then permuted only within subjects, and diversity compared
    /// within them.
    pub subjects: Option<usize>,
}

impl CommunitySettings {
    /// True if `other` asks for the same distances and permutation tests of
    /// a design: the settings may differ in the diversity test, and for
    /// groups in the correlation, which only the tests of diversity use
    /// (see [`CommunityResults::with_diversity_tests`]).
    pub fn same_permutation_tests(&self, other: &CommunitySettings, numeric: bool) -> bool {
        self.distance == other.distance
            && self.normalisation == other.normalisation
            && self.permutations == other.permutations
            && (!numeric || self.correlation == other.correlation)
    }
}

impl DiversityResult {
    /// The H statistic of the Kruskal-Wallis H test and the eta-squared
    /// from it, each as it is written before the p-value of the test (see
    /// [`h_and_effect_size`]); empty for any other test.
    pub fn statistics(&self) -> Vec<String> {
        match self.statistic {
            Some(("H", h)) => h_and_effect_size(h, self.eta_squared_h.unwrap_or(f64::NAN)),
            _ => Vec::new(),
        }
    }
}

impl CommunityResults {
    /// The post-hoc test that compares the pairs of groups after the tests
    /// of diversity, as the alpha diversity plot draws them between its
    /// groups ([`DiversityTest::post_hoc`]); `None` for fewer than three
    /// groups, which have no pairs beyond the test itself.
    pub fn post_hoc(&self) -> Option<PostHocTest> {
        (self.groups.len() > 2).then(|| {
            self.settings
                .diversity_test
                .post_hoc(self.subjects.is_some())
        })
    }

    /// The same results with the tests of diversity run by other settings
    /// (which must ask for the same permutation tests: see
    /// [`CommunitySettings::same_permutation_tests`]), so that choosing
    /// another diversity test does not make every permutation again.
    pub fn with_diversity_tests(
        &self,
        design: &CommunityDesign,
        covariates: &Covariates,
        settings: CommunitySettings,
    ) -> CommunityResults {
        CommunityResults {
            settings,
            diversity: AlphaMetric::ALL
                .iter()
                .zip(&self.alpha)
                .map(|(&metric, values)| {
                    diversity_test(metric, values, design, covariates, &settings)
                })
                .collect(),
            ..self.clone()
        }
    }

    /// The test of all the groups by `test`, if it was run.
    pub fn groups_test(&self, test: CommunityTest) -> Option<&GroupsTest> {
        self.tests.iter().find(|t| t.test == test)
    }

    /// The diversity test of `metric`.
    pub fn diversity_of(&self, metric: AlphaMetric) -> Option<&DiversityResult> {
        self.diversity.iter().find(|d| d.metric == metric)
    }

    /// Why each test that was refused for the data was not run: the tests
    /// of all the groups, of each pair of groups ("A vs B: ..."), and the
    /// multi-factor PERMANOVA.
    pub fn refusals(&self) -> Vec<String> {
        let groups = self
            .tests
            .iter()
            .filter_map(|t| t.result.refused.map(str::to_string));
        let pairs = self.pairwise.iter().filter_map(|p| {
            p.result.refused.map(|refusal| {
                format!(
                    "{} vs {}: {refusal}",
                    self.groups[p.first], self.groups[p.second]
                )
            })
        });
        let model = self.model.iter().filter_map(|m| m.as_ref().err().cloned());
        groups.chain(pairs).chain(model).collect()
    }
}

/// The value of an alpha diversity measure for each sample of a table.
pub fn alpha_values(table: &CommunityTable, metric: AlphaMetric) -> Vec<f64> {
    // Each sample on its own, on as many threads as there are.
    super::parallel::map(table.abundances.len(), |sample| {
        metric.value(&table.alpha_abundances(sample))
    })
}

/// Why a diversity measure has no values: Chao1 of fractional abundances.
pub const CHAO1_NEEDS_COUNTS: &str =
    "The Chao1 estimate needs counts of sequences, and this profile holds fractional values";

/// The test of a difference in diversity (`values`, one per sample) by the
/// design, adjusted for the covariates if there are any. `metric` only
/// labels the result.
pub fn diversity_test(
    metric: AlphaMetric,
    values: &[f64],
    design: &CommunityDesign,
    covariates: &Covariates,
    settings: &CommunitySettings,
) -> DiversityResult {
    let mut result = DiversityResult {
        metric,
        test: String::new(),
        statistic: None,
        eta_squared_h: None,
        p_value: f64::NAN,
        note: String::new(),
    };
    let adjusted = |name: &str| {
        covariates
            .adjustment(AdjustedMethod::LinearModel)
            .named(name)
    };
    if values.iter().any(|v| v.is_nan()) {
        result.test = match design {
            CommunityDesign::Groups { .. } => {
                // The test that would have run: paired if the groups are,
                // and the adjusted method if there are covariates.
                let groups = design.dense_groups().0.len();
                match design.subjects() {
                    Some(_) => settings.diversity_test.paired_name(groups).to_string(),
                    None if covariates.is_empty() => {
                        settings.diversity_test.name(groups).to_string()
                    }
                    None => {
                        let method = match settings.diversity_test {
                            DiversityTest::Rank => AdjustedMethod::rank_based(
                                covariates.strata().is_some(),
                                groups == 2,
                            ),
                            DiversityTest::Means | DiversityTest::Welch => {
                                AdjustedMethod::LinearModel
                            }
                        };
                        covariates.adjustment(method).test_name()
                    }
                }
            }
            // With covariates the partial correlation would have run, as
            // below.
            CommunityDesign::Numeric { .. } if covariates.is_empty() => {
                settings.correlation.name().to_string()
            }
            CommunityDesign::Numeric { .. } => adjusted(PARTIAL_CORRELATION),
        };
        result.note = CHAO1_NEEDS_COUNTS.to_string();
        return result;
    }
    match design {
        CommunityDesign::Groups { .. } => {
            let (names, groups) = design.dense_groups();
            let count = names.len();
            result.test = settings.diversity_test.name(count).to_string();
            if count < 2 {
                result.note = "Needs at least two groups".to_string();
                return result;
            }
            if let Some(subjects) = design.subjects() {
                // Paired or matched groups: the values of each group in the
                // order of the subjects, compared within subjects.
                result.test = settings.diversity_test.paired_name(count).to_string();
                let members: Vec<Vec<f64>> = (0..count)
                    .map(|g| {
                        let mut of_group: Vec<(usize, f64)> = (0..values.len())
                            .filter(|&i| groups[i] == g)
                            .map(|i| (subjects[i], values[i]))
                            .collect();
                        of_group.sort_by_key(|(subject, _)| *subject);
                        of_group.into_iter().map(|(_, value)| value).collect()
                    })
                    .collect();
                if members.windows(2).any(|w| w[0].len() != w[1].len()) {
                    result.note = "The groups do not hold one sample of every subject".to_string();
                    return result;
                }
                if count == 2 {
                    let (a, b) = (&members[0], &members[1]);
                    match settings.diversity_test {
                        DiversityTest::Rank => {
                            result.p_value = GroupTest::WilcoxonSignedRank
                                .p_values(a, b)
                                .map_or(f64::NAN, |(_, two_sided)| two_sided);
                        }
                        DiversityTest::Means | DiversityTest::Welch => {
                            let outcome = super::two_group::paired_t(a, b, 0.95);
                            result.p_value = outcome.two_sided;
                            result.note = outcome.note.to_string();
                        }
                    }
                } else {
                    let slices: Vec<&[f64]> = members.iter().map(Vec::as_slice).collect();
                    let (p, note) = MultiGroupTest::Friedman.run(&slices);
                    result.p_value = p;
                    result.note = match (settings.diversity_test, note) {
                        (DiversityTest::Rank, note) => note.to_string(),
                        // ANOVA has no form for matched groups here.
                        (other, "") => format!(
                            "Matched groups: in place of {}",
                            other.multiple_groups().name()
                        ),
                        (_, note) => note.to_string(),
                    };
                }
                return result;
            }
            if covariates.is_empty() {
                let members: Vec<Vec<f64>> = (0..count)
                    .map(|g| {
                        values
                            .iter()
                            .zip(&groups)
                            .filter(|(_, &s)| s == g)
                            .map(|(&v, _)| v)
                            .collect()
                    })
                    .collect();
                if count == 2 {
                    let (a, b) = (&members[0], &members[1]);
                    // The t-tests say when a group is too small for them.
                    let (p, note) = match settings.diversity_test {
                        DiversityTest::Means => {
                            let outcome = super::two_group::t_test(a, b, 0.95);
                            (outcome.two_sided, outcome.note)
                        }
                        DiversityTest::Welch => {
                            let outcome = super::two_group::welch(a, b, 0.95);
                            (outcome.two_sided, outcome.note)
                        }
                        DiversityTest::Rank => (
                            GroupTest::MannWhitney
                                .p_values(a, b)
                                .map_or(f64::NAN, |(_, two_sided)| two_sided),
                            "",
                        ),
                    };
                    result.p_value = p;
                    result.note = note.to_string();
                } else {
                    let slices: Vec<&[f64]> = members.iter().map(Vec::as_slice).collect();
                    let ((p, note), h) = settings
                        .diversity_test
                        .multiple_groups()
                        .run_with_statistic(&slices);
                    result.p_value = p;
                    result.note = note.to_string();
                    // The Kruskal-Wallis H test alone is shown with its
                    // statistic and effect size.
                    if let (DiversityTest::Rank, Some(h)) = (settings.diversity_test, h) {
                        result.statistic = Some(("H", h));
                        result.eta_squared_h = Some(
                            MultiGroupEffectSize::EtaSquaredH.from_statistic(&slices, Some(h)),
                        )
                        .filter(|eta| !eta.is_nan());
                    }
                }
                return result;
            }
            // The adjusted tests take the samples ordered by group.
            let mut order: Vec<usize> = (0..values.len()).collect();
            order.sort_by_key(|&i| groups[i]);
            let sizes: Vec<usize> = (0..count)
                .map(|g| groups.iter().filter(|&&s| s == g).count())
                .collect();
            let covariates = covariates.select(&order);
            let y: Vec<f64> = order.iter().map(|&i| values[i]).collect();
            let model = if count == 2 {
                Design::two_groups(&covariates, sizes[0], y.len())
            } else {
                Design::groups(&covariates, &sizes)
            };
            let (method, p, note) = match settings.diversity_test {
                DiversityTest::Rank => {
                    let method =
                        AdjustedMethod::rank_based(covariates.strata().is_some(), count == 2);
                    let fit = model.rank_test(&y);
                    (method, fit.p_value, fit.note)
                }
                DiversityTest::Means | DiversityTest::Welch => {
                    let fit = model.linear_model(&y);
                    (AdjustedMethod::LinearModel, fit.p_value, fit.note)
                }
            };
            result.test = covariates.adjustment(method).test_name();
            result.p_value = p;
            result.note = note.to_string();
        }
        CommunityDesign::Numeric { values: field, .. } => {
            let method = settings.correlation;
            if covariates.is_empty() {
                result.test = method.name().to_string();
                match method.coefficient(field, values) {
                    Some(r) => {
                        result.statistic = Some((method.coefficient_name(), r));
                        result.p_value = correlation_p_value(r, values.len());
                    }
                    None => {
                        result.note = "No correlation: too few samples, or values that do not vary"
                            .to_string();
                    }
                }
            } else {
                // Only Pearson's correlation has an adjusted form.
                result.test = adjusted(PARTIAL_CORRELATION);
                let fit = Design::numeric(covariates, field).linear_model(values);
                result.statistic = Some(("partial r", fit.partial_r()));
                result.p_value = fit.p_value;
                result.note = fit.note.to_string();
            }
        }
    }
    result
}

/// The terms of a multi-factor PERMANOVA: the design's variable, then the
/// covariates.
fn model_terms(design: &CommunityDesign, covariates: &Covariates) -> Vec<Term> {
    let mut terms = Vec::new();
    match design {
        CommunityDesign::Groups { field, .. } => {
            let (names, groups) = design.dense_groups();
            terms.push(Term {
                name: field.clone(),
                columns: (1..names.len())
                    .map(|g| {
                        groups
                            .iter()
                            .map(|&s| f64::from(u8::from(s == g)))
                            .collect()
                    })
                    .collect(),
            });
        }
        CommunityDesign::Numeric { field, values } => terms.push(Term {
            name: field.clone(),
            columns: vec![values.clone()],
        }),
    }
    terms.extend(
        covariates
            .term_columns()
            .into_iter()
            .map(|(name, columns)| Term { name, columns }),
    );
    terms
}

/// The community analysis carried out a piece at a time (see the module
/// documentation).
pub struct CommunityAnalysisRun {
    design: CommunityDesign,
    covariates: Covariates,
    settings: CommunitySettings,
    depth: Option<u64>,
    samples: usize,
    empty_samples: usize,
    rng: StampRng,
    diversity: Vec<DiversityResult>,
    alpha: Vec<Vec<f64>>,
    distance_run: DistanceRun,
    distances: Option<DistanceMatrix>,
    groups: Vec<String>,
    of_sample: Vec<usize>,
    tests: Vec<GroupsTest>,
    current: Option<PermutationRun>,
    pairwise: Vec<PairTest>,
    pair_run: Option<PairwiseRun>,
    mantel: Option<PermutationTest>,
    mantel_run: Option<MantelRun>,
    model: Option<Result<ModelTests, String>>,
    model_run: Option<ModelRun>,
}

/// The pairwise tests, in the order they are run.
const PAIRWISE: [CommunityTest; 3] = [
    CommunityTest::Permanova,
    CommunityTest::Anosim,
    CommunityTest::Permdisp,
];

impl CommunityAnalysisRun {
    /// The analysis of the samples of `table` (made with the settings'
    /// normalisation) by `design`, adjusted for `covariates` (in the order
    /// of the samples), drawing on `rng` for the permutations.
    pub fn new(
        table: &CommunityTable,
        design: CommunityDesign,
        covariates: Covariates,
        settings: CommunitySettings,
        rng: StampRng,
    ) -> CommunityAnalysisRun {
        let alpha: Vec<Vec<f64>> = AlphaMetric::ALL
            .iter()
            .map(|&metric| alpha_values(table, metric))
            .collect();
        let diversity = AlphaMetric::ALL
            .iter()
            .zip(&alpha)
            .map(|(&metric, values)| {
                diversity_test(metric, values, &design, &covariates, &settings)
            })
            .collect();
        let (groups, of_sample) = design.dense_groups();
        CommunityAnalysisRun {
            covariates,
            depth: table.depth,
            samples: table.abundances.len(),
            empty_samples: table.empty_samples(),
            rng,
            diversity,
            alpha,
            distance_run: table.distance_run(settings.distance),
            distances: None,
            groups,
            of_sample,
            design,
            settings,
            tests: Vec::new(),
            current: None,
            pairwise: Vec::new(),
            pair_run: None,
            mantel: None,
            mantel_run: None,
            model: None,
            model_run: None,
        }
    }

    /// Carry the work further. `pace` is asked before each piece, with what
    /// is being done and how many of how many pieces of it are done (a
    /// total of zero when it cannot be told).
    pub fn advance(
        &mut self,
        pace: &mut dyn FnMut(&str, usize, usize) -> Control,
    ) -> Step<CommunityResults> {
        let permutations = self.settings.permutations;
        if self.distances.is_none() {
            let label = format!("Computing {} distances", self.settings.distance.name());
            match self
                .distance_run
                .advance(&mut |done, total| pace(&label, done, total))
            {
                Step::Done(matrix) => self.distances = Some(matrix),
                Step::Paused => return Step::Paused,
                Step::Cancelled => return Step::Cancelled,
            }
        }
        let Some(matrix) = self.distances.as_ref() else {
            unreachable!("found above");
        };
        match &self.design {
            CommunityDesign::Groups { .. } => {
                while self.tests.len() < CommunityTest::ALL.len() {
                    let test = CommunityTest::ALL[self.tests.len()];
                    if self.current.is_none() {
                        if test == CommunityTest::Permdisp {
                            // Finding the principal coordinates is one piece.
                            match pace("Finding the principal coordinates", 0, 0) {
                                Control::Continue => {}
                                Control::Pause => return Step::Paused,
                                Control::Cancel => return Step::Cancelled,
                            }
                        }
                        self.current = Some(test.start_within(
                            matrix,
                            &self.of_sample,
                            permutations,
                            None,
                            self.design.subjects(),
                        ));
                    }
                    let Some(run) = self.current.as_mut() else {
                        unreachable!("started above");
                    };
                    let result = match run.advance(&mut self.rng, &mut |done, total| {
                        pace(test.name(), done, total)
                    }) {
                        Step::Done(result) => result,
                        Step::Paused => return Step::Paused,
                        Step::Cancelled => return Step::Cancelled,
                    };
                    let r2 = (test == CommunityTest::Permanova && !result.statistic.is_nan())
                        .then(|| permanova_r2(result.statistic, self.samples, self.groups.len()));
                    self.tests.push(GroupsTest { test, result, r2 });
                    self.current = None;
                }
                if self.groups.len() >= 3 {
                    let pairs = self.groups.len() * (self.groups.len() - 1) / 2;
                    while self.pairwise.len() < PAIRWISE.len() * pairs {
                        let test = PAIRWISE[self.pairwise.len() / pairs];
                        let (of_sample, subjects) = (&self.of_sample, self.design.subjects());
                        let run = self.pair_run.get_or_insert_with(|| {
                            PairwiseRun::of(test, of_sample, permutations).within(subjects)
                        });
                        let label = format!("Pairwise {}", test.name());
                        let found = match run.advance(matrix, &mut self.rng, &mut |done, total| {
                            pace(&label, done, total)
                        }) {
                            Step::Done(found) => found,
                            Step::Paused => return Step::Paused,
                            Step::Cancelled => return Step::Cancelled,
                        };
                        let sizes: Vec<usize> = (0..self.groups.len())
                            .map(|g| self.of_sample.iter().filter(|&&s| s == g).count())
                            .collect();
                        self.pairwise.extend(found.into_iter().map(|t| {
                            PairTest {
                                first: t.first,
                                second: t.second,
                                test,
                                result: t.test,
                                p_value_corrected: t.p_value_corrected,
                                r2: (test == CommunityTest::Permanova
                                    && !t.test.statistic.is_nan())
                                .then(|| {
                                    permanova_r2(
                                        t.test.statistic,
                                        sizes[t.first] + sizes[t.second],
                                        2,
                                    )
                                }),
                            }
                        }));
                        self.pair_run = None;
                    }
                }
            }
            CommunityDesign::Numeric { values, .. } => {
                if self.mantel.is_none() {
                    if values.len() < 3 {
                        self.mantel = Some(PermutationTest {
                            statistic: f64::NAN,
                            p_value: f64::NAN,
                            permutations,
                            refused: None,
                        });
                    } else {
                        let method = self.settings.correlation;
                        let run = self.mantel_run.get_or_insert_with(|| {
                            let differences = DistanceMatrix::from_fn(values.len(), |i, j| {
                                (values[i] - values[j]).abs()
                            });
                            MantelRun::new(&differences, matrix, method, permutations)
                        });
                        match run.advance(&mut self.rng, &mut |done, total| {
                            pace("Mantel test", done, total)
                        }) {
                            Step::Done(test) => self.mantel = Some(test),
                            Step::Paused => return Step::Paused,
                            Step::Cancelled => return Step::Cancelled,
                        }
                        self.mantel_run = None;
                    }
                }
            }
        }
        if !self.covariates.is_empty() && self.model.is_none() {
            let (design, covariates) = (&self.design, &self.covariates);
            let run = self.model_run.get_or_insert_with(|| {
                ModelRun::new(matrix, model_terms(design, covariates), permutations)
            });
            // A saturated design says so in its own words; an exact fit of
            // groups in those of the one-way test.
            let saturated = run.saturated();
            match run.advance(&mut self.rng, pace) {
                Step::Done(tests) => {
                    self.model = Some(tests.map_err(|refusal| {
                        if saturated {
                            refusal
                        } else {
                            model_refusal(&self.design, &self.covariates).unwrap_or(refusal)
                        }
                    }))
                }
                Step::Paused => return Step::Paused,
                Step::Cancelled => return Step::Cancelled,
            }
            self.model_run = None;
        }
        let Some(distances) = self.distances.clone() else {
            unreachable!("found above");
        };
        Step::Done(CommunityResults {
            settings: self.settings,
            field: self.design.field().to_string(),
            samples: self.samples,
            depth: self.depth,
            empty_samples: self.empty_samples,
            groups: self.groups.clone(),
            distances,
            tests: self.tests.clone(),
            pairwise: self.pairwise.clone(),
            mantel: self.mantel,
            model: self.model.clone(),
            diversity: self.diversity.clone(),
            alpha: self.alpha.clone(),
            adjusted_for: self.covariates.names().to_vec(),
            left_out: self.covariates.left_out,
            subjects: self.design.subjects().map(|subjects| {
                let mut distinct = subjects.to_vec();
                distinct.sort_unstable();
                distinct.dedup();
                distinct.len()
            }),
        })
    }
}

/// Why the multi-factor PERMANOVA of groups cannot be run, when the groups
/// and covariates fit the samples exactly, in the words of the one-way
/// test ([`crate::stats::community::PERMANOVA_NO_RESIDUAL`]); `None` for a
/// numeric field, whose message is [`ModelRun::refusal`]'s.
fn model_refusal(design: &CommunityDesign, covariates: &Covariates) -> Option<String> {
    let CommunityDesign::Groups { .. } = design else {
        return None;
    };
    let names = covariates.names();
    Some(format!(
        "PERMANOVA cannot be run: the samples do not vary within groups once {} {} taken \
         into account, so there is no residual variation to compare the groups with.",
        super::constrained::names_in_words(names),
        if names.len() == 1 { "is" } else { "are" }
    ))
}

/// [`CommunityAnalysisRun`] carried out in one piece.
pub fn community_analysis(
    table: &CommunityTable,
    design: CommunityDesign,
    covariates: Covariates,
    settings: CommunitySettings,
    rng: StampRng,
) -> CommunityResults {
    let mut run = CommunityAnalysisRun::new(table, design, covariates, settings, rng);
    match run.advance(&mut |_, _, _| Control::Continue) {
        Step::Done(results) => results,
        Step::Paused | Step::Cancelled => unreachable!("never paused or cancelled"),
    }
}

/// A marginal test as it is described in results: "Site, given pH, Temp".
pub fn marginal_label(test: &MarginalTest) -> String {
    if test.given.is_empty() {
        test.name.clone()
    } else {
        format!("{}, given {}", test.name, test.given.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::community::pairwise_permanova;
    use crate::stats::rng_from_seed;

    #[test]
    fn the_range_of_permutations_is_written_out() {
        assert_eq!(permutations_range_text(), "9 to 999,999");
        assert!(PERMUTATIONS.contains(&CommunitySettings::default().permutations));
    }

    fn table() -> CommunityTable {
        // Three groups of four samples with different compositions.
        let rows = [
            [50.0, 30.0, 10.0, 10.0, 0.0],
            [48.0, 32.0, 12.0, 8.0, 0.0],
            [55.0, 25.0, 9.0, 10.0, 1.0],
            [52.0, 29.0, 11.0, 7.0, 1.0],
            [10.0, 20.0, 50.0, 15.0, 5.0],
            [12.0, 18.0, 48.0, 17.0, 5.0],
            [9.0, 22.0, 52.0, 12.0, 5.0],
            [11.0, 21.0, 47.0, 16.0, 5.0],
            [30.0, 5.0, 5.0, 40.0, 20.0],
            [28.0, 6.0, 7.0, 39.0, 20.0],
            [33.0, 4.0, 3.0, 42.0, 18.0],
            [29.0, 7.0, 6.0, 38.0, 20.0],
        ];
        CommunityTable::of_features(rows.iter().map(|r| r.to_vec()).collect())
    }

    fn groups() -> CommunityDesign {
        CommunityDesign::groups(
            "Site",
            vec!["A".into(), "B".into(), "C".into()],
            (0..12).map(|i| i / 4).collect(),
        )
    }

    fn settings(permutations: usize) -> CommunitySettings {
        CommunitySettings {
            permutations,
            ..Default::default()
        }
    }

    #[test]
    fn groups_are_tested_together_and_in_pairs() {
        let results = community_analysis(
            &table(),
            groups(),
            Covariates::none(),
            settings(99),
            rng_from_seed(1),
        );
        assert_eq!(results.groups, ["A", "B", "C"]);
        assert_eq!(results.samples, 12);
        // The tests of all the groups draw the first random numbers, as the
        // tests above the PCoA plot did, so their outcome is the same.
        let mut rng = rng_from_seed(1);
        let matrix = table().distances(Distance::BrayCurtis);
        let of_sample: Vec<usize> = (0..12).map(|i| i / 4).collect();
        for (k, test) in CommunityTest::ALL.iter().enumerate() {
            let expected = test.run(&matrix, &of_sample, 99, &mut rng);
            assert_eq!(results.tests[k].test, *test);
            assert_eq!(results.tests[k].result, expected);
        }
        let permanova = results.groups_test(CommunityTest::Permanova).unwrap();
        assert!(permanova.r2.unwrap() > 0.9, "{permanova:?}");
        assert!(results.tests[1].r2.is_none());
        // Then PERMANOVA of each pair, which pairwise_permanova gives too.
        let pairs = pairwise_permanova(&matrix, &of_sample, 99, &mut rng);
        assert_eq!(results.pairwise.len(), 9);
        for (ours, theirs) in results.pairwise.iter().zip(&pairs) {
            assert_eq!(ours.test, CommunityTest::Permanova);
            assert_eq!((ours.first, ours.second), (theirs.first, theirs.second));
            assert_eq!(ours.result, theirs.test);
            assert_eq!(ours.p_value_corrected, theirs.p_value_corrected);
        }
        assert_eq!(
            results.pairwise.iter().map(|p| p.test).collect::<Vec<_>>()[3..6],
            [CommunityTest::Anosim; 3]
        );
        assert!(results.mantel.is_none() && results.model.is_none());
        // Every diversity measure but Chao1, which needs counts, is tested.
        assert_eq!(results.diversity.len(), 4);
        let shannon = results.diversity_of(AlphaMetric::Shannon).unwrap();
        assert_eq!(shannon.test, "Kruskal-Wallis H test");
        assert!(
            shannon.p_value > 0.0 && shannon.p_value < 0.05,
            "{shannon:?}"
        );
    }

    #[test]
    fn two_groups_have_no_pairwise_tests() {
        // C has no samples: it is not one of the groups compared.
        let design = CommunityDesign::groups(
            "Site",
            vec!["A".into(), "B".into(), "C".into()],
            (0..12).map(|i| usize::from(i >= 6)).collect(),
        );
        let results = community_analysis(
            &table(),
            design,
            Covariates::none(),
            settings(19),
            rng_from_seed(1),
        );
        assert_eq!(results.groups, ["A", "B"]);
        assert!(results.pairwise.is_empty());
        assert_eq!(
            results.diversity_of(AlphaMetric::Simpson).unwrap().test,
            "Mann-Whitney U test"
        );
    }

    #[test]
    fn a_numeric_field_is_tested_by_mantel_and_correlation() {
        let values: Vec<f64> = (0..12).map(|i| (i / 4) as f64 * 10.0 + i as f64).collect();
        let design = CommunityDesign::Numeric {
            field: "Depth".to_string(),
            values: values.clone(),
        };
        let results = community_analysis(
            &table(),
            design,
            Covariates::none(),
            settings(99),
            rng_from_seed(2),
        );
        let mantel = results.mantel.unwrap();
        assert!(
            mantel.statistic > 0.3 && mantel.p_value < 0.05,
            "{mantel:?}"
        );
        assert!(results.tests.is_empty() && results.pairwise.is_empty());
        let observed = results.diversity_of(AlphaMetric::Shannon).unwrap();
        assert_eq!(observed.test, "Spearman rank correlation");
        assert_eq!(observed.statistic.unwrap().0, "rho");
    }

    /// Chao1 of fractional values is not tested; the test named is the one
    /// that would have run: the partial correlation when there are
    /// covariates (it named the unadjusted correlation).
    #[test]
    fn untested_chao1_names_the_adjusted_correlation() {
        use crate::Metadata;
        let samples: Vec<String> = (0..12).map(|i| format!("S{i}")).collect();
        let mut text = "Id\tAge\n".to_string();
        for (i, s) in samples.iter().enumerate() {
            text.push_str(&format!("{s}\t{}\n", 20 + (i * 7) % 11));
        }
        let profile = format!("F\t{}\nx\t{}\n", samples.join("\t"), ["1"; 12].join("\t"));
        let tree = crate::ProfileTree::read(&profile).unwrap();
        let (metadata, _) = Metadata::read(&text, &tree).unwrap();
        let covariates =
            Covariates::from_metadata(&metadata, &["Age".to_string()], &samples).unwrap();
        let design = CommunityDesign::Numeric {
            field: "Depth".to_string(),
            values: (0..12).map(f64::from).collect(),
        };
        let values = vec![f64::NAN; 12];
        let settings = CommunitySettings::default();
        let plain = diversity_test(
            AlphaMetric::Chao1,
            &values,
            &design,
            &Covariates::none(),
            &settings,
        );
        assert_eq!(plain.test, settings.correlation.name());
        let adjusted = diversity_test(AlphaMetric::Chao1, &values, &design, &covariates, &settings);
        assert_eq!(adjusted.note, CHAO1_NEEDS_COUNTS);
        let expected = covariates
            .adjustment(AdjustedMethod::LinearModel)
            .named(PARTIAL_CORRELATION);
        assert_eq!(adjusted.test, expected);
        assert_ne!(adjusted.test, plain.test);
    }

    #[test]
    fn covariates_add_a_multi_factor_permanova_and_adjust_diversity() {
        use crate::Metadata;
        let samples: Vec<String> = (0..12).map(|i| format!("S{i}")).collect();
        let mut text = "Id\tSite\tAge\n".to_string();
        for (i, s) in samples.iter().enumerate() {
            text.push_str(&format!(
                "{s}\t{}\t{}\n",
                ["A", "B", "C"][i / 4],
                20 + (i * 7) % 11
            ));
        }
        let profile = format!("F\t{}\nx\t{}\n", samples.join("\t"), ["1"; 12].join("\t"));
        let tree = crate::ProfileTree::read(&profile).unwrap();
        let (metadata, _) = Metadata::read(&text, &tree).unwrap();
        let covariates =
            Covariates::from_metadata(&metadata, &["Age".to_string()], &samples).unwrap();
        let results = community_analysis(
            &table(),
            groups(),
            covariates,
            settings(49),
            rng_from_seed(1),
        );
        let model = results.model.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(model.terms.len(), 2);
        assert_eq!(marginal_label(&model.terms[0]), "Site, given Age");
        assert_eq!(model.terms[0].df, 2);
        assert!(model.terms[0].p_value <= 0.05, "{:?}", model.terms[0]);
        assert_eq!(results.adjusted_for, ["Age"]);
        let shannon = results.diversity_of(AlphaMetric::Shannon).unwrap();
        assert_eq!(shannon.test, "Ordinal regression, adjusted for Age");
        // The tests of all the groups are not adjusted, and still come first.
        let plain = community_analysis(
            &table(),
            groups(),
            Covariates::none(),
            settings(49),
            rng_from_seed(1),
        );
        assert_eq!(results.tests, plain.tests);
        assert_eq!(results.pairwise, plain.pairwise);
    }

    #[test]
    fn another_diversity_test_does_not_need_the_permutations_again() {
        let results = community_analysis(
            &table(),
            groups(),
            Covariates::none(),
            settings(29),
            rng_from_seed(5),
        );
        let welch = CommunitySettings {
            diversity_test: DiversityTest::Welch,
            ..settings(29)
        };
        assert!(results.settings.same_permutation_tests(&welch, false));
        let refreshed = results.with_diversity_tests(&groups(), &Covariates::none(), welch);
        // What running it all again with the other test gives.
        let again = community_analysis(
            &table(),
            groups(),
            Covariates::none(),
            welch,
            rng_from_seed(5),
        );
        assert_eq!(refreshed, again);
        assert_eq!(
            refreshed.diversity_of(AlphaMetric::Shannon).unwrap().test,
            "Welch's ANOVA"
        );
        // Another distance or number of permutations does need them; for a
        // numeric field so does another correlation (the Mantel test's).
        let jaccard = CommunitySettings {
            distance: Distance::Jaccard,
            ..settings(29)
        };
        assert!(!results.settings.same_permutation_tests(&jaccard, false));
        assert!(!results
            .settings
            .same_permutation_tests(&settings(99), false));
        let pearson = CommunitySettings {
            correlation: CorrelationMethod::Pearson,
            ..settings(29)
        };
        assert!(results.settings.same_permutation_tests(&pearson, false));
        assert!(!results.settings.same_permutation_tests(&pearson, true));
    }

    #[test]
    fn a_group_too_small_for_the_test_of_diversity_is_said_to_be() {
        // Two groups, the second of one sample: the t-tests cannot run.
        let design = CommunityDesign::groups(
            "Site",
            vec!["A".into(), "B".into()],
            (0..12).map(|i| usize::from(i == 11)).collect(),
        );
        for test in [DiversityTest::Means, DiversityTest::Welch] {
            let values = alpha_values(&table(), AlphaMetric::Shannon);
            let result = diversity_test(
                AlphaMetric::Shannon,
                &values,
                &design,
                &Covariates::none(),
                &CommunitySettings {
                    diversity_test: test,
                    ..Default::default()
                },
            );
            assert!(!result.note.is_empty(), "{test:?}: {result:?}");
        }
    }

    #[test]
    fn paired_groups_are_compared_within_subjects() {
        // Three groups of four samples, sample i of each group from subject
        // i: matched groups.
        let matched = CommunityDesign::Groups {
            field: "Site".to_string(),
            names: vec!["A".into(), "B".into(), "C".into()],
            of_sample: (0..12).map(|i| i / 4).collect(),
            subjects: Some((0..12).map(|i| i % 4).collect()),
        };
        let results = community_analysis(
            &table(),
            matched.clone(),
            Covariates::none(),
            settings(199),
            rng_from_seed(1),
        );
        assert_eq!(results.subjects, Some(4));
        // The statistics are those of the unpaired tests; the permutations
        // (within subjects) and so the p-values are not.
        let free = community_analysis(
            &table(),
            groups(),
            Covariates::none(),
            settings(199),
            rng_from_seed(1),
        );
        assert_eq!(free.subjects, None);
        for (paired, unpaired) in results.tests.iter().zip(&free.tests) {
            assert_eq!(paired.result.statistic, unpaired.result.statistic);
        }
        assert_ne!(
            results
                .tests
                .iter()
                .map(|t| t.result.p_value)
                .collect::<Vec<_>>(),
            free.tests
                .iter()
                .map(|t| t.result.p_value)
                .collect::<Vec<_>>()
        );
        // Four subjects with three samples each allow 6^4 = 1296 groupings,
        // and the groups differ in every subject: the smallest p-value such
        // a design can give is not far off.
        let permanova = results.groups_test(CommunityTest::Permanova).unwrap();
        assert!(permanova.result.p_value <= 0.02, "{permanova:?}");
        // Diversity: the Friedman test, whichever test is chosen.
        let shannon = results.diversity_of(AlphaMetric::Shannon).unwrap();
        assert_eq!(shannon.test, "Friedman test");
        assert_eq!(shannon.note, "");
        let values = alpha_values(&table(), AlphaMetric::Shannon);
        let slices: Vec<&[f64]> = values.chunks(4).collect();
        assert_eq!(shannon.p_value, MultiGroupTest::Friedman.run(&slices).0);
        let anova = diversity_test(
            AlphaMetric::Shannon,
            &values,
            &matched,
            &Covariates::none(),
            &CommunitySettings {
                diversity_test: DiversityTest::Means,
                ..Default::default()
            },
        );
        assert_eq!(anova.test, "Friedman test");
        assert_eq!(anova.note, "Matched groups: in place of ANOVA");

        // Two paired groups, their samples interleaved: the pairs are found
        // by subject, not by position.
        let paired = CommunityDesign::Groups {
            field: "Site".to_string(),
            names: vec!["A".into(), "B".into()],
            of_sample: (0..12).map(|i| i % 2).collect(),
            subjects: Some((0..12).map(|i| i / 2).collect()),
        };
        let (a, b): (Vec<f64>, Vec<f64>) = (
            values.iter().copied().step_by(2).collect(),
            values.iter().copied().skip(1).step_by(2).collect(),
        );
        for (test, name, expected) in [
            (
                DiversityTest::Rank,
                "Wilcoxon signed-rank test",
                GroupTest::WilcoxonSignedRank.p_values(&a, &b).unwrap().1,
            ),
            (
                DiversityTest::Welch,
                "Paired t-test",
                GroupTest::PairedT.p_values(&a, &b).unwrap().1,
            ),
        ] {
            let result = diversity_test(
                AlphaMetric::Shannon,
                &values,
                &paired,
                &Covariates::none(),
                &CommunitySettings {
                    diversity_test: test,
                    ..Default::default()
                },
            );
            assert_eq!(result.test, name);
            assert_eq!(result.p_value, expected);
        }
    }

    /// The Kruskal-Wallis H test of diversity comes with its H and the
    /// eta-squared from it, in the results and in their table, and
    /// the results name the post-hoc test of the pairs of groups.
    #[test]
    fn the_kruskal_wallis_test_of_diversity_gives_h_and_its_eta_squared() {
        use crate::stats::multi_group::kruskal_wallis_h;
        use crate::stats::table::community_table;
        let results = community_analysis(
            &table(),
            groups(),
            Covariates::none(),
            settings(29),
            rng_from_seed(3),
        );
        assert_eq!(results.settings.diversity_test, DiversityTest::Rank);
        assert_eq!(results.post_hoc(), Some(PostHocTest::Dunn));
        let table_of = community_table(&results);
        let column = |name: &str| table_of.headings.iter().position(|h| h == name).unwrap();
        for metric in [
            AlphaMetric::Observed,
            AlphaMetric::Shannon,
            AlphaMetric::Simpson,
        ] {
            let test = results.diversity_of(metric).unwrap();
            assert_eq!(test.test, "Kruskal-Wallis H test");
            let values = alpha_values(&table(), metric);
            let slices: Vec<&[f64]> = values.chunks(4).collect();
            match kruskal_wallis_h(&slices) {
                Some(h) => {
                    // Three groups of four samples.
                    let eta = ((h - 2.0) / 9.0).max(0.0);
                    assert_eq!(test.statistic, Some(("H", h)), "{metric:?}");
                    assert_eq!(test.eta_squared_h, Some(eta), "{metric:?}");
                    assert_eq!(eta, MultiGroupEffectSize::EtaSquaredH.run(&slices));
                    assert_eq!(test.statistics().len(), 2);
                    let row = table_of
                        .rows
                        .iter()
                        .find(|r| r[column("Measure")] == metric.name())
                        .unwrap();
                    assert_eq!(row[column("Statistic")], "H");
                    assert_eq!(row[column("Value")].parse::<f64>().unwrap(), h);
                    assert_eq!(row[column("Eta-squared (H)")].parse::<f64>().unwrap(), eta);
                    assert_eq!(row[column("R-squared")], "");
                }
                // Every sample holds as many features: nothing to rank.
                None => {
                    assert_eq!((test.statistic, test.eta_squared_h), (None, None));
                    assert!(test.statistics().is_empty());
                }
            }
        }
        // The diversity varies in the Shannon index at least.
        let shannon = results.diversity_of(AlphaMetric::Shannon).unwrap();
        assert!(shannon.statistic.is_some());
        // Every row has a cell for every heading, the composition tests
        // with none for eta-squared.
        for row in &table_of.rows {
            assert_eq!(row.len(), table_of.headings.len());
            if row[column("Test")] == "PERMANOVA" {
                assert_eq!(row[column("Eta-squared (H)")], "");
            }
        }

        // No other test has them, and each has its own post-hoc test.
        for (test, post_hoc) in [
            (DiversityTest::Means, PostHocTest::TukeyKramer),
            (DiversityTest::Welch, PostHocTest::GamesHowell),
        ] {
            let other = results.with_diversity_tests(
                &groups(),
                &Covariates::none(),
                CommunitySettings {
                    diversity_test: test,
                    ..results.settings
                },
            );
            assert_eq!(other.post_hoc(), Some(post_hoc));
            for result in &other.diversity {
                assert_eq!((result.statistic, result.eta_squared_h), (None, None));
            }
        }
        // Two groups are compared by the test itself.
        let two = community_analysis(
            &table(),
            CommunityDesign::groups(
                "Site",
                vec!["A".into(), "B".into()],
                (0..12).map(|i| i % 2).collect(),
            ),
            Covariates::none(),
            settings(29),
            rng_from_seed(3),
        );
        assert_eq!(two.post_hoc(), None);
        assert!(two.diversity.iter().all(|d| d.statistic.is_none()));
    }

    #[test]
    fn the_analysis_does_not_depend_on_where_it_pauses() {
        let whole = community_analysis(
            &table(),
            groups(),
            Covariates::none(),
            settings(29),
            rng_from_seed(5),
        );
        let mut run = CommunityAnalysisRun::new(
            &table(),
            groups(),
            Covariates::none(),
            settings(29),
            rng_from_seed(5),
        );
        let mut calls = 0;
        let paused = loop {
            match run.advance(&mut |_, _, _| {
                calls += 1;
                if calls % 7 == 0 {
                    Control::Pause
                } else {
                    Control::Continue
                }
            }) {
                Step::Done(results) => break results,
                Step::Paused => {}
                Step::Cancelled => unreachable!(),
            }
        };
        assert_eq!(whole, paused);
    }
}
