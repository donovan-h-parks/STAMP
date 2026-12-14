//! The current session, results and plot as text for a language model:
//! what "Copy description for AI" puts on the clipboard and what the
//! assistant's tools return.
//!
//! Plots are described from their [`Figure`]: its text (titles, axis
//! labels, legends) and the item and tooltip of each region. That works for
//! every plot without code particular to each.

use std::fmt::Write as _;

use stamp_core::profile::Unclassified;
use stamp_plot::{Figure, Shape};

use crate::plots::PlotKind;
use crate::session::Mode;
use crate::StampApp;

/// Rows of the results table in a full description.
pub const DEFAULT_RESULT_ROWS: usize = 50;
/// Items of a plot listed at most, so that a heatmap of thousands of cells
/// does not swamp the reader.
pub const MAX_PLOT_ITEMS: usize = 300;
/// Lines of text of a plot listed at most.
const MAX_PLOT_TEXT: usize = 200;

/// Everything at once: the session, the current plot and the top of the
/// results table.
pub fn everything(app: &mut StampApp) -> String {
    let mut out = String::new();
    out.push_str(
        "The following describes an analysis in STAMP (statistical analysis of taxonomic \
         and functional profiles). Use it to answer questions about the data and the plot.\n\n",
    );
    out.push_str(&session(app));
    out.push('\n');
    out.push_str(&plot(app, MAX_PLOT_ITEMS));
    out.push('\n');
    out.push_str(&results(app, DEFAULT_RESULT_ROWS, None));
    out
}

/// The loaded data and the settings of the current analysis, as Markdown.
pub fn session(app: &StampApp) -> String {
    let s = &app.session;
    let mut out = String::from("# STAMP session\n\n");
    let Some(tree) = &s.tree else {
        out.push_str("No profile is loaded.\n");
        return out;
    };
    let _ = writeln!(out, "- Profile file: {}", s.profile_name);
    let _ = writeln!(
        out,
        "- Samples in the profile: {}; hierarchy: {}",
        tree.num_samples(),
        tree.hierarchy_headings().join(" > ")
    );
    let _ = writeln!(out, "- Profile level: {}", s.profile_level);
    let _ = writeln!(
        out,
        "- Parent level: {}",
        s.parent_level.as_deref().unwrap_or("Entire sample")
    );
    let _ = writeln!(out, "- Unclassified: {}", unclassified(s.unclassified));
    match &s.metadata {
        Some(metadata) => {
            let _ = writeln!(out, "- Metadata file: {}", s.metadata_name);
            let fields: Vec<String> = metadata
                .fields()
                .iter()
                .map(|f| {
                    if metadata.is_numeric(f) {
                        format!("{f} (numeric)")
                    } else {
                        f.clone()
                    }
                })
                .collect();
            let _ = writeln!(out, "- Metadata fields: {}", fields.join(", "));
            let added: Vec<&str> = s
                .added_fields
                .fields
                .iter()
                .map(|(name, _)| name.as_str())
                .collect();
            if !added.is_empty() {
                let _ = writeln!(
                    out,
                    "- Fields added in this session, in no metadata file (save_metadata_file \
                     writes one with them): {}",
                    added.join(", ")
                );
            }
            let _ = writeln!(
                out,
                "- Samples switched on: {} of {}",
                metadata.active_samples().len(),
                metadata.samples().len()
            );
        }
        None => out.push_str("- No metadata loaded\n"),
    }
    if let Some(groups) = s.grouping() {
        let sizes: Vec<String> = groups
            .names()
            .map(|g| {
                format!(
                    "{g} ({} samples, color {})",
                    groups.samples(g).map_or(0, <[String]>::len),
                    s.group_color(g).to_hex()
                )
            })
            .collect();
        let _ = writeln!(
            out,
            "- Group field: {}; groups (samples switched on, color in plots): {}",
            groups.field,
            sizes.join(", ")
        );
        let _ = writeln!(
            out,
            "- Color of \"All other samples\": {}",
            s.other_samples_color.to_hex()
        );
    }

    let _ = writeln!(out, "\n## Analysis: {}\n", app.mode.name());
    match app.mode {
        Mode::TwoSamples => {
            let st = &s.samples;
            let a = &st.analysis;
            let _ = writeln!(
                out,
                "- Sample 1: {}\n- Sample 2: {}",
                st.sample1, st.sample2
            );
            let _ = writeln!(
                out,
                "- Test: {} ({})\n- Confidence interval: {} at {}%",
                a.test.name(),
                a.test_type.name(),
                a.ci_method.name(),
                percent(a.coverage)
            );
            let _ = writeln!(out, "- Multiple test correction: {}", a.correction.name());
            significance(&mut out, st.filter.significance);
        }
        Mode::TwoGroups => {
            let st = &s.groups;
            let a = &st.analysis;
            let _ = writeln!(
                out,
                "- Group 1: {}\n- Group 2: {}",
                st.group1,
                st.group2.as_deref().unwrap_or("all other samples")
            );
            if let Some(field) = &st.pair_field {
                let _ = writeln!(out, "- Samples paired by: {field}");
            }
            let _ = writeln!(
                out,
                "- Test: {} ({})\n- Confidence interval coverage: {}%",
                s.test_label(Mode::TwoGroups),
                a.test_type.name(),
                percent(a.coverage)
            );
            let _ = writeln!(out, "- Transform for the test: {}", a.transform.name());
            adjusted_for(&mut out, &st.adjust_for);
            let _ = writeln!(out, "- Multiple test correction: {}", a.correction.name());
            significance(&mut out, st.filter.significance);
        }
        Mode::MultipleGroups => {
            let st = &s.multi;
            let a = &st.analysis;
            let _ = writeln!(out, "- Groups compared: {}", st.active_groups.join(", "));
            if let (true, Some(field)) = (a.test.is_matched(), &st.pair_field) {
                let _ = writeln!(out, "- Samples matched by: {field}");
            }
            let _ = writeln!(
                out,
                "- Test: {}\n- Effect size: {}\n- Transform for the test: {}",
                s.test_label(Mode::MultipleGroups),
                s.multi_effect_size_name(),
                a.transform.name()
            );
            adjusted_for(&mut out, &st.adjust_for);
            let _ = writeln!(out, "- Multiple test correction: {}", a.correction.name());
            let _ = writeln!(
                out,
                "- Post-hoc test: {} at {}%",
                st.post_hoc_test.name(),
                percent(st.post_hoc_coverage)
            );
            significance(&mut out, st.filter.significance);
        }
        Mode::Correlation => {
            let st = &s.correlation;
            let _ = writeln!(
                out,
                "- Numeric field: {}\n- Correlation: {}",
                st.field.as_deref().unwrap_or("(none)"),
                s.test_label(Mode::Correlation)
            );
            adjusted_for(&mut out, &st.adjust_for);
            let _ = writeln!(
                out,
                "- Multiple test correction: {}",
                st.analysis.correction.name()
            );
            significance(&mut out, st.filter.significance);
        }
    }
    let summary = app.status_summary();
    if !summary.is_empty() {
        let _ = writeln!(out, "- {summary}");
    }
    // What the correction found, and any caution about it (such as
    // Storey's estimate of pi_0 being too uncertain to use).
    let correction = app.correction_info();
    if correction.len() > 1 {
        let _ = writeln!(out, "- Correction info: {}", correction[1..].join("; "));
    }
    if let Some(error) = s.error(app.mode) {
        let _ = writeln!(out, "- Error: {error}");
    }
    // The tests of whole communities (Statistics > Community statistics).
    if app.mode != Mode::TwoSamples {
        let _ = writeln!(out, "\n## Community tests\n");
        let _ = writeln!(
            out,
            "- Settings: {}; diversity test: {}",
            crate::app::community_summary(&s.community),
            match app.mode {
                Mode::Correlation => s.community_settings().correlation.name().to_string(),
                _ => s.community.diversity_test.long_name(),
            }
        );
        match s.community_outcome(app.mode) {
            Some(Ok(results)) => {
                for line in crate::app::community_summary_lines(results) {
                    // The measures of diversity are items of the test
                    // named on the line before them.
                    match line.strip_prefix('\u{2022}') {
                        Some(item) => {
                            let _ = writeln!(out, "  -{item}");
                        }
                        None => {
                            let _ = writeln!(out, "- {line}");
                        }
                    }
                }
            }
            Some(Err(message)) => {
                let _ = writeln!(out, "- {message}");
            }
            None => {
                let _ = writeln!(out, "- Running, or waiting for the analysis");
            }
        }
    }
    out
}

fn unclassified(value: Unclassified) -> &'static str {
    match value {
        Unclassified::Retain => "retained",
        Unclassified::Remove => "removed",
        Unclassified::ProportionsOnly => "used only for calculating feature proportions",
        Unclassified::Pool => "pooled into a single feature",
    }
}

fn percent(fraction: f64) -> String {
    // Ten decimals, then the trailing zeros taken off, so that the error of
    // multiplying by 100 in floating point (0.57 * 100 = 56.99999999999999)
    // does not show.
    let text = format!("{:.10}", fraction * 100.0);
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_string()
    } else {
        text.to_string()
    }
}

/// The fields the test is adjusted for, if any.
fn adjusted_for(out: &mut String, fields: &[String]) {
    if !fields.is_empty() {
        let _ = writeln!(out, "- Adjusted for: {} (covariates)", fields.join(", "));
    }
}

fn significance(out: &mut String, level: Option<f64>) {
    match level {
        Some(level) => {
            let _ = writeln!(
                out,
                "- Filter: features with a corrected p-value above {level} are inactive"
            );
        }
        None => out.push_str("- Filter: no p-value filter\n"),
    }
}

/// The plot being shown: its kind, its text, the items it draws and its
/// options, as Markdown. At most `max_items` items are listed.
pub fn plot(app: &StampApp, max_items: usize) -> String {
    let kind = app.plot_kind();
    let mut out = String::from("# Current plot\n\n");
    let _ = writeln!(out, "- Plot: {} (id `{}`)", kind.name(), plot_id(kind));
    if let (PlotKind::Custom, Some(custom)) = (kind, app.session.custom_plot()) {
        let _ = writeln!(
            out,
            "- Name: {} (listed under \"Drawn by the assistant\"; give it as 'plot', with a \
             'name', to show_custom_plot to change this plot)",
            custom.name
        );
    }
    if kind.uses_selected_feature(app.mode) {
        let _ = writeln!(
            out,
            "- Feature shown: {}",
            app.session.selected_feature.as_deref().unwrap_or("(none)")
        );
    }
    let highlighted = app.highlighted_features();
    if !highlighted.is_empty() && kind.supports_highlight(app.mode) {
        let _ = writeln!(out, "- Features drawn in red: {}", highlighted.join(", "));
    }
    out.push_str(&figure(app.figure(), max_items));
    if kind == PlotKind::Custom {
        if let Some(custom) = app.session.custom_plot() {
            let mut spec = serde_json::to_string_pretty(&custom.spec).unwrap_or_default();
            if spec.len() > MAX_CUSTOM_SPEC {
                let mut end = MAX_CUSTOM_SPEC;
                while !spec.is_char_boundary(end) {
                    end -= 1;
                }
                spec.truncate(end);
                spec.push_str("\n... (cut short)");
            }
            let _ = writeln!(
                out,
                "\n## Its description, as given to show_custom_plot\n\n```json\n{spec}\n```"
            );
        }
        return out;
    }
    let _ = writeln!(
        out,
        "\n## Options of this plot (JSON)\n\n```json\n{}\n```",
        plot_options_json(app, kind)
    );
    out
}

/// The longest description of a custom plot that get_current_plot repeats.
const MAX_CUSTOM_SPEC: usize = 20_000;

/// The text and items of a figure.
pub fn figure(figure: &Figure, max_items: usize) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "- Size: {:.0} x {:.0} points",
        figure.width, figure.height
    );
    let mut texts: Vec<&str> = Vec::new();
    for shape in &figure.shapes {
        if let Shape::Text { text, .. } = shape {
            let text = text.trim();
            if !text.is_empty() && !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
    out.push_str("\n## Text in the plot\n\n");
    out.push_str("Titles, axis labels, tick labels and legends, in drawing order.\n\n");
    for text in texts.iter().take(MAX_PLOT_TEXT) {
        let _ = writeln!(out, "- {text}");
    }
    if texts.len() > MAX_PLOT_TEXT {
        let _ = writeln!(out, "- ... and {} more", texts.len() - MAX_PLOT_TEXT);
    }
    if !figure.regions.is_empty() {
        out.push_str("\n## Items in the plot\n\n");
        out.push_str("Each item the plot draws and its tooltip.\n\n");
        for region in figure.regions.iter().take(max_items) {
            let tooltip = region
                .tooltip
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("; ");
            if tooltip.is_empty() || tooltip == region.item {
                let _ = writeln!(out, "- {}", region.item);
            } else {
                let _ = writeln!(out, "- {}: {tooltip}", region.item);
            }
        }
        if figure.regions.len() > max_items {
            let _ = writeln!(
                out,
                "- ... and {} more items",
                figure.regions.len() - max_items
            );
        }
    }
    out
}

/// The text of a figure that is only a message in place of a plot (why it
/// cannot be drawn, or that it is being computed), or `None` for a plot.
pub fn figure_message(figure: &Figure) -> Option<String> {
    let lines: Vec<&str> = figure
        .shapes
        .iter()
        .map(|shape| match shape {
            Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let message = Figure::message(&lines.join("\n"));
    (figure.regions.is_empty()
        && !lines.is_empty()
        && figure.width == message.width
        && figure.height == message.height)
        .then(|| lines.join(" "))
}

/// The top of the results table as tab-separated text, sorted by
/// corrected p-value (smallest first). `None` for `rows` gives every row.
/// `feature` limits it to one feature.
pub fn results(app: &mut StampApp, rows: usize, feature: Option<&str>) -> String {
    let mode = app.mode;
    let table = app.results_table().clone();
    let mut out = format!("# Results table ({})\n\n", mode.name());
    if table.headings.is_empty() {
        out.push_str("No results yet: the analysis has not been run.\n");
        return out;
    }
    let mut order: Vec<usize> = (0..table.rows.len()).collect();
    if let Some(column) = p_value_column(&table.headings) {
        let value = |row: usize| -> f64 {
            table.rows[row]
                .get(column)
                .and_then(|cell| cell.parse::<f64>().ok())
                .unwrap_or(f64::INFINITY)
        };
        order.sort_by(|&a, &b| value(a).total_cmp(&value(b)));
    }
    if let Some(feature) = feature {
        order.retain(|&row| table.rows[row].first().is_some_and(|cell| cell == feature));
        if order.is_empty() {
            let _ = writeln!(out, "No feature named {feature} is in the results table.");
            return out;
        }
    }
    let shown = order.len().min(rows);
    if feature.is_none() {
        let _ = writeln!(
            out,
            "{} of {} rows that pass the filters, smallest corrected p-value first:\n",
            shown,
            table.rows.len()
        );
    }
    out.push_str("```tsv\n");
    out.push_str(&table.headings.join("\t"));
    out.push('\n');
    for &row in order.iter().take(shown) {
        out.push_str(&table.rows[row].join("\t"));
        out.push('\n');
    }
    out.push_str("```\n");
    out
}

/// The column of corrected p-values, or of p-values if there is none.
fn p_value_column(headings: &[String]) -> Option<usize> {
    let lower: Vec<String> = headings.iter().map(|h| h.to_lowercase()).collect();
    lower
        .iter()
        .position(|h| h.starts_with("p-value") && h.contains("corrected"))
        .or_else(|| lower.iter().position(|h| h.starts_with("p-value")))
}

/// The name a plot kind goes by in the assistant's tools.
pub fn plot_id(kind: PlotKind) -> String {
    format!("{kind:?}")
}

/// The plot kinds, for looking one up by id or name.
pub const ALL_PLOT_KINDS: [PlotKind; 28] = [
    PlotKind::ExtendedErrorBar,
    PlotKind::Bar,
    PlotKind::Box,
    PlotKind::ProfileBar,
    PlotKind::Scatter,
    PlotKind::SequenceHistogram,
    PlotKind::PValueHistogram,
    PlotKind::MultipleComparison,
    PlotKind::Heatmap,
    PlotKind::PostHoc,
    PlotKind::Rarefaction,
    PlotKind::Volcano,
    PlotKind::Composition,
    PlotKind::AlphaDiversity,
    PlotKind::Ordination,
    PlotKind::DistanceBox,
    PlotKind::Dendrogram,
    PlotKind::DistanceHeatmap,
    PlotKind::CorrelationScatter,
    PlotKind::SharedFeatures,
    PlotKind::RankAbundance,
    PlotKind::Ancom,
    PlotKind::Mantel,
    PlotKind::GroupHeatmap,
    PlotKind::CoOccurrence,
    PlotKind::PrevalenceAbundance,
    PlotKind::Map,
    PlotKind::AlphaScatter,
];

/// A plot kind by its id (`ExtendedErrorBar`) or its name ("Extended error
/// bar"), ignoring case.
pub fn plot_kind_named(name: &str) -> Option<PlotKind> {
    let wanted = name.trim().to_lowercase();
    ALL_PLOT_KINDS.into_iter().find(|kind| {
        plot_id(*kind).to_lowercase() == wanted || kind.name().to_lowercase() == wanted
    })
}

/// The fields of [`crate::plots::PlotSettings`] that belong to a plot (as
/// `PlotSettings::reset` resets them).
pub fn option_fields(mode: Mode, kind: PlotKind) -> &'static [&'static str] {
    match kind {
        PlotKind::ExtendedErrorBar => &["error_bar", "error_bar_sequence_counts"],
        PlotKind::PostHoc => &["post_hoc", "post_hoc_only_significant"],
        PlotKind::Bar if mode == Mode::TwoSamples => &["stat_bar", "stat_bar_only_active"],
        PlotKind::Bar => &["bar", "feature_field"],
        PlotKind::Box => &[
            "box_plot",
            "feature_field",
            "box_features",
            "box_feature_count",
            "box_feature_list",
            "box_category_field",
        ],
        PlotKind::ProfileBar => &["profile_bar", "profile_bar_only_active"],
        PlotKind::Scatter => &["scatter", "group_spread", "scatter_only_active"],
        PlotKind::SequenceHistogram => &["sequence_histogram"],
        PlotKind::PValueHistogram => &["p_value_histogram", "p_value_histogram_corrected"],
        PlotKind::MultipleComparison => &["multiple_comparison"],
        PlotKind::Rarefaction => &["rarefaction"],
        PlotKind::Volcano => &["volcano", "volcano_only_active"],
        PlotKind::CorrelationScatter => &["correlation"],
        PlotKind::AlphaScatter => &["correlation", "alpha_metric"],
        PlotKind::Composition => &["composition"],
        PlotKind::SharedFeatures => &["shared"],
        PlotKind::RankAbundance => &["rank_abundance"],
        PlotKind::Ancom => &["ancom"],
        PlotKind::Mantel => &["mantel"],
        PlotKind::AlphaDiversity => &["alpha_metric", "alpha_box"],
        PlotKind::Ordination => &[
            "ordination_method",
            "ordination_nmds_starts",
            "ordination",
            "ordination_show_tests",
            "ordination_variables",
        ],
        PlotKind::DistanceBox => &["distance_box", "distance_box_show"],
        PlotKind::Dendrogram => &["dendrogram"],
        PlotKind::DistanceHeatmap => &["distance_heatmap"],
        PlotKind::Heatmap => &[
            "heatmap",
            "heatmap_only_active",
            "heatmap_sequence_counts",
            "heatmap_annotation_field",
            "heatmap_columns",
        ],
        PlotKind::GroupHeatmap => &[
            "heatmap_columns",
            "group_heatmap",
            "group_heatmap_summary",
            "group_heatmap_only_active",
            "group_heatmap_category_field",
        ],
        PlotKind::PrevalenceAbundance => &[
            "prevalence",
            "prevalence_min_abundance",
            "prevalence_only_active",
            "prevalence_highlight_selected",
            "prevalence_highlight",
        ],
        PlotKind::Map => &["map", "map_lat_field", "map_lon_field"],
        PlotKind::CoOccurrence => &[
            "co_occurrence",
            "co_occurrence_options",
            "co_occurrence_features",
            "co_occurrence_group",
            "co_occurrence_pair",
            "co_occurrence_only_active",
            "co_occurrence_pair_options",
        ],
        // Described by its own JSON, which get_current_plot gives.
        PlotKind::Custom => &[],
    }
}

/// Fields of the plot settings shared by every plot.
/// `no_horizontal_grid` and `no_vertical_grid` list the ids of the plots
/// drawn without grid lines in each direction.
pub const SHARED_OPTION_FIELDS: [&str; 9] = [
    "no_horizontal_grid",
    "no_vertical_grid",
    "highlighted",
    "min_p_exponent",
    "axes_color",
    "figure_border",
    "sample_colors",
    "unclassified_color",
    "fonts",
];

/// The options of a plot as a JSON object of its fields.
pub fn plot_options(app: &StampApp, kind: PlotKind) -> serde_json::Value {
    let all = serde_json::to_value(app.plot_settings()).unwrap_or_default();
    let mut options = serde_json::Map::new();
    for field in option_fields(app.mode, kind) {
        if let Some(value) = all.get(*field) {
            options.insert((*field).to_string(), value.clone());
        }
    }
    // Colors as a model may give them back: "#rrggbb".
    super::options::with_hex_colors(&serde_json::Value::Object(options))
}

fn plot_options_json(app: &StampApp, kind: PlotKind) -> String {
    serde_json::to_string_pretty(&plot_options(app, kind)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::PlotSettings;

    #[test]
    fn every_option_field_exists_and_belongs_somewhere() {
        let all = serde_json::to_value(PlotSettings::default()).unwrap();
        let all = all.as_object().unwrap();
        let mut claimed: Vec<&str> = SHARED_OPTION_FIELDS.to_vec();
        for mode in Mode::ALL {
            for kind in ALL_PLOT_KINDS {
                for field in option_fields(mode, kind) {
                    assert!(all.contains_key(*field), "{field} is not a plot setting");
                    claimed.push(field);
                }
            }
        }
        for field in all.keys() {
            assert!(
                claimed.contains(&field.as_str()),
                "plot setting {field} belongs to no plot in `option_fields`"
            );
        }
    }

    #[test]
    fn every_plot_kind_is_listed_once_and_found_by_name() {
        for mode in Mode::ALL {
            for kind in PlotKind::available(mode) {
                assert!(ALL_PLOT_KINDS.contains(kind), "{kind:?} missing");
            }
        }
        for kind in ALL_PLOT_KINDS {
            assert_eq!(plot_kind_named(&plot_id(kind)), Some(kind));
            assert_eq!(plot_kind_named(&kind.name().to_uppercase()), Some(kind));
        }
        assert_eq!(plot_kind_named("no such plot"), None);
    }

    #[test]
    fn p_value_column_prefers_corrected() {
        let headings: Vec<String> = ["Feature", "p-values", "p-values (corrected)"]
            .map(String::from)
            .to_vec();
        assert_eq!(p_value_column(&headings), Some(2));
        assert_eq!(p_value_column(&headings[..2]), Some(1));
    }

    use stamp_plot::figure::{Color, TextStyle};

    fn app() -> StampApp {
        StampApp::new(&eframe::egui::Context::default())
    }

    /// The built-in example (Enterotypes), with every feature active.
    fn example() -> StampApp {
        let mut app = app();
        app.load_example();
        app.set_p_value_filter(None);
        app
    }

    /// The lines of `text` that start with `start`.
    fn lines_starting<'a>(text: &'a str, start: &str) -> Vec<&'a str> {
        text.lines().filter(|l| l.starts_with(start)).collect()
    }

    #[test]
    fn figures_are_described_by_their_text_and_items() {
        let mut figure = Figure::new(432.4, 287.6);
        let style = TextStyle::new(8.0);
        figure.text(0.0, 0.0, "  Title  ", style);
        figure.text(0.0, 0.0, "Title", style);
        figure.text(0.0, 0.0, "   ", style);
        figure.text(0.0, 0.0, "x axis", style);
        figure.rect(0.0, 0.0, 1.0, 1.0, Some(Color::BLACK), None);
        figure.region(0.0, 0.0, 1.0, 1.0, "Firmicutes", "Firmicutes".to_string());
        figure.region(0.0, 0.0, 1.0, 1.0, "Bacteroidetes", String::new());
        figure.region(
            0.0,
            0.0,
            1.0,
            1.0,
            "Proteobacteria",
            "Proteobacteria\n  p-value: 0.01 \n\nEffect size: 2".to_string(),
        );
        assert_eq!(
            super::figure(&figure, MAX_PLOT_ITEMS),
            "- Size: 432 x 288 points\n\
             \n## Text in the plot\n\n\
             Titles, axis labels, tick labels and legends, in drawing order.\n\n\
             - Title\n\
             - x axis\n\
             \n## Items in the plot\n\n\
             Each item the plot draws and its tooltip.\n\n\
             - Firmicutes\n\
             - Bacteroidetes\n\
             - Proteobacteria: Proteobacteria; p-value: 0.01; Effect size: 2\n"
        );
        // Items beyond the most asked for are counted, not listed.
        let text = super::figure(&figure, 1);
        assert!(
            text.contains("- Firmicutes\n- ... and 2 more items\n"),
            "{text}"
        );
        assert!(!text.contains("Bacteroidetes"), "{text}");
        // A figure without items has no list of them.
        let text = super::figure(&Figure::new(10.0, 10.0), MAX_PLOT_ITEMS);
        assert!(!text.contains("## Items"), "{text}");
    }

    #[test]
    fn long_text_of_a_plot_is_cut_short() {
        let mut figure = Figure::new(100.0, 100.0);
        for i in 0..MAX_PLOT_TEXT + 5 {
            figure.text(0.0, 0.0, format!("label {i}"), TextStyle::new(8.0));
        }
        let text = super::figure(&figure, MAX_PLOT_ITEMS);
        let last = MAX_PLOT_TEXT - 1;
        assert!(
            text.ends_with(&format!("- label {last}\n- ... and 5 more\n")),
            "{text}"
        );
        assert!(!text.contains(&format!("label {MAX_PLOT_TEXT}\n")));
    }

    #[test]
    fn messages_in_place_of_a_plot_are_told_apart_from_plots() {
        let message = Figure::message("The plot cannot be drawn.\nChoose two groups.");
        assert_eq!(
            figure_message(&message).as_deref(),
            Some("The plot cannot be drawn. Choose two groups.")
        );
        // Text with an item, or with anything else drawn, is a plot.
        let mut with_item = message.clone();
        with_item.region(0.0, 0.0, 1.0, 1.0, "Firmicutes", String::new());
        assert_eq!(figure_message(&with_item), None);
        let mut with_shape = message.clone();
        with_shape.rect(0.0, 0.0, 1.0, 1.0, Some(Color::BLACK), None);
        assert_eq!(figure_message(&with_shape), None);
        // As is text of another size, and a figure with nothing in it.
        let mut text_only = Figure::new(100.0, 100.0);
        text_only.text(0.0, 0.0, "Title", TextStyle::new(8.0));
        assert_eq!(figure_message(&text_only), None);
        assert_eq!(figure_message(&Figure::message("")), None);
    }

    #[test]
    fn settings_are_worded_for_the_reader() {
        assert_eq!(unclassified(Unclassified::Retain), "retained");
        assert_eq!(unclassified(Unclassified::Remove), "removed");
        assert_eq!(
            unclassified(Unclassified::ProportionsOnly),
            "used only for calculating feature proportions"
        );
        assert_eq!(
            unclassified(Unclassified::Pool),
            "pooled into a single feature"
        );
        assert_eq!(percent(0.95), "95");
        assert_eq!(percent(1.0), "100");
        assert_eq!(percent(0.975), "97.5");
        let mut out = String::new();
        significance(&mut out, None);
        significance(&mut out, Some(0.01));
        adjusted_for(&mut out, &[]);
        adjusted_for(&mut out, &["Age".to_string(), "BMI".to_string()]);
        assert_eq!(
            out,
            "- Filter: no p-value filter\n\
             - Filter: features with a corrected p-value above 0.01 are inactive\n\
             - Adjusted for: Age, BMI (covariates)\n"
        );
        // A custom plot is described by its own JSON, not by options.
        for mode in Mode::ALL {
            assert!(option_fields(mode, PlotKind::Custom).is_empty());
        }
    }

    /// A coverage the assistant may set (`set_analysis` takes any from 50%
    /// to 100%) is not always a whole number of percent once multiplied by
    /// 100 in floating point: 0.57 gives 56.99999999999999, which is
    /// written 57.
    #[test]
    fn percents_are_written_as_people_write_them() {
        assert_eq!(percent(0.57), "57");
        assert_eq!(percent(0.9973), "99.73");
        assert_eq!(percent(0.95), "95");
        assert_eq!(percent(1.0), "100");
        assert_eq!(percent(0.0), "0");
        assert_eq!(percent(0.125), "12.5");
    }

    #[test]
    fn an_empty_session_says_there_is_nothing_yet() {
        let mut app = app();
        assert_eq!(session(&app), "# STAMP session\n\nNo profile is loaded.\n");
        assert_eq!(
            results(&mut app, DEFAULT_RESULT_ROWS, None),
            "# Results table (Two samples)\n\n\
             No results yet: the analysis has not been run.\n"
        );
        let all = everything(&mut app);
        assert!(
            all.starts_with(
                "The following describes an analysis in STAMP (statistical analysis of \
                 taxonomic and functional profiles)."
            ),
            "{all}"
        );
        // The session, the plot and the results, in that order.
        let at = |heading: &str| all.find(heading).unwrap_or_else(|| panic!("{heading}"));
        assert!(at("# STAMP session") < at("# Current plot"));
        assert!(at("# Current plot") < at("# Results table"));
        assert!(all.contains("- Load a profile to begin\n"), "{all}");
    }

    #[test]
    fn a_profile_without_metadata_is_described() {
        let mut app = app();
        app.load_profile(
            "Enterotypes.profile.spf",
            include_str!("../../../../examples/EnterotypesArumugam/Enterotypes.profile.spf"),
        );
        app.session.unclassified = Unclassified::Pool;
        let text = session(&app);
        assert!(
            text.starts_with(
                "# STAMP session\n\n\
                 - Profile file: Enterotypes.profile.spf\n\
                 - Samples in the profile: 39; hierarchy: Phyla > Genera\n\
                 - Profile level: Phyla\n\
                 - Parent level: Entire sample\n\
                 - Unclassified: pooled into a single feature\n\
                 - No metadata loaded\n\
                 \n## Analysis: Two samples\n\n"
            ),
            "{text}"
        );
        // Two samples has no community tests.
        assert!(!text.contains("## Community tests"), "{text}");
    }

    /// A numeric field added to the example's metadata, as the assistant
    /// adds one.
    fn add_numeric(app: &mut StampApp, name: &str) {
        let samples = app.session.metadata.as_ref().unwrap().samples().to_vec();
        let values = samples
            .iter()
            .enumerate()
            .map(|(i, sample)| (sample.clone(), (i % 7).to_string()))
            .collect();
        app.add_metadata_field(name, &values, "").unwrap();
    }

    #[test]
    fn the_metadata_and_groups_are_described() {
        let mut app = example();
        add_numeric(&mut app, "Depth");
        let text = session(&app);
        let fields = lines_starting(&text, "- Metadata fields: ");
        assert_eq!(fields.len(), 1, "{text}");
        assert!(fields[0].starts_with("- Metadata fields: Enterotype, Nationality, "));
        assert!(fields[0].ends_with(", Depth (numeric)"), "{text}");
        assert!(
            text.contains(
                "- Fields added in this session, in no metadata file (save_metadata_file \
                 writes one with them): Depth\n- Samples switched on: 39 of 39\n"
            ),
            "{text}"
        );
        // Each group with its size and color.
        let groups = app.session.grouping().unwrap();
        let first = groups.names().next().unwrap().to_string();
        let size = groups.samples(&first).unwrap().len();
        let color = app.session.group_color(&first).to_hex();
        assert!(
            text.contains(&format!(
                "- Group field: Enterotype; groups (samples switched on, color in plots): \
                 {first} ({size} samples, color {color}), "
            )),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "- Color of \"All other samples\": {}\n",
                app.session.other_samples_color.to_hex()
            )),
            "{text}"
        );
    }

    #[test]
    fn each_analysis_is_described_with_its_settings() {
        let mut app = example();
        add_numeric(&mut app, "Depth");
        add_numeric(&mut app, "Age");

        app.set_mode(Mode::TwoSamples);
        app.session.samples.analysis.coverage = 0.975;
        let text = session(&app);
        let samples = &app.session.samples;
        assert!(
            text.contains(&format!(
                "## Analysis: Two samples\n\n- Sample 1: {}\n- Sample 2: {}\n- Test: {} ({})\n\
                 - Confidence interval: {} at 97.5%\n- Multiple test correction: {}\n\
                 - Filter: no p-value filter\n",
                samples.sample1,
                samples.sample2,
                samples.analysis.test.name(),
                samples.analysis.test_type.name(),
                samples.analysis.ci_method.name(),
                samples.analysis.correction.name(),
            )),
            "{text}"
        );

        app.set_mode(Mode::TwoGroups);
        app.session.groups.group2 = None;
        app.set_pair_field(Mode::TwoGroups, Some("Gender"));
        app.set_adjust_for(Mode::TwoGroups, &["Depth"]);
        app.set_p_value_filter(Some(0.01));
        let text = session(&app);
        let group1 = &app.session.groups.group1;
        assert!(
            text.contains(&format!(
                "- Group 1: {group1}\n- Group 2: all other samples\n\
                 - Samples paired by: Gender\n- Test: {} (",
                app.session.test_label(Mode::TwoGroups)
            )),
            "{text}"
        );
        assert!(
            text.contains(
                "- Adjusted for: Depth (covariates)\n- Multiple test correction: No correction\n\
                 - Filter: features with a corrected p-value above 0.01 are inactive\n"
            ),
            "{text}"
        );

        // Matching the samples chooses the test of matched groups; the
        // field is told only with such a test.
        app.set_mode(Mode::MultipleGroups);
        app.set_pair_field(Mode::MultipleGroups, Some("Gender"));
        let text = session(&app);
        assert!(
            text.contains("- Samples matched by: Gender\n- Test: Friedman test\n"),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "- Post-hoc test: {} at 95%\n",
                app.session.multi.post_hoc_test.name()
            )),
            "{text}"
        );
        app.session.multi.analysis.test =
            stamp_core::stats::multi_group::MultiGroupTest::KruskalWallis;
        let text = session(&app);
        assert!(!text.contains("matched by"), "{text}");

        app.set_mode(Mode::Correlation);
        app.session.set_correlation_field(None);
        let text = session(&app);
        assert!(
            text.contains(&format!(
                "- Numeric field: (none)\n- Correlation: {}\n",
                app.session.test_label(Mode::Correlation)
            )),
            "{text}"
        );
        app.session.set_correlation_field(Some("Depth".to_string()));
        app.set_adjust_for(Mode::Correlation, &["Age"]);
        let text = session(&app);
        assert!(
            text.contains("- Numeric field: Depth\n- Correlation: "),
            "{text}"
        );
        assert!(
            text.contains("- Adjusted for: Age (covariates)\n"),
            "{text}"
        );
        // Its community test is the correlation's.
        assert!(
            text.contains(&format!(
                "; diversity test: {}\n",
                app.session.community_settings().correlation.name()
            )),
            "{text}"
        );
    }

    /// Once the analysis has run, the summary of the status bar and what
    /// the correction found are told too.
    #[test]
    fn results_of_the_analysis_are_summarised() {
        let mut app = example();
        app.set_mode(Mode::TwoSamples);
        app.session.run_to_completion(Mode::TwoSamples);
        let text = session(&app);
        let summary = app.status_summary();
        assert!(summary.starts_with("Parent categories: "), "{summary}");
        assert!(text.contains(&format!("- {summary}\n")), "{text}");
        let correction = app.correction_info();
        assert!(correction.len() > 1, "{correction:?}");
        assert!(
            text.contains(&format!(
                "- Correction info: {}\n",
                correction[1..].join("; ")
            )),
            "{text}"
        );
        assert!(!text.contains("- Error: "), "{text}");
    }

    #[test]
    fn an_analysis_that_cannot_run_says_why() {
        let mut app = example();
        app.set_mode(Mode::TwoGroups);
        app.session.groups.group1 = "No such group".to_string();
        app.session.invalidate_all();
        app.session.run_to_completion(Mode::TwoGroups);
        let error = app.session.error(Mode::TwoGroups).expect("an error");
        let text = session(&app);
        assert!(text.contains(&format!("- Error: {error}\n")), "{text}");
    }

    #[test]
    fn community_tests_are_described_once_run() {
        let mut app = example();
        app.set_mode(Mode::TwoGroups);
        let text = session(&app);
        assert!(
            text.ends_with("- Running, or waiting for the analysis\n"),
            "{text}"
        );
        assert!(
            text.contains(&format!(
                "\n## Community tests\n\n- Settings: {}; diversity test: {}\n",
                crate::app::community_summary(&app.session.community),
                app.session.community.diversity_test.long_name()
            )),
            "{text}"
        );

        app.session.run_community_to_completion(Mode::TwoGroups);
        let text = session(&app);
        let tests = &text[text.find("## Community tests").unwrap()..];
        assert!(tests.contains("\n- PERMANOVA: "), "{tests}");
        // The measures of diversity are listed under their test.
        assert!(tests.contains(":\n  - Observed features: p = "), "{tests}");
        assert!(!tests.contains('\u{2022}'), "{tests}");

        // Cancelled: said instead of results.
        app.session.rerun_community(Mode::TwoGroups);
        app.session.update_community(Mode::TwoGroups);
        app.session.cancel_community(Mode::TwoGroups);
        let text = session(&app);
        assert!(
            text.ends_with(&format!("- {}\n", crate::session::COMMUNITY_CANCELLED)),
            "{text}"
        );
    }

    #[test]
    fn results_are_listed_smallest_corrected_p_value_first() {
        let mut app = example();
        app.set_mode(Mode::TwoSamples);
        app.session.run_to_completion(Mode::TwoSamples);
        let table = app.results_table().clone();
        let rows = table.rows.len();
        assert!(rows > 3);
        let corrected = table
            .headings
            .iter()
            .position(|h| h == "p-values (corrected)")
            .unwrap();

        let text = results(&mut app, 3, None);
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("# Results table (Two samples)"));
        assert_eq!(lines.next(), Some(""));
        assert_eq!(
            lines.next(),
            Some(
                format!(
                    "3 of {rows} rows that pass the filters, smallest corrected p-value first:"
                )
                .as_str()
            )
        );
        assert_eq!(lines.next(), Some(""));
        assert_eq!(lines.next(), Some("```tsv"));
        assert_eq!(lines.next(), Some(table.headings.join("\t").as_str()));
        let shown: Vec<Vec<&str>> = lines
            .by_ref()
            .take(3)
            .map(|line| line.split('\t').collect())
            .collect();
        assert_eq!(lines.next(), Some("```"));
        assert_eq!(lines.next(), None);
        let p = |cell: &str| cell.parse::<f64>().unwrap();
        let mut all: Vec<f64> = table.rows.iter().map(|row| p(&row[corrected])).collect();
        all.sort_by(f64::total_cmp);
        let first: Vec<f64> = shown.iter().map(|row| p(row[corrected])).collect();
        assert_eq!(first, all[..3]);

        // One feature: its row alone.
        let feature = table.rows[rows - 1][0].clone();
        let text = results(&mut app, 3, Some(&feature));
        assert!(!text.contains("rows that pass"), "{text}");
        let block: Vec<&str> = text.lines().skip_while(|l| *l != "```tsv").collect();
        assert_eq!(block.len(), 4, "{text}");
        assert!(block[2].starts_with(&format!("{feature}\t")), "{text}");
        assert_eq!(
            results(&mut app, 3, Some("No such feature")),
            "# Results table (Two samples)\n\n\
             No feature named No such feature is in the results table.\n"
        );
    }

    #[test]
    fn the_plot_names_the_feature_shown_and_those_drawn_in_red() {
        let mut app = example();
        app.set_mode(Mode::TwoGroups);
        app.set_plot_kind(PlotKind::Box);
        // Before the analysis has run, no feature is chosen.
        let text = plot(&app, MAX_PLOT_ITEMS);
        assert!(
            text.starts_with(
                "# Current plot\n\n- Plot: Box plot (id `Box`)\n- Feature shown: (none)\n"
            ),
            "{text}"
        );
        app.session.run_to_completion(Mode::TwoGroups);
        app.select_feature("Bacteroidetes");
        let text = plot(&app, MAX_PLOT_ITEMS);
        assert!(text.contains("- Feature shown: Bacteroidetes\n"), "{text}");
        // Its options, as a JSON object of its own fields.
        assert!(
            text.contains("\n## Options of this plot (JSON)\n\n```json\n{\n"),
            "{text}"
        );
        assert!(text.contains("\n  \"box_plot\": {\n"), "{text}");
        assert!(text.ends_with("}\n```\n"), "{text}");

        app.set_plot_kind(PlotKind::ExtendedErrorBar);
        app.set_highlight(Some("Phyla"), "Firmicutes");
        let text = plot(&app, MAX_PLOT_ITEMS);
        assert!(!text.contains("- Feature shown"), "{text}");
        assert!(
            text.contains("- Features drawn in red: Firmicutes\n"),
            "{text}"
        );
        // Not said of a plot that does not draw them.
        app.set_plot_kind(PlotKind::Box);
        assert!(!plot(&app, MAX_PLOT_ITEMS).contains("drawn in red"));
    }

    /// A plot the assistant drew is described by its name and its own
    /// description, cut short when long (at a character boundary).
    #[test]
    fn a_custom_plot_is_described_by_its_description() {
        let mut app = example();
        let spec = serde_json::json!({"mark": "bar", "title": "Phyla"});
        app.show_custom_plot(
            crate::plots::CustomPlot::new(
                "Phyla bars".to_string(),
                spec.clone(),
                Default::default(),
            ),
            None,
        );
        let text = plot(&app, MAX_PLOT_ITEMS);
        assert!(
            text.starts_with(
                "# Current plot\n\n- Plot: Custom plot (id `Custom`)\n\
                 - Name: Phyla bars (listed under \"Drawn by the assistant\"; give it as \
                 'plot', with a 'name', to show_custom_plot to change this plot)\n"
            ),
            "{text}"
        );
        assert!(
            text.ends_with(&format!(
                "\n## Its description, as given to show_custom_plot\n\n```json\n{}\n```\n",
                serde_json::to_string_pretty(&spec).unwrap()
            )),
            "{text}"
        );
        assert!(!text.contains("## Options of this plot"), "{text}");

        // Characters of three bytes after one of one, so that the cut
        // falls inside one.
        let description = format!("x{}", "\u{2014}".repeat(10_000));
        let long = serde_json::json!({"mark": "bar", "description": description});
        let pretty = serde_json::to_string_pretty(&long).unwrap();
        assert!(!pretty.is_char_boundary(MAX_CUSTOM_SPEC));
        app.show_custom_plot(
            crate::plots::CustomPlot::new("Long".to_string(), long, Default::default()),
            None,
        );
        let text = plot(&app, MAX_PLOT_ITEMS);
        let start = text.find("```json\n").unwrap() + "```json\n".len();
        assert!(text.ends_with("\n... (cut short)\n```\n"), "{text}");
        let end = text.find("\n... (cut short)\n```\n").unwrap();
        // As much of it as ends on a character, no more.
        let kept = &text[start..end];
        assert!(pretty.starts_with(kept));
        assert!(kept.len() < MAX_CUSTOM_SPEC && kept.len() > MAX_CUSTOM_SPEC - 3);
    }
}
