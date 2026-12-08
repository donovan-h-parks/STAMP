//! Sample metadata and the grouping of samples by a metadata field.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::error::{Result, StampError};
use crate::profile_tree::ProfileTree;
use crate::selection::SampleSelection;
use crate::text;

/// Metadata for the samples of a profile: one value per sample and field.
#[derive(Debug, Clone)]
pub struct Metadata {
    fields: Vec<String>,
    samples: Vec<String>,
    /// `values[sample][field]`
    values: Vec<Vec<String>>,
    sample_index: HashMap<String, usize>,
    /// Samples switched on or off one by one.
    active: Vec<bool>,
    /// The sample filter, and which samples it keeps.
    selection: SampleSelection,
    selected: Vec<bool>,
    /// Different for metadata that differ: a new number whenever metadata
    /// are made or changed ([`Metadata::revision`]).
    revision: u64,
}

/// A number no metadata have had before.
fn new_revision() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Samples grouped by the value of one metadata field. The groups are in
/// alphabetical order unless another was asked for
/// ([`Groups::in_order`]); the samples within each group are sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Groups {
    pub field: String,
    groups: BTreeMap<String, Vec<String>>,
    /// The names of the groups in the order they are listed.
    order: Vec<String>,
}

impl Metadata {
    /// Parse a metadata file: a header row, then one row per sample with the
    /// sample name in the first column. Samples that are not in the profile
    /// are ignored. Returns the metadata and any warnings for the user.
    pub fn read(text: &str, tree: &ProfileTree) -> Result<(Metadata, Vec<String>)> {
        // Lines are split on tabs before their cells are stripped: stripping
        // the whole line first would remove the tab before an empty first
        // cell (as pandas writes a header for an unnamed index), and shift
        // every field name by one.
        let lines = text::lines(text);
        if lines.is_empty() {
            return Err(StampError::new("Metadata file is empty."));
        }

        let mut header = text::cells(lines[0]);
        // A tab at the end of the header names no field.
        while header.len() > 1 && header.last() == Some(&"") {
            header.pop();
        }
        // A field without a name could not be told apart or chosen.
        if let Some(i) = header.iter().skip(1).position(|h| h.is_empty()) {
            return Err(StampError::new(format!(
                "Column {} of the metadata file has no heading; every column after the \
                 sample names needs the name of its field.",
                i + 2
            )));
        }
        let fields: Vec<String> = header.iter().skip(1).map(|s| s.to_string()).collect();

        let mut metadata = Metadata {
            fields,
            samples: Vec::new(),
            values: Vec::new(),
            sample_index: HashMap::new(),
            active: Vec::new(),
            selection: SampleSelection::default(),
            selected: Vec::new(),
            revision: new_revision(),
        };

        let mut unknown = Vec::new();
        let mut duplicated = Vec::new();
        for line in &lines[1..] {
            if text::strip(line).is_empty() {
                continue;
            }
            let cells = text::cells(line);
            let sample = cells[0];
            if tree.sample_index(sample).is_none() {
                unknown.push(sample.to_string());
                continue;
            }
            if metadata.sample_index.contains_key(sample) {
                duplicated.push(sample.to_string());
                continue;
            }

            // Short rows are padded with empty values; extra cells are ignored.
            let row: Vec<String> = (1..=metadata.fields.len())
                .map(|i| cells.get(i).copied().unwrap_or("").to_string())
                .collect();
            metadata
                .sample_index
                .insert(sample.to_string(), metadata.samples.len());
            metadata.samples.push(sample.to_string());
            metadata.values.push(row);
            metadata.active.push(true);
            metadata.selected.push(true);
        }

        let mut warnings = Vec::new();
        // A field is looked up by its name, which finds the first column of
        // that name; the others cannot be used.
        let mut repeated: Vec<&str> = Vec::new();
        for (i, field) in metadata.fields.iter().enumerate() {
            if !field.is_empty()
                && metadata.fields[..i].contains(field)
                && !repeated.contains(&field.as_str())
            {
                repeated.push(field);
            }
        }
        if !repeated.is_empty() {
            warnings.push(format!(
                "Field(s) named more than once in metadata file (first column used): {}",
                repeated.join(", ")
            ));
        }
        if !unknown.is_empty() {
            warnings.push(format!(
                "Unknown sample(s) specified in metadata file: {}",
                unknown.join(", ")
            ));
        }
        if !duplicated.is_empty() {
            warnings.push(format!(
                "Sample(s) listed more than once in metadata file (first entry used): {}",
                duplicated.join(", ")
            ));
        }
        let missing: Vec<&str> = tree
            .sample_names()
            .iter()
            .filter(|s| !metadata.sample_index.contains_key(*s))
            .map(String::as_str)
            .collect();
        if !missing.is_empty() {
            warnings.push(format!(
                "Missing metadata for the following samples: {}",
                missing.join(", ")
            ));
        }

        Ok((metadata, warnings))
    }

    /// Metadata with no fields for every sample of a profile, to which
    /// fields can be added ([`Metadata::add_field`]).
    pub fn for_samples(tree: &ProfileTree) -> Metadata {
        let samples = tree.sample_names().to_vec();
        let n = samples.len();
        Metadata {
            fields: Vec::new(),
            sample_index: samples
                .iter()
                .enumerate()
                .map(|(i, s)| (s.clone(), i))
                .collect(),
            samples,
            values: vec![Vec::new(); n],
            active: vec![true; n],
            selection: SampleSelection::default(),
            selected: vec![true; n],
            revision: new_revision(),
        }
    }

    /// Add a field after the others, with a value for each sample in the
    /// order of [`Metadata::samples`]. The name must be new, and neither it
    /// nor a value may hold a tab or a line break, so that the metadata can
    /// still be written as a metadata file.
    pub fn add_field(&mut self, name: &str, values: Vec<String>) -> Result<()> {
        let breaks = |text: &str| text.contains(['\t', '\n', '\r']);
        if text::strip(name).is_empty() || breaks(name) {
            return Err(StampError::new(
                "A metadata field needs a name without tabs or line breaks.",
            ));
        }
        if self.fields.iter().any(|f| f == name) {
            return Err(StampError::new(format!(
                "There is already a metadata field named {name}."
            )));
        }
        if values.len() != self.samples.len() {
            return Err(StampError::new(format!(
                "A metadata field needs a value for each of the {} samples; {} were given.",
                self.samples.len(),
                values.len()
            )));
        }
        if let Some(i) = values.iter().position(|v| breaks(v)) {
            return Err(StampError::new(format!(
                "The value of {} holds a tab or a line break.",
                self.samples[i]
            )));
        }
        self.fields.push(name.to_string());
        self.revision = new_revision();
        for (row, value) in self.values.iter_mut().zip(values) {
            row.push(value);
        }
        Ok(())
    }

    /// Remove a field and its values. False if there is no such field.
    pub fn remove_field(&mut self, name: &str) -> bool {
        let Some(f) = self.field_index(name) else {
            return false;
        };
        self.fields.remove(f);
        self.revision = new_revision();
        for row in &mut self.values {
            row.remove(f);
        }
        true
    }

    /// Metadata fields, in file order.
    pub fn fields(&self) -> &[String] {
        &self.fields
    }

    /// Samples with metadata, in file order.
    pub fn samples(&self) -> &[String] {
        &self.samples
    }

    pub fn value(&self, sample: &str, field: &str) -> Option<&str> {
        let s = *self.sample_index.get(sample)?;
        let f = self.field_index(field)?;
        Some(&self.values[s][f])
    }

    /// Distinct values of a field, sorted.
    pub fn unique_values(&self, field: &str) -> Vec<&str> {
        let Some(f) = self.field_index(field) else {
            return Vec::new();
        };
        let mut values: Vec<&str> = self.values.iter().map(|row| row[f].as_str()).collect();
        values.sort_unstable();
        values.dedup();
        values
    }

    /// True if the field holds numbers and nothing else: at least one of
    /// its values is a number, and every value that is not missing (by
    /// [`is_missing`]: empty, "NA" and the like) is a finite number.
    /// (Compare [`Metadata::holds_numbers`], which allows a few other
    /// values.)
    pub fn is_numeric(&self, field: &str) -> bool {
        let Some(f) = self.field_index(field) else {
            return false;
        };
        let mut any = false;
        for row in &self.values {
            if is_missing(&row[f]) {
                continue;
            }
            if number(&row[f]).is_none() {
                return false;
            }
            any = true;
        }
        any
    }

    /// True if a sample takes part in group analyses: it is switched on
    /// and the sample filter keeps it.
    /// True if the metadata has a row for the sample.
    pub fn contains(&self, sample: &str) -> bool {
        self.sample_index.contains_key(sample)
    }

    pub fn is_active(&self, sample: &str) -> bool {
        self.sample_index
            .get(sample)
            .is_some_and(|&i| self.active[i] && self.selected[i])
    }

    /// True if a sample is switched on (ticked in the metadata table),
    /// whether or not the sample filter keeps it.
    pub fn is_switched_on(&self, sample: &str) -> bool {
        self.sample_index
            .get(sample)
            .is_some_and(|&i| self.active[i])
    }

    /// True if the sample filter keeps a sample (whether or not it is
    /// switched on).
    pub fn is_selected(&self, sample: &str) -> bool {
        self.sample_index
            .get(sample)
            .is_some_and(|&i| self.selected[i])
    }

    /// Choose the samples of the analyses by their metadata values. Samples
    /// the selection does not keep are left out of everything, and groups
    /// none of whose samples it keeps disappear. Returns how many samples
    /// it keeps. An empty selection keeps every sample.
    pub fn set_selection(&mut self, selection: SampleSelection) -> Result<usize> {
        selection.check(self)?;
        let selected: Vec<bool> = self
            .samples
            .iter()
            .map(|sample| selection.accepts(self, sample))
            .collect();
        self.selected = selected;
        self.selection = selection;
        self.revision = new_revision();
        Ok(self.num_selected())
    }

    /// The sample filter (empty if every sample is kept).
    pub fn selection(&self) -> &SampleSelection {
        &self.selection
    }

    /// A number that identifies these metadata as they are: metadata that
    /// have been changed, or made afresh, have another, and a copy has the
    /// same. Lets what is worked out from metadata be kept until they
    /// change.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Number of samples the sample filter keeps.
    pub fn num_selected(&self) -> usize {
        self.selected.iter().filter(|&&s| s).count()
    }

    /// Include or exclude a sample from group analyses.
    pub fn set_active(&mut self, sample: &str, active: bool) {
        if let Some(&i) = self.sample_index.get(sample) {
            self.active[i] = active;
            self.revision = new_revision();
        }
    }

    pub fn active_samples(&self) -> Vec<&str> {
        self.samples
            .iter()
            .enumerate()
            .filter(|(i, _)| self.active[*i] && self.selected[*i])
            .map(|(_, s)| s.as_str())
            .collect()
    }

    /// Group the active samples by the value of a field. A group whose
    /// samples are all switched off is kept, with no samples; one whose
    /// samples the sample filter leaves out is not. Samples with no value
    /// for the field belong to no group (nor to "all other samples").
    pub fn groups(&self, field: &str) -> Result<Groups> {
        let f = self
            .field_index(field)
            .ok_or_else(|| StampError::new(format!("Unknown metadata field '{field}'.")))?;

        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (i, sample) in self.samples.iter().enumerate() {
            if !self.selected[i] || self.values[i][f].is_empty() {
                continue;
            }
            let members = groups.entry(self.values[i][f].clone()).or_default();
            if self.active[i] {
                members.push(sample.clone());
            }
        }
        for members in groups.values_mut() {
            members.sort_unstable();
        }
        let order = groups.keys().cloned().collect();
        Ok(Groups {
            field: field.to_string(),
            groups,
            order,
        })
    }

    /// True if a field holds numbers: at least three of its values are
    /// numbers, and they make up at least 90% of the values given (not
    /// missing by [`is_missing`]). Other values (an occasional "unknown")
    /// are then treated as missing. (Compare [`Metadata::is_numeric`],
    /// which asks that every value is a number.)
    pub fn holds_numbers(&self, field: &str) -> bool {
        let Some(f) = self.field_index(field) else {
            return false;
        };
        let (mut given, mut numbers) = (0usize, 0usize);
        for row in &self.values {
            if is_missing(&row[f]) {
                continue;
            }
            given += 1;
            if number(&row[f]).is_some() {
                numbers += 1;
            }
        }
        numbers >= 3 && numbers as f64 >= 0.9 * given as f64
    }

    /// A copy in which the active samples that have no value for one of
    /// `fields` are switched off, for an analysis adjusted for those
    /// fields (covariates), and the samples switched off. A sample has no
    /// value if the cell is missing ([`is_missing`]: empty, "NA" and the
    /// like) or, in a field that holds numbers ([`Metadata::holds_numbers`]),
    /// is not a number.
    pub fn leave_out_missing(&self, fields: &[String]) -> (Metadata, Vec<String>) {
        let mut out = self.clone();
        out.revision = new_revision();
        let mut left_out = Vec::new();
        let indices: Vec<(usize, bool)> = fields
            .iter()
            .filter_map(|f| Some((self.field_index(f)?, self.holds_numbers(f))))
            .collect();
        for i in 0..self.samples.len() {
            if self.active[i]
                && self.selected[i]
                && indices.iter().any(|&(f, numeric)| {
                    let value = &self.values[i][f];
                    is_missing(value) || (numeric && number(value).is_none())
                })
            {
                out.active[i] = false;
                left_out.push(self.samples[i].clone());
            }
        }
        (out, left_out)
    }

    /// The active samples that have a number in a field, with that number,
    /// in the order of the metadata table.
    pub fn numeric_values(&self, field: &str) -> Vec<(&str, f64)> {
        let Some(f) = self.field_index(field) else {
            return Vec::new();
        };
        self.samples
            .iter()
            .enumerate()
            .filter(|(i, _)| self.active[*i] && self.selected[*i])
            .filter_map(|(i, sample)| {
                text::parse_float(&self.values[i][f])
                    .filter(|value| value.is_finite())
                    .map(|value| (sample.as_str(), value))
            })
            .collect()
    }

    /// Match the samples of two groups in pairs by the value of another
    /// field (the subject each sample came from, say), for the paired
    /// tests. A value forms a pair if exactly one sample of each group has
    /// it; every other sample of the two groups is left out. The groups
    /// returned list their samples pair by pair, in the order of the
    /// values.
    pub fn paired_groups(
        &self,
        groups: &Groups,
        group1: &str,
        group2: &str,
        pair_field: &str,
    ) -> Result<Pairing> {
        let f = self
            .field_index(pair_field)
            .ok_or_else(|| StampError::new(format!("Unknown metadata field '{pair_field}'.")))?;
        let by_value = |group: &str| -> Result<BTreeMap<&str, Vec<&String>>> {
            let samples = groups
                .samples(group)
                .ok_or_else(|| StampError::new(format!("Unknown group '{group}'.")))?;
            let mut map: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
            for sample in samples {
                if let Some(&i) = self.sample_index.get(sample.as_str()) {
                    map.entry(self.values[i][f].as_str())
                        .or_default()
                        .push(sample);
                }
            }
            Ok(map)
        };
        if group1 == group2 {
            return Err(StampError::new("A paired test needs two different groups."));
        }
        let (first, second) = (by_value(group1)?, by_value(group2)?);
        let total: usize = first.values().chain(second.values()).map(Vec::len).sum();
        let (mut samples1, mut samples2) = (Vec::new(), Vec::new());
        for (value, members) in &first {
            if let ([a], Some([b])) = (members.as_slice(), second.get(value).map(Vec::as_slice)) {
                if !value.trim().is_empty() {
                    samples1.push((*a).clone());
                    samples2.push((*b).clone());
                }
            }
        }
        let pairs = samples1.len();
        let mut paired = groups.clone();
        paired.groups.insert(group1.to_string(), samples1);
        paired.groups.insert(group2.to_string(), samples2);
        Ok(Pairing {
            groups: paired,
            pairs,
            unpaired: total - 2 * pairs,
        })
    }

    /// Match the samples of several groups by the value of another field
    /// (the subject each sample came from, say), for the tests of matched
    /// groups. A value is kept if exactly one sample of every group has
    /// it; every other sample of those groups is left out. The groups
    /// returned list their samples subject by subject, in the order of the
    /// values. `pairs` of the result counts the subjects.
    pub fn matched_groups(
        &self,
        groups: &Groups,
        names: &[String],
        match_field: &str,
    ) -> Result<Pairing> {
        let f = self
            .field_index(match_field)
            .ok_or_else(|| StampError::new(format!("Unknown metadata field '{match_field}'.")))?;
        let mut by_value: Vec<BTreeMap<&str, Vec<&String>>> = Vec::new();
        let mut total = 0;
        for name in names {
            let samples = groups
                .samples(name)
                .ok_or_else(|| StampError::new(format!("Unknown group '{name}'.")))?;
            let mut map: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
            for sample in samples {
                if let Some(&i) = self.sample_index.get(sample.as_str()) {
                    map.entry(self.values[i][f].as_str())
                        .or_default()
                        .push(sample);
                    total += 1;
                }
            }
            by_value.push(map);
        }
        let mut matched: Vec<Vec<String>> = vec![Vec::new(); names.len()];
        if let Some(first) = by_value.first() {
            for value in first.keys().filter(|v| !v.trim().is_empty()) {
                let members: Vec<&String> = by_value
                    .iter()
                    .filter_map(|map| match map.get(value).map(Vec::as_slice) {
                        Some([sample]) => Some(*sample),
                        _ => None,
                    })
                    .collect();
                if members.len() == names.len() {
                    for (group, sample) in matched.iter_mut().zip(members) {
                        group.push(sample.clone());
                    }
                }
            }
        }
        let subjects = matched.first().map_or(0, Vec::len);
        let mut result = groups.clone();
        for (name, samples) in names.iter().zip(matched) {
            result.groups.insert(name.clone(), samples);
        }
        Ok(Pairing {
            groups: result,
            pairs: subjects,
            unpaired: total - subjects * names.len(),
        })
    }

    fn field_index(&self, field: &str) -> Option<usize> {
        self.fields.iter().position(|f| f == field)
    }
}

/// Two groups with their samples matched in pairs; see
/// [`Metadata::paired_groups`].
#[derive(Debug, Clone)]
pub struct Pairing {
    /// The grouping, with the samples of the two groups pair by pair.
    pub groups: Groups,
    pub pairs: usize,
    /// Samples of the two groups that had no partner, or more than one.
    pub unpaired: usize,
}

impl Pairing {
    /// A sentence saying how many pairs were found.
    pub fn summary(&self) -> String {
        let pairs = match self.pairs {
            1 => "1 pair".to_string(),
            n => format!("{n} pairs"),
        };
        match self.unpaired {
            0 => pairs,
            1 => format!("{pairs}; 1 sample without a partner left out"),
            n => format!("{pairs}; {n} samples without a partner left out"),
        }
    }
}

impl Pairing {
    /// A sentence saying how many subjects were matched across `groups`
    /// groups ([`Metadata::matched_groups`]).
    pub fn matched_summary(&self, groups: usize) -> String {
        let subjects = match self.pairs {
            1 => format!("1 subject sampled in each of the {groups} groups"),
            n => format!("{n} subjects sampled in each of the {groups} groups"),
        };
        match self.unpaired {
            0 => subjects,
            1 => format!("{subjects}; 1 other sample left out"),
            n => format!("{subjects}; {n} other samples left out"),
        }
    }
}

impl Groups {
    /// Group names, in the order of the groups: alphabetical unless
    /// [`Groups::in_order`] gave another.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.order.iter().map(String::as_str)
    }

    /// The same groups listed in another order: the groups named in
    /// `order` first, as they come there, then the others alphabetically.
    /// Names that are not groups are ignored.
    pub fn in_order(mut self, order: &[String]) -> Groups {
        let mut names: Vec<String> = Vec::with_capacity(self.groups.len());
        for name in order {
            if self.groups.contains_key(name) && !names.contains(name) {
                names.push(name.clone());
            }
        }
        let rest: Vec<String> = self
            .groups
            .keys()
            .filter(|name| !names.contains(name))
            .cloned()
            .collect();
        names.extend(rest);
        self.order = names;
        self
    }

    /// The place of a group in the order the groups are listed in
    /// ([`Groups::names`]): alphabetical, unless [`Groups::in_order`] has
    /// put them in another.
    pub fn position(&self, group: &str) -> Option<usize> {
        self.order.iter().position(|name| name == group)
    }

    /// Samples of a group, sorted.
    pub fn samples(&self, group: &str) -> Option<&[String]> {
        self.groups.get(group).map(Vec::as_slice)
    }

    /// Samples of every group except one, sorted.
    pub fn all_other_samples(&self, group: &str) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut samples: Vec<String> = self
            .groups
            .iter()
            .filter(|(name, _)| name.as_str() != group)
            .flat_map(|(_, members)| members.iter().cloned())
            .filter(|s| seen.insert(s.clone()))
            .collect();
        samples.sort_unstable();
        samples
    }

    pub fn len(&self) -> usize {
        self.groups.len()
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
}

/// The samples an analysis takes from the metadata, for counting how many
/// of them were left out of it ([`Metadata::count_in`]).
#[derive(Debug, Clone, Copy)]
pub enum Scope<'a> {
    /// Every active sample (one group against all other samples).
    Every,
    /// The samples of some groups of a field.
    Groups { field: &'a str, names: &'a [String] },
    /// The samples with a number in a field (a correlation).
    Number(&'a str),
}

impl Metadata {
    /// How many of `samples` an analysis of `scope` would take from this
    /// metadata: of the samples left out for want of a covariate's value
    /// ([`Metadata::leave_out_missing`]), those that were otherwise part of
    /// the analysis.
    pub fn count_in(&self, samples: &[String], scope: Scope<'_>) -> usize {
        match scope {
            Scope::Every => samples.len(),
            Scope::Groups { field, names } => {
                let Ok(groups) = self.groups(field) else {
                    return 0;
                };
                samples
                    .iter()
                    .filter(|sample| {
                        names
                            .iter()
                            .any(|g| groups.samples(g).is_some_and(|m| m.contains(sample)))
                    })
                    .count()
            }
            Scope::Number(field) => samples
                .iter()
                .filter(|sample| self.value(sample, field).and_then(number).is_some())
                .count(),
        }
    }
}

/// True if a metadata value stands for no value: empty, `NA`, `N/A`,
/// `NaN`, `null` or `None` (in any case).
pub fn is_missing(value: &str) -> bool {
    let value = text::strip(value);
    value.is_empty()
        || ["na", "n/a", "nan", "null", "none"]
            .iter()
            .any(|m| value.eq_ignore_ascii_case(m))
}

/// The number a metadata value holds, if any.
pub fn number(value: &str) -> Option<f64> {
    if is_missing(value) {
        return None;
    }
    text::parse_float(value).filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> ProfileTree {
        ProfileTree::read("F\tS1\tS2\tS3\tS4\nx\t1\t2\t3\t4\n").unwrap()
    }

    #[test]
    fn fields_are_added_and_removed() {
        let tree = tree();
        let mut metadata = Metadata::for_samples(&tree);
        assert_eq!(metadata.samples(), ["S1", "S2", "S3", "S4"]);
        assert!(metadata.fields().is_empty());
        let values = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        metadata
            .add_field("Site", values(&["gut", "gut", "skin", ""]))
            .unwrap();
        metadata
            .add_field("pH", values(&["7", "6.5", "5", "8"]))
            .unwrap();
        assert_eq!(metadata.fields(), ["Site", "pH"]);
        assert_eq!(metadata.value("S3", "Site"), Some("skin"));
        assert!(metadata.is_numeric("pH"));
        let groups = metadata.groups("Site").unwrap();
        assert_eq!(groups.samples("gut").unwrap(), ["S1", "S2"]);

        // Refused: a name in use, no name, a tab, the wrong number of values.
        for (name, v) in [
            ("Site", values(&["a", "b", "c", "d"])),
            (" ", values(&["a", "b", "c", "d"])),
            ("A\tB", values(&["a", "b", "c", "d"])),
            ("Depth", values(&["1", "2"])),
            ("Depth", values(&["1", "2\n", "3", "4"])),
        ] {
            assert!(metadata.add_field(name, v).is_err(), "{name}");
        }
        assert_eq!(metadata.fields(), ["Site", "pH"]);

        assert!(metadata.remove_field("Site"));
        assert!(!metadata.remove_field("Site"));
        assert_eq!(metadata.fields(), ["pH"]);
        assert_eq!(metadata.value("S2", "pH"), Some("6.5"));
    }

    const META: &str = "Sample Id\tGroup\tAge\n\
        S3\tB\t30\n\
        S1\tA\t10\n\
        \n\
        S2\tA\t20\n\
        S9\tC\t5\n\
        S1\tZ\t99\n";

    #[test]
    fn reads_values_and_reports_problems() {
        let (meta, warnings) = Metadata::read(META, &tree()).unwrap();
        assert_eq!(meta.fields(), ["Group", "Age"]);
        assert_eq!(meta.samples(), ["S3", "S1", "S2"]);
        assert_eq!(meta.value("S1", "Group"), Some("A"));
        assert_eq!(meta.value("S1", "Nope"), None);
        assert_eq!(
            warnings,
            [
                "Unknown sample(s) specified in metadata file: S9",
                "Sample(s) listed more than once in metadata file (first entry used): S1",
                "Missing metadata for the following samples: S4",
            ]
        );
    }

    /// A column without a heading is refused, naming the column; a tab at
    /// the end of the header and an empty first heading are not.
    #[test]
    fn a_field_without_a_name_is_refused() {
        let text = "Id\tGroup\t\tAge\nS1\tA\tx\t10\nS2\tB\ty\t20\n";
        let error = Metadata::read(text, &tree()).unwrap_err();
        assert_eq!(
            error.0,
            "Column 3 of the metadata file has no heading; every column after the sample \
             names needs the name of its field."
        );
        let error = Metadata::read("Id\t \tGroup\nS1\tA\tB\n", &tree()).unwrap_err();
        assert!(error.0.starts_with("Column 2 of"), "{error}");
        let (meta, _) = Metadata::read("\tGroup\t\nS1\tA\nS2\tB\n", &tree()).unwrap();
        assert_eq!(meta.fields(), ["Group"]);
    }

    /// A field named twice is read from its first column (STAMP v2 took the
    /// last), with a warning that names it once.
    #[test]
    fn repeated_field_names_are_reported() {
        let text = "Id\tGroup\tAge\tGroup\tGroup\n\
            S1\tA\t10\tX\tY\n\
            S2\tB\t20\tX\tY\n\
            S3\tA\t30\tX\tY\n\
            S4\tB\t40\tX\tY\n";
        let (meta, warnings) = Metadata::read(text, &tree()).unwrap();
        assert_eq!(meta.value("S2", "Group"), Some("B"));
        assert_eq!(
            warnings,
            ["Field(s) named more than once in metadata file (first column used): Group"]
        );
    }

    /// A field of numbers with missing values is numeric; one with no
    /// number at all, or with text that is not a missing-value marker, is
    /// not.
    #[test]
    fn missing_values_do_not_stop_a_field_being_numeric() {
        let text = "Id\tAge\tNone\tMixed\tInf\n\
            S1\t100\tNA\t1\t1\n\
            S2\tNA\t\t2\tinf\n\
            S3\t30\tn/a\tlow\t3\n\
            S4\t\tnull\t4\t4\n";
        let (meta, _) = Metadata::read(text, &tree()).unwrap();
        assert!(meta.is_numeric("Age"));
        assert!(!meta.is_numeric("None"), "no number at all");
        assert!(!meta.is_numeric("Mixed"));
        assert!(!meta.is_numeric("Inf"), "infinity is not a usable number");
        assert!(!meta.is_numeric("Nope"));
    }

    #[test]
    fn describes_fields() {
        let (meta, _) = Metadata::read(META, &tree()).unwrap();
        assert_eq!(meta.unique_values("Group"), ["A", "B"]);
        assert!(meta.is_numeric("Age"));
        assert!(!meta.is_numeric("Group"));
    }

    #[test]
    fn groups_active_samples_in_sorted_order() {
        let (mut meta, _) = Metadata::read(META, &tree()).unwrap();
        let groups = meta.groups("Group").unwrap();
        assert_eq!(groups.names().collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(groups.samples("A").unwrap(), ["S1", "S2"]);
        assert_eq!(groups.all_other_samples("B"), ["S1", "S2"]);

        meta.set_active("S3", false);
        let groups = meta.groups("Group").unwrap();
        assert_eq!(groups.len(), 2);
        assert!(groups.samples("B").unwrap().is_empty());
        assert_eq!(meta.active_samples(), ["S1", "S2"]);
        assert!(meta.groups("Nope").is_err());
    }

    #[test]
    fn groups_can_be_listed_in_another_order() {
        let (meta, _) =
            Metadata::read("Sample\tGroup\nS1\tlow\nS2\tmid\nS3\thigh\n", &tree()).unwrap();
        let groups = meta.groups("Group").unwrap();
        assert_eq!(groups.names().collect::<Vec<_>>(), ["high", "low", "mid"]);
        // Named groups first, in the order given; unknown names ignored;
        // the rest alphabetically.
        let order = ["mid".to_string(), "none".to_string(), "low".to_string()];
        let ordered = groups.clone().in_order(&order);
        assert_eq!(ordered.names().collect::<Vec<_>>(), ["mid", "low", "high"]);
        assert_eq!(ordered.samples("mid").unwrap(), ["S2".to_string()]);
        assert_eq!(groups.position("mid"), Some(2));
        assert_eq!(ordered.position("mid"), Some(0));
        assert_eq!(ordered.position("high"), Some(2));
        assert_eq!(ordered.position("none"), None);
        assert_eq!(ordered.len(), 3);
        let partly = groups.in_order(&["mid".to_string()]);
        assert_eq!(partly.names().collect::<Vec<_>>(), ["mid", "high", "low"]);
    }

    #[test]
    fn the_sample_filter_leaves_samples_and_groups_out() {
        let (mut meta, _) = Metadata::read(META, &tree()).unwrap();
        let only_a = SampleSelection::parse(&["Group=A".to_string()], &[]).unwrap();
        assert_eq!(meta.set_selection(only_a.clone()).unwrap(), 2);
        assert_eq!(meta.selection(), &only_a);
        assert_eq!(meta.active_samples(), ["S1", "S2"]);
        assert!(!meta.is_active("S3") && !meta.is_selected("S3"));
        // The group with no kept sample disappears.
        let groups = meta.groups("Group").unwrap();
        assert_eq!(groups.names().collect::<Vec<_>>(), ["A"]);
        assert_eq!(meta.numeric_values("Age"), [("S1", 10.0), ("S2", 20.0)]);
        // Switching a sample off works within the filter.
        meta.set_active("S1", false);
        assert_eq!(meta.active_samples(), ["S2"]);
        assert!(meta.is_selected("S1"));
        // A bad selection changes nothing; an empty one keeps everything.
        let bad = SampleSelection::parse(&["Group=Q".to_string()], &[]).unwrap();
        assert!(meta.set_selection(bad).is_err());
        assert_eq!(meta.num_selected(), 2);
        assert_eq!(meta.set_selection(SampleSelection::default()).unwrap(), 3);
        assert_eq!(meta.active_samples(), ["S3", "S2"]);
    }

    /// Every change gives the metadata a revision they have not had, so
    /// that what is worked out from them is worked out again; a copy
    /// keeps its revision until it is changed.
    #[test]
    fn every_change_gives_another_revision() {
        let (mut meta, _) = Metadata::read(META, &tree()).unwrap();
        let (other, _) = Metadata::read(META, &tree()).unwrap();
        assert_ne!(meta.revision(), other.revision());
        let mut seen = vec![meta.revision(), other.revision()];
        let mut changed = |meta: &Metadata| {
            assert!(!seen.contains(&meta.revision()), "{seen:?}");
            seen.push(meta.revision());
        };
        let copy = meta.clone();
        assert_eq!(copy.revision(), meta.revision());
        meta.set_active("S1", false);
        changed(&meta);
        let only_a = SampleSelection::parse(&["Group=A".to_string()], &[]).unwrap();
        meta.set_selection(only_a).unwrap();
        changed(&meta);
        let values = vec!["1".to_string(); meta.samples().len()];
        meta.add_field("Extra", values).unwrap();
        changed(&meta);
        assert!(meta.remove_field("Extra"));
        changed(&meta);
        let (left, _) = meta.leave_out_missing(&["Age".to_string()]);
        changed(&left);
        assert_eq!(copy.revision(), seen[0]);
    }

    #[test]
    fn pads_short_rows() {
        let (meta, _) = Metadata::read("Id\tA\tB\nS1\tx\n", &tree()).unwrap();
        assert_eq!(meta.value("S1", "B"), Some(""));
    }

    #[test]
    fn samples_without_a_value_belong_to_no_group() {
        let (meta, _) = Metadata::read("Id\tDiet\nS1\tA\nS2\t\nS3\tB\nS4\n", &tree()).unwrap();
        let groups = meta.groups("Diet").unwrap();
        assert_eq!(groups.names().collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(groups.all_other_samples("A"), ["S3"]);
    }

    #[test]
    fn a_header_with_an_empty_first_cell_keeps_its_field_names() {
        // As pandas writes a table with an unnamed index: the header starts
        // with a tab, which used to be stripped, shifting every name by one.
        let text = "\tDiet\tpH\t\r\nS1\tA\t7.1\r\n  S2 \tB\t6.5 \r\n \t \r\n";
        let (meta, warnings) = Metadata::read(text, &tree()).unwrap();
        assert_eq!(meta.fields(), ["Diet", "pH"]);
        assert_eq!(meta.value("S1", "Diet"), Some("A"));
        assert_eq!(meta.value("S2", "pH"), Some("6.5"));
        assert_eq!(
            warnings,
            ["Missing metadata for the following samples: S3, S4"]
        );
    }

    #[test]
    fn a_field_of_numbers_with_a_stray_value_is_still_numeric() {
        let spf = "F\tS1\tS2\tS3\tS4\tS5\tS6\tS7\tS8\tS9\tS10\tS11\tS12\nx\t1\t1\t1\t1\t1\t1\t1\t1\t1\t1\t1\t1\n";
        let tree = crate::ProfileTree::read(spf).unwrap();
        let mut text = "Id\tGroup\tTemp\tSite\tFew\n".to_string();
        for i in 1..=12 {
            let temp = match i {
                3 => "NA".to_string(),
                7 => "unknown".to_string(),
                9 => String::new(),
                _ => format!("{}.5", i),
            };
            let group = ["A", "B", "C"][i % 3];
            let few = if i <= 2 { "1" } else { "x" };
            text.push_str(&format!("S{i}\t{group}\t{temp}\tsite{}\t{few}\n", i % 2));
        }
        let (meta, _) = Metadata::read(&text, &tree).unwrap();
        // Ten of the eleven values given are numbers ("NA" and the empty
        // cell are missing, not values).
        assert!(meta.holds_numbers("Temp"));
        assert!(!meta.is_numeric("Temp"));
        assert!(!meta.holds_numbers("Site"));
        assert!(!meta.holds_numbers("Few"), "two numbers are too few");
        assert!(is_missing(" n/a ") && is_missing("") && !is_missing("0"));
        assert_eq!(number("2.5"), Some(2.5));
        assert_eq!(number("NaN"), None);

        // Left out: the samples with no number in the numeric field, the
        // stray "unknown" among them.
        let (adjusted, left_out) = meta.leave_out_missing(&["Temp".to_string()]);
        assert_eq!(left_out, ["S3", "S7", "S9"]);
        assert!(!adjusted.is_active("S7") && adjusted.is_active("S8"));
        // A categorical field leaves out only the missing.
        assert!(meta.leave_out_missing(&["Site".to_string()]).1.is_empty());

        // Of those left out, the ones an analysis would have taken: S3 and
        // S9 are of group A, S7 of group B.
        let names = |list: &[&str]| list.iter().map(|g| g.to_string()).collect::<Vec<_>>();
        assert_eq!(meta.count_in(&left_out, Scope::Every), 3);
        let groups = |list: &[&str]| {
            let names = names(list);
            meta.count_in(
                &left_out,
                Scope::Groups {
                    field: "Group",
                    names: &names,
                },
            )
        };
        assert_eq!(groups(&["A", "C"]), 2);
        assert_eq!(groups(&["C"]), 0);
        assert_eq!(meta.count_in(&left_out, Scope::Number("Temp")), 0);
        assert_eq!(meta.count_in(&left_out, Scope::Number("Few")), 0);
    }
}
