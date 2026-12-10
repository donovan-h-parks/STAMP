//! Shared-feature plot: which features each group has, and which they have
//! in common, as an UpSet plot (Lex et al. 2014) or, for two or three
//! groups, a Venn diagram.

use crate::axes::{
    group_color, scaled_ticks, y_axis, y_axis_width, Frame, AXES_COLOR, INCH, NOTE_SIZE,
};
use crate::axis::Ticks;
use crate::composition;
use crate::figure::{Color, Figure, HAlign, Stroke, TextStyle, VAlign};
use crate::text;

/// When a feature counts as present in a group and when as absent from
/// it, by the percentage of the group's samples it is found in (above
/// zero).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    /// Present if found in at least this percentage of the group's samples
    /// (and in at least one); `None`: if found in any of them.
    pub present: Option<f64>,
    /// Absent if found in less than this percentage of the group's samples;
    /// `None`: whenever not present. A feature neither present in nor
    /// absent from some group is left out of the plot.
    pub absent: Option<f64>,
}

impl Default for Rule {
    fn default() -> Self {
        Rule {
            present: Some(50.0),
            absent: None,
        }
    }
}

/// The features present in each group.
#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub groups: Vec<String>,
    pub group_colors: Vec<Color>,
    pub features: Vec<String>,
    /// `presence[feature][group]`.
    pub presence: Vec<Vec<bool>>,
    /// The rule the presence was decided by.
    pub rule: Rule,
    /// Features present in some group but neither present in nor absent
    /// from another, so left out.
    pub left_out: usize,
    /// The name of the level the features are of ("Genus"), which the
    /// UpSet plot titles its axis of numbers of features with; empty if
    /// not known, when the title is "Features".
    pub profile_level: String,
}

impl Data {
    /// Which groups each feature is present in, by `rule`. Groups without
    /// samples are left out. Unclassified features are those the data was
    /// made with.
    pub fn from_composition(data: &composition::Data, rule: Rule) -> Data {
        let members: Vec<Vec<usize>> = (0..data.groups.len())
            .map(|g| {
                (0..data.samples.len())
                    .filter(|&s| data.sample_groups.get(s) == Some(&g))
                    .collect()
            })
            .collect();
        let used: Vec<usize> = (0..data.groups.len())
            .filter(|&g| !members[g].is_empty())
            .collect();
        let mut features = Vec::new();
        let mut presence = Vec::new();
        let mut left_out = 0;
        // At least `percent` of `n` samples.
        let reaches = |found: usize, n: usize, percent: f64| {
            found as f64 >= percent / 100.0 * n as f64 - 1e-9
        };
        // The position in `used` of each sample's group, if it has one.
        let mut column = vec![usize::MAX; data.samples.len()];
        for (k, &g) in used.iter().enumerate() {
            for &s in &members[g] {
                column[s] = k;
            }
        }
        let mut found = vec![0usize; used.len()];
        for (f, name) in data.features.iter().enumerate() {
            // The samples of each group the feature is found in, from the
            // values that are not zero, as they are kept.
            found.fill(0);
            for (s, value) in data.values[f].nonzero() {
                if value > 0.0 {
                    if let Some(found) = found.get_mut(column[s]) {
                        *found += 1;
                    }
                }
            }
            // Present, or else whether absent, in each group.
            let row: Vec<(bool, bool)> = used
                .iter()
                .enumerate()
                .map(|(k, &g)| {
                    let n = members[g].len();
                    let found = found[k];
                    let present = found > 0 && rule.present.is_none_or(|p| reaches(found, n, p));
                    let absent = !present && rule.absent.is_none_or(|a| !reaches(found, n, a));
                    (present, absent)
                })
                .collect();
            if !row.iter().any(|(present, _)| *present) {
                continue;
            }
            if row.iter().any(|(present, absent)| !present && !absent) {
                left_out += 1;
                continue;
            }
            features.push(name.clone());
            presence.push(row.iter().map(|(present, _)| *present).collect());
        }
        Data {
            groups: used.iter().map(|&g| data.groups[g].clone()).collect(),
            group_colors: used.iter().map(|&g| data.group_color(g)).collect(),
            features,
            presence,
            rule,
            left_out,
            profile_level: String::new(),
        }
    }

    /// The data with the name of the level its features are of.
    pub fn with_level(mut self, level: &str) -> Data {
        self.profile_level = level.trim().to_string();
        self
    }

    /// The title of the axis of numbers of features: the level they are
    /// of, or "Features" if it is not known.
    fn axis_title(&self) -> &str {
        match self.profile_level.as_str() {
            "" => "Features",
            level => level,
        }
    }

    /// The data with its groups in `order`.
    fn in_group_order(&self, order: GroupOrder) -> Data {
        let mut groups: Vec<usize> = (0..self.groups.len()).collect();
        match order {
            GroupOrder::AsGiven => return self.clone(),
            GroupOrder::Alphabetical => groups.sort_by(|&a, &b| {
                self.groups[a]
                    .to_lowercase()
                    .cmp(&self.groups[b].to_lowercase())
                    .then_with(|| self.groups[a].cmp(&self.groups[b]))
                    .then(a.cmp(&b))
            }),
            GroupOrder::MostFeatures => {
                let size = |g: usize| self.presence.iter().filter(|p| p[g]).count();
                groups.sort_by(|&a, &b| size(b).cmp(&size(a)).then(a.cmp(&b)));
            }
        }
        Data {
            groups: groups.iter().map(|&g| self.groups[g].clone()).collect(),
            group_colors: groups.iter().map(|&g| self.color(g)).collect(),
            presence: self
                .presence
                .iter()
                .map(|row| groups.iter().map(|&g| row[g]).collect())
                .collect(),
            ..self.clone()
        }
    }

    fn color(&self, group: usize) -> Color {
        self.group_colors
            .get(group)
            .copied()
            .unwrap_or_else(|| group_color(group))
    }

    /// Every combination of groups that some feature is in exactly, with
    /// its features (alphabetical), largest first.
    pub fn intersections(&self) -> Vec<(Vec<bool>, Vec<String>)> {
        let mut found: Vec<(Vec<bool>, Vec<String>)> = Vec::new();
        for (feature, row) in self.features.iter().zip(&self.presence) {
            match found.iter_mut().find(|(set, _)| set == row) {
                Some((_, names)) => names.push(feature.clone()),
                None => found.push((row.clone(), vec![feature.clone()])),
            }
        }
        for (_, names) in &mut found {
            names.sort_by_key(|n| n.to_lowercase());
        }
        // Largest first; ties by fewer groups, then by the groups' order.
        found.sort_by(|a, b| {
            b.1.len()
                .cmp(&a.1.len())
                .then(count(&a.0).cmp(&count(&b.0)))
                .then(b.0.cmp(&a.0))
        });
        found
    }

    /// The groups of a combination, by name, and what being in it means,
    /// for example "Common to Tien Shan: in >=50% of its samples and <50%
    /// of samples from other groups".
    fn describe(&self, set: &[bool]) -> String {
        let names: Vec<&str> = self
            .groups
            .iter()
            .zip(set)
            .filter(|(_, in_set)| **in_set)
            .map(|(g, _)| g.as_str())
            .collect();
        let every = names.len() == self.groups.len();
        let verb = if self.rule.present.is_some() {
            "Common to"
        } else {
            "Found in"
        };
        let which = if every {
            "every group".to_string()
        } else {
            names.join(" and ")
        };
        let whose = if names.len() == 1 {
            "its samples"
        } else {
            "the samples of each"
        };
        let found = match self.rule.present {
            Some(p) => format!("in >={p}% of {whose}"),
            None => format!("in any of {whose}"),
        };
        let others = match (every, self.rule.absent.or(self.rule.present)) {
            (true, _) => String::new(),
            (false, Some(a)) => format!(" and <{a}% of samples from other groups"),
            (false, None) => " and in none from other groups".to_string(),
        };
        format!("{verb} {which}: {found}{others}")
    }

    /// The note above the plot: the rule, and how many features it left
    /// out.
    fn note(&self) -> String {
        let mut note = match self.rule.present {
            Some(p) => format!("Present: in >={p}% of a group's samples"),
            None => "Present: in any of a group's samples".to_string(),
        };
        if let Some(a) = self.rule.absent {
            note.push_str(&format!("; absent: in <{a}%"));
            if self.left_out > 0 {
                let s = if self.left_out == 1 { "" } else { "s" };
                note.push_str(&format!(
                    "; {} feature{s} in between left out",
                    self.left_out
                ));
            }
        }
        note
    }

    fn tooltip(&self, set: &[bool], names: &[String]) -> String {
        const LISTED: usize = 15;
        let mut text = format!("{}\n\n{} features", self.describe(set), names.len());
        for name in names.iter().take(LISTED) {
            text.push_str(&format!("\n{name}"));
        }
        if names.len() > LISTED {
            text.push_str(&format!("\n... and {} more", names.len() - LISTED));
        }
        text
    }
}

fn count(set: &[bool]) -> usize {
    set.iter().filter(|b| **b).count()
}

/// The order of the groups: the rows of an UpSet plot, and the circles of
/// a Venn diagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum GroupOrder {
    /// As in the Groups list (the order of the analysis's groups).
    #[default]
    AsGiven,
    Alphabetical,
    /// The group with the most features present first.
    MostFeatures,
}

impl GroupOrder {
    pub const ALL: [GroupOrder; 3] = [
        GroupOrder::AsGiven,
        GroupOrder::Alphabetical,
        GroupOrder::MostFeatures,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GroupOrder::AsGiven => "As in Groups list",
            GroupOrder::Alphabetical => "Alphabetical",
            GroupOrder::MostFeatures => "Most features first",
        }
    }
}

/// How the plot is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Style {
    UpSet,
    /// Only for two or three groups.
    Venn,
}

/// Appearance of the plot. Lengths are in inches.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub width: f64,
    pub height: f64,
    pub style: Style,
    /// The order of the groups.
    pub group_order: GroupOrder,
    /// Count a feature as present in a group only if found in at least
    /// `min_prevalence` percent of the group's samples (otherwise, if
    /// found in any).
    pub presence_filter: bool,
    pub min_prevalence: f64,
    /// Count a feature as absent from a group only if found in less than
    /// `absence_threshold` percent of the group's samples, and leave out
    /// features between the two thresholds (otherwise, absent whenever not
    /// present). Applies with the presence filter.
    pub absence_filter: bool,
    pub absence_threshold: f64,
    /// Most combinations of groups shown in an UpSet plot, largest first.
    pub max_intersections: usize,
    /// Size of the group names, in points.
    pub label_font_size: f64,
    /// Write the names of the groups: beside the rows of dots of an UpSet
    /// plot, beside the circles of a Venn diagram.
    pub show_group_names: bool,
    /// Size of the counts above the bars of an UpSet plot.
    pub bar_count_font_size: f64,
    /// Size of the counts inside a Venn diagram.
    pub count_font_size: f64,
    /// Write the note on prevalence above the plot.
    pub show_notes: bool,
    /// Size of the note on prevalence above the plot.
    pub note_font_size: f64,
    /// Write the number of features of each combination of groups: above
    /// its bar in an UpSet plot, in its area of a Venn diagram.
    pub show_shared_counts: bool,
    /// Write the number of features present in each group in parentheses
    /// after the group's name, as in "Core (8)".
    pub show_group_counts: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            width: 7.0,
            height: 5.0,
            style: Style::UpSet,
            group_order: GroupOrder::AsGiven,
            presence_filter: true,
            min_prevalence: 50.0,
            absence_filter: false,
            absence_threshold: 50.0,
            max_intersections: 20,
            label_font_size: NOTE_SIZE,
            show_group_names: true,
            bar_count_font_size: NOTE_SIZE,
            count_font_size: 11.0,
            show_notes: true,
            note_font_size: NOTE_SIZE,
            show_shared_counts: true,
            show_group_counts: true,
        }
    }
}

impl Options {
    /// The rule the filters set.
    pub fn rule(&self) -> Rule {
        let present = self.presence_filter.then_some(self.min_prevalence);
        Rule {
            present,
            absent: present.and(self.absence_filter.then_some(self.absence_threshold)),
        }
    }
}

/// The name of group `g` as the plot writes it: with the number of
/// features present in the group after it, unless that is turned off.
fn group_label(data: &Data, options: &Options, g: usize) -> String {
    if options.show_group_counts {
        let size = data.presence.iter().filter(|p| p[g]).count();
        format!("{} ({size})", data.groups[g])
    } else {
        data.groups[g].clone()
    }
}

/// Color of the bars of combinations of several groups, and of the
/// matrix's dots for groups not in a combination.
const SHARED: Color = Color::rgb(80, 80, 80);
const ABSENT: Color = Color::rgb(220, 220, 220);

pub fn plot(data: &Data, options: &Options) -> Figure {
    if data.groups.len() < 2 {
        return Figure::message("A shared-feature plot needs at least two groups with samples");
    }
    if data.features.is_empty() {
        return Figure::message("No feature is present in any group at this prevalence");
    }
    let ordered;
    let data = if options.group_order == GroupOrder::AsGiven {
        data
    } else {
        ordered = data.in_group_order(options.group_order);
        &ordered
    };
    match options.style {
        Style::UpSet => upset(data, options),
        Style::Venn if data.groups.len() <= 3 => venn(data, options),
        Style::Venn => Figure::message(
            "A Venn diagram is drawn for two or three groups; choose the UpSet style for more",
        ),
    }
}

fn upset(data: &Data, options: &Options) -> Figure {
    crate::axes::fitted(|| upset_unfitted(data, options))
}

/// [`upset`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn upset_unfitted(data: &Data, options: &Options) -> Figure {
    let all = data.intersections();
    let shown: Vec<&(Vec<bool>, Vec<String>)> =
        all.iter().take(options.max_intersections.max(1)).collect();
    let largest = shown.iter().map(|s| s.1.len()).max().unwrap_or(1) as f64;
    let y_ticks = Ticks::covering(0.0, largest * 1.1);

    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.2 * INCH;
    let row = (options.label_font_size + 6.0).max(14.0);
    let labels: Vec<String> = (0..data.groups.len())
        .map(|g| group_label(data, options, g))
        .collect();
    let label_width = labels
        .iter()
        .filter(|_| options.show_group_names)
        .map(|l| text::width(l, options.label_font_size))
        .fold(0.0, f64::max);
    let left = padding + label_width.max(y_axis_width(&y_ticks, true)) + 8.0;
    let matrix_height = row * data.groups.len() as f64;
    // Room above the tallest bar for its count, if the counts are written.
    let count_room = if options.show_shared_counts {
        options.bar_count_font_size
    } else {
        0.0
    };
    let frame = Frame {
        left,
        top: padding + note_room(options) + count_room + 8.0,
        right: figure.width - padding,
        bottom: figure.height - padding - matrix_height - 8.0,
    };
    if !crate::axes::room(frame.width() - INCH, frame.height() - INCH) {
        return Figure::message("The figure is too small for an UpSet plot");
    }
    let y = frame.y_scale(y_ticks.min, y_ticks.max);
    let column = frame.width() / shown.len() as f64;
    let bar = (column * 0.6).min(28.0);
    let style = TextStyle::new(options.label_font_size);
    for (k, (set, names)) in shown.iter().enumerate() {
        let centre = frame.left + column * (k as f64 + 0.5);
        let only = (count(set) == 1).then(|| set.iter().position(|b| *b).unwrap_or(0));
        let fill = only.map_or(SHARED, |g| data.color(g));
        let top = y.map(names.len() as f64);
        figure.rect(
            centre - bar / 2.0,
            top,
            bar,
            frame.bottom - top,
            Some(fill),
            Some(Stroke::solid(Color::BLACK, 0.5)),
        );
        if options.show_shared_counts {
            figure.text(
                centre,
                top - 3.0,
                names.len().to_string(),
                TextStyle::new(options.bar_count_font_size).align(HAlign::Center, VAlign::Baseline),
            );
        }
        figure.region(
            centre - bar / 2.0,
            top,
            bar,
            frame.bottom - top,
            &format!("intersection {k}"),
            data.tooltip(set, names),
        );
        // The dots beneath, joined where the combination has them.
        let row_y = |g: usize| frame.bottom + 8.0 + row * (g as f64 + 0.5);
        let members: Vec<usize> = (0..set.len()).filter(|&g| set[g]).collect();
        if let (Some(&first), Some(&last)) = (members.first(), members.last()) {
            if first != last {
                figure.line(
                    &[(centre, row_y(first)), (centre, row_y(last))],
                    Stroke::solid(SHARED, 2.0),
                );
            }
        }
        for (g, in_set) in set.iter().enumerate() {
            let fill = if *in_set { SHARED } else { ABSENT };
            figure.circle(centre, row_y(g), 4.0, Some(fill), None);
        }
    }
    for (g, label) in labels.iter().enumerate() {
        if !options.show_group_names {
            break;
        }
        figure.text(
            frame.left - 8.0,
            frame.bottom + 8.0 + row * (g as f64 + 0.5),
            label.clone(),
            style.align(HAlign::Right, VAlign::Middle),
        );
    }
    y_axis(
        &mut figure,
        &frame,
        &scaled_ticks(&y_ticks, &y),
        Some(data.axis_title()),
        AXES_COLOR,
    );
    let mut note = data.note();
    if all.len() > shown.len() {
        note.push_str(&format!(
            "; the {} largest of {} combinations",
            shown.len(),
            all.len()
        ));
    }
    if options.show_notes {
        figure.text(
            frame.left,
            padding,
            note,
            TextStyle::new(options.note_font_size).align(HAlign::Left, VAlign::Top),
        );
    }
    figure
}

/// The height the note above the plot takes, with its gap: none when it
/// is not shown.
fn note_room(options: &Options) -> f64 {
    if options.show_notes {
        options.note_font_size
    } else {
        0.0
    }
}

fn venn(data: &Data, options: &Options) -> Figure {
    crate::axes::fitted(|| venn_unfitted(data, options))
}

/// [`venn`] as the plot lays itself out, before it is fitted to the
/// margins of the figure.
fn venn_unfitted(data: &Data, options: &Options) -> Figure {
    let mut figure = Figure::with_size_inches(options.width, options.height);
    let padding = 0.2 * INCH;
    let (width, height) = (figure.width, figure.height);
    // A line of group names above the circles, and below them for three.
    let line = crate::axes::line_height(options.label_font_size) + 6.0;
    let three = data.groups.len() != 2;
    // Centres relative to the middle, in radii.
    let offsets: &[(f64, f64)] = if three {
        &[(-0.55, -0.32), (0.55, -0.32), (0.0, 0.63)]
    } else {
        &[(-0.55, 0.0), (0.55, 0.0)]
    };
    let lowest = offsets.iter().map(|o| o.1).fold(f64::MIN, f64::max);
    let highest = offsets.iter().map(|o| o.1).fold(f64::MAX, f64::min);
    // The space left under the note, and the radius that fills it.
    let (area_top, area_bottom) = (
        padding
            + if options.show_notes {
                crate::axes::line_height(options.note_font_size) + 6.0
            } else {
                0.0
            },
        height - padding,
    );
    let names = if three { 2.0 * line } else { line };
    // A margin of half an inch at each side, and no larger than looks right.
    let (across, down) = (
        (width - 2.0 * padding - INCH) / 3.1,
        (area_bottom - area_top - names) / (lowest - highest + 2.0),
    );
    let radius = across.min(down).min(1.8 * INCH);
    if !crate::axes::room(
        (across - 0.5 * INCH) * 3.1,
        (down - 0.5 * INCH) * (lowest - highest + 2.0),
    ) {
        return Figure::message("The figure is too small for a Venn diagram");
    }
    // The diagram, names included, in the middle of that space.
    let diagram = (lowest - highest + 2.0) * radius + names;
    let top = area_top + (area_bottom - area_top - diagram) / 2.0;
    let (cx, cy) = (width / 2.0, top + line - (highest - 1.0) * radius);
    let centres: Vec<(f64, f64)> = offsets
        .iter()
        .map(|&(dx, dy)| (cx + dx * radius, cy + dy * radius))
        .collect();
    let groups = centres.len();
    let centroid = (
        centres.iter().map(|c| c.0).sum::<f64>() / groups as f64,
        centres.iter().map(|c| c.1).sum::<f64>() / groups as f64,
    );
    // Where the count of each combination goes.
    let place = |set: &[bool]| -> (f64, f64) {
        let members: Vec<usize> = (0..groups).filter(|&g| set[g]).collect();
        match members.len() {
            1 => {
                let c = centres[members[0]];
                let push = if groups == 2 { 0.9 } else { 0.8 };
                if groups == 2 {
                    (c.0 + (c.0 - cx) * push, c.1)
                } else {
                    (
                        c.0 + (c.0 - centroid.0) * push,
                        c.1 + (c.1 - centroid.1) * push,
                    )
                }
            }
            2 if groups == 3 => {
                let (a, b) = (centres[members[0]], centres[members[1]]);
                let other = centres[(0..3).find(|g| !members.contains(g)).unwrap_or(0)];
                let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                (
                    mid.0 + (mid.0 - other.0) * 0.35,
                    mid.1 + (mid.1 - other.1) * 0.35,
                )
            }
            _ => centroid,
        }
    };
    // Every fill first, so that no circle's fill dims another's outline.
    for (g, &(x, y)) in centres.iter().enumerate() {
        figure.circle(x, y, radius, Some(data.color(g).with_opacity(0.5)), None);
    }
    for (g, &(x, y)) in centres.iter().enumerate() {
        figure.circle(x, y, radius, None, Some(Stroke::solid(data.color(g), 2.5)));
        let (label_x, label_y, v) = if g < 2 {
            (
                x + if g == 0 { -0.4 } else { 0.4 } * radius,
                y - radius - 6.0,
                VAlign::Baseline,
            )
        } else {
            (x, y + radius + 6.0, VAlign::Top)
        };
        if options.show_group_names {
            figure.text(
                label_x,
                label_y,
                group_label(data, options, g),
                TextStyle::new(options.label_font_size).align(HAlign::Center, v),
            );
        }
    }
    let big = TextStyle::new(options.count_font_size).align(HAlign::Center, VAlign::Middle);
    for (k, (set, names)) in data.intersections().iter().enumerate() {
        let (x, y) = place(set);
        if options.show_shared_counts {
            figure.text(x, y, names.len().to_string(), big);
        }
        figure.region(
            x - 14.0,
            y - 9.0,
            28.0,
            18.0,
            &format!("intersection {k}"),
            data.tooltip(set, names),
        );
    }
    if options.show_notes {
        figure.text(
            padding,
            padding,
            data.note(),
            TextStyle::new(options.note_font_size).align(HAlign::Left, VAlign::Top),
        );
    }
    figure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Shape;

    fn composition() -> composition::Data {
        // Features by sample; samples S1, S2 in A, S3, S4 in B, S5, S6 in C.
        composition::Data {
            features: ["a", "b", "c", "d", "e"].map(String::from).to_vec(),
            samples: ["S1", "S2", "S3", "S4", "S5", "S6"]
                .map(String::from)
                .to_vec(),
            values: vec![
                vec![1.0, 1.0, 1.0, 1.0, 1.0, 1.0], // a: everywhere
                vec![1.0, 1.0, 1.0, 0.0, 0.0, 0.0], // b: A, and half of B
                vec![0.0, 0.0, 0.0, 0.0, 2.0, 2.0], // c: C only
                vec![1.0, 0.0, 0.0, 0.0, 0.0, 0.0], // d: half of A
                vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0], // e: nowhere
            ]
            .into_iter()
            .map(stamp_core::Counts::from)
            .collect(),
            sample_groups: vec![0, 0, 1, 1, 2, 2],
            groups: ["A", "B", "C"].map(String::from).to_vec(),
            group_colors: Vec::new(),
            sort_keys: Vec::new(),
            unclassified: Vec::new(),
            totals: Vec::new(),
        }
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
    fn presence_follows_the_prevalence() {
        let half = Data::from_composition(&composition(), at(50.0));
        assert_eq!(half.features, ["a", "b", "c", "d"]);
        assert_eq!(half.presence[1], [true, true, false]);
        assert_eq!(half.presence[3], [true, false, false]);
        let all = Data::from_composition(&composition(), at(100.0));
        // b is in only half of B, d in half of A.
        assert_eq!(all.features, ["a", "b", "c"]);
        assert_eq!(all.presence[1], [true, false, false]);

        let sets = half.intersections();
        let sizes: Vec<usize> = sets.iter().map(|s| s.1.len()).collect();
        assert_eq!(sizes, [1, 1, 1, 1]);
        // Ties: single groups first.
        assert_eq!(sets[0].0.iter().filter(|b| **b).count(), 1);
        let only_a = sets.iter().find(|s| s.0 == [true, false, false]).unwrap();
        assert_eq!(only_a.1, ["d"]);
    }

    #[test]
    fn groups_can_be_put_in_order() {
        // At 50%: Z (listed first) has a, b and d; B has a and b; C has a
        // and c.
        let mut listed = composition();
        listed.groups = ["Z", "B", "C"].map(String::from).to_vec();
        let data = Data::from_composition(&listed, at(50.0));
        // The rows of the UpSet plot, top to bottom, by their labels.
        let rows = |group_order| {
            let figure = plot(
                &data,
                &Options {
                    group_order,
                    ..Options::default()
                },
            );
            let mut labels: Vec<(f64, String)> = figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text { y, text, .. } if text.ends_with(')') => Some((*y, text.clone())),
                    _ => None,
                })
                .collect();
            labels.sort_by(|a, b| a.0.total_cmp(&b.0));
            labels.into_iter().map(|(_, text)| text).collect::<Vec<_>>()
        };
        assert_eq!(rows(GroupOrder::AsGiven), ["Z (3)", "B (2)", "C (2)"]);
        assert_eq!(rows(GroupOrder::Alphabetical), ["B (2)", "C (2)", "Z (3)"]);
        assert_eq!(rows(GroupOrder::MostFeatures), ["Z (3)", "B (2)", "C (2)"]);
        listed.groups = ["B", "C", "Z"].map(String::from).to_vec();
        let data = Data::from_composition(&listed, at(50.0));
        let rows = |group_order| {
            let ordered = data.in_group_order(group_order);
            ordered.groups.clone()
        };
        assert_eq!(rows(GroupOrder::MostFeatures), ["B", "C", "Z"]);
        // The presence and colors go with their groups.
        let ordered = data.in_group_order(GroupOrder::Alphabetical);
        assert_eq!(ordered.presence, data.presence);
        let reversed = Data {
            groups: ["Z", "C", "B"].map(String::from).to_vec(),
            ..data.clone()
        };
        let sorted = reversed.in_group_order(GroupOrder::Alphabetical);
        assert_eq!(sorted.groups, ["B", "C", "Z"]);
        assert_eq!(sorted.group_colors[0], reversed.color(2));
        for (row, original) in sorted.presence.iter().zip(&reversed.presence) {
            assert_eq!(row, &vec![original[2], original[1], original[0]]);
        }
    }

    /// Present in at least `percent` of a group's samples, absent otherwise.
    fn at(percent: f64) -> Rule {
        Rule {
            present: Some(percent),
            absent: None,
        }
    }

    #[test]
    fn features_between_the_thresholds_are_left_out() {
        // Present in every sample of a group, absent below half of them: b
        // (all of A, half of B) is neither present in nor absent from B.
        let rule = Rule {
            present: Some(100.0),
            absent: Some(50.0),
        };
        let data = Data::from_composition(&composition(), rule);
        assert_eq!(data.features, ["a", "c"]);
        assert_eq!(data.left_out, 1);
        let figure = plot(&data, &Options::default());
        let note = "Present: in >=100% of a group's samples; absent: in <50%; \
                    1 feature in between left out";
        assert!(
            texts(&figure).iter().any(|t| t == note),
            "{:?}",
            texts(&figure)
        );
        assert!(figure.regions.iter().any(|r| r.tooltip.starts_with(
            "Common to C: in >=100% of its samples and <50% of samples from other groups\n"
        )));
        // The filters of the options make the rule; the absence filter
        // works with the presence filter.
        let mut options = Options::default();
        assert_eq!(options.rule(), at(50.0));
        options.absence_filter = true;
        options.absence_threshold = 10.0;
        assert_eq!(options.rule().absent, Some(10.0));
        options.presence_filter = false;
        assert_eq!(
            options.rule(),
            Rule {
                present: None,
                absent: None
            }
        );
    }

    #[test]
    fn upset_and_venn() {
        let data = Data::from_composition(&composition(), at(50.0));
        let upset = plot(&data, &Options::default());
        assert_eq!(upset.regions.len(), 4);
        let shown = texts(&upset);
        assert!(shown.contains(&"A (3)".to_string()), "{shown:?}");
        assert!(shown.contains(&"Features".to_string()));
        let tooltips = |figure: &Figure| -> Vec<String> {
            figure
                .regions
                .iter()
                .map(|r| r.tooltip.lines().next().unwrap().to_string())
                .collect()
        };
        let lines = tooltips(&upset);
        for expected in [
            "Common to every group: in >=50% of the samples of each",
            "Common to A and B: in >=50% of the samples of each and <50% of samples from \
             other groups",
            "Common to C: in >=50% of its samples and <50% of samples from other groups",
        ] {
            assert!(lines.iter().any(|l| l == expected), "{lines:?}");
        }
        assert!(shown.contains(&"Present: in >=50% of a group's samples".to_string()));
        // Without the presence filter, found in any sample counts.
        let anywhere = plot(
            &Data::from_composition(
                &composition(),
                Rule {
                    present: None,
                    absent: None,
                },
            ),
            &Options::default(),
        );
        assert!(tooltips(&anywhere)
            .iter()
            .any(|l| l == "Found in C: in any of its samples and in none from other groups"));
        let fewer = plot(
            &data,
            &Options {
                max_intersections: 2,
                ..Options::default()
            },
        );
        assert_eq!(fewer.regions.len(), 2);
        assert!(texts(&fewer)
            .iter()
            .any(|t| t.contains("the 2 largest of 4")));

        let venn = plot(
            &data,
            &Options {
                style: Style::Venn,
                ..Options::default()
            },
        );
        assert_eq!(venn.regions.len(), 4);
        assert!(texts(&venn).contains(&"C (2)".to_string()));
        // Each circle is filled with its group's color, half see-through,
        // and outlined in it.
        let fills: Vec<Color> = venn
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle {
                    fill: Some(fill), ..
                } => Some(*fill),
                _ => None,
            })
            .collect();
        assert_eq!(fills.len(), 3);
        assert!(fills.iter().all(|f| f.a == 128));
        let outlines = venn
            .shapes
            .iter()
            .filter(|s| {
                matches!(
                    s,
                    Shape::Circle {
                        stroke: Some(_),
                        ..
                    }
                )
            })
            .count();
        assert_eq!(outlines, 3);
        // Circles and names stay inside the figure, whatever its shape.
        for (width, height) in [(6.0, 4.0), (4.0, 4.0), (8.0, 3.5), (4.0, 8.0)] {
            let figure = plot(
                &data,
                &Options {
                    style: Style::Venn,
                    width,
                    height,
                    ..Options::default()
                },
            );
            for shape in &figure.shapes {
                match shape {
                    Shape::Circle { cx, cy, radius, .. } => {
                        assert!(cy + radius <= figure.height && cy - radius >= 0.0);
                        assert!(cx + radius <= figure.width && cx - radius >= 0.0);
                    }
                    Shape::Text { y, .. } => {
                        assert!(*y > 0.0 && *y < figure.height, "{width}x{height}")
                    }
                    _ => {}
                }
            }
            let below = figure
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { text, y, .. } if text == "C (2)" => Some(*y),
                    _ => None,
                })
                .unwrap();
            assert!(below + NOTE_SIZE + 2.0 <= figure.height, "{width}x{height}");
        }
        // Group names are black in both styles, not in the groups' colors.
        for (figure, name) in [(&upset, "A (3)"), (&venn, "C (2)")] {
            assert!(figure.shapes.iter().any(|s| matches!(s,
                Shape::Text { text, style, .. } if text == name && style.color == Color::BLACK)));
        }

        // Two groups.
        let mut two = composition();
        two.sample_groups = vec![0, 0, 1, 1, 1, 1];
        let two = Data::from_composition(&two, at(50.0));
        assert_eq!(two.groups.len(), 2);
        let venn = plot(
            &two,
            &Options {
                style: Style::Venn,
                ..Options::default()
            },
        );
        assert!(!venn.regions.is_empty());
    }

    #[test]
    fn the_note_above_the_plot_can_be_left_out() {
        let data = Data::from_composition(&composition(), at(50.0));
        let note = "Present: in >=50% of a group's samples".to_string();
        for style in [Style::UpSet, Style::Venn] {
            let shown = |show_notes: bool| {
                texts(&plot(
                    &data,
                    &Options {
                        style,
                        show_notes,
                        ..Options::default()
                    },
                ))
            };
            assert!(shown(true).contains(&note), "{style:?}");
            assert!(!shown(false).contains(&note), "{style:?}");
        }
    }

    #[test]
    fn too_few_groups_or_too_many_for_venn() {
        let mut one = composition();
        one.sample_groups = vec![0; 6];
        let data = Data::from_composition(&one, at(50.0));
        assert!(plot(&data, &Options::default()).regions.is_empty());

        let mut four = composition();
        four.groups.push("D".to_string());
        four.sample_groups = vec![0, 0, 1, 1, 2, 3];
        let data = Data::from_composition(&four, at(50.0));
        assert_eq!(data.groups.len(), 4);
        assert!(!plot(&data, &Options::default()).regions.is_empty());
        let venn = plot(
            &data,
            &Options {
                style: Style::Venn,
                ..Options::default()
            },
        );
        assert!(venn.regions.is_empty());
    }

    #[test]
    fn the_numbers_of_features_can_be_left_out() {
        let data = Data::from_composition(&composition(), at(50.0));
        for style in [Style::UpSet, Style::Venn] {
            let drawn = |show_shared_counts, show_group_counts| {
                plot(
                    &data,
                    &Options {
                        style,
                        show_shared_counts,
                        show_group_counts,
                        ..Options::default()
                    },
                )
            };
            let all = drawn(true, true);
            assert_eq!(
                all,
                plot(
                    &data,
                    &Options {
                        style,
                        ..Options::default()
                    }
                )
            );
            let combinations = all.regions.len();
            assert!(combinations > 1, "{style:?}");
            assert!(texts(&all).contains(&"A (3)".to_string()), "{style:?}");

            // Without the features of each group: its name alone.
            let named = texts(&drawn(true, false));
            assert!(named.contains(&"A".to_string()), "{style:?} {named:?}");
            assert!(named.contains(&"C".to_string()), "{style:?} {named:?}");
            assert!(
                !named.iter().any(|t| t.ends_with(')')),
                "{style:?} {named:?}"
            );
            assert_eq!(named.len(), texts(&all).len(), "{style:?}");

            // Without the features of each combination: one piece of text
            // fewer for each, the groups as they were, and every
            // combination still there to point at.
            let bare = drawn(false, true);
            assert_eq!(
                texts(&bare).len() + combinations,
                texts(&all).len(),
                "{style:?}"
            );
            assert!(texts(&bare).contains(&"A (3)".to_string()), "{style:?}");
            assert_eq!(bare.regions.len(), combinations, "{style:?}");
            let tooltips = |figure: &Figure| -> Vec<String> {
                figure.regions.iter().map(|r| r.tooltip.clone()).collect()
            };
            assert_eq!(tooltips(&bare), tooltips(&all), "{style:?}");

            let neither = texts(&drawn(false, false));
            assert_eq!(neither.len() + combinations, texts(&all).len());
            assert!(neither.contains(&"A".to_string()), "{style:?}");
        }
        // An UpSet plot gives the room of the numbers above its bars to
        // the bars.
        let tallest = |show_shared_counts| {
            let figure = plot(
                &data,
                &Options {
                    show_shared_counts,
                    ..Options::default()
                },
            );
            figure
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect { height, .. } => Some(*height),
                    _ => None,
                })
                .fold(0.0, f64::max)
        };
        assert!(tallest(false) > tallest(true));
    }

    /// With grid lines on, the bars of an UpSet plot stand on pale lines
    /// across the plot at the ticks of its axis, drawn beneath them; a
    /// Venn diagram has no axis and no lines.
    #[test]
    fn grid_lines_run_behind_the_bars_of_an_upset_plot() {
        let data = Data::from_composition(&composition(), at(50.0));
        // The places among the shapes of the grid lines and of the bars.
        let lines = |figure: &Figure| -> Vec<usize> {
            figure
                .shapes
                .iter()
                .enumerate()
                .filter_map(|(i, shape)| match shape {
                    crate::figure::Shape::Line { points, stroke }
                        if stroke.color == crate::axes::GRID_COLOR =>
                    {
                        assert_eq!(points[0].1, points[1].1, "level");
                        Some(i)
                    }
                    _ => None,
                })
                .collect()
        };
        let first_bar = |figure: &Figure| {
            figure
                .shapes
                .iter()
                .position(|shape| matches!(shape, crate::figure::Shape::Rect { .. }))
                .expect("a bar")
        };
        let drawn = |style, grid| {
            let options = Options {
                style,
                ..Options::default()
            };
            crate::axes::with_grid(grid, || plot(&data, &options))
        };
        let upset = drawn(Style::UpSet, true);
        let found = lines(&upset);
        assert!(found.len() > 1, "{found:?}");
        assert!(found.iter().all(|&line| line < first_bar(&upset)));
        // Nothing else changes.
        let plain = drawn(Style::UpSet, false);
        assert!(lines(&plain).is_empty());
        assert_eq!(plain.shapes.len() + found.len(), upset.shapes.len());
        assert_eq!(texts(&plain), texts(&upset));
        assert_eq!(drawn(Style::Venn, true), drawn(Style::Venn, false));
    }

    /// The axis of the bars is titled with the level of the features,
    /// when it is known.
    #[test]
    fn the_bar_axis_names_the_level_of_the_features() {
        let data = Data::from_composition(&composition(), at(50.0));
        let unnamed = texts(&plot(&data, &Options::default()));
        assert!(unnamed.contains(&"Features".to_string()), "{unnamed:?}");
        for level in ["Genus", " Genus "] {
            let named = texts(&plot(&data.clone().with_level(level), &Options::default()));
            assert!(named.contains(&"Genus".to_string()), "{named:?}");
            assert!(!named.contains(&"Features".to_string()), "{named:?}");
            assert_eq!(named.len(), unnamed.len());
        }
        // A level without a name is not known.
        let blank = texts(&plot(&data.clone().with_level(" "), &Options::default()));
        assert_eq!(blank, unnamed);
    }
}
