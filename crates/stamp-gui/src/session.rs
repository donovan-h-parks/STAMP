//! The state of an analysis session: the loaded data, the chosen settings and
//! the results. This module has no user-interface code, so it can be tested
//! on its own.

use std::sync::Arc;

use stamp_core::metadata::Scope;
use stamp_core::stats::adjusted::{AdjustedMethod, Covariates};
use stamp_core::stats::ancom::{AncomResult, AncomRun, Detection};
use stamp_core::stats::ci::SampleCi;
use stamp_core::stats::community_analysis::{
    CommunityAnalysisRun, CommunityDesign, CommunityResults, CommunitySettings,
};
use stamp_core::stats::correction::Correction;
use stamp_core::stats::correlation::CorrelationMethod;
use stamp_core::stats::diversity::CommunityTable;
use stamp_core::stats::multi_group::MultiGroupTest;
use stamp_core::stats::post_hoc::{PostHocResult, PostHocTest};
use stamp_core::stats::results::{
    run_post_hoc, Control, CorrelationAnalysis, CorrelationFilter, CorrelationResults,
    CorrelationRow, CorrelationRun, GroupAnalysis, GroupFilter, GroupResults, GroupRow, GroupRun,
    MultiGroupAnalysis, MultiGroupFilter, MultiGroupResults, MultiGroupRow, MultiGroupRun,
    SampleAnalysis, SampleFilter, SampleResults, SampleRow, SampleRun, Step,
};
use stamp_core::stats::two_group::GroupTest;
use stamp_core::stats::two_sample::SampleTest;
use stamp_core::stats::{rng_from_seed, StatsSettings, TestType};
use stamp_core::{
    Condition, CorrelationProfile, GroupProfile, Groups, Metadata, MultiGroupProfile, ProfileTree,
    SampleProfile, SampleSelection, SecondGroup, Unclassified,
};

use crate::jobs::Job;

/// The kinds of analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    MultipleGroups,
    TwoGroups,
    TwoSamples,
    /// Every feature against a numeric metadata field.
    Correlation,
}

impl Mode {
    pub const ALL: [Mode; 4] = [
        Mode::MultipleGroups,
        Mode::TwoGroups,
        Mode::TwoSamples,
        Mode::Correlation,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Mode::MultipleGroups => "Multiple groups",
            Mode::TwoGroups => "Two groups",
            Mode::TwoSamples => "Two samples",
            Mode::Correlation => "Correlation",
        }
    }
}

/// How a sample's metadata value compares with a chosen value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Relation {
    Less,
    Equal,
    Greater,
}

impl Relation {
    pub const ALL: [Relation; 3] = [Relation::Less, Relation::Equal, Relation::Greater];

    pub fn name(self) -> &'static str {
        match self {
            Relation::Less => "<",
            Relation::Equal => "=",
            Relation::Greater => ">",
        }
    }

    fn ordering(self) -> std::cmp::Ordering {
        match self {
            Relation::Less => std::cmp::Ordering::Less,
            Relation::Equal => std::cmp::Ordering::Equal,
            Relation::Greater => std::cmp::Ordering::Greater,
        }
    }
}

/// The profile an analysis compared and its results, once computed. Both
/// are shared, so that a plot can be built from them on another thread
/// (see [`Session::snapshot`]) without copying them.
pub type Output<P, R> = Option<(Arc<P>, Arc<R>)>;

fn shared<P, R>(output: Option<(P, R)>) -> Output<P, R> {
    output.map(|(profile, results)| (Arc::new(profile), Arc::new(results)))
}

/// Put `new` in place of the results in `slot`, and free the old ones on
/// another thread: the profile of a large analysis (tens of thousands of
/// features in hundreds of samples) takes long enough to free to hold up
/// a frame.
fn replace_output<P: Send + Sync + 'static, R: Send + Sync + 'static>(
    slot: &mut Output<P, R>,
    new: Output<P, R>,
) {
    if let Some(old) = std::mem::replace(slot, new) {
        // Should no thread start, the results are freed here, as before.
        let _ = std::thread::Builder::new()
            .name("free results".to_string())
            .spawn(move || drop(old));
    }
}

/// A two-sample analysis: settings, then results once computed.
#[derive(Clone)]
pub struct SampleState {
    pub sample1: String,
    pub sample2: String,
    pub analysis: SampleAnalysis,
    pub filter: SampleFilter,
    pub output: Output<SampleProfile, SampleResults>,
}

/// A two-group analysis.
#[derive(Clone)]
pub struct GroupState {
    pub group1: String,
    /// `None` compares against all other samples.
    pub group2: Option<String>,
    /// The metadata field that says which samples of the two groups belong
    /// together, for the paired tests.
    pub pair_field: Option<String>,
    /// How many pairs the last paired analysis found, as a sentence.
    pub pairing: Option<String>,
    /// Metadata fields the test is adjusted for (none: not adjusted).
    pub adjust_for: Vec<String>,
    pub analysis: GroupAnalysis,
    pub filter: GroupFilter,
    pub output: Output<GroupProfile, GroupResults>,
}

/// A correlation analysis: every feature against a numeric metadata field.
#[derive(Clone)]
pub struct CorrelationState {
    pub field: Option<String>,
    /// Metadata fields the correlation is adjusted for.
    pub adjust_for: Vec<String>,
    pub analysis: CorrelationAnalysis,
    pub filter: CorrelationFilter,
    pub output: Output<CorrelationProfile, CorrelationResults>,
}

/// The most one-sample groups the note on those left out of a
/// multiple-group test names.
const TOO_SMALL_NAMED: usize = 3;

/// The most groups the hover text of that note lists.
const TOO_SMALL_LISTED: usize = 30;

impl MultiState {
    /// The note on the ticked groups the last analysis left out because
    /// they have a single sample: how many, and the names of up to three
    /// (a field that names every sample makes hundreds of such groups, and
    /// a note that listed them all pushed the controls below it out of the
    /// panel). `None` when no group was left out.
    pub fn too_small_note(&self) -> Option<String> {
        let groups = &self.too_small;
        let named = groups
            .iter()
            .take(TOO_SMALL_NAMED)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        match groups.len() {
            0 => None,
            1 => Some(format!(
                "1 group with only one sample left out of test: {named}"
            )),
            n if n <= TOO_SMALL_NAMED => Some(format!(
                "{n} groups with only one sample left out of test: {named}"
            )),
            n => Some(format!(
                "{n} groups with only one sample left out of test, e.g. {named}"
            )),
        }
    }

    /// The groups of [`Self::too_small_note`] for its hover text, when the
    /// note does not name them all: up to thirty, and how many more.
    pub fn too_small_list(&self) -> Option<String> {
        let groups = &self.too_small;
        if groups.len() <= TOO_SMALL_NAMED {
            return None;
        }
        let mut list = groups
            .iter()
            .take(TOO_SMALL_LISTED)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        if groups.len() > TOO_SMALL_LISTED {
            list.push_str(&format!(" and {} more", groups.len() - TOO_SMALL_LISTED));
        }
        Some(list)
    }
}

/// A multiple-group analysis.
#[derive(Clone)]
pub struct MultiState {
    /// The groups ticked in the group list: those with at least one sample
    /// switched on. Unticking a group switches its samples off
    /// ([`Session::set_group_ticked`]).
    pub active_groups: Vec<String>,
    /// Ticked groups the last analysis left out because they have a single
    /// sample switched on, which a multiple-group test cannot use.
    pub too_small: Vec<String>,
    /// The metadata field that says which samples of the groups came from
    /// the same subject, for the tests of matched groups (Friedman).
    pub pair_field: Option<String>,
    /// How many subjects the last matched analysis found, as a sentence.
    pub pairing: Option<String>,
    /// Metadata fields the test is adjusted for.
    pub adjust_for: Vec<String>,
    pub analysis: MultiGroupAnalysis,
    pub filter: MultiGroupFilter,
    pub post_hoc_test: PostHocTest,
    pub post_hoc_coverage: f64,
    pub output: Output<MultiGroupProfile, MultiGroupResults>,
}

enum Finished {
    Samples(Option<(SampleProfile, SampleResults)>),
    Groups(Option<(GroupProfile, GroupResults)>),
    Multi(Option<(MultiGroupProfile, MultiGroupResults)>),
    Correlation(Option<(CorrelationProfile, CorrelationResults)>),
}

type Outcome = Result<Finished, String>;

/// The metadata fields added in STAMP (by the assistant) since the
/// metadata was loaded, so that adding them can be undone and they can be
/// told apart from the fields of the file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AddedFields {
    /// No metadata was loaded: the metadata was made in STAMP for them.
    pub made: bool,
    /// Each field, with its value for each sample of the metadata in
    /// order, in the order they were added.
    pub fields: Vec<(String, Vec<String>)>,
}

/// What the metadata is called when it was made in STAMP, without a file.
pub const MADE_METADATA: &str = "Metadata made in STAMP";

/// The last grouping of the samples, and the metadata revision, group
/// field and group order it was made from.
type GroupingCache = std::sync::Mutex<Option<((u64, String, Vec<String>), Option<Arc<Groups>>)>>;

/// Everything the application knows about the current analysis.
pub struct Session {
    pub profile_name: String,
    pub metadata_name: String,
    pub tree: Option<Arc<ProfileTree>>,
    /// Whether every value of the profile is a whole number that is not
    /// negative, so that it can hold counts of sequences; found once, as
    /// the profile is loaded.
    holds_counts: bool,
    pub metadata: Option<Metadata>,
    /// The fields added to the metadata in STAMP.
    pub added_fields: AddedFields,
    /// Problems found while loading, for the user to read.
    pub warnings: Vec<String>,
    /// The most recent error of each analysis, shown until it runs again.
    errors: [Option<String>; 4],
    /// See [`Session::numeric_fields`].
    numeric_fields: Vec<String>,
    /// See [`Session::fields_holding_numbers`].
    fields_holding_numbers: Vec<String>,

    pub profile_level: String,
    /// `None` is the entire sample.
    pub parent_level: Option<String>,
    pub unclassified: Unclassified,
    pub group_field: Option<String>,
    pub stats: StatsSettings,
    pub seed: u64,

    pub samples: SampleState,
    pub groups: GroupState,
    pub multi: MultiState,
    pub correlation: CorrelationState,
    /// Feature shown by the single-feature plots.
    pub selected_feature: Option<String>,
    /// The plots the assistant drew, in the order they were first drawn,
    /// each with a name of its own.
    pub custom_plots: Vec<std::sync::Arc<crate::plots::CustomPlot>>,
    /// Which of them is shown when the custom plot is chosen.
    pub shown_custom: usize,
    /// Colors the user has chosen for groups, by group name.
    group_colors: std::collections::HashMap<String, stamp_plot::Color>,
    /// The palette the other groups take their colors from.
    group_palette: stamp_plot::axes::GroupPalette,
    /// The order the user has put the groups of the group field in; empty
    /// for alphabetical order. Groups it does not name follow the others.
    group_order: Vec<String>,
    /// The last grouping made ([`Session::grouping`]), with the metadata
    /// revision, group field and order it was made from: it is asked for
    /// many times in every frame.
    grouping_cache: GroupingCache,
    /// Color of the "All other samples" group.
    pub other_samples_color: stamp_plot::Color,

    /// Which analyses are out of date.
    dirty: [bool; 4],
    jobs: [Option<Job<Outcome>>; 4],
    /// The results of the multiple-group analysis are to be put in the new
    /// order of the groups, which changes no test (see
    /// `MultiGroupProfile::with_groups_in_order`), rather than computed
    /// again.
    regroup: bool,
    /// The job of the multiple-group analysis is only putting its results
    /// in the order of the groups.
    regrouping: bool,
    /// Increases whenever results change, so that views know to refresh.
    pub generation: u64,
    /// Ordination layouts already computed, reused while only how the
    /// plot looks changes.
    pub ordinations: Arc<crate::plots::OrdinationCache>,
    /// The settings of the community analysis, shared by every kind of
    /// analysis and by the plots of whole communities.
    pub community: CommunitySettings,
    /// The community analysis of each kind of analysis.
    community_runs: [CommunitySlot; 4],
    /// Increases whenever community results (or those of ANCOM) change, so
    /// that plots that show them are drawn again.
    pub community_generation: u64,
    /// The settings of ANCOM, and its analysis of each kind of analysis of
    /// groups, run when it is asked for.
    pub ancom: AncomSettings,
    ancom_runs: [AncomSlot; 4],
}

/// What ANCOM is run with: the test applied to the log ratio of every pair
/// of features, its significance level, and how the cut-off on W is chosen.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AncomSettings {
    pub test: MultiGroupTest,
    pub alpha: f64,
    /// Applied to W once the log ratios are tested; changing it does not
    /// test them again. (Sessions and settings saved before it existed get
    /// the default.)
    pub detection: Detection,
    /// The percentage of samples a feature must be present in to be tested
    /// (ANCOMBC's `prv_cut`).
    pub min_prevalence: f64,
}

impl Default for AncomSettings {
    fn default() -> Self {
        AncomSettings {
            test: MultiGroupTest::Anova,
            alpha: 0.05,
            detection: Detection::default(),
            min_prevalence: stamp_core::stats::ancom::DEFAULT_MIN_PREVALENCE * 100.0,
        }
    }
}

/// What ANCOM gives: its results, or why there are none.
pub type AncomOutcome = Result<Arc<AncomResult>, String>;

/// ANCOM for one kind of analysis: what it was started from, and its job
/// or its outcome.
#[derive(Default)]
struct AncomSlot {
    /// The results of the features (their generation) the key was found
    /// for, so that the profile is hashed once per analysis, not per frame.
    seen: Option<(u64, AncomSettings)>,
    key: u64,
    /// Its outcome, or why there is none; `None` once cancelled.
    job: Option<Job<Option<Result<AncomResult, String>>>>,
    outcome: Option<AncomOutcome>,
}

/// Why ANCOM cannot run on some groups.
pub const ANCOM_UNAVAILABLE: &str =
    "ANCOM needs two groups with samples, a group of more than one sample, and two features";

/// The message left when ANCOM is cancelled.
pub const ANCOM_CANCELLED: &str = "ANCOM was cancelled.";

/// What the community analysis gives: its results, or why there are none.
pub type CommunityOutcome = Result<Arc<CommunityResults>, String>;

/// The community analysis of one kind of analysis: what it was started
/// from, and its job or its outcome.
#[derive(Default)]
struct CommunitySlot {
    /// A hash of what the permutation tests are computed from; zero for
    /// nothing.
    key: u64,
    /// A hash of what `key` was last worked out from, which is quick to
    /// make: working out `key` describes every sample, too slow to do in
    /// every frame for hundreds of them. Zero for never.
    checked: u64,
    job: Option<Job<Option<Result<CommunityResults, String>>>>,
    outcome: Option<CommunityOutcome>,
    /// The design and covariates of the analysis, for running the tests of
    /// diversity again when only their setting changes.
    inputs: Option<(CommunityDesign, Covariates)>,
}

/// Why the community analysis of a two-sample analysis is not run.
pub const NO_COMMUNITY_FOR_SAMPLES: &str =
    "The community tests compare groups of samples or follow a numeric field; \
     they need more than two samples.";

/// The message left when the community analysis is cancelled.
pub const COMMUNITY_CANCELLED: &str = "The community tests were cancelled.";

/// How a run paces itself inside a job: it reports its progress, stops
/// for good once the job is cancelled, and pauses when its time is up.
fn pace<'a>(
    progress: &'a crate::jobs::Progress,
    out_of_time: &'a dyn Fn() -> bool,
) -> impl FnMut(usize, usize) -> Control + 'a {
    move |done, total| {
        if !progress.report(done, total) {
            Control::Cancel
        } else if out_of_time() {
            Control::Pause
        } else {
            Control::Continue
        }
    }
}

/// What a job's step returns after advancing a run: nothing yet if the run
/// paused, and otherwise the outcome, built from the profile and the
/// results (`None` if the run was cancelled).
fn finish<P, R, S>(
    step: Step<S>,
    state: &mut Option<(P, R, stamp_core::stats::StampRng)>,
    outcome: impl FnOnce(P, Option<S>) -> Finished,
) -> Option<Outcome> {
    let results = match step {
        Step::Paused => return None,
        Step::Cancelled => None,
        Step::Done(results) => Some(results),
    };
    let (profile, _, _) = state.take()?;
    Some(Ok(outcome(profile, results)))
}

/// The samples of a community analysis, its design and covariates, written
/// the same whatever order the samples (and groups) are in: sample by
/// sample in the order of their names, each with its group by name (or
/// value), its subject numbered in that order, and its covariates.
fn design_whatever_the_order(
    samples: &[String],
    design: &CommunityDesign,
    covariates: &Covariates,
) -> String {
    let mut order: Vec<usize> = (0..samples.len()).collect();
    order.sort_by(|&a, &b| samples[a].cmp(&samples[b]));
    let design = match design {
        CommunityDesign::Groups {
            field,
            names,
            of_sample,
            subjects,
        } => {
            let mut numbers = std::collections::HashMap::new();
            let each: Vec<(&str, &str, Option<usize>)> = order
                .iter()
                .map(|&i| {
                    let subject = subjects.as_ref().map(|subjects| {
                        let next = numbers.len();
                        *numbers.entry(subjects[i]).or_insert(next)
                    });
                    (samples[i].as_str(), names[of_sample[i]].as_str(), subject)
                })
                .collect();
            let mut names = names.clone();
            names.sort();
            format!("groups|{field}|{names:?}|{each:?}")
        }
        CommunityDesign::Numeric { field, values } => {
            let each: Vec<(&str, u64)> = order
                .iter()
                .map(|&i| (samples[i].as_str(), values[i].to_bits()))
                .collect();
            format!("numeric|{field}|{each:?}")
        }
    };
    format!("{design}|{:?}", covariates.with_samples_in_order(&order))
}

/// The samples of a community analysis, its design and covariates, with
/// the samples in the order `order` gives (sample `k` becomes sample
/// `order[k]`). Groups that `sort_groups` asks for are numbered in
/// alphabetical order.
fn design_in_order(
    samples: &[String],
    design: CommunityDesign,
    covariates: &Covariates,
    order: &[usize],
    sort_groups: bool,
) -> (Vec<String>, CommunityDesign, Covariates) {
    let samples = order.iter().map(|&i| samples[i].clone()).collect();
    let design = match design {
        CommunityDesign::Groups {
            field,
            names,
            of_sample,
            subjects,
        } => {
            let mut renumbered: Vec<usize> = (0..names.len()).collect();
            let mut sorted = names.clone();
            if sort_groups {
                sorted.sort();
                renumbered = names
                    .iter()
                    .map(|name| sorted.iter().position(|n| n == name).unwrap_or(0))
                    .collect();
            }
            CommunityDesign::Groups {
                field,
                names: sorted,
                of_sample: order.iter().map(|&i| renumbered[of_sample[i]]).collect(),
                subjects: subjects.map(|subjects| order.iter().map(|&i| subjects[i]).collect()),
            }
        }
        CommunityDesign::Numeric { field, values } => CommunityDesign::Numeric {
            field,
            values: order.iter().map(|&i| values[i]).collect(),
        },
    };
    (samples, design, covariates.with_samples_in_order(order))
}

/// The profile ANCOM is computed from: that of a two-group or a
/// multiple-group analysis.
enum AncomSource {
    Two(Arc<GroupProfile>),
    Multi(Arc<MultiGroupProfile>),
}

impl AncomSource {
    fn profile(&self) -> &stamp_core::Profile {
        match self {
            AncomSource::Two(profile) => &profile.profile,
            AncomSource::Multi(profile) => &profile.profile,
        }
    }
}

fn mode_index(mode: Mode) -> usize {
    match mode {
        Mode::MultipleGroups => 0,
        Mode::TwoGroups => 1,
        Mode::TwoSamples => 2,
        Mode::Correlation => 3,
    }
}

impl Default for Session {
    fn default() -> Self {
        Session {
            profile_name: String::new(),
            metadata_name: String::new(),
            tree: None,
            holds_counts: false,
            metadata: None,
            added_fields: AddedFields::default(),
            warnings: Vec::new(),
            errors: Default::default(),
            numeric_fields: Vec::new(),
            fields_holding_numbers: Vec::new(),
            profile_level: String::new(),
            parent_level: None,
            unclassified: Unclassified::ProportionsOnly,
            group_field: None,
            stats: StatsSettings::default(),
            seed: 1,
            samples: SampleState {
                sample1: String::new(),
                sample2: String::new(),
                analysis: SampleAnalysis {
                    test: SampleTest::GTestFisher,
                    test_type: TestType::TwoSided,
                    ci_method: SampleCi::DiffBetweenPropAsymptoticCc,
                    coverage: 0.95,
                    correction: Correction::None,
                },
                filter: SampleFilter::default(),
                output: None,
            },
            groups: GroupState {
                group1: String::new(),
                group2: None,
                pair_field: None,
                pairing: None,
                adjust_for: Vec::new(),
                analysis: GroupAnalysis {
                    test: GroupTest::Welch,
                    test_type: TestType::TwoSided,
                    coverage: 0.95,
                    correction: Correction::None,
                    transform: stamp_core::stats::results::Transform::None,
                },
                filter: GroupFilter::default(),
                output: None,
            },
            multi: MultiState {
                active_groups: Vec::new(),
                too_small: Vec::new(),
                analysis: MultiGroupAnalysis {
                    test: MultiGroupTest::Anova,
                    correction: Correction::None,
                    transform: stamp_core::stats::results::Transform::None,
                },
                filter: MultiGroupFilter::default(),
                pair_field: None,
                pairing: None,
                adjust_for: Vec::new(),
                post_hoc_test: PostHocTest::TukeyKramer,
                post_hoc_coverage: 0.95,
                output: None,
            },
            correlation: CorrelationState {
                field: None,
                adjust_for: Vec::new(),
                analysis: CorrelationAnalysis {
                    method: CorrelationMethod::Spearman,
                    correction: Correction::None,
                },
                filter: CorrelationFilter::default(),
                output: None,
            },
            selected_feature: None,
            custom_plots: Vec::new(),
            shown_custom: 0,
            group_colors: std::collections::HashMap::new(),
            group_palette: Default::default(),
            group_order: Vec::new(),
            grouping_cache: Default::default(),
            other_samples_color: stamp_plot::Color::rgb(127, 127, 127),
            dirty: [false; 4],
            jobs: [None, None, None, None],
            regroup: false,
            regrouping: false,
            generation: 0,
            ordinations: Default::default(),
            community: CommunitySettings::default(),
            community_runs: Default::default(),
            community_generation: 0,
            ancom: AncomSettings::default(),
            ancom_runs: Default::default(),
        }
    }
}

impl Session {
    /// A copy of the session to build a plot from on another thread: the
    /// data, settings and results, with the large parts (the profile tree,
    /// the analyses' profiles and results, the community and ANCOM
    /// results) shared rather than copied, and no running jobs. Its slow
    /// parts of plots are kept in the same cache as this session's.
    pub fn snapshot(&self) -> Session {
        Session {
            profile_name: self.profile_name.clone(),
            metadata_name: self.metadata_name.clone(),
            tree: self.tree.clone(),
            holds_counts: self.holds_counts,
            metadata: self.metadata.clone(),
            added_fields: self.added_fields.clone(),
            warnings: self.warnings.clone(),
            errors: self.errors.clone(),
            numeric_fields: self.numeric_fields.clone(),
            fields_holding_numbers: self.fields_holding_numbers.clone(),
            profile_level: self.profile_level.clone(),
            parent_level: self.parent_level.clone(),
            unclassified: self.unclassified,
            group_field: self.group_field.clone(),
            stats: self.stats,
            seed: self.seed,
            samples: self.samples.clone(),
            groups: self.groups.clone(),
            multi: self.multi.clone(),
            correlation: self.correlation.clone(),
            selected_feature: self.selected_feature.clone(),
            custom_plots: self.custom_plots.clone(),
            shown_custom: self.shown_custom,
            group_colors: self.group_colors.clone(),
            group_palette: self.group_palette,
            group_order: self.group_order.clone(),
            grouping_cache: Default::default(),
            other_samples_color: self.other_samples_color,
            dirty: self.dirty,
            jobs: Default::default(),
            regroup: self.regroup,
            regrouping: self.regrouping,
            generation: self.generation,
            ordinations: Arc::clone(&self.ordinations),
            community: self.community,
            community_runs: self.community_runs.each_ref().map(|run| CommunitySlot {
                key: run.key,
                checked: run.checked,
                job: None,
                outcome: run.outcome.clone(),
                inputs: run.inputs.clone(),
            }),
            community_generation: self.community_generation,
            ancom: self.ancom,
            ancom_runs: self.ancom_runs.each_ref().map(|run| AncomSlot {
                seen: run.seen,
                key: run.key,
                job: None,
                outcome: run.outcome.clone(),
            }),
        }
    }

    /// Load a profile, replacing any current data.
    pub fn load_profile(&mut self, name: &str, text: &str) -> Result<(), String> {
        let tree = ProfileTree::read(text).map_err(|e| e.to_string())?;
        self.load_tree(name, tree);
        Ok(())
    }

    /// Use a profile already read (see [`load_profile`](Self::load_profile)).
    pub fn load_tree(&mut self, name: &str, tree: ProfileTree) {
        *self = Session {
            stats: self.stats,
            seed: self.seed,
            community: self.community,
            community_generation: self.community_generation + 1,
            ancom: self.ancom,
            other_samples_color: self.other_samples_color,
            // Never the same number as for earlier data, so that plots and
            // tables kept by the window for it are not taken for this.
            generation: self.generation + 1,
            ..Session::default()
        };
        self.profile_name = name.to_string();
        self.profile_level = tree.hierarchy_headings()[0].clone();
        // The first two samples in alphabetical order, as the lists show them.
        let mut samples = tree.sample_names().to_vec();
        samples.sort();
        self.samples.sample1 = samples[0].clone();
        self.samples.sample2 = samples[1].clone();
        self.holds_counts = tree.rows().all(|(_, counts)| {
            counts
                .nonzero_values()
                .iter()
                .all(|value| *value >= 0.0 && value.fract() == 0.0)
        });
        self.tree = Some(Arc::new(tree));
        self.invalidate_all();
    }

    /// Whether the profile can hold counts of sequences: every value is a
    /// whole number that is not negative. Rarefying takes such counts;
    /// proportions and coverages cannot be rarefied.
    pub fn holds_counts(&self) -> bool {
        self.holds_counts
    }

    /// The plot the assistant drew that is shown when the custom plot is
    /// chosen, if it has drawn any.
    pub fn custom_plot(&self) -> Option<&std::sync::Arc<crate::plots::CustomPlot>> {
        self.custom_plots.get(self.shown_custom)
    }

    /// The custom plot named `name`, ignoring case, as its index.
    pub fn custom_plot_named(&self, name: &str) -> Option<usize> {
        let wanted = name.trim().to_lowercase();
        self.custom_plots
            .iter()
            .position(|plot| plot.name.to_lowercase() == wanted)
    }

    /// Load metadata for the current profile.
    pub fn load_metadata(&mut self, name: &str, text: &str) -> Result<(), String> {
        let tree = self
            .tree
            .as_ref()
            .ok_or("Load a profile before its metadata.")?;
        let (metadata, warnings) = Metadata::read(text, tree).map_err(|e| e.to_string())?;
        if metadata.samples().is_empty() {
            return Err("None of the samples in the metadata file are in the profile.".to_string());
        }
        self.metadata_name = name.to_string();
        self.warnings = warnings;
        let field = metadata.fields().first().cloned();
        self.metadata = Some(metadata);
        self.added_fields = AddedFields::default();
        self.numeric_fields = self.find_numeric_fields();
        self.fields_holding_numbers = self.find_fields_holding_numbers();
        // Without a field there are no groups: those of earlier metadata,
        // their colors and the results comparing them go.
        match field {
            Some(field) => self.set_group_field(&field),
            None => {
                self.group_field = None;
                self.reset_groups();
            }
        }
        // Data start unpaired and unadjusted; fields of other metadata
        // mean nothing here. A paired test chosen for the old pair field
        // goes back to its unpaired form.
        self.groups.pair_field = None;
        self.multi.pair_field = None;
        self.fit_test_to_pairing(Mode::TwoGroups, true);
        self.fit_test_to_pairing(Mode::MultipleGroups, true);
        self.groups.adjust_for.clear();
        self.multi.adjust_for.clear();
        self.correlation.adjust_for.clear();
        self.correlation.field = self.numeric_fields().into_iter().next();
        self.invalidate(Mode::Correlation);
        Ok(())
    }

    /// A description of everything in the session that a plot is drawn
    /// from, other than the selected feature and the outcome of the
    /// community tests (see [`Session::community_generation`]): two plots of
    /// the same kind and settings drawn from sessions with the same
    /// fingerprint are the same. The window uses it to keep plots it has
    /// already drawn.
    pub fn plot_fingerprint(&self) -> String {
        let mut colors: Vec<(&String, &stamp_plot::Color)> = self.group_colors.iter().collect();
        colors.sort_by(|a, b| a.0.cmp(b.0));
        format!(
            "{}|{:?}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{:?}",
            self.generation,
            self.community,
            self.seed,
            self.profile_level,
            self.parent_level,
            self.unclassified,
            self.group_field,
            self.errors,
            colors,
            self.group_palette,
            self.other_samples_color,
            self.samples.filter,
            self.groups.filter,
            self.multi.filter,
            self.correlation.filter,
            self.multi.post_hoc_test,
            self.multi.post_hoc_coverage,
            self.custom_plot().map(|c| c.id),
        )
    }

    /// A description of what the results table of `mode` is made from: its
    /// results and, when it lists only the features that pass the filters,
    /// those filters. Unlike [`Session::plot_fingerprint`] it leaves out
    /// what only changes how plots look, such as group colors.
    pub fn table_fingerprint(&self, mode: Mode, only_active: bool) -> String {
        let filter = if only_active {
            match mode {
                Mode::TwoSamples => format!("{:?}", self.samples.filter),
                Mode::TwoGroups => format!("{:?}", self.groups.filter),
                Mode::MultipleGroups => format!("{:?}", self.multi.filter),
                Mode::Correlation => format!("{:?}", self.correlation.filter),
            }
        } else {
            String::new()
        };
        format!("{}|{:?}|{filter}", self.generation, self.stats)
    }

    /// The color of the group at `position` among all groups of the field
    /// in the order they are listed ([`Groups::position`]), as
    /// [`Session::group_color`] gives it, without grouping the samples
    /// again.
    pub fn group_color_at(&self, group: &str, position: usize) -> stamp_plot::Color {
        if let Some(color) = self.group_colors.get(group) {
            return *color;
        }
        self.group_palette.color(position)
    }

    /// Color of a group: the one the user chose, or else one from the
    /// group palette by the group's place in the list of the groups of the
    /// field (the Groups section), ticked or not.
    pub fn group_color(&self, group: &str) -> stamp_plot::Color {
        if let Some(color) = self.group_colors.get(group) {
            return *color;
        }
        if group == stamp_core::ALL_OTHER_SAMPLES {
            return self.other_samples_color;
        }
        // By its place in the list, so that the first group listed has
        // the first color: moving a group gives it the color of its new
        // place. Unticked groups keep their places, so unticking one
        // leaves the colors of the others as they were.
        let position = self.grouping().and_then(|groups| groups.position(group));
        position.map_or(stamp_plot::Color::BLACK, |p| self.group_palette.color(p))
    }

    /// The marker shape of each of `groups` in the plots that give groups
    /// shapes: by the group's place in the list of all the groups of the
    /// field (the Groups section), as its color is. The first group
    /// listed has the first shape, so moving a group gives it the shape of
    /// its new place, while unticking other groups leaves it as it was. A
    /// name that is not a group of the field ("All other samples", samples
    /// without a group) takes the first shape after the last group's that
    /// none of `groups` has.
    pub fn group_markers(&self, groups: &[String]) -> Vec<stamp_plot::axes::Marker> {
        use stamp_plot::axes::Marker;
        let grouping = self.grouping();
        let own: Vec<Option<Marker>> = groups
            .iter()
            .map(|group| {
                grouping
                    .as_ref()
                    .and_then(|g| g.position(group))
                    .map(Marker::for_group)
            })
            .collect();
        let mut next = grouping.as_ref().map_or(0, |g| g.len());
        own.iter()
            .map(|marker| {
                marker.unwrap_or_else(|| {
                    let free = (next..next + Marker::ALL.len())
                        .find(|&i| !own.contains(&Some(Marker::for_group(i))))
                        .unwrap_or(next);
                    next = free + 1;
                    Marker::for_group(free)
                })
            })
            .collect()
    }

    /// The palette of the groups as the Groups section shows it: `None`
    /// ("Custom") once a color has been chosen for a group.
    pub fn group_palette(&self) -> Option<stamp_plot::axes::GroupPalette> {
        self.group_colors.is_empty().then_some(self.group_palette)
    }

    /// The palette the groups without a color of their own take theirs
    /// from, whether or not colors have been chosen.
    pub fn underlying_group_palette(&self) -> stamp_plot::axes::GroupPalette {
        self.group_palette
    }

    /// Color every group from `palette`, setting aside the colors chosen
    /// for groups.
    pub fn set_group_palette(&mut self, palette: stamp_plot::axes::GroupPalette) {
        if palette != self.group_palette || !self.group_colors.is_empty() {
            self.group_palette = palette;
            self.group_colors.clear();
            self.generation += 1;
        }
    }

    /// Put back a palette returned by
    /// [`Session::underlying_group_palette`], leaving the chosen colors.
    pub fn restore_group_palette(&mut self, palette: stamp_plot::axes::GroupPalette) {
        if palette != self.group_palette {
            self.group_palette = palette;
            self.generation += 1;
        }
    }

    /// Choose the color of a group.
    pub fn set_group_color(&mut self, group: &str, color: stamp_plot::Color) {
        self.group_colors.insert(group.to_string(), color);
        self.generation += 1;
    }

    /// The colors chosen for groups (others take the palette's), for
    /// undoing a change.
    pub fn chosen_group_colors(&self) -> std::collections::HashMap<String, stamp_plot::Color> {
        self.group_colors.clone()
    }

    /// Put back colors returned by [`Session::chosen_group_colors`].
    pub fn set_chosen_group_colors(
        &mut self,
        colors: std::collections::HashMap<String, stamp_plot::Color>,
    ) {
        if colors != self.group_colors {
            self.group_colors = colors;
            self.generation += 1;
        }
    }

    /// Group the samples by another metadata field. The field is no longer
    /// one the group analyses are adjusted for, nor the one that pairs
    /// their samples: neither can be the field compared.
    pub fn set_group_field(&mut self, field: &str) {
        self.group_field = Some(field.to_string());
        for mode in [Mode::TwoGroups, Mode::MultipleGroups] {
            let (adjust_for, pair_field) = match mode {
                Mode::TwoGroups => (&mut self.groups.adjust_for, &mut self.groups.pair_field),
                _ => (&mut self.multi.adjust_for, &mut self.multi.pair_field),
            };
            adjust_for.retain(|f| f != field);
            if pair_field.as_deref() == Some(field) {
                *pair_field = None;
                self.fit_test_to_pairing(mode, true);
            }
        }
        self.reset_groups();
    }

    /// Correlate with another numeric field (`None` for none), which is
    /// then no longer one the correlation is adjusted for.
    pub fn set_correlation_field(&mut self, field: Option<String>) {
        if let Some(field) = &field {
            self.correlation.adjust_for.retain(|f| f != field);
        }
        self.correlation.field = field;
        self.invalidate(Mode::Correlation);
    }

    /// Start the groups of the group field afresh, and drop the results
    /// that compared groups.
    fn reset_groups(&mut self) {
        // Colors and the order of the groups belong to one field.
        self.group_colors.clear();
        self.group_order.clear();
        // The two groups compared start as the first two that can be
        // tested, with two samples or more.
        let names: Vec<String> = match self.grouping() {
            Some(groups) => groups
                .names()
                .filter(|g| groups.samples(g).is_some_and(|s| s.len() >= 2))
                .map(str::to_string)
                .collect(),
            None => Vec::new(),
        };
        self.groups.group1 = names.first().cloned().unwrap_or_default();
        self.groups.group2 = names.get(1).cloned();
        self.multi.active_groups = self.groups_with_samples();
        self.invalidate(Mode::TwoGroups);
        self.invalidate(Mode::MultipleGroups);
    }

    /// Choose the samples of every analysis by their metadata values, as the
    /// Sample filter does; an empty selection keeps every sample. Samples
    /// left out take no part in any analysis or plot, and groups left
    /// without samples disappear. Returns how many samples are kept.
    pub fn set_sample_selection(&mut self, selection: SampleSelection) -> Result<usize, String> {
        let metadata = self
            .metadata
            .as_mut()
            .ok_or("Load metadata before choosing samples by it.")?;
        if metadata.selection() == &selection {
            return Ok(metadata.num_selected());
        }
        let kept = metadata
            .set_selection(selection)
            .map_err(|e| e.to_string())?;
        self.refresh_groups();
        self.invalidate(Mode::TwoGroups);
        self.invalidate(Mode::MultipleGroups);
        self.invalidate(Mode::Correlation);
        self.generation += 1;
        Ok(kept)
    }

    /// Keep the samples whose value of `field` is one of `values` (`None`
    /// keeps every sample): the window's Sample filter.
    pub fn set_sample_filter(
        &mut self,
        filter: Option<(&str, &[String])>,
    ) -> Result<usize, String> {
        let selection = match filter {
            Some((field, values)) => SampleSelection {
                conditions: vec![Condition::OneOf {
                    field: field.to_string(),
                    values: values.to_vec(),
                }],
            },
            None => SampleSelection::default(),
        };
        self.set_sample_selection(selection)
    }

    /// The field and values of the Sample filter, if one is set.
    pub fn sample_filter(&self) -> Option<(String, Vec<String>)> {
        match self.metadata.as_ref()?.selection().conditions.as_slice() {
            [Condition::OneOf { field, values }] => Some((field.clone(), values.clone())),
            _ => None,
        }
    }

    /// After the sample filter changes or samples are switched on or off:
    /// the groups that analyses include are those with at least two
    /// samples, and the two groups compared stay as they were while the
    /// sample filter keeps samples of them, even with none switched on (the
    /// analysis then says so), so that ticking a group again restores the
    /// comparison.
    fn refresh_groups(&mut self) {
        let Some(groups) = self.grouping() else {
            return;
        };
        let exists = |session: &Session, g: &str| {
            groups.samples(g).is_some_and(|s| !s.is_empty()) || !session.group_members(g).is_empty()
        };
        let names: Vec<String> = groups
            .names()
            .filter(|g| groups.samples(g).is_some_and(|s| s.len() >= 2))
            .map(str::to_string)
            .collect();
        if !exists(self, &self.groups.group1) {
            self.groups.group1 = names.first().cloned().unwrap_or_default();
        }
        if self
            .groups
            .group2
            .as_deref()
            .is_some_and(|g| !exists(self, g))
            || self.groups.group2.as_ref() == Some(&self.groups.group1)
        {
            self.groups.group2 = names.iter().find(|g| **g != self.groups.group1).cloned();
        }
        self.multi.active_groups = self.groups_with_samples();
    }

    /// Why two groups cannot be compared when group 1 or group 2 is kept by
    /// the sample filter but has no sample switched on: it was unticked.
    fn unticked_group(&self) -> Option<String> {
        let groups = self.grouping()?;
        std::iter::once(&self.groups.group1)
            .chain(self.groups.group2.as_ref())
            .find(|g| {
                !g.is_empty()
                    && groups.samples(g).is_none_or(|s| s.is_empty())
                    && !self.group_members(g).is_empty()
            })
            .map(|g| {
                format!(
                    "{g} has no samples switched on: tick it in the Data panel, \
                     or choose another group."
                )
            })
    }

    /// The groups of the group field with at least one sample switched on
    /// (and kept by the sample filter): the groups ticked in the group list.
    fn groups_with_samples(&self) -> Vec<String> {
        let Some(groups) = self.grouping() else {
            return Vec::new();
        };
        groups
            .names()
            .filter(|g| groups.samples(g).is_some_and(|s| !s.is_empty()))
            .map(str::to_string)
            .collect()
    }

    /// Every sample of a group of the group field that the sample filter
    /// keeps, switched on or not.
    pub fn group_members(&self, group: &str) -> Vec<String> {
        let (Some(metadata), Some(field)) = (&self.metadata, &self.group_field) else {
            return Vec::new();
        };
        metadata
            .samples()
            .iter()
            .filter(|s| metadata.is_selected(s) && metadata.value(s, field) == Some(group))
            .cloned()
            .collect()
    }

    /// Tick or untick a group in the group list: switch every sample of the
    /// group on or off, as the metadata table does, so that the group's
    /// samples take part in every analysis or in none.
    pub fn set_group_ticked(&mut self, group: &str, ticked: bool) {
        let members = self.group_members(group);
        self.set_samples_active(&members, ticked);
    }

    /// After samples are switched on or off: the ticked groups are those
    /// with a sample switched on, and the two groups compared stay as they
    /// were while they have samples.
    fn samples_switched(&mut self) {
        self.refresh_groups();
        self.invalidate(Mode::TwoSamples);
        self.invalidate(Mode::TwoGroups);
        self.invalidate(Mode::MultipleGroups);
        self.invalidate(Mode::Correlation);
        self.generation += 1;
    }

    /// Add a metadata field, with the value of each sample named in
    /// `values` and `default` for the others. Without metadata, metadata
    /// is made for the samples of the profile, grouped by the new field.
    /// Nothing changes if the field cannot be added.
    pub fn add_metadata_field(
        &mut self,
        name: &str,
        values: &std::collections::HashMap<String, String>,
        default: &str,
    ) -> Result<(), String> {
        let tree = self.tree.as_ref().ok_or("No profile is loaded.")?;
        let made = self.metadata.is_none();
        let mut metadata = match &self.metadata {
            Some(metadata) => metadata.clone(),
            None => Metadata::for_samples(tree),
        };
        let mut unknown: Vec<&str> = values
            .keys()
            .map(String::as_str)
            .filter(|sample| !metadata.contains(sample))
            .collect();
        if !unknown.is_empty() {
            unknown.sort_unstable();
            return Err(format!(
                "No sample of the metadata is named {}.",
                unknown.join(", ")
            ));
        }
        let row: Vec<String> = metadata
            .samples()
            .iter()
            .map(|sample| {
                values
                    .get(sample)
                    .map_or(default, String::as_str)
                    .to_string()
            })
            .collect();
        metadata
            .add_field(name, row.clone())
            .map_err(|e| e.to_string())?;
        self.metadata = Some(metadata);
        if made {
            self.metadata_name = MADE_METADATA.to_string();
            self.added_fields.made = true;
        }
        self.added_fields.fields.push((name.to_string(), row));
        self.fields_changed(made.then_some(name));
        Ok(())
    }

    /// Make the fields added in STAMP those of `wanted`, taking away the
    /// others (as when adding them is undone).
    pub fn restore_added_fields(&mut self, wanted: &AddedFields) {
        if self.added_fields == *wanted {
            return;
        }
        if let Some(metadata) = &mut self.metadata {
            for (name, _) in &self.added_fields.fields {
                metadata.remove_field(name);
            }
        }
        let first = wanted.fields.first().map(|(name, _)| name.clone());
        match (self.added_fields.made, wanted.made) {
            (true, false) => {
                self.metadata = None;
                self.metadata_name.clear();
            }
            (false, true) => {
                if let Some(tree) = &self.tree {
                    self.metadata = Some(Metadata::for_samples(tree));
                    self.metadata_name = MADE_METADATA.to_string();
                }
            }
            _ => {}
        }
        if let Some(metadata) = &mut self.metadata {
            for (name, row) in &wanted.fields {
                // Added before, so they fit.
                let _ = metadata.add_field(name, row.clone());
            }
        }
        let made_now = wanted.made && !self.added_fields.made;
        self.added_fields = wanted.clone();
        self.fields_changed(if made_now { first.as_deref() } else { None });
        if self.metadata.is_none() {
            self.group_field = None;
            self.reset_groups();
        }
    }

    /// Bring what depends on the list of fields up to date; `group_by` is
    /// the field to group the samples by, for metadata just made.
    fn fields_changed(&mut self, group_by: Option<&str>) {
        self.numeric_fields = self.find_numeric_fields();
        self.fields_holding_numbers = self.find_fields_holding_numbers();
        if let Some(field) = group_by {
            self.set_group_field(field);
        }
        let fields: &[String] = self.metadata.as_ref().map_or(&[], |m| m.fields());
        if self
            .correlation
            .field
            .as_ref()
            .is_none_or(|f| !fields.contains(f))
        {
            self.correlation.field = self.numeric_fields.first().cloned();
            self.invalidate(Mode::Correlation);
        }
    }

    /// The metadata fields a correlation can be made with: those that hold
    /// a number for at least three samples. Worked out once, when the
    /// metadata is loaded, since the window asks for them every frame.
    pub fn numeric_fields(&self) -> Vec<String> {
        self.numeric_fields.clone()
    }

    /// The metadata fields that hold numbers as the plots take them
    /// ([`stamp_plot::ordination_style::is_numeric_field`]: mostly numbers),
    /// for the Plot panel. Worked out when the fields change, since the
    /// window asks for them every frame.
    pub fn fields_holding_numbers(&self) -> &[String] {
        &self.fields_holding_numbers
    }

    fn find_fields_holding_numbers(&self) -> Vec<String> {
        let Some(metadata) = &self.metadata else {
            return Vec::new();
        };
        metadata
            .fields()
            .iter()
            .filter(|field| stamp_plot::ordination_style::is_numeric_field(metadata, field))
            .cloned()
            .collect()
    }

    fn find_numeric_fields(&self) -> Vec<String> {
        let Some(metadata) = &self.metadata else {
            return Vec::new();
        };
        metadata
            .fields()
            .iter()
            .filter(|field| {
                metadata
                    .samples()
                    .iter()
                    .filter(|sample| {
                        metadata
                            .value(sample, field)
                            .and_then(|v| v.trim().parse::<f64>().ok())
                            .is_some_and(f64::is_finite)
                    })
                    .count()
                    >= 3
            })
            .cloned()
            .collect()
    }

    /// The fields an analysis in `mode` is adjusted for, if any.
    pub fn adjust_for(&self, mode: Mode) -> &[String] {
        match mode {
            Mode::TwoSamples => &[],
            Mode::TwoGroups => &self.groups.adjust_for,
            Mode::MultipleGroups => &self.multi.adjust_for,
            Mode::Correlation => &self.correlation.adjust_for,
        }
    }

    /// Choose the metadata fields an analysis in `mode` is adjusted for.
    pub fn set_adjust_for(&mut self, mode: Mode, fields: Vec<String>) {
        match mode {
            Mode::TwoSamples => return,
            Mode::TwoGroups => self.groups.adjust_for = fields,
            Mode::MultipleGroups => self.multi.adjust_for = fields,
            Mode::Correlation => self.correlation.adjust_for = fields,
        }
        self.fit_test_to_adjustment(mode);
        self.invalidate(mode);
    }

    /// When the analysis in `mode` is adjusted for other fields, replace a
    /// test that has no adjusted form with its nearest one that has
    /// (Welch's t-test with the linear model, for example). The tests of
    /// paired samples are kept, and [`Session::adjustment_problem`] says
    /// why they cannot be run. Returns true if the test changed.
    pub fn fit_test_to_adjustment(&mut self, mode: Mode) -> bool {
        if self.adjust_for(mode).is_empty() {
            return false;
        }
        fn fit<T: Copy + PartialEq>(test: &mut T, nearest: Option<T>) -> bool {
            match nearest {
                Some(nearest) if nearest != *test => {
                    *test = nearest;
                    true
                }
                _ => false,
            }
        }
        match mode {
            Mode::TwoSamples => false,
            Mode::TwoGroups => {
                let test = &mut self.groups.analysis.test;
                fit(test, test.nearest_adjustable())
            }
            Mode::MultipleGroups => {
                let test = &mut self.multi.analysis.test;
                fit(test, test.nearest_adjustable())
            }
            Mode::Correlation => {
                let method = &mut self.correlation.analysis.method;
                fit(method, method.nearest_adjustable())
            }
        }
    }

    /// The field that says which samples belong together (the subject each
    /// came from), if the design of `mode` is paired or matched.
    pub fn pair_field(&self, mode: Mode) -> Option<&str> {
        match mode {
            Mode::TwoGroups => self.groups.pair_field.as_deref(),
            Mode::MultipleGroups => self.multi.pair_field.as_deref(),
            Mode::TwoSamples | Mode::Correlation => None,
        }
    }

    /// Say which field pairs (or matches) the samples of the groups of
    /// `mode`, or with `None` that they are not paired, and fit the test of
    /// the features to it ([`fit_test_to_pairing`](Self::fit_test_to_pairing)).
    pub fn set_pair_field(&mut self, mode: Mode, field: Option<String>) {
        let slot = match mode {
            Mode::TwoGroups => &mut self.groups.pair_field,
            Mode::MultipleGroups => &mut self.multi.pair_field,
            Mode::TwoSamples | Mode::Correlation => return,
        };
        if *slot != field {
            *slot = field;
            self.fit_test_to_pairing(mode, true);
            self.invalidate(mode);
        }
    }

    /// Make the test of the features of `mode` agree with the design: with
    /// a field that pairs the samples, the paired form of the test (the
    /// Friedman test for several groups). Without one, and if `unpair` is
    /// set (the field has just been cleared), the unpaired form of a paired
    /// test. Returns true if the test changed.
    pub fn fit_test_to_pairing(&mut self, mode: Mode, unpair: bool) -> bool {
        match mode {
            Mode::TwoGroups => {
                let test = self.groups.analysis.test;
                let fitted = match (&self.groups.pair_field, unpair) {
                    (Some(_), _) => test.paired_form(),
                    (None, true) => test.unpaired_form(),
                    (None, false) => test,
                };
                self.groups.analysis.test = fitted;
                fitted != test
            }
            Mode::MultipleGroups => {
                let test = self.multi.analysis.test;
                let fitted = match (&self.multi.pair_field, unpair) {
                    (Some(_), _) => MultiGroupTest::Friedman,
                    (None, true) if test.is_matched() => MultiGroupTest::KruskalWallis,
                    _ => test,
                };
                self.multi.analysis.test = fitted;
                fitted != test
            }
            Mode::TwoSamples | Mode::Correlation => false,
        }
    }

    /// The name of the effect size the multiple-group analysis gives with
    /// its settings as they are: the measure that goes with the test
    /// (eta-squared, eta-squared (H), Kendall's W or Cramer's V), or partial
    /// eta-squared when it is adjusted for covariates.
    pub fn multi_effect_size_name(&self) -> &'static str {
        if self.multi.adjust_for.is_empty() {
            self.multi.analysis.effect_size().name()
        } else {
            stamp_core::stats::results::PARTIAL_ETA_SQUARED
        }
    }

    /// The settings the community analysis runs with: those chosen, with
    /// the correlation of the correlation analysis, which the Mantel test
    /// and the correlation of diversity with the numeric field use too.
    pub fn community_settings(&self) -> CommunitySettings {
        CommunitySettings {
            correlation: self.correlation.analysis.method,
            ..self.community
        }
    }

    /// True if the analysis in `mode` is adjusted for a single categorical
    /// field, so that the rank tests are the stratified ones.
    pub fn stratifies(&self, mode: Mode) -> bool {
        self.metadata
            .as_ref()
            .is_some_and(|m| stamp_core::stats::adjusted::stratifies(m, self.adjust_for(mode)))
    }

    /// The name of the test that the analysis in `mode` runs: the test
    /// chosen, or, when it is adjusted for other fields, the adjusted
    /// method (such as "Ordinal regression") in its place.
    pub fn test_label(&self, mode: Mode) -> String {
        let adjusting = !self.adjust_for(mode).is_empty();
        let stratified = self.stratifies(mode);
        let adjusted = |method: Option<AdjustedMethod>| {
            method.filter(|_| adjusting).map(|m| m.name().to_string())
        };
        match mode {
            Mode::TwoSamples => self.samples.analysis.test.name().to_string(),
            Mode::TwoGroups => {
                let test = self.groups.analysis.test;
                adjusted(test.adjusted_method_for(stratified))
                    .unwrap_or_else(|| test.name().to_string())
            }
            Mode::MultipleGroups => {
                let test = self.multi.analysis.test;
                adjusted(test.adjusted_method_for(stratified))
                    .unwrap_or_else(|| test.name().to_string())
            }
            Mode::Correlation => {
                let method = self.correlation.analysis.method;
                method
                    .adjusted_name()
                    .filter(|_| adjusting)
                    .unwrap_or(method.name())
                    .to_string()
            }
        }
    }

    /// Why the analysis in `mode` cannot be adjusted for its covariates, if
    /// it cannot: the test has no adjusted form, or a covariate is the
    /// field the samples are grouped or correlated by.
    pub fn adjustment_problem(&self, mode: Mode) -> Option<String> {
        let fields = self.adjust_for(mode);
        if fields.is_empty() {
            return None;
        }
        let (adjustable, name, own_field) = match mode {
            Mode::TwoSamples => return None,
            Mode::TwoGroups => (
                self.groups.analysis.test.can_be_adjusted(),
                self.groups.analysis.test.name(),
                self.group_field.as_ref(),
            ),
            Mode::MultipleGroups => (
                self.multi.analysis.test.can_be_adjusted(),
                self.multi.analysis.test.name(),
                self.group_field.as_ref(),
            ),
            Mode::Correlation => (
                self.correlation.analysis.method.can_be_adjusted(),
                self.correlation.analysis.method.name(),
                self.correlation.field.as_ref(),
            ),
        };
        if !adjustable {
            return Some(format!(
                "The {name} cannot be adjusted for other fields; choose another test or \
                 clear \"Adjust for\"."
            ));
        }
        if let Some(own) = own_field.filter(|f| fields.contains(f)) {
            return Some(format!(
                "\"{own}\" is the field being analysed and cannot also be adjusted for."
            ));
        }
        None
    }

    /// The metadata of an analysis adjusted for `fields`: samples with no
    /// value for one of them are switched off. Also the number of the
    /// samples of the analysis (`scope`) that were switched off.
    fn adjusted_metadata(&self, fields: &[String], scope: Scope<'_>) -> Option<(Metadata, usize)> {
        let metadata = self.metadata.as_ref()?;
        let (adjusted, left_out) = metadata.leave_out_missing(fields);
        Some((adjusted, metadata.count_in(&left_out, scope)))
    }

    /// The samples grouped by the chosen metadata field.
    pub fn grouping(&self) -> Option<Arc<Groups>> {
        let metadata = self.metadata.as_ref()?;
        let field = self.group_field.as_deref()?;
        let key = (
            metadata.revision(),
            field.to_string(),
            self.group_order.clone(),
        );
        let mut cache = self
            .grouping_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((cached, groups)) = &*cache {
            if *cached == key {
                return groups.clone();
            }
        }
        let groups = metadata
            .groups(field)
            .ok()
            .map(|groups| Arc::new(groups.in_order(&self.group_order)));
        *cache = Some((key, groups.clone()));
        groups
    }

    /// The groups of the group field in the order they are listed: the
    /// order the user gave them, or alphabetical.
    pub fn group_order(&self) -> Vec<String> {
        self.grouping()
            .map(|groups| groups.names().map(str::to_string).collect())
            .unwrap_or_default()
    }

    /// The order the user has given the groups, empty if none, for undoing
    /// a change.
    pub fn chosen_group_order(&self) -> Vec<String> {
        self.group_order.clone()
    }

    /// List the groups of the group field in this order, in the group
    /// list, the analyses, the tables and the plots. Groups that `order`
    /// does not name follow the others alphabetically; an empty order is
    /// alphabetical. The groups take the colors and marker shapes of
    /// their new places (a color chosen for a group stays with it).
    pub fn set_group_order(&mut self, order: Vec<String>) {
        if order == self.group_order {
            return;
        }
        self.group_order = order;
        // The groups of the multiple-group analysis are in the new order.
        // When they are the same groups, the results are put in that order
        // rather than computed again: no test depends on it.
        let active = self.groups_with_samples();
        let same_groups = active.len() == self.multi.active_groups.len()
            && active.iter().all(|g| self.multi.active_groups.contains(g));
        self.multi.active_groups = active;
        let index = mode_index(Mode::MultipleGroups);
        if same_groups
            && self.multi.output.is_some()
            && !self.dirty[index]
            && (!self.is_running(Mode::MultipleGroups) || self.regrouping)
        {
            self.regroup = true;
        } else {
            self.invalidate(Mode::MultipleGroups);
        }
        // The two groups compared stay as chosen; only the samples of "all
        // other samples" follow the order of the groups.
        if self.groups.group2.is_none() {
            self.invalidate(Mode::TwoGroups);
        }
        self.generation += 1;
    }

    /// Move a group to `position` (from zero) in the list of groups.
    pub fn move_group(&mut self, group: &str, position: usize) {
        let mut order = self.group_order();
        let Some(from) = order.iter().position(|g| g == group) else {
            return;
        };
        let name = order.remove(from);
        order.insert(position.min(order.len()), name);
        self.set_group_order(order);
    }

    /// Include or exclude samples from the group analyses, as the metadata
    /// table does.
    pub fn set_samples_active(&mut self, samples: &[String], active: bool) {
        let Some(metadata) = &mut self.metadata else {
            return;
        };
        let mut changed = false;
        // Only the samples the Sample filter keeps are switched, as the
        // metadata table's tick boxes do (those it leaves out are greyed
        // out there); and a sample is compared with whether it is ticked,
        // not with whether it takes part, or switching on would change
        // the samples the filter leaves out every time.
        for sample in samples {
            if metadata.is_selected(sample) && metadata.is_switched_on(sample) != active {
                metadata.set_active(sample, active);
                changed = true;
            }
        }
        if changed {
            self.samples_switched();
        }
    }

    /// The samples switched off by hand (unticked in the metadata table),
    /// for undoing a change.
    pub fn switched_off_samples(&self) -> Vec<String> {
        let Some(metadata) = &self.metadata else {
            return Vec::new();
        };
        metadata
            .samples()
            .iter()
            .filter(|s| !metadata.is_switched_on(s))
            .cloned()
            .collect()
    }

    /// Switch off exactly `off`, and every other sample on, as returned by
    /// [`Session::switched_off_samples`].
    pub fn set_switched_off_samples(&mut self, off: &[String]) {
        let Some(metadata) = &mut self.metadata else {
            return;
        };
        let mut changed = false;
        for sample in metadata.samples().to_vec() {
            let on = !off.contains(&sample);
            if metadata.is_switched_on(&sample) != on {
                metadata.set_active(&sample, on);
                changed = true;
            }
        }
        if changed {
            self.samples_switched();
        }
    }

    /// Samples whose value of a metadata field stands in `relation` to
    /// `value`. In a numeric field ([`Metadata::is_numeric`]: numbers,
    /// some of them perhaps missing) a number is compared as a number, and
    /// a sample with a missing value never matches; `= NA` (a missing
    /// value as `value`) picks out the samples with that marker. Values of
    /// other fields are compared as text.
    pub fn samples_matching(&self, field: &str, relation: Relation, value: &str) -> Vec<String> {
        use stamp_core::metadata::number;
        let Some(metadata) = &self.metadata else {
            return Vec::new();
        };
        let numeric = metadata.is_numeric(field);
        let limit = number(value);
        metadata
            .samples()
            .iter()
            .filter(|sample| {
                let Some(own) = metadata.value(sample, field) else {
                    return false;
                };
                let ordering = match (numeric, limit) {
                    (true, Some(b)) => number(own).and_then(|a| a.partial_cmp(&b)),
                    // Only the very marker chosen is equal to a missing value.
                    (true, None) => {
                        (own.trim() == value.trim()).then_some(std::cmp::Ordering::Equal)
                    }
                    (false, _) => Some(own.cmp(value)),
                };
                ordering == Some(relation.ordering())
            })
            .cloned()
            .collect()
    }

    /// Samples of the metadata whose name stands in `relation` to `value`,
    /// compared as text, as [`Session::samples_matching`] compares the
    /// values of a field that is not numeric.
    pub fn samples_named(&self, relation: Relation, value: &str) -> Vec<String> {
        let Some(metadata) = &self.metadata else {
            return Vec::new();
        };
        metadata
            .samples()
            .iter()
            .filter(|sample| sample.as_str().cmp(value) == relation.ordering())
            .cloned()
            .collect()
    }

    /// Put the settings of the analysis of `mode` back as a new session
    /// has them: the test and its options, the filters, the post-hoc test
    /// of multiple groups, and the settings of the community statistics.
    /// What is compared (the samples or groups, the pairing, the fields
    /// adjusted for, the correlation's field) stays as it is, as do the
    /// other analyses, except that they share the community settings.
    pub fn restore_defaults(&mut self, mode: Mode) {
        let fresh = Session::default();
        match mode {
            Mode::TwoSamples => {
                self.samples.analysis = fresh.samples.analysis;
                self.samples.filter = fresh.samples.filter;
            }
            Mode::TwoGroups => {
                self.groups.analysis = fresh.groups.analysis;
                self.groups.filter = fresh.groups.filter;
            }
            Mode::MultipleGroups => {
                self.multi.analysis = fresh.multi.analysis;
                self.multi.filter = fresh.multi.filter;
                self.multi.post_hoc_test = fresh.multi.post_hoc_test;
                self.multi.post_hoc_coverage = fresh.multi.post_hoc_coverage;
            }
            Mode::Correlation => {
                self.correlation.analysis = fresh.correlation.analysis;
                self.correlation.filter = fresh.correlation.filter;
            }
        }
        if mode != Mode::TwoSamples {
            self.community = fresh.community;
        }
        self.invalidate(mode);
    }

    /// Mark one analysis as needing to be run again.
    pub fn invalidate(&mut self, mode: Mode) {
        self.dirty[mode_index(mode)] = true;
    }

    /// Mark every analysis as out of date, after a change to the profile
    /// level or another shared setting.
    pub fn invalidate_all(&mut self) {
        self.dirty = [true; 4];
    }

    /// True while an analysis of this kind is running.
    pub fn is_running(&self, mode: Mode) -> bool {
        self.jobs[mode_index(mode)].is_some()
    }

    /// Progress of the running analysis, from 0 to 1.
    pub fn progress(&self, mode: Mode) -> Option<f32> {
        self.jobs[mode_index(mode)].as_ref().map(Job::fraction)
    }

    /// Why the analysis of `mode` has no results, if it failed or was
    /// cancelled.
    pub fn error(&self, mode: Mode) -> Option<&str> {
        self.errors[mode_index(mode)].as_deref()
    }

    fn set_error(&mut self, mode: Mode, message: impl Into<String>) {
        self.errors[mode_index(mode)] = Some(message.into());
    }

    /// Forget the results of `mode`, which no longer match its settings.
    fn clear_output(&mut self, mode: Mode) {
        match mode {
            Mode::TwoSamples => replace_output(&mut self.samples.output, None),
            Mode::TwoGroups => replace_output(&mut self.groups.output, None),
            Mode::MultipleGroups => replace_output(&mut self.multi.output, None),
            Mode::Correlation => replace_output(&mut self.correlation.output, None),
        }
    }

    /// Stop the running analysis of `mode`. Its earlier results are
    /// cleared too: they were made with settings that have since changed.
    pub fn cancel(&mut self, mode: Mode) {
        let index = mode_index(mode);
        if mode == Mode::MultipleGroups {
            self.regroup = false;
            self.regrouping = false;
        }
        if self.jobs[index].take().is_some() {
            self.clear_output(mode);
            self.set_error(
                mode,
                "The analysis was cancelled. Change a setting to run it again.",
            );
            self.generation += 1;
        }
    }

    /// Start any analysis that is out of date for `mode` and collect finished
    /// results. Returns true if work is still in progress, so the caller
    /// should check again soon.
    pub fn update(&mut self, mode: Mode) -> bool {
        let index = mode_index(mode);
        if mode == Mode::MultipleGroups {
            if self.dirty[index] {
                // Computed again, in the order of the groups when it starts.
                self.regroup = false;
                self.regrouping = false;
            } else if std::mem::take(&mut self.regroup) {
                // In place of putting them in an order since changed, if
                // that is still going on.
                match self.regroup_job() {
                    Some(job) => {
                        self.jobs[index] = Some(job);
                        self.regrouping = true;
                    }
                    None => self.dirty[index] = true,
                }
            }
        }
        if self.dirty[index] {
            self.dirty[index] = false;
            self.errors[index] = None;
            // Dropping a running job cancels it.
            self.jobs[index] = self.start(mode);
            if self.jobs[index].is_none() {
                // Nothing could be started: the results are gone, and the
                // views should show why.
                self.generation += 1;
            }
        }

        let mut finished = None;
        if let Some(job) = &self.jobs[index] {
            match job.poll() {
                Ok(outcome) => finished = Some(outcome),
                Err(true) => return true,
                Err(false) => {
                    finished = Some(Err("The analysis stopped unexpectedly.".to_string()))
                }
            }
        }
        if let Some(outcome) = finished {
            self.jobs[index] = None;
            if mode == Mode::MultipleGroups {
                self.regrouping = false;
            }
            self.generation += 1;
            match outcome {
                Ok(Finished::Samples(output)) => {
                    replace_output(&mut self.samples.output, shared(output))
                }
                Ok(Finished::Groups(output)) => {
                    replace_output(&mut self.groups.output, shared(output))
                }
                Ok(Finished::Multi(output)) => {
                    replace_output(&mut self.multi.output, shared(output))
                }
                Ok(Finished::Correlation(output)) => {
                    replace_output(&mut self.correlation.output, shared(output))
                }
                Err(message) => {
                    // The earlier results no longer match the settings.
                    self.clear_output(mode);
                    self.set_error(mode, message);
                    return false;
                }
            }
            self.errors[index] = None;
            // The correction may have been changed while the job ran with
            // the one chosen when it started.
            if let Some(chosen) = self.output_correction_mismatch(mode) {
                self.set_correction(mode, chosen);
            }
            self.keep_selection_valid(mode);
        }
        false
    }

    /// A job putting the results of the multiple-group analysis in the
    /// current order of the groups. `None` if they are not results of
    /// the same groups, which must then be computed again.
    fn regroup_job(&self) -> Option<Job<Outcome>> {
        let (profile, results) = self.multi.output.clone()?;
        let order: Vec<String> = self
            .group_order()
            .into_iter()
            .filter(|g| profile.group_names.contains(g))
            .collect();
        if order.len() != profile.group_names.len() {
            return None;
        }
        Some(Job::spawn(move |_| {
            let Some((profile, from)) = profile.with_groups_in_order(&order) else {
                return Err("The groups could not be put in their new order.".to_string());
            };
            let results = results.with_groups_in_order(&from);
            Ok(Finished::Multi(Some((profile, results))))
        }))
    }

    /// Run the analysis of `mode` to completion. For tests and scripts.
    pub fn run_to_completion(&mut self, mode: Mode) {
        while self.update(mode) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// The order in which the community tests and the ordinations take
    /// the samples of the analysis of `mode` (`samples`, in the order of
    /// its profile): the groups of the group field in alphabetical order,
    /// whatever order they are listed in, the samples of a group in the
    /// order given, and for two groups those of group 1 first. Putting the
    /// groups in another order then changes no result, and results are
    /// those of `stamp-cli`, which takes the groups in alphabetical order.
    /// Indices into `samples`.
    pub fn computing_order(&self, mode: Mode, samples: &[String]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..samples.len()).collect();
        if !matches!(mode, Mode::TwoGroups | Mode::MultipleGroups) {
            return order;
        }
        let groups = self.grouping();
        let mut group_of: std::collections::HashMap<&str, &str> = Default::default();
        if let Some(groups) = &groups {
            for name in groups.names() {
                for sample in groups.samples(name).unwrap_or_default() {
                    group_of.insert(sample.as_str(), name);
                }
            }
        }
        let first: std::collections::HashSet<&str> = match (&self.groups.output, mode) {
            (Some((profile, _)), Mode::TwoGroups) => {
                let n = profile.samples_in_group1().len();
                profile.profile.sample_names[..n]
                    .iter()
                    .map(String::as_str)
                    .collect()
            }
            _ => Default::default(),
        };
        let key = |i: usize| {
            let sample = samples[i].as_str();
            let second = mode == Mode::TwoGroups && !first.contains(sample);
            (second, group_of.get(sample).copied().unwrap_or(""), i)
        };
        order.sort_by_key(|&i| key(i));
        order
    }

    /// What the community analysis of `mode` is computed from: the samples
    /// of the analysis's results, by its groups or numeric field, with its
    /// covariates. `None` while there are no results, and for two samples.
    fn community_inputs(&self, mode: Mode) -> Option<(Vec<String>, CommunityDesign, Covariates)> {
        let field = self.group_field.clone().unwrap_or_default();
        match mode {
            Mode::TwoSamples => None,
            Mode::TwoGroups => {
                let (profile, _) = self.groups.output.as_ref()?;
                let first = profile.samples_in_group1().len();
                let samples = profile.profile.sample_names.clone();
                let of_sample = (0..samples.len())
                    .map(|i| usize::from(i >= first))
                    .collect();
                Some((
                    samples,
                    CommunityDesign::Groups {
                        field,
                        names: vec![profile.group_name1.clone(), profile.group_name2.clone()],
                        of_sample,
                        subjects: self.community_subjects(mode),
                    },
                    profile.covariates.clone(),
                ))
            }
            Mode::MultipleGroups => {
                let (profile, _) = self.multi.output.as_ref()?;
                let of_sample = profile
                    .samples_in_groups()
                    .iter()
                    .enumerate()
                    .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                    .collect();
                Some((
                    profile.profile.sample_names.clone(),
                    CommunityDesign::Groups {
                        field,
                        names: profile.group_names.clone(),
                        of_sample,
                        subjects: self.community_subjects(mode),
                    },
                    profile.covariates.clone(),
                ))
            }
            Mode::Correlation => {
                let (profile, _) = self.correlation.output.as_ref()?;
                Some((
                    profile.profile.sample_names.clone(),
                    CommunityDesign::Numeric {
                        field: profile.field.clone(),
                        values: profile.values.clone(),
                    },
                    profile.covariates.clone(),
                ))
            }
        }
    }

    /// The samples the community analysis of `mode` compares, in the order
    /// of its profile, each with its group (none in a correlation). `None`
    /// while there are no results, and for two samples.
    pub fn community_samples(&self, mode: Mode) -> Option<(Vec<String>, Vec<Option<String>>)> {
        let (samples, design, _) = self.community_inputs(mode)?;
        let groups = match design {
            CommunityDesign::Groups {
                names, of_sample, ..
            } => of_sample
                .iter()
                .map(|&group| names.get(group).cloned())
                .collect(),
            CommunityDesign::Numeric { .. } => vec![None; samples.len()],
        };
        Some((samples, groups))
    }

    /// For the paired or matched groups of the results of `mode`: the
    /// subject of each sample of the analysis's profile, which lists the
    /// samples of each group subject by subject. `None` if the groups are
    /// not paired.
    pub fn community_subjects(&self, mode: Mode) -> Option<Vec<usize>> {
        match mode {
            Mode::TwoGroups => {
                let (profile, results) = self.groups.output.as_ref()?;
                results.analysis.test.is_paired().then(|| {
                    let first = profile.samples_in_group1().len();
                    (0..profile.profile.sample_names.len())
                        .map(|i| if i < first { i } else { i - first })
                        .collect()
                })
            }
            Mode::MultipleGroups => {
                let (profile, results) = self.multi.output.as_ref()?;
                results.analysis.test.is_matched().then(|| {
                    profile
                        .samples_in_groups()
                        .iter()
                        .flat_map(|members| 0..members.len())
                        .collect()
                })
            }
            Mode::TwoSamples | Mode::Correlation => None,
        }
    }

    /// Start the community analysis of `mode` if what it is computed from
    /// has changed, and collect its outcome once finished. Returns true
    /// while it runs, so the caller should check again soon. It waits for
    /// the analysis of the features, whose samples it uses.
    pub fn update_community(&mut self, mode: Mode) -> bool {
        use std::hash::{Hash, Hasher};
        let index = mode_index(mode);
        let numeric = mode == Mode::Correlation;
        let chosen = self.community_settings();
        // Results for another distance, treatment of the samples or number
        // of permutations are not shown as those of the current settings,
        // even while the analysis of the features runs.
        let slot = &mut self.community_runs[index];
        if let Some(Ok(results)) = &slot.outcome {
            if !results.settings.same_permutation_tests(&chosen, numeric) {
                *slot = CommunitySlot::default();
                self.community_generation += 1;
            }
        }
        if self.is_running(mode) || self.dirty[index] {
            return false;
        }
        let Some(tree) = self.tree.clone() else {
            return false;
        };
        let settings = format!(
            "{:?}|{:?}|{}|{:?}",
            self.community.distance,
            self.community.normalisation,
            self.community.permutations,
            numeric.then_some(chosen.correlation),
        );
        // What the analysis's results are made of changes only with them
        // (and the group field, which names the groups).
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (
            self.generation,
            &self.group_field,
            &settings,
            &self.profile_level,
            format!("{:?}", self.unclassified),
            self.seed,
            Arc::as_ptr(&tree) as usize,
        )
            .hash(&mut hasher);
        let checked = hasher.finish().max(1);
        if self.community_runs[index].checked != checked {
            let Some((samples, design, covariates)) = self.community_inputs(mode) else {
                let slot = &mut self.community_runs[index];
                slot.checked = checked;
                if slot.key != 0 {
                    *slot = CommunitySlot::default();
                    self.community_generation += 1;
                }
                return false;
            };
            // Computed in an order that does not depend on the order of the
            // groups ([`Session::computing_order`]).
            let order = self.computing_order(mode, &samples);
            let (samples, design, covariates) = design_in_order(
                &samples,
                design,
                &covariates,
                &order,
                mode == Mode::MultipleGroups,
            );
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            // The diversity test (and, for groups, the correlation) is left
            // out: it changes no permutation test, and the tests of diversity
            // are run again below without them. The samples and design are
            // described whatever their order, so that putting the groups in
            // another order keeps the results, which name their groups.
            (
                design_whatever_the_order(&samples, &design, &covariates),
                &settings,
                &self.profile_level,
                format!("{:?}", self.unclassified),
                self.seed,
                Arc::as_ptr(&tree) as usize,
            )
                .hash(&mut hasher);
            let key = hasher.finish().max(1);
            let slot = &mut self.community_runs[index];
            slot.checked = checked;
            if slot.key != key {
                slot.key = key;
                slot.outcome = None;
                slot.inputs = Some((design.clone(), covariates.clone()));
                let (level, unclassified, settings, seed) = (
                    self.profile_level.clone(),
                    self.unclassified,
                    chosen,
                    self.seed,
                );
                let mut design = Some((design, covariates));
                let mut run: Option<CommunityAnalysisRun> = None;
                let mut last = String::new();
                slot.job = Some(Job::spawn_steps(move |progress, out_of_time| {
                    if run.is_none() {
                        let names: Vec<&str> = samples.iter().map(String::as_str).collect();
                        let mut rng = rng_from_seed(seed);
                        let table = tree
                            .profile(&names, None, &level, unclassified)
                            .map_err(|e| e.to_string())
                            .and_then(|profile| {
                                CommunityTable::new(&profile, settings.normalisation, &mut rng)
                                    .map_err(str::to_string)
                            });
                        let table = match table {
                            Ok(table) => table,
                            Err(message) => return Some(Some(Err(message))),
                        };
                        let (design, covariates) = design.take()?;
                        run = Some(CommunityAnalysisRun::new(
                            &table, design, covariates, settings, rng,
                        ));
                    }
                    let current = run.as_mut()?;
                    let mut pace = |stage: &str, done: usize, total: usize| {
                        if !progress.report_stage(stage, done, total) {
                            Control::Cancel
                        } else if last != stage {
                            last = stage.to_string();
                            Control::Pause
                        } else if out_of_time() {
                            Control::Pause
                        } else {
                            Control::Continue
                        }
                    };
                    match current.advance(&mut pace) {
                        Step::Done(results) => Some(Some(Ok(results))),
                        Step::Paused => None,
                        Step::Cancelled => Some(None),
                    }
                }));
                self.community_generation += 1;
            }
        }
        let slot = &mut self.community_runs[index];
        if let Some(job) = &slot.job {
            let outcome = match job.poll() {
                Err(true) => return true,
                Ok(Some(Ok(results))) => Ok(Arc::new(results)),
                Ok(Some(Err(message))) => Err(message),
                Ok(None) => Err(COMMUNITY_CANCELLED.to_string()),
                Err(false) => Err("The community tests stopped unexpectedly.".to_string()),
            };
            slot.job = None;
            slot.outcome = Some(outcome);
            self.community_generation += 1;
        }
        // Another diversity test (or a job started before it was chosen):
        // the tests of diversity alone are run again, which takes no time.
        if let (Some(Ok(results)), Some((design, covariates))) = (&slot.outcome, &slot.inputs) {
            if results.settings != chosen {
                let refreshed = results.with_diversity_tests(design, covariates, chosen);
                slot.outcome = Some(Ok(Arc::new(refreshed)));
                self.community_generation += 1;
            }
        }
        false
    }

    /// The outcome of the community analysis of `mode`, once it has one.
    pub fn community_outcome(&self, mode: Mode) -> Option<&CommunityOutcome> {
        self.community_runs[mode_index(mode)].outcome.as_ref()
    }

    /// The results of the community analysis of `mode`, if it has them.
    pub fn community_results(&self, mode: Mode) -> Option<&Arc<CommunityResults>> {
        self.community_outcome(mode)?.as_ref().ok()
    }

    /// What the running community analysis of `mode` is doing, and how
    /// many of how many pieces of it are done.
    pub fn community_progress(&self, mode: Mode) -> Option<(String, (usize, usize))> {
        let job = self.community_runs[mode_index(mode)].job.as_ref()?;
        Some((job.progress().stage(), job.progress().counts()))
    }

    /// Stop the running community analysis of `mode`. It is not started
    /// again until something it is computed from changes, or
    /// [`rerun_community`](Self::rerun_community) is called.
    pub fn cancel_community(&mut self, mode: Mode) {
        let slot = &mut self.community_runs[mode_index(mode)];
        if slot.job.take().is_some() {
            slot.outcome = Some(Err(COMMUNITY_CANCELLED.to_string()));
            self.community_generation += 1;
        }
    }

    /// Compute the community analysis of `mode` again (after it was
    /// cancelled).
    pub fn rerun_community(&mut self, mode: Mode) {
        self.community_runs[mode_index(mode)] = CommunitySlot::default();
        self.community_generation += 1;
    }

    /// What ANCOM of `mode` is computed from: the profile of the
    /// analysis's results, the group of each of its samples, and a text
    /// that tells apart profiles that differ, cheaply (from what the
    /// profile is made of rather than its counts) and whatever the order of
    /// the groups of a multiple-group analysis, which changes no W.
    fn ancom_inputs(&self, mode: Mode) -> Option<(AncomSource, Vec<usize>, String)> {
        let (source, groups, labels): (AncomSource, Vec<usize>, Vec<String>) = match mode {
            Mode::TwoGroups => {
                let (profile, _) = self.groups.output.as_ref()?;
                let first = profile.samples_in_group1().len();
                let groups: Vec<usize> = (0..profile.profile.sample_names.len())
                    .map(|i| usize::from(i >= first))
                    .collect();
                // The first group is the one the effect is measured from.
                let labels = groups.iter().map(|g| g.to_string()).collect();
                (AncomSource::Two(Arc::clone(profile)), groups, labels)
            }
            Mode::MultipleGroups => {
                let (profile, _) = self.multi.output.as_ref()?;
                let groups: Vec<usize> = profile
                    .samples_in_groups()
                    .iter()
                    .enumerate()
                    .flat_map(|(group, members)| std::iter::repeat_n(group, members.len()))
                    .collect();
                let labels = groups
                    .iter()
                    .map(|&g| profile.group_names[g].clone())
                    .collect();
                (AncomSource::Multi(Arc::clone(profile)), groups, labels)
            }
            Mode::TwoSamples | Mode::Correlation => return None,
        };
        let samples = &source.profile().sample_names;
        let mut each: Vec<(&str, &str)> = samples
            .iter()
            .zip(&labels)
            .map(|(sample, label)| (sample.as_str(), label.as_str()))
            .collect();
        each.sort_unstable();
        let made_of = format!(
            "{:?}|{}|{:?}|{:?}|{:?}|{each:?}",
            self.tree.as_ref().map(Arc::as_ptr),
            self.profile_level,
            self.parent(),
            self.unclassified,
            source.profile().num_features(),
        );
        Some((source, groups, made_of))
    }

    /// Run ANCOM for the results of `mode` if it is `wanted` (its plot or
    /// table is shown, or it was asked for) and what it is computed from
    /// has changed, and collect its outcome once finished. Returns true
    /// while it runs. Unlike the community tests it is not run unasked: it
    /// tests the log ratio of every pair of features, which takes a while
    /// with thousands of features.
    pub fn update_ancom(&mut self, mode: Mode, wanted: bool) -> bool {
        use std::hash::{Hash, Hasher};
        let index = mode_index(mode);
        if self.is_running(mode) || self.dirty[index] {
            return false;
        }
        let settings = self.ancom;
        if wanted && self.ancom_runs[index].seen != Some((self.generation, settings)) {
            let inputs = self.ancom_inputs(mode);
            let slot = &mut self.ancom_runs[index];
            slot.seen = Some((self.generation, settings));
            let Some((source, groups, made_of)) = inputs else {
                if slot.key != 0 {
                    *slot = AncomSlot::default();
                    self.community_generation += 1;
                }
                return false;
            };
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            // The cut-off on W is not part of the key: it is applied to
            // the outcome as it is (below).
            (
                made_of,
                settings.test,
                settings.alpha.to_bits(),
                settings.min_prevalence.to_bits(),
            )
                .hash(&mut hasher);
            let key = hasher.finish().max(1);
            if slot.key != key {
                slot.key = key;
                slot.outcome = None;
                let mut source = Some(source);
                let mut run: Option<AncomRun> = None;
                slot.job = Some(Job::spawn_steps(move |progress, out_of_time| {
                    if run.is_none() {
                        if !progress.report_stage("Preparing ANCOM", 0, 0) {
                            return Some(None);
                        }
                        // The counts sample by sample.
                        let profile = source.take()?;
                        let samples = profile.profile().counts_by_sample();
                        match AncomRun::new(
                            &samples,
                            &groups,
                            settings.test,
                            settings.alpha,
                            settings.detection,
                            settings.min_prevalence / 100.0,
                        ) {
                            Ok(new) => run = Some(new),
                            Err(refusal) => return Some(Some(Err(refusal.message()))),
                        }
                    }
                    let current = run.as_mut()?;
                    match current.advance(&mut |done, total| {
                        if !progress.report_stage("Log-ratios of feature", done, total) {
                            Control::Cancel
                        } else if out_of_time() {
                            Control::Pause
                        } else {
                            Control::Continue
                        }
                    }) {
                        Step::Done(result) => Some(Some(Ok(result))),
                        Step::Paused => None,
                        Step::Cancelled => Some(None),
                    }
                }));
                self.community_generation += 1;
            }
        }
        let detection = self.ancom.detection;
        let slot = &mut self.ancom_runs[index];
        // Another cut-off on W is applied to the W already found.
        if let Some(Ok(result)) = &slot.outcome {
            if result.detection != detection {
                let redone = result.as_ref().clone().with_detection(detection);
                slot.outcome = Some(Ok(Arc::new(redone)));
                self.community_generation += 1;
            }
        }
        let Some(job) = &slot.job else {
            return false;
        };
        let outcome = match job.poll() {
            Err(true) => return true,
            // The cut-off may have been changed while it ran.
            Ok(Some(Ok(result))) => Ok(Arc::new(result.with_detection(detection))),
            Ok(Some(Err(message))) => Err(message),
            Ok(None) => Err(ANCOM_CANCELLED.to_string()),
            Err(false) => Err("ANCOM stopped unexpectedly.".to_string()),
        };
        slot.job = None;
        slot.outcome = Some(outcome);
        self.community_generation += 1;
        false
    }

    /// The outcome of ANCOM for `mode`, once it has one. It is that of the
    /// current results and settings only if ANCOM is kept up to date (see
    /// [`update_ancom`](Self::update_ancom)).
    pub fn ancom_outcome(&self, mode: Mode) -> Option<&AncomOutcome> {
        let slot = &self.ancom_runs[mode_index(mode)];
        // Not shown as the outcome of other results or settings.
        (slot.seen == Some((self.generation, self.ancom)))
            .then_some(slot.outcome.as_ref())
            .flatten()
    }

    /// True if ANCOM of `mode` has been looked at for the current results
    /// and settings and is not running: its outcome, if it has none, will
    /// not come (its groups cannot be compared).
    pub fn ancom_settled(&self, mode: Mode) -> bool {
        let slot = &self.ancom_runs[mode_index(mode)];
        slot.seen == Some((self.generation, self.ancom)) && slot.job.is_none()
    }

    /// What the running ANCOM of `mode` is doing, and how many of how many
    /// pieces of it are done.
    pub fn ancom_progress(&self, mode: Mode) -> Option<(String, (usize, usize))> {
        let job = self.ancom_runs[mode_index(mode)].job.as_ref()?;
        Some((job.progress().stage(), job.progress().counts()))
    }

    /// Stop the running ANCOM of `mode`; it is not started again until
    /// something it is computed from changes, or
    /// [`rerun_ancom`](Self::rerun_ancom) is called.
    pub fn cancel_ancom(&mut self, mode: Mode) {
        let slot = &mut self.ancom_runs[mode_index(mode)];
        if slot.job.take().is_some() {
            slot.outcome = Some(Err(ANCOM_CANCELLED.to_string()));
            self.community_generation += 1;
        }
    }

    /// Compute ANCOM for `mode` again (after it was cancelled).
    pub fn rerun_ancom(&mut self, mode: Mode) {
        self.ancom_runs[mode_index(mode)] = AncomSlot::default();
        self.community_generation += 1;
    }

    /// Run the feature analysis and then the community analysis of `mode`
    /// to completion. For tests and scripts.
    pub fn run_community_to_completion(&mut self, mode: Mode) {
        self.run_to_completion(mode);
        while self.update_community(mode) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn parent(&self) -> Option<String> {
        self.parent_level.clone()
    }

    fn start(&mut self, mode: Mode) -> Option<Job<Outcome>> {
        let tree = Arc::clone(self.tree.as_ref()?);
        let (parent, level, unclassified) =
            (self.parent(), self.profile_level.clone(), self.unclassified);
        let (stats, seed) = (self.stats, self.seed);
        match mode {
            Mode::TwoSamples => {
                let (s1, s2) = (self.samples.sample1.clone(), self.samples.sample2.clone());
                let analysis = self.samples.analysis;
                // The profile, the run and its random numbers, made on the
                // first step and kept until the last.
                let mut state = None;
                Some(Job::spawn_steps(move |progress, out_of_time| {
                    if state.is_none() {
                        match tree.sample_profile(&s1, &s2, parent.as_deref(), &level, unclassified)
                        {
                            Ok(profile) => {
                                let run = SampleRun::new(analysis, &stats);
                                state = Some((profile, run, rng_from_seed(seed)));
                            }
                            Err(error) => return Some(Err(error.to_string())),
                        }
                    }
                    let (profile, run, rng) = state.as_mut()?;
                    let step = run.advance(profile, rng, &mut pace(progress, out_of_time));
                    finish(step, &mut state, |profile, results| {
                        Finished::Samples(results.map(|r| (profile, r)))
                    })
                }))
            }
            Mode::TwoGroups => {
                if let Some(problem) = self
                    .unticked_group()
                    .or_else(|| self.adjustment_problem(Mode::TwoGroups))
                {
                    self.groups.output = None;
                    self.set_error(Mode::TwoGroups, problem);
                    return None;
                }
                let adjust_for = self.groups.adjust_for.clone();
                // Samples with no value for a covariate take no part.
                let compared: Vec<String> = std::iter::once(self.groups.group1.clone())
                    .chain(self.groups.group2.clone())
                    .collect();
                let scope = match (&self.group_field, &self.groups.group2) {
                    (Some(field), Some(_)) => Scope::Groups {
                        field,
                        names: &compared,
                    },
                    // Against all other samples, every sample takes part.
                    _ => Scope::Every,
                };
                let adjusted = self.adjusted_metadata(&adjust_for, scope);
                let groups = match (&adjusted, &self.group_field) {
                    (Some((metadata, _)), Some(field)) => metadata
                        .groups(field)
                        .ok()
                        .map(|groups| groups.in_order(&self.group_order)),
                    _ => None,
                };
                let Some(groups) = groups else {
                    self.groups.output = None;
                    return None;
                };
                let (g1, g2) = (self.groups.group1.clone(), self.groups.group2.clone());
                let analysis = self.groups.analysis;
                // A paired test takes the samples of the two groups pair by
                // pair, as a metadata field matches them.
                self.groups.pairing = None;
                let groups = if analysis.test.is_paired() {
                    let paired = match (&g2, &self.groups.pair_field, &self.metadata) {
                        (None, _, _) => Err("A paired test needs two named groups, not \
                            \"All other samples\"."
                            .to_string()),
                        (_, None, _) | (_, _, None) => Err("Choose the metadata field that \
                            says which samples form a pair."
                            .to_string()),
                        (Some(g2), Some(field), Some(metadata)) => metadata
                            .paired_groups(&groups, &g1, g2, field)
                            .map_err(|e| e.to_string()),
                    };
                    match paired {
                        Ok(pairing) => {
                            self.groups.pairing = Some(pairing.summary());
                            pairing.groups
                        }
                        Err(message) => {
                            self.groups.output = None;
                            self.set_error(Mode::TwoGroups, message);
                            return None;
                        }
                    }
                } else {
                    groups
                };
                let mut state = None;
                Some(Job::spawn_steps(move |progress, out_of_time| {
                    if state.is_none() {
                        let second = match &g2 {
                            Some(name) => SecondGroup::Named(name),
                            None => SecondGroup::AllOtherSamples,
                        };
                        let profile = match tree.group_profile(
                            &groups,
                            &g1,
                            second,
                            parent.as_deref(),
                            &level,
                            unclassified,
                        ) {
                            Ok(profile) => profile,
                            Err(error) => return Some(Err(error.to_string())),
                        };
                        if profile.samples_in_group1().is_empty()
                            || profile.samples_in_group2().is_empty()
                        {
                            return Some(Err("Both groups need at least one sample.".to_string()));
                        }
                        let mut profile = profile;
                        if let Err(error) = add_covariates(
                            &mut profile.covariates,
                            &profile.profile.sample_names,
                            adjusted.as_ref(),
                            &adjust_for,
                        ) {
                            return Some(Err(error));
                        }
                        let run = GroupRun::new(analysis, &stats);
                        state = Some((profile, run, rng_from_seed(seed)));
                    }
                    let (profile, run, rng) = state.as_mut()?;
                    let step = run.advance(profile, rng, &mut pace(progress, out_of_time));
                    finish(step, &mut state, |profile, results| {
                        Finished::Groups(results.map(|r| (profile, r)))
                    })
                }))
            }
            Mode::Correlation => {
                if let Some(problem) = self.adjustment_problem(Mode::Correlation) {
                    self.correlation.output = None;
                    self.set_error(Mode::Correlation, problem);
                    return None;
                }
                let adjust_for = self.correlation.adjust_for.clone();
                let scope = match &self.correlation.field {
                    Some(field) => Scope::Number(field),
                    None => Scope::Every,
                };
                let adjusted = self.adjusted_metadata(&adjust_for, scope);
                let (Some((metadata, _)), Some(field)) =
                    (adjusted.clone(), self.correlation.field.clone())
                else {
                    self.correlation.output = None;
                    return None;
                };
                let analysis = self.correlation.analysis;
                let mut state = None;
                Some(Job::spawn_steps(move |progress, out_of_time| {
                    if state.is_none() {
                        match tree.correlation_profile(
                            &metadata,
                            &field,
                            parent.as_deref(),
                            &level,
                            unclassified,
                        ) {
                            Ok(profile) if profile.values.len() < 3 => {
                                return Some(Err(format!(
                                    "A correlation needs at least three samples with a \
                                     number for \"{field}\"."
                                )));
                            }
                            Ok(mut profile) => {
                                if let Err(error) = add_covariates(
                                    &mut profile.covariates,
                                    &profile.profile.sample_names,
                                    adjusted.as_ref(),
                                    &adjust_for,
                                ) {
                                    return Some(Err(error));
                                }
                                let run = CorrelationRun::new(analysis);
                                state = Some((profile, run, rng_from_seed(seed)));
                            }
                            Err(error) => return Some(Err(error.to_string())),
                        }
                    }
                    let (profile, run, rng) = state.as_mut()?;
                    let step = run.advance(profile, rng, &mut pace(progress, out_of_time));
                    finish(step, &mut state, |profile, results| {
                        Finished::Correlation(results.map(|r| (profile, r)))
                    })
                }))
            }
            Mode::MultipleGroups => {
                // Found again below; an analysis that cannot start leaves
                // no group out.
                self.multi.too_small.clear();
                if let Some(problem) = self.adjustment_problem(Mode::MultipleGroups) {
                    self.multi.output = None;
                    self.set_error(Mode::MultipleGroups, problem);
                    return None;
                }
                let adjust_for = self.multi.adjust_for.clone();
                let scope = match &self.group_field {
                    Some(field) => Scope::Groups {
                        field,
                        names: &self.multi.active_groups,
                    },
                    None => Scope::Every,
                };
                let adjusted = self.adjusted_metadata(&adjust_for, scope);
                let groups = match (&adjusted, &self.group_field) {
                    (Some((metadata, _)), Some(field)) => metadata
                        .groups(field)
                        .ok()
                        .map(|groups| groups.in_order(&self.group_order)),
                    _ => None,
                };
                let Some(groups) = groups else {
                    self.multi.output = None;
                    return None;
                };
                // A chosen group whose samples are all switched off takes no
                // part, rather than making every test degenerate, and nor
                // does one with a single sample, which no multiple-group
                // test can use; those are listed beside the analysis.
                let size = |g: &String| groups.samples(g).map_or(0, <[String]>::len);
                let active: Vec<String> = self
                    .multi
                    .active_groups
                    .iter()
                    .filter(|g| size(g) >= 2)
                    .cloned()
                    .collect();
                self.multi.too_small = self
                    .multi
                    .active_groups
                    .iter()
                    .filter(|g| size(g) == 1)
                    .cloned()
                    .collect();
                let analysis = self.multi.analysis;
                if active.len() < 2 {
                    self.multi.output = None;
                    self.set_error(
                        Mode::MultipleGroups,
                        if self.multi.active_groups.len() < 2 {
                            "Select at least two groups."
                        } else {
                            "At least two of the selected groups need two or more samples \
                             that are switched on."
                        },
                    );
                    return None;
                }
                // A test of matched groups takes the samples of every group
                // subject by subject, as a metadata field matches them.
                self.multi.pairing = None;
                let groups = if analysis.test.is_matched() {
                    let matched = match (&self.multi.pair_field, &self.metadata) {
                        (None, _) | (_, None) => Err("Choose the metadata field that says \
                            which samples came from the same subject."
                            .to_string()),
                        (Some(field), Some(metadata)) => metadata
                            .matched_groups(&groups, &active, field)
                            .map_err(|e| e.to_string()),
                    };
                    match matched {
                        Ok(matching) if matching.pairs < 2 => {
                            self.multi.output = None;
                            self.set_error(
                                Mode::MultipleGroups,
                                "Fewer than two subjects have one sample in each of the \
                                 selected groups."
                                    .to_string(),
                            );
                            return None;
                        }
                        Ok(matching) => {
                            self.multi.pairing = Some(matching.matched_summary(active.len()));
                            matching.groups
                        }
                        Err(message) => {
                            self.multi.output = None;
                            self.set_error(Mode::MultipleGroups, message);
                            return None;
                        }
                    }
                } else {
                    groups
                };
                let mut state = None;
                Some(Job::spawn_steps(move |progress, out_of_time| {
                    if state.is_none() {
                        let names: Vec<&str> = active.iter().map(String::as_str).collect();
                        match tree.multi_group_profile(
                            &groups,
                            Some(&names),
                            parent.as_deref(),
                            &level,
                            unclassified,
                        ) {
                            Ok(mut profile) => {
                                if let Err(error) = add_covariates(
                                    &mut profile.covariates,
                                    &profile.profile.sample_names,
                                    adjusted.as_ref(),
                                    &adjust_for,
                                ) {
                                    return Some(Err(error));
                                }
                                let run = MultiGroupRun::new(analysis);
                                state = Some((profile, run, rng_from_seed(seed)));
                            }
                            Err(error) => return Some(Err(error.to_string())),
                        }
                    }
                    let (profile, run, rng) = state.as_mut()?;
                    let step = run.advance(profile, rng, &mut pace(progress, out_of_time));
                    finish(step, &mut state, |profile, results| {
                        Finished::Multi(results.map(|r| (profile, r)))
                    })
                }))
            }
        }
    }

    /// Keep the selected feature for as long as the analysis has it, whether
    /// or not it passes the filters: re-running a test, switching samples
    /// off or changing a filter must not change which feature is shown. If
    /// the feature is gone (after a change of profile level, say), select
    /// the most significant one that passes the filters.
    fn keep_selection_valid(&mut self, mode: Mode) {
        let exists = |feature: &str| match mode {
            Mode::TwoSamples => self
                .samples
                .output
                .as_ref()
                .is_some_and(|(_, r)| r.rows.iter().any(|row| row.feature == feature)),
            Mode::TwoGroups => self
                .groups
                .output
                .as_ref()
                .is_some_and(|(_, r)| r.rows.iter().any(|row| row.feature == feature)),
            Mode::MultipleGroups => self
                .multi
                .output
                .as_ref()
                .is_some_and(|(_, r)| r.rows.iter().any(|row| row.feature == feature)),
            Mode::Correlation => self
                .correlation
                .output
                .as_ref()
                .is_some_and(|(_, r)| r.rows.iter().any(|row| row.feature == feature)),
        };
        if self.selected_feature.as_deref().is_some_and(exists) {
            return;
        }
        let first = |passing: Option<&str>, any: Option<&str>| passing.or(any).map(str::to_string);
        self.selected_feature = match mode {
            Mode::TwoSamples => first(
                self.sample_rows().first().map(|r| r.feature.as_str()),
                self.samples
                    .output
                    .as_ref()
                    .and_then(|(_, r)| r.rows.first())
                    .map(|r| r.feature.as_str()),
            ),
            Mode::TwoGroups => first(
                self.group_rows().first().map(|r| r.feature.as_str()),
                self.groups
                    .output
                    .as_ref()
                    .and_then(|(_, r)| r.rows.first())
                    .map(|r| r.feature.as_str()),
            ),
            Mode::MultipleGroups => first(
                self.multi_rows().first().map(|r| r.feature.as_str()),
                self.multi
                    .output
                    .as_ref()
                    .and_then(|(_, r)| r.rows.first())
                    .map(|r| r.feature.as_str()),
            ),
            Mode::Correlation => first(
                self.correlation_rows().first().map(|r| r.feature.as_str()),
                self.correlation
                    .output
                    .as_ref()
                    .and_then(|(_, r)| r.rows.first())
                    .map(|r| r.feature.as_str()),
            ),
        };
    }

    /// Rows of the two-sample results that pass the filters.
    pub fn sample_rows(&self) -> Vec<&SampleRow> {
        match &self.samples.output {
            Some((_, results)) => results.filter(&self.samples.filter, &self.stats),
            None => Vec::new(),
        }
    }

    /// Rows of the two-group results that pass the filters.
    pub fn group_rows(&self) -> Vec<&GroupRow> {
        match &self.groups.output {
            Some((profile, results)) => results.filter(profile, &self.groups.filter, &self.stats),
            None => Vec::new(),
        }
    }

    /// Rows of the multiple-group results that pass the filters.
    pub fn multi_rows(&self) -> Vec<&MultiGroupRow> {
        match &self.multi.output {
            Some((_, results)) => results.filter(&self.multi.filter),
            None => Vec::new(),
        }
    }

    /// Rows of the correlation results that pass the filters.
    pub fn correlation_rows(&self) -> Vec<&CorrelationRow> {
        match &self.correlation.output {
            Some((_, results)) => results.filter(&self.correlation.filter),
            None => Vec::new(),
        }
    }

    /// The names of the features of the profile analysed in `mode`, in
    /// the profile's order; empty before the analysis has run.
    pub fn analysed_features(&self, mode: Mode) -> Vec<String> {
        let profile = match mode {
            Mode::TwoSamples => self.samples.output.as_ref().map(|(p, _)| &p.profile),
            Mode::TwoGroups => self.groups.output.as_ref().map(|(p, _)| &p.profile),
            Mode::MultipleGroups => self.multi.output.as_ref().map(|(p, _)| &p.profile),
            Mode::Correlation => self.correlation.output.as_ref().map(|(p, _)| &p.profile),
        };
        profile.map_or_else(Vec::new, |p| {
            p.features().iter().map(|f| f.name.clone()).collect()
        })
    }

    /// Number of features in total and passing the filters, for `mode`.
    pub fn feature_counts(&self, mode: Mode) -> (usize, usize) {
        match mode {
            Mode::TwoSamples => (
                self.samples
                    .output
                    .as_ref()
                    .map_or(0, |(_, r)| r.rows.len()),
                self.sample_rows().len(),
            ),
            Mode::TwoGroups => (
                self.groups.output.as_ref().map_or(0, |(_, r)| r.rows.len()),
                self.group_rows().len(),
            ),
            Mode::MultipleGroups => (
                self.multi.output.as_ref().map_or(0, |(_, r)| r.rows.len()),
                self.multi_rows().len(),
            ),
            Mode::Correlation => (
                self.correlation
                    .output
                    .as_ref()
                    .map_or(0, |(_, r)| r.rows.len()),
                self.correlation_rows().len(),
            ),
        }
    }

    /// The correction chosen for `mode`, if its results were corrected with
    /// another.
    fn output_correction_mismatch(&self, mode: Mode) -> Option<Correction> {
        let (chosen, applied) = match mode {
            Mode::TwoSamples => (
                self.samples.analysis.correction,
                self.samples.output.as_ref()?.1.analysis.correction,
            ),
            Mode::TwoGroups => (
                self.groups.analysis.correction,
                self.groups.output.as_ref()?.1.analysis.correction,
            ),
            Mode::MultipleGroups => (
                self.multi.analysis.correction,
                self.multi.output.as_ref()?.1.analysis.correction,
            ),
            Mode::Correlation => (
                self.correlation.analysis.correction,
                self.correlation.output.as_ref()?.1.analysis.correction,
            ),
        };
        (chosen != applied).then_some(chosen)
    }

    /// Change the multiple-test correction of `mode` without re-running the
    /// tests.
    pub fn set_correction(&mut self, mode: Mode, correction: Correction) {
        let mut rng = rng_from_seed(self.seed);
        match mode {
            Mode::TwoSamples => {
                self.samples.analysis.correction = correction;
                if let Some((_, results)) = &mut self.samples.output {
                    Arc::make_mut(results).apply_correction(correction, &mut rng);
                }
            }
            Mode::TwoGroups => {
                self.groups.analysis.correction = correction;
                if let Some((_, results)) = &mut self.groups.output {
                    Arc::make_mut(results).apply_correction(correction, &mut rng);
                }
            }
            Mode::MultipleGroups => {
                self.multi.analysis.correction = correction;
                if let Some((_, results)) = &mut self.multi.output {
                    Arc::make_mut(results).apply_correction(correction, &mut rng);
                }
            }
            Mode::Correlation => {
                self.correlation.analysis.correction = correction;
                if let Some((_, results)) = &mut self.correlation.output {
                    Arc::make_mut(results).apply_correction(correction, &mut rng);
                }
            }
        }
        self.generation += 1;
    }

    /// Post-hoc test on the selected feature of the multiple-group analysis.
    pub fn post_hoc(&self) -> Option<Result<PostHocResult, String>> {
        let (profile, _) = self.multi.output.as_ref()?;
        let feature = self.selected_feature.as_deref()?;
        profile.profile.feature(feature)?;
        Some(
            run_post_hoc(
                profile,
                feature,
                self.multi.post_hoc_test,
                self.multi.post_hoc_coverage,
            )
            .map_err(|e| e.to_string()),
        )
    }
}

/// Set the covariates of a profile from the metadata of an adjusted
/// analysis (see [`Session::adjust_for`]), if there are covariates.
fn add_covariates(
    covariates: &mut Covariates,
    samples: &[String],
    adjusted: Option<&(Metadata, usize)>,
    fields: &[String],
) -> Result<(), String> {
    if let (false, Some((metadata, left_out))) = (fields.is_empty(), adjusted) {
        *covariates = Covariates::from_metadata(metadata, fields, samples)
            .map_err(|e| e.to_string())?
            .with_left_out(*left_out);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPF: &str = "Phylum\tGenus\tA1\tA2\tA3\tB1\tB2\tB3\tC1\tC2\tC3\n\
        P1\tx\t10\t12\t11\t30\t33\t31\t20\t21\t19\n\
        P1\ty\t50\t48\t52\t50\t49\t51\t50\t50\t50\n\
        P2\tz\t40\t40\t37\t20\t18\t18\t30\t29\t31\n";
    // "Subject" pairs the samples of A with those of B; "Depth" is a
    // number for every sample but one.
    const META: &str = "Id\tGroup\tSite\tSubject\tDepth\n\
        A1\tA\tgut\ts1\t1.0\nA2\tA\tgut\ts2\t2.5\nA3\tA\tskin\ts3\t4.0\n\
        B1\tB\tgut\ts3\t5.0\nB2\tB\tskin\ts1\t7.5\nB3\tB\tskin\ts2\t8.0\n\
        C1\tC\tgut\ts4\t9.0\nC2\tC\tgut\ts5\t11.0\nC3\tC\tskin\ts6\tunknown\n";

    fn loaded() -> Session {
        let mut session = Session::default();
        session.load_profile("test.spf", SPF).unwrap();
        session.load_metadata("test.tsv", META).unwrap();
        session
    }

    /// Groups take their colors from the chosen palette; choosing a
    /// color for a group makes the palette Custom, and choosing a palette
    /// again sets aside the colors chosen. A new group field keeps the
    /// palette.
    #[test]
    fn groups_are_colored_from_the_palette() {
        use stamp_plot::axes::GroupPalette;
        let mut session = loaded();
        session.set_group_field("Group");
        assert_eq!(session.group_palette(), Some(GroupPalette::Standard));
        assert_eq!(session.group_color("B"), GroupPalette::Standard.color(1));
        session.set_group_palette(GroupPalette::Vivid);
        assert_eq!(session.group_palette(), Some(GroupPalette::Vivid));
        for (k, group) in ["A", "B", "C"].iter().enumerate() {
            assert_eq!(session.group_color(group), GroupPalette::Vivid.color(k));
        }
        let pink = stamp_plot::Color::rgb(255, 0, 200);
        session.set_group_color("A", pink);
        assert_eq!(session.group_palette(), None);
        assert_eq!(session.underlying_group_palette(), GroupPalette::Vivid);
        assert_eq!(session.group_color("A"), pink);
        assert_eq!(session.group_color("C"), GroupPalette::Vivid.color(2));
        // The same palette again: its own colors back.
        let before = session.plot_fingerprint();
        session.set_group_palette(GroupPalette::Vivid);
        assert_eq!(session.group_palette(), Some(GroupPalette::Vivid));
        assert_eq!(session.group_color("A"), GroupPalette::Vivid.color(0));
        assert_ne!(session.plot_fingerprint(), before);
        session.set_group_field("Site");
        assert_eq!(session.group_palette(), Some(GroupPalette::Vivid));
    }

    /// The grouping, kept between calls, follows every change to the
    /// samples, the group field and the order of the groups.
    #[test]
    fn the_kept_grouping_follows_every_change() {
        let mut session = loaded();
        session.set_group_field("Group");
        let first = session.grouping().unwrap();
        assert!(Arc::ptr_eq(&first, &session.grouping().unwrap()));
        assert_eq!(first.samples("A").unwrap(), ["A1", "A2", "A3"]);
        session.set_samples_active(&["A1".to_string()], false);
        assert_eq!(
            session.grouping().unwrap().samples("A").unwrap(),
            ["A2", "A3"]
        );
        session.set_group_order(vec!["C".to_string()]);
        let names = |session: &Session| {
            let groups = session.grouping().unwrap();
            groups.names().map(str::to_string).collect::<Vec<_>>()
        };
        assert_eq!(names(&session), ["C", "A", "B"]);
        session.set_group_field("Site");
        assert_eq!(names(&session), ["gut", "skin"]);
        session.load_metadata("test.tsv", META).unwrap();
        session.set_group_field("Group");
        assert_eq!(
            session.grouping().unwrap().samples("A").unwrap(),
            ["A1", "A2", "A3"]
        );
    }

    /// A test without an adjusted form, adjusted for a field, says so in
    /// one sentence without a run of spaces in the middle.
    #[test]
    fn a_test_that_cannot_be_adjusted_says_so() {
        let mut session = loaded();
        session.groups.adjust_for = vec!["Site".to_string()];
        session.groups.analysis.test = GroupTest::Welch;
        let problem = session.adjustment_problem(Mode::TwoGroups).unwrap();
        assert_eq!(
            problem,
            "The Welch's t-test cannot be adjusted for other fields; choose another test or \
             clear \"Adjust for\"."
        );
        assert!(!problem.contains("  "), "{problem}");
    }

    /// New metadata clears the pair fields, and a paired test chosen for
    /// them goes back to its unpaired form (it used to stay, so the next
    /// run failed for want of a pair field). Metadata without fields leaves
    /// no groups, nor results comparing those of the earlier metadata.
    #[test]
    fn new_metadata_unpairs_the_tests_and_drops_old_groups() {
        let mut session = loaded();
        session.groups.pair_field = Some("Subject".to_string());
        session.multi.pair_field = Some("Subject".to_string());
        session.fit_test_to_pairing(Mode::TwoGroups, false);
        session.fit_test_to_pairing(Mode::MultipleGroups, false);
        assert!(session.groups.analysis.test.is_paired());
        assert!(session.multi.analysis.test.is_matched());
        session.run_to_completion(Mode::TwoGroups);
        assert!(session.groups.output.is_some());
        session.set_group_color("A", stamp_plot::Color::rgb(1, 2, 3));

        session.load_metadata("again.tsv", META).unwrap();
        assert_eq!(session.groups.pair_field, None);
        assert!(!session.groups.analysis.test.is_paired());
        assert!(!session.multi.analysis.test.is_matched());

        session.run_to_completion(Mode::TwoGroups);
        assert!(session.groups.output.is_some());
        let names = "Id\nA1\nA2\nA3\nB1\nB2\nB3\nC1\nC2\nC3\n";
        session.load_metadata("names.tsv", names).unwrap();
        assert_eq!(session.group_field, None);
        assert_eq!(session.groups.group1, "");
        assert_eq!(session.groups.group2, None);
        assert!(session.multi.active_groups.is_empty());
        assert!(session.group_colors.is_empty());
        // Both group analyses are out of date, and have nothing to compare.
        session.run_to_completion(Mode::TwoGroups);
        session.run_to_completion(Mode::MultipleGroups);
        assert!(session.groups.output.is_none());
        assert!(session.multi.output.is_none());
    }

    #[test]
    fn samples_are_switched_off_by_their_metadata() {
        let mut session = loaded();
        let skin = session.samples_matching("Site", Relation::Equal, "skin");
        assert_eq!(skin, ["A3", "B2", "B3", "C3"]);
        assert_eq!(
            session.samples_matching("Site", Relation::Less, "h").len(),
            5
        );
        assert!(session
            .samples_matching("Site", Relation::Greater, "skin")
            .is_empty());
        // By the names of the samples themselves, as text.
        assert_eq!(session.samples_named(Relation::Equal, "B2"), ["B2"]);
        assert_eq!(
            session.samples_named(Relation::Less, "B1"),
            ["A1", "A2", "A3"]
        );
        assert_eq!(
            session.samples_named(Relation::Greater, "B3"),
            ["C1", "C2", "C3"]
        );
        assert!(session.samples_named(Relation::Equal, "b2").is_empty());

        session.set_samples_active(&skin, false);
        let groups = session.grouping().unwrap();
        assert_eq!(groups.samples("A").unwrap(), ["A1", "A2"]);
        assert_eq!(groups.samples("B").unwrap(), ["B1"]);
        session.run_to_completion(Mode::TwoGroups);
        let (profile, _) = session.groups.output.as_ref().unwrap();
        assert_eq!(profile.samples_in_group1().len(), 2);
        assert_eq!(profile.samples_in_group2().len(), 1);

        session.set_samples_active(&skin, true);
        session.run_to_completion(Mode::TwoGroups);
        let (profile, _) = session.groups.output.as_ref().unwrap();
        assert_eq!(profile.samples_in_group1().len(), 3);
    }

    /// A numeric field with missing values is still compared as numbers
    /// ("100" is more than "30"), and a sample with a missing value matches
    /// no comparison; "= NA" picks out the samples marked "NA".
    #[test]
    fn numbers_with_missing_values_are_compared_as_numbers() {
        let mut session = Session::default();
        session.load_profile("test.spf", SPF).unwrap();
        let meta = "Id\tAge\nA1\t100\nA2\t30\nA3\t5\nB1\tNA\nB2\t\nB3\t40\n\
            C1\t30.0\nC2\tn/a\nC3\t7\n";
        session.load_metadata("ages.tsv", meta).unwrap();
        assert_eq!(
            session.samples_matching("Age", Relation::Greater, "30"),
            ["A1", "B3"]
        );
        assert_eq!(
            session.samples_matching("Age", Relation::Less, "30"),
            ["A3", "C3"]
        );
        assert_eq!(
            session.samples_matching("Age", Relation::Equal, "30"),
            ["A2", "C1"]
        );
        assert_eq!(
            session.samples_matching("Age", Relation::Equal, "NA"),
            ["B1"]
        );
        assert!(session
            .samples_matching("Age", Relation::Greater, "NA")
            .is_empty());
    }

    #[test]
    fn the_sample_filter_restricts_every_analysis() {
        let mut session = loaded();
        let gut = ["gut".to_string()];
        assert_eq!(session.set_sample_filter(Some(("Site", &gut))), Ok(5));
        assert_eq!(
            session.sample_filter(),
            Some(("Site".to_string(), gut.to_vec()))
        );
        // B keeps one sample: it stays ticked, but is too small to take
        // part in the multiple-group analysis, which says so; the two
        // groups compared stay as they were.
        assert_eq!(session.multi.active_groups, ["A", "B", "C"]);
        assert_eq!(
            (
                session.groups.group1.as_str(),
                session.groups.group2.as_deref()
            ),
            ("A", Some("B"))
        );
        session.run_to_completion(Mode::MultipleGroups);
        assert_eq!(session.multi.too_small, ["B"]);
        assert_eq!(
            session.multi.too_small_note().as_deref(),
            Some("1 group with only one sample left out of test: B")
        );
        assert_eq!(session.multi.too_small_list(), None);
        let (profile, _) = session.multi.output.as_ref().unwrap();
        assert_eq!(profile.group_names, ["A", "C"]);
        assert_eq!(profile.profile.sample_names, ["A1", "A2", "C1", "C2"]);
        session.run_to_completion(Mode::Correlation);
        let (profile, _) = session.correlation.output.as_ref().unwrap();
        assert_eq!(profile.values.len(), 5);

        // Values of a field that leave a group empty make it disappear.
        let skin = ["skin".to_string()];
        assert_eq!(session.set_sample_filter(Some(("Site", &skin))), Ok(4));
        let groups = session.grouping().unwrap();
        assert_eq!(groups.samples("B").unwrap(), ["B2", "B3"]);
        assert!(session.set_sample_filter(Some(("Nope", &skin))).is_err());
        assert_eq!(
            session.set_sample_filter(Some(("Group", &["C".to_string()]))),
            Ok(3)
        );
        assert_eq!(
            session.grouping().unwrap().names().collect::<Vec<_>>(),
            ["C"]
        );
        assert_eq!(session.groups.group1, "C");

        // Clearing the filter keeps every sample again; new metadata starts
        // without a filter.
        assert_eq!(session.set_sample_filter(None), Ok(9));
        assert_eq!(session.sample_filter(), None);
        session.set_sample_filter(Some(("Site", &gut))).unwrap();
        session.load_metadata("test.tsv", META).unwrap();
        assert_eq!(session.sample_filter(), None);
        assert_eq!(session.metadata.as_ref().unwrap().active_samples().len(), 9);
    }

    #[test]
    fn loading_sets_sensible_defaults() {
        let session = loaded();
        assert_eq!(session.profile_level, "Phylum");
        assert_eq!(
            (
                session.samples.sample1.as_str(),
                session.samples.sample2.as_str()
            ),
            ("A1", "A2")
        );
        assert_eq!(session.group_field.as_deref(), Some("Group"));
        assert_eq!(session.groups.group1, "A");
        assert_eq!(session.groups.group2.as_deref(), Some("B"));
        assert_eq!(session.multi.active_groups, ["A", "B", "C"]);
        assert!(session.warnings.is_empty());
    }

    #[test]
    fn analyses_run_in_the_background_and_fill_in_results() {
        let mut session = loaded();
        session.profile_level = "Genus".to_string();
        session.invalidate_all();
        for mode in Mode::ALL {
            assert!(session.update(mode) || !session.is_running(mode));
            session.run_to_completion(mode);
            assert_eq!(session.feature_counts(mode), (3, 3), "{mode:?}");
            assert!(session.error(mode).is_none(), "{:?}", session.error(mode));
        }
        assert_eq!(session.selected_feature.as_deref(), Some("x"));
        let post_hoc = session.post_hoc().unwrap().unwrap();
        assert_eq!(post_hoc.comparisons.len(), 3);
        assert!(session.generation >= 3);
    }

    #[test]
    fn settings_changes_take_effect_after_invalidation() {
        let mut session = loaded();
        session.run_to_completion(Mode::TwoGroups);
        assert_eq!(session.feature_counts(Mode::TwoGroups).0, 2);

        session.profile_level = "Genus".to_string();
        session.invalidate_all();
        session.run_to_completion(Mode::TwoGroups);
        assert_eq!(session.feature_counts(Mode::TwoGroups).0, 3);

        session.groups.filter.significance = Some(0.01);
        assert_eq!(session.feature_counts(Mode::TwoGroups), (3, 2));

        // A correction is applied without re-running the tests.
        let generation = session.generation;
        session.set_correction(Mode::TwoGroups, Correction::Bonferroni);
        assert!(!session.is_running(Mode::TwoGroups));
        assert!(session.generation > generation);
        let (_, results) = session.groups.output.as_ref().unwrap();
        assert!(results
            .rows
            .iter()
            .all(|r| (r.p_value_corrected - (r.p_value * 3.0).min(1.0)).abs() < 1e-15));

        session.groups.group2 = None;
        session.invalidate(Mode::TwoGroups);
        session.run_to_completion(Mode::TwoGroups);
        assert_eq!(
            session
                .groups
                .output
                .as_ref()
                .unwrap()
                .0
                .samples_in_group2()
                .len(),
            6
        );
    }

    /// A group's marker and color go by its place in the list of all the
    /// groups of the field: unticking another group leaves them, and
    /// moving the group gives it those of its new place.
    #[test]
    fn a_group_has_the_marker_and_color_of_its_place_in_the_list() {
        use stamp_plot::axes::GroupPalette;
        use stamp_plot::axes::Marker::{Circle, Diamond, Square, TriangleUp};
        let names = |list: &[&str]| -> Vec<String> { list.iter().map(|s| s.to_string()).collect() };
        let mut session = loaded();
        session.set_group_field("Group");
        assert_eq!(
            session.group_markers(&names(&["A", "B", "C"])),
            [Circle, Square, TriangleUp]
        );
        // Without the first group, the others keep theirs.
        assert_eq!(
            session.group_markers(&names(&["B", "C"])),
            [Square, TriangleUp]
        );
        let palette = GroupPalette::Standard;
        let colors = |session: &Session| -> Vec<stamp_plot::Color> {
            ["A", "B", "C"]
                .iter()
                .map(|group| session.group_color(group))
                .collect()
        };
        assert_eq!(
            colors(&session),
            [palette.color(0), palette.color(1), palette.color(2)]
        );
        // Moved to the end, A has the third shape and color, and the
        // groups it passed have moved up one.
        session.move_group("A", 2);
        assert_eq!(session.group_order(), ["B", "C", "A"]);
        assert_eq!(
            session.group_markers(&session.group_order()),
            [Circle, Square, TriangleUp]
        );
        assert_eq!(
            session.group_markers(&names(&["A", "B", "C"])),
            [TriangleUp, Circle, Square]
        );
        assert_eq!(
            colors(&session),
            [palette.color(2), palette.color(0), palette.color(1)]
        );
        // A color chosen for a group stays with it wherever it goes.
        let chosen = stamp_plot::Color::rgb(1, 2, 3);
        session.set_group_color("B", chosen);
        session.move_group("B", 1);
        assert_eq!(session.group_order(), ["C", "B", "A"]);
        assert_eq!(session.group_color("B"), chosen);
        assert_eq!(session.group_color("C"), palette.color(0));
        // Back as it was for what follows.
        session.set_group_palette(palette);
        session.set_group_order(vec!["B".to_string(), "C".to_string(), "A".to_string()]);
        // "All other samples" is no group of the field: the shape after
        // the last group's.
        assert_eq!(
            session.group_markers(&names(&["B", stamp_core::ALL_OTHER_SAMPLES])),
            [Circle, Diamond]
        );
        assert_eq!(
            session.group_markers(&names(&["No group", "Samples"])),
            [Diamond, stamp_plot::axes::Marker::Hexagon]
        );
    }

    /// Moving a group puts the results of the multiple-group analysis in
    /// the new order instead of computing them again (here the test was
    /// changed without asking for the analysis to run, which computing it
    /// again would show), and leaves a two-group comparison of two named
    /// groups alone.
    #[test]
    fn moving_a_group_reorders_the_results() {
        let mut session = loaded();
        session.set_group_field("Group");
        session.groups.group1 = "A".to_string();
        session.groups.group2 = Some("B".to_string());
        session.invalidate(Mode::TwoGroups);
        session.run_to_completion(Mode::MultipleGroups);
        session.run_to_completion(Mode::TwoGroups);
        let (profile, results) = session.multi.output.clone().unwrap();
        assert_eq!(profile.group_names, ["A", "B", "C"]);
        let two_groups = session.groups.output.clone().unwrap();

        session.multi.analysis.test = MultiGroupTest::KruskalWallis;
        session.move_group("A", 2);
        assert!(!session.dirty[mode_index(Mode::TwoGroups)]);
        session.run_to_completion(Mode::MultipleGroups);
        let (moved, moved_results) = session.multi.output.clone().unwrap();
        assert_eq!(moved.group_names, ["B", "C", "A"]);
        assert_eq!(moved_results.analysis.test, MultiGroupTest::Anova);
        for (before, after) in results.rows.iter().zip(&moved_results.rows) {
            assert_eq!(before.p_value.to_bits(), after.p_value.to_bits());
            assert_eq!(
                after.group_means,
                [
                    before.group_means[1],
                    before.group_means[2],
                    before.group_means[0]
                ]
            );
        }
        session.run_to_completion(Mode::TwoGroups);
        assert!(Arc::ptr_eq(
            &session.groups.output.unwrap().1,
            &two_groups.1
        ));

        // Against all other samples, whose order follows the groups', the
        // two-group comparison is made again.
        let mut session = loaded();
        session.set_group_field("Group");
        session.groups.group1 = "A".to_string();
        session.groups.group2 = None;
        session.move_group("A", 2);
        assert!(session.dirty[mode_index(Mode::TwoGroups)]);
    }

    #[test]
    fn regrouping_and_errors() {
        let mut session = loaded();
        session.set_group_field("Site");
        assert_eq!(session.multi.active_groups, ["gut", "skin"]);
        session.run_to_completion(Mode::MultipleGroups);
        assert_eq!(
            session.multi.output.as_ref().unwrap().0.group_names,
            ["gut", "skin"]
        );

        session.multi.active_groups.truncate(1);
        session.invalidate(Mode::MultipleGroups);
        session.run_to_completion(Mode::MultipleGroups);
        assert_eq!(
            session.error(Mode::MultipleGroups),
            Some("Select at least two groups.")
        );
        assert!(session.multi.output.is_none());

        session.samples.sample2 = "missing".to_string();
        session.invalidate(Mode::TwoSamples);
        session.run_to_completion(Mode::TwoSamples);
        assert_eq!(
            session.error(Mode::TwoSamples),
            Some("Unknown sample 'missing'.")
        );
        // Each analysis keeps its own error.
        assert_eq!(
            session.error(Mode::MultipleGroups),
            Some("Select at least two groups.")
        );
        assert!(session.error(Mode::TwoGroups).is_none());

        let mut empty = Session::default();
        assert!(empty.load_metadata("m", META).is_err());
        assert!(empty.load_profile("bad", "only one line\n").is_err());
        assert!(!empty.update(Mode::TwoSamples));
    }

    /// Unticking a group in the group list switches its samples off, so
    /// they leave every analysis, the correlation included, and show as
    /// switched off in the metadata table; ticking it switches them on.
    #[test]
    fn unticking_a_group_switches_its_samples_off() {
        let mut session = loaded();
        session.set_group_field("Site");
        session.run_to_completion(Mode::Correlation);
        let before = session.correlation.output.as_ref().unwrap().0.values.len();
        let gut = session.group_members("gut");
        assert!(!gut.is_empty());
        session.set_group_ticked("gut", false);
        let metadata = session.metadata.as_ref().unwrap();
        assert!(gut.iter().all(|s| !metadata.is_switched_on(s)));
        assert_eq!(session.multi.active_groups, ["skin"]);
        // The members of an unticked group are still known, to tick it again.
        assert_eq!(session.group_members("gut"), gut);
        session.run_to_completion(Mode::Correlation);
        let after = session.correlation.output.as_ref().unwrap().0.values.len();
        assert_eq!(after, before - gut.len());
        session.set_group_ticked("gut", true);
        let metadata = session.metadata.as_ref().unwrap();
        assert!(gut.iter().all(|s| metadata.is_switched_on(s)));
        assert_eq!(session.multi.active_groups, ["gut", "skin"]);
    }

    /// Unticking a group compared by the two-group analysis keeps it
    /// chosen, and the analysis says why it cannot run; ticking it again
    /// gives the same comparison. A group the sample filter leaves out
    /// altogether is replaced.
    #[test]
    fn an_unticked_compared_group_stays_chosen() {
        let mut session = loaded();
        session.set_group_field("Group");
        session.groups.group1 = "A".to_string();
        session.groups.group2 = Some("B".to_string());
        session.set_group_ticked("B", false);
        assert_eq!(
            (
                session.groups.group1.as_str(),
                session.groups.group2.as_deref()
            ),
            ("A", Some("B"))
        );
        session.run_to_completion(Mode::TwoGroups);
        assert!(session.groups.output.is_none());
        assert_eq!(
            session.error(Mode::TwoGroups),
            Some(
                "B has no samples switched on: tick it in the Data panel, or choose \
                 another group."
            )
        );
        session.set_group_ticked("A", false);
        session.run_to_completion(Mode::TwoGroups);
        assert!(session
            .error(Mode::TwoGroups)
            .unwrap()
            .starts_with("A has no samples"));

        session.set_group_ticked("A", true);
        session.set_group_ticked("B", true);
        session.run_to_completion(Mode::TwoGroups);
        assert_eq!(session.error(Mode::TwoGroups), None);
        let (profile, _) = session.groups.output.as_ref().unwrap();
        assert_eq!(
            (profile.group_name1.as_str(), profile.group_name2.as_str()),
            ("A", "B")
        );

        // Left out by the sample filter: another group takes its place.
        session
            .set_sample_filter(Some(("Group", &["A".to_string(), "C".to_string()])))
            .unwrap();
        assert_eq!(
            (
                session.groups.group1.as_str(),
                session.groups.group2.as_deref()
            ),
            ("A", Some("C"))
        );
    }

    #[test]
    fn a_group_with_every_sample_switched_off_takes_no_part() {
        let mut session = loaded();
        session.profile_level = "Genus".to_string();
        session.set_group_field("Site");
        let gut: Vec<String> = session.grouping().unwrap().samples("gut").unwrap().to_vec();
        session.set_samples_active(&gut, false);
        session.run_to_completion(Mode::MultipleGroups);
        // Only one group has samples left, and the other is unticked.
        assert!(session.multi.output.is_none());
        assert_eq!(session.multi.active_groups, ["skin"]);
        assert_eq!(
            session.error(Mode::MultipleGroups),
            Some("Select at least two groups.")
        );
        // Switching a sample back on ticks the group again.
        session.set_samples_active(&gut, true);
        assert_eq!(session.multi.active_groups, ["gut", "skin"]);
        session.run_to_completion(Mode::MultipleGroups);
        assert_eq!(
            session.multi.output.as_ref().unwrap().0.group_names,
            ["gut", "skin"]
        );
    }

    #[test]
    fn cancelling_clears_results_that_no_longer_match() {
        let mut session = loaded();
        session.profile_level = "Genus".to_string();
        session.run_to_completion(Mode::TwoGroups);
        assert!(session.groups.output.is_some());
        session.groups.analysis.test = GroupTest::Welch;
        session.invalidate(Mode::TwoGroups);
        session.update(Mode::TwoGroups);
        session.cancel(Mode::TwoGroups);
        assert!(!session.is_running(Mode::TwoGroups));
        assert!(session.groups.output.is_none());
        assert!(session
            .error(Mode::TwoGroups)
            .unwrap()
            .contains("cancelled"));
        // Cancelling when nothing runs changes nothing.
        session.run_to_completion(Mode::TwoSamples);
        session.cancel(Mode::TwoSamples);
        assert!(session.samples.output.is_some());
    }

    #[test]
    fn a_correction_chosen_while_the_tests_run_is_applied_to_their_results() {
        let mut session = loaded();
        session.profile_level = "Genus".to_string();
        session.invalidate(Mode::TwoGroups);
        session.update(Mode::TwoGroups);
        session.set_correction(Mode::TwoGroups, Correction::Bonferroni);
        session.run_to_completion(Mode::TwoGroups);
        let (_, results) = session.groups.output.as_ref().unwrap();
        assert_eq!(results.analysis.correction, Correction::Bonferroni);
        let count = results.rows.len() as f64;
        for row in &results.rows {
            assert!((row.p_value_corrected - (row.p_value * count).min(1.0)).abs() < 1e-12);
        }
    }

    #[test]
    fn without_metadata_only_samples_can_be_compared() {
        let mut session = Session::default();
        session.load_profile("test.spf", SPF).unwrap();
        session.run_to_completion(Mode::TwoGroups);
        session.run_to_completion(Mode::TwoSamples);
        assert!(session.groups.output.is_none());
        assert!(session.samples.output.is_some());
        assert!(session.post_hoc().is_none());
    }

    #[test]
    fn the_friedman_test_matches_subjects_across_groups() {
        let mut session = loaded();
        session.profile_level = "Genus".to_string();
        session.multi.active_groups = vec!["A".to_string(), "B".to_string()];
        session.multi.analysis.test = MultiGroupTest::Friedman;
        session.invalidate(Mode::MultipleGroups);
        // No field chosen yet: nothing is run, and the reason is given.
        session.run_to_completion(Mode::MultipleGroups);
        assert!(session.multi.output.is_none());
        assert!(session
            .error(Mode::MultipleGroups)
            .unwrap()
            .contains("same subject"));

        session.multi.pair_field = Some("Subject".to_string());
        session.invalidate(Mode::MultipleGroups);
        session.run_to_completion(Mode::MultipleGroups);
        assert!(session.error(Mode::MultipleGroups).is_none());
        assert_eq!(
            session.multi.pairing.as_deref(),
            Some("3 subjects sampled in each of the 2 groups")
        );
        let (profile, results) = session.multi.output.as_ref().unwrap();
        // Subject by subject: s1, s2, s3.
        assert_eq!(profile.samples_in_groups()[0], ["A1", "A2", "A3"]);
        assert_eq!(profile.samples_in_groups()[1], ["B2", "B3", "B1"]);
        assert!(results.rows.iter().all(|r| r.note.is_empty()));
        // x is higher in B for every subject: with two groups the test is
        // the sign test, chi-square = 3 on one degree of freedom.
        let x = results.rows.iter().find(|r| r.feature == "x").unwrap();
        assert!(
            (x.p_value - 0.08326451666355042).abs() < 1e-9,
            "{}",
            x.p_value
        );

        // The subjects of C are others: nothing can be matched.
        session.multi.active_groups.push("C".to_string());
        session.invalidate(Mode::MultipleGroups);
        session.run_to_completion(Mode::MultipleGroups);
        assert!(session.multi.output.is_none());
        assert!(session
            .error(Mode::MultipleGroups)
            .unwrap()
            .contains("Fewer than two subjects"));

        // Another test ignores the field and uses every sample again.
        session.multi.analysis.test = MultiGroupTest::KruskalWallis;
        session.invalidate(Mode::MultipleGroups);
        session.run_to_completion(Mode::MultipleGroups);
        assert!(session.multi.pairing.is_none());
        let (profile, _) = session.multi.output.as_ref().unwrap();
        assert_eq!(profile.samples_in_groups().len(), 3);
    }

    #[test]
    fn paired_tests_take_their_pairs_from_a_field() {
        let mut session = loaded();
        session.profile_level = "Genus".to_string();
        session.groups.analysis.test = GroupTest::PairedT;
        session.invalidate(Mode::TwoGroups);
        // No field chosen yet: nothing is run, and the reason is given.
        session.run_to_completion(Mode::TwoGroups);
        assert!(session.groups.output.is_none());
        assert!(session
            .error(Mode::TwoGroups)
            .unwrap()
            .contains("form a pair"));

        session.groups.pair_field = Some("Subject".to_string());
        session.invalidate(Mode::TwoGroups);
        session.run_to_completion(Mode::TwoGroups);
        assert!(session.error(Mode::TwoGroups).is_none());
        assert_eq!(session.groups.pairing.as_deref(), Some("3 pairs"));
        let (profile, results) = session.groups.output.as_ref().unwrap();
        // Pair by pair: s1, s2, s3.
        assert_eq!(profile.samples_in_group1(), ["A1", "A2", "A3"]);
        assert_eq!(profile.samples_in_group2(), ["B2", "B3", "B1"]);
        assert!(results.rows.iter().all(|r| r.note.is_empty()));

        // A sample switched off takes its partner with it.
        session.set_samples_active(&["B2".to_string()], false);
        session.run_to_completion(Mode::TwoGroups);
        assert_eq!(
            session.groups.pairing.as_deref(),
            Some("2 pairs; 1 sample without a partner left out")
        );
        let (profile, _) = session.groups.output.as_ref().unwrap();
        assert_eq!(profile.samples_in_group1(), ["A2", "A3"]);

        // "All other samples" cannot be paired.
        session.groups.group2 = None;
        session.invalidate(Mode::TwoGroups);
        session.run_to_completion(Mode::TwoGroups);
        assert!(session.groups.output.is_none());
        assert!(session
            .error(Mode::TwoGroups)
            .unwrap()
            .contains("two named groups"));

        // An unpaired test ignores the field and uses every sample again.
        session.groups.group2 = Some("B".to_string());
        session.groups.analysis.test = GroupTest::Welch;
        session.invalidate(Mode::TwoGroups);
        session.run_to_completion(Mode::TwoGroups);
        assert!(session.groups.pairing.is_none());
        let (profile, _) = session.groups.output.as_ref().unwrap();
        assert_eq!(profile.samples_in_group1().len(), 3);
    }

    #[test]
    fn features_are_correlated_with_a_numeric_field() {
        let mut session = loaded();
        // "Depth" is the only field with numbers.
        assert_eq!(session.numeric_fields(), ["Depth"]);
        assert_eq!(session.correlation.field.as_deref(), Some("Depth"));
        session.profile_level = "Genus".to_string();
        session.invalidate_all();
        session.run_to_completion(Mode::Correlation);
        let (profile, results) = session.correlation.output.as_ref().unwrap();
        // C3 has no number.
        assert_eq!(profile.values.len(), 8);
        assert_eq!(profile.without_value, 1);
        assert_eq!(results.rows.len(), 3);
        assert_eq!(results.analysis.method, CorrelationMethod::Spearman);
        assert!(results.rows.iter().all(|r| r.coefficient.abs() <= 1.0));
        let before: Vec<f64> = results.rows.iter().map(|r| r.coefficient).collect();

        // The filters, the correction and the method.
        session.correlation.filter.min_coefficient = Some(2.0);
        assert_eq!(session.feature_counts(Mode::Correlation), (3, 0));
        session.correlation.filter.min_coefficient = None;
        session.set_correction(Mode::Correlation, Correction::Bonferroni);
        let (_, results) = session.correlation.output.as_ref().unwrap();
        assert!(results
            .rows
            .iter()
            .all(|r| r.p_value_corrected >= r.p_value));
        session.correlation.analysis.method = CorrelationMethod::Pearson;
        session.invalidate(Mode::Correlation);
        session.run_to_completion(Mode::Correlation);
        let (_, results) = session.correlation.output.as_ref().unwrap();
        let after: Vec<f64> = results.rows.iter().map(|r| r.coefficient).collect();
        assert_ne!(before, after);

        // Switching samples off re-runs the analysis; with too few left it
        // says so.
        let most: Vec<String> = ["A1", "A2", "A3", "B1", "B2", "B3"]
            .map(String::from)
            .to_vec();
        session.run_to_completion(Mode::Correlation);
        assert!(session.correlation.output.is_some());
        session.set_samples_active(&most, false);
        session.run_to_completion(Mode::Correlation);
        assert!(session
            .error(Mode::Correlation)
            .unwrap()
            .contains("at least three"));
        // The earlier results are not left on show beside the error.
        assert!(session.correlation.output.is_none());
    }

    #[test]
    fn the_field_compared_is_not_adjusted_for_or_pairing() {
        let mut session = loaded();
        session.set_group_field("Group");
        session.set_adjust_for(
            Mode::TwoGroups,
            vec!["Site".to_string(), "Depth".to_string()],
        );
        session.set_adjust_for(Mode::MultipleGroups, vec!["Site".to_string()]);
        session.set_pair_field(Mode::TwoGroups, Some("Subject".to_string()));
        assert_eq!(session.groups.analysis.test, GroupTest::PairedT);
        session.set_pair_field(Mode::MultipleGroups, Some("Subject".to_string()));
        // Grouping by a field adjusted for takes it out of Adjust for.
        session.set_group_field("Site");
        assert_eq!(session.groups.adjust_for, ["Depth"]);
        assert!(session.multi.adjust_for.is_empty());
        assert_eq!(session.groups.pair_field.as_deref(), Some("Subject"));
        // Grouping by the field that pairs the samples unpairs them, and
        // the tests with them.
        session.set_group_field("Subject");
        assert_eq!(session.groups.pair_field, None);
        assert_eq!(session.multi.pair_field, None);
        assert_eq!(session.groups.analysis.test, GroupTest::Welch);
        assert!(!session.multi.analysis.test.is_matched());
        // A correlation with a field adjusted for.
        session.set_adjust_for(Mode::Correlation, vec!["Depth".to_string()]);
        session.set_correlation_field(Some("Depth".to_string()));
        assert!(session.correlation.adjust_for.is_empty());
        assert_eq!(session.correlation.field.as_deref(), Some("Depth"));
    }

    #[test]
    fn switching_all_samples_leaves_those_the_sample_filter_hides() {
        let mut session = loaded();
        let all: Vec<String> = session.metadata.as_ref().unwrap().samples().to_vec();
        session
            .set_sample_filter(Some(("Site", &["gut".to_string()])))
            .unwrap();
        let switched_on = |session: &Session| -> Vec<String> {
            let metadata = session.metadata.as_ref().unwrap();
            all.iter()
                .filter(|s| metadata.is_switched_on(s))
                .cloned()
                .collect()
        };
        // Everything is on already: switching every sample on changes
        // nothing, so nothing is run again.
        let generation = session.generation;
        session.set_samples_active(&all, true);
        assert_eq!(session.generation, generation);
        // Remove all: the samples the filter keeps are switched off, the
        // ones it hides stay as they were.
        session.set_samples_active(&all, false);
        assert_eq!(session.generation, generation + 1);
        assert_eq!(switched_on(&session), ["A3", "B2", "B3", "C3"]);
        // Without the filter, the skin samples take part again.
        session.set_sample_filter(None).unwrap();
        let metadata = session.metadata.as_ref().unwrap();
        assert_eq!(metadata.active_samples(), ["A3", "B2", "B3", "C3"]);
    }

    #[test]
    fn analyses_can_be_adjusted_for_other_fields() {
        // As META, with an age for every sample but B3.
        const AGES: &str = "Id\tGroup\tSite\tAge\tDepth\n\
            A1\tA\tgut\t30\t1.0\nA2\tA\tgut\t41\t2.5\nA3\tA\tskin\t35\t4.0\n\
            B1\tB\tgut\t52\t5.0\nB2\tB\tskin\t47\t7.5\nB3\tB\tskin\t\t8.0\n\
            C1\tC\tgut\t38\t9.0\nC2\tC\tgut\t44\t11.0\nC3\tC\tskin\t50\t12.0\n";
        let mut session = Session::default();
        session.load_profile("test.spf", SPF).unwrap();
        session.load_metadata("ages.tsv", AGES).unwrap();
        session.groups.group1 = "A".to_string();
        session.groups.group2 = Some("B".to_string());

        // Welch's t-test has no adjusted form: adjusting switches to the
        // t-test, which runs as the linear model, and the test is named so.
        assert_eq!(session.groups.analysis.test, GroupTest::Welch);
        session.set_adjust_for(Mode::TwoGroups, vec!["Site".to_string()]);
        assert_eq!(session.groups.analysis.test, GroupTest::TTest);
        assert_eq!(session.test_label(Mode::TwoGroups), "Linear model");
        session.run_to_completion(Mode::TwoGroups);
        let (profile, results) = session.groups.output.as_ref().unwrap();
        assert_eq!(profile.profile.sample_names.len(), 6);
        assert_eq!(results.test_name(), "Linear model, adjusted for Site");

        // The rank test is stratified by one categorical field, and ordinal
        // regression for a numeric field.
        session.groups.analysis.test = GroupTest::MannWhitney;
        assert_eq!(
            session.test_label(Mode::TwoGroups),
            "Stratified Wilcoxon test"
        );
        session.set_adjust_for(Mode::TwoGroups, vec!["Age".to_string()]);
        assert_eq!(session.test_label(Mode::TwoGroups), "Ordinal regression");
        session.set_adjust_for(Mode::TwoGroups, Vec::new());
        assert_eq!(session.test_label(Mode::TwoGroups), "Mann-Whitney U test");

        // A test of paired samples is kept, and cannot be run adjusted.
        session.groups.analysis.test = GroupTest::PairedT;
        session.set_adjust_for(Mode::TwoGroups, vec!["Site".to_string()]);
        assert_eq!(session.groups.analysis.test, GroupTest::PairedT);
        assert!(session
            .adjustment_problem(Mode::TwoGroups)
            .unwrap()
            .contains("cannot be adjusted"));
        session.run_to_completion(Mode::TwoGroups);
        assert!(session.groups.output.is_none());
        assert!(session.error(Mode::TwoGroups).is_some());
        session.groups.analysis.test = GroupTest::TTest;

        // B3 has no age and is left out.
        session.set_adjust_for(Mode::TwoGroups, vec!["Age".to_string(), "Site".to_string()]);
        session.run_to_completion(Mode::TwoGroups);
        let (profile, results) = session.groups.output.as_ref().unwrap();
        assert_eq!(profile.profile.sample_names.len(), 5);
        assert_eq!(profile.covariates.left_out, 1);
        assert!(results.adjustment.is_some());

        // The field that makes the groups cannot be adjusted for.
        session.set_adjust_for(Mode::TwoGroups, vec!["Group".to_string()]);
        assert!(session
            .adjustment_problem(Mode::TwoGroups)
            .unwrap()
            .contains("field being analysed"));

        // Multiple groups and correlation.
        session.multi.analysis.test = MultiGroupTest::KruskalWallis;
        session.set_adjust_for(Mode::MultipleGroups, vec!["Site".to_string()]);
        session.run_to_completion(Mode::MultipleGroups);
        let (_, results) = session.multi.output.as_ref().unwrap();
        assert_eq!(
            results.test_name(),
            "Stratified Kruskal-Wallis H test, adjusted for Site"
        );
        session.multi.analysis.test = MultiGroupTest::WelchAnova;
        session.set_adjust_for(Mode::MultipleGroups, vec!["Age".to_string()]);
        assert_eq!(session.multi.analysis.test, MultiGroupTest::Anova);
        assert_eq!(session.test_label(Mode::MultipleGroups), "Linear model");
        session.correlation.field = Some("Depth".to_string());
        session.correlation.analysis.method = CorrelationMethod::Spearman;
        session.set_adjust_for(Mode::Correlation, vec!["Age".to_string()]);
        assert_eq!(
            session.correlation.analysis.method,
            CorrelationMethod::Pearson
        );
        assert_eq!(
            session.test_label(Mode::Correlation),
            "Partial correlation (Pearson)"
        );
        session.run_to_completion(Mode::Correlation);
        let (profile, results) = session.correlation.output.as_ref().unwrap();
        assert_eq!(profile.values.len(), 8);
        assert!(results.adjustment.is_some());

        // Other metadata: the fields are forgotten.
        session.load_metadata("test.tsv", META).unwrap();
        assert!(session.adjust_for(Mode::TwoGroups).is_empty());
        assert!(session.adjust_for(Mode::Correlation).is_empty());
    }

    #[test]
    fn the_transform_changes_p_values_only() {
        use stamp_core::stats::results::Transform;
        let mut session = loaded();
        session.profile_level = "Genus".to_string();
        session.invalidate_all();
        session.run_to_completion(Mode::TwoGroups);
        session.run_to_completion(Mode::MultipleGroups);
        let plain: Vec<(String, f64, f64)> = session
            .groups
            .output
            .as_ref()
            .unwrap()
            .1
            .rows
            .iter()
            .map(|r| (r.feature.clone(), r.p_value, r.effect_size))
            .collect();
        let multi_plain: Vec<f64> = session
            .multi
            .output
            .as_ref()
            .unwrap()
            .1
            .rows
            .iter()
            .map(|r| r.p_value)
            .collect();
        session.groups.analysis.transform = Transform::CentredLogRatio;
        session.multi.analysis.transform = Transform::CentredLogRatio;
        session.invalidate_all();
        session.run_to_completion(Mode::TwoGroups);
        session.run_to_completion(Mode::MultipleGroups);
        let (_, results) = session.groups.output.as_ref().unwrap();
        let mut changed = false;
        for (feature, p, effect) in &plain {
            let row = results.rows.iter().find(|r| r.feature == *feature).unwrap();
            assert_eq!(row.effect_size, *effect);
            changed |= row.p_value != *p;
        }
        assert!(changed);
        let multi: Vec<f64> = session
            .multi
            .output
            .as_ref()
            .unwrap()
            .1
            .rows
            .iter()
            .map(|r| r.p_value)
            .collect();
        assert_ne!(multi, multi_plain);
    }
}
