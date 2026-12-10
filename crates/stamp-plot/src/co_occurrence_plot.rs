//! Correlations between features (co-occurrence): a symmetric heatmap of
//! the correlation of every pair of the chosen features, or the
//! correlations of one feature with every other as ranked bars.

use stamp_core::stats::cluster::Linkage;
use stamp_core::stats::co_occurrence::{
    co_occurrence, partners, top_features, CoOccurrence, FeatureRanking, Partner,
};
use stamp_core::stats::correlation::{correlation_p_value, CorrelationMethod};
use stamp_core::stats::results::{clr_values, format_p_value};
use stamp_core::Profile;

use crate::axes::{color_scale_ends, fonts, ColorRange, INCH, NOTE_SIZE};
use crate::correlation_plot;
use crate::figure::{Color, Figure, HAlign, Stroke, TextStyle, VAlign};
use crate::group_heatmap::{color_bar, color_bar_height, text_color_on};
use crate::heatmap::{arrange, dendrogram, ColorMap, Order};
use crate::p_values::{p_value_text, tooltip_lines, PValueKind};
use crate::text;

/// What is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum View {
    /// Every pair of the chosen features.
    Matrix,
    /// One feature against every other.
    OneFeature,
    /// One feature against one other, a point for each sample.
    Pair,
}

/// What is correlated, and which features.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub method: CorrelationMethod,
    /// Correlate centred log ratios instead of proportions.
    pub clr: bool,
    pub ranking: FeatureRanking,
    /// Number of features chosen by `ranking`.
    pub top: usize,
    /// Features always included, whatever their rank.
    pub forced: Vec<String>,
    pub view: View,
    /// With [`View::OneFeature`], the number of strongest correlations shown.
    pub partner_count: usize,
    /// Mark correlations whose q-value is below `q_threshold` and whose
    /// coefficient is at least `mark_min_coefficient` from zero.
    pub mark_significant: bool,
    pub q_threshold: f64,
    pub mark_min_coefficient: f64,
    /// Leave out features present (above zero) in fewer than this
    /// percentage of the samples, unless chosen by name.
    pub min_prevalence: f64,
    /// If set, the only features that are ranked and correlated (those
    /// that pass the filters of the analysis, say), apart from features
    /// chosen by name. Given when the plot is drawn, so not saved.
    #[serde(skip)]
    pub only: Option<Vec<String>>,
}

impl Settings {
    /// True if a feature may be ranked and correlated.
    fn allows(&self, feature: &str) -> bool {
        self.only
            .as_ref()
            .is_none_or(|only| only.iter().any(|name| name == feature))
    }

    /// True if a correlation is marked as significant.
    pub fn marks(&self, coefficient: f64, q: f64) -> bool {
        self.mark_significant
            && q < self.q_threshold
            && coefficient.abs() >= self.mark_min_coefficient
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            method: CorrelationMethod::Spearman,
            clr: false,
            ranking: FeatureRanking::MeanAbundance,
            top: 30,
            forced: Vec::new(),
            view: View::Matrix,
            partner_count: 30,
            mark_significant: true,
            q_threshold: 0.05,
            mark_min_coefficient: 0.0,
            min_prevalence: 0.0,
            only: None,
        }
    }
}

/// The correlations of the chosen features in some samples of a profile,
/// and how they were obtained.
#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub result: CoOccurrence,
    pub clr: bool,
    /// How the features were chosen, for a note on the plot.
    pub selection: String,
}

/// Each feature's values in the chosen samples (`columns`, all if `None`):
/// proportions (%), for ranking, and the values to correlate (the same, or
/// centred log ratios over all the profile's features).
fn feature_values(
    profile: &Profile,
    columns: Option<&[usize]>,
    clr: bool,
) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let pick = |row: Vec<f64>| match columns {
        Some(columns) => columns.iter().map(|&c| row[c]).collect(),
        None => row,
    };
    let proportions: Vec<Vec<f64>> = profile
        .features()
        .iter()
        .map(|f| pick(profile.percentages(f)))
        .collect();
    let values = if clr {
        clr_values(profile).into_iter().map(pick).collect()
    } else {
        proportions.clone()
    };
    (proportions, values)
}

/// True if a feature is present (above zero) in at least `min_prevalence`
/// percent of the samples.
fn prevalent(proportions: &[f64], min_prevalence: f64) -> bool {
    if min_prevalence <= 0.0 {
        return true;
    }
    let present = proportions.iter().filter(|&&v| v > 0.0).count();
    100.0 * present as f64 >= min_prevalence * proportions.len() as f64
}

/// Indices of named features, or an error naming one that is unknown.
fn indices(profile: &Profile, names: &[String]) -> Result<Vec<usize>, String> {
    names
        .iter()
        .map(|name| {
            profile
                .features()
                .iter()
                .position(|f| f.name == *name)
                .ok_or_else(|| format!("Unknown feature '{name}'"))
        })
        .collect()
}

impl Data {
    /// Correlate the features `settings` chooses, in the samples of the
    /// profile at `columns` (every sample if `None`).
    pub fn compute(
        profile: &Profile,
        columns: Option<&[usize]>,
        settings: &Settings,
    ) -> Result<Data, String> {
        let samples = columns.map_or(profile.sample_names.len(), <[usize]>::len);
        if samples < 3 {
            return Err("Correlations need at least three samples".to_string());
        }
        let forced = indices(profile, &settings.forced)?;
        let (proportions, values) = feature_values(profile, columns, settings.clr);
        // Only features prevalent enough compete for the top places.
        let eligible: Vec<usize> = (0..proportions.len())
            .filter(|&i| {
                prevalent(&proportions[i], settings.min_prevalence)
                    && settings.allows(&profile.features()[i].name)
            })
            .collect();
        let candidates: Vec<Vec<f64>> = eligible.iter().map(|&i| proportions[i].clone()).collect();
        let mut chosen: Vec<usize> = top_features(&candidates, settings.ranking, settings.top, &[])
            .into_iter()
            .map(|k| eligible[k])
            .collect();
        for index in forced {
            if !chosen.contains(&index) {
                chosen.push(index);
            }
        }
        if chosen.len() < 2 {
            return Err("Correlations need at least two features".to_string());
        }
        let names: Vec<String> = chosen
            .iter()
            .map(|&i| profile.features()[i].name.clone())
            .collect();
        let rows: Vec<Vec<f64>> = chosen.iter().map(|&i| values[i].clone()).collect();
        let added = chosen.len() - settings.top.min(eligible.len()).min(chosen.len());
        let mut selection = format!(
            "{} features of highest {}",
            chosen.len() - added,
            match settings.ranking {
                FeatureRanking::MeanAbundance => "mean proportion",
                FeatureRanking::Prevalence => "prevalence",
            }
        );
        if added > 0 {
            selection.push_str(&format!(" and {added} chosen"));
        }
        Ok(Data {
            result: co_occurrence(names, &rows, settings.method),
            clr: settings.clr,
            selection,
        })
    }
}

/// Correlations of one feature with every other feature of the profile,
/// strongest first.
pub fn compute_partners(
    profile: &Profile,
    columns: Option<&[usize]>,
    feature: &str,
    settings: &Settings,
) -> Result<Vec<Partner>, String> {
    let samples = columns.map_or(profile.sample_names.len(), <[usize]>::len);
    if samples < 3 {
        return Err("Correlations need at least three samples".to_string());
    }
    let target = indices(profile, &[feature.to_string()])?[0];
    let (proportions, values) = feature_values(profile, columns, settings.clr);
    let others: Vec<(String, &[f64])> = profile
        .features()
        .iter()
        .enumerate()
        .filter(|(i, f)| {
            *i != target
                && prevalent(&proportions[*i], settings.min_prevalence)
                && settings.allows(&f.name)
        })
        .map(|(i, f)| (f.name.clone(), values[i].as_slice()))
        .collect();
    Ok(partners(&values[target], &others, settings.method))
}

/// The feature most strongly correlated with `feature` in the samples at
/// `columns` (all if `None`): the one a [`pair_plot`] draws when no other
/// is named.
pub fn strongest_partner(
    profile: &Profile,
    columns: Option<&[usize]>,
    feature: &str,
    settings: &Settings,
) -> Result<String, String> {
    compute_partners(profile, columns, feature, settings)?
        .into_iter()
        .find(|p| p.coefficient.is_finite())
        .map(|p| p.feature)
        .ok_or_else(|| "No other feature varies among these samples".to_string())
}

/// The groups that color the samples of a [`pair_plot`].
#[derive(Debug, Clone, Copy)]
pub struct PairGroups<'a> {
    /// The group of each sample of the profile, in the order of its
    /// columns.
    pub sample_groups: &'a [usize],
    pub names: &'a [String],
    pub colors: &'a [Color],
    /// Marker of each group; by the group's place where missing.
    pub markers: &'a [crate::axes::Marker],
}

/// One feature against another, a point for each sample (those of the
/// profile at `columns`, all if `None`), with their correlation by the
/// settings' method. `other` is the feature on the vertical axis; without
/// it, the feature most strongly correlated with `feature`. The axes show
/// proportions whatever is correlated.
pub fn pair_plot(
    profile: &Profile,
    columns: Option<&[usize]>,
    feature: &str,
    other: Option<&str>,
    groups: Option<PairGroups<'_>>,
    settings: &Settings,
    options: &correlation_plot::Options,
) -> Figure {
    match pair_data(profile, columns, feature, other, groups, settings) {
        Ok(data) => correlation_plot::plot(&data, options),
        Err(message) => Figure::message(&message),
    }
}

/// What a [`pair_plot`] draws.
pub fn pair_data(
    profile: &Profile,
    columns: Option<&[usize]>,
    feature: &str,
    other: Option<&str>,
    groups: Option<PairGroups<'_>>,
    settings: &Settings,
) -> Result<correlation_plot::Data, String> {
    let all: Vec<usize>;
    let columns = match columns {
        Some(columns) => columns,
        None => {
            all = (0..profile.sample_names.len()).collect();
            &all
        }
    };
    if columns.len() < 3 {
        return Err("Correlations need at least three samples".to_string());
    }
    let x = indices(profile, &[feature.to_string()])?[0];
    let other = match other {
        Some(name) => name.to_string(),
        None => strongest_partner(profile, Some(columns), feature, settings)?,
    };
    let y = indices(profile, std::slice::from_ref(&other))?[0];
    if x == y {
        return Err("Choose two different features".to_string());
    }
    let (proportions, values) = feature_values(profile, Some(columns), settings.clr);
    let statistics = match settings.method.coefficient(&values[x], &values[y]) {
        Some(coefficient) => format!(
            "{} = {:.3}, {} (n = {})",
            coefficient_label(settings.method, settings.clr),
            coefficient,
            p_value_text(
                &format_p_value(correlation_p_value(coefficient, columns.len()), -15),
                None
            ),
            columns.len()
        ),
        None => "No correlation: one of the features does not vary".to_string(),
    };
    Ok(correlation_plot::Data {
        feature: format!("{other} against {feature}"),
        field: format!("{feature} (%)"),
        points: columns
            .iter()
            .enumerate()
            .map(|(i, &column)| correlation_plot::Point {
                sample: profile.sample_names[column].clone(),
                value: proportions[x][i],
                percent: proportions[y][i],
                group: groups.and_then(|g| g.sample_groups.get(column).copied()),
            })
            .collect(),
        groups: groups.map(|g| g.names.to_vec()).unwrap_or_default(),
        group_colors: groups.map(|g| g.colors.to_vec()).unwrap_or_default(),
        group_markers: groups.map(|g| g.markers.to_vec()).unwrap_or_default(),
        statistics: Some(statistics),
        value_label: Some(format!("{other} (%)")),
    })
}

/// Label of a coefficient: "Spearman rho of CLR values".
fn coefficient_label(method: CorrelationMethod, clr: bool) -> String {
    let base = match method {
        CorrelationMethod::Pearson => "Pearson r",
        CorrelationMethod::Spearman => "Spearman rho",
    };
    if clr {
        format!("{base} (centred log-ratios)")
    } else {
        format!("{base} (proportions)")
    }
}

/// Appearance of the plots. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    /// Which of the two decides the size of the square of the heatmap
    /// when it is not fitted to its cells; both are limits unless one is
    /// named.
    pub sized_by: crate::axes::SizedBy,
    /// Size the figure to give every cell `cell_size` (or every bar
    /// `cell_size` of height).
    pub fit_to_cells: bool,
    pub cell_size: f64,
    /// Order of the features: clustered, or as chosen.
    pub order: Order,
    pub show_dendrogram: bool,
    pub dendrogram_size: f64,
    pub color_map: ColorMap,
    /// Run the color map from +1 down to -1, so that the red end of a map
    /// from red to blue marks positive correlations.
    pub reverse_colors: bool,
    /// Write each correlation in its cell.
    pub show_values: bool,
    pub value_font_size: f64,
    pub show_color_scale: bool,
    /// How far the color scale of the matrix reaches: from -1 to 1, or
    /// from the weakest correlation drawn to the strongest.
    pub color_range: ColorRange,
    /// Ends of the color scale set by hand, overriding `color_range`;
    /// correlations beyond them take the color of the nearer end.
    pub color_limits: Option<(f64, f64)>,
    pub truncate_labels: Option<usize>,
    pub label_font_size: f64,
    /// Write the names of the features: beside the rows and beneath the
    /// columns of the matrix, beside the bars.
    pub show_labels: bool,
    /// p- and q-values below ten to this power are shown as a bound in the
    /// tooltips.
    pub min_p_value_exponent: i32,
    /// Features whose row and column of the matrix are outlined in red.
    #[serde(skip)]
    pub highlighted: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 7.0,
            sized_by: crate::axes::SizedBy::Smaller,
            fit_to_cells: true,
            cell_size: 0.16,
            order: Order::Cluster(Linkage::Average),
            show_dendrogram: true,
            dendrogram_size: 0.6,
            color_map: ColorMap::RedToBlue,
            reverse_colors: true,
            show_values: false,
            value_font_size: 5.0,
            show_color_scale: true,
            color_range: ColorRange::Full,
            color_limits: None,
            truncate_labels: Some(40),
            label_font_size: NOTE_SIZE,
            show_labels: true,
            min_p_value_exponent: -15,
            highlighted: Vec::new(),
        }
    }
}

impl Options {
    /// Color of a correlation from -1 to 1.
    fn color(&self, r: f64) -> Color {
        self.color_between(r, (-1.0, 1.0))
    }

    /// Color of a correlation on a scale from `low` to `high`; beyond
    /// them, the color of the nearer end.
    fn color_between(&self, r: f64, (low, high): (f64, f64)) -> Color {
        let fraction = ((r - low) / (high - low)).clamp(0.0, 1.0);
        self.color_map.color(if self.reverse_colors {
            1.0 - fraction
        } else {
            fraction
        })
    }
}

const DIAGONAL_COLOR: Color = Color::rgb(0xe8, 0xe8, 0xe8);

fn shorten(name: &str, length: Option<usize>) -> String {
    match length {
        Some(length) => text::truncate(name, length),
        None => name.to_string(),
    }
}

fn significance_note(settings: &Settings, tests: usize) -> String {
    let strength = if settings.mark_min_coefficient > 0.0 {
        format!(
            " and |{}| \u{2265} {}",
            settings.method.coefficient_name(),
            settings.mark_min_coefficient
        )
    } else {
        String::new()
    };
    format!(
        "* q-value < {}{strength} (Benjamini-Hochberg over {tests} correlations)",
        settings.q_threshold
    )
}

/// The heatmap of every pair of features.
pub fn matrix_plot(data: &Data, settings: &Settings, options: &Options) -> Figure {
    crate::axes::fitted(|| matrix_plot_unfitted(data, settings, options))
}

/// [`matrix_plot`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn matrix_plot_unfitted(data: &Data, settings: &Settings, options: &Options) -> Figure {
    let result = &data.result;
    let n = result.features.len();
    if n < 2 {
        return Figure::message("Correlations need at least two features");
    }
    let items: Vec<Vec<f64>> = result
        .coefficients
        .iter()
        .map(|r| {
            r.iter()
                .map(|&v| if v.is_finite() { v } else { 0.0 })
                .collect()
        })
        .collect();
    // The ends of the color scale; the correlation of a feature with
    // itself is not drawn.
    let data_range = (0..n)
        .flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j)))
        .map(|(i, j)| result.coefficients[i][j])
        .filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
    let range = color_scale_ends(
        options.color_range,
        options.color_limits,
        (-1.0, 1.0),
        data_range,
    );
    let order_kind = match options.order {
        Order::MeanAbundance => Order::Original,
        other => other,
    };
    let (order, tree) = arrange(&items, &result.features, order_kind);
    let tree = tree.filter(|_| options.show_dendrogram);
    let labels: Vec<String> = order
        .iter()
        .map(|&i| shorten(&result.features[i], options.truncate_labels))
        .collect();
    let size = options.label_font_size;
    let label_width = labels
        .iter()
        .filter(|_| options.show_labels)
        .map(|l| text::width(l, size))
        .fold(0.0, f64::max);

    let margin = 0.15 * INCH;
    let dendrogram_space = if tree.is_some() {
        options.dendrogram_size * INCH
    } else {
        0.0
    };
    let tests = (0..n)
        .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
        .filter(|&(i, j)| result.q_values[i][j].is_finite())
        .count();
    let notes: Vec<String> = {
        let mut notes = vec![format!("{} samples; {}", result.samples, data.selection)];
        if settings.mark_significant {
            notes.push(significance_note(settings, tests));
        }
        notes
    };
    let notes_height = notes.len() as f64 * NOTE_SIZE * 1.4;
    let scale_height = if options.show_color_scale {
        color_bar_height() + 0.12 * INCH
    } else {
        0.0
    };
    let (left, top) = (margin + dendrogram_space, margin + dendrogram_space);
    let below = 4.0 + label_width + 0.12 * INCH + scale_height + notes_height + margin;
    let right_space = 4.0 + label_width + margin;
    let (cell, mut figure) = if options.fit_to_cells {
        let cell = options.cell_size * INCH;
        let width = (left + cell * n as f64 + right_space).max(3.5 * INCH);
        let height = top + cell * n as f64 + below;
        (cell, Figure::new(width, height))
    } else {
        let mut figure = options.sized_by.figure(options.width, options.height);
        let (across, down) = (
            figure.width - left - right_space,
            figure.height - top - below,
        );
        let side = options.sized_by.side(across, down);
        let cell = side / n as f64;
        let spare = options.sized_by.spare(across, down, 0.5 * INCH);
        options.sized_by.close(&mut figure, across, down, side);
        if !crate::axes::room(spare.0, spare.1) {
            return Figure::message(
                "The figure is too small for this heatmap; enlarge it or fit it to its cells",
            );
        }
        (cell, figure)
    };
    let (right, bottom) = (left + cell * n as f64, top + cell * n as f64);

    let mark_style =
        TextStyle::new((cell * 0.9).clamp(4.0, 10.0)).align(HAlign::Center, VAlign::Middle);
    let value_style = TextStyle::new(options.value_font_size).align(HAlign::Center, VAlign::Middle);
    for (r, &i) in order.iter().enumerate() {
        for (c, &j) in order.iter().enumerate() {
            let value = result.coefficients[i][j];
            let (x, y) = (left + cell * c as f64, top + cell * r as f64);
            let fill = if i == j {
                DIAGONAL_COLOR
            } else if value.is_finite() {
                options.color_between(value, range)
            } else {
                Color::WHITE
            };
            figure.rect(x, y, cell + 0.3, cell + 0.3, Some(fill), None);
            if i == j || !value.is_finite() {
                continue;
            }
            let q = result.q_values[i][j];
            if options.show_values {
                figure.text(
                    x + cell / 2.0,
                    y + cell / 2.0,
                    format!("{value:.2}"),
                    value_style.color(text_color_on(fill)),
                );
            } else if settings.marks(value, q) {
                figure.text(
                    x + cell / 2.0,
                    y + cell * 0.62,
                    "*",
                    mark_style.color(text_color_on(fill)),
                );
            }
            figure.region(
                x,
                y,
                cell,
                cell,
                &result.features[i],
                format!(
                    "{} and {}\n{}: {value:.3}\n{}",
                    result.features[i],
                    result.features[j],
                    result.method.coefficient_name(),
                    tooltip_lines(
                        &format_p_value(result.p_values[i][j], options.min_p_value_exponent),
                        &format_p_value(q, options.min_p_value_exponent),
                        PValueKind::QValue,
                    ),
                ),
            );
            // A feature is in a whole row and column of cells: not marked.
            figure.mark_last(crate::figure::Mark::None);
        }
    }
    figure.rect(
        left,
        top,
        right - left,
        bottom - top,
        None,
        Some(Stroke::solid(Color::BLACK, 0.5)),
    );
    // The row and the column of each highlighted feature.
    for (k, &i) in order.iter().enumerate() {
        if options.highlighted.contains(&result.features[i]) {
            let start = cell * k as f64;
            figure.outline_highlighted(left, top + start, right - left, cell);
            figure.outline_highlighted(left + start, top, cell, bottom - top);
        }
    }

    let style = TextStyle::new(size);
    if options.show_labels && cell >= size * 0.8 {
        for (k, label) in labels.iter().enumerate() {
            let middle = cell * (k as f64 + 0.5);
            figure.text(
                right + 4.0,
                top + middle,
                label.clone(),
                style.align(HAlign::Left, VAlign::Middle),
            );
            figure.text(
                left + middle,
                bottom + 4.0,
                label.clone(),
                style.align(HAlign::Right, VAlign::Middle).rotated(90.0),
            );
        }
    }
    if let Some(tree) = &tree {
        let max = tree.max_height().max(f64::MIN_POSITIVE);
        let leaf_y = |position: usize| top + cell * (position as f64 + 0.5);
        let base = left - 2.0;
        let across = |h: f64| base - (base - margin) * h / max;
        dendrogram(&mut figure, tree, &leaf_y, &across, false);
        let leaf_x = |position: usize| left + cell * (position as f64 + 0.5);
        let base = top - 2.0;
        let up = |h: f64| base - (base - margin) * h / max;
        dendrogram(&mut figure, tree, &leaf_x, &up, true);
    }

    let mut y = bottom + 4.0 + label_width + 0.12 * INCH;
    if options.show_color_scale {
        let ticks: Vec<(f64, String)> = if range == (-1.0, 1.0) {
            [-1.0, -0.5, 0.0, 0.5, 1.0]
                .iter()
                .map(|&v| (v, crate::axis::format_tick(v, if v == 0.0 { 0 } else { 1 })))
                .collect()
        } else {
            let ticks = crate::axis::Ticks::inside(range.0, range.1);
            ticks
                .positions
                .iter()
                .copied()
                .zip(ticks.labels())
                .collect()
        };
        let width = (2.0 * INCH).min(figure.width - 2.0 * margin);
        color_bar(
            &mut figure,
            margin,
            y,
            width,
            &|f| options.color_between(range.0 + f * (range.1 - range.0), range),
            range,
            &ticks,
            &coefficient_label(result.method, data.clr),
        );
        y += scale_height;
    }
    for note in notes {
        figure.text(
            margin,
            y,
            note,
            TextStyle::new(NOTE_SIZE).align(HAlign::Left, VAlign::Top),
        );
        y += NOTE_SIZE * 1.4;
    }
    figure
}

/// The correlations of one feature with the others, as bars from zero,
/// strongest first.
#[allow(clippy::too_many_arguments)]
pub fn partner_plot(
    feature: &str,
    found: &[Partner],
    samples: usize,
    clr: bool,
    settings: &Settings,
    options: &Options,
) -> Figure {
    crate::axes::fitted(|| partner_plot_unfitted(feature, found, samples, clr, settings, options))
}

/// [`partner_plot`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn partner_plot_unfitted(
    feature: &str,
    found: &[Partner],
    samples: usize,
    clr: bool,
    settings: &Settings,
    options: &Options,
) -> Figure {
    let shown: Vec<&Partner> = found.iter().take(settings.partner_count.max(1)).collect();
    if shown.is_empty() {
        return Figure::message(&format!(
            "'{feature}' does not vary in these samples, or no other feature does"
        ));
    }
    let size = options.label_font_size;
    let labels: Vec<String> = shown
        .iter()
        .map(|p| shorten(&p.feature, options.truncate_labels))
        .collect();
    let label_width = labels
        .iter()
        .filter(|_| options.show_labels)
        .map(|l| text::width(l, size))
        .fold(0.0, f64::max);
    let margin = 0.15 * INCH;
    let title_height = fonts().axis_label * 1.6;
    let notes = {
        let mut notes = vec![format!(
            "{samples} samples; the {} strongest of {} correlations",
            shown.len(),
            found.len()
        )];
        if settings.mark_significant {
            notes.push(significance_note(settings, found.len()));
        }
        notes
    };
    let axis_height = fonts().tick * 1.4 + 4.0 + fonts().axis_label * 1.5;
    let below = axis_height + notes.len() as f64 * NOTE_SIZE * 1.4 + margin;
    let left = margin + label_width + 6.0;
    let top = margin + title_height;
    let (row, mut figure) = if options.fit_to_cells {
        let row = options.cell_size * INCH;
        let width = crate::axes::set_width(options.width);
        (
            row,
            Figure::new(width, top + row * shown.len() as f64 + below),
        )
    } else {
        let figure = Figure::with_size_inches(options.width, options.height);
        let row = (figure.height - top - below) / shown.len() as f64;
        if !crate::axes::room(f64::INFINITY, (row - 2.0) * shown.len() as f64) {
            return Figure::message("The figure is too small for this many correlations");
        }
        (row, figure)
    };
    let right = figure.width - margin - 0.3 * INCH;
    if !crate::axes::room(right - left - INCH, f64::INFINITY) {
        return Figure::message("The figure is too narrow for these feature names");
    }
    let bottom = top + row * shown.len() as f64;
    let x_of = |r: f64| left + (right - left) * (r + 1.0) / 2.0;

    figure.text(
        (left + right) / 2.0,
        margin,
        format!("Correlations with {feature}"),
        crate::axes::axis_label_style().align(HAlign::Center, VAlign::Top),
    );
    // Grid lines at the ticks.
    let grey = Stroke::solid(Color::rgb(0xcc, 0xcc, 0xcc), 0.5);
    for tick in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        let x = x_of(tick);
        let stroke = if tick == 0.0 {
            Stroke::solid(Color::BLACK, 0.75)
        } else {
            grey
        };
        figure.line(&[(x, top), (x, bottom)], stroke);
        figure.line(
            &[(x, bottom), (x, bottom + 3.0)],
            Stroke::solid(Color::BLACK, 0.5),
        );
        figure.text(
            x,
            bottom + 4.0,
            crate::axis::format_tick(tick, if tick == 0.0 { 0 } else { 1 }),
            crate::axes::tick_style().align(HAlign::Center, VAlign::Top),
        );
    }
    figure.line(
        &[(left, bottom), (right, bottom)],
        Stroke::solid(Color::BLACK, 0.5),
    );
    figure.text(
        (left + right) / 2.0,
        bottom + 4.0 + fonts().tick * 1.4,
        coefficient_label(settings.method, clr),
        crate::axes::axis_label_style().align(HAlign::Center, VAlign::Top),
    );
    let style = TextStyle::new(size);
    for (k, (partner, label)) in shown.iter().zip(&labels).enumerate() {
        let y = top + row * k as f64;
        let (x0, x1) = (x_of(0.0), x_of(partner.coefficient));
        let fill = options.color(partner.coefficient);
        figure.rect(
            x0.min(x1),
            y + row * 0.15,
            (x1 - x0).abs(),
            row * 0.7,
            Some(fill),
            Some(Stroke::solid(Color::rgb(0x55, 0x55, 0x55), 0.4)),
        );
        if options.show_labels {
            figure.text(
                left - 6.0,
                y + row / 2.0,
                label.clone(),
                style.align(HAlign::Right, VAlign::Middle),
            );
        }
        if settings.marks(partner.coefficient, partner.q_value) {
            let (x, align) = if partner.coefficient >= 0.0 {
                (x1 + 2.0, HAlign::Left)
            } else {
                (x1 - 2.0, HAlign::Right)
            };
            figure.text(
                x,
                y + row * 0.62,
                "*",
                TextStyle::new((row * 0.9).clamp(5.0, 10.0)).align(align, VAlign::Middle),
            );
        }
        figure.region(
            left,
            y,
            right - left,
            row,
            &partner.feature,
            format!(
                "{}\n{}: {:.3}\n{}",
                partner.feature,
                settings.method.coefficient_name(),
                partner.coefficient,
                tooltip_lines(
                    &format_p_value(partner.p_value, options.min_p_value_exponent),
                    &format_p_value(partner.q_value, options.min_p_value_exponent),
                    PValueKind::QValue,
                ),
            ),
        );
    }
    let mut y = bottom + axis_height;
    for note in notes {
        figure.text(
            margin,
            y,
            note,
            TextStyle::new(NOTE_SIZE).align(HAlign::Left, VAlign::Top),
        );
        y += NOTE_SIZE * 1.4;
    }
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;

    fn profile() -> Profile {
        let spf = "F\ts1\ts2\ts3\ts4\ts5\ts6\n\
            a\t10\t20\t30\t40\t50\t60\n\
            b\t11\t19\t33\t38\t52\t61\n\
            c\t60\t50\t40\t30\t20\t10\n\
            d\t0\t0\t0\t0\t0\t0\n\
            e\t1\t0\t2\t0\t1\t0\n";
        let tree = stamp_core::ProfileTree::read(spf).unwrap();
        let samples = ["s1", "s2", "s3", "s4", "s5", "s6"];
        tree.profile(&samples, None, "F", stamp_core::Unclassified::Retain)
            .unwrap()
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
    fn features_are_chosen_and_correlated() {
        let settings = Settings {
            top: 3,
            ..Settings::default()
        };
        let data = Data::compute(&profile(), None, &settings).unwrap();
        let mut names = data.result.features.clone();
        names.sort();
        assert_eq!(names, ["a", "b", "c"]);
        assert_eq!(data.result.samples, 6);
        let at = |name: &str| data.result.features.iter().position(|f| f == name).unwrap();
        assert!(data.result.coefficients[at("a")][at("c")] < -0.9);
        assert_eq!(data.selection, "3 features of highest mean proportion");
        // A chosen feature is added; an unknown one is an error.
        let forced = Settings {
            top: 2,
            forced: vec!["e".into()],
            ..settings.clone()
        };
        let data = Data::compute(&profile(), None, &forced).unwrap();
        assert_eq!(data.result.features.len(), 3);
        assert_eq!(data.result.features[2], "e");
        assert_eq!(
            data.selection,
            "2 features of highest mean proportion and 1 chosen"
        );
        let unknown = Settings {
            forced: vec!["zz".into()],
            ..settings.clone()
        };
        assert_eq!(
            Data::compute(&profile(), None, &unknown).unwrap_err(),
            "Unknown feature 'zz'"
        );
        // e is present in half of the samples: left out at 60%.
        let common = Settings {
            top: 5,
            min_prevalence: 60.0,
            ..settings.clone()
        };
        let data = Data::compute(&profile(), None, &common).unwrap();
        assert!(!data.result.features.contains(&"e".to_string()));
        assert!(!data.result.features.contains(&"d".to_string()));
        // Only some samples.
        let data = Data::compute(&profile(), Some(&[0, 1, 2, 3]), &settings).unwrap();
        assert_eq!(data.result.samples, 4);
        assert!(Data::compute(&profile(), Some(&[0, 1]), &settings).is_err());
        // Centred log ratios differ from proportions.
        let clr = Settings {
            clr: true,
            method: CorrelationMethod::Pearson,
            ..settings.clone()
        };
        let plain = Settings {
            method: CorrelationMethod::Pearson,
            ..settings
        };
        let (a, b) = (
            Data::compute(&profile(), None, &clr).unwrap(),
            Data::compute(&profile(), None, &plain).unwrap(),
        );
        assert_ne!(a.result.coefficients[0][1], b.result.coefficients[0][1]);
    }

    /// The cells of the matrix are square. With a set size the figure is
    /// as large as fits in the width and the height both, or, sized by
    /// one of them, exactly that and as large the other way as the
    /// square makes it.
    #[test]
    fn the_matrix_is_sized_by_its_width_or_its_height() {
        use crate::axes::SizedBy;
        let settings = Settings {
            top: 5,
            ..Settings::default()
        };
        let data = Data::compute(&profile(), None, &settings).unwrap();
        let sized = |sized_by: SizedBy| {
            let options = Options {
                fit_to_cells: false,
                width: 6.0,
                height: 4.0,
                sized_by,
                ..Options::default()
            };
            crate::axes::fitting(|| matrix_plot(&data, &settings, &options))
        };
        let cell = |figure: &Figure| figure.regions[0].width;
        let both = sized(SizedBy::Smaller);
        assert!(both.width <= 6.0 * INCH && both.height <= 4.0 * INCH);
        assert!(both.width < 6.0 * INCH || both.height < 4.0 * INCH);
        let wide = sized(SizedBy::Width);
        assert_eq!(wide.width, 6.0 * INCH);
        assert_eq!(wide.set_size, (Some(6.0 * INCH), None));
        let high = sized(SizedBy::Height);
        assert_eq!(high.height, 4.0 * INCH);
        assert_eq!(high.set_size, (None, Some(4.0 * INCH)));
        // The larger of the two squares is the one the other length
        // would have held back.
        assert!(cell(&wide).max(cell(&high)) > cell(&both) + 1.0);
        assert!((cell(&wide).min(cell(&high)) - cell(&both)).abs() < 0.5);
    }

    #[test]
    fn the_matrix_is_symmetric_and_marks_significance() {
        let settings = Settings {
            top: 5,
            ..Settings::default()
        };
        let data = Data::compute(&profile(), None, &settings).unwrap();
        let figure = matrix_plot(&data, &settings, &Options::default());
        // 25 cells; d does not vary, so its pairs have no region.
        assert_eq!(figure.regions.len(), 20 - 8);
        let shown = texts(&figure);
        assert!(shown.iter().any(|t| t == "*"));
        assert!(shown.contains(&"Spearman rho (proportions)".to_string()));
        assert!(shown.iter().any(|t| t.starts_with("* q-value < 0.05")));
        assert!(shown.iter().any(|t| t.starts_with("6 samples;")));
        // Rows and columns follow the same order: each label twice.
        for name in ["a", "b", "c", "d", "e"] {
            assert_eq!(shown.iter().filter(|t| *t == name).count(), 2, "{name}");
        }
        let unmarked = Settings {
            mark_significant: false,
            ..settings.clone()
        };
        assert!(!texts(&matrix_plot(&data, &unmarked, &Options::default()))
            .iter()
            .any(|t| t == "*"));
        // Only strong correlations marked.
        let strong = Settings {
            mark_min_coefficient: 1.5,
            ..settings.clone()
        };
        let figure = matrix_plot(&data, &strong, &Options::default());
        let stars = |figure: &Figure| texts(figure).iter().filter(|t| *t == "*").count();
        assert_eq!(stars(&figure), 0);
        assert!(stars(&matrix_plot(&data, &settings, &Options::default())) > 0);
        assert!(texts(&figure)
            .iter()
            .any(|t| t.contains("|rho| \u{2265} 1.5")));
        let values = Options {
            show_values: true,
            ..Options::default()
        };
        assert!(texts(&matrix_plot(&data, &settings, &values))
            .iter()
            .any(|t| t == "-1.00"));
    }

    #[test]
    fn small_p_values_are_written_as_a_bound() {
        let settings = Settings {
            top: 3,
            ..Settings::default()
        };
        let data = Data::compute(&profile(), None, &settings).unwrap();
        // The preference for the smallest p-value written.
        let options = Options {
            min_p_value_exponent: -2,
            ..Options::default()
        };
        let figure = matrix_plot(&data, &settings, &options);
        assert!(figure
            .regions
            .iter()
            .any(|r| r.tooltip.contains("Uncorrected p-value: < 1e-2")));
        let found = compute_partners(&profile(), None, "a", &settings).unwrap();
        let figure = partner_plot("a", &found, 6, false, &settings, &options);
        assert!(figure.regions.iter().any(|r| r.tooltip.contains("< 1e-2")));
        // a and c are perfectly anti-correlated: p = 0, written as a bound.
        let pair = pair_data(&profile(), None, "a", Some("c"), None, &settings).unwrap();
        let statistics = pair.statistics.unwrap();
        assert!(statistics.contains(", p < 1e-15 (n = 6)"), "{statistics}");
    }

    #[test]
    fn colors_run_from_blue_to_red() {
        let options = Options::default();
        let negative = options.color(-1.0);
        let positive = options.color(1.0);
        assert!(positive.r > positive.b && negative.b > negative.r);
        assert_eq!(options.color(0.0), Color::rgb(247, 247, 247));
    }

    #[test]
    fn partners_of_one_feature() {
        let settings = Settings::default();
        let found = compute_partners(&profile(), None, "a", &settings).unwrap();
        // d does not vary and is left out.
        let names: Vec<&str> = found.iter().map(|p| p.feature.as_str()).collect();
        assert_eq!(names.len(), 3);
        assert!(!names.contains(&"d"));
        let figure = partner_plot("a", &found, 6, false, &settings, &Options::default());
        let shown = texts(&figure);
        assert!(shown.contains(&"Correlations with a".to_string()));
        assert_eq!(figure.regions.len(), 3);
        assert!(compute_partners(&profile(), None, "nope", &settings).is_err());
        let flat = partner_plot("d", &[], 6, false, &settings, &Options::default());
        assert!(texts(&flat)[0].contains("does not vary"));
    }

    #[test]
    fn only_some_features_may_be_correlated() {
        // The features that pass the filters of the analysis, say.
        let only = Settings {
            only: Some(vec!["a".into(), "c".into(), "e".into()]),
            ..Settings::default()
        };
        let partners = compute_partners(&profile(), None, "a", &only).unwrap();
        let mut names: Vec<&str> = partners.iter().map(|p| p.feature.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["c", "e"]);
        let data = Data::compute(&profile(), None, &only).unwrap();
        let mut features = data.result.features.clone();
        features.sort();
        assert_eq!(features, ["a", "c", "e"]);
        // A feature chosen by name is included whatever passes.
        let forced = Settings {
            forced: vec!["b".into()],
            ..only
        };
        let data = Data::compute(&profile(), None, &forced).unwrap();
        assert!(data.result.features.contains(&"b".to_string()));
    }

    /// The color scale of the matrix runs from -1 to 1, between the
    /// smallest and largest coefficients, or between limits set by hand.
    #[test]
    fn the_color_scale_runs_over_all_coefficients_the_data_or_the_limits() {
        let settings = Settings {
            top: 5,
            ..Settings::default()
        };
        let data = Data::compute(&profile(), None, &settings).unwrap();
        let full = texts(&matrix_plot(&data, &settings, &Options::default()));
        assert!(full.contains(&"\u{2212}1.0".to_string()), "{full:?}");
        assert!(full.contains(&"1.0".to_string()), "{full:?}");
        let limited = Options {
            color_limits: Some((-0.5, 0.5)),
            ..Options::default()
        };
        let shown = texts(&matrix_plot(&data, &settings, &limited));
        assert!(!shown.contains(&"1.0".to_string()), "{shown:?}");
        assert!(shown.contains(&"0.4".to_string()), "{shown:?}");
        // Between the extremes of the coefficients off the diagonal, as
        // limits set to those extremes would draw it.
        let n = data.result.features.len();
        let (low, high) = (0..n)
            .flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| data.result.coefficients[i][j])
            .filter(|v| v.is_finite())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v), hi.max(v))
            });
        let from_data = Options {
            color_range: ColorRange::Data,
            ..Options::default()
        };
        let same = Options {
            color_limits: Some((low, high)),
            ..Options::default()
        };
        assert_eq!(
            texts(&matrix_plot(&data, &settings, &from_data)),
            texts(&matrix_plot(&data, &settings, &same))
        );
        assert_eq!(
            Options::default().color_between(2.0, (-0.5, 0.5)),
            Options::default().color(1.0)
        );
    }
}
