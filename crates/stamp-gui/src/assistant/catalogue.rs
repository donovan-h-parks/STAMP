//! What each plot shows and the forms it takes, as `list_plots` tells a
//! model, and the names people use for them.
//!
//! Several things a person would call a plot are, in STAMP, a setting of
//! another plot: a violin plot is the box plot with another style, a PCoA
//! the ordination plot with a method. A model that reads only the names of
//! the plots concludes that STAMP cannot draw them. Each such form is
//! listed here with the options that give it, and can be asked for by name
//! (`show_plot {"plot": "violin plot"}`).
//!
//! The options of each form are checked against the plot settings by a
//! test, so that renaming a setting cannot leave one behind.

use crate::plots::PlotKind;
use crate::session::Mode;

/// A form of a plot chosen by its options.
pub struct Form {
    /// What people call it; the first is how it is listed.
    pub names: &'static [&'static str],
    /// What it draws, to follow the name in a list.
    pub what: &'static str,
    /// The options that give it, as JSON for `show_plot`.
    pub options: &'static str,
}

/// What `list_plots` says of a plot.
pub struct About {
    /// What the plot shows, in a sentence.
    pub shows: &'static str,
    /// Other names for the plot as a whole.
    pub also_called: &'static [&'static str],
    pub forms: &'static [Form],
}

/// What the plot `kind` shows in the analysis `mode`.
pub fn about(mode: Mode, kind: PlotKind) -> About {
    let plain = |shows| About {
        shows,
        also_called: &[],
        forms: &[],
    };
    match kind {
        PlotKind::ExtendedErrorBar => About {
            shows: "STAMP's main results plot. For every feature that passes the filters: \
                    its proportion in each sample or group (bars), beside the difference \
                    between the two with its confidence interval, and the p-value.",
            also_called: &["error bar plot", "extended error bar"],
            forms: &[],
        },
        PlotKind::Bar if mode == Mode::TwoSamples => About {
            shows: "A statistic of every feature as bars: sequences, proportions, p-values \
                    or effect size (stat_bar.field).",
            also_called: &["bar chart"],
            forms: &[],
        },
        PlotKind::Bar => About {
            shows: "The selected feature in every sample, a bar each, coloured by group, \
                    with a line at each group's mean.",
            also_called: &["bar chart"],
            forms: &[],
        },
        PlotKind::Box => About {
            shows: "The distribution of the selected feature in each group, as \
                    box-and-whisker plots, violins or a point for every sample; one \
                    feature or several. Also: box_plot.show_points draws the samples over \
                    the boxes, show_brackets the p-value of each pair of groups, show_pairs \
                    joins paired samples, horizontal lays the plot on its side.",
            also_called: &["boxplot"],
            forms: &[
                Form {
                    names: &[
                        "box-and-whisker plot",
                        "box and whisker",
                        "box-and-whiskers plot",
                        "whisker plot",
                    ],
                    what: "boxes with whiskers (as it starts)",
                    options: r#"{"box_plot": {"style": "Box"}}"#,
                },
                Form {
                    names: &["violin plot", "violin", "violins"],
                    what: "violins in place of the boxes",
                    options: r#"{"box_plot": {"style": "Violin"}}"#,
                },
                Form {
                    names: &[
                        "beeswarm plot",
                        "beeswarm",
                        "swarm plot",
                        "swarm",
                        "strip plot",
                    ],
                    what: "every sample a point",
                    options: r#"{"box_plot": {"style": "Swarm"}}"#,
                },
                Form {
                    names: &["box plot of several features"],
                    what: "the most significant features side by side (box_feature_count \
                           of them; or box_features \"Listed\" with their names in \
                           box_feature_list, one per line)",
                    options: r#"{"box_features": "MostSignificant"}"#,
                },
                Form {
                    names: &["box plot panels"],
                    what: "several features, a panel each",
                    options: r#"{"box_features": "MostSignificant", "box_plot": {"layout": "Panels"}}"#,
                },
            ],
        },
        PlotKind::ProfileBar => plain(
            "The proportions of the most abundant features in the two samples, side by \
             side, with confidence intervals.",
        ),
        PlotKind::Scatter => plain(
            "Each feature as a point: its proportion in the first sample or group against \
             the second.",
        ),
        PlotKind::SequenceHistogram => {
            plain("How many features have each number of sequences, in each sample.")
        }
        PlotKind::PValueHistogram => plain(
            "The number of features with p-values in each range (corrected or not: \
             p_value_histogram_corrected).",
        ),
        PlotKind::MultipleComparison => plain(
            "Three views of the multiple test correction: corrected p-values, corrected \
             against uncorrected, and the number of features significant at each threshold.",
        ),
        PlotKind::Heatmap => About {
            shows: "Proportions of features (rows) as colours, a column for each sample, \
                    rows and columns clustered with their trees along the edges.",
            also_called: &["clustered heatmap", "heat map", "heatmap of samples"],
            forms: &[],
        },
        PlotKind::GroupHeatmap => About {
            shows: "The heatmap with a column for each group in place of each sample: the \
                    mean, median, maximum or prevalence of each feature in the group \
                    (group_heatmap_summary.statistic).",
            also_called: &["group heatmap", "heatmap by group"],
            forms: &[],
        },
        PlotKind::PostHoc => plain(
            "Every pair of groups compared for the selected feature: mean proportions, the \
             difference with its confidence interval, and the p-value.",
        ),
        PlotKind::Rarefaction => About {
            shows: "The number of features expected had fewer sequences been read; needs \
                    counts.",
            also_called: &["rarefaction curve", "rarefaction plot"],
            forms: &[
                Form {
                    names: &["rarefaction curves of samples"],
                    what: "a curve for each sample (as it starts)",
                    options: r#"{"rarefaction": {"curves": "Samples"}}"#,
                },
                Form {
                    names: &["rarefaction curves of groups"],
                    what: "a curve for each group, its samples pooled (or \
                           \"GroupsAccumulated\": features found as samples are added)",
                    options: r#"{"rarefaction": {"curves": "GroupsPooled"}}"#,
                },
            ],
        },
        PlotKind::Volcano => plain(
            "Every feature as a point: effect size along the bottom, significance \
             (-log10 of the p-value, or the p-value itself: volcano.y_scale) up the side.",
        ),
        PlotKind::Composition => About {
            shows: "Each sample as a stacked bar of its most abundant features, the rest \
                    as Other. Also: composition.horizontal lays the bars on their sides, \
                    features_to_show sets how many features.",
            also_called: &[
                "stacked bar plot",
                "stacked bar chart",
                "stacked bars",
                "taxonomic bar plot",
                "composition plot",
                "composition bar chart",
            ],
            forms: &[
                Form {
                    names: &["composition of samples"],
                    what: "a bar for each sample (as it starts)",
                    options: r#"{"composition": {"bars": "Samples"}}"#,
                },
                Form {
                    names: &["composition of groups", "composition bar plot of groups"],
                    what: "a bar for the mean of each group",
                    options: r#"{"composition": {"bars": "Groups"}}"#,
                },
            ],
        },
        PlotKind::AlphaDiversity => About {
            shows: "The diversity of each sample, by group, with a test of whether the \
                    groups differ. alpha_metric chooses the measure: Observed (richness), \
                    Shannon, Simpson or Chao1. Boxes, violins or points as the box plot \
                    (alpha_box.style).",
            also_called: &[
                "alpha diversity",
                "diversity plot",
                "richness plot",
                "shannon diversity plot",
            ],
            forms: &[
                Form {
                    names: &["alpha diversity violin plot", "violin plot of diversity"],
                    what: "violins in place of the boxes",
                    options: r#"{"alpha_box": {"style": "Violin"}}"#,
                },
                Form {
                    names: &["alpha diversity beeswarm plot"],
                    what: "every sample a point",
                    options: r#"{"alpha_box": {"style": "Swarm"}}"#,
                },
            ],
        },
        PlotKind::Ordination => About {
            shows: "The samples placed so that those with similar communities sit \
                    together, by the distance of the analysis (set_analysis 'distance'), \
                    with the community tests above. Samples are coloured by group, a \
                    metadata field or a feature (ordination.color_by) and shaped by a \
                    field (shape_by); group_outline draws an ellipse or hull round each \
                    group.",
            also_called: &["ordination", "beta diversity plot"],
            forms: &[
                Form {
                    names: &[
                        "PCoA",
                        "PCoA plot",
                        "principal coordinates analysis",
                        "MDS",
                        "PCA",
                        "PCA plot",
                        "principal component analysis",
                    ],
                    what: "principal coordinates analysis (as it starts; with the Euclidean \
                           distance it places the samples as a PCA of their proportions \
                           would)",
                    options: r#"{"ordination_method": "Pcoa"}"#,
                },
                Form {
                    names: &["NMDS", "NMDS plot", "non-metric multidimensional scaling"],
                    what: "non-metric multidimensional scaling",
                    options: r#"{"ordination_method": "Nmds"}"#,
                },
                Form {
                    names: &[
                        "db-RDA",
                        "dbRDA plot",
                        "distance-based redundancy analysis",
                        "RDA",
                        "CAP",
                    ],
                    what: "constrained by the metadata fields in ordination_variables \
                           (the group field if none)",
                    options: r#"{"ordination_method": "DbRda"}"#,
                },
                Form {
                    names: &["CCA", "CCA plot", "canonical correspondence analysis"],
                    what: "canonical correspondence analysis, constrained likewise",
                    options: r#"{"ordination_method": "Cca"}"#,
                },
            ],
        },
        PlotKind::DistanceBox => About {
            shows: "The distances between the samples within each group and between \
                    groups, with the PERMDISP p-value (distance_box_show: Both, Within or \
                    Between). Boxes, violins or points as the box plot \
                    (distance_box.style).",
            also_called: &["beta diversity box plot", "within and between distances"],
            forms: &[Form {
                names: &["distance violin plot"],
                what: "violins in place of the boxes",
                options: r#"{"distance_box": {"style": "Violin"}}"#,
            }],
        },
        PlotKind::Dendrogram => About {
            shows: "The samples clustered by the distance between their communities, as a \
                    tree (dendrogram.linkage: Average is UPGMA).",
            also_called: &[
                "dendrogram",
                "cluster dendrogram",
                "hierarchical clustering",
                "UPGMA tree",
                "sample tree",
            ],
            forms: &[],
        },
        PlotKind::DistanceHeatmap => About {
            shows: "The distance between every pair of samples as a square of coloured \
                    cells, clustered. get_distances gives the values.",
            also_called: &[
                "distance matrix",
                "distance matrix heatmap",
                "dissimilarity heatmap",
                "beta diversity heatmap",
            ],
            forms: &[
                Form {
                    names: &["distance heatmap of samples"],
                    what: "a cell for each pair of samples (as it starts)",
                    options: r#"{"distance_heatmap": {"cells": "Samples"}}"#,
                },
                Form {
                    names: &["distance heatmap of groups"],
                    what: "a cell for each pair of groups: the mean distance between \
                           their samples",
                    options: r#"{"distance_heatmap": {"cells": "Groups"}}"#,
                },
            ],
        },
        PlotKind::CorrelationScatter => plain(
            "One point per sample: the numeric metadata field against the selected \
             feature's proportion, with the fitted line and the correlation.",
        ),
        PlotKind::SharedFeatures => About {
            shows: "Which features each group (or sample) has, and which they have in \
                    common.",
            also_called: &["shared features"],
            forms: &[
                Form {
                    names: &["UpSet plot", "UpSet"],
                    what: "a bar for each combination of groups (as it starts)",
                    options: r#"{"shared": {"style": "UpSet"}}"#,
                },
                Form {
                    names: &["Venn diagram", "Venn", "Venn plot"],
                    what: "overlapping circles, for two or three groups",
                    options: r#"{"shared": {"style": "Venn"}}"#,
                },
            ],
        },
        PlotKind::RankAbundance => About {
            shows: "Each sample's features from the most abundant to the least, against \
                    their proportion on a logarithmic scale. Either axis is linear, log2 \
                    or log10 (x_scale, y_scale).",
            also_called: &[
                "rank abundance curve",
                "rank-abundance plot",
                "Whittaker plot",
            ],
            forms: &[
                Form {
                    names: &["rank-abundance curves of samples"],
                    what: "a curve for each sample (as it starts)",
                    options: r#"{"rank_abundance": {"curves": "Samples"}}"#,
                },
                Form {
                    names: &["rank-abundance curves of groups"],
                    what: "a curve for each group, of the mean proportion of each feature \
                           over the group's samples",
                    options: r#"{"rank_abundance": {"curves": "Groups"}}"#,
                },
                Form {
                    names: &[
                        "rank-abundance curves of group medians",
                        "median rank-abundance curves",
                    ],
                    what: "a curve for each group, of the median proportion of each feature \
                           over the group's samples: only the features that at least half \
                           of a group's samples have are on its curve",
                    options: r#"{"rank_abundance": {"curves": "GroupMedians"}}"#,
                },
                Form {
                    names: &[
                        "log-log rank-abundance curves",
                        "rank-abundance curves with a logarithmic x-axis",
                    ],
                    what: "ranks on a logarithmic scale too ('Log2' or 'Log10'; 'Linear' \
                           as it starts), which spreads out the most abundant features of \
                           a community with a long tail",
                    options: r#"{"rank_abundance": {"x_scale": "Log10", "y_scale": "Log10"}}"#,
                },
            ],
        },
        PlotKind::Ancom => plain(
            "ANCOM, a test of its own: each feature's W against its effect size on the \
             CLR scale, the features called different coloured.",
        ),
        PlotKind::Mantel => plain(
            "One point per pair of samples: the difference in the numeric metadata field \
             against the distance between their communities, with the Mantel test.",
        ),
        PlotKind::CoOccurrence => About {
            shows: "The correlation of every pair of the most abundant features across \
                    the samples: which rise and fall together.",
            also_called: &[
                "co-occurrence plot",
                "correlation heatmap",
                "correlation matrix",
                "feature correlations",
            ],
            forms: &[
                Form {
                    names: &["co-occurrence matrix"],
                    what: "every pair of features (as it starts)",
                    options: r#"{"co_occurrence": {"view": "Matrix"}}"#,
                },
                Form {
                    names: &["co-occurrence of one feature"],
                    what: "the selected feature against every other",
                    options: r#"{"co_occurrence": {"view": "OneFeature"}}"#,
                },
                Form {
                    names: &["co-occurrence scatter plot"],
                    what: "the selected feature against one other (co_occurrence_pair; \
                           the most correlated if empty), a point per sample",
                    options: r#"{"co_occurrence": {"view": "Pair"}}"#,
                },
            ],
        },
        PlotKind::PrevalenceAbundance => About {
            shows: "One point per feature: its mean proportion against the percentage of \
                    samples it is found in.",
            also_called: &[
                "occupancy-abundance plot",
                "prevalence plot",
                "core microbiome plot",
            ],
            forms: &[
                Form {
                    names: &["prevalence-abundance panels"],
                    what: "a panel for each group (as it starts)",
                    options: r#"{"prevalence": {"view": "Panels"}}"#,
                },
                Form {
                    names: &["prevalence-abundance combined"],
                    what: "the groups in one panel",
                    options: r#"{"prevalence": {"view": "Combined"}}"#,
                },
                Form {
                    names: &["specificity plot", "prevalence-abundance specificity"],
                    what: "each feature once, at the group where it is most prevalent, \
                           coloured by that group if it is particular to it",
                    options: r#"{"prevalence": {"view": "Specificity"}}"#,
                },
            ],
        },
        PlotKind::Map => About {
            shows: "Each sample on a map of the world or a region, by latitude and \
                    longitude fields of the metadata; coloured and sized by group, a field \
                    or a feature (map.color_by, map.size_by).",
            also_called: &["map", "sample map", "world map"],
            forms: &[],
        },
        PlotKind::AlphaScatter => plain(
            "The diversity of each sample (alpha_metric) against the numeric metadata \
             field, with the fitted line and the correlation.",
        ),
        PlotKind::Custom => plain("A plot you drew with show_custom_plot."),
    }
}

/// Letters and digits only, in lower case, without a closing "plot",
/// "chart", "diagram" or "graph": how the names of plots are compared.
fn key(name: &str) -> String {
    let mut key = super::options::simplified(name);
    for ending in ["plots", "plot", "chart", "diagram", "graph"] {
        if key.len() > ending.len() && key.ends_with(ending) {
            key.truncate(key.len() - ending.len());
            break;
        }
    }
    key
}

/// The plot, and its form if any, that `name` is another name for. The
/// plots offered in `mode` come first, since a name ("bar chart") may mean
/// different plots in different analyses.
pub fn named(mode: Mode, name: &str) -> Option<(PlotKind, Option<&'static Form>)> {
    let wanted = key(name);
    if wanted.is_empty() {
        return None;
    }
    let mut kinds: Vec<PlotKind> = super::describe::ALL_PLOT_KINDS.to_vec();
    kinds.sort_by_key(|kind| !kind.is_offered(mode));
    for kind in kinds {
        let about = about(mode, kind);
        if key(kind.name()) == wanted || about.also_called.iter().any(|n| key(n) == wanted) {
            return Some((kind, None));
        }
        // A static table: the forms live as long as the program.
        let forms: &'static [Form] = about.forms;
        if let Some(form) = forms
            .iter()
            .find(|form| form.names.iter().any(|n| key(n) == wanted))
        {
            return Some((kind, Some(form)));
        }
    }
    None
}

/// Words too common among the plots to tell one from another.
const COMMON_WORDS: [&str; 16] = [
    "plot", "plots", "chart", "graph", "the", "and", "for", "with", "each", "group", "groups",
    "sample", "samples", "feature", "features", "between",
];

/// The plots `name` may mean, the likeliest first: those whose names, or
/// failing that whose descriptions, share its words.
pub fn alike(mode: Mode, name: &str) -> Vec<PlotKind> {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|word| word.to_lowercase())
        .filter(|word| word.len() > 2 && !COMMON_WORDS.contains(&word.as_str()))
        // "violins" as "violin".
        .map(|word| match word.strip_suffix('s') {
            Some(stem) if stem.len() > 3 => stem.to_string(),
            _ => word,
        })
        .collect();
    let mut scored: Vec<(usize, PlotKind)> = super::describe::ALL_PLOT_KINDS
        .into_iter()
        .filter_map(|kind| {
            let about = about(mode, kind);
            let mut names = kind.name().to_lowercase();
            for name in about
                .also_called
                .iter()
                .chain(about.forms.iter().flat_map(|form| form.names))
            {
                names.push(' ');
                names.push_str(&name.to_lowercase());
            }
            let shows = about.shows.to_lowercase();
            let score: usize = words
                .iter()
                .map(|word| {
                    if names.contains(word.as_str()) {
                        3
                    } else {
                        usize::from(shows.contains(word.as_str()))
                    }
                })
                .sum();
            (score > 0).then_some((score, kind))
        })
        .collect();
    // The plots of this analysis before those of others, by score.
    scored.sort_by_key(|(score, kind)| (std::cmp::Reverse(*score), !kind.is_offered(mode)));
    let best = scored.first().map_or(0, |(score, _)| *score);
    scored
        .into_iter()
        .filter(|(score, _)| *score * 2 >= best)
        .map(|(_, kind)| kind)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::describe::ALL_PLOT_KINDS;

    #[test]
    fn the_names_people_use_find_the_plot_and_its_form() {
        let mode = Mode::MultipleGroups;
        let form = |name: &str| {
            let (kind, form) = named(mode, name).unwrap_or_else(|| panic!("{name}"));
            (kind, form.map(|form| form.options))
        };
        assert_eq!(
            form("violin plot"),
            (PlotKind::Box, Some(r#"{"box_plot": {"style": "Violin"}}"#))
        );
        assert_eq!(form("Violin").0, PlotKind::Box);
        assert_eq!(form("box-and-whisker plot").0, PlotKind::Box);
        assert_eq!(form("Boxplot"), (PlotKind::Box, None));
        assert_eq!(form("pcoa").0, PlotKind::Ordination);
        assert_eq!(
            form("NMDS plot").1,
            Some(r#"{"ordination_method": "Nmds"}"#)
        );
        assert_eq!(form("Venn diagram").0, PlotKind::SharedFeatures);
        assert_eq!(form("stacked bar chart"), (PlotKind::Composition, None));
        assert_eq!(form("heatmap of groups"), (PlotKind::GroupHeatmap, None));
        assert_eq!(form("Dendrogram"), (PlotKind::Dendrogram, None));
        assert!(named(mode, "pie chart").is_none());
        assert!(named(mode, "plot").is_none());
    }

    #[test]
    fn no_name_means_two_plots() {
        for mode in Mode::ALL {
            let mut seen: Vec<(String, PlotKind)> = Vec::new();
            for kind in ALL_PLOT_KINDS {
                let about = about(mode, kind);
                assert!(!about.shows.is_empty(), "{kind:?}");
                let names = std::iter::once(kind.name())
                    .chain(about.also_called.iter().copied())
                    .chain(
                        about
                            .forms
                            .iter()
                            .flat_map(|form| form.names.iter().copied()),
                    );
                for name in names {
                    let key = key(name);
                    if let Some((_, other)) = seen.iter().find(|(k, o)| *k == key && *o != kind) {
                        panic!("{name} names both {other:?} and {kind:?}");
                    }
                    seen.push((key, kind));
                }
            }
        }
    }
}
