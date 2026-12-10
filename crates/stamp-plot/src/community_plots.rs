//! Plots of whole communities: the diversity within samples, the samples
//! placed by the distances between them, and those distances within and
//! between groups.

use stamp_core::stats::adjusted::Covariates;
use stamp_core::stats::community::{mantel, PermutationTest};
#[cfg(doc)]
use stamp_core::stats::community_analysis::DiversityTest;
use stamp_core::stats::community_analysis::{
    diversity_test, CommunityDesign, CommunityResults, CommunitySettings, DiversityResult,
    GroupsTest,
};
use stamp_core::stats::constrained::{
    self, ConstrainedMethod, ConstrainedModel, ConstrainedOrdination, ConstrainedTest,
    ConstrainedTestRun, ConstrainedTests, Variable,
};
use stamp_core::stats::correlation::CorrelationMethod;
use stamp_core::stats::diversity::{
    nmds, pcoa_leading, AlphaMetric, CommunityTable, Distance, DistanceMatrix, DistanceRun,
    NmdsRun, Normalisation, Ordination,
};
use stamp_core::stats::post_hoc::PostHocP;
use stamp_core::stats::results::{format_fixed, format_p_value};
use stamp_core::stats::results::{Control, Step};
use stamp_core::stats::StampRng;
use stamp_core::{ProfileTree, Unclassified};

use crate::axes::group_color;
use crate::feature_plots::{self, BoxOptions, FeatureData, Field, Group};
use crate::figure::{Color, Figure};
use crate::p_values::p_value_text;
use crate::{correlation_plot, ordination_plot};

/// A p-value written "p = 0.012", or "p < 1e-15" for a bound.
fn p_is(p: f64) -> String {
    p_value_text(&format_p_value(p, -15), None)
}

/// The methods of the ordination plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum OrdinationMethod {
    /// Principal coordinates analysis of a distance.
    Pcoa,
    /// Non-metric multidimensional scaling of a distance.
    Nmds,
    /// Distance-based redundancy analysis: the part of a distance that
    /// explanatory variables account for.
    DbRda,
    /// Canonical correspondence analysis of the abundances on explanatory
    /// variables.
    Cca,
}

impl OrdinationMethod {
    pub const ALL: [OrdinationMethod; 4] = [
        OrdinationMethod::Pcoa,
        OrdinationMethod::Nmds,
        OrdinationMethod::DbRda,
        OrdinationMethod::Cca,
    ];

    /// The short name, as on the plot.
    pub fn name(self) -> &'static str {
        match self {
            OrdinationMethod::Pcoa => "PCoA",
            OrdinationMethod::Nmds => "NMDS",
            OrdinationMethod::DbRda => "db-RDA",
            OrdinationMethod::Cca => "CCA",
        }
    }

    /// The name in full, for a list to choose from.
    pub fn long_name(self) -> &'static str {
        match self {
            OrdinationMethod::Pcoa => "PCoA: principal coordinates",
            OrdinationMethod::Nmds => "NMDS: non-metric multidimensional scaling",
            OrdinationMethod::DbRda => "db-RDA: distance-based redundancy analysis",
            OrdinationMethod::Cca => "CCA: canonical correspondence analysis",
        }
    }

    /// The constrained method, for those that relate the samples to
    /// explanatory variables.
    pub fn constrained(self) -> Option<ConstrainedMethod> {
        match self {
            OrdinationMethod::DbRda => Some(ConstrainedMethod::DbRda),
            OrdinationMethod::Cca => Some(ConstrainedMethod::Cca),
            OrdinationMethod::Pcoa | OrdinationMethod::Nmds => None,
        }
    }

    /// Whether the method works on the distances between samples (CCA
    /// works on the abundances).
    pub fn uses_distance(self) -> bool {
        self != OrdinationMethod::Cca
    }
}

/// The explanatory variables of a constrained ordination for some samples:
/// which samples have a value for every variable, and the variables for
/// those samples.
#[derive(Debug, Clone, PartialEq)]
pub struct Explanatory {
    /// Indices of the samples kept, in order.
    pub kept: Vec<usize>,
    pub variables: Vec<Variable>,
    /// A note on the samples left out, if any were.
    pub note: Option<String>,
}

/// The metadata fields `fields` as explanatory variables of `samples`. A
/// field of numbers (as the colors of the ordination plots take it: an
/// occasional other value, such as "unknown", is then missing) is numeric;
/// any other is categorical. Samples without a value for every field are
/// left out.
pub fn explanatory_variables(
    metadata: &stamp_core::Metadata,
    fields: &[String],
    samples: &[String],
) -> Result<Explanatory, String> {
    use crate::ordination_style::{is_missing, is_numeric_field, number};
    if fields.is_empty() {
        return Err("Choose at least one explanatory variable".to_string());
    }
    let known = metadata.fields();
    // Each field's value for each sample: a number, a category, or none.
    let mut columns: Vec<Vec<Option<constrained::Values>>> = Vec::new();
    for field in fields {
        if !known.contains(field) {
            return Err(format!("The metadata has no field \"{field}\""));
        }
        let numeric = is_numeric_field(metadata, field);
        columns.push(
            samples
                .iter()
                .map(|s| {
                    let value = metadata.value(s, field).filter(|v| !is_missing(v))?;
                    if numeric {
                        number(value).map(|x| constrained::Values::Numbers(vec![x]))
                    } else {
                        Some(constrained::Values::Categories(vec![value
                            .trim()
                            .to_string()]))
                    }
                })
                .collect(),
        );
    }
    let kept: Vec<usize> = (0..samples.len())
        .filter(|&i| columns.iter().all(|column| column[i].is_some()))
        .collect();
    let left_out = samples.len() - kept.len();
    let variables = fields
        .iter()
        .zip(&columns)
        .map(|(field, column)| {
            let (mut numbers, mut categories) = (Vec::new(), Vec::new());
            for &i in &kept {
                match &column[i] {
                    Some(constrained::Values::Numbers(x)) => numbers.extend(x),
                    Some(constrained::Values::Categories(c)) => categories.extend(c.clone()),
                    None => {}
                }
            }
            Variable {
                name: field.clone(),
                values: if categories.is_empty() {
                    constrained::Values::Numbers(numbers)
                } else {
                    constrained::Values::Categories(categories)
                },
            }
        })
        .collect();
    let note = (left_out > 0).then(|| {
        format!(
            "{left_out} sample{} without a value for every variable left out",
            if left_out == 1 { "" } else { "s" }
        )
    });
    Ok(Explanatory {
        kept,
        variables,
        note,
    })
}

/// The samples of a community with their groups.
#[derive(Debug, Clone, PartialEq)]
pub struct Community {
    pub samples: Vec<String>,
    /// Group of each sample, as an index into `groups`.
    pub sample_groups: Vec<usize>,
    pub groups: Vec<String>,
    /// Color of each group; groups beyond the list use the default palette.
    pub group_colors: Vec<Color>,
    /// Marker of each group in the plots that give groups shapes; groups
    /// beyond the list take theirs by their place.
    pub group_markers: Vec<crate::axes::Marker>,
    /// What colors and shapes the samples of the ordination plots, if not
    /// only their groups. The community tests always compare the groups.
    pub styling: crate::ordination_style::Styling,
    /// The hierarchical level of the features, which the alpha diversity
    /// plot names on its axis (empty if not known).
    pub profile_level: String,
    pub table: CommunityTable,
}

impl Community {
    /// The community of some samples of a profile tree at a hierarchical
    /// level, with the treatment of unclassified features that the feature
    /// tests use, so that every analysis compares the same profiles.
    #[allow(clippy::too_many_arguments)]
    pub fn from_tree(
        tree: &ProfileTree,
        samples: &[String],
        profile_level: &str,
        unclassified: Unclassified,
        sample_groups: Vec<usize>,
        groups: Vec<String>,
        normalisation: Normalisation,
        rng: &mut StampRng,
    ) -> Result<Community, String> {
        let names: Vec<&str> = samples.iter().map(String::as_str).collect();
        let profile = tree
            .profile(&names, None, profile_level, unclassified)
            .map_err(|e| e.to_string())?;
        Ok(Community {
            samples: samples.to_vec(),
            sample_groups,
            groups,
            group_colors: Vec::new(),
            group_markers: Vec::new(),
            styling: Default::default(),
            profile_level: profile_level.to_string(),
            table: CommunityTable::new(&profile, normalisation, rng)?,
        })
    }

    pub fn group_color(&self, index: usize) -> Color {
        self.group_colors
            .get(index)
            .copied()
            .unwrap_or_else(|| group_color(index))
    }

    /// The samples of each group, as indices.
    /// The name of a group as a legend writes it: with the number of its
    /// samples after it, "Greenland (7)", if `with_size`.
    pub fn group_name(&self, group: usize, with_size: bool) -> String {
        let size = self.sample_groups.iter().filter(|&&g| g == group).count();
        crate::axes::group_label(
            self.groups.get(group).map_or("", String::as_str),
            None,
            with_size.then_some(size),
        )
    }

    fn members(&self) -> Vec<Vec<usize>> {
        (0..self.groups.len())
            .map(|group| {
                (0..self.samples.len())
                    .filter(|&s| self.sample_groups.get(s) == Some(&group))
                    .collect()
            })
            .collect()
    }

    /// A note on how the samples were made comparable, if they were rarefied.
    pub(crate) fn depth_note(&self) -> Option<String> {
        self.table
            .depth
            .map(|depth| rarefied_note(depth, self.table.empty_samples()))
    }
}

/// The note on samples rarefied to `depth` sequences, of which `empty` had
/// none, and so were left empty.
pub fn rarefied_note(depth: u64, empty: usize) -> String {
    match empty {
        0 => format!("Samples rarefied to {depth} sequences"),
        1 => format!("Samples rarefied to {depth} sequences (1 with none left empty)"),
        n => format!("Samples rarefied to {depth} sequences ({n} with none left empty)"),
    }
}

/// The value of an alpha diversity measure for each sample, in order.
pub fn alpha_values(community: &Community, metric: AlphaMetric) -> Vec<f64> {
    stamp_core::stats::community_analysis::alpha_values(&community.table, metric)
}

/// The test of the community analysis of `metric` between the community's
/// groups (with samples), adjusted for `covariates` (in the order of the
/// samples) if there are any. For paired or matched groups, `subjects`
/// gives the subject of each sample, and the test compares within them.
pub fn alpha_test(
    community: &Community,
    metric: AlphaMetric,
    covariates: &Covariates,
    settings: &CommunitySettings,
    subjects: Option<&[usize]>,
) -> DiversityResult {
    let design = CommunityDesign::Groups {
        field: String::new(),
        names: community.groups.clone(),
        of_sample: community.sample_groups.clone(),
        subjects: subjects.map(<[usize]>::to_vec),
    };
    diversity_test(
        metric,
        &alpha_values(community, metric),
        &design,
        covariates,
        settings,
    )
}

/// Box plot of an alpha diversity measure in each group, with the p-value
/// of the community analysis's test of a difference between the groups
/// (see [`alpha_test`]). For two paired groups (`subjects`, the samples of
/// each group listed pair by pair) the plot can join the pairs.
///
/// The p-value and the note that the samples were rarefied are the plot's
/// notes: `options.show_p_value` shows or hides both, and
/// `options.title_font_size` is their size.
pub fn alpha_plot(
    community: &Community,
    metric: AlphaMetric,
    covariates: &Covariates,
    settings: &CommunitySettings,
    subjects: Option<&[usize]>,
    options: &BoxOptions,
) -> Figure {
    let values = alpha_values(community, metric);
    if values.iter().any(|v| v.is_nan()) {
        return Figure::message(stamp_core::stats::community_analysis::CHAO1_NEEDS_COUNTS);
    }
    let kept: Vec<(usize, Vec<usize>)> = community
        .members()
        .into_iter()
        .enumerate()
        .filter(|(_, members)| !members.is_empty())
        .collect();
    let groups: Vec<Group> = kept
        .iter()
        .map(|(group, members)| Group {
            name: community.groups[*group].clone(),
            color: community.group_color(*group),
            samples: members
                .iter()
                .map(|&s| community.samples[s].clone())
                .collect(),
            values: members.iter().map(|&s| values[s]).collect(),
        })
        .collect();
    if groups.is_empty() {
        return Figure::message("No samples to show");
    }
    // Two groups of as many samples can be joined pair by pair.
    let pairable = groups.len() == 2 && groups[0].values.len() == groups[1].values.len();
    let test =
        (groups.len() >= 2).then(|| alpha_test(community, metric, covariates, settings, subjects));
    // Named, since nothing else on the plot says which test it is.
    let p_value = test.as_ref().map(|test| {
        if test.p_value.is_nan() {
            format!("{}: {}", test.test, test.note)
        } else {
            format!("{} ({})", format_p_value(test.p_value, -15), test.test)
        }
    });
    // The statistic of the test and its effect size, before its p-value.
    let statistics = test
        .as_ref()
        .filter(|test| !test.p_value.is_nan())
        .map_or(Vec::new(), DiversityResult::statistics);
    let comparisons = match &test {
        Some(test) if options.show_brackets => {
            alpha_comparisons(test, &kept, &values, settings, subjects)
        }
        _ => Vec::new(),
    };
    // The value axis names the measure and the level it is of ("Simpson
    // index (Genus)"). A title would only repeat it, so there is one only
    // to say that the samples were rarefied, which is one of the notes.
    let label = if community.profile_level.is_empty() {
        metric.name().to_string()
    } else {
        format!("{} ({})", metric.name(), community.profile_level)
    };
    let data = FeatureData {
        feature: community
            .depth_note()
            .filter(|_| options.show_p_value)
            .unwrap_or_default(),
        field: Field::Proportion,
        groups,
        p_value,
        // One test, of the groups' diversity: no correction applies.
        p_value_kind: None,
        statistics,
        value_label: Some(label),
        paired: subjects.is_some() && pairable,
        comparisons,
    };
    // The notes (the p-value, and the title that says the samples were
    // rarefied) have one switch and one size, that of the title.
    let options = &BoxOptions {
        show_title: true,
        p_value_font_size: options.title_font_size,
        ..options.clone()
    };
    feature_plots::box_plot(&data, options)
}

/// The pairs of groups of the alpha diversity plot, for its brackets: for
/// two groups, the diversity test itself (`test`, adjusted for covariates
/// or paired as it was run); for more, the post-hoc test that goes with the
/// chosen test ([`DiversityTest::post_hoc`]) on the samples' values
/// (`values`, in the order of the samples), compared within subjects for
/// matched groups. `kept` holds the groups shown, with their samples; the
/// pairs refer to them by position. Like the post-hoc brackets of the box
/// plot of a feature, those of more than two groups are not adjusted for
/// covariates.
fn alpha_comparisons(
    test: &DiversityResult,
    kept: &[(usize, Vec<usize>)],
    values: &[f64],
    settings: &CommunitySettings,
    subjects: Option<&[usize]>,
) -> Vec<feature_plots::PairComparison> {
    let comparison = |first: usize, second: usize, p_value: f64| feature_plots::PairComparison {
        first,
        second,
        p_value,
        text: format_p_value(p_value, -15),
    };
    if kept.len() == 2 {
        return vec![comparison(0, 1, test.p_value)];
    }
    // Matched groups list their samples subject by subject.
    let of_group: Vec<Vec<f64>> = kept
        .iter()
        .map(|(_, members)| {
            let mut members = members.clone();
            if let Some(subjects) = subjects {
                members.sort_by_key(|&s| subjects.get(s).copied().unwrap_or(usize::MAX));
            }
            members.iter().map(|&s| values[s]).collect()
        })
        .collect();
    let slices: Vec<&[f64]> = of_group.iter().map(Vec::as_slice).collect();
    // Plain names: the comparisons are matched to the groups by position.
    let names: Vec<String> = (0..kept.len()).map(|i| i.to_string()).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let post_hoc = settings.diversity_test.post_hoc(subjects.is_some());
    let Ok(result) = post_hoc.run(&slices, 0.95, &names) else {
        return Vec::new();
    };
    // The comparisons come pair by pair: 0-1, 0-2, ..., 1-2, ...
    let pairs = (0..kept.len()).flat_map(|i| (i + 1..kept.len()).map(move |j| (i, j)));
    pairs
        .zip(&result.comparisons)
        .map(|((first, second), c)| {
            let PostHocP::Value(p_value) = c.p_value;
            comparison(first, second, p_value)
        })
        .collect()
}

/// An alpha diversity measure of each sample against a number known for
/// each (`values[i]` for sample `i`), with their correlation as the
/// community analysis tests it (adjusted for `covariates`, in the order of
/// the samples, if there are any): what [`correlation_plot::plot`] draws.
/// The samples are colored by the community's groups if it has more than
/// one. `Err` holds a message for the plot.
pub fn alpha_correlation(
    community: &Community,
    metric: AlphaMetric,
    field: &str,
    values: &[f64],
    covariates: &Covariates,
    settings: &CommunitySettings,
) -> Result<correlation_plot::Data, String> {
    let diversity = alpha_values(community, metric);
    if diversity.iter().any(|v| v.is_nan()) {
        return Err(stamp_core::stats::community_analysis::CHAO1_NEEDS_COUNTS.to_string());
    }
    let pairs: (Vec<f64>, Vec<f64>) = values
        .iter()
        .zip(&diversity)
        .filter(|(v, _)| v.is_finite())
        .map(|(&v, &d)| (v, d))
        .unzip();
    let design = CommunityDesign::Numeric {
        field: field.to_string(),
        values: pairs.0.clone(),
    };
    // Samples without a number take no part, nor any adjustment.
    let none = Covariates::none();
    let used = if pairs.0.len() == values.len() {
        covariates
    } else {
        &none
    };
    let test = diversity_test(metric, &pairs.1, &design, used, settings);
    let statistics = match (test.statistic, test.p_value.is_nan()) {
        (Some((name, coefficient)), false) => {
            let name = match name {
                "rho" => "Spearman rho".to_string(),
                "r" => "Pearson r".to_string(),
                other => {
                    let mut name = other.to_string();
                    if let Some(first) = name.get_mut(..1) {
                        first.make_ascii_uppercase();
                    }
                    name
                }
            };
            let adjusted = if used.is_empty() {
                String::new()
            } else {
                format!(", adjusted for {}", used.names().join(", "))
            };
            format!(
                "{name} = {}, {} (n = {}){adjusted}",
                format_fixed(coefficient, 3),
                p_is(test.p_value),
                pairs.0.len()
            )
        }
        _ => "No correlation: too few samples, or values that do not vary".to_string(),
    };
    let grouped = community.groups.len() > 1;
    Ok(correlation_plot::Data {
        feature: match community.depth_note() {
            Some(note) => format!("{} ({})", metric.name(), note.to_lowercase()),
            None => metric.name().to_string(),
        },
        field: field.to_string(),
        points: community
            .samples
            .iter()
            .zip(values)
            .zip(&diversity)
            .enumerate()
            .map(
                |(i, ((sample, &value), &diversity))| correlation_plot::Point {
                    sample: sample.clone(),
                    value,
                    percent: diversity,
                    group: grouped.then(|| community.sample_groups[i]),
                },
            )
            .collect(),
        groups: if grouped {
            community.groups.clone()
        } else {
            Vec::new()
        },
        group_colors: if grouped {
            (0..community.groups.len())
                .map(|g| community.group_color(g))
                .collect()
        } else {
            Vec::new()
        },
        group_markers: if grouped {
            community.group_markers.clone()
        } else {
            Vec::new()
        },
        statistics: Some(statistics),
        value_label: Some(metric.name().to_string()),
    })
}

pub use stamp_core::stats::community::permanova_r2;

/// The outcome of a test of all the groups as a line of text. PERMANOVA
/// also gives R squared, the size of the difference its p-value is about.
pub fn groups_test_line(test: &GroupsTest) -> String {
    let line = groups_test_summary(test);
    if test.result.statistic.is_nan() || test.result.refused.is_some() {
        line
    } else {
        format!("{line} ({} permutations)", test.result.permutations)
    }
}

/// [`groups_test_line`] without the number of permutations, for where that
/// number is shown beside it (the Statistics panel).
pub fn groups_test_summary(test: &GroupsTest) -> String {
    let (name, result) = (test.test.name(), &test.result);
    if let Some(refusal) = result.refused {
        // The data are not suitable for the test (it says why).
        refusal.to_string()
    } else if result.statistic.is_nan() {
        format!("{name}: needs at least two groups")
    } else {
        let size = test
            .r2
            .map(|r2| format!(", R\u{b2} = {}", format_fixed(r2, 3)))
            .unwrap_or_default();
        format!(
            "{name}: {} = {}{size}, {}",
            test.test.statistic_name(),
            format_fixed(result.statistic, 3),
            p_is(result.p_value),
        )
    }
}

/// The pairwise PERMANOVA of community results, with the groups named.
pub fn pairwise_permanova(results: &CommunityResults) -> Vec<Pairwise> {
    results
        .pairwise
        .iter()
        .filter(|p| p.test == stamp_core::stats::community::CommunityTest::Permanova)
        .map(|p| Pairwise {
            first: results.groups[p.first].clone(),
            second: results.groups[p.second].clone(),
            statistic: p.result.statistic,
            p_value: p.result.p_value,
            p_value_corrected: p.p_value_corrected,
            refused: p.result.refused,
        })
        .collect()
}

/// The lines an ordination plot shows for the community tests: PERMANOVA,
/// ANOSIM and PERMDISP of all the groups, then the pairwise PERMANOVA, and
/// the multi-factor PERMANOVA if there are covariates.
pub fn community_test_lines(results: &CommunityResults) -> Vec<String> {
    let mut lines: Vec<String> = results.tests.iter().map(groups_test_line).collect();
    if let (Some(subjects), false) = (results.subjects, results.tests.is_empty()) {
        lines.push(format!(
            "Paired: the samples were permuted within each of the {subjects} subjects"
        ));
    }
    lines.extend(pairwise_notes(&pairwise_permanova(results)));
    // Samples along a numeric field: the Mantel test.
    if let Some(mantel) = &results.mantel {
        lines.push(if mantel.statistic.is_nan() {
            format!(
                "Mantel test against {}: undefined, the distances do not vary",
                crate::axes::field_label(&results.field)
            )
        } else {
            format!(
                "Mantel test against {}: {} = {}, {} ({} permutations)",
                crate::axes::field_label(&results.field),
                results.settings.correlation.coefficient_name(),
                format_fixed(mantel.statistic, 3),
                p_is(mantel.p_value),
                mantel.permutations
            )
        });
    }
    match &results.model {
        Some(Err(refusal)) => lines.push(refusal.clone()),
        Some(Ok(model)) => {
            for term in &model.terms {
                let label = stamp_core::stats::community_analysis::marginal_label(term);
                lines.push(if term.statistic.is_nan() {
                    format!("PERMANOVA of {label}: adds nothing to the other variables")
                } else {
                    format!(
                        "PERMANOVA of {label}: pseudo-F = {}, R\u{b2} = {}, {}",
                        format_fixed(term.statistic, 3),
                        format_fixed(term.r2, 3),
                        p_is(term.p_value)
                    )
                });
            }
        }
        None => {}
    }
    lines
}

/// The line of the distance box plot: PERMDISP, which tests whether the
/// groups differ in how far their samples lie from their centre.
pub fn permdisp_line(results: &CommunityResults) -> Option<String> {
    results
        .groups_test(stamp_core::stats::community::CommunityTest::Permdisp)
        .map(groups_test_line)
}

/// The p-value the distance box plot shows, of PERMDISP, named: "0.003
/// (PERMDISP)". Kept short, beside the plot's title.
pub fn permdisp_p_value(results: &CommunityResults) -> Option<String> {
    let test = results.groups_test(stamp_core::stats::community::CommunityTest::Permdisp)?;
    (!test.result.statistic.is_nan())
        .then(|| format!("{} (PERMDISP)", format_p_value(test.result.p_value, -15)))
}

/// Axes of an ordination kept for its plot.
const PLOTTED_AXES: usize = 3;

/// What an ordination plot of a community shows, apart from how it looks:
/// the slow part of drawing it, kept by the window so that changing the
/// colors, shapes or sizes does not compute it again.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// Coordinates of each sample on the first (up to three) axes.
    pub positions: Vec<Vec<f64>>,
    /// Share of the variation of every axis (`NaN` for NMDS, two axes).
    pub variance_fractions: Vec<f64>,
    /// The names of the plotted axes.
    pub axis_names: Vec<String>,
    /// The explanatory variables of a constrained ordination.
    pub biplot: ordination_plot::Biplot,
    /// Notes above the plot: the distance, rarefying, the NMDS stress, and
    /// what the variables of a constrained ordination explain.
    pub notes: Vec<String>,
    /// The outcome of the permutation tests of a constrained ordination,
    /// if they were run.
    pub tests: Option<Vec<String>>,
}

/// PERMANOVA between two of the groups.
#[derive(Debug, Clone, PartialEq)]
pub struct Pairwise {
    pub first: String,
    pub second: String,
    /// The pseudo-F ratio; `NaN` if the two groups have too few samples,
    /// or the test was refused.
    pub statistic: f64,
    pub p_value: f64,
    /// Corrected for the number of pairs by Holm's method.
    pub p_value_corrected: f64,
    /// Why the test was refused, if it was: the samples of the two groups
    /// do not vary within them
    /// ([`stamp_core::stats::community::PERMANOVA_NO_RESIDUAL`]), or each
    /// group is a single sample
    /// ([`stamp_core::stats::community::PERMANOVA_ONE_SAMPLE_EACH`]).
    pub refused: Option<&'static str>,
}

/// Pairs of groups beyond which a plot counts those that differ instead of
/// listing each.
const LISTED_PAIRS: usize = 6;

impl Pairwise {
    /// "A vs B: pseudo-F = 3.21, p = 0.012".
    pub fn line(&self) -> String {
        if let Some(refusal) = self.refused {
            let why = if refusal == stamp_core::stats::community::PERMANOVA_ONE_SAMPLE_EACH {
                "each group is a single sample"
            } else {
                "the samples do not vary within the groups"
            };
            format!("{} vs {}: cannot be run, {why}", self.first, self.second)
        } else if self.statistic.is_nan() {
            format!("{} vs {}: too few samples", self.first, self.second)
        } else {
            format!(
                "{} vs {}: pseudo-F = {}, {}",
                self.first,
                self.second,
                format_fixed(self.statistic, 3),
                p_is(self.p_value_corrected)
            )
        }
    }
}

/// The lines a plot shows for the pairwise tests: each pair if they are
/// few, and otherwise how many differ.
pub fn pairwise_notes(pairwise: &[Pairwise]) -> Vec<String> {
    const HEADING: &str = "Pairwise PERMANOVA (Holm-corrected p-values)";
    if pairwise.is_empty() {
        Vec::new()
    } else if pairwise.len() <= LISTED_PAIRS {
        std::iter::once(format!("{HEADING}:"))
            .chain(pairwise.iter().map(Pairwise::line))
            .collect()
    } else {
        let differ = pairwise
            .iter()
            .filter(|p| p.p_value_corrected <= 0.05)
            .count();
        vec![format!(
            "{HEADING}: {differ} of {} pairs of groups differ (p \u{2264} 0.05)",
            pairwise.len()
        )]
    }
}

/// The note on the distance and on rarefying.
fn distance_note(community: &Community, distance: Distance) -> String {
    match community.depth_note() {
        Some(note) => format!("{} distance. {note}.", distance.name()),
        None => format!("{} distance", distance.name()),
    }
}

/// The principal coordinates of a community by a distance. `Err` holds a
/// message for the plot.
pub fn pcoa_layout(community: &Community, distance: Distance) -> Result<Layout, String> {
    let matrix = community.table.distances(distance);
    pcoa_of(community, distance, &matrix)
}

/// The PCoA layout from the distances.
fn pcoa_of(
    community: &Community,
    distance: Distance,
    matrix: &DistanceMatrix,
) -> Result<Layout, String> {
    let Some(ordination) = pcoa_leading(matrix, PLOTTED_AXES) else {
        return Err(
            "Degenerate PCoA plot: the samples are all the same by this distance".to_string(),
        );
    };
    Ok(pcoa_result(community, distance, ordination))
}

/// Principal coordinates plot of the samples by a distance, with `tests`
/// (lines from [`community_test_lines`]) written above it.
pub fn pcoa_plot(
    community: &Community,
    distance: Distance,
    tests: Option<&[String]>,
    options: &ordination_plot::Options,
) -> Figure {
    match pcoa_layout(community, distance) {
        Ok(layout) => draw_pcoa(community, &layout, tests, options),
        Err(message) => Figure::message(&message),
    }
}

/// The notes above an unconstrained ordination: the layout's, then the
/// community tests, which compare the groups whatever colors the samples.
fn with_tests(community: &Community, layout: &Layout, tests: Option<&[String]>) -> Vec<String> {
    let mut notes = layout.notes.clone();
    if let Some(tests) = tests {
        notes.extend(tests.iter().cloned());
        // Said only of tests that compare groups (not of the Mantel test of
        // samples along a variable).
        if tests.iter().any(|line| line.starts_with("PERMANOVA"))
            && community.styling.color != crate::ordination_style::SampleColors::Group
        {
            notes.push(format!(
                "The tests compare the groups of {}, not the colors",
                community.styling.group_label()
            ));
        }
    }
    notes
}

/// The PCoA plot of a community from its [`pcoa_layout`], with `tests`
/// written above it.
pub fn draw_pcoa(
    community: &Community,
    layout: &Layout,
    tests: Option<&[String]>,
    options: &ordination_plot::Options,
) -> Figure {
    let data = ordination_data(community);
    let notes = with_tests(community, layout, tests);
    ordination_plot::plot_ordination(
        &data,
        &layout.positions,
        &layout.variance_fractions,
        &layout.axis_names,
        &notes,
        &layout.biplot,
        options,
    )
}

/// The NMDS layout of a community by a distance, in two dimensions, with
/// its stress. `Err` holds a message for the plot.
pub fn nmds_layout(community: &Community, distance: Distance) -> Result<Layout, String> {
    let matrix = community.table.distances(distance);
    nmds_result(community, distance, nmds(&matrix, 2))
}

/// The layout from an NMDS, or the message if there is none.
fn nmds_result(
    community: &Community,
    distance: Distance,
    layout: Option<stamp_core::stats::diversity::Nmds>,
) -> Result<Layout, String> {
    let Some(layout) = layout else {
        return Err(
            "Degenerate NMDS plot: it needs three samples that are not all the same".to_string(),
        );
    };
    let quality = match layout.stress {
        s if s < 0.05 => "excellent",
        s if s < 0.1 => "good",
        s if s < 0.2 => "fair",
        _ => "poor",
    };
    Ok(Layout {
        positions: layout.positions,
        variance_fractions: vec![f64::NAN, f64::NAN],
        axis_names: ordination_plot::numbered_axes("NMDS", 2),
        biplot: Default::default(),
        notes: vec![
            distance_note(community, distance),
            format!("Stress = {:.3} ({quality})", layout.stress),
        ],
        tests: None,
    })
}

/// Non-metric multidimensional scaling plot of the samples by a distance,
/// in two dimensions, with its stress.
pub fn nmds_plot(
    community: &Community,
    distance: Distance,
    options: &ordination_plot::Options,
) -> Figure {
    match nmds_layout(community, distance) {
        Ok(layout) => draw_nmds(community, &layout, None, options),
        Err(message) => Figure::message(&message),
    }
}

/// The NMDS plot of a community from its [`nmds_layout`], with `tests`
/// written above it.
pub fn draw_nmds(
    community: &Community,
    layout: &Layout,
    tests: Option<&[String]>,
    options: &ordination_plot::Options,
) -> Figure {
    let data = ordination_data(community);
    let notes = with_tests(community, layout, tests);
    let options = ordination_plot::Options {
        show_pc3_vs_pc2: false,
        show_pc1_vs_pc3: false,
        ..options.clone()
    };
    ordination_plot::plot_ordination(
        &data,
        &layout.positions,
        &layout.variance_fractions,
        &layout.axis_names,
        &notes,
        &layout.biplot,
        &options,
    )
}

/// A constrained ordination of a community on some explanatory variables
/// (db-RDA of the distances, or CCA of the abundances), with its
/// permutation tests if `tests` gives their number and the random numbers
/// for them. `Err` holds a message for the plot.
pub fn constrained_layout(
    community: &Community,
    distance: Distance,
    method: ConstrainedMethod,
    variables: &[Variable],
    tests: Option<(usize, &mut StampRng)>,
) -> Result<Layout, String> {
    let model = match method {
        ConstrainedMethod::DbRda => constrained::db_rda(
            &community.table.distances(distance),
            variables,
            PLOTTED_AXES,
        ),
        ConstrainedMethod::Cca => {
            let (model, left_out) = fit_cca(community, variables)?;
            let tests = tests.map(|(permutations, rng)| model.tests(permutations, rng));
            return Ok(with_left_out(
                constrained_result(community, distance, &model.ordination, tests.as_ref(), &[]),
                &left_out,
            ));
        }
    }?;
    let tests = tests.map(|(permutations, rng)| model.tests(permutations, rng));
    Ok(constrained_result(
        community,
        distance,
        &model.ordination,
        tests.as_ref(),
        &[],
    ))
}

/// CCA of a community's abundances on `variables` (one value for each of
/// its samples), with the samples it leaves out. CCA weighs each sample by
/// its total and works on its proportions, so a sample with nothing in any
/// feature has no place in it (vegan refuses the whole analysis); it is
/// left out of the fit and its tests, as samples without a value for
/// every variable are.
fn fit_cca(
    community: &Community,
    variables: &[Variable],
) -> Result<(ConstrainedModel, Vec<usize>), String> {
    let abundances = &community.table.abundances;
    let (kept, left_out): (Vec<usize>, Vec<usize>) =
        (0..abundances.len()).partition(|&s| abundances[s].sum() > 0.0);
    let table: Vec<Vec<f64>> = kept.iter().map(|&s| abundances[s].to_vec()).collect();
    if left_out.is_empty() {
        return constrained::cca(&table, variables, PLOTTED_AXES).map(|model| (model, left_out));
    }
    let variables: Vec<Variable> = variables
        .iter()
        .map(|variable| Variable {
            name: variable.name.clone(),
            values: match &variable.values {
                constrained::Values::Numbers(x) => constrained::Values::Numbers(
                    kept.iter().filter_map(|&s| x.get(s).copied()).collect(),
                ),
                constrained::Values::Categories(c) => constrained::Values::Categories(
                    kept.iter().filter_map(|&s| c.get(s).cloned()).collect(),
                ),
            },
        })
        .collect();
    constrained::cca(&table, &variables, PLOTTED_AXES).map(|model| (model, left_out))
}

/// A layout fitted without the samples `left_out` (indices into all of
/// them, in order), as one of all the samples: those left out have no
/// position (`NaN`), which the plot does not draw, and a note says so.
fn with_left_out(mut layout: Layout, left_out: &[usize]) -> Layout {
    if left_out.is_empty() {
        return layout;
    }
    let axes = layout.positions.first().map_or(0, Vec::len);
    for &s in left_out {
        layout.positions.insert(s, vec![f64::NAN; axes]);
    }
    let n = left_out.len();
    layout.notes.insert(
        0,
        format!(
            "{n} sample{} with nothing in any feature left out",
            if n == 1 { "" } else { "s" }
        ),
    );
    layout
}

/// The variables of a model joined for a note: "pH + Temp + Site".
fn joined_names(variables: &[String]) -> String {
    variables.join(" + ")
}

/// The line of a permutation test of a constrained ordination.
fn constrained_test_line(test: &ConstrainedTest, explained_of: &str) -> String {
    // The share the whole model explains is said on the line before.
    let (name, share) = if test.name.is_empty() {
        ("Model".to_string(), String::new())
    } else {
        (
            format!("{} given the others", test.name),
            format!("{:.1}% of the {explained_of}, ", test.explained * 100.0),
        )
    };
    if test.statistic.is_nan() {
        return format!("{name}: adds nothing to the other variables");
    }
    format!(
        "{name}: {share}pseudo-F = {}, {} ({} permutations)",
        format_fixed(test.statistic, 3),
        p_is(test.p_value),
        test.permutations
    )
}

/// The layout of a constrained ordination: its axes, the variables drawn
/// over the samples, and the notes and tests above it.
fn constrained_result(
    community: &Community,
    distance: Distance,
    ordination: &ConstrainedOrdination,
    tests: Option<&Result<ConstrainedTests, String>>,
    notes: &[String],
) -> Layout {
    let explained_of = match ordination.method {
        ConstrainedMethod::DbRda => "variation",
        ConstrainedMethod::Cca => "inertia",
    };
    let mut lines: Vec<String> = notes.to_vec();
    lines.push(match ordination.method {
        ConstrainedMethod::DbRda => {
            let base = format!("db-RDA of {} distances", distance.name());
            match community.depth_note() {
                Some(note) => format!("{base}. {note}."),
                None => base,
            }
        }
        ConstrainedMethod::Cca => {
            let base = "CCA of the abundances (samples weighted by their totals)".to_string();
            match community.depth_note() {
                Some(note) => format!("{base}. {note}."),
                None => base,
            }
        }
    });
    let adjusted = ordination
        .adjusted
        .map(|r| format!(" (adjusted R\u{b2} = {})", format_fixed(r, 3)))
        .unwrap_or_default();
    lines.push(format!(
        "{} explain {:.1}% of the {explained_of}{adjusted}",
        joined_names(&ordination.variables),
        ordination.explained * 100.0
    ));
    // Tests refused for the data say why, in their place.
    let test_lines = tests.map(|tests| match tests {
        Ok(tests) => std::iter::once(&tests.overall)
            .chain(&tests.variables)
            .map(|t| constrained_test_line(t, explained_of))
            .collect(),
        Err(refusal) => vec![refusal.clone()],
    });
    let axis_names = &ordination.axis_names;
    let correlations = |values: &[f64]| -> String {
        values
            .iter()
            .zip(axis_names)
            .take(ordination.constrained_axes)
            .map(|(r, axis)| format!("{r:.2} with {axis}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let categorical: Vec<&String> = {
        let mut v: Vec<&String> = ordination.centroids.iter().map(|c| &c.variable).collect();
        v.dedup();
        v
    };
    let biplot = ordination_plot::Biplot {
        arrows: ordination
            .arrows
            .iter()
            .map(|a| ordination_plot::BiplotItem {
                name: a.name.clone(),
                position: a.position.clone(),
                tooltip: format!("{}\nCorrelation {}", a.name, correlations(&a.correlations)),
            })
            .collect(),
        centroids: ordination
            .centroids
            .iter()
            .map(|c| ordination_plot::BiplotItem {
                name: if categorical.len() > 1 {
                    format!("{}: {}", c.variable, c.category)
                } else {
                    c.category.clone()
                },
                position: c.position.clone(),
                tooltip: format!("{} = {}\nCentroid of its samples", c.variable, c.category),
            })
            .collect(),
    };
    Layout {
        positions: ordination.positions.clone(),
        variance_fractions: ordination.axis_fractions.clone(),
        axis_names: ordination.axis_names.clone(),
        biplot,
        notes: lines,
        tests: test_lines,
    }
}

/// The plot of a constrained ordination from its [`constrained_layout`].
pub fn draw_constrained(
    community: &Community,
    layout: &Layout,
    options: &ordination_plot::Options,
) -> Figure {
    let data = ordination_data(community);
    let mut notes = layout.notes.clone();
    if let Some(tests) = &layout.tests {
        notes.extend(tests.iter().cloned());
    }
    if layout.variance_fractions.len().min(layout.axis_names.len()) < 2 {
        // No plot of a single direction (variables that fit two groups of
        // identical samples exactly), but what its tests say, a refusal
        // included.
        let mut lines =
            vec!["Degenerate plot: the samples vary along a single direction.".to_string()];
        for test in layout.tests.iter().flatten() {
            lines.extend(crate::text::wrap(test, 8.0, 5.5 * 72.0));
        }
        return Figure::message(&lines.join("\n"));
    }
    ordination_plot::plot_ordination(
        &data,
        &layout.positions,
        &layout.variance_fractions,
        &layout.axis_names,
        &notes,
        &layout.biplot,
        options,
    )
}

/// The samples of a community as an ordination plot wants them.
fn ordination_data(community: &Community) -> ordination_plot::Data {
    ordination_plot::Data {
        samples: community
            .samples
            .iter()
            .zip(&community.sample_groups)
            .map(|(name, &group)| ordination_plot::Sample {
                name: name.clone(),
                group,
            })
            .collect(),
        groups: community.groups.clone(),
        group_colors: community.group_colors.clone(),
        group_markers: community.group_markers.clone(),
        styling: community.styling.clone(),
    }
}

/// The Mantel test between the distances of a community and the
/// differences of a number known for each sample (`values`, in the order of
/// the community's samples), drawn as one point per pair of samples.
#[allow(clippy::too_many_arguments)]
pub fn mantel_plot(
    community: &Community,
    values: &[f64],
    field: &str,
    distance: Distance,
    method: CorrelationMethod,
    permutations: usize,
    rng: &mut StampRng,
    options: &correlation_plot::Options,
) -> Figure {
    let n = community.samples.len();
    if values.len() != n || n < 3 {
        return Figure::message("The Mantel test needs at least three samples");
    }
    let matrix = community.table.distances(distance);
    let differences = differences_of(values);
    let test = mantel(&differences, &matrix, method, permutations, rng);
    draw_mantel(
        community,
        field,
        distance,
        method,
        &matrix,
        &differences,
        Some(&test),
        options,
    )
}

/// The differences between the values of every pair of samples, as a
/// matrix of distances.
pub fn differences_of(values: &[f64]) -> DistanceMatrix {
    DistanceMatrix::from_fn(values.len(), |i, j| (values[i] - values[j]).abs())
}

/// The Mantel plot of a community from its distances (`matrix`), the
/// differences of the numeric field and the outcome of the test, as the
/// community analysis finds it (`None` while it is computed). Only the
/// samples and the rarefying depth of the community's table are used.
#[allow(clippy::too_many_arguments)]
pub fn draw_mantel(
    community: &Community,
    field: &str,
    distance: Distance,
    method: CorrelationMethod,
    matrix: &DistanceMatrix,
    differences: &DistanceMatrix,
    test: Option<&PermutationTest>,
    options: &correlation_plot::Options,
) -> Figure {
    let n = community.samples.len();
    if matrix.size() != n || n < 3 {
        return Figure::message("The Mantel test needs at least three samples");
    }
    let label = format!("{} distance", distance.name());
    let mut statistics = match test {
        None => "Mantel test: running...".to_string(),
        Some(test) if test.statistic.is_nan() => {
            "Mantel test: undefined, the distances do not vary".to_string()
        }
        Some(test) => {
            format!(
                "Mantel test: {} = {}, {} ({} permutations)",
                method.coefficient_name(),
                format_fixed(test.statistic, 3),
                p_is(test.p_value),
                test.permutations
            )
        }
    };
    if let Some(note) = community.depth_note() {
        statistics.push_str(&format!(". {note}"));
    }
    let data = correlation_plot::Data {
        feature: format!(
            "{label} against difference in {}",
            crate::axes::field_label(field)
        ),
        field: format!("Difference in {}", crate::axes::field_label(field)),
        points: (0..n)
            .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
            .map(|(i, j)| correlation_plot::Point {
                sample: format!("{} : {}", community.samples[i], community.samples[j]),
                value: differences.get(i, j),
                percent: matrix.get(i, j),
                group: None,
            })
            .collect(),
        groups: Vec::new(),
        group_colors: Vec::new(),
        group_markers: Vec::new(),
        statistics: Some(statistics),
        value_label: Some(label),
    };
    // Each point is a pair of samples, not one.
    let mut figure = correlation_plot::plot_pairs(&data, options);
    figure.regions_not_samples();
    figure
}

/// Color of the distances between samples of different groups.
const BETWEEN_COLOR: Color = Color::rgb(190, 190, 190);

/// Box plot of the distances between samples of the same group, group by
/// group, and between samples of different groups.
pub fn distance_box_plot(
    community: &Community,
    distance: Distance,
    options: &BoxOptions,
) -> Figure {
    let matrix = community.table.distances(distance);
    draw_distance_box(
        community,
        distance,
        &matrix,
        None,
        DistanceBoxes::Both,
        options,
    )
}

/// Which distances the distance box plot shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum DistanceBoxes {
    /// A box for the distances within each group and one for those between
    /// samples of different groups.
    #[default]
    Both,
    /// Only the distances within each group.
    Within,
    /// Only the distances between samples of different groups.
    Between,
}

impl DistanceBoxes {
    pub const ALL: [DistanceBoxes; 3] = [
        DistanceBoxes::Both,
        DistanceBoxes::Within,
        DistanceBoxes::Between,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DistanceBoxes::Both => "Within and between groups",
            DistanceBoxes::Within => "Within groups",
            DistanceBoxes::Between => "Between groups",
        }
    }
}

/// The distance box plot of a community from its distances, as a
/// [`CommunityRun`] finds them, with the PERMDISP p-value of the community
/// analysis ([`permdisp_p_value`]) if it is given. Only the samples, groups
/// and rarefying depth of the community's table are used.
pub fn draw_distance_box(
    community: &Community,
    distance: Distance,
    matrix: &DistanceMatrix,
    permdisp: Option<String>,
    boxes: DistanceBoxes,
    options: &BoxOptions,
) -> Figure {
    if matrix.size() != community.samples.len() {
        return Figure::message("Distances need at least two samples");
    }
    let pair = |a: usize, b: usize| format!("{} : {}", community.samples[a], community.samples[b]);
    let members = community.members();
    let mut groups: Vec<Group> = members
        .iter()
        .enumerate()
        .filter(|(_, members)| members.len() >= 2)
        .map(|(group, members)| {
            let pairs: Vec<(usize, usize)> = members
                .iter()
                .enumerate()
                .flat_map(|(i, &a)| members[i + 1..].iter().map(move |&b| (a, b)))
                .collect();
            Group {
                // The title says these are distances within the group; the
                // bare name keeps the labels of neighbouring boxes apart.
                // The size of a group is the number of its samples, not of
                // the distances between them, which the box holds.
                name: crate::axes::group_label(
                    &community.groups[group],
                    options.truncate_names,
                    options.show_group_sizes.then_some(members.len()),
                ),
                color: community.group_color(group),
                samples: pairs.iter().map(|&(a, b)| pair(a, b)).collect(),
                values: pairs.iter().map(|&(a, b)| matrix.get(a, b)).collect(),
            }
        })
        .collect();
    let between: Vec<(usize, usize)> = (0..community.samples.len())
        .flat_map(|a| (a + 1..community.samples.len()).map(move |b| (a, b)))
        .filter(|&(a, b)| community.sample_groups[a] != community.sample_groups[b])
        .collect();
    if boxes == DistanceBoxes::Between {
        groups.clear();
    }
    if !between.is_empty() && boxes != DistanceBoxes::Within {
        groups.push(Group {
            name: "Between groups".to_string(),
            color: BETWEEN_COLOR,
            samples: between.iter().map(|&(a, b)| pair(a, b)).collect(),
            values: between.iter().map(|&(a, b)| matrix.get(a, b)).collect(),
        });
    }
    if groups.is_empty() {
        return Figure::message("Distances need at least two samples");
    }
    let label = format!("{} distance", distance.name());
    let data = FeatureData {
        // Kept short: long titles are cut off.
        feature: match community.table.depth {
            Some(depth) => format!("{label} (rarefied to {depth})"),
            None => match boxes {
                DistanceBoxes::Both => format!("{label} within and between groups"),
                DistanceBoxes::Within => format!("{label} within groups"),
                DistanceBoxes::Between => format!("{label} between groups"),
            },
        },
        field: Field::Proportion,
        groups,
        p_value: permdisp,
        p_value_kind: None,
        statistics: Vec::new(),
        value_label: Some(label),
        paired: false,
        comparisons: Vec::new(),
    };
    // A point is a pair of samples, not one. The names are already as
    // they are to be written.
    let options = &BoxOptions {
        truncate_names: None,
        show_group_sizes: false,
        ..options.clone()
    };
    let mut figure = feature_plots::box_plot(&data, options);
    figure.regions_not_samples();
    figure
}

/// What a slow community calculation reports before each piece of work:
/// what it is doing (for example "PERMANOVA"), and how many of how many
/// pieces of that are done (a total of zero when it cannot be told).
pub type StagePace<'a> = &'a mut dyn FnMut(&str, usize, usize) -> Control;

/// The slow part of a community plot, computed by a [`CommunityRun`].
#[derive(Debug, Clone, PartialEq)]
pub enum CommunityJob {
    /// The PCoA layout.
    Pcoa,
    /// The NMDS layout, from the PCoA layout and this many random starts
    /// (usually [`stamp_core::stats::diversity::NMDS_RANDOM_STARTS`]).
    Nmds { random_starts: usize },
    /// A constrained ordination on some explanatory variables (a value for
    /// each sample of the community), with its permutation tests if this
    /// gives their number. `notes` are written above the plot first (for
    /// example, the samples left out for want of a value).
    Constrained {
        method: ConstrainedMethod,
        variables: Vec<Variable>,
        tests: Option<usize>,
        notes: Vec<String>,
    },
    /// The distances alone (the distance box and Mantel plots).
    Distances,
}

/// What a [`CommunityRun`] finds.
#[derive(Debug, Clone, PartialEq)]
pub enum CommunityOutput {
    Layout(Result<Layout, String>),
    Distances(DistanceMatrix),
}

/// The slow part of a community plot (distances, ordination, the
/// permutation tests of a constrained ordination), carried out a piece at a
/// time, so that whatever runs it can show what it is doing, attend to other
/// things in between, or give up. The outcome does not depend on where it
/// pauses. The PCoA itself, and the PCoA that NMDS starts from, are one
/// piece each.
pub struct CommunityRun {
    community: Community,
    distance: Distance,
    rng: StampRng,
    job: CommunityJob,
    distances: DistanceRun,
    stage: Option<Stage>,
}

enum Stage {
    /// The distances, waiting for the principal coordinates.
    Pcoa(DistanceMatrix),
    /// The distances of a db-RDA, waiting to be fitted.
    DbRda(DistanceMatrix),
    Constrained {
        model: Box<ConstrainedModel>,
        run: Option<ConstrainedTestRun>,
        /// The samples of the community the model leaves out.
        left_out: Vec<usize>,
    },
    Nmds(DistanceMatrix, NmdsRun),
}

impl CommunityRun {
    /// The `job` for `community` by `distance`, drawing random numbers
    /// (for the permutations) from `rng`.
    pub fn new(
        community: Community,
        distance: Distance,
        job: CommunityJob,
        rng: StampRng,
    ) -> CommunityRun {
        let distances = community.table.distance_run(distance);
        CommunityRun {
            community,
            distance,
            rng,
            job,
            distances,
            stage: None,
        }
    }

    /// The community the run is for.
    pub fn community(&self) -> &Community {
        &self.community
    }

    /// The depth the samples were rarefied to, if they were.
    pub fn depth(&self) -> Option<u64> {
        self.community.table.depth
    }

    /// Carry the work further. `pace` is asked before each piece.
    pub fn advance(&mut self, pace: StagePace<'_>) -> Step<CommunityOutput> {
        let (community, distance) = (&self.community, self.distance);
        if self.stage.is_none() {
            if let CommunityJob::Constrained {
                method: ConstrainedMethod::Cca,
                variables,
                tests,
                ..
            } = &self.job
            {
                // CCA works on the abundances, not on distances.
                match pace("Fitting the CCA", 0, 0) {
                    Control::Continue => {}
                    Control::Pause => return Step::Paused,
                    Control::Cancel => return Step::Cancelled,
                }
                match fit_cca(community, variables) {
                    Ok((model, left_out)) => {
                        self.stage = Some(Stage::Constrained {
                            run: tests.map(|n| model.test_run(n)),
                            model: Box::new(model),
                            left_out,
                        })
                    }
                    Err(message) => return Step::Done(CommunityOutput::Layout(Err(message))),
                }
            }
        }
        if self.stage.is_none() {
            let label = format!("Computing {} distances", distance.name());
            let matrix = match self
                .distances
                .advance(&mut |done, total| pace(&label, done, total))
            {
                Step::Done(matrix) => matrix,
                Step::Paused => return Step::Paused,
                Step::Cancelled => return Step::Cancelled,
            };
            self.stage = Some(match &self.job {
                CommunityJob::Pcoa => Stage::Pcoa(matrix),
                CommunityJob::Nmds { random_starts } => {
                    Stage::Nmds(matrix, NmdsRun::with_starts(2, *random_starts))
                }
                CommunityJob::Constrained { .. } => Stage::DbRda(matrix),
                CommunityJob::Distances => return Step::Done(CommunityOutput::Distances(matrix)),
            });
        }
        if let Some(Stage::DbRda(matrix)) = &self.stage {
            match pace("Fitting the db-RDA", 0, 0) {
                Control::Continue => {}
                Control::Pause => return Step::Paused,
                Control::Cancel => return Step::Cancelled,
            }
            let CommunityJob::Constrained {
                variables, tests, ..
            } = &self.job
            else {
                unreachable!("a db-RDA stage comes from a constrained job");
            };
            match constrained::db_rda(matrix, variables, PLOTTED_AXES) {
                Ok(model) => {
                    self.stage = Some(Stage::Constrained {
                        run: tests.map(|n| model.test_run(n)),
                        model: Box::new(model),
                        left_out: Vec::new(),
                    })
                }
                Err(message) => return Step::Done(CommunityOutput::Layout(Err(message))),
            }
        }
        let Some(stage) = self.stage.as_mut() else {
            unreachable!("the stage was set above");
        };
        match stage {
            Stage::Pcoa(matrix) => {
                match pace("Finding the principal coordinates", 0, 0) {
                    Control::Continue => {}
                    Control::Pause => return Step::Paused,
                    Control::Cancel => return Step::Cancelled,
                }
                Step::Done(CommunityOutput::Layout(pcoa_of(
                    community, distance, matrix,
                )))
            }
            Stage::DbRda(_) => unreachable!("fitted above"),
            Stage::Constrained {
                model,
                run,
                left_out,
            } => {
                let tests = match run {
                    Some(run) => match run.advance(&mut self.rng, pace) {
                        Step::Done(tests) => Some(tests),
                        Step::Paused => return Step::Paused,
                        Step::Cancelled => return Step::Cancelled,
                    },
                    None => None,
                };
                let CommunityJob::Constrained { notes, .. } = &self.job else {
                    unreachable!("a constrained stage comes from a constrained job");
                };
                Step::Done(CommunityOutput::Layout(Ok(with_left_out(
                    constrained_result(
                        community,
                        distance,
                        &model.ordination,
                        tests.as_ref(),
                        notes,
                    ),
                    left_out,
                ))))
            }
            Stage::Nmds(matrix, run) => {
                let per_start = NmdsRun::iterations_per_start();
                match run.advance(matrix, &mut |done, total| {
                    if done == 0 {
                        pace("Arranging the samples by NMDS", 0, 0)
                    } else {
                        // Counted in starts, as each start stops when
                        // its stress no longer falls, usually long before
                        // its most iterations.
                        pace("NMDS starts", done / per_start, total / per_start)
                    }
                }) {
                    Step::Done(layout) => Step::Done(CommunityOutput::Layout(nmds_result(
                        community, distance, layout,
                    ))),
                    Step::Paused => Step::Paused,
                    Step::Cancelled => Step::Cancelled,
                }
            }
        }
    }
}

/// The PCoA layout from the principal coordinates.
fn pcoa_result(community: &Community, distance: Distance, ordination: Ordination) -> Layout {
    Layout {
        positions: ordination
            .positions
            .into_iter()
            .map(|mut row| {
                row.truncate(PLOTTED_AXES);
                row
            })
            .collect(),
        axis_names: ordination_plot::numbered_axes(
            "PCo",
            ordination.variance_fractions.len().min(PLOTTED_AXES),
        ),
        variance_fractions: ordination.variance_fractions,
        biplot: Default::default(),
        notes: vec![distance_note(community, distance)],
        tests: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::{ItemKind, Shape};

    #[test]
    fn p_values_of_the_community_tests_are_written_as_values_or_bounds() {
        assert_eq!(p_is(0.012), "p = 0.012");
        assert_eq!(p_is(0.0), "p < 1e-15");
    }
    use stamp_core::stats::community_analysis::DiversityTest;
    use stamp_core::stats::post_hoc::PostHocTest;
    use stamp_core::stats::rng_from_seed;

    fn settings(test: DiversityTest) -> CommunitySettings {
        CommunitySettings {
            diversity_test: test,
            permutations: 99,
            ..Default::default()
        }
    }

    /// The community analysis of a community's groups, with the settings'
    /// distance and permutations.
    fn results(community: &Community, permutations: usize, seed: u64) -> CommunityResults {
        stamp_core::stats::community_analysis::community_analysis(
            &community.table,
            CommunityDesign::groups(
                "Group",
                community.groups.clone(),
                community.sample_groups.clone(),
            ),
            Covariates::none(),
            CommunitySettings {
                permutations,
                ..Default::default()
            },
            rng_from_seed(seed),
        )
    }

    #[test]
    fn the_alpha_diversity_plot_runs_the_community_test() {
        let community = community(Normalisation::Proportions);
        let values = alpha_values(&community, AlphaMetric::Shannon);
        for (test, name) in [
            (DiversityTest::Rank, "Mann-Whitney U test"),
            (DiversityTest::Means, "t-test (equal variance)"),
            (DiversityTest::Welch, "Welch's t-test"),
        ] {
            let result = alpha_test(
                &community,
                AlphaMetric::Shannon,
                &Covariates::none(),
                &settings(test),
                None,
            );
            assert_eq!(result.test, name);
            let expected = test
                .two_groups()
                .p_values(&values[..3], &values[3..])
                .unwrap()
                .1;
            assert_eq!(result.p_value, expected);
            // The plot names the test it ran.
            let figure = alpha_plot(
                &community,
                AlphaMetric::Shannon,
                &Covariates::none(),
                &settings(test),
                None,
                &BoxOptions::default(),
            );
            assert!(
                texts(&figure)
                    .iter()
                    .any(|t| t.ends_with(&format!("({name})"))),
                "{:?}",
                texts(&figure)
            );
        }
    }

    /// Two groups of three samples that differ, at genus level, with the
    /// unclassified genus used only for calculating proportions (what
    /// STAMP starts with).
    fn community(normalisation: Normalisation) -> Community {
        community_with(normalisation, Unclassified::ProportionsOnly)
    }

    fn community_with(normalisation: Normalisation, unclassified: Unclassified) -> Community {
        let spf = "Phylum\tGenus\tA1\tA2\tA3\tB1\tB2\tB3\n\
            P1\ta\t50\t45\t55\t5\t8\t4\n\
            P1\tb\t30\t35\t25\t10\t12\t9\n\
            P1\tunclassified\t10\t5\t0\t20\t10\t5\n\
            P2\tc\t15\t10\t20\t60\t55\t70\n\
            P2\td\t4\t0\t6\t20\t25\t15\n\
            P2\te\t1\t0\t0\t5\t0\t2\n";
        let tree = ProfileTree::read(spf).unwrap();
        let samples: Vec<String> = ["A1", "A2", "A3", "B1", "B2", "B3"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        Community::from_tree(
            &tree,
            &samples,
            "Genus",
            unclassified,
            vec![0, 0, 0, 1, 1, 1],
            vec!["A".into(), "B".into()],
            normalisation,
            &mut rng_from_seed(1),
        )
        .unwrap()
    }

    /// A plot that leaves out samples without a number tests them without
    /// the covariates, and does not say it adjusted for them.
    #[test]
    fn alpha_correlation_names_only_the_covariates_it_used() {
        let community = community(Normalisation::Proportions);
        let metadata = "Sample\tAge\nA1\t30\nA2\t41\nA3\t35\nB1\t52\nB2\t47\nB3\t60\n";
        let tree =
            ProfileTree::read("Genus\tA1\tA2\tA3\tB1\tB2\tB3\na\t1\t1\t1\t1\t1\t1\n").unwrap();
        let (metadata, _) = stamp_core::Metadata::read(metadata, &tree).unwrap();
        let covariates =
            Covariates::from_metadata(&metadata, &["Age".to_string()], &community.samples).unwrap();
        let statistics = |values: &[f64]| {
            alpha_correlation(
                &community,
                AlphaMetric::Shannon,
                "pH",
                values,
                &covariates,
                &settings(DiversityTest::Rank),
            )
            .unwrap()
            .statistics
            .unwrap()
        };
        let all = statistics(&[5.0, 6.1, 5.5, 7.2, 6.8, 7.9]);
        assert!(all.ends_with(", adjusted for Age"), "{all}");
        let some = statistics(&[5.0, 6.1, f64::NAN, 7.2, 6.8, 7.9]);
        assert!(!some.contains("adjusted"), "{some}");
        assert!(some.contains("(n = 5)"), "{some}");
    }

    /// Samples that do not vary within their groups: PERMANOVA and
    /// PERMDISP say why they were not run where their results would be,
    /// ANOSIM is run; db-RDA and CCA of the groups are drawn, and say why
    /// they are not tested.
    #[test]
    fn tests_refused_for_the_data_say_why() {
        let spf = "Phylum\tGenus\tA1\tA2\tA3\tB1\tB2\tB3\n\
            P1\ta\t50\t50\t50\t5\t5\t5\n\
            P1\tb\t30\t30\t30\t10\t10\t10\n\
            P2\tc\t15\t15\t15\t60\t60\t60\n";
        let tree = ProfileTree::read(spf).unwrap();
        let samples: Vec<String> = ["A1", "A2", "A3", "B1", "B2", "B3"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let community = Community::from_tree(
            &tree,
            &samples,
            "Genus",
            Unclassified::ProportionsOnly,
            vec![0, 0, 0, 1, 1, 1],
            vec!["A".into(), "B".into()],
            Normalisation::Proportions,
            &mut rng_from_seed(1),
        )
        .unwrap();
        let lines = community_test_lines(&results(&community, 99, 3));
        assert_eq!(
            lines[0],
            stamp_core::stats::community::PERMANOVA_NO_RESIDUAL
        );
        assert!(
            lines[1].starts_with("ANOSIM: R = 1.000, p = "),
            "{}",
            lines[1]
        );
        assert_eq!(
            lines[2],
            stamp_core::stats::community::PERMDISP_NO_VARIATION
        );
        let groups = [Variable {
            name: "Group".to_string(),
            values: constrained::Values::Categories(
                ["A", "A", "A", "B", "B", "B"].map(String::from).to_vec(),
            ),
        }];
        for (method, refusal) in [
            (
                ConstrainedMethod::DbRda,
                "The db-RDA cannot be tested: Group accounts for all the variation among the \
                 samples, so there is no residual variation to test it against.",
            ),
            (
                ConstrainedMethod::Cca,
                "The CCA cannot be tested: Group accounts for all the inertia (the variation \
                 in composition) among the samples, so there is no residual variation to test \
                 it against.",
            ),
        ] {
            let layout = constrained_layout(
                &community,
                Distance::BrayCurtis,
                method,
                &groups,
                Some((99, &mut rng_from_seed(1))),
            )
            .unwrap();
            assert_eq!(layout.tests, Some(vec![refusal.to_string()]));
            let figure = draw_constrained(&community, &layout, &Default::default());
            // Two groups of identical samples vary along a single
            // direction, which is no plot; the refusal is shown instead,
            // wrapped to the figure.
            let shown = texts(&figure);
            assert!(shown[0].starts_with("Degenerate plot"), "{shown:?}");
            assert_eq!(shown[1..].join(" "), refusal);
        }
        // Three groups of identical samples: a plot of two directions, the
        // refusal above it, wrapped to its width.
        let spf = "Phylum\tGenus\tA1\tA2\tB1\tB2\tC1\tC2\n\
            P1\ta\t50\t50\t5\t5\t20\t20\n\
            P1\tb\t30\t30\t10\t10\t40\t40\n\
            P2\tc\t15\t15\t60\t60\t10\t10\n";
        let tree = ProfileTree::read(spf).unwrap();
        let samples: Vec<String> = ["A1", "A2", "B1", "B2", "C1", "C2"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let community = Community::from_tree(
            &tree,
            &samples,
            "Genus",
            Unclassified::ProportionsOnly,
            vec![0, 0, 1, 1, 2, 2],
            vec!["A".into(), "B".into(), "C".into()],
            Normalisation::Proportions,
            &mut rng_from_seed(1),
        )
        .unwrap();
        let groups = [Variable {
            name: "Group".to_string(),
            values: constrained::Values::Categories(
                ["A", "A", "B", "B", "C", "C"].map(String::from).to_vec(),
            ),
        }];
        let layout = constrained_layout(
            &community,
            Distance::BrayCurtis,
            ConstrainedMethod::DbRda,
            &groups,
            Some((99, &mut rng_from_seed(1))),
        )
        .unwrap();
        let refusal = layout.tests.as_ref().unwrap()[0].clone();
        assert!(
            refusal.starts_with("The db-RDA cannot be tested"),
            "{refusal}"
        );
        let options = ordination_plot::Options {
            width: 5.0,
            ..Default::default()
        };
        let shown = texts(&draw_constrained(&community, &layout, &options));
        assert!(
            shown.len() > 3 && !shown[0].starts_with("Degenerate"),
            "{shown:?}"
        );
        let at = shown
            .iter()
            .position(|t| refusal.starts_with(t.as_str()))
            .unwrap_or_else(|| panic!("{shown:?}"));
        assert!(shown[at] != refusal && shown[at..].join(" ").starts_with(&refusal));
    }

    fn texts(figure: &Figure) -> Vec<String> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn alpha_diversity_by_group() {
        let community = community(Normalisation::Proportions);
        // The unclassified sequences of a sample, used only for calculating
        // proportions, count as one category (A3 has none).
        assert_eq!(
            alpha_values(&community, AlphaMetric::Observed),
            [6.0, 4.0, 4.0, 6.0, 5.0, 6.0]
        );
        // Removed, they are not counted; retained or pooled, they are the
        // one unclassified genus of this profile.
        let observed = |unclassified| {
            let community = community_with(Normalisation::Proportions, unclassified);
            alpha_values(&community, AlphaMetric::Observed)
        };
        assert_eq!(
            observed(Unclassified::Remove),
            [5.0, 3.0, 4.0, 5.0, 4.0, 5.0]
        );
        assert_eq!(observed(Unclassified::Pool), observed(Unclassified::Retain));
        assert_eq!(observed(Unclassified::Pool), [6.0, 4.0, 4.0, 6.0, 5.0, 6.0]);
        // The distances between samples follow the treatment too.
        let first = |unclassified| {
            community_with(Normalisation::Proportions, unclassified)
                .table
                .distances(Distance::BrayCurtis)
                .get(0, 3)
        };
        let all = Unclassified::ALL.map(first);
        assert!(all.iter().all(|d| (0.0..1.0).contains(d)));
        assert!((first(Unclassified::Remove) - first(Unclassified::ProportionsOnly)).abs() > 1e-6);
        assert!((first(Unclassified::Pool) - first(Unclassified::Remove)).abs() > 1e-6);
        let figure = alpha_plot(
            &community,
            AlphaMetric::Shannon,
            &Covariates::none(),
            &settings(DiversityTest::Rank),
            None,
            &BoxOptions::default(),
        );
        let texts = texts(&figure);
        // The value axis names the measure and the profile level.
        for expected in ["Shannon index (Genus)", "A", "B"] {
            assert!(
                texts.iter().any(|t| t == expected),
                "missing {expected} in {texts:?}"
            );
        }
        // No title repeats it: the measure is written once, and nothing
        // is drawn empty.
        assert_eq!(texts.iter().filter(|t| t.contains("Shannon")).count(), 1);
        assert!(texts.iter().all(|t| !t.is_empty()));
        // With the points drawn, each is its sample's.
        let points = alpha_plot(
            &community,
            AlphaMetric::Shannon,
            &Covariates::none(),
            &settings(DiversityTest::Rank),
            None,
            &BoxOptions {
                show_points: true,
                ..BoxOptions::default()
            },
        );
        let mut samples: Vec<&str> = points
            .regions
            .iter()
            .filter(|r| r.kind == ItemKind::Sample)
            .map(|r| r.item.as_str())
            .collect();
        samples.sort_unstable();
        assert_eq!(samples, community.samples);
        // Without a level, the measure alone.
        let mut unnamed = community.clone();
        unnamed.profile_level.clear();
        let figure = alpha_plot(
            &unnamed,
            AlphaMetric::Shannon,
            &Covariates::none(),
            &settings(DiversityTest::Rank),
            None,
            &BoxOptions::default(),
        );
        assert!(self::texts(&figure).iter().any(|t| t == "Shannon index"));
        // Rarefied to the 95 sequences of A2, the plot says so, and no sample
        // has more than that.
        let rarefied = self::community(Normalisation::Rarefy);
        assert_eq!(rarefied.table.depth, Some(95));
        assert!(rarefied
            .table
            .abundances
            .iter()
            .all(|sample| sample.iter().sum::<f64>() <= 95.0));
        // The title is only the note that the samples were rarefied.
        let figure = alpha_plot(
            &rarefied,
            AlphaMetric::Chao1,
            &Covariates::none(),
            &settings(DiversityTest::Rank),
            None,
            &BoxOptions::default(),
        );
        let texts = self::texts(&figure);
        assert!(texts
            .iter()
            .any(|t| t == "Samples rarefied to 95 sequences"));
        assert_eq!(texts.iter().filter(|t| t.contains("Chao1")).count(), 1);
        assert!(texts.iter().any(|t| t.starts_with("p = ")), "{texts:?}");
        // Without the notes above the plot, neither that nor the p-value.
        let bare = alpha_plot(
            &rarefied,
            AlphaMetric::Chao1,
            &Covariates::none(),
            &settings(DiversityTest::Rank),
            None,
            &BoxOptions {
                show_p_value: false,
                ..BoxOptions::default()
            },
        );
        let without = self::texts(&bare);
        assert!(
            !without
                .iter()
                .any(|t| t.contains("rarefied") || t.starts_with("p = ")),
            "{without:?}"
        );
        assert_eq!(without.len(), texts.len() - 2);
        assert_eq!(bare.regions.len(), figure.regions.len());
    }

    /// Three groups of three samples whose diversity differs.
    fn three_groups() -> Community {
        let spf = "Genus\tA1\tA2\tA3\tB1\tB2\tB3\tC1\tC2\tC3\n\
            a\t90\t85\t95\t40\t30\t45\t10\t12\t9\n\
            b\t5\t10\t3\t30\t35\t25\t30\t28\t31\n\
            c\t3\t4\t1\t20\t25\t20\t30\t30\t30\n\
            d\t2\t1\t1\t10\t10\t10\t30\t30\t30\n";
        let tree = ProfileTree::read(spf).unwrap();
        let samples: Vec<String> = tree.sample_names().to_vec();
        Community::from_tree(
            &tree,
            &samples,
            "Genus",
            Unclassified::ProportionsOnly,
            vec![0, 0, 0, 1, 1, 1, 2, 2, 2],
            vec!["A".into(), "B".into(), "C".into()],
            Normalisation::Proportions,
            &mut rng_from_seed(1),
        )
        .unwrap()
    }

    /// The texts of a figure that are p-values of brackets, as written.
    fn bracket_texts(figure: &Figure, expected: &[f64]) -> Vec<String> {
        let texts = texts(figure);
        expected
            .iter()
            .map(|&p| format_p_value(p, -15))
            .filter(|p| texts.contains(p))
            .collect()
    }

    #[test]
    fn alpha_diversity_brackets_compare_pairs_of_groups() {
        let brackets = BoxOptions {
            show_brackets: true,
            bracket_level: 1.0,
            ..BoxOptions::default()
        };
        // Two groups: one bracket, with the p-value of the diversity test.
        let two = community(Normalisation::Proportions);
        let test = alpha_test(
            &two,
            AlphaMetric::Shannon,
            &Covariates::none(),
            &settings(DiversityTest::Means),
            None,
        );
        let figure = alpha_plot(
            &two,
            AlphaMetric::Shannon,
            &Covariates::none(),
            &settings(DiversityTest::Means),
            None,
            &brackets,
        );
        let written = format_p_value(test.p_value, -15);
        // Once in the p-value of the plot and once on the bracket.
        assert_eq!(
            texts(&figure)
                .iter()
                .filter(|t| t.contains(&written))
                .count(),
            2
        );
        // More groups: the post-hoc test that goes with each test.
        let three = three_groups();
        let values = alpha_values(&three, AlphaMetric::Shannon);
        let groups: Vec<&[f64]> = values.chunks(3).collect();
        for (test, post_hoc) in [
            (DiversityTest::Rank, PostHocTest::Dunn),
            (DiversityTest::Means, PostHocTest::TukeyKramer),
            (DiversityTest::Welch, PostHocTest::GamesHowell),
        ] {
            assert_eq!(test.post_hoc(false), post_hoc);
            let expected: Vec<f64> = post_hoc
                .run(&groups, 0.95, &["A", "B", "C"])
                .unwrap()
                .comparisons
                .iter()
                .map(|c| {
                    let PostHocP::Value(p) = c.p_value;
                    p
                })
                .collect();
            let figure = alpha_plot(
                &three,
                AlphaMetric::Shannon,
                &Covariates::none(),
                &settings(test),
                None,
                &brackets,
            );
            assert_eq!(
                bracket_texts(&figure, &expected).len(),
                3,
                "{test:?}: {expected:?} in {:?}",
                texts(&figure)
            );
            // At a stricter level, only the pairs at or below it.
            let level = expected.iter().copied().fold(f64::INFINITY, f64::min);
            let strict = alpha_plot(
                &three,
                AlphaMetric::Shannon,
                &Covariates::none(),
                &settings(test),
                None,
                &BoxOptions {
                    bracket_level: level,
                    ..brackets.clone()
                },
            );
            let kept = expected.iter().filter(|&&p| p <= level).count();
            assert!(kept < 3, "{test:?}: {expected:?}");
            let lines = |figure: &Figure| {
                figure
                    .shapes
                    .iter()
                    .filter(|s| matches!(s, Shape::Line { .. }))
                    .count()
            };
            assert!(lines(&strict) < lines(&figure), "{test:?}");
            // Without brackets, none.
            let none = alpha_plot(
                &three,
                AlphaMetric::Shannon,
                &Covariates::none(),
                &settings(test),
                None,
                &BoxOptions::default(),
            );
            assert!(lines(&none) < lines(&strict), "{test:?}");
        }
        // Matched groups: the Wilcoxon signed-rank test of each pair
        // (Holm), within subjects.
        let subjects = [0, 1, 2, 0, 1, 2, 0, 1, 2];
        assert_eq!(
            DiversityTest::Rank.post_hoc(true),
            PostHocTest::WilcoxonHolm
        );
        let expected: Vec<f64> = PostHocTest::WilcoxonHolm
            .run(&groups, 0.95, &["A", "B", "C"])
            .unwrap()
            .comparisons
            .iter()
            .map(|c| {
                let PostHocP::Value(p) = c.p_value;
                p
            })
            .collect();
        let figure = alpha_plot(
            &three,
            AlphaMetric::Shannon,
            &Covariates::none(),
            &settings(DiversityTest::Means),
            Some(&subjects),
            &brackets,
        );
        assert_eq!(
            bracket_texts(&figure, &expected).len(),
            3,
            "{expected:?} in {:?}",
            texts(&figure)
        );
    }

    /// CCA weighs samples by their totals, so a sample with nothing in any
    /// feature is left out of it, its tests and its plot, and a note says
    /// so; the other samples are placed as without it.
    #[test]
    fn cca_leaves_out_empty_samples() {
        let spf = "Phylum\tGenus\tA1\tA2\tE\tA3\tB1\tB2\tB3\n\
            P1\ta\t50\t45\t0\t55\t5\t8\t4\n\
            P1\tb\t30\t35\t0\t25\t10\t12\t9\n\
            P2\tc\t15\t10\t0\t20\t60\t55\t70\n\
            P2\td\t4\t0\t0\t6\t20\t25\t15\n";
        let tree = ProfileTree::read(spf).unwrap();
        let of = |names: &[&str], groups: Vec<usize>| {
            Community::from_tree(
                &tree,
                &names.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                "Genus",
                Unclassified::ProportionsOnly,
                groups,
                vec!["A".into(), "B".into()],
                Normalisation::Proportions,
                &mut rng_from_seed(1),
            )
            .unwrap()
        };
        let with = of(
            &["A1", "A2", "E", "A3", "B1", "B2", "B3"],
            vec![0, 0, 0, 0, 1, 1, 1],
        );
        let without = of(
            &["A1", "A2", "A3", "B1", "B2", "B3"],
            vec![0, 0, 0, 1, 1, 1],
        );
        let ph = |values: &[f64]| {
            vec![Variable {
                name: "pH".to_string(),
                values: constrained::Values::Numbers(values.to_vec()),
            }]
        };
        let layout = |community: &Community, variables: &[Variable]| {
            constrained_layout(
                community,
                Distance::BrayCurtis,
                ConstrainedMethod::Cca,
                variables,
                Some((99, &mut rng_from_seed(1))),
            )
            .unwrap()
        };
        let full = layout(&with, &ph(&[5.0, 5.4, 6.0, 4.8, 7.1, 6.8, 7.4]));
        let fewer = layout(&without, &ph(&[5.0, 5.4, 4.8, 7.1, 6.8, 7.4]));
        assert_eq!(full.positions.len(), 7);
        assert!(full.positions[2].iter().all(|x| x.is_nan()));
        let mut placed = full.positions.clone();
        placed.remove(2);
        assert_eq!(placed, fewer.positions);
        assert_eq!(full.tests, fewer.tests);
        assert_eq!(
            full.notes[0],
            "1 sample with nothing in any feature left out"
        );
        assert_eq!(full.notes[1..], fewer.notes[..]);
        // The plot leaves it out too: it draws the others as without it.
        let options = Default::default();
        let drawn = draw_constrained(&with, &full, &options);
        let texts = texts(&drawn);
        assert!(texts.iter().any(|t| t.contains("left out")), "{texts:?}");
        assert!(
            !texts.iter().any(|t| t.starts_with("Degenerate")),
            "{texts:?}"
        );
        let points = |figure: &Figure| {
            figure
                .regions
                .iter()
                .filter(|region| region.kind == ItemKind::Sample)
                .count()
        };
        assert!(!drawn
            .regions
            .iter()
            .any(|region| region.kind == ItemKind::Sample && region.item == "E"));
        assert_eq!(
            points(&drawn),
            points(&draw_constrained(&without, &fewer, &options))
        );
    }

    #[test]
    fn constrained_ordination_draws_the_variables_and_tests() {
        let community = community(Normalisation::Proportions);
        let variables = vec![
            Variable {
                name: "pH".to_string(),
                values: constrained::Values::Numbers(vec![5.0, 5.4, 4.8, 7.1, 6.8, 7.4]),
            },
            Variable {
                name: "Site".to_string(),
                values: constrained::Values::Categories(
                    ["x", "y", "x", "y", "x", "y"].map(String::from).to_vec(),
                ),
            },
        ];
        for method in [ConstrainedMethod::DbRda, ConstrainedMethod::Cca] {
            let mut rng = rng_from_seed(1);
            let layout = constrained_layout(
                &community,
                Distance::BrayCurtis,
                method,
                &variables,
                Some((99, &mut rng)),
            )
            .unwrap();
            let prefix = method.constrained_axis();
            assert_eq!(
                layout.axis_names[..2],
                [format!("{prefix}1"), format!("{prefix}2")]
            );
            // The third axis is the first unconstrained one.
            assert_eq!(
                layout.axis_names[2],
                format!("{}1", method.unconstrained_axis())
            );
            // The overall test and one per variable.
            assert_eq!(layout.tests.as_ref().unwrap().len(), 3);
            let figure = draw_constrained(&community, &layout, &Default::default());
            let texts = texts(&figure);
            assert!(
                texts.iter().any(|t| t.starts_with("pH + Site explain ")),
                "{texts:?}"
            );
            assert!(texts.iter().any(|t| t.starts_with("Model: ")));
            assert!(texts.iter().any(|t| t.starts_with("pH given the others: ")));
            for name in ["pH", "x", "y"] {
                assert!(texts.iter().any(|t| t == name), "missing {name}");
            }
            // The run gives the same layout, a piece at a time.
            let mut run = CommunityRun::new(
                community.clone(),
                Distance::BrayCurtis,
                CommunityJob::Constrained {
                    method,
                    variables: variables.clone(),
                    tests: Some(99),
                    notes: Vec::new(),
                },
                rng_from_seed(1),
            );
            let output = loop {
                if let Step::Done(output) = run.advance(&mut |_, _, _| Control::Continue) {
                    break output;
                }
            };
            assert_eq!(output, CommunityOutput::Layout(Ok(layout)));
        }
        // Too many variables for the samples is said on the plot.
        let names = Variable {
            name: "Sample".to_string(),
            values: constrained::Values::Categories(community.samples.clone()),
        };
        let error = constrained_layout(
            &community,
            Distance::BrayCurtis,
            ConstrainedMethod::DbRda,
            &[names],
            None,
        )
        .unwrap_err();
        assert!(
            error.starts_with(
                "The db-RDA cannot be run: with 6 samples, Sample leaves no residual \
                 degrees of freedom"
            ),
            "{error}"
        );
    }

    #[test]
    fn the_ordination_shows_every_pair_of_three_groups() {
        let mut community = community(Normalisation::Proportions);
        community.sample_groups = vec![0, 0, 1, 1, 2, 2];
        community.groups = vec!["A".into(), "B".into(), "C".into()];
        community.group_colors.clear();
        let three = results(&community, 99, 3);
        let pairwise = pairwise_permanova(&three);
        let pairs: Vec<(&str, &str)> = pairwise
            .iter()
            .map(|p| (p.first.as_str(), p.second.as_str()))
            .collect();
        assert_eq!(pairs, [("A", "B"), ("A", "C"), ("B", "C")]);
        let lines = community_test_lines(&three);
        assert!(lines[0].starts_with("PERMANOVA: pseudo-F = "), "{lines:?}");
        assert_eq!(lines[3], "Pairwise PERMANOVA (Holm-corrected p-values):");
        assert!(lines[4].starts_with("A vs B: pseudo-F = "), "{}", lines[4]);
        // Two groups have no pairs to list.
        let two = results(&self::community(Normalisation::Proportions), 99, 3);
        assert!(pairwise_permanova(&two).is_empty());
        assert_eq!(community_test_lines(&two).len(), 3);
        // Many pairs are counted, not listed.
        let many: Vec<Pairwise> = (0..10)
            .map(|i| Pairwise {
                first: "x".into(),
                second: "y".into(),
                statistic: 2.0,
                p_value: 0.01,
                p_value_corrected: if i < 3 { 0.02 } else { 0.5 },
                refused: None,
            })
            .collect();
        assert_eq!(
            pairwise_notes(&many),
            ["Pairwise PERMANOVA (Holm-corrected p-values): 3 of 10 pairs of groups differ (p \u{2264} 0.05)"]
        );
    }

    #[test]
    fn pcoa_separates_the_groups_and_shows_the_tests() {
        let community = community(Normalisation::Proportions);
        let lines = community_test_lines(&results(&community, 199, 3));
        let figure = pcoa_plot(
            &community,
            Distance::BrayCurtis,
            Some(&lines),
            &ordination_plot::Options {
                show_pc3_vs_pc2: false,
                show_pc1_vs_pc3: false,
                ..ordination_plot::Options::default()
            },
        );
        assert_eq!(figure.regions.len(), 6);
        // The first axis puts the three samples of A on one side.
        let x = |name: &str| figure.regions.iter().find(|r| r.item == name).unwrap().x;
        let (a, b) = (["A1", "A2", "A3"].map(x), ["B1", "B2", "B3"].map(x));
        let between = |v: f64, lo: f64, hi: f64| v >= lo && v <= hi;
        let (a_lo, a_hi) = (
            a.iter().copied().fold(f64::MAX, f64::min),
            a.iter().copied().fold(f64::MIN, f64::max),
        );
        assert!(b.iter().all(|&v| !between(v, a_lo, a_hi)));
        let texts = texts(&figure);
        assert!(texts.iter().any(|t| t.starts_with("PCo1 (")));
        assert!(texts.iter().any(|t| t == "Bray-Curtis distance"));
        for test in [
            "PERMANOVA: pseudo-F = ",
            "ANOSIM: R = 1.000, p = ",
            "PERMDISP: F = ",
        ] {
            assert!(
                texts.iter().any(|t| t.starts_with(test)),
                "missing {test} in {texts:?}"
            );
        }
        // PERMANOVA gives the size of the difference as well: the share of
        // the variation between the groups, which the pseudo-F implies.
        let line = texts.iter().find(|t| t.starts_with("PERMANOVA")).unwrap();
        let number = |after: &str| -> f64 {
            let rest = &line[line.find(after).unwrap() + after.len()..];
            rest.split([',', ' ']).next().unwrap().parse().unwrap()
        };
        let (f, r2) = (number("pseudo-F = "), number("R\u{b2} = "));
        assert!((r2 - permanova_r2(f, 6, 2)).abs() < 1e-3, "{line}");
        assert!(r2 > 0.5 && r2 < 1.0, "{line}");
        // Sums of squares 30 between 3 groups and 60 within, 12 samples:
        // F = (30 / 2) / (60 / 9) and R squared = 30 / 90.
        assert!((permanova_r2(2.25, 12, 3) - 1.0 / 3.0).abs() < 1e-12);
        assert!(texts
            .iter()
            .all(|t| !t.starts_with("ANOSIM") || !t.contains("R\u{b2}")));
        // Without tests only the distance is named.
        let plain = pcoa_plot(
            &community,
            Distance::Jaccard,
            None,
            &ordination_plot::Options::default(),
        );
        assert!(!self::texts(&plain)
            .iter()
            .any(|t| t.starts_with("PERMANOVA")));
        // The distance box plot shows PERMDISP.
        let tested = results(&community, 99, 3);
        let permdisp = permdisp_line(&tested).unwrap();
        assert!(permdisp.starts_with("PERMDISP: F = "), "{permdisp}");
        let p_value = permdisp_p_value(&tested).unwrap();
        let figure = draw_distance_box(
            &community,
            Distance::BrayCurtis,
            &tested.distances,
            Some(p_value),
            DistanceBoxes::Both,
            &BoxOptions::default(),
        );
        // Only the distances within groups, or only those between them.
        let boxes_of = |boxes: DistanceBoxes| -> Vec<String> {
            let figure = draw_distance_box(
                &community,
                Distance::BrayCurtis,
                &tested.distances,
                None,
                boxes,
                &BoxOptions::default(),
            );
            let mut items: Vec<String> = figure.regions.iter().map(|r| r.item.clone()).collect();
            items.dedup();
            items
        };
        let both = boxes_of(DistanceBoxes::Both);
        assert_eq!(both.last().map(String::as_str), Some("Between groups"));
        assert_eq!(boxes_of(DistanceBoxes::Between), ["Between groups"]);
        assert_eq!(boxes_of(DistanceBoxes::Within), both[..both.len() - 1]);
        assert!(
            self::texts(&figure)
                .iter()
                .any(|t| t.starts_with("p = ") && t.ends_with("(PERMDISP)")),
            "{:?}",
            self::texts(&figure)
        );
    }

    #[test]
    fn distances_within_and_between_groups() {
        let community = community(Normalisation::Proportions);
        let figure = distance_box_plot(&community, Distance::BrayCurtis, &BoxOptions::default());
        // The points are pairs of samples, not samples.
        let points = distance_box_plot(
            &community,
            Distance::BrayCurtis,
            &BoxOptions {
                show_points: true,
                ..BoxOptions::default()
            },
        );
        assert!(points.regions.iter().any(|r| r.item == "A1 : A2"));
        assert!(points.regions.iter().all(|r| r.kind == ItemKind::Feature));
        let texts = texts(&figure);
        for expected in ["A", "B", "Between groups", "Bray-Curtis distance"] {
            assert!(
                texts.iter().any(|t| t == expected),
                "missing {expected} in {texts:?}"
            );
        }
        // One sample cannot be compared with anything.
        let mut single = community.clone();
        single.samples.truncate(1);
        single.sample_groups.truncate(1);
        single.table.abundances.truncate(1);
        assert_eq!(
            distance_box_plot(&single, Distance::BrayCurtis, &BoxOptions::default())
                .shapes
                .len(),
            1
        );
    }

    #[test]
    fn nmds_and_mantel_plots() {
        let community = community(Normalisation::Proportions);
        let figure = nmds_plot(
            &community,
            Distance::BrayCurtis,
            &ordination_plot::Options::default(),
        );
        assert_eq!(figure.regions.len(), 6);
        // Each point is a sample, by name.
        for (region, sample) in figure.regions.iter().zip(&community.samples) {
            assert_eq!((&region.item, region.kind), (sample, ItemKind::Sample));
        }
        let shown = texts(&figure);
        assert!(
            shown.iter().any(|t| t.starts_with("Stress = ")),
            "{shown:?}"
        );
        assert!(shown.contains(&"NMDS1".to_string()) && shown.contains(&"NMDS2".to_string()));

        let values = [1.0, 2.0, 3.0, 10.0, 11.0, 12.0];
        let figure = mantel_plot(
            &community,
            &values,
            "Depth",
            Distance::BrayCurtis,
            CorrelationMethod::Spearman,
            99,
            &mut rng_from_seed(1),
            &correlation_plot::Options::default(),
        );
        // A point for each of the 15 pairs of samples.
        assert_eq!(figure.regions.len(), 15);
        let shown = texts(&figure);
        assert!(
            shown.iter().any(|t| t.starts_with("Mantel test: rho = 0.")),
            "{shown:?}"
        );
        assert!(shown.contains(&"Difference in Depth".to_string()));
        assert!(shown.contains(&"Bray-Curtis distance".to_string()));
        assert!(figure.regions[0].tooltip.contains("A1 : A2"));
        // Pairs of samples are not samples.
        assert!(figure.regions.iter().all(|r| r.kind == ItemKind::Feature));
        // Pairs at the same distance and difference are drawn as one point,
        // whose tooltip says how many pairs it stands for.
        let same = stamp_core::stats::diversity::DistanceMatrix::from_fn(6, |i, j| {
            if (i < 3) == (j < 3) {
                0.2
            } else {
                0.8
            }
        });
        let differences = differences_of(&[1.0, 1.0, 1.0, 5.0, 5.0, 5.0]);
        let merged = draw_mantel(
            &community,
            "Depth",
            Distance::BrayCurtis,
            CorrelationMethod::Spearman,
            &same,
            &differences,
            None,
            &correlation_plot::Options::default(),
        );
        // 6 pairs within the two sets of three, 9 between them.
        assert_eq!(merged.regions.len(), 2);
        let mut counts: Vec<&str> = merged
            .regions
            .iter()
            .map(|r| r.tooltip.lines().next().unwrap())
            .collect();
        counts.sort_unstable();
        assert_eq!(
            counts,
            [
                "6 pairs of samples at this point",
                "9 pairs of samples at this point"
            ]
        );
        let short = mantel_plot(
            &community,
            &values[..2],
            "Depth",
            Distance::BrayCurtis,
            CorrelationMethod::Pearson,
            9,
            &mut rng_from_seed(1),
            &correlation_plot::Options::default(),
        );
        assert!(short.regions.is_empty());
    }

    /// The slow part of the community plots, carried out a piece at a time
    /// and paused often, gives what the plots compute in one go, and says
    /// what it is doing as it goes.
    #[test]
    fn community_runs_give_the_same_wherever_they_pause() {
        let community = community(Normalisation::Proportions);
        let run_paused = |job: CommunityJob| {
            let mut run = CommunityRun::new(
                community.clone(),
                Distance::BrayCurtis,
                job,
                rng_from_seed(9),
            );
            let mut stages: Vec<String> = Vec::new();
            let mut calls = 0;
            loop {
                let step = run.advance(&mut |stage, done, total| {
                    assert!(total == 0 || done <= total);
                    if stages.last().map(String::as_str) != Some(stage) {
                        stages.push(stage.to_string());
                    }
                    calls += 1;
                    if calls % 2 == 0 {
                        Control::Pause
                    } else {
                        Control::Continue
                    }
                });
                match step {
                    Step::Done(output) => return (output, stages),
                    Step::Paused => {}
                    Step::Cancelled => panic!("cancelled"),
                }
            }
        };
        let (output, stages) = run_paused(CommunityJob::Pcoa);
        let whole = pcoa_layout(&community, Distance::BrayCurtis);
        assert_eq!(output, CommunityOutput::Layout(whole));
        assert_eq!(
            stages,
            [
                "Computing Bray-Curtis distances",
                "Finding the principal coordinates",
            ]
        );

        let (output, stages) = run_paused(CommunityJob::Nmds {
            random_starts: stamp_core::stats::diversity::NMDS_RANDOM_STARTS,
        });
        let whole = nmds_layout(&community, Distance::BrayCurtis);
        // Compared as text: the variance fractions of NMDS are NaN.
        assert_eq!(
            format!("{output:?}"),
            format!("{:?}", CommunityOutput::Layout(whole))
        );
        assert_eq!(stages[1], "Arranging the samples by NMDS");

        let (output, _) = run_paused(CommunityJob::Distances);
        let matrix = community.table.distances(Distance::BrayCurtis);
        assert_eq!(output, CommunityOutput::Distances(matrix.clone()));
    }

    #[test]
    fn the_distance_boxes_can_give_the_samples_of_their_groups() {
        let community = three_groups();
        let written = |show_group_sizes| {
            texts(&distance_box_plot(
                &community,
                Distance::BrayCurtis,
                &BoxOptions {
                    show_group_sizes,
                    ..BoxOptions::default()
                },
            ))
        };
        let plain = written(false);
        let sized = written(true);
        // The number of samples of a group, not of the distances in its box.
        for (g, name) in community.groups.iter().enumerate() {
            let size = community.sample_groups.iter().filter(|&&s| s == g).count();
            assert!(plain.contains(name), "{plain:?}");
            assert!(sized.contains(&format!("{name} ({size})")), "{sized:?}");
        }
        assert!(sized.contains(&"Between groups".to_string()), "{sized:?}");
    }
}
