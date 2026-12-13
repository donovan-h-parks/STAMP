//! The assistant's tools: what a language model may ask of STAMP, and how
//! STAMP answers. Independent of how a request arrives (the MCP server on
//! the desktop, or tests), so the same tools could serve another route.
//!
//! Tools that change the session ([`ToolInfo::changes`]) are applied at
//! once; the window answers them once the analyses and the plot have
//! caught up, with [`settled_summary`] appended.

use serde_json::{json, Map, Value};
use stamp_core::stats::ci::SampleCi;
use stamp_core::stats::community_analysis::{permutations_range_text, DiversityTest, PERMUTATIONS};
use stamp_core::stats::correction::Correction;
use stamp_core::stats::correlation::CorrelationMethod;
use stamp_core::stats::diversity::{Distance, Normalisation};
use stamp_core::stats::multi_group::MultiGroupTest;
use stamp_core::stats::post_hoc::PostHocTest;
use stamp_core::stats::results::Transform;
use stamp_core::stats::two_group::GroupTest;
use stamp_core::stats::two_sample::SampleTest;
use stamp_core::stats::TestType;

use super::options::{self, simplified};
use super::{catalogue, describe};
use crate::plots::PlotSettings;
use crate::session::Mode;
use crate::StampApp;

/// A tool as it is listed to the model.
pub struct ToolInfo {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
    /// Whether the tool changes the session (and can be undone).
    pub changes: bool,
}

/// Part of a tool's answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Text(String),
    /// A PNG image.
    Png(Vec<u8>),
}

/// A tool's answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub content: Vec<Content>,
    pub is_error: bool,
}

impl Outcome {
    pub fn text(text: impl Into<String>) -> Outcome {
        Outcome {
            content: vec![Content::Text(text.into())],
            is_error: false,
        }
    }

    pub fn error(text: impl Into<String>) -> Outcome {
        Outcome {
            content: vec![Content::Text(text.into())],
            is_error: true,
        }
    }

    /// All text of the answer, for logs and tests.
    pub fn joined_text(&self) -> String {
        self.content
            .iter()
            .filter_map(|c| match c {
                Content::Text(text) => Some(text.as_str()),
                Content::Png(_) => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// What the assistant is told about STAMP when it connects.
pub const INSTRUCTIONS: &str = "\
STAMP is a desktop application for the statistical analysis of taxonomic and functional \
profiles (for example microbial community profiles). The user is looking at STAMP's window \
while talking to you; its tools show you their data, results and the plot on screen, and \
let you change the analysis and the plot. The user is usually a biologist, not a \
statistician or programmer: explain in plain language what a plot shows and what the \
statistics do and do not mean (effect sizes, confidence intervals, p-values and their \
correction for multiple tests). Start with get_session and get_current_plot. Prefer \
STAMP's own plots (list_plots, show_plot). Many of them take several forms, chosen by an \
option rather than listed as a plot of their own: the box plot also draws violin plots \
and beeswarms, the ordination plot PCoA, NMDS, db-RDA and CCA, the shared features plot \
UpSet plots and Venn diagrams. list_plots describes every plot and its forms, and \
get_plot_options gives every option of a plot with its choices: read them before \
concluding that STAMP cannot draw something, and draw a plot of your own with \
show_custom_plot only when none of STAMP's shows what the user asks for. Every change you \
make appears in STAMP's window at once and the user can undo it. When the user asks for \
other data, load_data opens a profile or metadata file from their computer. \
add_metadata_field gives the samples a new metadata field for this session (for example a \
grouping the user describes).";

/// The tools, in the order they are listed.
pub fn list() -> Vec<ToolInfo> {
    let empty = json!({"type": "object", "properties": {}, "additionalProperties": false});
    vec![
        ToolInfo {
            name: "get_session",
            description: "The loaded profile and metadata (files, samples, levels, metadata \
                          fields, groups) and the settings of the current analysis (its \
                          type, the samples or groups compared, statistical test, confidence \
                          interval, multiple test correction, filters).",
            input_schema: empty.clone(),
            changes: false,
        },
        ToolInfo {
            name: "get_results",
            description: "The results table of the current analysis: one row per feature \
                          that passes the filters, with means or proportions, p-values, \
                          corrected p-values, effect sizes and confidence intervals, sorted \
                          by corrected p-value. Tab-separated, STAMP's column headings.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "rows": {"type": "integer", "minimum": 1,
                             "description": "Most rows to return (default 50; features \
                                             and ancom tables)."},
                    "feature": {"type": "string",
                                "description": "Return only the row of this feature \
                                                (features and ancom tables)."},
                    "table": {"type": "string", "enum": ["features", "community", "ancom"],
                              "description": "'features' (default): the tests of features. \
                                              'community': the table of the community tests \
                                              (PERMANOVA, ANOSIM, PERMDISP, every pair of \
                                              groups, the Mantel test, diversity). 'ancom': \
                                              the ANCOM table, which runs ANCOM if it has \
                                              not been run."}
                },
                "additionalProperties": false
            }),
            changes: false,
        },
        ToolInfo {
            name: "get_samples",
            description: "Every sample with its metadata values, whether it is switched on \
                          (used in the analyses) and its total count. Tab-separated.",
            input_schema: empty.clone(),
            changes: false,
        },
        ToolInfo {
            name: "get_current_plot",
            description: "The plot shown in STAMP's window. 'description' (default) gives its \
                          type, its text (title, axis labels, ticks, legend), every item it \
                          draws with its tooltip values, and its options as JSON. 'png' adds \
                          an image of it; 'svg' its SVG source.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "format": {"type": "string", "enum": ["description", "png", "svg"]},
                    "max_items": {"type": "integer", "minimum": 0,
                                  "description": "Most plot items to list (default 300)."}
                },
                "additionalProperties": false
            }),
            changes: false,
        },
        ToolInfo {
            name: "list_plots",
            description: "Every plot STAMP can draw for the current analysis: its id and \
                          name, what it shows, and the forms it takes with the options \
                          that give each (a violin plot is a form of the box plot, a PCoA \
                          or NMDS of the ordination plot, a Venn diagram of the shared \
                          features plot). Also the plot shown now, the analysis types, and \
                          the plots of the other analysis types.",
            input_schema: empty.clone(),
            changes: false,
        },
        ToolInfo {
            name: "get_plot_options",
            description: "Every option of a plot: its values now as JSON, what each takes \
                          (the choices of each option, which may be null, lists), the \
                          forms of the plot, and the options all plots share. Change them \
                          with show_plot.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "plot": {"type": "string",
                             "description": "Plot id or name from list_plots; the current \
                                             plot if left out."}
                },
                "additionalProperties": false
            }),
            changes: false,
        },
        ToolInfo {
            name: "get_distances",
            description: "The distance between every pair of samples of the analysis (for \
                          example the Bray-Curtis dissimilarities): the values the distance \
                          heatmap, the sample dendrogram, the distance box plot, the \
                          ordinations and the community tests use. Tab-separated: a square \
                          matrix, or a row for each pair with the groups of its samples. \
                          Not for the two-sample analysis.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "distance": {"type": "string",
                                 "description": "'Bray-Curtis', 'Jaccard', 'Sorensen', \
                                                 'Aitchison' or \
                                                 'Euclidean'; the distance of the analysis \
                                                 (get_session) if left out. Does not \
                                                 change the analysis."},
                    "samples": {"type": "array", "items": {"type": "string"},
                                "description": "Only these samples; every sample of the \
                                                analysis if left out."},
                    "format": {"type": "string", "enum": ["matrix", "pairs"],
                               "description": "'matrix' (default): samples by samples. \
                                               'pairs': one row for each pair."},
                    "rows": {"type": "integer", "minimum": 1,
                             "description": "Most pairs to return (default 5000, which is \
                                             100 samples): with more, nothing is returned \
                                             and the answer says how many there are."}
                },
                "additionalProperties": false
            }),
            changes: false,
        },
        ToolInfo {
            name: "show_plot",
            description: "Show a plot in STAMP's window and change its options. 'plot' is \
                          the id or name of one of STAMP's plots, the name of one of its \
                          forms (\"violin plot\", \"PCoA\", \"Venn diagram\": shows the plot \
                          with the options of that form), or the name of a plot you drew \
                          with show_custom_plot. 'options' is merged into the plot \
                          settings: give only the fields to change, in the shape \
                          get_plot_options returns (nested objects are merged, other values \
                          replaced). A choice may be spelt as in STAMP's window, a color \
                          given as \"#rrggbb\" or a name; a value that is not taken is \
                          answered with what is. Grid lines are drawn by default; the \
                          shared options 'no_horizontal_grid' and 'no_vertical_grid' list \
                          the ids of the plots drawn without them (give the whole list): \
                          {\"no_vertical_grid\": [\"Volcano\"]}. 'feature' selects the \
                          feature that the single-feature plots draw. Answers once the plot \
                          is drawn, with what is shown.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "plot": {"type": "string",
                             "description": "Plot id, name or form from list_plots, or the \
                                             name of a plot you drew."},
                    "options": {"type": "object"},
                    "feature": {"type": "string"}
                },
                "additionalProperties": false
            }),
            changes: true,
        },
        ToolInfo {
            name: "set_analysis",
            description: "Change the analysis: its type and settings. Give only what should \
                          change. Names are matched ignoring case, spaces and punctuation; an \
                          unknown name is answered with the choices. Answers once the \
                          analysis has run again. Choices: mode: 'Multiple groups', 'Two \
                          groups', 'Two samples', 'Correlation'. test: depends on mode (for \
                          example \"Welch's t-test\", 'Mann-Whitney U test', 'ANOVA', \
                          'Kruskal-Wallis H test', \"Fisher's exact test\"). correction: for \
                          example 'No correction', 'Benjamini-Hochberg FDR', 'Bonferroni'. \
                          coverage: confidence interval coverage, 0.95 or 95. The design \
                          (pair_field, adjust_for) and the community settings (distance, \
                          rarefy, permutations, diversity_test) apply to the tests of \
                          features and of whole communities alike. A test that does not \
                          suit the design is refused (an unpaired test with a pair_field, a \
                          test with no adjusted form with adjust_for); when a change of \
                          design replaces the test, the answer says so.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "mode": {"type": "string"},
                    "profile_level": {"type": "string"},
                    "parent_level": {"type": "string",
                                     "description": "'Entire sample' or a level above the \
                                                     profile level."},
                    "group_field": {"type": "string"},
                    "sample1": {"type": "string"},
                    "sample2": {"type": "string"},
                    "group1": {"type": "string"},
                    "group2": {"type": ["string", "null"],
                               "description": "null or 'All other samples' compares group 1 \
                                               with every other sample."},
                    "groups": {"type": "array", "items": {"type": "string"},
                               "description": "Groups compared in a multiple-group analysis. \
                                               As in the group list, the samples of the \
                                               other groups are switched off, so they take \
                                               part in no analysis until their group is \
                                               named again."},
                    "pair_field": {"type": ["string", "null"],
                                   "description": "Metadata field naming the subject of each \
                                                   sample. Naming it makes the design paired: \
                                                   the test takes its paired form (Friedman \
                                                   for several groups) and the community \
                                                   tests permute within subjects. null: not \
                                                   paired."},
                    "adjust_for": {"type": "array", "items": {"type": "string"},
                                   "description": "Metadata fields to adjust the tests for \
                                                   (covariates); an empty list for none. Not \
                                                   with a pair_field. The test takes its \
                                                   adjusted form, and the community tests add \
                                                   a multi-factor PERMANOVA."},
                    "distance": {"type": "string",
                                 "description": "Distance of the community tests and plots: \
                                                 'Bray-Curtis', 'Jaccard', 'Sorensen' \
                                                 (Sørensen-Dice: Bray-Curtis of presence \
                                                 and absence), 'Aitchison' or \
                                                 'Euclidean'."},
                    "rarefy": {"type": "boolean",
                               "description": "Rarefy every sample to the smallest before \
                                               distances and diversity are measured."},
                    "permutations": {"type": "integer",
                                     "minimum": *PERMUTATIONS.start(),
                                     "maximum": *PERMUTATIONS.end(),
                                     "description": "Permutations of each community test."},
                    "diversity_test": {"type": "string",
                                       "description": "Test of alpha diversity between \
                                                       groups: 'Mann-Whitney U test' or \
                                                       'Kruskal-Wallis H test' (ranks), \
                                                       't-test (equal variance)' or 'ANOVA', \
                                                       \"Welch's t-test\" or \"Welch's \
                                                       ANOVA\"."},
                    "correlation_field": {"type": "string"},
                    "test": {"type": "string"},
                    "test_type": {"type": "string", "enum": ["One-sided", "Two-sided"]},
                    "ci_method": {"type": "string"},
                    "coverage": {"type": "number"},
                    "correction": {"type": "string"},
                    "transform": {"type": "string"},
                    "post_hoc_test": {"type": "string"},
                    "p_value_filter": {"type": ["number", "null"],
                                       "description": "Features with a corrected p-value \
                                                       above this are inactive; null for no \
                                                       filter."}
                },
                "additionalProperties": false
            }),
            changes: true,
        },
        ToolInfo {
            name: "switch_samples",
            description: "Switch samples off (leave them out of every analysis and plot) or back \
                          on, as the Metadata table does. Give either 'samples' (names, from \
                          get_samples) or 'where' (a metadata field, a relation and a value: \
                          for example {\"field\": \"Company\", \"relation\": \"=\", \
                          \"value\": \"QS\"} for every sample of the QS company; a field \
                          of numbers is compared as numbers, and a sample with no value \
                          (NA) matches no comparison), or 'all': true. 'active' false switches \
                          them off (the default), true on. \
                          Answers once the analyses have run again, with how many samples \
                          are switched on.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "active": {"type": "boolean",
                               "description": "false (default) switches off, true on."},
                    "samples": {"type": "array", "items": {"type": "string"}},
                    "where": {
                        "type": "object",
                        "properties": {
                            "field": {"type": "string"},
                            "relation": {"type": "string", "enum": ["=", "<", ">"]},
                            "value": {"type": "string"}
                        },
                        "required": ["field", "value"],
                        "additionalProperties": false
                    },
                    "all": {"type": "boolean",
                            "description": "Every sample (for example, to switch all back on)."}
                },
                "additionalProperties": false
            }),
            changes: true,
        },
        ToolInfo {
            name: "set_plot_fonts",
            description: "Change the text of every plot: the size in points of tick labels, \
                          axis labels and legends, and the font (Arial, Times New Roman, \
                          Courier New or DejaVu Sans). Give only what should change. Text \
                          particular to one plot (titles, feature names, p-values, labels of \
                          points) has its own *_font_size options: change those with \
                          show_plot (get_plot_options lists them).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "tick_labels": {"type": "number", "minimum": 4, "maximum": 36},
                    "axis_labels": {"type": "number", "minimum": 4, "maximum": 36},
                    "legend": {"type": "number", "minimum": 4, "maximum": 36},
                    "font": {"type": "string"}
                },
                "additionalProperties": false
            }),
            changes: true,
        },
        ToolInfo {
            name: "set_group_colors",
            description: "Change the colors of groups in every plot that colors by group \
                          (any group of the group field, and \"All other samples\"). 'colors' \
                          maps group names to colors: \"#rrggbb\" or a common name such as \
                          red, blue, green, orange, purple, grey. get_session lists the groups \
                          and their colors now. (The two samples of a two-sample analysis are \
                          colored by the plot option sample_colors instead.)",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "colors": {
                        "type": "object",
                        "additionalProperties": {"type": "string"},
                        "description": "Group name to color, for example {\"Produced water\": \"red\"}."
                    }
                },
                "required": ["colors"],
                "additionalProperties": false
            }),
            changes: true,
        },
        ToolInfo {
            name: "show_custom_plot",
            description: "Draw a plot of your own in STAMP's window, in place of the plot \
                          shown, when none of STAMP's plots (list_plots) shows what is wanted. \
                          'spec' describes it in Vega-Lite (v5) JSON; STAMP draws it in the \
                          style of its own plots, with tooltips, and the user can save it like \
                          any plot. Data: {\"values\": [...]}, or {\"name\": ...} for STAMP's \
                          data: \"profile\" (one row per switched-on sample and feature at the \
                          current profile level: sample, feature, count, proportion (percent), \
                          group (the sample's group), and a column per higher level of the \
                          hierarchy, named by its heading), \"samples\" (sample, switched_on, \
                          total, and a column per metadata field) or \"results\" (the Results \
                          table: feature and the other columns get_results shows). Supported: \
                          marks bar, point, circle, square, tick, line, area, rect, rule, text, \
                          boxplot, errorbar; channels x, y, x2, y2, xOffset, yOffset, color, \
                          size, shape, opacity, strokeDash, text, tooltip, detail, xError, \
                          yError, with field, type, aggregate, bin, title, datum, value, scale \
                          (type linear, log or sqrt; domain, range, scheme, zero, reverse), \
                          axis (title, labelAngle, grid, null), legend, sort, stack; transforms \
                          filter, calculate, aggregate, joinaggregate, window, fold, lookup, \
                          bin; layer; title; width and height in points. Not supported: facets \
                          (row, column), concat, repeat, arc (pie), selections, dates. Field \
                          names are used as written. Groups keep their colors from STAMP's \
                          plots unless a color scale is given. Answers with notes on anything \
                          ignored; if the plot cannot be drawn, nothing changes and the answer \
                          says why. get_current_plot describes the result. Each plot you \
                          draw is kept, under a name of its own, in the list of plots \
                          beneath STAMP's own (\"Drawn by the assistant\"), where the user \
                          can go back to it. 'name' (required) is what the plot is listed as: \
                          short, saying what it shows, and not the name of another plot you \
                          drew. A plot is added to the list unless 'plot' names one already \
                          there: to change a plot you drew (a refinement, not a new plot), give \
                          its name as 'plot', and as 'name' the same name or a new one. \
                          show_plot with its name shows a plot you drew before.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "spec": {
                        "type": "object",
                        "description": "The plot, as a Vega-Lite specification."
                    },
                    "name": {
                        "type": "string",
                        "description": "What the plot is listed as under \"Drawn by the \
                                        assistant\": short, saying what it shows, and not \
                                        the name of another plot you drew."
                    },
                    "plot": {
                        "type": "string",
                        "description": "Name of a plot you drew before, to change it instead \
                                        of adding a new plot."
                    }
                },
                "required": ["name", "spec"],
                "additionalProperties": false
            }),
            changes: true,
        },
        ToolInfo {
            name: "load_data",
            description: "Open a profile and/or a metadata file from the user's computer, in \
                          place of the data loaded now, as File > Load profile and Load \
                          metadata do. Use it only when the user asks for other data. Give \
                          full paths (\"~/\" stands for the home folder). 'profile': a \
                          STAMP profile, a BIOM table, a mothur taxonomy file, or the output \
                          of SingleM, Sandpiper, mOTUs, MetaPhlAn, Kraken, Bracken, HUMAnN or PICRUSt2, \
                          or an IMG/M function table; or several files of one of these kinds (one per sample), which \
                          are combined into one profile. 'metadata': a \
                          tab-separated file with a row per sample, for the profile given \
                          with it or, without 'profile', for the profile loaded now. A BIOM \
                          table takes its hierarchy from the observation metadata field \
                          'biom_metadata_field' (STAMP's usual choice if left out; null for \
                          the observation ids alone). A mothur taxonomy file needs its groups \
                          file, 'mothur_groups', and may have a names file, 'mothur_names'. A \
                          new profile starts a new analysis, and earlier changes can then no \
                          longer be undone. If a file cannot be read, nothing changes and the \
                          answer says why. Answers once the analysis has run, with what was \
                          loaded.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "profile": {"type": "array", "items": {"type": "string"},
                                "description": "Full path of the profile file, or of several \
                                                files of one profiler to combine. A single \
                                                path may also be given as a string."},
                    "metadata": {"type": "string",
                                 "description": "Full path of the metadata file."},
                    "biom_metadata_field": {"type": ["string", "null"]},
                    "mothur_groups": {"type": "string",
                                      "description": "Full path of the mothur groups file."},
                    "mothur_names": {"type": "string",
                                     "description": "Full path of the mothur names file."}
                },
                "additionalProperties": false
            }),
            changes: true,
        },
        ToolInfo {
            name: "add_metadata_field",
            description: "Add a metadata field to STAMP's session: a value for each sample, \
                          for example a grouping the user describes that their metadata file \
                          does not have. It can then be used like any field (group field, \
                          sample filter, correlation, pairing, colors of plots), at once, \
                          without a file; if no metadata is loaded, STAMP makes metadata for \
                          the profile's samples and groups them by the new field. Give the \
                          values either as 'values' (sample name to value) or as 'groups' \
                          (value to the list of its samples); samples not given get \
                          'default' (empty, a missing value, if left out). get_samples lists \
                          the samples and their metadata. The field exists only in this \
                          session of STAMP (and in a session file the user saves): after \
                          adding it, ask the user whether they also want a metadata file \
                          with the new field, and write it with save_metadata_file only if \
                          they do. Undo takes the field away.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "field": {"type": "string",
                              "description": "Name of the new field: not one the metadata \
                                              has already."},
                    "values": {"type": "object",
                               "additionalProperties": {"type": ["string", "number", "null"]},
                               "description": "Sample name to its value."},
                    "groups": {"type": "object",
                               "additionalProperties": {"type": "array",
                                                        "items": {"type": "string"}},
                               "description": "Value to the names of the samples that have \
                                               it."},
                    "default": {"type": "string",
                                "description": "Value of the samples not given (empty if \
                                                left out)."}
                },
                "required": ["field"],
                "additionalProperties": false
            }),
            changes: true,
        },
        ToolInfo {
            name: "save_metadata_file",
            description: "Write the session's metadata, with any fields added by \
                          add_metadata_field, as a tab-separated metadata file that STAMP \
                          (and STAMP v2) can load: a row per sample, a column per field. Use \
                          it only when the user asks for the file. 'path' is the full path of \
                          the file to write (\"~/\" stands for the home folder), for example \
                          next to their metadata file, ending in .tsv. An existing file is \
                          replaced only with 'overwrite': true, which needs the user's \
                          agreement: never replace their original metadata file unasked.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "overwrite": {"type": "boolean",
                                  "description": "Replace the file if it exists (default \
                                                  false)."}
                },
                "required": ["path"],
                "additionalProperties": false
            }),
            changes: false,
        },
        ToolInfo {
            name: "undo",
            description: "Undo the last change made with show_plot, show_custom_plot, \
                          set_analysis or the other tools that change the session.",
            input_schema: empty,
            changes: true,
        },
    ]
}

/// Whether a tool changes the session.
pub fn changes(name: &str) -> bool {
    list().iter().any(|t| t.name == name && t.changes)
}

/// Carry out a tool. Tools that change the session leave it to the window
/// to bring the analyses and the plot up to date.
pub fn call(app: &mut StampApp, name: &str, args: &Value) -> Outcome {
    let empty = Map::new();
    let args = match args {
        Value::Object(map) => map,
        Value::Null => &empty,
        _ => return Outcome::error("The arguments must be a JSON object."),
    };
    if let Err(message) = check_known_keys(name, args) {
        return Outcome::error(message);
    }
    let result = match name {
        "get_session" => Ok(Outcome::text(describe::session(app))),
        "get_results" => get_results(app, args),
        "get_samples" => Ok(Outcome::text(samples(app))),
        "get_current_plot" => get_current_plot(app, args),
        "list_plots" => Ok(Outcome::text(list_plots(app))),
        "get_plot_options" => get_plot_options(app, args),
        "get_distances" => get_distances(app, args),
        "show_plot" => show_plot(app, args),
        "show_custom_plot" => show_custom_plot(app, args),
        "load_data" => load_data(app, args),
        "add_metadata_field" => add_metadata_field(app, args),
        "save_metadata_file" => save_metadata_file(app, args),
        "set_analysis" => set_analysis(app, args),
        "set_group_colors" => set_group_colors(app, args),
        "switch_samples" => switch_samples(app, args),
        "set_plot_fonts" => set_plot_fonts(app, args),
        "undo" => Ok(Outcome::text(if app.undo_assistant_change() {
            "Undone."
        } else {
            "There is nothing to undo."
        })),
        _ => Err(format!("STAMP has no tool named {name}.")),
    };
    result.unwrap_or_else(Outcome::error)
}

/// Refuse arguments that tool `name` does not take (the properties of its
/// input schema), rather than ignore them: a misspelt setting would
/// otherwise change nothing without saying so.
fn check_known_keys(name: &str, args: &Map<String, Value>) -> Result<(), String> {
    let Some(tool) = list().into_iter().find(|t| t.name == name) else {
        return Ok(());
    };
    let known: Vec<&str> = tool.input_schema["properties"]
        .as_object()
        .map(|p| p.keys().map(String::as_str).collect())
        .unwrap_or_default();
    match args.keys().find(|k| !known.contains(&k.as_str())) {
        None => Ok(()),
        Some(key) if known.is_empty() => {
            Err(format!("{name} has no setting {key}; it takes none."))
        }
        Some(key) => Err(format!(
            "{name} has no setting {key}; it takes {}.",
            known.join(", ")
        )),
    }
}

/// What is shown once a change has been carried out: the analysis, the
/// plot and anything that went wrong.
pub fn settled_summary(app: &StampApp) -> String {
    let mut out = format!(
        "Now showing: {} analysis, {} (id `{}`).",
        app.mode.name(),
        app.plot_name(),
        describe::plot_id(app.plot_kind())
    );
    if app.plot_kind().uses_selected_feature(app.mode) {
        if let Some(feature) = &app.session.selected_feature {
            out.push_str(&format!(" Feature: {feature}."));
        }
    }
    let summary = app.status_summary();
    if !summary.is_empty() {
        out.push_str(&format!("\n{summary}"));
    }
    if let Some(error) = app.session.error(app.mode) {
        out.push_str(&format!("\nThe analysis reported a problem: {error}"));
    }
    if let Some(warning) = app.correction_warning() {
        out.push_str(&format!("\nCaution about the correction: {warning}"));
    }
    if let Some(notice) = app.notice() {
        out.push_str(&format!("\nSTAMP says: {notice}"));
    }
    if let Some(message) = describe::figure_message(app.figure()) {
        out.push_str(&format!("\nThe plot area says: {message}"));
    }
    out
}

/// The answer to a request for the ANCOM table while ANCOM has yet to run:
/// the window asks again once it has (and gives this answer only if it
/// still has not after several tries).
pub const ANCOM_PENDING: &str = "ANCOM is running: ask again for its table.";

fn get_results(app: &mut StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    let rows_given = optional_count(args, "rows")?;
    let rows = rows_given.unwrap_or(describe::DEFAULT_RESULT_ROWS);
    let feature = optional_str(args, "feature")?;
    match optional_str(args, "table")?.unwrap_or("features") {
        "features" => {}
        "community" => {
            // One row per test: there is no feature to pick and few rows.
            // (A key given as null is left out, as everywhere.)
            for (key, given) in [
                ("feature", feature.is_some()),
                ("rows", rows_given.is_some()),
            ] {
                if given {
                    return Err(format!(
                        "The community table has one row per test and is returned whole: \
                         '{key}' applies to the features and ancom tables."
                    ));
                }
            }
            return match app.session.community_outcome(app.mode) {
                Some(Ok(results)) => Ok(Outcome::text(
                    stamp_core::stats::table::community_table(results).to_tsv(),
                )),
                Some(Err(message)) => Err(message.clone()),
                None if app.mode == Mode::TwoSamples => {
                    Err(crate::session::NO_COMMUNITY_FOR_SAMPLES.to_string())
                }
                None => Err("The community tests have no results yet.".to_string()),
            };
        }
        "ancom" => {
            if !matches!(app.mode, Mode::TwoGroups | Mode::MultipleGroups) {
                return Err(
                    "ANCOM compares groups: switch to the two-group or multiple-group \
                     analysis (set_analysis) first."
                        .to_string(),
                );
            }
            // Asked for, it runs (and the window waits for it before
            // answering: see `ANCOM_PENDING`).
            app.request_ancom();
            return match app.ancom_table() {
                Some(table) => {
                    // First, how many differ and by what cut-off on W.
                    let summary = app
                        .session
                        .ancom_outcome(app.mode)
                        .and_then(|outcome| outcome.as_ref().ok())
                        .map(|result| crate::app::ancom_summary_with_rule(result))
                        .unwrap_or_default();
                    // The feature's name is the last level of its hierarchy,
                    // the column before W.
                    let column = table
                        .headings
                        .iter()
                        .position(|h| h == "W")
                        .and_then(|w| w.checked_sub(1));
                    let wanted = |row: &&Vec<String>| match (feature, column) {
                        (Some(name), Some(c)) => row.get(c).is_some_and(|cell| cell == name),
                        _ => true,
                    };
                    let chosen: Vec<&Vec<String>> =
                        table.rows.iter().filter(wanted).take(rows.max(1)).collect();
                    if let (Some(name), true) = (feature, chosen.is_empty()) {
                        return Err(format!("No feature named {name} is in the ANCOM table."));
                    }
                    let mut text = format!("{summary}\n{}", table.headings.join("\t"));
                    for row in chosen {
                        text.push('\n');
                        text.push_str(&row.join("\t"));
                    }
                    Ok(Outcome::text(text))
                }
                None => Err(match app.session.ancom_outcome(app.mode) {
                    Some(Err(message)) => message.clone(),
                    _ if app.session.ancom_settled(app.mode) => {
                        crate::session::ANCOM_UNAVAILABLE.to_string()
                    }
                    _ => ANCOM_PENDING.to_string(),
                }),
            };
        }
        other => {
            return Err(format!(
                "Unknown table '{other}': use features, community or ancom."
            ))
        }
    }
    Ok(Outcome::text(describe::results(app, rows.max(1), feature)))
}

fn samples(app: &StampApp) -> String {
    let s = &app.session;
    let Some(tree) = &s.tree else {
        return "No profile is loaded.".to_string();
    };
    let fields: &[String] = s.metadata.as_ref().map_or(&[], |m| m.fields());
    let mut out = format!("Sample\tSwitched on\tTotal count\t{}\n", fields.join("\t"));
    for sample in tree.sample_names() {
        let active = s.metadata.as_ref().is_none_or(|m| m.is_active(sample));
        let total = tree.sample_total(sample).unwrap_or(f64::NAN);
        out.push_str(&format!(
            "{sample}\t{}\t{total}",
            if active { "yes" } else { "no" }
        ));
        for field in fields {
            let value = s
                .metadata
                .as_ref()
                .and_then(|m| m.value(sample, field))
                .unwrap_or("");
            out.push('\t');
            out.push_str(value);
        }
        out.push('\n');
    }
    out
}

fn get_current_plot(app: &StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    let max_items = optional_count(args, "max_items")?.unwrap_or(describe::MAX_PLOT_ITEMS);
    let format = optional_str(args, "format")?.unwrap_or("description");
    let mut text = describe::plot(app, max_items);
    if app.plot_kind() != crate::plots::PlotKind::Custom {
        text.push_str(
            "\nget_plot_options says what each option takes (its choices) and the forms \
             this plot can take.\n",
        );
    }
    let mut outcome = Outcome::text(text);
    match format {
        "description" => {}
        "png" => {
            let png = crate::platform::encode_plot(app.figure(), "plot.png", 100.0)?;
            outcome.content.push(Content::Png(png));
        }
        "svg" => outcome
            .content
            .push(Content::Text(stamp_plot::svg::to_svg(app.figure()))),
        other => {
            return Err(format!(
                "Unknown format {other}: use description, png or svg."
            ))
        }
    }
    Ok(outcome)
}

fn list_plots(app: &StampApp) -> String {
    use crate::plots::PlotKind;
    let mode = app.mode;
    let mut out = String::from("Analysis types: ");
    out.push_str(
        &Mode::ALL
            .iter()
            .map(|m| m.name())
            .collect::<Vec<_>>()
            .join(", "),
    );
    out.push_str(&format!(
        "\nCurrent analysis: {}\nCurrent plot: {}\n\nPlots of this analysis, as `id`: name. \
         What a plot shows follows, then the forms it takes, each with the options that give \
         it. show_plot takes an id, a name, or the name of a form (\"violin plot\"), which \
         sets those options. get_plot_options lists every option of a plot and its choices.\n",
        mode.name(),
        describe::plot_id(app.plot_kind())
    ));
    for (group, kinds) in PlotKind::grouped(mode) {
        out.push_str(&format!("\n{}\n", group.name()));
        for kind in kinds {
            list_plot(&mut out, mode, kind);
            // The heatmap of groups is the heatmap with groups for columns.
            if kind == PlotKind::Heatmap && PlotKind::GroupHeatmap.is_offered(mode) {
                list_plot(&mut out, mode, PlotKind::GroupHeatmap);
            }
        }
    }
    // What the other analyses draw, so that a plot not listed above is
    // known to exist.
    let mut elsewhere = Vec::new();
    for kind in describe::ALL_PLOT_KINDS {
        if kind.is_offered(mode) {
            continue;
        }
        let modes: Vec<&str> = Mode::ALL
            .iter()
            .filter(|other| kind.is_offered(**other))
            .map(|other| other.name())
            .collect();
        if !modes.is_empty() {
            elsewhere.push(format!("{} ({})", kind.name(), modes.join(", ")));
        }
    }
    if !elsewhere.is_empty() {
        out.push_str(&format!(
            "\nPlots of the other analysis types (change the type with set_analysis 'mode', \
             then list_plots again): {}.\n",
            elsewhere.join("; ")
        ));
    }
    let custom = &app.session.custom_plots;
    if !custom.is_empty() {
        out.push_str(
            "\nPlots you drew (show one with show_plot and its name; change one with \
             show_custom_plot and its name as 'plot'):\n",
        );
        for (index, plot) in custom.iter().enumerate() {
            let shown = if app.plot_kind() == crate::plots::PlotKind::Custom
                && app.session.shown_custom == index
            {
                " (shown now)"
            } else {
                ""
            };
            out.push_str(&format!("- {}{shown}\n", plot.name));
        }
    }
    out
}

/// A plot of `mode` as list_plots lists it: its id and name, what it
/// shows, and its forms.
fn list_plot(out: &mut String, mode: Mode, kind: crate::plots::PlotKind) {
    let about = catalogue::about(mode, kind);
    let feature = if kind.uses_selected_feature(mode) {
        " Shows the selected feature only ('feature' of show_plot chooses it)."
    } else {
        ""
    };
    out.push_str(&format!(
        "- `{}`: {}. {}{feature}\n",
        describe::plot_id(kind),
        kind.name(),
        about.shows
    ));
    for form in about.forms {
        let name = form.names.first().copied().unwrap_or_default();
        out.push_str(&format!("    - {name}: {}. {}\n", form.what, form.options));
    }
}

/// What the options of every plot have in common, said once after the
/// options of a plot.
const OPTION_NOTES: &str = "Options not listed above are numbers, true/false, colors or \
    free text, as their values show. Give show_plot only the options to change, nested as \
    above: {\"box_plot\": {\"style\": \"Violin\"}}. A choice may be spelt as in STAMP's \
    window (\"Upper right in plot\"); a color is \"#rrggbb\" or a name (\"red\"). Widths \
    and heights are in inches, font sizes in points, angles in degrees.";

fn get_plot_options(app: &StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    let kind = match optional_str(args, "plot")? {
        Some(name) => plot_kind(app.mode, name)?.0,
        None => app.plot_kind(),
    };
    let all = serde_json::to_value(app.plot_settings()).map_err(|e| e.to_string())?;
    let shared: Map<String, Value> = describe::SHARED_OPTION_FIELDS
        .iter()
        .filter_map(|f| all.get(*f).map(|v| ((*f).to_string(), v.clone())))
        .collect();
    let shared = options::with_hex_colors(&Value::Object(shared));
    let mut text = format!(
        "Options of {} (id `{}`):\n```json\n{}\n```\nOptions shared by all plots:\n```json\n{}\n```\n",
        kind.name(),
        describe::plot_id(kind),
        serde_json::to_string_pretty(&describe::plot_options(app, kind)).unwrap_or_default(),
        serde_json::to_string_pretty(&shared).unwrap_or_default()
    );
    let mut fields: Vec<&str> = describe::option_fields(app.mode, kind).to_vec();
    fields.extend(describe::SHARED_OPTION_FIELDS);
    let described = options::described(app.plot_settings(), &fields);
    if !described.is_empty() {
        text.push_str("\nWhat these options take:\n");
        for (path, takes) in described {
            text.push_str(&format!("- {path}: {takes}\n"));
        }
    }
    let about = catalogue::about(app.mode, kind);
    if !about.forms.is_empty() {
        text.push_str("\nForms of this plot:\n");
        for form in about.forms {
            let name = form.names.first().copied().unwrap_or_default();
            text.push_str(&format!("- {name}: {}. {}\n", form.what, form.options));
        }
    }
    text.push('\n');
    text.push_str(OPTION_NOTES);
    Ok(Outcome::text(text))
}

/// The plot called `name`: by its id or STAMP's name for it, or by a name
/// people use for it or for one of its forms (whose options then come
/// with it).
fn plot_kind(
    mode: Mode,
    name: &str,
) -> Result<(crate::plots::PlotKind, Option<&'static catalogue::Form>), String> {
    if let Some(kind) = describe::plot_kind_named(name) {
        return Ok((kind, None));
    }
    catalogue::named(mode, name).ok_or_else(|| no_plot(mode, name, ""))
}

/// Why `name` names no plot, with the plots it may mean.
fn no_plot(mode: Mode, name: &str, also: &str) -> String {
    let alike: Vec<String> = catalogue::alike(mode, name)
        .into_iter()
        .take(6)
        .map(|kind| format!("{} (`{}`)", kind.name(), describe::plot_id(kind)))
        .collect();
    let meant = if alike.is_empty() {
        String::new()
    } else {
        format!(" Plots it may mean: {}.", alike.join(", "))
    };
    format!(
        "STAMP has no plot called {name}.{meant} list_plots describes every plot and its \
         forms{also}; if none of them shows it, show_custom_plot can draw it."
    )
}

fn show_plot(app: &mut StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    let mode = app.mode;
    let mut custom = None;
    let mut form = None;
    let kind = match optional_str(args, "plot")? {
        None => None,
        Some(name) => {
            // One of STAMP's plots by id or name, a plot the assistant
            // drew by its name, or a plot or form by a name people use.
            let found = match describe::plot_kind_named(name) {
                Some(kind) => Some((kind, None)),
                None => match app.session.custom_plot_named(name) {
                    Some(index) => {
                        custom = Some(index);
                        None
                    }
                    None => Some(
                        catalogue::named(mode, name)
                            .ok_or_else(|| no_plot(mode, name, " and the plots you drew"))?,
                    ),
                },
            };
            match found {
                Some((kind, its_form)) => {
                    if !kind.is_offered(mode) {
                        let modes: Vec<&str> = Mode::ALL
                            .iter()
                            .filter(|other| kind.is_offered(**other))
                            .map(|other| other.name())
                            .collect();
                        return Err(format!(
                            "The {} is not offered in the {} analysis: it is a plot of {}. \
                             set_analysis 'mode' changes the analysis; list_plots gives the \
                             plots of this one.",
                            kind.name(),
                            mode.name(),
                            modes.join(", ")
                        ));
                    }
                    form = its_form;
                    Some(kind)
                }
                None => None,
            }
        }
    };
    // The options of the form asked for by name, then those given.
    let mut patches: Vec<Map<String, Value>> = Vec::new();
    if let Some(form) = form {
        if let Ok(Value::Object(options)) = serde_json::from_str(form.options) {
            patches.push(options);
        }
    }
    match args.get("options") {
        None | Some(Value::Null) => {}
        Some(Value::Object(patch)) => patches.push(patch.clone()),
        Some(_) => return Err("'options' must be a JSON object.".to_string()),
    }
    let patched = |settings: &PlotSettings| -> Result<(PlotSettings, Vec<String>), String> {
        let mut settings = settings.clone();
        let mut notes = Vec::new();
        for patch in &patches {
            let (next, read_as) = patched_settings(&settings, patch)?;
            settings = next;
            notes.extend(read_as);
        }
        Ok((settings, notes))
    };
    // Refused before anything changes.
    if !patches.is_empty() {
        patched(app.plot_settings())?;
    }
    let feature = optional_str(args, "feature")?;
    if let Some(feature) = feature {
        if !app.has_feature(feature) {
            return Err(format!(
                "No feature named {feature} is in the current analysis; get_results lists them."
            ));
        }
    }
    app.remember_for_undo("show_plot");
    if let Some(kind) = kind {
        app.set_plot_kind(kind);
    }
    if let Some(index) = custom {
        app.choose_custom_plot(index);
    }
    let mut notes = vec!["Done.".to_string()];
    if !patches.is_empty() {
        // Onto the settings as choosing the plot left them (the heatmap's
        // columns follow the plot chosen).
        let (settings, read_as) = patched(app.plot_settings())?;
        app.set_plot_settings(settings);
        if let (Some(kind), Some(form)) = (kind, form) {
            notes.push(format!(
                "\"{}\" is the {} with {}: {}.",
                form.names.first().copied().unwrap_or_default(),
                kind.name(),
                form.options,
                form.what
            ));
        }
        notes.extend(read_as);
    }
    if let Some(feature) = feature {
        app.select_feature(feature);
    }
    Ok(Outcome::text(notes.join(" ")))
}

/// The most pairs of samples get_distances returns unless asked for more.
const DEFAULT_DISTANCE_PAIRS: usize = 5000;

/// A distance as it is written in a table: six decimal places at most.
fn distance_text(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn get_distances(app: &StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    let distance = match optional_str(args, "distance")? {
        Some(name) => Some(choose_distance(name)?),
        None => None,
    };
    let format = optional_str(args, "format")?.unwrap_or("matrix");
    if !matches!(format, "matrix" | "pairs") {
        return Err(format!("Unknown format {format}: use matrix or pairs."));
    }
    let most = optional_count(args, "rows")?.unwrap_or(DEFAULT_DISTANCE_PAIRS);
    let wanted: Option<Vec<&str>> = match args.get("samples") {
        None | Some(Value::Null) => None,
        Some(Value::Array(names)) => Some(
            names
                .iter()
                .map(|name| {
                    name.as_str()
                        .ok_or("'samples' must be a list of sample names.")
                })
                .collect::<Result<_, _>>()?,
        ),
        Some(_) => return Err("'samples' must be a list of sample names.".to_string()),
    };
    // Which samples, before anything is computed: the answer may be that
    // there are too many.
    let Some((all, _)) = app.session.community_samples(app.mode) else {
        // Why not, as the calculation says it.
        return Err(
            crate::plots::sample_distances(&app.session, app.mode, distance)
                .err()
                .unwrap_or_default(),
        );
    };
    let chosen: Vec<usize> = match &wanted {
        None => (0..all.len()).collect(),
        Some(names) => {
            let mut chosen = Vec::new();
            for name in names {
                let sample = choose_string("sample", name, &all)?;
                let index = all.iter().position(|s| *s == sample).unwrap_or_default();
                if !chosen.contains(&index) {
                    chosen.push(index);
                }
            }
            chosen
        }
    };
    if chosen.len() < 2 {
        return Err("Distances are between samples: name at least two.".to_string());
    }
    let pairs = chosen.len() * (chosen.len() - 1) / 2;
    if pairs > most {
        return Err(format!(
            "The {} samples have {pairs} pairs, more than 'rows' ({most}). Name the samples \
             you want in 'samples', or give 'rows' as {pairs} or more for all of them.",
            chosen.len()
        ));
    }
    let found = crate::plots::sample_distances(&app.session, app.mode, distance)?;
    let mut out = format!(
        "# Distances between samples ({})\n\n- Analysis: {}\n- Profile level: {}\n- Samples: \
         {} of the {} in the analysis ({pairs} pairs)\n",
        found.distance.name(),
        app.mode.name(),
        app.session.profile_level,
        chosen.len(),
        found.samples.len(),
    );
    if let Some(depth) = found.depth {
        out.push_str(&format!(
            "- Samples rarefied to {depth} sequences each before measuring\n"
        ));
    }
    out.push_str(
        "- The distances the distance heatmap, the sample dendrogram, the distance box plot \
         and the community tests use\n\n```tsv\n",
    );
    let name = |i: usize| found.samples[chosen[i]].as_str();
    let value = |i: usize, j: usize| distance_text(found.matrix.get(chosen[i], chosen[j]));
    if format == "matrix" {
        out.push_str("Sample");
        for j in 0..chosen.len() {
            out.push('\t');
            out.push_str(name(j));
        }
        out.push('\n');
        for i in 0..chosen.len() {
            out.push_str(name(i));
            for j in 0..chosen.len() {
                out.push('\t');
                out.push_str(&value(i, j));
            }
            out.push('\n');
        }
    } else {
        let grouped = found.groups.iter().any(Option::is_some);
        let group = |i: usize| found.groups[chosen[i]].as_deref().unwrap_or("");
        out.push_str(if grouped {
            "Sample 1\tSample 2\tGroup 1\tGroup 2\tDistance\n"
        } else {
            "Sample 1\tSample 2\tDistance\n"
        });
        for i in 0..chosen.len() {
            for j in i + 1..chosen.len() {
                if grouped {
                    out.push_str(&format!(
                        "{}\t{}\t{}\t{}\t{}\n",
                        name(i),
                        name(j),
                        group(i),
                        group(j),
                        value(i, j)
                    ));
                } else {
                    out.push_str(&format!("{}\t{}\t{}\n", name(i), name(j), value(i, j)));
                }
            }
        }
    }
    out.push_str("```\n");
    Ok(Outcome::text(out))
}

/// The longest name a custom plot may have.
const MAX_CUSTOM_NAME: usize = 80;

/// Why `name` names none of the plots the assistant drew.
fn no_custom_plot(app: &StampApp, name: &str) -> String {
    let names: Vec<&str> = app
        .session
        .custom_plots
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    if names.is_empty() {
        format!("There is no plot named {name}: you have not drawn any yet.")
    } else {
        format!(
            "There is no plot named {name}; the plots you drew are: {}.",
            names.join(", ")
        )
    }
}

fn show_custom_plot(app: &mut StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    // The plot changed, if it is not a new one.
    let replace = match optional_str(args, "plot")? {
        Some(name) => Some(
            app.session
                .custom_plot_named(name)
                .ok_or_else(|| no_custom_plot(app, name))?,
        ),
        None => None,
    };
    let listed = match optional_str(args, "name")?.map(str::trim) {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => {
            return Err(format!(
                "show_custom_plot needs 'name': a short name of the plot's own, saying what it \
                 shows (for example \"Bacteroidetes by enterotype\"), which it is listed as \
                 under \"Drawn by the assistant\".{}",
                match replace {
                    Some(index) => format!(
                        " To keep the name of the plot you are changing, give \"name\": \"{}\".",
                        app.session.custom_plots[index].name
                    ),
                    None => String::new(),
                }
            ))
        }
    };
    if listed.chars().count() > MAX_CUSTOM_NAME {
        return Err(format!(
            "The name {listed} is too long: give one of at most {MAX_CUSTOM_NAME} characters."
        ));
    }
    if describe::plot_kind_named(&listed).is_some() {
        return Err(format!(
            "{listed} is the name of one of STAMP's own plots: give the plot a name of its own."
        ));
    }
    if let Some(index) = app.session.custom_plot_named(&listed) {
        if Some(index) != replace {
            let existing = &app.session.custom_plots[index].name;
            return Err(format!(
                "You already drew a plot named {existing}. To change that plot, give \
                 \"plot\": \"{existing}\" (and its name, or a new one); for a new plot, give a \
                 name that no other plot has."
            ));
        }
    }
    let spec = match args.get("spec") {
        Some(Value::Object(spec)) => Value::Object(spec.clone()),
        // Some clients send objects as text.
        Some(Value::String(text)) => {
            serde_json::from_str(text).map_err(|e| format!("'spec' is not valid JSON: {e}"))?
        }
        None | Some(Value::Null) => {
            return Err(
                "show_custom_plot needs 'spec', the plot described in Vega-Lite (a JSON \
                 object). To show a plot you drew before, use show_plot with its name."
                    .to_string(),
            )
        }
        Some(_) => return Err("'spec' must be a JSON object.".to_string()),
    };
    let mut tables = std::collections::HashMap::new();
    for name in stamp_plot::custom::data_names(&spec) {
        if !crate::plots::CUSTOM_DATA.contains(&name.as_str()) {
            // The plot reports it, with the names there are.
            continue;
        }
        let table = if name == "results" {
            let table = app.results_table().clone();
            crate::plots::custom_table(&app.session, &name, (&table.headings, &table.rows))
        } else {
            crate::plots::custom_table(&app.session, &name, (&[], &[]))
        }
        .map_err(|e| format!("The data '{name}' is not available: {e}"))?;
        tables.insert(name, std::sync::Arc::new(table));
    }
    let plot = crate::plots::CustomPlot::new(listed.clone(), spec, tables);
    // Drawn here first, so that a plot that cannot be drawn changes nothing.
    let built =
        stamp_plot::axes::with_fonts(app.plot_settings().fonts, || plot.build(&app.session))
            .map_err(|e| format!("The plot could not be drawn: {e}. Nothing was changed."))?;
    app.remember_for_undo("show_custom_plot");
    app.show_custom_plot(plot, replace);
    let mut text = if replace.is_some() {
        format!("Done: changed the plot {listed}.")
    } else {
        format!(
            "Done: added the plot {listed} under \"Drawn by the assistant\". To change it, give \
             \"plot\": \"{listed}\"."
        )
    };
    if !built.notes.is_empty() {
        text.push_str("\nNotes on the description: ");
        text.push_str(&built.notes.join("; "));
        text.push('.');
    }
    Ok(Outcome::text(text))
}

/// Add a metadata field with the values the assistant gives.
fn add_metadata_field(app: &mut StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    use std::collections::HashMap;
    const KNOWN: [&str; 4] = ["field", "values", "groups", "default"];
    if let Some(key) = args.keys().find(|k| !KNOWN.contains(&k.as_str())) {
        return Err(format!(
            "add_metadata_field has no setting {key}; it takes {}.",
            KNOWN.join(", ")
        ));
    }
    if app.session.tree.is_none() {
        return Err("No profile is loaded: there are no samples to give a field.".to_string());
    }
    let field = optional_str(args, "field")?
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .ok_or("add_metadata_field needs 'field', the name of the new field.")?;
    let default = optional_str(args, "default")?.unwrap_or("");
    // Some clients send objects as text.
    let object = |key: &str| -> Result<Option<Map<String, Value>>, String> {
        match args.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Object(map)) => Ok(Some(map.clone())),
            Some(Value::String(text)) => match serde_json::from_str(text) {
                Ok(Value::Object(map)) => Ok(Some(map)),
                _ => Err(format!("'{key}' must be a JSON object.")),
            },
            Some(_) => Err(format!("'{key}' must be a JSON object.")),
        }
    };
    let mut values: HashMap<String, String> = HashMap::new();
    match (object("values")?, object("groups")?) {
        (Some(_), Some(_)) => {
            return Err("Give the values as 'values' or as 'groups', not both.".to_string())
        }
        (None, None) => {
            return Err(
                "Give the values of the field: 'values' (sample name to value) or \
                        'groups' (value to its samples)."
                    .to_string(),
            )
        }
        (Some(map), None) => {
            for (sample, value) in map {
                let value = match value {
                    Value::String(text) => text,
                    Value::Null => String::new(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    _ => return Err(format!("The value of {sample} must be text or a number.")),
                };
                values.insert(sample, value);
            }
        }
        (None, Some(map)) => {
            for (value, samples) in map {
                let Value::Array(samples) = samples else {
                    return Err(format!("The samples of {value} must be a list of names."));
                };
                for sample in samples {
                    let Value::String(sample) = sample else {
                        return Err(format!("The samples of {value} must be a list of names."));
                    };
                    if let Some(other) = values.insert(sample.clone(), value.clone()) {
                        if other != value {
                            return Err(format!(
                                "{sample} is listed under both {other} and {value}."
                            ));
                        }
                    }
                }
            }
        }
    }
    app.remember_for_undo("add_metadata_field");
    let made = app.session.metadata.is_none();
    app.add_metadata_field(field, &values, default)
        .map_err(|e| format!("{e} Nothing was changed. get_samples lists the samples."))?;
    let Some(metadata) = &app.session.metadata else {
        return Err("The field could not be added.".to_string());
    };
    let samples = metadata.samples();
    let given = samples
        .iter()
        .filter(|s| {
            metadata
                .value(s, field)
                .is_some_and(|v| !stamp_core::metadata::is_missing(v))
        })
        .count();
    let mut out = format!(
        "Added the metadata field {field}: {given} of the {} samples have a value.",
        samples.len()
    );
    if given < samples.len() {
        out.push_str(" Samples without one are left out of analyses that use the field.");
    }
    if app.session.numeric_fields().iter().any(|f| f == field) {
        out.push_str(" It holds numbers.");
    } else {
        let values = metadata.unique_values(field);
        let shown: Vec<String> = values
            .iter()
            .take(20)
            .map(|v| {
                let n = samples
                    .iter()
                    .filter(|s| metadata.value(s, field) == Some(*v))
                    .count();
                format!("{v} ({n})")
            })
            .collect();
        out.push_str(&format!(" Its values: {}", shown.join(", ")));
        if values.len() > shown.len() {
            out.push_str(&format!(" and {} more", values.len() - shown.len()));
        }
        out.push('.');
    }
    if made {
        out.push_str(&format!(
            " No metadata was loaded, so STAMP made metadata for the samples of the profile, \
             and they are grouped by {field}."
        ));
    } else {
        out.push_str(" set_analysis with group_field uses it to group the samples.");
    }
    out.push_str(
        "\nThe field exists only in this session of STAMP: it is in no metadata file (it is \
         kept if the user saves the session with File > Save session). Ask the user whether \
         they want a metadata file with this field as well; if they do, write it with \
         save_metadata_file.",
    );
    Ok(Outcome::text(out))
}

/// Write the session's metadata as a metadata file.
fn save_metadata_file(app: &mut StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    let path = optional_str(args, "path")?.ok_or("save_metadata_file needs 'path'.")?;
    let overwrite = match args.get("overwrite") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("'overwrite' must be true or false.".to_string()),
    };
    if let Some(key) = args
        .keys()
        .find(|k| !["path", "overwrite"].contains(&k.as_str()))
    {
        return Err(format!(
            "save_metadata_file has no setting {key}; it takes path and overwrite."
        ));
    }
    let Some(metadata) = &app.session.metadata else {
        return Err("No metadata is loaded: there is nothing to write.".to_string());
    };
    let full = full_path(path)?;
    if full.is_dir() {
        return Err(format!(
            "{path} is a folder: give the path of the file to write."
        ));
    }
    if full.exists() && !overwrite {
        return Err(format!(
            "{path} exists already. Ask the user whether to replace it, and give \
             'overwrite': true if they agree, or choose another name. Nothing was written."
        ));
    }
    std::fs::write(&full, crate::session_file::metadata_text(metadata))
        .map_err(|e| format!("Could not write {path}: {e}."))?;
    Ok(Outcome::text(format!(
        "Wrote {path}: {} samples; fields {}. STAMP (File > Load metadata) and STAMP v2 can \
         load it with the profile.",
        metadata.samples().len(),
        metadata.fields().join(", ")
    )))
}

fn switch_samples(app: &mut StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    let active = match args.get("active") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("'active' must be true or false.".to_string()),
    };
    let Some(metadata) = &app.session.metadata else {
        return Err(
            "Samples are switched on and off through the metadata: the user has to load a \
             metadata file first."
                .to_string(),
        );
    };
    let all_samples: Vec<String> = metadata.samples().to_vec();
    let fields: Vec<String> = metadata.fields().to_vec();
    // As everywhere else, null is the same as leaving a key out.
    let samples = args.get("samples").filter(|v| !v.is_null());
    let rule = args.get("where").filter(|v| !v.is_null());
    let all = match args.get("all") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("'all' must be true or false.".to_string()),
    };
    let given = [samples.is_some(), rule.is_some(), all];
    if given.iter().filter(|g| **g).count() != 1 {
        return Err("Give exactly one of 'samples', 'where' or 'all'.".to_string());
    }
    let chosen: Vec<String> = if all {
        all_samples.clone()
    } else if let Some(samples) = samples {
        let Some(samples) = samples.as_array() else {
            return Err("'samples' must be a list of sample names.".to_string());
        };
        let mut chosen = Vec::new();
        for sample in samples {
            let name = sample
                .as_str()
                .ok_or("'samples' must be a list of names.")?;
            chosen.push(choose_string("sample", name, &all_samples)?);
        }
        chosen
    } else {
        let Some(Value::Object(rule)) = rule else {
            return Err("'where' must be an object with field, relation and value.".to_string());
        };
        const RULE_KEYS: [&str; 3] = ["field", "relation", "value"];
        let unknown: Vec<&str> = rule
            .keys()
            .map(String::as_str)
            .filter(|key| !RULE_KEYS.contains(key))
            .collect();
        if !unknown.is_empty() {
            return Err(format!(
                "'where' does not take {}: give only 'field', 'relation' (=, < or >) and \
                 'value'.",
                unknown
                    .iter()
                    .map(|key| format!("'{key}'"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let field = optional_str(rule, "field")?.ok_or("'where' needs a 'field'.")?;
        let field = choose_string("metadata field", field, &fields)?;
        let value = match rule.get("value") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            None | Some(Value::Null) => return Err("'where' needs a 'value'.".to_string()),
            Some(_) => return Err("The 'value' of 'where' must be a string or a number.".into()),
        };
        let relation = match optional_str(rule, "relation")?.unwrap_or("=") {
            "=" | "==" => crate::session::Relation::Equal,
            "<" => crate::session::Relation::Less,
            ">" => crate::session::Relation::Greater,
            other => return Err(format!("Unknown relation '{other}': use =, < or >.")),
        };
        let numeric = metadata.is_numeric(&field);
        let is_number = stamp_core::metadata::number(&value).is_some();
        if numeric && !is_number && relation != crate::session::Relation::Equal {
            return Err(format!(
                "{field} holds numbers: compare it with a number, not '{value}'. Samples \
                 with no value for {field} match no comparison."
            ));
        }
        // "=" takes the value as the metadata spells it, if it only differs
        // in case or punctuation (a number is compared as a number).
        let value = if relation == crate::session::Relation::Equal && !(numeric && is_number) {
            let values: Vec<String> = metadata
                .unique_values(&field)
                .into_iter()
                .map(str::to_string)
                .collect();
            choose_string(&format!("value of {field}"), &value, &values)?
        } else {
            value
        };
        let chosen = app.session.samples_matching(&field, relation, &value);
        if chosen.is_empty() {
            return Err(format!(
                "No sample has {field} {} {value}.",
                relation.name()
            ));
        }
        chosen
    };
    app.remember_for_undo("switch_samples");
    app.session.set_samples_active(&chosen, active);
    app.redraw_plot();
    let on = app
        .session
        .metadata
        .as_ref()
        .map_or(0, |m| m.active_samples().len());
    Ok(Outcome::text(format!(
        "{} {} sample(s); {on} of {} samples are now switched on.",
        if active {
            "Switched on"
        } else {
            "Switched off"
        },
        chosen.len(),
        all_samples.len()
    )))
}

fn set_plot_fonts(app: &mut StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    if args.is_empty() {
        return Err("Give at least one of tick_labels, axis_labels, legend or font.".to_string());
    }
    let mut settings = app.plot_settings().clone();
    let size = |key: &str| -> Result<Option<f64>, String> {
        match args.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => {
                let size = value
                    .as_f64()
                    .ok_or_else(|| format!("'{key}' must be a size in points."))?;
                if !(4.0..=36.0).contains(&size) {
                    return Err(format!("'{key}' must be between 4 and 36 points."));
                }
                Ok(Some(size))
            }
        }
    };
    let fonts = &mut settings.fonts;
    if let Some(size) = size("tick_labels")? {
        fonts.tick = size;
    }
    if let Some(size) = size("axis_labels")? {
        fonts.axis_label = size;
    }
    if let Some(size) = size("legend")? {
        fonts.legend = size;
    }
    if let Some(font) = optional_str(args, "font")? {
        fonts.family = choose("font", font, &stamp_plot::text::PlotFont::ALL, |f| {
            f.name().to_string()
        })?;
    }
    let text = format!(
        "Plot text: ticks {} pt, axis labels {} pt, legends {} pt, font {}.",
        fonts.tick,
        fonts.axis_label,
        fonts.legend,
        fonts.family.name()
    );
    app.remember_for_undo("set_plot_fonts");
    app.set_plot_settings(settings);
    Ok(Outcome::text(text))
}

fn set_group_colors(app: &mut StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    let Some(Value::Object(colors)) = args.get("colors") else {
        return Err("'colors' must be an object of group names and colors.".to_string());
    };
    if colors.is_empty() {
        return Err("Give at least one group and its color.".to_string());
    }
    let mut groups: Vec<String> = app
        .session
        .grouping()
        .map(|g| g.names().map(str::to_string).collect())
        .unwrap_or_default();
    if groups.is_empty() {
        return Err(
            "There are no groups: load metadata and choose a group field first.".to_string(),
        );
    }
    groups.push(stamp_core::ALL_OTHER_SAMPLES.to_string());
    // Everything is checked before anything is changed.
    let mut chosen = Vec::new();
    for (name, color) in colors {
        let group = choose_string("group", name, &groups)?;
        let color = color.as_str().and_then(parse_color).ok_or_else(|| {
            format!(
                "'{color}' is not a color: use #rrggbb or a name such as red, blue, green, \
                     orange, purple or grey."
            )
        })?;
        chosen.push((group, color));
    }
    app.remember_for_undo("set_group_colors");
    let mut done = Vec::new();
    for (group, color) in chosen {
        if group == stamp_core::ALL_OTHER_SAMPLES {
            app.session.other_samples_color = color;
            app.redraw_plot();
        } else {
            app.session.set_group_color(&group, color);
        }
        done.push(format!("{group}: {}", color.to_hex()));
    }
    Ok(Outcome::text(format!("Colors set: {}.", done.join(", "))))
}

/// A color from `#rrggbb`, `rrggbb` or a common color name.
pub fn parse_color(text: &str) -> Option<stamp_plot::Color> {
    if let Some(color) = stamp_plot::Color::from_hex(text.trim()) {
        return Some(color);
    }
    let hex = match simplified(text).as_str() {
        "red" => "#e41a1c",
        "blue" => "#377eb8",
        "green" => "#4daf4a",
        "purple" => "#984ea3",
        "orange" => "#ff7f00",
        "yellow" => "#ffd92f",
        "brown" => "#a65628",
        "pink" => "#f781bf",
        "grey" | "gray" => "#999999",
        "lightgrey" | "lightgray" => "#d9d9d9",
        "darkgrey" | "darkgray" => "#555555",
        "black" => "#000000",
        "white" => "#ffffff",
        "cyan" => "#17becf",
        "magenta" => "#e7298a",
        "teal" => "#1b9e77",
        "navy" => "#1f3a93",
        "olive" => "#808000",
        "maroon" => "#800000",
        "gold" => "#d4a017",
        "lightblue" => "#a6cee3",
        "darkblue" => "#08519c",
        "lightgreen" => "#b2df8a",
        "darkgreen" => "#1a7a1a",
        "darkred" => "#a50f15",
        _ => return None,
    };
    stamp_plot::Color::from_hex(hex)
}

/// The plot settings with a JSON patch merged in (RFC 7386: objects are
/// merged, other values replaced), and what was read as something else:
/// values may be given loosely ([`options::merge_into`]: a choice however
/// it is spelt, a color by `#rrggbb` or name).
fn patched_settings(
    settings: &PlotSettings,
    patch: &Map<String, Value>,
) -> Result<(PlotSettings, Vec<String>), String> {
    let mut value = serde_json::to_value(settings).map_err(|e| e.to_string())?;
    let known = value
        .as_object()
        .map(|o| o.keys().cloned().collect::<Vec<_>>());
    for key in patch.keys() {
        if !known.as_ref().is_some_and(|k| k.contains(key)) {
            return Err(format!(
                "Plots have no option {key}; get_plot_options gives the options."
            ));
        }
    }
    let as_color = |text: &str| parse_color(text).and_then(|c| serde_json::to_value(c).ok());
    let mut notes = Vec::new();
    options::merge_into(
        &mut value,
        &mut Vec::new(),
        "",
        &Value::Object(patch.clone()),
        &as_color,
        &mut notes,
    )?;
    let patched: PlotSettings =
        serde_json::from_value(value).map_err(|e| format!("These options are not valid: {e}"))?;
    Ok((patched, notes))
}

/// The choice whose name matches `wanted`.
fn choose<T: Copy>(
    what: &str,
    wanted: &str,
    choices: &[T],
    name: impl Fn(T) -> String,
) -> Result<T, String> {
    let simple = simplified(wanted);
    choices
        .iter()
        .copied()
        .find(|c| simplified(&name(*c)) == simple)
        .ok_or_else(|| {
            let names: Vec<String> = choices.iter().map(|c| format!("'{}'", name(*c))).collect();
            format!("Unknown {what} '{wanted}'. Choices: {}.", names.join(", "))
        })
}

/// The distance named: as the window names it, or with plain letters
/// ("Sorensen" for Sørensen), since names are compared by their ASCII
/// letters and digits.
fn choose_distance(wanted: &str) -> Result<Distance, String> {
    let plain = |name: &str| name.replace('ø', "o").replace('Ø', "O");
    choose("distance", &plain(wanted), &Distance::ALL, |d| {
        plain(d.name())
    })
}

fn choose_string(what: &str, wanted: &str, choices: &[String]) -> Result<String, String> {
    let simple = simplified(wanted);
    choices
        .iter()
        .find(|c| **c == wanted)
        .or_else(|| choices.iter().find(|c| simplified(c) == simple))
        .cloned()
        .ok_or_else(|| {
            let shown: Vec<&str> = choices.iter().take(50).map(String::as_str).collect();
            let more = if choices.len() > 50 { ", ..." } else { "" };
            format!(
                "Unknown {what} '{wanted}'. Choices: {}{more}.",
                shown.join(", ")
            )
        })
}

/// Open the files named by the assistant: a profile, its metadata, or
/// both. Every file is read before anything changes.
fn load_data(app: &mut StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    let profile: Vec<&str> = match args.get("profile") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::String(path)) => vec![path.as_str()],
        Some(Value::Array(paths)) => paths
            .iter()
            .map(Value::as_str)
            .collect::<Option<_>>()
            .ok_or("'profile' must be a path or a list of paths.")?,
        Some(_) => return Err("'profile' must be a path or a list of paths.".to_string()),
    };
    let metadata = optional_str(args, "metadata")?;
    let groups = optional_str(args, "mothur_groups")?;
    let names = optional_str(args, "mothur_names")?;
    // Outer `None`: not given (STAMP chooses); inner `None`: the ids alone.
    let biom_field = match args.get("biom_metadata_field") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(field)) => Some(Some(field.as_str())),
        Some(_) => return Err("'biom_metadata_field' must be a string or null.".to_string()),
    };
    if profile.is_empty() {
        if metadata.is_none() {
            return Err("Give 'profile', 'metadata' or both.".to_string());
        }
        if groups.is_some() || names.is_some() || biom_field.is_some() {
            return Err(
                "'biom_metadata_field', 'mothur_groups' and 'mothur_names' go with 'profile'."
                    .to_string(),
            );
        }
        if app.session.tree.is_none() {
            return Err(
                "No profile is loaded: give 'profile' as well as 'metadata'. Nothing was \
                 changed."
                    .to_string(),
            );
        }
    }
    let unchanged = |error: String| format!("{error} Nothing was changed.");
    let profile = profile
        .into_iter()
        .map(read_file)
        .collect::<Result<Vec<_>, _>>()
        .map_err(unchanged)?;
    let metadata = metadata.map(read_file).transpose().map_err(unchanged)?;
    let groups = groups.map(read_file).transpose().map_err(unchanged)?;
    let names = names.map(read_file).transpose().map_err(unchanged)?;

    let mut out = Vec::new();
    let loaded_profile = !profile.is_empty();
    if loaded_profile {
        load_profile(app, profile, biom_field, groups, names).map_err(unchanged)?;
        let s = &app.session;
        if let Some(tree) = &s.tree {
            out.push(format!(
                "Loaded the profile {}: {} samples; hierarchy: {}.",
                s.profile_name,
                tree.num_samples(),
                tree.hierarchy_headings().join(" > ")
            ));
        }
    }
    match metadata {
        Some(file) => match app.use_metadata(&file.name, &file.text()) {
            Ok(()) => {
                let s = &app.session;
                if let Some(m) = &s.metadata {
                    out.push(format!(
                        "Loaded the metadata {}: {} samples of the profile; fields: {}.",
                        s.metadata_name,
                        m.samples().len(),
                        m.fields().join(", ")
                    ));
                }
                if !s.warnings.is_empty() {
                    out.push(format!("Warnings: {}", s.warnings.join(" ")));
                }
            }
            // The profile has changed: say what did not.
            Err(message) if loaded_profile => out.push(format!(
                "The metadata {} could not be used, so no metadata is loaded: {message}",
                file.name
            )),
            Err(message) => {
                return Err(unchanged(format!(
                    "Could not load {}: {message}",
                    file.name
                )))
            }
        },
        None if loaded_profile => out.push(
            "No metadata is loaded; give 'metadata' to load a file for this profile.".to_string(),
        ),
        None => {}
    }
    if loaded_profile {
        out.push("Earlier changes can no longer be undone.".to_string());
    }
    Ok(Outcome::text(out.join("\n")))
}

/// Open a profile as File > Load profile does, making for a BIOM table or
/// mothur file the choices its dialog would ask for. An error if it could
/// not be loaded, when the profile loaded before stays.
fn load_profile(
    app: &mut StampApp,
    files: Vec<crate::platform::OpenedFile>,
    biom_field: Option<Option<&str>>,
    groups: Option<crate::platform::OpenedFile>,
    names: Option<crate::platform::OpenedFile>,
) -> Result<(), String> {
    let before = app.session.tree.clone();
    let mothur = groups.is_some() || names.is_some();
    app.open_profile_files(files);
    match app.pending_profile() {
        Some("BIOM") => {
            if mothur {
                app.cancel_pending_profile();
                return Err("This is a BIOM table, not a mothur taxonomy file.".to_string());
            }
            if let Some(field) = biom_field {
                app.choose_biom_field(field);
            }
            app.accept_pending_profile();
        }
        Some("mothur") => match groups {
            Some(groups) => {
                app.choose_mothur_files(groups, names);
                app.accept_pending_profile();
            }
            None => {
                app.cancel_pending_profile();
                return Err("A mothur taxonomy file needs its groups file: give \
                            'mothur_groups'."
                    .to_string());
            }
        },
        Some(_) => {
            app.cancel_pending_profile();
            return Err(
                "Could not load the profile: its format could not be determined.".to_string(),
            );
        }
        // Loaded already, or failed.
        None => {}
    }
    let loaded = match (&before, &app.session.tree) {
        (Some(before), Some(now)) => !std::sync::Arc::ptr_eq(before, now),
        (None, Some(_)) => true,
        (_, None) => false,
    };
    if loaded {
        Ok(())
    } else {
        app.cancel_pending_profile();
        Err(app
            .notice()
            .unwrap_or("STAMP could not read the profile.")
            .to_string())
    }
}

/// The largest file `load_data` reads.
const MAX_FILE_BYTES: u64 = 2 << 30;

/// The file at `path`, given by the assistant: a full path, in which "~"
/// stands for the home folder.
fn full_path(path: &str) -> Result<std::path::PathBuf, String> {
    use std::path::PathBuf;
    let home = || {
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
    };
    let full = match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => home()
            .map(|home| home.join(rest.trim_start_matches(['/', '\\'])))
            .unwrap_or_else(|| PathBuf::from(path)),
        _ => PathBuf::from(path),
    };
    if !full.is_absolute() {
        return Err(format!(
            "{path} is not a full path: give the whole path of the file (\"~/\" stands for \
             the home folder)."
        ));
    }
    Ok(full)
}

/// Read a file named by the assistant, by its full path.
fn read_file(path: &str) -> Result<crate::platform::OpenedFile, String> {
    use std::path::Path;
    let full = full_path(path)?;
    let could_not_read = |e: std::io::Error| format!("Could not read {path}: {e}.");
    let metadata = std::fs::metadata(&full).map_err(could_not_read)?;
    if metadata.is_dir() {
        return Err(format!(
            "{path} is a folder: give the files in it (several files of one profiler, such \
             as Kraken reports, are combined)."
        ));
    }
    // Not a device or a pipe, which could be read without end (and the
    // window waits while this one is read).
    if !metadata.is_file() {
        return Err(format!("{path} is not a file."));
    }
    let too_large = || {
        format!(
            "{path} is too large to open this way (over {} GB): the user can open it with \
             File > Load profile file.",
            MAX_FILE_BYTES >> 30
        )
    };
    if metadata.len() > MAX_FILE_BYTES {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&full)
        .and_then(|file| {
            use std::io::Read;
            file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)
        })
        .map_err(could_not_read)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(too_large());
    }
    let name = Path::new(&full)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    crate::platform::OpenedFile::new(name, bytes)
}

fn optional_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(format!("'{key}' must be a string.")),
    }
}

fn optional_count(args: &Map<String, Value>, key: &str) -> Result<Option<usize>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .map(|n| Some(n as usize))
            .ok_or_else(|| format!("'{key}' must be a whole number of at least zero.")),
    }
}

fn set_analysis(app: &mut StampApp, args: &Map<String, Value>) -> Result<Outcome, String> {
    if args.is_empty() {
        return Err("Give at least one setting to change.".to_string());
    }
    let Some(tree) = app.session.tree.clone() else {
        return Err("No profile is loaded: the user has to load one first.".to_string());
    };
    // Everything is checked before anything is changed, so that a mistake
    // leaves the session as it was.
    let mode = match optional_str(args, "mode")? {
        Some(name) => choose("analysis type", name, &Mode::ALL, |m| m.name().to_string())?,
        None => app.mode,
    };
    let headings: Vec<String> = tree.hierarchy_headings().to_vec();
    let profile_level = optional_str(args, "profile_level")?
        .map(|l| choose_string("profile level", l, &headings))
        .transpose()?;
    let parent_level = match optional_str(args, "parent_level")? {
        None => None,
        Some(name) if simplified(name) == "entiresample" => Some(None),
        Some(name) => Some(Some(choose_string("parent level", name, &headings)?)),
    };
    let level = profile_level
        .clone()
        .unwrap_or_else(|| app.session.profile_level.clone());
    if let Some(Some(parent)) = &parent_level {
        let depth = |h: &str| headings.iter().position(|x| x == h);
        if depth(parent) >= depth(&level) {
            return Err(format!(
                "The parent level must be above the profile level ({level})."
            ));
        }
    }
    let metadata_fields: Vec<String> = app
        .session
        .metadata
        .as_ref()
        .map(|m| m.fields().to_vec())
        .unwrap_or_default();
    let needs_metadata = |key: &str| -> Result<(), String> {
        if metadata_fields.is_empty() {
            Err(format!(
                "'{key}' needs metadata: the user has to load a metadata file."
            ))
        } else {
            Ok(())
        }
    };
    let group_field = match optional_str(args, "group_field")? {
        Some(field) => {
            needs_metadata("group_field")?;
            Some(choose_string("metadata field", field, &metadata_fields)?)
        }
        None => None,
    };
    let group_names: Vec<String> = {
        let field = group_field
            .clone()
            .or_else(|| app.session.group_field.clone());
        app.session
            .metadata
            .as_ref()
            .zip(field)
            .and_then(|(m, f)| m.groups(&f).ok())
            .map(|g| g.in_order(&app.session.chosen_group_order()))
            .map(|g| g.names().map(str::to_string).collect())
            .unwrap_or_default()
    };
    let group = |key: &str| -> Result<Option<String>, String> {
        match optional_str(args, key)? {
            Some(name) => {
                needs_metadata(key)?;
                Ok(Some(choose_string("group", name, &group_names)?))
            }
            None => Ok(None),
        }
    };
    let group1 = group("group1")?;
    let group2 = match args.get("group2") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(name)) if simplified(name) == "allothersamples" => Some(None),
        Some(_) => Some(group("group2")?),
    };
    let groups = match args.get("groups") {
        None | Some(Value::Null) => None,
        Some(Value::Array(items)) => {
            needs_metadata("groups")?;
            let mut chosen = Vec::new();
            for item in items {
                let name = item.as_str().ok_or("'groups' must be a list of names.")?;
                chosen.push(choose_string("group", name, &group_names)?);
            }
            chosen.sort();
            chosen.dedup();
            if chosen.len() < 2 {
                return Err("A multiple-group analysis needs at least two groups.".to_string());
            }
            Some(chosen)
        }
        Some(_) => return Err("'groups' must be a list of names.".to_string()),
    };
    let pair_field = match args.get("pair_field") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(field)) => {
            needs_metadata("pair_field")?;
            Some(Some(choose_string(
                "metadata field",
                field,
                &metadata_fields,
            )?))
        }
        Some(_) => return Err("'pair_field' must be a string or null.".to_string()),
    };
    let adjust_for = match args.get("adjust_for") {
        None | Some(Value::Null) => None,
        Some(Value::Array(items)) => {
            let mut chosen = Vec::new();
            for item in items {
                let name = item
                    .as_str()
                    .ok_or("'adjust_for' must be a list of field names.")?;
                needs_metadata("adjust_for")?;
                let field = choose_string("metadata field", name, &metadata_fields)?;
                if !chosen.contains(&field) {
                    chosen.push(field);
                }
            }
            Some(chosen)
        }
        Some(_) => return Err("'adjust_for' must be a list of field names.".to_string()),
    };
    let distance = optional_str(args, "distance")?
        .map(choose_distance)
        .transpose()?;
    let rarefy = match args.get("rarefy") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(rarefy)) => Some(*rarefy),
        Some(_) => return Err("'rarefy' must be true or false.".to_string()),
    };
    let permutations = optional_count(args, "permutations")?;
    if permutations.is_some_and(|n| !PERMUTATIONS.contains(&n)) {
        return Err(format!(
            "'permutations' must be from {}.",
            permutations_range_text()
        ));
    }
    let diversity_test = optional_str(args, "diversity_test")?
        .map(|wanted| {
            let simple = simplified(wanted);
            DiversityTest::ALL
                .into_iter()
                .find(|t| {
                    simplified(t.two_groups().name()) == simple
                        || simplified(t.multiple_groups().name()) == simple
                })
                .ok_or_else(|| {
                    let names: Vec<String> = DiversityTest::ALL
                        .iter()
                        .map(|t| format!("'{}'", t.long_name()))
                        .collect();
                    format!(
                        "Unknown diversity test '{wanted}'. Choices: {}.",
                        names.join(", ")
                    )
                })
        })
        .transpose()?;
    let samples: Vec<String> = tree.sample_names().to_vec();
    let sample1 = optional_str(args, "sample1")?
        .map(|s| choose_string("sample", s, &samples))
        .transpose()?;
    let sample2 = optional_str(args, "sample2")?
        .map(|s| choose_string("sample", s, &samples))
        .transpose()?;
    let correlation_field = match optional_str(args, "correlation_field")? {
        Some(field) => {
            needs_metadata("correlation_field")?;
            Some(choose_string(
                "numeric metadata field",
                field,
                &app.session.numeric_fields(),
            )?)
        }
        None => None,
    };
    let test = optional_str(args, "test")?;
    let test_type = optional_str(args, "test_type")?
        .map(|t| choose("test type", t, &TestType::ALL, |t| t.name().to_string()))
        .transpose()?;
    let ci_method = optional_str(args, "ci_method")?
        .map(|t| {
            choose("confidence interval method", t, &SampleCi::ALL, |c| {
                c.name().to_string()
            })
        })
        .transpose()?;
    let correction = optional_str(args, "correction")?
        .map(|t| choose("correction", t, &Correction::ALL, |c| c.name().to_string()))
        .transpose()?;
    let transform = optional_str(args, "transform")?
        .map(|t| choose("transform", t, &Transform::ALL, |c| c.name().to_string()))
        .transpose()?;
    let post_hoc_test = optional_str(args, "post_hoc_test")?
        .map(|t| {
            choose("post-hoc test", t, &PostHocTest::ALL, |c| {
                c.name().to_string()
            })
        })
        .transpose()?;
    let coverage = match args.get("coverage") {
        None | Some(Value::Null) => None,
        Some(value) => {
            let mut c = value.as_f64().ok_or("'coverage' must be a number.")?;
            if c > 1.0 {
                c /= 100.0;
            }
            if !(0.5..1.0).contains(&c) {
                return Err("'coverage' must be between 0.5 and 1 (or 50 and 100).".to_string());
            }
            Some(c)
        }
    };
    let p_value_filter = match args.get("p_value_filter") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(value) => {
            let p = value
                .as_f64()
                .ok_or("'p_value_filter' must be a number or null.")?;
            if !(0.0..=1.0).contains(&p) {
                return Err("'p_value_filter' must be between 0 and 1.".to_string());
            }
            Some(Some(p))
        }
    };
    let only_in = |key: &str, present: bool, modes: &[Mode]| -> Result<(), String> {
        if present && !modes.contains(&mode) {
            let names: Vec<&str> = modes.iter().map(|m| m.name()).collect();
            Err(format!(
                "'{key}' belongs to the {} analysis, not {}.",
                names.join(" or "),
                mode.name()
            ))
        } else {
            Ok(())
        }
    };
    only_in("sample1", sample1.is_some(), &[Mode::TwoSamples])?;
    only_in("sample2", sample2.is_some(), &[Mode::TwoSamples])?;
    only_in("ci_method", ci_method.is_some(), &[Mode::TwoSamples])?;
    only_in("group1", group1.is_some(), &[Mode::TwoGroups])?;
    only_in("group2", group2.is_some(), &[Mode::TwoGroups])?;
    only_in(
        "pair_field",
        pair_field.is_some(),
        &[Mode::TwoGroups, Mode::MultipleGroups],
    )?;
    only_in(
        "adjust_for",
        adjust_for.is_some(),
        &[Mode::TwoGroups, Mode::MultipleGroups, Mode::Correlation],
    )?;
    // A paired design has no adjusted form.
    let paired = match &pair_field {
        Some(field) => field.is_some(),
        None => app.session.pair_field(mode).is_some(),
    };
    let adjusted = match &adjust_for {
        Some(fields) => !fields.is_empty(),
        None => !app.session.adjust_for(mode).is_empty(),
    };
    if paired && adjusted && (pair_field.is_some() || adjust_for.is_some()) {
        return Err(
            "A paired design (pair_field) cannot also be adjusted (adjust_for): set one of \
             them to null or to an empty list."
                .to_string(),
        );
    }
    only_in("groups", groups.is_some(), &[Mode::MultipleGroups])?;
    only_in(
        "post_hoc_test",
        post_hoc_test.is_some(),
        &[Mode::MultipleGroups],
    )?;
    only_in(
        "correlation_field",
        correlation_field.is_some(),
        &[Mode::Correlation],
    )?;
    only_in(
        "test_type",
        test_type.is_some(),
        &[Mode::TwoSamples, Mode::TwoGroups],
    )?;
    only_in(
        "transform",
        transform.is_some(),
        &[Mode::TwoGroups, Mode::MultipleGroups],
    )?;
    only_in(
        "coverage",
        coverage.is_some(),
        &[Mode::TwoSamples, Mode::TwoGroups, Mode::MultipleGroups],
    )?;
    enum Test {
        Sample(SampleTest),
        Group(GroupTest),
        Multi(MultiGroupTest),
        Correlation(CorrelationMethod),
    }
    let test = match test {
        None => None,
        Some(name) => Some(match mode {
            Mode::TwoSamples => Test::Sample(choose("test", name, &SampleTest::ALL, |t| {
                t.name().to_string()
            })?),
            Mode::TwoGroups => Test::Group(choose("test", name, &GroupTest::ALL, |t| {
                t.name().to_string()
            })?),
            Mode::MultipleGroups => Test::Multi(choose("test", name, &MultiGroupTest::ALL, |t| {
                t.name().to_string()
            })?),
            Mode::Correlation => {
                Test::Correlation(choose("correlation", name, &CorrelationMethod::ALL, |t| {
                    t.name().to_string()
                })?)
            }
        }),
    };
    // A test named with the design it does not suit is refused, as the
    // window does not offer it: otherwise it would be replaced by its
    // paired form, or the analysis refused, after "Done.".
    let pair_name = match &pair_field {
        Some(field) => field.clone(),
        None => app.session.pair_field(mode).map(str::to_string),
    };
    let conflict = |name: &str, can_be_adjusted: bool, takes_pairs: bool| {
        if adjusted && !can_be_adjusted {
            Some(format!(
                "{name} cannot be adjusted for other fields (adjust_for): name a test \
                 that can, or set adjust_for to an empty list."
            ))
        } else if adjusted {
            None
        } else if paired && !takes_pairs {
            Some(format!(
                "The samples are paired (pair_field {}), so {name} does not apply: name \
                 a test of paired samples, or set pair_field to null.",
                pair_name.as_deref().unwrap_or_default()
            ))
        } else if !paired && takes_pairs {
            Some(format!(
                "{name} compares samples in pairs: give the pair_field that pairs them."
            ))
        } else {
            None
        }
    };
    let problem = match &test {
        Some(Test::Group(t)) => conflict(t.name(), t.can_be_adjusted(), t.is_paired()),
        Some(Test::Multi(t)) => conflict(t.name(), t.can_be_adjusted(), t.is_matched()),
        Some(Test::Correlation(m)) => conflict(m.name(), m.can_be_adjusted(), false),
        Some(Test::Sample(_)) | None => None,
    };
    if let Some(problem) = problem {
        return Err(problem);
    }
    let test_named = test.is_some();
    let test_before = test_name(&app.session, mode);

    app.remember_for_undo("set_analysis");
    if mode != app.mode {
        app.set_mode(mode);
    }
    if profile_level.is_some() || parent_level.is_some() {
        let parent = match parent_level {
            Some(parent) => parent,
            // The parent level must stay above the profile level, as in
            // the wizard: one that no longer is becomes the entire sample.
            None => {
                let depth = headings.iter().position(|h| *h == level).unwrap_or(0);
                app.session
                    .parent_level
                    .clone()
                    .filter(|p| headings[..depth].contains(p))
            }
        };
        app.set_profile_level(&level, parent.as_deref());
    }
    if let Some(field) = group_field {
        app.session.set_group_field(&field);
    }
    let s = &mut app.session;
    let mut rerun = false;
    if let Some(name) = sample1 {
        s.samples.sample1 = name;
        rerun = true;
    }
    if let Some(name) = sample2 {
        s.samples.sample2 = name;
        rerun = true;
    }
    if let Some(name) = group1 {
        s.groups.group1 = name;
        rerun = true;
    }
    if let Some(name) = group2 {
        s.groups.group2 = name;
        rerun = true;
    }
    // The design first: the test of the features follows it, unless one is
    // named too (below).
    if let Some(field) = pair_field {
        s.set_pair_field(mode, field);
        rerun = true;
    }
    if let Some(fields) = adjust_for {
        s.set_adjust_for(mode, fields);
        s.fit_test_to_adjustment(mode);
        rerun = true;
    }
    // The community tests are run again by themselves when these change.
    if let Some(distance) = distance {
        s.community.distance = distance;
    }
    if let Some(rarefy) = rarefy {
        s.community.normalisation = if rarefy {
            Normalisation::Rarefy
        } else {
            Normalisation::Proportions
        };
    }
    if let Some(permutations) = permutations {
        s.community.permutations = permutations;
    }
    if let Some(test) = diversity_test {
        s.community.diversity_test = test;
    }
    if let Some(groups) = groups {
        // As ticking and unticking in the group list: the samples of the
        // groups left out are switched off, those of the groups named on.
        let all: Vec<String> = s
            .grouping()
            .map(|g| g.names().map(str::to_string).collect())
            .unwrap_or_default();
        for group in all {
            let ticked = groups.contains(&group);
            s.set_group_ticked(&group, ticked);
        }
        rerun = true;
    }
    if let Some(field) = correlation_field {
        s.set_correlation_field(Some(field));
        rerun = true;
    }
    match test {
        Some(Test::Sample(t)) => s.samples.analysis.test = t,
        Some(Test::Group(t)) => s.groups.analysis.test = t,
        Some(Test::Multi(t)) => s.multi.analysis.test = t,
        Some(Test::Correlation(t)) => s.correlation.analysis.method = t,
        None => {}
    }
    rerun |= test.is_some();
    if let Some(t) = test_type {
        match mode {
            Mode::TwoSamples => s.samples.analysis.test_type = t,
            _ => s.groups.analysis.test_type = t,
        }
        rerun = true;
    }
    if let Some(c) = ci_method {
        s.samples.analysis.ci_method = c;
        rerun = true;
    }
    if let Some(c) = coverage {
        match mode {
            Mode::TwoSamples => s.samples.analysis.coverage = c,
            Mode::TwoGroups => s.groups.analysis.coverage = c,
            _ => s.multi.post_hoc_coverage = c,
        }
        rerun = mode != Mode::MultipleGroups || rerun;
    }
    if let Some(t) = transform {
        match mode {
            Mode::TwoGroups => s.groups.analysis.transform = t,
            _ => s.multi.analysis.transform = t,
        }
        rerun = true;
    }
    if let Some(t) = post_hoc_test {
        s.multi.post_hoc_test = t;
    }
    if rerun {
        s.invalidate(mode);
    }
    if let Some(correction) = correction {
        s.set_correction(mode, correction);
    }
    if let Some(level) = p_value_filter {
        app.set_p_value_filter(level);
    }
    // The test follows the design now rather than on the next frame, so
    // that the answer can say when it was replaced.
    if app.session.fit_test_to_pairing(mode, false) {
        app.session.invalidate(mode);
    }
    // The post-hoc settings and the coverage of a multiple-group analysis
    // change only the plot.
    app.redraw_plot();
    let test_after = test_name(&app.session, mode);
    Ok(Outcome::text(if !test_named && test_after != test_before {
        format!("Done. The test was {test_before}; to suit the design it is now {test_after}.")
    } else {
        "Done.".to_string()
    }))
}

/// The name of the test of the features chosen for the analysis in `mode`
/// (not of the adjusted method that takes its place).
fn test_name(session: &crate::session::Session, mode: Mode) -> &'static str {
    match mode {
        Mode::TwoSamples => session.samples.analysis.test.name(),
        Mode::TwoGroups => session.groups.analysis.test.name(),
        Mode::MultipleGroups => session.multi.analysis.test.name(),
        Mode::Correlation => session.correlation.analysis.method.name(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patches_with_unknown_options_are_refused() {
        let settings = PlotSettings::default();
        let unknown = json!({"no_such_plot": 1});
        let error = patched_settings(&settings, unknown.as_object().unwrap()).unwrap_err();
        assert!(error.contains("no_such_plot"), "{error}");
        let nested = json!({"volcano": {"no_such_option": 1}});
        let error = patched_settings(&settings, nested.as_object().unwrap()).unwrap_err();
        assert!(error.contains("volcano.no_such_option"), "{error}");
        let wrong_type = json!({"prevalence_min_abundance": "high"});
        assert!(patched_settings(&settings, wrong_type.as_object().unwrap()).is_err());
    }

    #[test]
    fn a_valid_patch_changes_only_what_it_names() {
        let settings = PlotSettings::default();
        let patch = json!({"prevalence_min_abundance": 0.01});
        let (patched, notes) = patched_settings(&settings, patch.as_object().unwrap()).unwrap();
        assert!(notes.is_empty());
        assert_eq!(patched.prevalence_min_abundance, 0.01);
        let mut expected = settings.clone();
        expected.prevalence_min_abundance = 0.01;
        assert_eq!(patched, expected);
    }

    #[test]
    fn names_match_ignoring_case_and_punctuation() {
        let test = choose("test", "welchs t test", &GroupTest::ALL, |t| {
            t.name().to_string()
        });
        assert_eq!(test, Ok(GroupTest::Welch));
        let error = choose("test", "magic", &GroupTest::ALL, |t| t.name().to_string());
        assert!(error.unwrap_err().contains("Choices"));
    }

    #[test]
    fn colors_by_hex_or_name() {
        assert_eq!(
            parse_color("#ff0000"),
            Some(stamp_plot::Color::rgb(255, 0, 0))
        );
        assert_eq!(
            parse_color("00ff00"),
            Some(stamp_plot::Color::rgb(0, 255, 0))
        );
        assert_eq!(parse_color("Red"), stamp_plot::Color::from_hex("#e41a1c"));
        assert_eq!(
            parse_color("light grey"),
            stamp_plot::Color::from_hex("#d9d9d9")
        );
        assert_eq!(parse_color("sparkly"), None);
    }

    #[test]
    fn options_given_loosely_are_read_as_stamp_writes_them() {
        let settings = PlotSettings::default();
        let patched = |patch: Value| patched_settings(&settings, patch.as_object().unwrap());
        // A choice in lower case, and as the window words it.
        let (violins, notes) = patched(json!({"box_plot": {"style": "violin"}})).unwrap();
        assert_eq!(
            violins.box_plot.style,
            stamp_plot::feature_plots::BoxStyle::Violin
        );
        assert_eq!(notes, ["box_plot.style: \"violin\" read as \"Violin\"."]);
        let (legend, _) = patched(json!({"error_bar": {"legend": "Upper right in plot"}})).unwrap();
        assert_eq!(
            legend.error_bar.legend,
            stamp_plot::axes::LegendPosition::UpperRight
        );
        let (legend, _) = patched(json!({"error_bar": {"legend": "Above plot"}})).unwrap();
        assert_eq!(
            legend.error_bar.legend,
            stamp_plot::axes::LegendPosition::Above
        );
        // The exact name is taken without a note.
        let (_, notes) = patched(json!({"box_plot": {"style": "Swarm"}})).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        // A color by hex or by name, alone and in a list.
        let (colored, _) = patched(json!({
            "axes_color": "#102030",
            "sample_colors": ["red", "#0000ff"],
        }))
        .unwrap();
        assert_eq!(colored.axes_color, stamp_plot::Color::rgb(16, 32, 48));
        assert_eq!(colored.sample_colors[0], parse_color("red").unwrap());
        assert_eq!(colored.sample_colors[1], stamp_plot::Color::rgb(0, 0, 255));
        // The objects are still taken.
        let (object, _) =
            patched(json!({"axes_color": {"r": 1, "g": 2, "b": 3, "a": 255}})).unwrap();
        assert_eq!(object.axes_color, stamp_plot::Color::rgb(1, 2, 3));
        // A choice that carries a value replaces the one there, however
        // spelt, and is not merged into it.
        let (clustered, _) =
            patched(json!({"heatmap": {"row_order": {"cluster": "ward"}}})).unwrap();
        let (alphabetical, _) = patched_settings(
            &clustered,
            json!({"heatmap": {"row_order": "alphabetical"}})
                .as_object()
                .unwrap(),
        )
        .unwrap();
        assert_ne!(clustered.heatmap.row_order, alphabetical.heatmap.row_order);
        let (again, _) = patched_settings(
            &alphabetical,
            json!({"heatmap": {"row_order": {"Cluster": "Average"}}})
                .as_object()
                .unwrap(),
        )
        .unwrap();
        assert_ne!(again.heatmap.row_order, alphabetical.heatmap.row_order);
        // null where it is taken.
        let (angled, _) = patched(json!({"box_plot": {"label_angle": 45}})).unwrap();
        assert_eq!(angled.box_plot.label_angle, Some(45.0));
        let (level, _) = patched_settings(
            &angled,
            json!({"box_plot": {"label_angle": null}})
                .as_object()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(level.box_plot.label_angle, None);
    }

    #[test]
    fn a_value_that_is_not_taken_is_answered_with_what_is() {
        let settings = PlotSettings::default();
        let patched = |patch: Value| {
            patched_settings(&settings, patch.as_object().unwrap())
                .map(|_| ())
                .unwrap_err()
        };
        let error = patched(json!({"box_plot": {"style": "pie"}}));
        assert_eq!(
            error,
            "box_plot.style cannot be \"pie\": it takes \"Box\", \"Violin\" or \"Swarm\"."
        );
        let error = patched(json!({"box_plot": {"width": "wide"}}));
        assert!(
            error.contains("box_plot.width") && error.contains("a number"),
            "{error}"
        );
        let error = patched(json!({"box_plot": {"label_angle": "steep"}}));
        assert!(error.contains("a number, or null"), "{error}");
        let error = patched(json!({"axes_color": "sparkly"}));
        assert!(
            error.contains("axes_color") && error.contains("a color"),
            "{error}"
        );
        // A field no plot has, at any depth.
        let error = patched(json!({"heatmap": {"row_order": {"Cluster": {"how": 1}}}}));
        assert!(error.contains("heatmap.row_order"), "{error}");
    }

    #[test]
    fn the_forms_of_every_plot_are_options_it_has() {
        // The options beside each form in the catalogue are read as
        // settings, exactly as written, and belong to the plot.
        let settings = PlotSettings::default();
        for mode in Mode::ALL {
            for kind in describe::ALL_PLOT_KINDS {
                for form in catalogue::about(mode, kind).forms {
                    let options: Value = serde_json::from_str(form.options)
                        .unwrap_or_else(|e| panic!("{}: {e}", form.options));
                    let options = options.as_object().unwrap();
                    let (_, notes) = patched_settings(&settings, options)
                        .unwrap_or_else(|e| panic!("{:?}: {e}", form.names));
                    assert!(notes.is_empty(), "{:?}: {notes:?}", form.names);
                    for field in options.keys() {
                        assert!(
                            describe::option_fields(mode, kind).contains(&field.as_str()),
                            "{field} of {:?} is not an option of {kind:?}",
                            form.names
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn distances_are_written_briefly() {
        assert_eq!(distance_text(0.0), "0");
        assert_eq!(distance_text(0.5), "0.5");
        assert_eq!(distance_text(1.0), "1");
        assert_eq!(distance_text(0.123456789), "0.123457");
        assert_eq!(distance_text(35.25), "35.25");
    }

    #[test]
    fn every_tool_has_an_object_schema_and_a_unique_name() {
        let tools = list();
        for tool in &tools {
            assert_eq!(tool.input_schema["type"], "object", "{}", tool.name);
            assert_eq!(tools.iter().filter(|t| t.name == tool.name).count(), 1);
        }
    }
}
