//! The analysis wizard: a few questions that lead from what someone wants
//! to know to the analysis, test and plots that answer it. This module is
//! the questions, which answers the loaded data allows, and what each path
//! ends on; it has no user interface code (that is `wizard_ui.rs`), so it
//! is tested on its own. The flow chart it follows is in
//! `docs/design/WIZARD_PLAN.md`.

use stamp_core::stats::adjusted::AdjustedMethod;
use stamp_core::stats::community_analysis::DiversityTest;
use stamp_core::stats::correction::Correction;
use stamp_core::stats::correlation::CorrelationMethod;
use stamp_core::stats::multi_group::MultiGroupTest;
use stamp_core::stats::post_hoc::PostHocTest;
use stamp_core::stats::results::{SpreadSummary, Transform};
use stamp_core::stats::two_group::GroupTest;
use stamp_core::stats::two_sample::SampleTest;

use crate::plots::{PlotKind, PlotSettings};
use crate::session::{Mode, Session};

/// First question: what is compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Comparison {
    TwoSamples,
    TwoGroups,
    MultipleGroups,
    Variable,
}

/// Second question: what the user wants to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Question {
    Differ,
    Follow,
    Together,
    Communities,
    Diversity,
    MadeOf,
    Depth,
}

/// Third question, for features that differ between groups: are the
/// groups made of the same subjects? Or do they differ in something else
/// that the test should be adjusted for?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Design {
    Independent,
    Matched,
    /// Independent groups that differ in another variable (age, sex,
    /// site), which the test is adjusted for.
    Adjusted,
}

/// Fourth question, for features that differ between groups: what the
/// data look like, or what kind of difference is of interest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Data {
    Typical,
    SmallOrExtreme,
    MostlyAbsent,
    Presence,
    Dominated,
}

/// The step the wizard is at, in the order the steps are taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Comparison,
    Question,
    Design,
    Data,
    Result,
}

/// One of the wizard's choices, of any step: what a card stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Choice {
    Comparison(Comparison),
    Question(Question),
    Design(Design),
    Data(Data),
}

impl Comparison {
    pub const ALL: [Comparison; 4] = [
        Comparison::TwoSamples,
        Comparison::TwoGroups,
        Comparison::MultipleGroups,
        Comparison::Variable,
    ];

    /// The analysis of the main window that makes this comparison.
    pub fn mode(self) -> Mode {
        match self {
            Comparison::TwoSamples => Mode::TwoSamples,
            Comparison::TwoGroups => Mode::TwoGroups,
            Comparison::MultipleGroups => Mode::MultipleGroups,
            Comparison::Variable => Mode::Correlation,
        }
    }

    fn is_groups(self) -> bool {
        matches!(self, Comparison::TwoGroups | Comparison::MultipleGroups)
    }
}

impl Question {
    pub const ALL: [Question; 7] = [
        Question::Differ,
        Question::Follow,
        Question::Together,
        Question::Communities,
        Question::Diversity,
        Question::MadeOf,
        Question::Depth,
    ];

    /// Whether the question can be asked of a comparison at all, whatever
    /// data are loaded. Which features differ is asked of samples or
    /// groups, which follow a variable of samples along one, and two
    /// samples cannot show which features occur together.
    pub fn applies_to(self, comparison: Comparison) -> bool {
        !matches!(
            (self, comparison),
            (Question::Differ, Comparison::Variable)
                | (
                    Question::Follow,
                    Comparison::TwoSamples | Comparison::TwoGroups | Comparison::MultipleGroups
                )
                | (Question::Together, Comparison::TwoSamples)
        )
    }
}

impl Design {
    pub const ALL: [Design; 3] = [Design::Independent, Design::Matched, Design::Adjusted];
}

impl Data {
    pub const ALL: [Data; 5] = [
        Data::Typical,
        Data::SmallOrExtreme,
        Data::MostlyAbsent,
        Data::Presence,
        Data::Dominated,
    ];
}

impl Step {
    /// The question a step asks.
    pub fn heading(self) -> &'static str {
        match self {
            Step::Comparison => "What are you comparing?",
            Step::Question => "What is your research question?",
            Step::Design => "Were the same subjects sampled in every group?",
            Step::Data => "What kind of difference, in what kind of data?",
            Step::Result => "Recommended analysis",
        }
    }

    /// A word for the step in the trail of answers.
    pub fn name(self) -> &'static str {
        match self {
            Step::Comparison => "Comparison",
            Step::Question => "Question",
            Step::Design => "Design",
            Step::Data => "Data",
            Step::Result => "Result",
        }
    }
}

impl Choice {
    /// The name on the card.
    pub fn title(self) -> &'static str {
        match self {
            Choice::Comparison(c) => match c {
                Comparison::TwoSamples => "Two samples",
                Comparison::TwoGroups => "Two groups",
                Comparison::MultipleGroups => "Multiple groups",
                Comparison::Variable => "Samples along a measured variable",
            },
            Choice::Question(q) => match q {
                Question::Differ => "Which features differ?",
                Question::Follow => "Which features rise or fall with the variable?",
                Question::Together => "Which features occur together?",
                Question::Communities => "Do the communities differ as a whole?",
                Question::Diversity => "Does diversity differ?",
                Question::MadeOf => "What are the samples made of?",
                Question::Depth => "Were the samples sequenced deeply enough?",
            },
            Choice::Design(d) => match d {
                Design::Independent => "No: different subjects in each group",
                Design::Matched => "Yes: the same subjects in every group",
                Design::Adjusted => "No, but another variable differs between the groups",
            },
            Choice::Data(d) => match d {
                Data::Typical => "More or less abundant: most data",
                Data::SmallOrExtreme => "More or less abundant: small groups or extreme samples",
                Data::MostlyAbsent => "More or less abundant: features absent from most samples",
                Data::Presence => "Found in more samples of one group",
                Data::Dominated => "A few features dominate every sample",
            },
        }
    }

    /// One line beneath the name.
    pub fn summary(self) -> &'static str {
        match self {
            Choice::Comparison(c) => match c {
                Comparison::TwoSamples => "One sample of each condition, without replicates.",
                Comparison::TwoGroups => "Several samples of each of two conditions.",
                Comparison::MultipleGroups => {
                    "Several samples of each of three or more conditions."
                }
                Comparison::Variable => {
                    "Each sample has an associated measurement, e.g. pH, age, depth, dose."
                }
            },
            Choice::Question(q) => match q {
                Question::Differ => {
                    "Identify taxa or functions that are more abundant in one sample or group \
                     than in another."
                }
                Question::Follow => {
                    "Identify features that become more or less abundant as the measurement \
                     increases."
                }
                Question::Together => {
                    "Explore which features tend to be abundant in the same samples, and \
                     which avoid each other."
                }
                Question::Communities => {
                    "Identify whether the samples differ in overall composition, taking all \
                     features together."
                }
                Question::Diversity => {
                    "Identify whether the samples differ in how many features they hold, and \
                     in how evenly abundant those features are."
                }
                Question::MadeOf => "Explore what each sample contains, with plots and no test.",
                Question::Depth => {
                    "Explore whether sequencing the samples further would have found more \
                     features."
                }
            },
            Choice::Design(d) => match d {
                Design::Independent => "Patients and healthy controls; two different lakes.",
                Design::Matched => "Before and after treatment; the same sites each season.",
                Design::Adjusted => "Patients older than the controls; lakes sampled by two labs.",
            },
            Choice::Data(d) => match d {
                Data::Typical => "About ten or more samples in each group.",
                Data::SmallOrExtreme => "Few samples, or one or two far from the rest.",
                Data::MostlyAbsent => "Rare features, zero in most samples.",
                Data::Presence => "Present or absent, whatever the abundance.",
                Data::Dominated => "One or two features hold most of the sequences.",
            },
        }
    }

    /// The longer explanation behind the "i" button.
    pub fn info(self) -> &'static str {
        match self {
            Choice::Comparison(c) => match c {
                Comparison::TwoSamples => {
                    "A single sample of each condition, such as one metagenome from a healthy \
                     gut and one from a diseased gut. The tests assess whether a feature \
                     makes up a different proportion of the sequences in the two samples, \
                     given the number of sequences in each. Without replicates, the variation \
                     among samples of the same condition is unknown, so the result describes \
                     these two samples and cannot be generalised to the conditions."
                }
                Comparison::TwoGroups => {
                    "Replicate samples of two conditions, such as ten patients and ten \
                     controls. The groups are the values of a metadata field (the group \
                     field). The variation among the samples within each group determines how \
                     large a difference between the groups must be to be statistically \
                     significant."
                }
                Comparison::MultipleGroups => {
                    "A group field with three or more values, such as three diets or four \
                     seasons. Each feature is tested for any difference among the groups, and \
                     a post-hoc test then identifies the pairs of groups that differ. Testing \
                     every pair with a two-group test instead would inflate the number of \
                     false positives."
                }
                Comparison::Variable => {
                    "Each sample has a numeric measurement in the metadata rather than a \
                     category, such as soil pH, host age or water depth. Instead of comparing \
                     groups, the analysis assesses whether the abundance of each feature \
                     increases or decreases with the measurement."
                }
            },
            Choice::Question(q) => match q {
                Question::Differ => {
                    "Identifies the taxa or functions that are more abundant in one sample or \
                     group than in another. Each feature is tested separately, so the \
                     recommended analysis includes a correction for multiple tests. The \
                     result is a list of features, each with an effect size, a confidence \
                     interval and a p-value."
                }
                Question::Follow => {
                    "Identifies the features whose abundance increases or decreases with the \
                     measurement, such as genera that increase with soil pH. Each feature is \
                     given a correlation coefficient, from -1 (a consistent decrease) to +1 \
                     (a consistent increase), and a p-value."
                }
                Question::Together => {
                    "Explores which features tend to be abundant in the same samples and \
                     which tend to exclude each other, by correlating pairs of features \
                     across the samples. A correlation between two features does not show \
                     that they interact: both may respond to the same conditions."
                }
                Question::Communities => {
                    "Considers each sample as a whole rather than one feature at a time. An \
                     ordination places similar samples close together, and permutation tests \
                     assess whether composition differs between the groups or changes with \
                     the measurement. A useful first analysis of a new data set."
                }
                Question::Diversity => {
                    "Alpha diversity summarises each sample as a single value: the number of \
                     features it holds (richness), or how evenly the sequences are shared \
                     among them. These values are then compared between the groups, for \
                     example to assess whether a gut community is less diverse after \
                     antibiotics."
                }
                Question::MadeOf => {
                    "Describes the data without a statistical test: the most abundant \
                     features, the similarity of the samples, the features shared between \
                     groups, and where the samples were collected."
                }
                Question::Depth => {
                    "A sample sequenced too shallowly lacks its rare features and appears \
                     less diverse than it is. Rarefaction curves show the number of features \
                     that would have been found with fewer sequences; a curve that has \
                     levelled off indicates that further sequencing would add few features."
                }
            },
            Choice::Design(d) => match d {
                Design::Independent => {
                    "The samples of one group are unrelated to particular samples of another: \
                     different people, animals or sites. This is the most common design, and \
                     the appropriate choice when no pairing or confounding variable is known."
                }
                Design::Matched => {
                    "Each subject (a person, an animal, a site) was sampled once in every \
                     group, for example before and after a treatment or at each time point. A \
                     paired test compares each subject with itself, so that variation between \
                     subjects, which is often large, does not obscure a consistent change. A \
                     metadata field must identify the subject of each sample."
                }
                Design::Adjusted => {
                    "The subjects differ between the groups, and so does another variable \
                     that may affect the community: for example, the patients are older than \
                     the controls or were sampled at other sites. A difference between the \
                     groups could then reflect that variable. The test is adjusted for one or \
                     more metadata fields, and assesses whether the groups differ once those \
                     fields are accounted for. Samples without a value for a field are \
                     excluded."
                }
            },
            Choice::Data(d) => match d {
                Data::Typical => {
                    "With about ten or more samples in each group, tests of the mean \
                     abundance (t-tests, analysis of variance) are reliable even when the \
                     data are not normally distributed. They have the greatest power and give \
                     a difference in means with a confidence interval."
                }
                Data::SmallOrExtreme => {
                    "With few samples, or when one or two samples have a far higher abundance \
                     than the rest, a mean can be determined by those samples. Rank-based \
                     tests use only the order of the values, so an extreme sample has no more \
                     influence than any other. They have slightly less power when the data \
                     are approximately normal."
                }
                Data::MostlyAbsent => {
                    "Features that are zero in most samples and present in a few are poorly \
                     suited to tests of means or of ranks. White's non-parametric t-test was \
                     designed for such sparse data from two groups: it obtains p-values by \
                     permuting the samples between the groups, and uses Fisher's exact test \
                     on pooled counts for the sparsest features."
                }
                Data::Presence => {
                    "Tests whether a feature is detected in a greater proportion of the \
                     samples of one group, regardless of its abundance: for example, a \
                     pathogen present in 8 of 10 patients and 1 of 10 controls. Suited to \
                     features that are absent from many samples."
                }
                Data::Dominated => {
                    "Abundances are proportions of a whole, so an increase in one abundant \
                     feature lowers the proportion of every other feature even if nothing \
                     else has changed. Where a few features hold most of the sequences, this \
                     can produce spurious differences. The centred log-ratio transform \
                     expresses each feature relative to the geometric mean of its sample, \
                     which removes this effect."
                }
            },
        }
    }
}

/// Whether a choice can be made with the loaded data, and if not, why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    Yes,
    No(String),
}

impl Availability {
    pub fn is_available(&self) -> bool {
        *self == Availability::Yes
    }

    fn no(reason: impl Into<String>) -> Availability {
        Availability::No(reason.into())
    }
}

/// What the wizard needs to know about the loaded data.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Facts {
    /// Samples in the profile; zero if none is loaded.
    pub samples: usize,
    pub has_metadata: bool,
    pub group_field: Option<String>,
    /// The groups ticked in the group list that can be tested, with two or
    /// more samples switched on, with their number of samples. (A ticked
    /// group of one sample is left out of the tests.)
    pub groups: Vec<(String, usize)>,
    /// The two groups of the two-group analysis.
    pub two_groups: Option<(String, String)>,
    /// The two samples of the two-sample analysis.
    pub two_samples: Option<(String, String)>,
    pub numeric_fields: Vec<String>,
    /// The features at the profile level, in alphabetical order: those a
    /// single-feature plot can show.
    pub features: Vec<String>,
    /// The numeric field of the correlation analysis.
    pub variable: Option<String>,
    /// Metadata fields that match the samples of the two groups in pairs,
    /// with the number of pairs (at least two).
    pub pair_fields: Vec<(String, usize)>,
    /// Metadata fields that name subjects with one sample in every ticked
    /// group, with the number of subjects (at least two).
    pub subject_fields: Vec<(String, usize)>,
    /// True if every value of the profile is a whole number of sequences.
    pub whole_counts: bool,
    /// True if the metadata has a latitude and a longitude.
    pub has_coordinates: bool,
    /// Metadata fields a test can be adjusted for: every field but the
    /// group field (for groups) or the numeric field (for a variable), as
    /// [`Facts::covariates_for`] gives them.
    pub covariate_fields: Vec<String>,
    /// The metadata fields that are categorical (not every value is a
    /// number): adjusting for one of them alone uses the stratified rank
    /// tests.
    pub categorical_fields: Vec<String>,
    /// How many features differ in spread between the ticked groups by the
    /// Brown-Forsythe test, on proportions and on centred log-ratios; with
    /// three or more groups.
    pub spread: Option<SpreadSummary>,
    pub spread_clr: Option<SpreadSummary>,
}

impl Facts {
    /// What identifies the facts of a session: they are found again only
    /// when this changes. The map's coordinate fields are chosen in the
    /// plot settings.
    pub fn key(session: &Session, settings: &PlotSettings) -> String {
        format!(
            "{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            session.generation,
            (&settings.map_lat_field, &settings.map_lon_field),
            session.group_field,
            session.multi.active_groups,
            session.groups.group1,
            session.groups.group2,
            (&session.samples.sample1, &session.samples.sample2),
            session.correlation.field,
            (
                &session.profile_level,
                &session.parent_level,
                session.unclassified
            ),
        )
    }

    pub fn of(session: &Session, settings: &PlotSettings) -> Facts {
        let Some(tree) = &session.tree else {
            return Facts::default();
        };
        let mut facts = Facts {
            samples: tree.num_samples(),
            has_metadata: session.metadata.is_some(),
            covariate_fields: session
                .metadata
                .as_ref()
                .map(|m| m.fields().to_vec())
                .unwrap_or_default(),
            categorical_fields: session
                .metadata
                .as_ref()
                .map(|m| {
                    m.fields()
                        .iter()
                        .filter(|f| !stamp_core::stats::adjusted::is_numeric_covariate(m, f))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default(),
            group_field: session.group_field.clone(),
            numeric_fields: session.numeric_fields(),
            variable: session.correlation.field.clone(),
            whole_counts: tree
                .rows()
                .all(|(_, counts)| counts.iter().all(|v| *v >= 0.0 && v.fract() == 0.0)),
            ..Facts::default()
        };
        if let Some(first) = tree.sample_names().first() {
            if let Ok(profile) = tree.profile(
                &[first.as_str()],
                session.parent_level.as_deref(),
                &session.profile_level,
                session.unclassified,
            ) {
                facts.features = profile.features().iter().map(|f| f.name.clone()).collect();
                facts.features.sort_by(|a, b| crate::app::name_order(a, b));
            }
        }
        if facts.samples >= 2 {
            facts.two_samples = Some((
                session.samples.sample1.clone(),
                session.samples.sample2.clone(),
            ));
        }
        let Some(metadata) = &session.metadata else {
            return facts;
        };
        let (lat, lon) = crate::plots::map_fields(metadata, settings);
        facts.has_coordinates = lat.is_some() && lon.is_some();
        let Some(grouping) = session.grouping() else {
            return facts;
        };
        facts.groups = grouping
            .names()
            .filter(|name| session.multi.active_groups.iter().any(|a| a == name))
            .filter_map(|name| {
                let size = grouping.samples(name).map_or(0, <[String]>::len);
                (size >= 2).then(|| (name.to_string(), size))
            })
            .collect();
        // The two groups of the two-group analysis, or the first two if it
        // compares one group with all other samples. A group of the
        // analysis that is not among the groups (unticked, or with one
        // sample) gives way to the first of them that is not the other.
        let listed = |name: &str| facts.groups.iter().any(|(n, _)| n == name);
        let other_than = |name: Option<&str>| {
            facts
                .groups
                .iter()
                .map(|(n, _)| n)
                .find(|n| Some(n.as_str()) != name)
                .cloned()
        };
        let first = Some(session.groups.group1.clone())
            .filter(|g| listed(g))
            .or_else(|| {
                let second = session.groups.group2.as_deref().filter(|g| listed(g));
                other_than(second)
            });
        if let Some(first) = first {
            let second = session
                .groups
                .group2
                .clone()
                .filter(|g| listed(g) && *g != first)
                .or_else(|| other_than(Some(&first)));
            if let Some(second) = second {
                facts.two_groups = Some((first, second));
            }
        }
        let names: Vec<String> = facts.groups.iter().map(|(name, _)| name.clone()).collect();
        if names.len() >= 3 {
            let active: Vec<&str> = names.iter().map(String::as_str).collect();
            if let Ok(profile) = tree.multi_group_profile(
                &grouping,
                Some(&active),
                session.parent_level.as_deref(),
                &session.profile_level,
                session.unclassified,
            ) {
                facts.spread = Some(SpreadSummary::of_profile(&profile, Transform::None));
                facts.spread_clr = Some(SpreadSummary::of_profile(
                    &profile,
                    Transform::CentredLogRatio,
                ));
            }
        }
        for field in metadata.fields() {
            if Some(field) == session.group_field.as_ref() {
                continue;
            }
            if let Some((first, second)) = &facts.two_groups {
                if let Ok(pairing) = metadata.paired_groups(&grouping, first, second, field) {
                    if pairing.pairs >= 2 {
                        facts.pair_fields.push((field.clone(), pairing.pairs));
                    }
                }
            }
            if names.len() >= 3 {
                if let Ok(matching) = metadata.matched_groups(&grouping, &names, field) {
                    if matching.pairs >= 2 {
                        facts.subject_fields.push((field.clone(), matching.pairs));
                    }
                }
            }
        }
        facts
    }

    /// The fields a test of `comparison` can be adjusted for: every field
    /// but the one the samples are grouped by, or the numeric field for a
    /// variable.
    pub fn covariates_for(&self, comparison: Option<Comparison>) -> Vec<String> {
        let own = match comparison {
            Some(Comparison::Variable) => self.variable.as_ref(),
            _ => self.group_field.as_ref(),
        };
        self.covariate_fields
            .iter()
            .filter(|f| Some(*f) != own)
            .cloned()
            .collect()
    }

    /// Samples in the smallest of the groups a comparison is between.
    fn smallest_group(&self, comparison: Comparison) -> Option<usize> {
        match comparison {
            Comparison::TwoGroups => {
                let (first, second) = self.two_groups.as_ref()?;
                self.groups
                    .iter()
                    .filter(|(name, _)| name == first || name == second)
                    .map(|(_, size)| *size)
                    .min()
            }
            Comparison::MultipleGroups => self.groups.iter().map(|(_, size)| *size).min(),
            _ => None,
        }
    }

    /// The fields that can match the subjects of a comparison's groups.
    pub fn matching_fields(&self, comparison: Comparison) -> &[(String, usize)] {
        match comparison {
            Comparison::TwoGroups => &self.pair_fields,
            Comparison::MultipleGroups => &self.subject_fields,
            _ => &[],
        }
    }

    /// The number of groups with samples, as words ("1 group", "2 groups").
    fn group_count(&self) -> String {
        match self.groups.len() {
            1 => "1 group".to_string(),
            n => format!("{n} groups"),
        }
    }

    pub fn comparison(&self, comparison: Comparison) -> Availability {
        if self.samples == 0 {
            return Availability::no("No profile is loaded.");
        }
        let field = self.group_field.as_deref().unwrap_or("");
        match comparison {
            Comparison::TwoSamples if self.samples < 2 => {
                Availability::no("The profile has only one sample.")
            }
            Comparison::TwoSamples => Availability::Yes,
            Comparison::TwoGroups | Comparison::MultipleGroups if !self.has_metadata => {
                Availability::no("No metadata file is loaded.")
            }
            Comparison::TwoGroups if self.groups.len() < 2 => Availability::no(format!(
                "The group field \"{field}\" has {} with samples; two or more are needed.",
                self.group_count()
            )),
            Comparison::MultipleGroups if self.groups.len() < 3 => Availability::no(format!(
                "The group field \"{field}\" has {} with samples; three or more are needed.",
                self.group_count()
            )),
            Comparison::TwoGroups | Comparison::MultipleGroups => Availability::Yes,
            Comparison::Variable if !self.has_metadata => {
                Availability::no("No metadata file is loaded.")
            }
            Comparison::Variable if self.numeric_fields.is_empty() => {
                Availability::no("No metadata field holds a number for three or more samples.")
            }
            Comparison::Variable => Availability::Yes,
        }
    }

    pub fn question(&self, comparison: Comparison, question: Question) -> Availability {
        use Comparison::*;
        match (question, comparison) {
            (Question::Differ, Variable) => {
                Availability::no("Samples along a variable form no groups to compare.")
            }
            (Question::Follow, Variable) => Availability::Yes,
            (Question::Follow, _) => {
                Availability::no("Only for samples along a measured variable.")
            }
            (Question::Together, TwoSamples) => {
                Availability::no("Two samples cannot show which features occur together.")
            }
            (Question::Depth, TwoGroups | MultipleGroups | Variable) if !self.whole_counts => {
                Availability::no("The profile holds fractional values, not counts of sequences.")
            }
            _ => Availability::Yes,
        }
    }

    pub fn design(&self, comparison: Comparison, design: Design) -> Availability {
        match design {
            Design::Independent => Availability::Yes,
            Design::Matched if comparison == Comparison::Variable => {
                Availability::no("Samples along a variable are not in pairs.")
            }
            Design::Matched if self.matching_fields(comparison).is_empty() => {
                Availability::no(match comparison {
                    Comparison::TwoGroups => {
                        "No metadata field pairs the samples of the two groups."
                    }
                    _ => "No metadata field names subjects with one sample in every group.",
                })
            }
            Design::Matched => Availability::Yes,
            Design::Adjusted if self.covariates_for(Some(comparison)).is_empty() => {
                Availability::no(if comparison == Comparison::Variable {
                    "The metadata has no field besides the numeric field."
                } else {
                    "The metadata has no field besides the group field."
                })
            }
            Design::Adjusted => Availability::Yes,
        }
    }

    pub fn data(&self, comparison: Comparison, design: Design, data: Data) -> Availability {
        match (data, comparison, design) {
            (Data::MostlyAbsent, Comparison::TwoGroups, Design::Independent) => Availability::Yes,
            // Adjusted, features absent from most samples are tested by
            // their presence, with logistic regression.
            (Data::MostlyAbsent, _, Design::Adjusted) => Availability::Yes,
            (Data::MostlyAbsent, _, Design::Matched) => {
                Availability::no("The test for sparse features compares independent groups.")
            }
            (Data::MostlyAbsent, _, _) => {
                Availability::no("The test for sparse features compares two groups.")
            }
            (Data::Presence, Comparison::MultipleGroups, Design::Matched) => {
                Availability::no("STAMP has no test of presence for three or more matched groups.")
            }
            _ => Availability::Yes,
        }
    }

    /// The answer about the data that the loaded data suggest, with the
    /// reason in a few words.
    pub fn suggested(&self, comparison: Comparison, design: Design) -> Option<(Data, String)> {
        let size = match design {
            Design::Independent | Design::Adjusted => self.smallest_group(comparison)?,
            Design::Matched => self
                .matching_fields(comparison)
                .iter()
                .map(|(_, subjects)| *subjects)
                .max()?,
        };
        let what = match design {
            Design::Independent | Design::Adjusted => "your smallest group has",
            Design::Matched => "your groups share",
        };
        let unit = match (design, size) {
            (Design::Independent | Design::Adjusted, 1) => "sample",
            (Design::Independent | Design::Adjusted, _) => "samples",
            (Design::Matched, 1) => "subject",
            (Design::Matched, _) => "subjects",
        };
        let data = if size < 10 {
            Data::SmallOrExtreme
        } else {
            Data::Typical
        };
        Some((data, format!("Suggested: {what} {size} {unit}")))
    }
}

/// What applying a recommendation changes in the session, beyond showing
/// its analysis and first plot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Change {
    pub sample_test: Option<SampleTest>,
    pub group_test: Option<GroupTest>,
    pub multi_test: Option<(MultiGroupTest, PostHocTest)>,
    pub method: Option<CorrelationMethod>,
    pub transform: Option<Transform>,
    pub correction: Option<Correction>,
    /// The field that pairs or matches the samples.
    pub subject_field: Option<String>,
    /// The two named groups a paired test needs.
    pub two_groups: Option<(String, String)>,
    /// Join the pairs in the box plot.
    pub show_pairs: bool,
    /// The fields the test is adjusted for (empty: not adjusted).
    pub adjust_for: Option<Vec<String>>,
    /// The test of diversity of the community analysis.
    pub diversity_test: Option<DiversityTest>,
    /// Set the design of the analysis from `subject_field` (not paired if
    /// `None`) and `adjust_for` (not adjusted if `None`), whatever test is
    /// set: the paths that end on the community tests, which have no test of
    /// features to set but follow the design all the same.
    pub sets_design: bool,
}

/// Where a path through the wizard ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Recommendation {
    /// The test, or the plot where there is no test.
    pub heading: String,
    pub mode: Mode,
    /// What will be set, as "label: value" lines.
    pub settings: Vec<(&'static str, String)>,
    /// Why this is recommended, in a paragraph.
    pub why: String,
    /// The plots to look at, the first of which is shown, each with what
    /// it is for.
    pub plots: Vec<(PlotKind, &'static str)>,
    pub alternatives: Vec<&'static str>,
    /// What to report in a paper.
    pub report: Option<&'static str>,
    /// What the analysis cannot show.
    pub caution: Option<&'static str>,
    pub change: Change,
}

/// The settings of the data chosen on the wizard's first page, beside the
/// comparisons, each with an explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    ParentLevel,
    ProfileLevel,
    GroupField,
}

impl Setting {
    pub const ALL: [Setting; 3] = [
        Setting::ParentLevel,
        Setting::ProfileLevel,
        Setting::GroupField,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Setting::ParentLevel => "Parent level",
            Setting::ProfileLevel => "Profile level",
            Setting::GroupField => "Group field",
        }
    }

    /// What the setting controls, in a paragraph.
    pub fn info(self) -> &'static str {
        match self {
            Setting::ParentLevel => {
                "The denominator of each feature's proportion. With \"Entire sample\", a \
                 feature's proportion is its share of all the sequences of the sample. \
                 With a parent level such as Phylum, it is its share of its parent: each \
                 genus as a proportion of its phylum. The analysis then assesses whether \
                 a genus makes up more or less of its phylum, independently of changes in \
                 the phylum itself. The parent level is always above the profile level; \
                 \"Entire sample\" suits most analyses."
            }
            Setting::ProfileLevel => {
                "The hierarchical level whose features are compared: for a taxonomic \
                 profile, Phylum, Family or Genus; for a functional profile, a pathway or \
                 gene family. A feature includes the sequences assigned to it and to \
                 everything below it. A higher level has fewer, more abundant features \
                 and fewer tests to correct for; a lower level is more specific, with \
                 more and rarer features."
            }
            Setting::GroupField => {
                "The metadata field whose values define the groups, for example Treatment \
                 with the values Control and Drug. Each value with samples is a group, \
                 listed beside the box with its number of samples. A two-group comparison \
                 needs a field with at least two groups, and a multiple-group comparison \
                 at least three. A group can be excluded by unticking it in the group \
                 list of the Data panel, or on the last page of the wizard."
            }
        }
    }
}

/// The answers given so far.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Wizard {
    pub comparison: Option<Comparison>,
    pub question: Option<Question>,
    pub design: Option<Design>,
    pub data: Option<Data>,
    /// The field that matches the subjects, chosen with a matched design.
    pub subject_field: Option<String>,
    /// The fields the test is adjusted for, chosen with an adjusted
    /// design.
    pub covariates: Vec<String>,
    /// The choice whose explanation is shown.
    pub info: Option<Choice>,
    /// The setting of the first page whose explanation is shown.
    pub setting_info: Option<Setting>,
    /// True while the window shows the table of tests ("At a glance")
    /// and not the questions.
    pub glance: bool,
}

/// What an adjusted test cannot do, for its recommendation.
const ADJUSTED_CAUTION: &str = "The adjustment accounts only for the fields chosen, and for a \
    numeric field only for a straight-line relationship. The box and bar plots show the \
    proportions as they are, not adjusted.";
/// [`ADJUSTED_CAUTION`] for the multi-factor PERMANOVA.
const ADJUSTED_COMMUNITIES_CAUTION: &str = "The adjustment accounts only for the fields chosen, \
    and for a numeric field only for a straight-line relationship. The ordination and the \
    distance box plot show the samples as they are, not adjusted.";
/// [`ADJUSTED_CAUTION`] for an adjusted test of alpha diversity, with the
/// caution about sequencing depth that the unadjusted test has.
const ADJUSTED_DIVERSITY_CAUTION: &str = "The adjustment accounts only for the fields chosen, and \
    for a numeric field only for a straight-line relationship. The alpha diversity plot shows \
    each sample's diversity as it is, not adjusted. The number of features found rises with the \
    number of sequences read: rarefy the samples (Statistics > Community statistics) unless they \
    were sequenced to similar depths.";
/// [`ADJUSTED_CAUTION`] for the partial correlation.
const ADJUSTED_FOLLOW_CAUTION: &str = "The adjustment accounts only for the fields chosen, and \
    only for straight-line relationships with them. The correlation scatter plot shows the \
    proportions as they are, not adjusted.";

impl Wizard {
    /// True if the answers lead to an adjusted test but no field to adjust
    /// for has been chosen: the recommendation cannot be set up yet (it
    /// would be the plain test, not an adjusted one).
    pub fn needs_covariates(&self) -> bool {
        self.asks_about_design()
            && self.design == Some(Design::Adjusted)
            && self.covariates.is_empty()
    }

    /// What *Set up this analysis* sets up while the answers lead to an
    /// adjusted test of the features but no field to adjust for is chosen
    /// ([`Wizard::needs_covariates`]): a test of the features has no
    /// adjusted form without a field, so it is the unadjusted test the same
    /// answers lead to for independent groups. Adjusted, features absent
    /// from most samples are tested by their presence (logistic
    /// regression), so here they are tested by presence too: Fisher's exact
    /// test for two groups, the chi-square test of presence for more. `None`
    /// if there is no such test.
    pub fn without_adjustment(&self, facts: &Facts) -> Option<Recommendation> {
        let mut plain = self.clone();
        plain.design = Some(Design::Independent);
        if plain.data == Some(Data::MostlyAbsent) {
            plain.data = Some(Data::Presence);
        }
        plain.recommendation(facts)
    }

    /// The fields an adjusted design adjusts for: those chosen, less the
    /// field of the analysis, which is not adjusted for itself.
    fn adjusted_for(&self, comparison: Comparison, facts: &Facts) -> Vec<String> {
        let own = match comparison {
            Comparison::Variable => facts.variable.as_ref(),
            _ => facts.group_field.as_ref(),
        };
        self.covariates
            .iter()
            .filter(|f| Some(*f) != own)
            .cloned()
            .collect()
    }

    /// The fields of an adjusted design, as the settings list them.
    fn covariates_text(&self) -> String {
        if self.covariates.is_empty() {
            "(choose a field below)".to_string()
        } else {
            self.covariates.join(", ")
        }
    }

    /// The name of a test recommended in its adjusted form: the method
    /// that runs for the fields chosen (`method` gives it, given whether
    /// the fields are a single categorical one). Before a field is chosen
    /// a rank test names both of the methods it can become.
    fn adjusted_name(
        &self,
        facts: &Facts,
        method: impl Fn(bool) -> Option<AdjustedMethod>,
    ) -> String {
        let name = |stratified| method(stratified).map(AdjustedMethod::name).unwrap_or("");
        let stratified =
            matches!(self.covariates.as_slice(), [f] if facts.categorical_fields.contains(f));
        if self.covariates.is_empty() && name(true) != name(false) {
            format!("{} or {}", name(true), name(false).to_lowercase())
        } else {
            name(stratified).to_string()
        }
    }

    /// The heading of a recommended test, with its adjustment.
    fn heading(&self, test: &str, adjusted: bool) -> String {
        if adjusted && !self.covariates.is_empty() {
            format!("{test}, adjusted for {}", self.covariates.join(", "))
        } else if adjusted {
            format!("{test}, adjusted")
        } else {
            test.to_string()
        }
    }

    /// True if the path asks about the design and the data: features that
    /// differ between groups.
    fn asks_about_groups(&self) -> bool {
        self.question == Some(Question::Differ)
            && self.comparison.is_some_and(Comparison::is_groups)
    }

    /// True if the path asks about the design: the tests of features, of
    /// communities and of diversity between groups, which can all be paired
    /// or adjusted, and the features that follow a variable, which can be
    /// adjusted.
    fn asks_about_design(&self) -> bool {
        match (self.comparison, self.question) {
            (
                Some(comparison),
                Some(Question::Differ | Question::Communities | Question::Diversity),
            ) => comparison.is_groups(),
            (Some(Comparison::Variable), Some(Question::Follow)) => true,
            _ => false,
        }
    }

    pub fn step(&self) -> Step {
        if self.comparison.is_none() {
            Step::Comparison
        } else if self.question.is_none() {
            Step::Question
        } else if self.asks_about_design() && self.design.is_none() {
            Step::Design
        } else if self.asks_about_groups() && self.data.is_none() {
            Step::Data
        } else {
            Step::Result
        }
    }

    /// The steps of the path so far, the current one last.
    pub fn steps(&self) -> Vec<Step> {
        let mut steps = vec![Step::Comparison];
        let at = self.step();
        if at == Step::Comparison {
            return steps;
        }
        steps.push(Step::Question);
        if self.asks_about_design() {
            steps.push(Step::Design);
            if self.design.is_some() && self.asks_about_groups() {
                steps.push(Step::Data);
            }
        }
        if at == Step::Result {
            steps.push(Step::Result);
        }
        steps
    }

    /// The answer given at a step, for the trail of answers.
    pub fn answer(&self, step: Step) -> Option<Choice> {
        match step {
            Step::Comparison => self.comparison.map(Choice::Comparison),
            Step::Question => self.question.map(Choice::Question),
            Step::Design => self.design.map(Choice::Design),
            Step::Data => self.data.map(Choice::Data),
            Step::Result => None,
        }
    }

    /// The choices of a step, each with whether the data allow it.
    pub fn choices(&self, step: Step, facts: &Facts) -> Vec<(Choice, Availability)> {
        let comparison = self.comparison.unwrap_or(Comparison::TwoGroups);
        let design = self.design.unwrap_or(Design::Independent);
        match step {
            Step::Comparison => Comparison::ALL
                .into_iter()
                .map(|c| (Choice::Comparison(c), facts.comparison(c)))
                .collect(),
            // Only the questions that can be asked of the comparison: one
            // that never applies to it is left out, not greyed.
            Step::Question => Question::ALL
                .into_iter()
                .filter(|q| q.applies_to(comparison))
                .map(|q| (Choice::Question(q), facts.question(comparison, q)))
                .collect(),
            Step::Design => Design::ALL
                .into_iter()
                .map(|d| (Choice::Design(d), facts.design(comparison, d)))
                .collect(),
            Step::Data => Data::ALL
                .into_iter()
                .map(|d| (Choice::Data(d), facts.data(comparison, design, d)))
                .collect(),
            Step::Result => Vec::new(),
        }
    }

    /// Give an answer; the answers to later questions are forgotten, since
    /// they may no longer apply. Nothing changes if the data do not allow
    /// the choice.
    pub fn choose(&mut self, choice: Choice, facts: &Facts) -> bool {
        let step = match choice {
            Choice::Comparison(_) => Step::Comparison,
            Choice::Question(_) => Step::Question,
            Choice::Design(_) => Step::Design,
            Choice::Data(_) => Step::Data,
        };
        let allowed = self
            .choices(step, facts)
            .into_iter()
            .any(|(c, availability)| c == choice && availability.is_available());
        if !allowed {
            return false;
        }
        self.go_to(step);
        match choice {
            Choice::Comparison(c) => self.comparison = Some(c),
            Choice::Question(q) => self.question = Some(q),
            Choice::Design(d) => {
                self.design = Some(d);
                if d == Design::Matched {
                    let fields =
                        facts.matching_fields(self.comparison.unwrap_or(Comparison::TwoGroups));
                    self.subject_field = fields
                        .iter()
                        .max_by_key(|(_, subjects)| *subjects)
                        .map(|(field, _)| field.clone());
                }
            }
            Choice::Data(d) => self.data = Some(d),
        }
        self.info = None;
        self.setting_info = None;
        true
    }

    /// Return to a step, forgetting its answer and those after it.
    pub fn go_to(&mut self, step: Step) {
        if step <= Step::Data {
            self.data = None;
        }
        if step <= Step::Design {
            self.design = None;
            self.subject_field = None;
            self.covariates.clear();
        }
        if step <= Step::Question {
            self.question = None;
        }
        if step == Step::Comparison {
            self.comparison = None;
        }
        self.info = None;
        self.setting_info = None;
    }

    /// Return to the step before the current one.
    pub fn back(&mut self) {
        let steps = self.steps();
        if let [.., previous, _] = steps.as_slice() {
            self.go_to(*previous);
        }
    }

    pub fn restart(&mut self) {
        *self = Wizard {
            glance: self.glance,
            ..Wizard::default()
        };
    }

    /// Give the answers that lead to a row of the "At a glance" table and
    /// show where they lead. Nothing changes if the data do not allow the
    /// row.
    pub fn follow(&mut self, row: &Row, facts: &Facts) -> bool {
        let Ok(comparison) = row.comparison(facts) else {
            return false;
        };
        let mut wizard = Wizard::default();
        let answers = [
            Some(Choice::Comparison(comparison)),
            Some(Choice::Question(row.question)),
            row.design.map(Choice::Design),
            row.data.map(Choice::Data),
        ];
        for answer in answers.into_iter().flatten() {
            if !wizard.choose(answer, facts) {
                return false;
            }
        }
        if wizard.step() != Step::Result {
            return false;
        }
        *self = wizard;
        true
    }

    /// Where the answers lead, once every question of the path is
    /// answered.
    pub fn recommendation(&self, facts: &Facts) -> Option<Recommendation> {
        if self.step() != Step::Result {
            return None;
        }
        let (comparison, question) = (self.comparison?, self.question?);
        Some(match question {
            Question::Differ => self.differing_features(comparison, facts)?,
            Question::Follow => self.designed(follow(facts), comparison, facts),
            Question::Together => together(comparison),
            Question::Communities => self.designed(communities(comparison), comparison, facts),
            Question::Diversity => self.designed(diversity(comparison, facts), comparison, facts),
            Question::MadeOf => made_of(comparison, facts),
            Question::Depth => depth(comparison, facts),
        })
    }

    /// A recommendation for communities, diversity or a variable, fitted to
    /// the design answered: paired or matched groups, or an analysis
    /// adjusted for other fields. The community tests follow the design of
    /// the analysis, which the recommendation therefore sets.
    fn designed(
        &self,
        mut recommendation: Recommendation,
        comparison: Comparison,
        facts: &Facts,
    ) -> Recommendation {
        let (Some(design), Some(question)) = (self.design, self.question) else {
            return recommendation;
        };
        if !self.asks_about_design() {
            return recommendation;
        }
        let two = comparison == Comparison::TwoGroups;
        let r = &mut recommendation;
        r.change.sets_design = true;
        match (design, question) {
            (Design::Independent, _) => {}
            (Design::Matched, _) => {
                let field = self.subject_field.clone().unwrap_or_default();
                r.settings.push(("Samples paired by", field.clone()));
                r.change.subject_field = Some(field);
                if two {
                    r.change.two_groups = facts.two_groups.clone();
                }
                if question == Question::Communities {
                    r.heading = "PCoA plot with PERMANOVA, permuted within subjects".to_string();
                    r.why.push_str(
                        " The samples are paired: every subject has a sample in each group, \
                         so the groups are permuted only within subjects, which asks whether \
                         each subject's samples differ between the groups rather than whether \
                         the subjects do.",
                    );
                    r.report = Some(
                        "Report the distance, the PERMANOVA pseudo-F and p-value with the number \
                         of permutations, that the permutations were restricted within subjects, and the PERMDISP \
                         p-value.",
                    );
                } else {
                    let test = DiversityTest::Rank.paired_name(if two { 2 } else { 3 });
                    r.heading = format!("Alpha diversity plot with a {test}");
                    r.settings.retain(|(name, _)| *name != "Diversity test");
                    r.settings.push(("Diversity test", test.to_string()));
                    r.why = format!(
                        "Each sample is summarised by one diversity value, and the {test} \
                         compares it within subjects: whether a subject's diversity differs \
                         between the groups. It is the diversity test of the Community statistics section \
                         of the Statistics panel for paired samples, which this sets. The \
                         measure is chosen in the Plot panel."
                    );
                    r.report = Some(
                        "Report the diversity measure, whether the samples were rarefied and to \
                         what depth, the number of subjects, the median of each group, and the \
                         p-value of the paired test.",
                    );
                }
                r.why.push_str(
                    " The test of the features takes its paired form too, and samples without \
                     a partner in every group are left out.",
                );
            }
            (Design::Adjusted, _) => {
                let fields = self.adjusted_for(comparison, facts);
                r.settings.push(("Adjust for", self.covariates_text()));
                r.change.adjust_for = Some(fields);
                match question {
                    Question::Communities => {
                        r.caution = Some(ADJUSTED_COMMUNITIES_CAUTION);
                        r.heading = self.heading("Multi-factor PERMANOVA", true);
                        r.why.push_str(
                            " Since the groups differ in another variable, a multi-factor \
                             PERMANOVA also tests the groups given that variable, and the \
                             variable given the groups: how much of the variation each \
                             accounts for beyond the other. It is listed in the Community statistics \
                             section and table and above the plot; PERMANOVA, ANOSIM and \
                             PERMDISP of the groups alone are still shown, unadjusted.",
                        );
                        r.report = Some(
                            "Report the distance, and for the groups given the other fields the \
                             pseudo-F, R\u{b2} and p-value of the multi-factor PERMANOVA, with \
                             the number of permutations.",
                        );
                    }
                    Question::Diversity => {
                        let test = if two {
                            self.adjusted_name(facts, |s| {
                                GroupTest::MannWhitney.adjusted_method_for(s)
                            })
                        } else {
                            self.adjusted_name(facts, |s| {
                                MultiGroupTest::KruskalWallis.adjusted_method_for(s)
                            })
                        };
                        r.heading =
                            self.heading(&format!("Alpha diversity plot with a {test}"), true);
                        r.settings.retain(|(name, _)| *name != "Diversity test");
                        r.settings.push(("Diversity test", test.clone()));
                        r.why = format!(
                            "Each sample is summarised by one diversity value, and the rank test \
                             of the Community statistics section, adjusted for the other variable ({test}), \
                             asks whether the groups differ in it among samples alike in that \
                             variable. The measure is chosen in the Plot panel."
                        );
                        r.report = Some(
                            "Report the diversity measure, whether the samples were rarefied and \
                             to what depth, the adjusted rank test and the fields it was adjusted \
                             for, and its p-value.",
                        );
                        r.caution = Some(ADJUSTED_DIVERSITY_CAUTION);
                    }
                    _ => {
                        // A feature that follows a variable, given others.
                        r.caution = Some(ADJUSTED_FOLLOW_CAUTION);
                        r.heading =
                            self.heading(stamp_core::stats::adjusted::PARTIAL_CORRELATION, true);
                        r.settings.retain(|(name, _)| *name != "Correlation");
                        r.settings.insert(
                            1,
                            (
                                "Correlation",
                                stamp_core::stats::adjusted::PARTIAL_CORRELATION.to_string(),
                            ),
                        );
                        r.why = "The partial correlation asks whether a feature follows the \
                                 measurement among samples alike in the other variables: the \
                                 feature and the measurement are each regressed on those \
                                 variables (a linear model), and the residuals are correlated \
                                 (Pearson's r). Spearman's rank correlation has no adjusted \
                                 form."
                            .to_string();
                        r.alternatives = Vec::new();
                        r.report = Some(
                            "For each feature, report the partial correlation, the fields \
                             adjusted for, the number of samples, and the corrected p-value \
                             (q-value).",
                        );
                        r.change.method = Some(CorrelationMethod::Pearson);
                    }
                }
            }
        }
        recommendation
    }

    fn differing_features(&self, comparison: Comparison, facts: &Facts) -> Option<Recommendation> {
        const FDR: &str = "Benjamini-Hochberg FDR";
        const REPORT: &str = "For each feature, report the difference in mean proportion with \
                              its confidence interval, and the corrected p-value (q-value). Name \
                              the test and the correction.";
        let correction = Some(Correction::BenjaminiHochberg);
        if comparison == Comparison::TwoSamples {
            let (first, second) = facts.two_samples.clone()?;
            return Some(Recommendation {
                heading: SampleTest::GTestFisher.name().to_string(),
                mode: Mode::TwoSamples,
                settings: vec![
                    ("Samples", format!("{first} and {second}")),
                    (
                        "Statistical test",
                        SampleTest::GTestFisher.name().to_string(),
                    ),
                    ("Multiple test correction", FDR.to_string()),
                ],
                why: "With one sample of each condition, the evidence is the number of sequences \
                      assigned to each feature. This test compares each feature's proportion in \
                      the two samples, allowing for how many sequences were read, and switches \
                      to Fisher's exact test for features with few sequences, where the faster \
                      approximation is unreliable. Testing hundreds of features finds some \
                      differences by chance, so the p-values are corrected to keep false \
                      discoveries to about 5% of the features reported."
                    .to_string(),
                plots: vec![
                    (
                        PlotKind::ExtendedErrorBar,
                        "features that differ, with effect sizes and confidence intervals",
                    ),
                    (
                        PlotKind::Scatter,
                        "every feature in one sample against the other",
                    ),
                    (
                        PlotKind::Volcano,
                        "effect size against significance, for all features",
                    ),
                    (
                        PlotKind::PValueHistogram,
                        "whether there are more small p-values than expected by chance",
                    ),
                ],
                alternatives: vec![
                    "Fisher's exact test for every feature: exact throughout, and slower.",
                ],
                report: Some(
                    "For each feature, report the difference in proportions with its confidence \
                     interval, and the corrected p-value (q-value). Name the test and the \
                     correction.",
                ),
                caution: Some(
                    "Without replicates, a significant feature shows that these two samples \
                     differ, not that the conditions they came from do.",
                ),
                change: Change {
                    sample_test: Some(SampleTest::GTestFisher),
                    correction,
                    ..Change::default()
                },
            });
        }
        let (design, data) = (self.design?, self.data?);
        let clr = data == Data::Dominated;
        let transform = Some(if clr {
            Transform::CentredLogRatio
        } else {
            Transform::None
        });
        let clr_note = " The centred log-ratio transform is applied before the test, so that a \
            change in a dominant feature does not appear as a change in all the others; the \
            sizes of the differences are still shown as proportions.";
        if comparison == Comparison::TwoGroups {
            let (first, second) = facts.two_groups.clone()?;
            let test = match (design, data) {
                (Design::Independent, Data::Typical | Data::Dominated) => GroupTest::Welch,
                (Design::Independent, Data::SmallOrExtreme) => GroupTest::MannWhitney,
                (Design::Independent, Data::MostlyAbsent) => GroupTest::White,
                (Design::Independent, Data::Presence) => GroupTest::FisherPresence,
                (Design::Matched, Data::Typical | Data::Dominated) => GroupTest::PairedT,
                (Design::Matched, Data::SmallOrExtreme) => GroupTest::WilcoxonSignedRank,
                (Design::Matched, Data::Presence) => GroupTest::McNemar,
                (Design::Matched, Data::MostlyAbsent) => return None,
                (Design::Adjusted, Data::Typical | Data::Dominated) => GroupTest::TTest,
                (Design::Adjusted, Data::SmallOrExtreme) => GroupTest::MannWhitney,
                (Design::Adjusted, Data::MostlyAbsent | Data::Presence) => {
                    GroupTest::FisherPresence
                }
            };
            let adjusted = design == Design::Adjusted;
            let test_name = if adjusted {
                self.adjusted_name(facts, |s| test.adjusted_method_for(s))
            } else {
                test.name().to_string()
            };
            let mut why = match test {
                GroupTest::TTest if adjusted => {
                    "A linear model compares the mean abundance of each feature in the two \
                     groups while taking the other variable into account: the difference it \
                     reports is the difference that remains between samples of the same age, \
                     site or treatment. Without other variables it is the t-test. Its \
                     confidence interval is that of the adjusted difference."
                }
                GroupTest::MannWhitney if adjusted => {
                    "A rank-based test adjusted for the other variable asks whether the samples \
                     of one group tend to rank higher, so that an extreme sample has no more \
                     influence than any other. For one categorical field (site, sex) it is the \
                     stratified Wilcoxon test, which compares the groups within each category; \
                     for a numeric field, or several, it is ordinal regression. The difference \
                     shown is the adjusted difference in mean proportions from a linear model."
                }
                GroupTest::FisherPresence if adjusted => {
                    "Logistic regression asks, for each feature, whether the probability of \
                     detecting it in a sample differs between the groups once the other variable \
                     is taken into account, and ignores how abundant the feature is where it is \
                     found. It reports the adjusted odds ratio: how many times greater the odds \
                     of detecting the feature are in the first group. Firth's correction keeps \
                     the odds ratio finite for a feature found in every sample of a group."
                }
                GroupTest::Welch => {
                    "Welch's t-test compares the mean abundance of each feature in the two \
                     groups, allowing each group its own variance. It is reliable when the \
                     groups differ in size or variability, and with about ten or more samples in \
                     each group it does not require normally distributed data."
                }
                GroupTest::MannWhitney => {
                    "The Mann-Whitney U test ranks all the samples and asks whether those of one \
                     group tend to rank higher. Because it uses the order of the values and not \
                     the values themselves, an extreme sample has no more influence than any \
                     other. With very small groups it cannot reach small p-values: with three \
                     samples in each group the smallest is 0.1."
                }
                GroupTest::White => {
                    "White's non-parametric t-test obtains its p-values by permuting the samples \
                     between the groups, so it assumes nothing about the shape of the data, and \
                     tests sparse features with Fisher's exact test on the pooled counts of each \
                     group. It is slower than the other tests."
                }
                GroupTest::FisherPresence => {
                    "Fisher's exact test of presence counts, in each group, the samples that \
                     have the feature at all, and asks whether the two proportions differ. It is \
                     exact for any number of samples and ignores how abundant the feature is \
                     where it is found."
                }
                GroupTest::PairedT => {
                    "The paired t-test looks at the change within each subject and asks \
                     whether the changes average to zero. Comparing each subject only with \
                     itself removes the differences between subjects, so a small but \
                     consistent change can be found."
                }
                GroupTest::WilcoxonSignedRank => {
                    "The Wilcoxon signed-rank test looks at the change within each subject and \
                     asks whether the changes tend to go one way, using their order and not \
                     their size, so that a subject with a very large change has no more \
                     influence than any other."
                }
                _ => {
                    "McNemar's test looks at the subjects in which the feature is present in \
                     only one of their two samples, and asks whether that is more often the \
                     sample of one group. Subjects with the feature in both samples, or in \
                     neither, say nothing about a change."
                }
            }
            .to_string();
            if clr {
                why.push_str(clr_note);
            }
            let mut settings = vec![
                ("Groups", format!("{first} and {second}")),
                ("Statistical test", test_name.clone()),
            ];
            if design == Design::Matched {
                settings.push((
                    "Samples paired by",
                    self.subject_field.clone().unwrap_or_default(),
                ));
            }
            if adjusted {
                settings.push(("Adjust for", self.covariates_text()));
            }
            if clr {
                settings.push(("Transform", Transform::CentredLogRatio.name().to_string()));
            }
            settings.push(("Multiple test correction", FDR.to_string()));
            let mut plots = vec![
                (
                    PlotKind::ExtendedErrorBar,
                    "features that differ, with effect sizes and confidence intervals",
                ),
                (
                    PlotKind::Volcano,
                    "effect size against significance, for all features",
                ),
                (
                    PlotKind::Box,
                    if design == Design::Matched {
                        "one feature in every sample, with each subject's pair joined"
                    } else {
                        "one feature in every sample: check that a result does not rest on a few"
                    },
                ),
                (
                    PlotKind::PValueHistogram,
                    "whether there are more small p-values than expected by chance",
                ),
            ];
            if test.is_presence() {
                plots.insert(
                    0,
                    (
                        PlotKind::PrevalenceAbundance,
                        "the proportion of each group's samples that have each feature",
                    ),
                );
            }
            if clr && design == Design::Independent {
                plots.push((
                    PlotKind::Ancom,
                    "a second method based on log-ratios, as confirmation",
                ));
            }
            let alternatives = match test {
                _ if adjusted => match test {
                    GroupTest::TTest => vec![
                        "A rank-based test (stratified Wilcoxon test or ordinal regression) \
                         adjusted for the same fields, if a result seems to rest on one or two \
                         samples.",
                    ],
                    GroupTest::MannWhitney => vec![
                        "Linear model adjusted for the same fields, with about ten or more \
                         samples in each group.",
                    ],
                    _ => vec![
                        "A rank-based test adjusted for the same fields, to compare abundance \
                         instead of presence.",
                    ],
                },
                GroupTest::Welch => vec![
                    "Mann-Whitney U test, if a result seems to rest on one or two samples.",
                    "White's non-parametric t-test, for features absent from most samples.",
                ],
                GroupTest::MannWhitney => vec![
                    "White's non-parametric t-test, also free of assumptions about shape.",
                    "Welch's t-test alongside: a finding both tests agree on is robust.",
                ],
                GroupTest::White => vec![
                    "Fisher's exact test (presence/absence), to ask in how many samples a \
                     feature is found.",
                ],
                GroupTest::FisherPresence => {
                    vec!["Mann-Whitney U test, to compare abundance instead of presence."]
                }
                GroupTest::PairedT => {
                    vec!["Wilcoxon signed-rank test, with few subjects or extreme changes."]
                }
                GroupTest::WilcoxonSignedRank => {
                    vec!["Paired t-test, with about ten or more subjects and no extreme changes."]
                }
                _ => vec!["Wilcoxon signed-rank test, to compare abundance instead of presence."],
            };
            return Some(Recommendation {
                heading: self.heading(&test_name, adjusted),
                mode: Mode::TwoGroups,
                settings,
                why,
                plots,
                alternatives,
                report: Some(match (test.is_presence(), adjusted) {
                    (true, true) => {
                        "For each feature, report the adjusted odds ratio with its confidence \
                         interval, and the corrected p-value (q-value). Name the test, the \
                         fields it was adjusted for and the correction."
                    }
                    (true, false) => {
                        "For each feature, report the number of samples of each group that have \
                         it, and the corrected p-value (q-value). Name the test and the \
                         correction."
                    }
                    (false, true) => {
                        "For each feature, report the adjusted difference in mean proportion \
                         with its confidence interval, and the corrected p-value (q-value). Name \
                         the test, the fields it was adjusted for and the correction."
                    }
                    (false, false) => REPORT,
                }),
                caution: adjusted.then_some(ADJUSTED_CAUTION),
                change: Change {
                    group_test: Some(test),
                    transform,
                    correction,
                    subject_field: (design == Design::Matched)
                        .then(|| self.subject_field.clone())
                        .flatten(),
                    two_groups: Some((first, second)),
                    show_pairs: design == Design::Matched,
                    adjust_for: Some(if adjusted {
                        self.adjusted_for(comparison, facts)
                    } else {
                        Vec::new()
                    }),
                    ..Change::default()
                },
            });
        }
        // Multiple groups.
        let sizes: Vec<usize> = facts.groups.iter().map(|(_, size)| *size).collect();
        let uneven = match (sizes.iter().min(), sizes.iter().max()) {
            (Some(&least), Some(&most)) => most >= 2 * least,
            _ => false,
        };
        // The Brown-Forsythe test of every feature, on the values the test
        // will see.
        let spread = if clr { facts.spread_clr } else { facts.spread }.filter(|s| s.tested > 0);
        let unequal_spread = spread.is_some_and(|s| s.is_unequal());
        let adjusted = design == Design::Adjusted;
        let (test, post_hoc) = match (design, data) {
            (Design::Matched, Data::Presence | Data::MostlyAbsent) => return None,
            // Welch's ANOVA has no adjusted form.
            (Design::Adjusted, Data::Typical | Data::Dominated) => {
                (MultiGroupTest::Anova, PostHocTest::TukeyKramer)
            }
            (Design::Adjusted, Data::SmallOrExtreme) => {
                (MultiGroupTest::KruskalWallis, PostHocTest::Dunn)
            }
            (Design::Adjusted, Data::Presence | Data::MostlyAbsent) => {
                (MultiGroupTest::ChiSquarePresence, PostHocTest::Dunn)
            }
            (Design::Matched, _) => (MultiGroupTest::Friedman, PostHocTest::WilcoxonHolm),
            (_, Data::MostlyAbsent) => return None,
            (_, Data::SmallOrExtreme) => (MultiGroupTest::KruskalWallis, PostHocTest::Dunn),
            (_, Data::Presence) => (MultiGroupTest::ChiSquarePresence, PostHocTest::Dunn),
            (_, Data::Typical | Data::Dominated) if uneven || unequal_spread => {
                (MultiGroupTest::WelchAnova, PostHocTest::GamesHowell)
            }
            _ => (MultiGroupTest::Anova, PostHocTest::TukeyKramer),
        };
        let mut why = match test {
            MultiGroupTest::Anova if adjusted => {
                "A linear model asks, for each feature, whether the group means differ once the \
                 other variable is taken into account; without other variables it is analysis of \
                 variance (ANOVA). Its effect size is partial eta-squared: the proportion of the \
                 variation left by the other variable that the groups explain."
            }
            MultiGroupTest::KruskalWallis if adjusted => {
                "A rank-based test adjusted for the other variable asks whether some groups tend \
                 to rank higher, so that an extreme sample has no more influence than any other. \
                 For one categorical field (site, sex) it is the stratified Kruskal-Wallis test, \
                 which compares the groups within each category; for a numeric field, or \
                 several, it is ordinal regression."
            }
            MultiGroupTest::ChiSquarePresence if adjusted => {
                "Logistic regression asks, for each feature, whether the probability of \
                 detecting it in a sample differs between the groups once the other variable is \
                 taken into account, and ignores how abundant the feature is where it is found."
            }
            MultiGroupTest::Anova => {
                "Analysis of variance (ANOVA) asks, for each feature, whether the group means \
                 differ by more than the variation within the groups would explain. A \
                 significant result says that some groups differ, not which: the post-hoc test \
                 then compares every pair of groups for the selected feature."
            }
            MultiGroupTest::WelchAnova => {
                "Welch's analysis of variance asks, for each feature, whether the group means \
                 differ, weighing each group by how closely its samples agree, so that the \
                 groups need not have equal variance. A significant result says that some groups \
                 differ, not which: the Games-Howell post-hoc test, which also allows each group \
                 its own variance, then compares every pair of groups for the selected feature."
            }
            MultiGroupTest::KruskalWallis => {
                "The Kruskal-Wallis H test ranks all the samples and asks whether some groups tend \
                 to rank higher, so that an extreme sample has no more influence than any other. \
                 A significant result says that some groups differ, not which: Dunn's test then \
                 compares every pair of groups for the selected feature."
            }
            MultiGroupTest::Friedman => {
                "The Friedman test ranks each subject's samples across the groups and asks \
                 whether some groups tend to rank higher. Comparing each subject only with \
                 itself removes the differences between subjects. A significant result says that \
                 some groups differ, not which: the Wilcoxon signed-rank test, with Holm's \
                 correction, then compares every pair of groups for the selected feature. STAMP \
                 has no matched test on means for three or more groups, so this is recommended \
                 for any number of subjects."
            }
            MultiGroupTest::ChiSquarePresence => {
                "The chi-square test of presence counts, in each group, the samples that have \
                 the feature at all, and asks whether the proportions are the same in every \
                 group. It ignores how abundant the feature is where it is found. STAMP has no \
                 post-hoc test of presence: the post-hoc plot compares abundance, by Dunn's \
                 test."
            }
        }
        .to_string();
        // Why Welch's ANOVA, or why plain ANOVA is enough: said, not
        // decided silently.
        let spread_text = spread.map(|s| s.describe()).unwrap_or_default();
        match test {
            _ if adjusted => {}
            MultiGroupTest::WelchAnova => {
                why.push(' ');
                why.push_str(&match (uneven, unequal_spread) {
                    (true, true) => format!(
                        "The groups differ at least twofold in size, and the variance of many \
                         features differs between them. {spread_text} So Welch's ANOVA and \
                         Games-Howell are chosen over ANOVA and Tukey-Kramer, which assume equal \
                         variance."
                    ),
                    (true, false) => "The groups differ at least twofold in size, so Welch's \
                                      ANOVA and Games-Howell are chosen over ANOVA and \
                                      Tukey-Kramer: with groups of different sizes, unequal \
                                      variance affects those tests most."
                        .to_string(),
                    _ => format!(
                        "{spread_text} That is clearly more than chance, so Welch's ANOVA and \
                         Games-Howell are chosen over ANOVA and Tukey-Kramer, which assume equal \
                         variance."
                    ),
                });
            }
            MultiGroupTest::Anova if !spread_text.is_empty() => {
                why.push(' ');
                why.push_str(&spread_text);
                why.push_str(
                    " That is close to chance, so ANOVA's assumption of equal variance holds \
                     well enough.",
                );
            }
            _ => {}
        }
        if clr {
            why.push_str(clr_note);
        }
        let test_name = if adjusted {
            self.adjusted_name(facts, |s| test.adjusted_method_for(s))
        } else {
            test.name().to_string()
        };
        let mut settings = vec![
            (
                "Groups",
                facts
                    .groups
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            ("Statistical test", test_name.clone()),
        ];
        if design == Design::Matched {
            settings.push((
                "Samples paired by",
                self.subject_field.clone().unwrap_or_default(),
            ));
        }
        if adjusted {
            settings.push(("Adjust for", self.covariates_text()));
        }
        if clr {
            settings.push(("Transform", Transform::CentredLogRatio.name().to_string()));
        }
        settings.push(("Post-hoc test", post_hoc.name().to_string()));
        settings.push(("Multiple test correction", FDR.to_string()));
        let mut plots = vec![
            (
                PlotKind::PostHoc,
                "which pairs of groups differ for the selected feature",
            ),
            (PlotKind::Box, "one feature in every sample, by group"),
            (
                PlotKind::Heatmap,
                "the features that differ, across all samples",
            ),
            (
                PlotKind::PValueHistogram,
                "whether there are more small p-values than expected by chance",
            ),
        ];
        if test.is_presence() {
            plots.insert(
                0,
                (
                    PlotKind::PrevalenceAbundance,
                    "the proportion of each group's samples that have each feature",
                ),
            );
        }
        if clr && design == Design::Independent {
            plots.push((
                PlotKind::Ancom,
                "a second method based on log-ratios, as confirmation",
            ));
        }
        Some(Recommendation {
            heading: format!(
                "{} with {}",
                self.heading(&test_name, adjusted),
                post_hoc.name()
            ),
            mode: Mode::MultipleGroups,
            settings,
            why,
            plots,
            alternatives: match test {
                MultiGroupTest::Anova if adjusted => vec![
                    "A rank-based test (stratified Kruskal-Wallis test or ordinal \
                     regression) adjusted for the same fields, if a result seems to rest on \
                     one or two samples.",
                ],
                MultiGroupTest::KruskalWallis if adjusted => vec![
                    "Linear model adjusted for the same fields, with about ten or more \
                     samples in each group.",
                ],
                MultiGroupTest::ChiSquarePresence if adjusted => vec![
                    "A rank-based test adjusted for the same fields, to compare abundance \
                     instead of presence.",
                ],
                MultiGroupTest::Anova => vec![
                    "Kruskal-Wallis H test with Dunn's test, if a result seems to rest on one \
                     or two samples.",
                    "Welch's ANOVA with Games-Howell, if the groups differ in size or variance.",
                ],
                MultiGroupTest::WelchAnova => vec![
                    "Kruskal-Wallis H test with Dunn's test, if a result seems to rest on one \
                     or two samples.",
                    "ANOVA with Tukey-Kramer, if the groups are of similar size and variance: it \
                     is then slightly more powerful.",
                ],
                MultiGroupTest::KruskalWallis => {
                    vec!["ANOVA with Tukey-Kramer, with about ten or more samples in each group."]
                }
                MultiGroupTest::Friedman => {
                    vec!["Kruskal-Wallis H test, if the subjects cannot be matched after all."]
                }
                MultiGroupTest::ChiSquarePresence => {
                    vec!["Kruskal-Wallis H test, to compare abundance instead of presence."]
                }
            },
            report: Some(match (test.is_presence(), adjusted) {
                (true, true) => {
                    "For each feature, report the number of samples of each group that have it, \
                     and the corrected p-value (q-value) of the adjusted test. Name the test, the \
                     fields it was adjusted for and the correction."
                }
                (true, false) => {
                    "For each feature, report the number of samples of each group that have it, \
                     and the corrected p-value (q-value). Name the test and the correction."
                }
                (false, true) => {
                    "For each feature, report the mean proportion in each group, the corrected \
                     p-value (q-value) of the adjusted main test, and the post-hoc p-values of \
                     the pairs discussed, which are not adjusted. Name both tests, the fields \
                     the main test was adjusted for and the correction."
                }
                (false, false) => {
                    "For each feature, report the mean proportion in each group, the corrected \
                     p-value (q-value) of the main test, and the post-hoc p-values of the pairs \
                     discussed. Name both tests and the correction."
                }
            }),
            caution: adjusted.then_some(
                "The adjustment applies to the main test. The post-hoc test compares each \
                 pair of groups without it, as do the box plots.",
            ),
            change: Change {
                multi_test: Some((test, post_hoc)),
                transform,
                correction,
                subject_field: (design == Design::Matched)
                    .then(|| self.subject_field.clone())
                    .flatten(),
                adjust_for: Some(if adjusted {
                    self.adjusted_for(comparison, facts)
                } else {
                    Vec::new()
                }),
                ..Change::default()
            },
        })
    }
}

/// What a test of the "At a glance" table is for: the headings its rows
/// are listed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Goal {
    TwoSamples,
    TwoGroups,
    MultipleGroups,
    Presence,
    Relationships,
    Communities,
}

impl Goal {
    pub const ALL: [Goal; 6] = [
        Goal::TwoSamples,
        Goal::TwoGroups,
        Goal::MultipleGroups,
        Goal::Presence,
        Goal::Relationships,
        Goal::Communities,
    ];

    pub fn heading(self) -> &'static str {
        match self {
            Goal::TwoSamples => "Compare two samples",
            Goal::TwoGroups => "Compare two groups",
            Goal::MultipleGroups => "Compare three or more groups",
            Goal::Presence => "Compare presence or absence",
            Goal::Relationships => "Find relationships",
            Goal::Communities => "Compare whole communities",
        }
    }
}

/// A row of the "At a glance" table: a test, what it is for, and the
/// answers to the wizard's questions that lead to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub goal: Goal,
    pub test: &'static str,
    /// The comparisons the test is made for; the first the loaded data
    /// allow is used.
    pub comparisons: &'static [Comparison],
    pub question: Question,
    pub design: Option<Design>,
    pub data: Option<Data>,
    pub when: &'static str,
    pub does: &'static str,
    pub assumes: &'static str,
}

impl Row {
    /// The comparison with which the loaded data allow the test, or why
    /// they do not.
    pub fn comparison(&self, facts: &Facts) -> Result<Comparison, String> {
        let mut first = None;
        for comparison in self.comparisons {
            let mut checks = vec![
                facts.comparison(*comparison),
                facts.question(*comparison, self.question),
            ];
            if let Some(design) = self.design {
                checks.push(facts.design(*comparison, design));
                if let Some(data) = self.data {
                    checks.push(facts.data(*comparison, design, data));
                }
            }
            let reason = checks.into_iter().find_map(|check| match check {
                Availability::Yes => None,
                Availability::No(reason) => Some(reason),
            });
            match reason {
                None => return Ok(*comparison),
                Some(reason) => first = first.or(Some(reason)),
            }
        }
        Err(first.unwrap_or_default())
    }

    /// The drawing that stands for the test. No two tests of the table
    /// have the same: a test of groups is drawn from its number of groups,
    /// its design and its kind of data together, and an adjusted test of
    /// another kind is its unadjusted drawing with some samples marked.
    pub fn picture(&self) -> Picture {
        let adjusted = self.design == Some(Design::Adjusted);
        match (self.question, self.data, self.design) {
            (Question::Differ, Some(data @ (Data::MostlyAbsent | Data::Dominated)), _) => {
                Picture::Choice(Choice::Data(data))
            }
            (Question::Differ, Some(data), Some(design)) => Picture::Groups {
                columns: if self.comparisons[0] == Comparison::MultipleGroups {
                    4
                } else {
                    2
                },
                design,
                data,
            },
            (Question::Differ, _, _) => Picture::Choice(Choice::Comparison(self.comparisons[0])),
            (Question::Communities, _, _) if self.comparisons[0] == Comparison::Variable => {
                Picture::Distances
            }
            (question, _, _) => Picture::Question { question, adjusted },
        }
    }
}

/// A drawing beside a test of the "At a glance" table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Picture {
    /// The drawing of one of the wizard's choices.
    Choice(Choice),
    /// Groups of samples as columns of dots: two or four of them; apart,
    /// joined subject by subject (matched) or with some samples marked
    /// (another variable differs); and the kind of data.
    Groups {
        columns: usize,
        design: Design,
        data: Data,
    },
    /// The drawing of a question, with some samples marked if the test
    /// adjusts for another variable.
    Question { question: Question, adjusted: bool },
    /// Pairs of samples: how much they differ in a variable against how
    /// much they differ in composition (the Mantel test).
    Distances,
}

/// The tests of the "At a glance" table, in the order they are listed.
pub const GLANCE: [Row; 26] = {
    use Comparison::{MultipleGroups, TwoGroups, TwoSamples, Variable};
    const fn differ(
        goal: Goal,
        test: &'static str,
        comparison: &'static [Comparison],
        design: Design,
        data: Data,
        [when, does, assumes]: [&'static str; 3],
    ) -> Row {
        Row {
            goal,
            test,
            comparisons: comparison,
            question: Question::Differ,
            design: Some(design),
            data: Some(data),
            when,
            does,
            assumes,
        }
    }
    const fn other(
        goal: Goal,
        test: &'static str,
        comparisons: &'static [Comparison],
        question: Question,
        [when, does, assumes]: [&'static str; 3],
    ) -> Row {
        Row {
            goal,
            test,
            comparisons,
            question,
            design: None,
            data: None,
            when,
            does,
            assumes,
        }
    }
    /// A row for a question that asks about the design but not the data.
    const fn designed(
        goal: Goal,
        test: &'static str,
        comparisons: &'static [Comparison],
        question: Question,
        design: Design,
        [when, does, assumes]: [&'static str; 3],
    ) -> Row {
        Row {
            goal,
            test,
            comparisons,
            question,
            design: Some(design),
            data: None,
            when,
            does,
            assumes,
        }
    }
    [
        other(
            Goal::TwoSamples,
            "G-test (w/ Yates') + Fisher's",
            &[TwoSamples],
            Question::Differ,
            [
                "You want to know which features differ in proportion between two single \
                 samples.",
                "Asks whether each feature makes up a different share of the sequences of \
                 the two samples.",
                "One sample of each condition, without replicates. Counts of sequences. A \
                 difference is between these two samples, not between the conditions they \
                 came from.",
            ],
        ),
        differ(
            Goal::TwoGroups,
            "Welch's t-test",
            &[TwoGroups],
            Design::Independent,
            Data::Typical,
            [
                "You want to know which features differ in mean abundance between two \
                 groups.",
                "Asks whether the two group means of each feature differ by more than the \
                 variation within the groups explains.",
                "Different subjects in each group. Roughly bell-shaped data, or about ten \
                 or more samples in each group. The groups may differ in size and spread.",
            ],
        ),
        differ(
            Goal::TwoGroups,
            "Mann-Whitney U test",
            &[TwoGroups],
            Design::Independent,
            Data::SmallOrExtreme,
            [
                "You want to know which features tend to be higher in one of two groups.",
                "Asks whether the samples of one group tend to rank higher than those of \
                 the other.",
                "Different subjects in each group. Suited to small groups, or a few samples \
                 with extreme values. Nothing about the shape of the data. Four or more \
                 samples in each group are needed to reach p < 0.05.",
            ],
        ),
        differ(
            Goal::TwoGroups,
            "White's non-parametric t-test",
            &[TwoGroups],
            Design::Independent,
            Data::MostlyAbsent,
            [
                "You want to know which features differ in mean between two groups.",
                "Asks whether the group means differ by more than shuffling the samples \
                 between the groups would give; sparse features are tested with Fisher's \
                 exact test instead.",
                "Different subjects in each group. Suited to features that are absent from \
                 most samples. Nothing about the shape of the data. Its smallest p-value is \
                 one over the number of replicates, which may not survive correction over \
                 many features. Slower than the other tests.",
            ],
        ),
        differ(
            Goal::TwoGroups,
            "Welch's t-test on centred log-ratios",
            &[TwoGroups],
            Design::Independent,
            Data::Dominated,
            [
                "You want to know which features differ between two groups relative to the \
                 rest of the community.",
                "Asks whether each feature differs between the groups relative to the other \
                 features of its sample, so that a change in a dominant feature does not \
                 appear as a change in all the rest.",
                "Different subjects in each group. Suited to samples in which one or a few \
                 features make up most of the sequences. Roughly bell-shaped log-ratios, or \
                 about ten or more samples in each group. Zeros are replaced by a small \
                 value first, so features absent from many samples are unreliable.",
            ],
        ),
        differ(
            Goal::TwoGroups,
            "Linear model",
            &[TwoGroups],
            Design::Adjusted,
            Data::Typical,
            [
                "You want to know which features differ between two groups that also differ \
                 in another variable (age, sex, site).",
                "Asks whether the mean of each feature differs between the two groups among \
                 samples alike in the other variable.",
                "Different subjects in each group. Another metadata field to adjust for \
                 (age, sex, site), whose effect is the same in every group. Roughly bell- \
                 shaped scatter about the model, or many samples.",
            ],
        ),
        differ(
            Goal::TwoGroups,
            "Stratified Wilcoxon test or ordinal regression",
            &[TwoGroups],
            Design::Adjusted,
            Data::SmallOrExtreme,
            [
                "You want to know which features tend to be higher in one group, in groups \
                 that also differ in another variable.",
                "Asks whether the samples of one group tend to rank higher among samples \
                 alike in the other variable: within its categories, or by ordinal \
                 regression for a number or several fields.",
                "Different subjects in each group. Another metadata field to adjust for \
                 (age, sex, site); the groups differ the same way at every value of it. \
                 Suited to few samples, or some with extreme values. Nothing about the \
                 shape of the data.",
            ],
        ),
        differ(
            Goal::TwoGroups,
            "Paired t-test",
            &[TwoGroups],
            Design::Matched,
            Data::Typical,
            [
                "You want to know which features changed, on average, within subjects \
                 sampled twice (before and after).",
                "Asks whether the changes within the subjects average to zero.",
                "The same subjects in both groups, named by a metadata field. Changes that \
                 are roughly bell-shaped, or about ten or more subjects.",
            ],
        ),
        differ(
            Goal::TwoGroups,
            "Wilcoxon signed-rank test",
            &[TwoGroups],
            Design::Matched,
            Data::SmallOrExtreme,
            [
                "You want to know which features tend to rise or fall within subjects \
                 sampled twice.",
                "Asks whether the changes within the subjects tend to go one way.",
                "The same subjects in both groups, named by a metadata field. Suited to few \
                 subjects, or extreme changes. Nothing about the shape of the changes. Six \
                 or more subjects whose two samples differ are needed to reach p < 0.05.",
            ],
        ),
        differ(
            Goal::MultipleGroups,
            "ANOVA",
            &[MultipleGroups],
            Design::Independent,
            Data::Typical,
            [
                "You want to know which features differ in mean abundance among three or \
                 more groups, and between which of them.",
                "Asks whether the group means differ by more than the variation within the \
                 groups explains. A post-hoc test then says which pairs differ. Welch's \
                 ANOVA with Games-Howell replaces ANOVA with Tukey-Kramer when the groups \
                 differ at least twofold in size, or the Brown-Forsythe test finds their \
                 spread unequal for many features.",
                "Different subjects in each group. Roughly bell-shaped data, or about ten \
                 or more samples in each group. ANOVA assumes equal spread; Welch's ANOVA \
                 allows each group its own.",
            ],
        ),
        differ(
            Goal::MultipleGroups,
            "Kruskal-Wallis H test",
            &[MultipleGroups],
            Design::Independent,
            Data::SmallOrExtreme,
            [
                "You want to know which features tend to be higher in some of three or more \
                 groups.",
                "Asks whether the samples of some groups tend to rank higher. Dunn's test \
                 then says which pairs of groups differ.",
                "Different subjects in each group. Suited to small groups, or a few samples \
                 with extreme values. Nothing about the shape of the data.",
            ],
        ),
        differ(
            Goal::MultipleGroups,
            "Linear model",
            &[MultipleGroups],
            Design::Adjusted,
            Data::Typical,
            [
                "You want to know which features differ among three or more groups that \
                 also differ in another variable (age, sex, site).",
                "Asks whether the mean of each feature differs between the groups among \
                 samples alike in the other variable.",
                "Different subjects in each group. Another metadata field to adjust for \
                 (age, sex, site), whose effect is the same in every group. Roughly bell- \
                 shaped scatter about the model, or many samples.",
            ],
        ),
        differ(
            Goal::MultipleGroups,
            "Stratified Kruskal-Wallis H test or ordinal regression",
            &[MultipleGroups],
            Design::Adjusted,
            Data::SmallOrExtreme,
            [
                "You want to know which features tend to be higher in some of three or more \
                 groups that also differ in another variable.",
                "Asks whether the samples of some groups tend to rank higher among samples \
                 alike in the other variable: within its categories, or by ordinal \
                 regression for a number or several fields. Dunn's test then says which \
                 pairs of groups differ, without the adjustment.",
                "Different subjects in each group. Another metadata field to adjust for \
                 (age, sex, site); the groups differ the same way at every value of it. \
                 Suited to few samples, or some with extreme values. Nothing about the \
                 shape of the data.",
            ],
        ),
        differ(
            Goal::MultipleGroups,
            "Friedman test",
            &[MultipleGroups],
            Design::Matched,
            Data::Typical,
            [
                "You want to know which features differ among three or more groups in which \
                 the same subjects were sampled.",
                "Asks whether some groups tend to rank higher when each subject's samples \
                 are ranked across the groups. The Wilcoxon signed-rank test then says \
                 which pairs of groups differ.",
                "The same subjects sampled once in every group, named by a metadata field. \
                 Nothing about the shape of the data. Subjects missing from a group are \
                 left out.",
            ],
        ),
        differ(
            Goal::Presence,
            "Fisher's exact test (presence/absence)",
            &[TwoGroups],
            Design::Independent,
            Data::Presence,
            [
                "You want to know which features are found in more samples of one group \
                 than of the other, whatever their abundance.",
                "Asks whether the feature is found in a different share of the samples of \
                 the two groups.",
                "Different subjects in each group. Samples sequenced to a similar depth, or \
                 rarefied: a deeper sample finds more features. Exact for any number of \
                 samples.",
            ],
        ),
        differ(
            Goal::Presence,
            "McNemar's test (presence/absence)",
            &[TwoGroups],
            Design::Matched,
            Data::Presence,
            [
                "You want to know which features appear or disappear within subjects \
                 sampled twice.",
                "Asks whether a feature appears within subjects more often than it \
                 disappears.",
                "The same subjects in both groups, named by a metadata field. Samples \
                 sequenced to a similar depth, or rarefied. Only the subjects in which the \
                 feature appears or disappears count.",
            ],
        ),
        differ(
            Goal::Presence,
            "Chi-square test (presence/absence)",
            &[MultipleGroups],
            Design::Independent,
            Data::Presence,
            [
                "You want to know which features are found in a different share of the \
                 samples of three or more groups.",
                "Asks whether the feature is found in the same share of the samples of \
                 every group.",
                "Different subjects in each group. Samples sequenced to a similar depth, or \
                 rarefied. About five or more samples expected with and without the feature \
                 in each group; features with fewer are noted.",
            ],
        ),
        differ(
            Goal::Presence,
            "Logistic regression (Firth)",
            &[TwoGroups],
            Design::Adjusted,
            Data::Presence,
            [
                "You want to know which features are found more often in one group, in \
                 groups that also differ in another variable.",
                "Asks whether the chance of finding the feature differs between the groups \
                 among samples alike in the other variable; gives an odds ratio.",
                "Different subjects in each group. Another metadata field to adjust for \
                 (age, sex, site). Samples sequenced to a similar depth, or rarefied.",
            ],
        ),
        differ(
            Goal::Presence,
            "Logistic regression (Firth)",
            &[MultipleGroups],
            Design::Adjusted,
            Data::Presence,
            [
                "You want to know which features are found more often in some of three or \
                 more groups that also differ in another variable.",
                "Asks whether the chance of finding the feature differs among the groups for \
                 samples alike in the other variable.",
                "Different subjects in each group. Another metadata field to adjust for \
                 (age, sex, site). Samples sequenced to a similar depth, or rarefied.",
            ],
        ),
        designed(
            Goal::Relationships,
            "Spearman rank correlation",
            &[Variable],
            Question::Follow,
            Design::Independent,
            [
                "You want to know which features rise or fall along a measured variable \
                 (pH, age, depth).",
                "Asks whether each feature rises or falls as the variable does.",
                "A numeric metadata field. A steady rise or fall, which need not be a \
                 straight line.",
            ],
        ),
        other(
            Goal::Relationships,
            "Co-occurrence heatmap",
            &[MultipleGroups, TwoGroups, Variable],
            Question::Together,
            [
                "You want to know which features are found together and which avoid each \
                 other.",
                "Asks whether each pair of the most abundant features rises and falls \
                 together across the samples.",
                "Many samples. Features can occur together because they prefer the same \
                 kind of sample, not because they interact.",
            ],
        ),
        designed(
            Goal::Relationships,
            "Partial correlation (Pearson)",
            &[Variable],
            Question::Follow,
            Design::Adjusted,
            [
                "You want to know which features follow a measured variable, in samples \
                 that also differ in other variables.",
                "Asks whether each feature follows the variable among samples alike in the \
                 others.",
                "A numeric metadata field, and another metadata field to adjust for. A \
                 straight-line relationship, without extreme values.",
            ],
        ),
        other(
            Goal::Communities,
            "Mantel test",
            &[Variable],
            Question::Communities,
            [
                "You want to know whether the whole community changes along a measured \
                 variable (pH, age, depth).",
                "Asks whether samples that differ more in the variable also differ more in \
                 composition. One of the community tests (the Community statistics section of the \
                 Statistics panel); the Mantel test plot shows it.",
                "A numeric metadata field. The p-value is found by shuffling the samples.",
            ],
        ),
        designed(
            Goal::Communities,
            "PERMANOVA",
            &[MultipleGroups, TwoGroups],
            Question::Communities,
            Design::Independent,
            [
                "You want to know whether the groups differ in overall composition, not \
                 feature by feature.",
                "Asks whether samples are more alike within the groups than between them. \
                 One of the community tests (the Community statistics section of the Statistics \
                 panel), with PERMDISP and ANOSIM; the ordination plot shows them.",
                "Groups that are similarly spread out, which PERMDISP checks. The p-value \
                 is found by shuffling the samples.",
            ],
        ),
        designed(
            Goal::Communities,
            "Multi-factor PERMANOVA",
            &[MultipleGroups, TwoGroups],
            Question::Communities,
            Design::Adjusted,
            [
                "You want to know whether groups differ in overall composition when they \
                 also differ in another variable (age, site, batch).",
                "Asks whether the groups differ in overall composition beyond what the \
                 other variable accounts for, and how much each accounts for.",
                "Another metadata field to adjust for. db-RDA and CCA (the ordination \
                 plot's Method) draw what several fields explain.",
            ],
        ),
        designed(
            Goal::Communities,
            "Mann-Whitney or Kruskal-Wallis test of alpha diversity",
            &[MultipleGroups, TwoGroups],
            Question::Diversity,
            Design::Independent,
            [
                "You want to know whether the groups differ in how many features their \
                 samples hold, or how evenly.",
                "Asks whether the samples of some groups tend to be more diverse (Mann- \
                 Whitney for two groups, Kruskal-Wallis for more). Shown with the alpha \
                 diversity plot and in the Community statistics section of the Statistics panel.",
                "Samples sequenced to a similar depth, or rarefied: more sequences find \
                 more features.",
            ],
        ),
    ]
};

/// A recommendation that changes no test: an analysis and its plots.
fn plots_only(
    heading: &str,
    mode: Mode,
    why: &str,
    plots: Vec<(PlotKind, &'static str)>,
    caution: Option<&'static str>,
) -> Recommendation {
    Recommendation {
        heading: heading.to_string(),
        mode,
        settings: Vec::new(),
        why: why.to_string(),
        plots,
        alternatives: Vec::new(),
        report: None,
        caution,
        change: Change::default(),
    }
}

fn follow(facts: &Facts) -> Recommendation {
    Recommendation {
        heading: CorrelationMethod::Spearman.name().to_string(),
        mode: Mode::Correlation,
        settings: vec![
            ("Numeric field", facts.variable.clone().unwrap_or_default()),
            (
                "Correlation",
                CorrelationMethod::Spearman.name().to_string(),
            ),
            (
                "Multiple test correction",
                "Benjamini-Hochberg FDR".to_string(),
            ),
        ],
        why: "Spearman's rank correlation asks whether a feature increases or decreases \
              monotonically with the measurement, and is robust to extreme samples. Each feature \
              is given a coefficient from -1 to +1 and a p-value, corrected for the number of \
              features tested."
            .to_string(),
        plots: vec![
            (
                PlotKind::CorrelationScatter,
                "one feature against the measurement, a point per sample",
            ),
            (
                PlotKind::Volcano,
                "correlation against significance, for all features",
            ),
            (
                PlotKind::PValueHistogram,
                "whether there are more small p-values than expected by chance",
            ),
        ],
        alternatives: vec![
            "Pearson correlation, where a linear relationship is expected and there are no \
             extreme samples.",
        ],
        report: Some(
            "For each feature, report the correlation coefficient (rho), the number of samples, \
             and the corrected p-value (q-value).",
        ),
        caution: Some(
            "A correlation across samples from different groups can come from the groups alone: \
             examine the scatter plot, in which the points are colored by group.",
        ),
        change: Change {
            method: Some(CorrelationMethod::Spearman),
            correction: Some(Correction::BenjaminiHochberg),
            ..Change::default()
        },
    }
}

fn together(comparison: Comparison) -> Recommendation {
    plots_only(
        "Co-occurrence heatmap",
        comparison.mode(),
        "The co-occurrence heatmap correlates every pair of the most abundant features \
         across the samples and clusters them, so that features that rise and fall together \
         form blocks. From there, select a feature and switch the plot to show it against \
         all others, or against one other as a scatter plot. Correlating centred log-ratios \
         (in the Plot panel) avoids the false negative correlations that proportions create.",
        vec![(
            PlotKind::CoOccurrence,
            "which features rise and fall together",
        )],
        Some(
            "Features can occur together because they prefer the same kind of sample, not \
             because they interact. Correlate within one group to see associations within an \
             environment.",
        ),
    )
}

fn communities(comparison: Comparison) -> Recommendation {
    match comparison {
        Comparison::TwoSamples => plots_only(
            "Scatter plot of the two samples",
            Mode::TwoSamples,
            "Two samples can be compared feature by feature, but no test can assess whether they \
             differ as communities: that requires the variation among samples of the same \
             condition, and therefore replicates. The scatter plot shows every feature in one \
             sample against the other; features far from the diagonal differ most.",
            vec![
                (
                    PlotKind::Scatter,
                    "every feature in one sample against the other",
                ),
                (
                    PlotKind::ProfileBar,
                    "the most abundant features side by side",
                ),
            ],
            Some("There is no test of whole communities for two samples."),
        ),
        Comparison::Variable => plots_only(
            "Mantel test",
            Mode::Correlation,
            "The Mantel test asks whether samples that are close in the measurement are also \
             alike in composition: it correlates the difference in the measurement between every \
             two samples with the distance between their communities, and obtains its p-value by \
             permuting the samples. Its distance and permutations are set in the Community statistics \
             section of the Statistics panel, and its correlation is the one chosen for the \
             features.",
            vec![
                (
                    PlotKind::Mantel,
                    "community distance against difference in the measurement",
                ),
                (
                    PlotKind::Ordination,
                    "an ordination of the samples (PCoA), colored by the measurement",
                ),
            ],
            None,
        ),
        _ => {
            let plots = vec![
                (
                    PlotKind::Ordination,
                    "an ordination of the samples (PCoA), with the tests above it",
                ),
                (
                    PlotKind::DistanceBox,
                    "distances within and between the groups",
                ),
                (
                    PlotKind::Dendrogram,
                    "the samples clustered by their distances, colored by group",
                ),
                (
                    PlotKind::DistanceHeatmap,
                    "the distance between every two samples, clustered",
                ),
            ];
            let why = if comparison == Comparison::MultipleGroups {
                "The ordination plot (PCoA) places samples of similar composition close \
                 together. The community tests are shown above it: PERMANOVA tests whether the \
                 groups differ in location, PERMDISP whether they differ in dispersion (which \
                 alone can make PERMANOVA significant), and ANOSIM is a rank-based alternative. \
                 Pairwise tests identify the groups that differ; the Community panel lists every \
                 pair."
            } else {
                "The ordination plot (PCoA) places samples of similar composition close \
                 together. The community tests are shown above it: PERMANOVA tests whether the \
                 two groups differ in location, PERMDISP whether they differ in dispersion \
                 (which alone can make PERMANOVA significant), and ANOSIM is a rank-based \
                 alternative."
            };
            let mut recommendation = plots_only(
                "PCoA plot with PERMANOVA",
                comparison.mode(),
                why,
                plots,
                None,
            );
            recommendation.alternatives = vec![
                "Another distance (Statistics > Community statistics): Jaccard and Sørensen look \
                 only at which features are present, Aitchison allows for a few features \
                 dominating.",
                "NMDS (Method, in the Plot panel): another ordination of the same distances, as \
                 a check that does not assume they are Euclidean.",
                "db-RDA or CCA (Method, in the Plot panel): how much several metadata fields \
                 together account for, with a test of each.",
                "If the groups differ in another variable (age, site): tick it under Adjust \
                 for in the Statistics panel, and a multi-factor PERMANOVA tests the groups \
                 given that variable.",
            ];
            recommendation.report = Some(
                "Report the distance, the PERMANOVA pseudo-F and p-value with the number of \
                 permutations, and the PERMDISP p-value.",
            );
            recommendation
        }
    }
}

fn diversity(comparison: Comparison, facts: &Facts) -> Recommendation {
    match comparison {
        Comparison::TwoSamples => {
            let mut plots = vec![(
                PlotKind::RankAbundance,
                "each sample's features from most to least abundant",
            )];
            if facts.whole_counts {
                plots.insert(
                    0,
                    (
                        PlotKind::Rarefaction,
                        "features found against sequences read",
                    ),
                );
            }
            plots_only(
                "Rarefaction and rank-abundance curves",
                Mode::TwoSamples,
                "The diversity of two samples can be compared visually, but not tested: a test \
                 requires several samples of each condition. Rarefaction curves compare the \
                 number of features at the same number of sequences, which is the fair \
                 comparison when the samples were sequenced to different depths; rank-abundance \
                 curves show how evenly the sequences are shared.",
                plots,
                Some("There is no test of diversity for two samples."),
            )
        }
        Comparison::Variable => plots_only(
            "Alpha diversity scatter plot",
            Mode::Correlation,
            "The diversity of each sample is plotted against the measurement, with their \
             correlation and its p-value (the correlation of Statistics > Community statistics). The \
             measure is chosen in the Plot panel: observed features counts them; Shannon and \
             Simpson also weigh evenness.",
            vec![(
                PlotKind::AlphaScatter,
                "diversity of each sample against the measurement",
            )],
            Some(
                "The number of features found rises with the number of sequences read: \
                 rarefy the samples (Statistics > Community statistics) unless they were sequenced to \
                 similar depths.",
            ),
        ),
        _ => {
            let mut plots = vec![(
                PlotKind::AlphaDiversity,
                "the diversity of each sample, by group, with the test",
            )];
            if facts.whole_counts {
                plots.push((
                    PlotKind::Rarefaction,
                    "whether the samples were sequenced deeply enough",
                ));
            }
            // The plot runs the community analysis's test of diversity: a
            // rank test, which does not assume diversity is normally
            // distributed. The test of the features is left as it is.
            let two = comparison.mode() == Mode::TwoGroups;
            let (test, heading, why) = if two {
                (
                    GroupTest::MannWhitney.name(),
                    "Alpha diversity plot with a Mann-Whitney U test",
                    "Each sample is summarised by one diversity value, and the Mann-Whitney U test \
                     asks whether the two groups differ in it.",
                )
            } else {
                (
                    MultiGroupTest::KruskalWallis.name(),
                    "Alpha diversity plot with a Kruskal-Wallis H test",
                    "Each sample is summarised by one diversity value, and the Kruskal-Wallis \
                     test asks whether the groups differ in it.",
                )
            };
            let mut recommendation = plots_only(
                heading,
                comparison.mode(),
                &format!(
                    "{why} It is the diversity test of the Community statistics section of the Statistics \
                     panel, which this sets; every measure is tested, and the plot shows one. \
                     The measure is chosen in the Plot panel: observed features counts them, \
                     Shannon and Simpson also weigh evenness, and Chao1 estimates the features \
                     not yet observed."
                ),
                plots,
                Some(
                    "The number of features found rises with the number of sequences read: \
                     rarefy the samples (Statistics > Community statistics) unless they were sequenced \
                     to similar depths.",
                ),
            );
            recommendation.settings = vec![("Diversity test", test.to_string())];
            recommendation.change = Change {
                diversity_test: Some(DiversityTest::Rank),
                ..Change::default()
            };
            recommendation.report = Some(if two {
                "Report the diversity measure, whether the samples were rarefied and to what \
                 depth, the median of each group, and the Mann-Whitney p-value."
            } else {
                "Report the diversity measure, whether the samples were rarefied and to what \
                 depth, the median of each group, and the Kruskal-Wallis p-value."
            });
            recommendation
        }
    }
}

fn made_of(comparison: Comparison, facts: &Facts) -> Recommendation {
    const WHY: &str = "These plots describe the samples without a statistical test. The \
                       composition bar plot shows the most abundant features of each sample or \
                       group, the heatmaps show many features at once, and the shared features \
                       plot shows the features the groups have in common.";
    match comparison {
        Comparison::TwoSamples => plots_only(
            "Profile bar plot",
            Mode::TwoSamples,
            "These plots describe the two samples without a statistical test: their most \
             abundant features side by side, their composition as stacked bars, and which \
             features they share.",
            vec![
                (
                    PlotKind::ProfileBar,
                    "the most abundant features side by side",
                ),
                (PlotKind::Composition, "each sample as a stacked bar"),
                (
                    PlotKind::SharedFeatures,
                    "features found in one sample, or in both",
                ),
                (
                    PlotKind::RankAbundance,
                    "features from most to least abundant",
                ),
            ],
            None,
        ),
        Comparison::Variable => {
            let mut plots = vec![
                (
                    PlotKind::Composition,
                    "the most abundant features of each sample, along the variable",
                ),
                (PlotKind::Heatmap, "features against samples, clustered"),
                (
                    PlotKind::RankAbundance,
                    "features from most to least abundant",
                ),
            ];
            if facts.has_coordinates {
                plots.push((PlotKind::Map, "where the samples were taken"));
            }
            plots_only(
                "Composition bar plot",
                Mode::Correlation,
                "These plots describe the samples without a statistical test. The composition \
                 bar plot puts the samples in the order of the measurement, so that a change of \
                 the most abundant features along it shows; the heatmap shows many features at \
                 once.",
                plots,
                None,
            )
        }
        _ => {
            let mut plots = vec![
                (
                    PlotKind::Composition,
                    "the most abundant features of each sample or group",
                ),
                (PlotKind::Heatmap, "features against samples, clustered"),
                (
                    PlotKind::GroupHeatmap,
                    "features against groups: mean, median or prevalence",
                ),
                (
                    PlotKind::PrevalenceAbundance,
                    "how widespread and how abundant each feature is",
                ),
                (
                    PlotKind::SharedFeatures,
                    "features found in one group, or in several",
                ),
                (
                    PlotKind::RankAbundance,
                    "features from most to least abundant",
                ),
            ];
            if facts.has_coordinates {
                plots.push((PlotKind::Map, "where the samples were taken"));
            }
            plots_only("Composition bar plot", comparison.mode(), WHY, plots, None)
        }
    }
}

fn depth(comparison: Comparison, facts: &Facts) -> Recommendation {
    let mut plots = Vec::new();
    if facts.whole_counts {
        plots.push((
            PlotKind::Rarefaction,
            "features found against sequences read",
        ));
    }
    if comparison == Comparison::TwoSamples {
        plots.push((
            PlotKind::SequenceHistogram,
            "how many sequences the features have",
        ));
    }
    plots_only(
        if facts.whole_counts {
            "Rarefaction curves"
        } else {
            "Sequence histogram"
        },
        comparison.mode(),
        if facts.whole_counts {
            "A rarefaction curve shows how many features would have been found in a sample had \
             fewer sequences been read. A curve that has levelled off means that more sequencing \
             would have added few features; one that is still climbing means that rare features \
             were missed, and that samples of different depth should be compared with caution."
        } else {
            "Rarefaction curves need counts of sequences, and this profile holds proportions or \
             other fractional values. The sequence histogram shows how the values are \
             distributed over the features instead."
        },
        plots,
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A profile of three groups with four subjects each, a number for
    /// every sample, and counts.
    fn facts() -> Facts {
        Facts {
            samples: 12,
            has_metadata: true,
            group_field: Some("Time".to_string()),
            groups: vec![("A".into(), 4), ("B".into(), 4), ("C".into(), 4)],
            two_groups: Some(("A".into(), "B".into())),
            two_samples: Some(("A1".into(), "A2".into())),
            numeric_fields: vec!["pH".to_string()],
            features: vec!["x".to_string(), "y".to_string()],
            variable: Some("pH".to_string()),
            pair_fields: vec![("Subject".into(), 4)],
            subject_fields: vec![("Subject".into(), 4)],
            whole_counts: true,
            has_coordinates: false,
            covariate_fields: vec!["Time".to_string(), "pH".to_string(), "Subject".to_string()],
            categorical_fields: vec!["Time".to_string(), "Subject".to_string()],
            spread: None,
            spread_clr: None,
        }
    }

    fn walk(choices: &[Choice], facts: &Facts) -> Wizard {
        let mut wizard = Wizard::default();
        for choice in choices {
            assert!(wizard.choose(*choice, facts), "{choice:?} was refused");
        }
        wizard
    }

    fn test_of(choices: &[Choice], facts: &Facts) -> Change {
        walk(choices, facts).recommendation(facts).unwrap().change
    }

    #[test]
    fn the_steps_follow_the_answers() {
        let facts = facts();
        let mut wizard = Wizard::default();
        assert_eq!(wizard.step(), Step::Comparison);
        assert!(wizard.recommendation(&facts).is_none());
        wizard.choose(Choice::Comparison(Comparison::TwoGroups), &facts);
        assert_eq!(wizard.step(), Step::Question);
        // A question about what the samples are made of has no test, and so
        // no design or data to ask about.
        wizard.choose(Choice::Question(Question::MadeOf), &facts);
        assert_eq!(wizard.step(), Step::Result);
        assert_eq!(
            wizard.steps(),
            [Step::Comparison, Step::Question, Step::Result]
        );
        wizard.back();
        assert_eq!(wizard.step(), Step::Question);
        // The community tests follow the design too, and ask about it (but
        // not about the data, which decide the test of each feature).
        wizard.choose(Choice::Question(Question::Communities), &facts);
        assert_eq!(wizard.step(), Step::Design);
        wizard.choose(Choice::Design(Design::Matched), &facts);
        assert_eq!(wizard.step(), Step::Result);
        assert_eq!(
            wizard.steps(),
            [Step::Comparison, Step::Question, Step::Design, Step::Result]
        );
        let paired = wizard.recommendation(&facts).unwrap();
        assert!(paired.change.sets_design);
        assert_eq!(paired.change.subject_field.as_deref(), Some("Subject"));
        assert!(paired.heading.ends_with("permuted within subjects"));
        // Every plot of the distances between the samples is suggested.
        let kinds: Vec<PlotKind> = paired.plots.iter().map(|(kind, _)| *kind).collect();
        assert_eq!(
            kinds,
            [
                PlotKind::Ordination,
                PlotKind::DistanceBox,
                PlotKind::Dendrogram,
                PlotKind::DistanceHeatmap
            ]
        );
        wizard.go_to(Step::Question);
        assert_eq!(wizard.step(), Step::Question);
        wizard.choose(Choice::Question(Question::Differ), &facts);
        assert_eq!(wizard.step(), Step::Design);
        wizard.choose(Choice::Design(Design::Matched), &facts);
        assert_eq!(wizard.subject_field.as_deref(), Some("Subject"));
        assert_eq!(wizard.step(), Step::Data);
        wizard.choose(Choice::Data(Data::Typical), &facts);
        assert_eq!(wizard.step(), Step::Result);
        assert_eq!(
            wizard.answer(Step::Design),
            Some(Choice::Design(Design::Matched))
        );
        // A new comparison forgets the later answers.
        wizard.choose(Choice::Comparison(Comparison::TwoSamples), &facts);
        assert_eq!(wizard.step(), Step::Question);
        assert!(wizard.design.is_none() && wizard.subject_field.is_none());
        // Two samples need no more questions.
        wizard.choose(Choice::Question(Question::Differ), &facts);
        assert_eq!(wizard.step(), Step::Result);
        wizard.restart();
        assert_eq!(wizard, Wizard::default());
    }

    /// Adjusted tests of diversity, of communities and of a variable say
    /// what to report and what the plots show for that test, not for the
    /// tests of features; ANCOM beside the log-ratio tests is not called a
    /// method for sparse data.
    #[test]
    fn the_group_field_is_not_adjusted_for_itself() {
        use Choice as C;
        let facts = facts();
        let mut checked = 0;
        for comparison in [Comparison::TwoGroups, Comparison::MultipleGroups] {
            for data in [
                Data::Typical,
                Data::SmallOrExtreme,
                Data::MostlyAbsent,
                Data::Presence,
                Data::Dominated,
            ] {
                let mut wizard = walk(
                    &[
                        C::Comparison(comparison),
                        C::Question(Question::Differ),
                        C::Design(Design::Adjusted),
                        C::Data(data),
                    ],
                    &facts,
                );
                wizard.covariates = vec!["Time".to_string(), "pH".to_string()];
                let Some(recommendation) = wizard.recommendation(&facts) else {
                    continue;
                };
                if let Some(fields) = recommendation.change.adjust_for {
                    assert!(
                        !fields.iter().any(|f| f == "Time"),
                        "{comparison:?} {data:?}: {fields:?}"
                    );
                    checked += usize::from(!fields.is_empty());
                }
            }
        }
        assert!(checked > 0);
    }

    #[test]
    fn adjusted_recommendations_describe_their_own_test() {
        use Choice as C;
        let facts = facts();
        let adjusted = |comparison, question| {
            let mut wizard = walk(
                &[
                    C::Comparison(comparison),
                    C::Question(question),
                    C::Design(Design::Adjusted),
                ],
                &facts,
            );
            wizard.covariates = vec!["pH".to_string()];
            wizard.recommendation(&facts).unwrap()
        };
        for comparison in [Comparison::TwoGroups, Comparison::MultipleGroups] {
            let diversity = adjusted(comparison, Question::Diversity);
            let report = diversity.report.unwrap();
            assert!(!report.contains("Mann-Whitney") && !report.contains("Kruskal-Wallis"));
            assert!(report.contains("adjusted"), "{report}");
            let caution = diversity.caution.unwrap();
            assert!(caution.contains("alpha diversity plot"), "{caution}");
            assert!(caution.contains("rarefy"), "{caution}");
            let communities = adjusted(comparison, Question::Communities);
            assert!(communities.caution.unwrap().contains("ordination"));
        }
        let follow = adjusted(Comparison::Variable, Question::Follow);
        assert!(follow.caution.unwrap().contains("scatter plot"));
        assert!(!follow.caution.unwrap().contains("box"));

        for comparison in [Comparison::TwoGroups, Comparison::MultipleGroups] {
            let wizard = walk(
                &[
                    C::Comparison(comparison),
                    C::Question(Question::Differ),
                    C::Design(Design::Independent),
                    C::Data(Data::Dominated),
                ],
                &facts,
            );
            let recommendation = wizard.recommendation(&facts).unwrap();
            let (_, ancom) = recommendation
                .plots
                .iter()
                .find(|(kind, _)| *kind == PlotKind::Ancom)
                .unwrap();
            assert!(!ancom.contains("sparse"), "{ancom}");
        }
        // The adjusted tests of three or more groups name the fields in
        // what to report.
        for data in [Data::SmallOrExtreme, Data::Presence] {
            let mut wizard = walk(
                &[
                    C::Comparison(Comparison::MultipleGroups),
                    C::Question(Question::Differ),
                    C::Design(Design::Adjusted),
                    C::Data(data),
                ],
                &facts,
            );
            wizard.covariates = vec!["pH".to_string()];
            let report = wizard.recommendation(&facts).unwrap().report.unwrap();
            assert!(report.contains("adjusted for"), "{data:?}: {report}");
        }
    }

    /// The adjusted rank and presence tests have a row for two groups and
    /// one for three or more, so that both can be followed from the table
    /// when the data have three or more groups.
    #[test]
    fn adjusted_tests_of_several_groups_have_rows_of_their_own() {
        let facts = facts();
        for (goal, test) in [
            (
                Goal::TwoGroups,
                "Stratified Wilcoxon test or ordinal regression",
            ),
            (
                Goal::MultipleGroups,
                "Stratified Kruskal-Wallis H test or ordinal regression",
            ),
            (Goal::Presence, "Logistic regression (Firth)"),
        ] {
            assert!(GLANCE.iter().any(|r| r.goal == goal && r.test == test));
        }
        let rows: Vec<&Row> = GLANCE
            .iter()
            .filter(|r| r.design == Some(Design::Adjusted) && r.question == Question::Differ)
            .collect();
        for comparison in [Comparison::TwoGroups, Comparison::MultipleGroups] {
            for data in [Data::Typical, Data::SmallOrExtreme, Data::Presence] {
                let row = rows
                    .iter()
                    .find(|r| r.data == Some(data) && r.comparison(&facts) == Ok(comparison));
                assert!(row.is_some(), "{comparison:?} {data:?}");
            }
        }
    }

    #[test]
    fn adjusted_paths_end_on_the_adjustable_tests() {
        use Choice as C;
        let facts = facts();
        let path = |comparison, data| {
            let mut wizard = walk(
                &[
                    C::Comparison(comparison),
                    C::Question(Question::Differ),
                    C::Design(Design::Adjusted),
                    C::Data(data),
                ],
                &facts,
            );
            wizard.covariates = vec!["pH".to_string()];
            wizard.recommendation(&facts).unwrap()
        };
        let cases = [
            (Data::Typical, GroupTest::TTest),
            (Data::Dominated, GroupTest::TTest),
            (Data::SmallOrExtreme, GroupTest::MannWhitney),
            (Data::MostlyAbsent, GroupTest::FisherPresence),
            (Data::Presence, GroupTest::FisherPresence),
        ];
        for (data, test) in cases {
            let recommendation = path(Comparison::TwoGroups, data);
            let change = &recommendation.change;
            assert_eq!(change.group_test, Some(test), "{data:?}");
            assert!(test.can_be_adjusted());
            assert_eq!(change.adjust_for, Some(vec!["pH".to_string()]));
            assert!(recommendation.heading.ends_with(", adjusted for pH"));
            // The heading names the method that runs for a numeric field.
            let method = test.adjusted_method_for(false).unwrap().name();
            assert!(recommendation.heading.starts_with(method), "{data:?}");
            assert!(recommendation
                .settings
                .contains(&("Statistical test", method.to_string())));
            assert!(recommendation
                .settings
                .contains(&("Adjust for", "pH".to_string())));
        }
        let multi = [
            (Data::Typical, MultiGroupTest::Anova),
            (Data::SmallOrExtreme, MultiGroupTest::KruskalWallis),
            (Data::MostlyAbsent, MultiGroupTest::ChiSquarePresence),
            (Data::Presence, MultiGroupTest::ChiSquarePresence),
        ];
        for (data, test) in multi {
            let recommendation = path(Comparison::MultipleGroups, data);
            assert_eq!(recommendation.change.multi_test.map(|t| t.0), Some(test));
            assert!(recommendation.caution.unwrap().contains("post-hoc test"));
        }
        // A single categorical field makes the rank tests the stratified
        // ones; before a field is chosen both methods are named.
        let mut wizard = walk(
            &[
                C::Comparison(Comparison::TwoGroups),
                C::Question(Question::Differ),
                C::Design(Design::Adjusted),
                C::Data(Data::SmallOrExtreme),
            ],
            &facts,
        );
        assert!(wizard
            .recommendation(&facts)
            .unwrap()
            .heading
            .starts_with("Stratified Wilcoxon test or ordinal regression, adjusted"));
        wizard.covariates = vec!["Subject".to_string()];
        assert_eq!(
            wizard.recommendation(&facts).unwrap().heading,
            "Stratified Wilcoxon test, adjusted for Subject"
        );
        // Paths that are not adjusted clear the fields when applied.
        let plain = test_of(
            &[
                C::Comparison(Comparison::TwoGroups),
                C::Question(Question::Differ),
                C::Design(Design::Independent),
                C::Data(Data::Typical),
            ],
            &facts,
        );
        assert_eq!(plain.adjust_for, Some(Vec::new()));
        // With no field but the group field there is nothing to adjust for.
        let mut bare = facts.clone();
        bare.covariate_fields.clear();
        assert!(!bare
            .design(Comparison::TwoGroups, Design::Adjusted)
            .is_available());
    }

    #[test]
    fn a_variable_is_adjusted_for_every_field_but_itself() {
        let facts = facts();
        assert_eq!(
            facts.covariates_for(Some(Comparison::TwoGroups)),
            ["pH", "Subject"]
        );
        assert_eq!(
            facts.covariates_for(Some(Comparison::Variable)),
            ["Time", "Subject"]
        );
        // The group field alone besides the numeric field: a correlation
        // can be adjusted for it, groups for nothing.
        let mut two = facts.clone();
        two.covariate_fields = vec!["Time".to_string(), "pH".to_string()];
        assert!(two
            .design(Comparison::Variable, Design::Adjusted)
            .is_available());
        two.covariate_fields = vec!["pH".to_string()];
        assert!(!two
            .design(Comparison::Variable, Design::Adjusted)
            .is_available());
        assert!(two
            .design(Comparison::TwoGroups, Design::Adjusted)
            .is_available());
        two.covariate_fields = vec!["Time".to_string()];
        assert!(!two
            .design(Comparison::TwoGroups, Design::Adjusted)
            .is_available());
    }

    #[test]
    fn the_facts_are_found_again_when_the_map_fields_change() {
        let session = Session::default();
        let mut settings = PlotSettings::default();
        let before = Facts::key(&session, &settings);
        settings.map_lat_field = Some("Latitude".to_string());
        assert_ne!(Facts::key(&session, &settings), before);
    }

    #[test]
    fn two_groups_fall_back_to_groups_the_wizard_can_compare() {
        const SPF: &str = "Feature\tA1\tA2\tB1\tB2\tC1\tC2\tD1\n\
            x\t1\t2\t3\t4\t5\t6\t7\ny\t7\t6\t5\t4\t3\t2\t1\n";
        const META: &str = "Id\tGroup\nA1\tA\nA2\tA\nB1\tB\nB2\tB\nC1\tC\nC2\tC\nD1\tD\n";
        let mut session = Session::default();
        session.load_profile("test.spf", SPF).unwrap();
        session.load_metadata("meta.tsv", META).unwrap();
        session.set_group_field("Group");
        let settings = PlotSettings::default();
        let two = |session: &Session| Facts::of(session, &settings).two_groups;
        session.groups.group1 = "A".to_string();
        session.groups.group2 = Some("B".to_string());
        assert_eq!(two(&session), Some(("A".into(), "B".into())));
        // Group 1 has one sample: the first other group takes its place.
        session.groups.group1 = "D".to_string();
        assert_eq!(two(&session), Some(("A".into(), "B".into())));
        session.groups.group2 = Some("C".to_string());
        assert_eq!(two(&session), Some(("A".into(), "C".into())));
        // Group 1 unticked.
        session.groups.group1 = "A".to_string();
        session.set_group_ticked("A", false);
        assert_eq!(two(&session), Some(("B".into(), "C".into())));
        // Group 2 unticked, or all other samples.
        session.set_group_ticked("A", true);
        session.set_group_ticked("C", false);
        session.groups.group1 = "A".to_string();
        session.groups.group2 = Some("C".to_string());
        assert_eq!(two(&session), Some(("A".into(), "B".into())));
        session.groups.group2 = None;
        assert_eq!(two(&session), Some(("A".into(), "B".into())));
    }

    #[test]
    fn every_path_of_the_flow_chart_ends_on_its_test() {
        use Choice as C;
        let facts = facts();
        let two = |design, data| {
            test_of(
                &[
                    C::Comparison(Comparison::TwoGroups),
                    C::Question(Question::Differ),
                    C::Design(design),
                    C::Data(data),
                ],
                &facts,
            )
        };
        let cases = [
            (Design::Independent, Data::Typical, GroupTest::Welch),
            (
                Design::Independent,
                Data::SmallOrExtreme,
                GroupTest::MannWhitney,
            ),
            (Design::Independent, Data::MostlyAbsent, GroupTest::White),
            (
                Design::Independent,
                Data::Presence,
                GroupTest::FisherPresence,
            ),
            (Design::Independent, Data::Dominated, GroupTest::Welch),
            (Design::Matched, Data::Typical, GroupTest::PairedT),
            (
                Design::Matched,
                Data::SmallOrExtreme,
                GroupTest::WilcoxonSignedRank,
            ),
            (Design::Matched, Data::Presence, GroupTest::McNemar),
        ];
        for (design, data, test) in cases {
            let change = two(design, data);
            assert_eq!(change.group_test, Some(test), "{design:?} {data:?}");
            assert_eq!(change.correction, Some(Correction::BenjaminiHochberg));
            assert_eq!(
                change.transform,
                Some(if data == Data::Dominated {
                    Transform::CentredLogRatio
                } else {
                    Transform::None
                })
            );
            assert_eq!(change.subject_field.is_some(), design == Design::Matched);
            assert_eq!(change.show_pairs, design == Design::Matched);
        }

        let multi = |design, data| {
            test_of(
                &[
                    C::Comparison(Comparison::MultipleGroups),
                    C::Question(Question::Differ),
                    C::Design(design),
                    C::Data(data),
                ],
                &facts,
            )
            .multi_test
        };
        assert_eq!(
            multi(Design::Independent, Data::Typical),
            Some((MultiGroupTest::Anova, PostHocTest::TukeyKramer))
        );
        assert_eq!(
            multi(Design::Independent, Data::SmallOrExtreme),
            Some((MultiGroupTest::KruskalWallis, PostHocTest::Dunn))
        );
        assert_eq!(
            multi(Design::Independent, Data::Presence).map(|t| t.0),
            Some(MultiGroupTest::ChiSquarePresence)
        );
        assert_eq!(
            multi(Design::Matched, Data::SmallOrExtreme),
            Some((MultiGroupTest::Friedman, PostHocTest::WilcoxonHolm))
        );
        // Groups of very different sizes get the tests that allow each its
        // own spread.
        let mut uneven = facts.clone();
        uneven.groups[2].1 = 9;
        let typical = [
            C::Comparison(Comparison::MultipleGroups),
            C::Question(Question::Differ),
            C::Design(Design::Independent),
            C::Data(Data::Typical),
        ];
        assert_eq!(
            test_of(&typical, &uneven).multi_test,
            Some((MultiGroupTest::WelchAnova, PostHocTest::GamesHowell))
        );

        let samples = test_of(
            &[
                C::Comparison(Comparison::TwoSamples),
                C::Question(Question::Differ),
            ],
            &facts,
        );
        assert_eq!(samples.sample_test, Some(SampleTest::GTestFisher));
        let follow = test_of(
            &[
                C::Comparison(Comparison::Variable),
                C::Question(Question::Follow),
                C::Design(Design::Independent),
            ],
            &facts,
        );
        assert_eq!(follow.method, Some(CorrelationMethod::Spearman));
        assert_eq!(follow.adjust_for, None);
        // A variable given others: the partial correlation, of Pearson's r.
        let mut wizard = walk(
            &[
                C::Comparison(Comparison::Variable),
                C::Question(Question::Follow),
                C::Design(Design::Adjusted),
            ],
            &facts,
        );
        assert!(wizard.needs_covariates());
        // The variable itself is not adjusted for.
        wizard.covariates = vec!["pH".to_string(), "Subject".to_string()];
        let partial = wizard.recommendation(&facts).unwrap();
        assert_eq!(partial.change.method, Some(CorrelationMethod::Pearson));
        assert_eq!(partial.change.adjust_for, Some(vec!["Subject".to_string()]));
        assert!(partial.heading.starts_with("Partial correlation (Pearson)"));
        // Samples along a variable are not in pairs.
        assert!(!facts
            .design(Comparison::Variable, Design::Matched)
            .is_available());

        // The community tests: adjusted, a multi-factor PERMANOVA; the
        // diversity test in its paired and adjusted forms.
        let mut wizard = walk(
            &[
                C::Comparison(Comparison::MultipleGroups),
                C::Question(Question::Communities),
                C::Design(Design::Adjusted),
            ],
            &facts,
        );
        wizard.covariates = vec!["pH".to_string()];
        let adjusted = wizard.recommendation(&facts).unwrap();
        assert_eq!(adjusted.heading, "Multi-factor PERMANOVA, adjusted for pH");
        assert_eq!(adjusted.change.adjust_for, Some(vec!["pH".to_string()]));
        assert_eq!(adjusted.change.subject_field, None);
        let matched = walk(
            &[
                C::Comparison(Comparison::MultipleGroups),
                C::Question(Question::Diversity),
                C::Design(Design::Matched),
            ],
            &facts,
        )
        .recommendation(&facts)
        .unwrap();
        assert_eq!(matched.heading, "Alpha diversity plot with a Friedman test");
        assert_eq!(matched.change.diversity_test, Some(DiversityTest::Rank));
        let paired = walk(
            &[
                C::Comparison(Comparison::TwoGroups),
                C::Question(Question::Diversity),
                C::Design(Design::Matched),
            ],
            &facts,
        )
        .recommendation(&facts)
        .unwrap();
        assert_eq!(
            paired.heading,
            "Alpha diversity plot with a Wilcoxon signed-rank test"
        );
        assert_eq!(paired.change.two_groups, facts.two_groups);
        // Independent groups: the design is set all the same, to unpaired
        // and unadjusted.
        let plain = walk(
            &[
                C::Comparison(Comparison::TwoGroups),
                C::Question(Question::Communities),
                C::Design(Design::Independent),
            ],
            &facts,
        )
        .recommendation(&facts)
        .unwrap();
        assert!(plain.change.sets_design);
        assert_eq!(plain.change.subject_field, None);
        assert_eq!(plain.change.adjust_for, None);
    }

    /// The Brown-Forsythe test of the features chooses between ANOVA and
    /// Welch's ANOVA, and the recommendation says which way it went.
    #[test]
    fn unequal_spread_leads_to_welchs_anova() {
        use Choice as C;
        let typical = [
            C::Comparison(Comparison::MultipleGroups),
            C::Question(Question::Differ),
            C::Design(Design::Independent),
            C::Data(Data::Typical),
        ];
        let dominated = [
            C::Comparison(Comparison::MultipleGroups),
            C::Question(Question::Differ),
            C::Design(Design::Independent),
            C::Data(Data::Dominated),
        ];
        let close = SpreadSummary {
            differ: 6,
            tested: 100,
        };
        let far = SpreadSummary {
            differ: 31,
            tested: 100,
        };
        let recommend =
            |choices: &[Choice], facts: &Facts| walk(choices, facts).recommendation(facts).unwrap();

        // Close to chance: ANOVA, saying the assumption holds.
        let even = Facts {
            spread: Some(close),
            spread_clr: Some(far),
            ..facts()
        };
        let r = recommend(&typical, &even);
        assert_eq!(
            r.change.multi_test,
            Some((MultiGroupTest::Anova, PostHocTest::TukeyKramer))
        );
        assert!(r.why.contains("6 of 100 features (6%"), "{}", r.why);
        assert!(r.why.contains("holds well enough"), "{}", r.why);
        // With the centred log-ratio transform, the spread of the
        // transformed values counts.
        let r = recommend(&dominated, &even);
        assert_eq!(
            r.change.multi_test,
            Some((MultiGroupTest::WelchAnova, PostHocTest::GamesHowell))
        );
        assert!(r.heading.starts_with("Welch's ANOVA with Games-Howell"));
        assert!(r.why.contains("31 of 100 features (31%"), "{}", r.why);
        assert!(r.why.contains("more than chance"), "{}", r.why);
        assert!(r
            .settings
            .iter()
            .any(|(name, value)| *name == "Statistical test" && value == "Welch's ANOVA"));
        assert!(r
            .alternatives
            .iter()
            .any(|a| a.starts_with("ANOVA with Tukey-Kramer")));

        // Uneven groups alone, and both reasons together.
        let mut uneven = Facts {
            spread: Some(close),
            ..facts()
        };
        uneven.groups[2].1 = 9;
        let r = recommend(&typical, &uneven);
        assert_eq!(r.change.multi_test.unwrap().0, MultiGroupTest::WelchAnova);
        assert!(r.why.contains("twofold in size"), "{}", r.why);
        uneven.spread = Some(far);
        let r = recommend(&typical, &uneven);
        assert!(
            r.why.contains("twofold in size") && r.why.contains("31 of 100"),
            "{}",
            r.why
        );
        // Small groups still lead to Kruskal-Wallis, whatever the spread.
        let small = [
            C::Comparison(Comparison::MultipleGroups),
            C::Question(Question::Differ),
            C::Design(Design::Independent),
            C::Data(Data::SmallOrExtreme),
        ];
        let spread = Facts {
            spread: Some(far),
            ..facts()
        };
        assert_eq!(
            recommend(&small, &spread).change.multi_test.unwrap().0,
            MultiGroupTest::KruskalWallis
        );
    }

    #[test]
    fn every_question_ends_on_plots_its_analysis_offers() {
        let facts = Facts {
            has_coordinates: true,
            ..facts()
        };
        for comparison in Comparison::ALL {
            for question in Question::ALL {
                if !facts.question(comparison, question).is_available() {
                    continue;
                }
                let mut wizard = walk(
                    &[Choice::Comparison(comparison), Choice::Question(question)],
                    &facts,
                );
                if wizard.step() == Step::Design {
                    wizard.choose(Choice::Design(Design::Independent), &facts);
                    wizard.choose(Choice::Data(Data::Typical), &facts);
                }
                let recommendation = wizard.recommendation(&facts).unwrap();
                assert_eq!(recommendation.mode, comparison.mode());
                assert!(
                    !recommendation.plots.is_empty(),
                    "{comparison:?} {question:?}"
                );
                for (plot, _) in &recommendation.plots {
                    assert!(
                        plot.is_offered(recommendation.mode),
                        "{plot:?} is not a plot of {comparison:?} ({question:?})"
                    );
                }
                assert!(!recommendation.why.is_empty());
            }
        }
    }

    #[test]
    fn only_what_the_data_support_can_be_chosen() {
        let full = facts();
        // Nothing loaded: every comparison says to load a profile.
        let empty = Facts::default();
        for comparison in Comparison::ALL {
            let Availability::No(reason) = empty.comparison(comparison) else {
                panic!("{comparison:?} is offered without a profile");
            };
            assert!(reason.contains("No profile is loaded"));
        }
        let mut wizard = Wizard::default();
        assert!(!wizard.choose(Choice::Comparison(Comparison::TwoSamples), &empty));
        assert_eq!(wizard.step(), Step::Comparison);

        // A profile alone: two samples only.
        let profile = Facts {
            samples: 12,
            two_samples: Some(("A1".into(), "A2".into())),
            ..Facts::default()
        };
        assert!(profile.comparison(Comparison::TwoSamples).is_available());
        for comparison in [
            Comparison::TwoGroups,
            Comparison::MultipleGroups,
            Comparison::Variable,
        ] {
            assert!(
                matches!(profile.comparison(comparison), Availability::No(r) if r.contains("metadata"))
            );
        }

        // Two groups are not "multiple", and no numbers means no variable.
        let two = Facts {
            groups: full.groups[..2].to_vec(),
            numeric_fields: Vec::new(),
            ..full.clone()
        };
        assert!(two.comparison(Comparison::TwoGroups).is_available());
        assert!(matches!(
            two.comparison(Comparison::MultipleGroups),
            Availability::No(r) if r.contains("2 groups")
        ));
        assert!(!two.comparison(Comparison::Variable).is_available());

        // Questions a comparison cannot answer.
        use Comparison::*;
        assert!(!full.question(Variable, Question::Differ).is_available());
        assert!(!full.question(TwoGroups, Question::Follow).is_available());
        assert!(full.question(Variable, Question::Follow).is_available());
        assert!(!full.question(TwoSamples, Question::Together).is_available());
        // Samples along a variable can be described too (their composition
        // along it), and their depth looked at.
        assert!(full.question(Variable, Question::MadeOf).is_available());
        assert!(full.question(Variable, Question::Depth).is_available());
        let proportions = Facts {
            whole_counts: false,
            ..full.clone()
        };
        assert!(!proportions
            .question(TwoGroups, Question::Depth)
            .is_available());
        assert!(proportions
            .question(TwoSamples, Question::Depth)
            .is_available());

        // Matched designs need a field that matches the subjects.
        let unmatched = Facts {
            pair_fields: Vec::new(),
            subject_fields: Vec::new(),
            ..full.clone()
        };
        assert!(!unmatched.design(TwoGroups, Design::Matched).is_available());
        assert!(unmatched
            .design(TwoGroups, Design::Independent)
            .is_available());
        assert!(full.design(MultipleGroups, Design::Matched).is_available());

        // Tests that do not exist for a design.
        assert!(!full
            .data(TwoGroups, Design::Matched, Data::MostlyAbsent)
            .is_available());
        assert!(!full
            .data(MultipleGroups, Design::Independent, Data::MostlyAbsent)
            .is_available());
        assert!(!full
            .data(MultipleGroups, Design::Matched, Data::Presence)
            .is_available());
        assert!(full
            .data(TwoGroups, Design::Matched, Data::Presence)
            .is_available());
    }

    #[test]
    fn the_data_suggest_an_answer() {
        let facts = facts();
        let (data, reason) = facts
            .suggested(Comparison::MultipleGroups, Design::Independent)
            .unwrap();
        assert_eq!(data, Data::SmallOrExtreme);
        assert_eq!(reason, "Suggested: your smallest group has 4 samples");
        let large = Facts {
            groups: vec![("A".into(), 12), ("B".into(), 30)],
            ..facts.clone()
        };
        assert_eq!(
            large
                .suggested(Comparison::TwoGroups, Design::Independent)
                .unwrap()
                .0,
            Data::Typical
        );
        assert_eq!(
            facts
                .suggested(Comparison::TwoGroups, Design::Matched)
                .unwrap()
                .1,
            "Suggested: your groups share 4 subjects"
        );
        assert!(facts
            .suggested(Comparison::TwoSamples, Design::Independent)
            .is_none());
    }

    #[test]
    fn every_test_at_a_glance_is_where_its_answers_lead() {
        let facts = facts();
        for row in &GLANCE {
            let mut wizard = Wizard {
                glance: true,
                ..Wizard::default()
            };
            assert!(wizard.follow(row, &facts), "{}", row.test);
            assert!(!wizard.glance && wizard.step() == Step::Result);
            let recommendation = wizard.recommendation(&facts).unwrap();
            // The tests of features are named as the Statistics panel
            // names them (the transform apart).
            if row.question == Question::Differ && row.data != Some(Data::Dominated) {
                assert!(
                    recommendation.heading.starts_with(row.test),
                    "{} leads to {}",
                    row.test,
                    recommendation.heading
                );
            }
            assert_eq!(wizard.comparison.unwrap().mode(), recommendation.mode);
            for text in [row.when, row.does, row.assumes] {
                assert!(text.ends_with(['.', '?']) && !text.contains("  "), "{text}");
            }
        }
        for goal in Goal::ALL {
            assert!(GLANCE.iter().any(|row| row.goal == goal), "{goal:?}");
        }
        // Rows of one goal are listed together.
        let mut goals: Vec<Goal> = GLANCE.iter().map(|row| row.goal).collect();
        goals.dedup();
        assert_eq!(goals, Goal::ALL);

        // Without data no test can be followed, and each says why.
        let nothing = Facts::default();
        for row in &GLANCE {
            let reason = row.comparison(&nothing).unwrap_err();
            assert!(reason.contains("No profile is loaded"), "{reason}");
            let mut wizard = Wizard::default();
            assert!(!wizard.follow(row, &nothing));
            assert_eq!(wizard, Wizard::default());
        }
        // A test for several comparisons uses the first the data allow,
        // and otherwise gives the reason of the first.
        let two = Facts {
            groups: vec![("A".into(), 4), ("B".into(), 4)],
            subject_fields: Vec::new(),
            ..facts.clone()
        };
        let permanova = GLANCE.iter().find(|row| row.test == "PERMANOVA").unwrap();
        assert_eq!(permanova.comparison(&facts), Ok(Comparison::MultipleGroups));
        assert_eq!(permanova.comparison(&two), Ok(Comparison::TwoGroups));
        let friedman = GLANCE
            .iter()
            .find(|row| row.test == "Friedman test")
            .unwrap();
        assert!(friedman
            .comparison(&two)
            .unwrap_err()
            .contains("three or more are needed"));
    }

    #[test]
    fn every_choice_is_explained() {
        let choices = Comparison::ALL
            .into_iter()
            .map(Choice::Comparison)
            .chain(Question::ALL.into_iter().map(Choice::Question))
            .chain(Design::ALL.into_iter().map(Choice::Design))
            .chain(Data::ALL.into_iter().map(Choice::Data));
        for choice in choices {
            assert!(!choice.title().is_empty());
            assert!(choice.summary().ends_with('.') || choice.summary().ends_with('?'));
            assert!(choice.info().len() > 150, "{choice:?}");
        }
        for setting in Setting::ALL {
            assert!(!setting.title().is_empty());
            assert!(setting.info().len() > 150, "{setting:?}");
        }
    }

    #[test]
    fn an_adjusted_design_needs_a_field_before_it_can_be_set_up() {
        let mut wizard = Wizard {
            comparison: Some(Comparison::TwoGroups),
            question: Some(Question::Differ),
            design: Some(Design::Adjusted),
            data: Some(Data::Typical),
            ..Wizard::default()
        };
        assert!(wizard.needs_covariates());
        wizard.covariates = vec!["Age".to_string()];
        assert!(!wizard.needs_covariates());
        // Only the adjusted design asks for fields.
        wizard.covariates.clear();
        wizard.design = Some(Design::Independent);
        assert!(!wizard.needs_covariates());
    }
}
