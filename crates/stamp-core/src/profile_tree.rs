//! Reading STAMP profile files (`.spf`) into a hierarchy of features.

use std::collections::{HashMap, HashSet};

use crate::counts::Counts;
use crate::error::{Result, StampError};
use crate::text;

/// Name of the implicit root of every hierarchy.
pub const ENTIRE_SAMPLE: &str = "Entire sample";

/// A profile file: a hierarchy of features with one count per sample at each
/// leaf.
#[derive(Debug, Clone)]
pub struct ProfileTree {
    hierarchy_headings: Vec<String>,
    sample_names: Vec<String>,
    sample_index: HashMap<String, usize>,
    /// Node names; node 0 is the root.
    node_names: Vec<String>,
    /// Leaves in depth-first order, children in order of first appearance.
    leaves: Vec<Leaf>,
    sample_totals: Vec<f64>,
}

#[derive(Debug, Clone)]
pub(crate) struct Leaf {
    /// Node ids from the first hierarchical level down to the leaf.
    pub(crate) path: Vec<usize>,
    /// The count in each sample; most are zero in large profiles, and only
    /// those that are not are kept.
    pub(crate) counts: Counts,
}

/// True if a value marks an unclassified feature: `unclassified` in any case,
/// or the GreenGenes form `x__unclassified`.
pub fn is_unclassified(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower == "unclassified" || lower.get(1..) == Some("__unclassified")
}

/// Why a file that is not text cannot be read as a profile.
pub const NOT_TEXT: &str = "This is not a text file, so it is not a profile STAMP can read.";

/// Why a text file that does not look like a table cannot be read as a
/// profile, with what a profile is and the other formats STAMP reads.
pub fn not_a_profile() -> String {
    format!(
        "This is not a profile STAMP can read. A STAMP profile is a tab-separated table: a \
         header row naming the hierarchical levels and then the samples, and a row for each \
         feature with its name (and those of the levels above it) followed by a number for \
         each sample. STAMP also reads BIOM tables, mothur taxonomy files, profiles written \
         by {}, and function tables exported from IMG/M.",
        crate::import::PROFILERS
    )
}

/// True if a file's contents, decoded as text, are binary data: they hold
/// NUL characters, or many bytes that are not UTF-8 (shown as U+FFFD). Only
/// the start is looked at; a few such bytes are allowed, for text written
/// in another encoding.
pub fn is_binary(text: &str) -> bool {
    let mut end = text.len().min(65_536);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let start = &text[..end];
    let (mut chars, mut replaced) = (0usize, 0usize);
    for c in start.chars() {
        if c == '\0' {
            return true;
        }
        chars += 1;
        replaced += usize::from(c == '\u{fffd}');
    }
    replaced >= 4 && replaced * 20 > chars
}

impl ProfileTree {
    /// Parse the contents of a STAMP profile file.
    pub fn read(text: &str) -> Result<ProfileTree> {
        if is_binary(text) {
            return Err(StampError::new(NOT_TEXT));
        }
        let lines: Vec<&str> = text::lines(text).into_iter().map(text::strip).collect();
        // A file that is not a table at all (a readme, say) has no tab in
        // its first line, or no number in its first row of data: it says
        // so, rather than that it lacks samples.
        let first_row = lines.iter().skip(1).find(|line| !line.is_empty());
        if lines.first().is_some_and(|header| !header.contains('\t'))
            || first_row.is_some_and(|row| !row.split('\t').any(text::is_number))
        {
            return Err(StampError::new(not_a_profile()));
        }
        if lines.len() < 2 {
            return Err(StampError::new(
                "Profile file must contain a header row and at least one row of data.",
            ));
        }

        // The first numeric entry of the first data row marks the first sample column.
        let num_levels = lines[1]
            .split('\t')
            .position(text::is_number)
            .unwrap_or_else(|| lines[1].split('\t').count());

        let headings = text::cells(lines[0]);
        let split = num_levels.min(headings.len());
        let hierarchy_headings: Vec<String> =
            headings[..split].iter().map(|s| s.to_string()).collect();
        let sample_names: Vec<String> = headings[split..].iter().map(|s| s.to_string()).collect();

        if sample_names.len() < 2 {
            return Err(StampError::new(
                "Profile file must contain at least two samples.",
            ));
        }
        if hierarchy_headings.is_empty() {
            return Err(StampError::new(
                "Profile file must contain a column indicating feature names.",
            ));
        }
        // Levels are chosen by their heading, so two with the same heading,
        // or one named as the level above them all, would be taken for
        // another level.
        for (i, heading) in hierarchy_headings.iter().enumerate() {
            if heading == ENTIRE_SAMPLE {
                return Err(StampError::new(format!(
                    "A hierarchical level of the profile file is named '{ENTIRE_SAMPLE}', \
                     which is STAMP's name for the whole sample. Please rename it."
                )));
            }
            if hierarchy_headings[..i].contains(heading) {
                return Err(StampError::new(format!(
                    "Profile file contains more than one hierarchical level named \
                     '{heading}'."
                )));
            }
        }

        let mut sample_index = HashMap::new();
        for (i, name) in sample_names.iter().enumerate() {
            if sample_index.insert(name.clone(), i).is_some() {
                return Err(StampError::new(format!(
                    "Profile file contains more than one sample named '{name}'."
                )));
            }
        }

        check_hierarchy(&lines, num_levels)?;
        let ambiguous = names_on_several_levels(&lines, num_levels);

        let num_samples = sample_names.len();
        let mut builder = Builder::new();
        let mut sample_totals = vec![0.0; num_samples];

        for (i, line) in lines.iter().enumerate().skip(1) {
            if line.is_empty() {
                continue;
            }
            let parse_error =
                || StampError::new(format!("Failed to correctly parse line: {}", i + 1));

            let cells = text::cells(line);
            if cells.len() != num_levels + num_samples {
                return Err(parse_error());
            }
            let mut nonzero = Vec::new();
            for (j, cell) in cells[num_levels..].iter().enumerate() {
                let count = text::parse_float(cell).ok_or_else(parse_error)?;
                // A count must be a finite, non-negative number. STAMP v2
                // accepted nan, inf and negative values, which then gave
                // NaN or negative proportions in every analysis.
                if !count.is_finite() || count < 0.0 {
                    return Err(StampError::new(format!(
                        "Line {}: the count '{}' for sample '{}' is not a finite, \
                         non-negative number.",
                        i + 1,
                        cell.trim(),
                        sample_names[j]
                    )));
                }
                if count != 0.0 {
                    nonzero.push((j, count));
                }
            }
            let counts = Counts::from_nonzero(num_samples, nonzero);

            // Unclassified entries are named after the last classified level
            // above them. When that name is used on more than one level (a
            // phylum and a class both called Actinobacteria), the level's
            // heading is added, so that the unclassified entries beneath each
            // stay apart instead of becoming one feature with two parents.
            let mut last_classified = "";
            let mut last_level = 0;
            let mut node = 0;
            for (level, category) in cells[..num_levels].iter().enumerate() {
                let name = if is_unclassified(category) {
                    if !last_classified.is_empty() && ambiguous.contains(last_classified) {
                        format!(
                            "Unclassified {last_classified} ({})",
                            hierarchy_headings[last_level]
                        )
                    } else {
                        format!("Unclassified {last_classified}")
                            .trim_end()
                            .to_string()
                    }
                } else {
                    last_classified = category;
                    last_level = level;
                    category.to_string()
                };
                node = builder.child(node, name);
            }

            counts.add_to(&mut sample_totals);
            builder.add_counts(node, counts);
        }

        let (node_names, leaves) = builder.finish(num_levels);
        Ok(ProfileTree {
            hierarchy_headings,
            sample_names,
            sample_index,
            node_names,
            leaves,
            sample_totals,
        })
    }

    /// Headings of the hierarchical levels, from the top level down.
    pub fn hierarchy_headings(&self) -> &[String] {
        &self.hierarchy_headings
    }

    pub fn sample_names(&self) -> &[String] {
        &self.sample_names
    }

    pub fn num_samples(&self) -> usize {
        self.sample_names.len()
    }

    /// Column index of a sample.
    pub fn sample_index(&self, name: &str) -> Option<usize> {
        self.sample_index.get(name).copied()
    }

    /// Total number of sequences in a sample.
    pub fn sample_total(&self, name: &str) -> Option<f64> {
        self.sample_index(name).map(|i| self.sample_totals[i])
    }

    /// Number of leaf features (unique full lineages).
    pub fn num_leaves(&self) -> usize {
        self.leaves.len()
    }

    /// Every leaf as its lineage (one name per hierarchical level) and its
    /// counts per sample, in depth-first order.
    pub fn rows(&self) -> impl Iterator<Item = (Vec<&str>, &Counts)> + '_ {
        self.leaves.iter().map(|leaf| {
            let lineage = leaf
                .path
                .iter()
                .map(|&n| self.node_names[n].as_str())
                .collect();
            (lineage, &leaf.counts)
        })
    }

    /// Depth of a hierarchical level: 0 for the entire sample (`None`), 1 for
    /// the first heading, and so on.
    pub fn level_depth(&self, heading: Option<&str>) -> Result<usize> {
        match heading {
            None => Ok(0),
            Some(ENTIRE_SAMPLE) => Ok(0),
            Some(h) => self
                .hierarchy_headings
                .iter()
                .position(|x| x == h)
                .map(|i| i + 1)
                .ok_or_else(|| StampError::new(format!("Unknown hierarchical level '{h}'."))),
        }
    }

    pub(crate) fn leaves(&self) -> &[Leaf] {
        &self.leaves
    }

    pub(crate) fn node_name(&self, node: usize) -> &str {
        &self.node_names[node]
    }
}

/// Verify that every feature below the top level has a single parent.
fn check_hierarchy(lines: &[&str], num_levels: usize) -> Result<()> {
    let mut parents: Vec<HashMap<&str, &str>> = vec![HashMap::new(); num_levels];
    // The header row is included, as in the Python implementation; it is harmless.
    for (i, line) in lines.iter().enumerate() {
        let line_no = i + 1;
        // Only the hierarchy, not the counts after it.
        let categories: Vec<&str> = line.split('\t').take(num_levels).map(text::strip).collect();
        for r in 1..categories.len() {
            let value = categories[r];
            if is_unclassified(value) {
                continue;
            }
            let parent = categories[r - 1];
            if is_unclassified(parent) {
                return Err(StampError::new(format!(
                    "Line {line_no}: Child {value} has an unclassified parent."
                )));
            }
            match parents[r].get(value) {
                None => {
                    parents[r].insert(value, parent);
                }
                Some(&known) if known != parent => {
                    return Err(StampError::new(format!(
                        "Line {line_no}: Data does not form a strict hierarchy. Child {value} has multiple parents (e.g., {known}, {parent})."
                    )));
                }
                Some(_) => {}
            }
        }
    }
    Ok(())
}

/// Classified names that appear on more than one hierarchical level. Empty
/// cells (and blank lines) name nothing.
fn names_on_several_levels<'a>(lines: &[&'a str], num_levels: usize) -> HashSet<&'a str> {
    let mut level_of: HashMap<&str, usize> = HashMap::new();
    let mut several = HashSet::new();
    for &line in lines.iter().skip(1) {
        // Only the hierarchy, not the counts after it.
        for (level, name) in line
            .split('\t')
            .take(num_levels)
            .map(text::strip)
            .enumerate()
        {
            if name.is_empty() || is_unclassified(name) {
                continue;
            }
            if *level_of.entry(name).or_insert(level) != level {
                several.insert(name);
            }
        }
    }
    several
}

/// Incrementally builds the tree while rows are read.
struct Builder {
    names: Vec<String>,
    parents: Vec<usize>,
    children: Vec<Vec<usize>>,
    lookup: HashMap<(usize, String), usize>,
    counts: HashMap<usize, Counts>,
}

impl Builder {
    fn new() -> Self {
        Builder {
            names: vec![ENTIRE_SAMPLE.to_string()],
            parents: vec![0],
            children: vec![Vec::new()],
            lookup: HashMap::new(),
            counts: HashMap::new(),
        }
    }

    fn child(&mut self, parent: usize, name: String) -> usize {
        if let Some(&id) = self.lookup.get(&(parent, name.clone())) {
            return id;
        }
        let id = self.names.len();
        self.names.push(name.clone());
        self.parents.push(parent);
        self.children.push(Vec::new());
        self.children[parent].push(id);
        self.lookup.insert((parent, name), id);
        id
    }

    fn add_counts(&mut self, leaf: usize, counts: Counts) {
        match self.counts.get_mut(&leaf) {
            Some(existing) => existing.add(&counts),
            None => {
                self.counts.insert(leaf, counts);
            }
        }
    }

    fn finish(mut self, num_levels: usize) -> (Vec<String>, Vec<Leaf>) {
        let mut leaves = Vec::with_capacity(self.counts.len());
        // Depth-first traversal, visiting children in order of first appearance.
        let mut stack: Vec<usize> = self.children[0].iter().rev().copied().collect();
        while let Some(node) = stack.pop() {
            if let Some(counts) = self.counts.remove(&node) {
                let mut path = Vec::with_capacity(num_levels);
                let mut current = node;
                while current != 0 {
                    path.push(current);
                    current = self.parents[current];
                }
                path.reverse();
                leaves.push(Leaf { path, counts });
            }
            stack.extend(self.children[node].iter().rev());
        }
        (self.names, leaves)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = "Phylum\tGenus\tS1\tS2\tS3\n\
        Firmicutes\tBacillus\t1\t2\t3\n\
        Proteobacteria\tEscherichia\t4\t5\t6\n\
        \n\
        Firmicutes\tunclassified\t7\t8\t9\n\
        Firmicutes\tBacillus\t10\t20\t30\n\
        unclassified\tg__unclassified\t1\t1\t1\n";

    #[test]
    fn reads_headings_samples_and_totals() {
        let tree = ProfileTree::read(SMALL).unwrap();
        assert_eq!(tree.hierarchy_headings(), ["Phylum", "Genus"]);
        assert_eq!(tree.sample_names(), ["S1", "S2", "S3"]);
        assert_eq!(tree.sample_total("S1"), Some(23.0));
        assert_eq!(tree.sample_total("S3"), Some(49.0));
        assert_eq!(tree.sample_total("missing"), None);
    }

    #[test]
    fn merges_duplicate_rows_and_names_unclassified_after_parent() {
        let tree = ProfileTree::read(SMALL).unwrap();
        let rows: Vec<_> = tree
            .rows()
            .map(|(l, c)| (l.join("|"), c.to_vec()))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("Firmicutes|Bacillus".to_string(), vec![11.0, 22.0, 33.0]),
                (
                    "Firmicutes|Unclassified Firmicutes".to_string(),
                    vec![7.0, 8.0, 9.0]
                ),
                (
                    "Proteobacteria|Escherichia".to_string(),
                    vec![4.0, 5.0, 6.0]
                ),
                ("Unclassified|Unclassified".to_string(), vec![1.0, 1.0, 1.0]),
            ]
        );
    }

    #[test]
    fn accepts_old_mac_and_windows_line_endings() {
        let unix = ProfileTree::read(SMALL).unwrap();
        for ending in ["\r", "\r\n"] {
            let tree = ProfileTree::read(&SMALL.replace('\n', ending)).unwrap();
            assert_eq!(tree.num_leaves(), unix.num_leaves());
            assert_eq!(tree.sample_total("S2"), unix.sample_total("S2"));
        }
    }

    fn error(text: &str) -> String {
        ProfileTree::read(text).unwrap_err().0
    }

    #[test]
    fn reports_structural_problems() {
        assert_eq!(
            error("A\tS1\nx\t1\n"),
            "Profile file must contain at least two samples."
        );
        assert_eq!(
            error("S1\tS2\n1\t2\n"),
            "Profile file must contain a column indicating feature names."
        );
        assert!(error("A\tS1\tS2\n").contains("header row"));
        assert!(error("A\tS1\tS1\nx\t1\t2\n").contains("more than one sample named 'S1'"));
    }

    /// Files that are not profiles at all (an image, a readme) say so, and
    /// what a profile is, rather than that they lack samples.
    #[test]
    fn files_that_are_not_profiles_say_so() {
        // A PNG's first bytes, decoded as text.
        let png = crate::text::decode(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x01\0").into_owned();
        assert_eq!(error(&png), NOT_TEXT);
        let garbage: String = std::iter::repeat_n("\u{fffd}ab", 20).collect();
        assert_eq!(error(&garbage), NOT_TEXT);
        // A few bytes of another encoding are still text.
        let latin = "Genus\tS1\tS2\nBact\u{fffd}ria\t1\t2\nOther\t3\t4\n";
        assert!(ProfileTree::read(latin).is_ok());

        let readme = "STAMP example data\n\nThese files come from a study of...\n";
        let message = error(readme);
        assert!(
            message.starts_with("This is not a profile STAMP can read."),
            "{message}"
        );
        assert!(message.contains("tab-separated table") && message.contains("MetaPhlAn"));
        // A header with tabs, but no numbers beneath it.
        assert_eq!(error("Name\tColor\nx\tred\n"), not_a_profile());
        assert_eq!(error("just one line\n"), not_a_profile());
        // A real table of one sample is told that it needs two.
        assert_eq!(
            error("A\tS1\nx\t1\n"),
            "Profile file must contain at least two samples."
        );
    }

    #[test]
    fn reports_unparsable_rows_by_line_number() {
        assert_eq!(
            error("A\tS1\tS2\nx\t1\t2\ny\t1\tz\n"),
            "Failed to correctly parse line: 3"
        );
        assert_eq!(
            error("A\tS1\tS2\nx\t1\t2\ny\t1\n"),
            "Failed to correctly parse line: 3"
        );
        assert_eq!(
            error("A\tS1\tS2\nx\t1\t2\n\ny\t1\t2\t3\n"),
            "Failed to correctly parse line: 4"
        );
    }

    #[test]
    fn rejects_counts_that_are_not_finite_and_non_negative() {
        for (bad, line) in [("nan", 2), ("inf", 3), ("-inf", 2), ("-1", 3), ("NaN", 2)] {
            let text = if line == 2 {
                format!("A\tS1\tS2\nx\t1\t{bad}\ny\t1\t2\n")
            } else {
                format!("A\tS1\tS2\nx\t1\t2\ny\t1\t{bad}\n")
            };
            assert_eq!(
                error(&text),
                format!(
                    "Line {line}: the count '{bad}' for sample 'S2' is not a finite, \
                     non-negative number."
                )
            );
        }
        // Zero, negative zero and fractions are fine.
        let tree = ProfileTree::read("A\tS1\tS2\nx\t0\t-0\ny\t0.5\t2e3\n").unwrap();
        assert_eq!(tree.sample_total("S2"), Some(2000.0));
    }

    /// Levels are looked up by heading: a repeated heading, or one named
    /// "Entire sample", would resolve to the wrong level.
    #[test]
    fn rejects_headings_that_name_another_level() {
        assert_eq!(
            error("Level\tLevel\tS1\tS2\np\tc\t1\t2\n"),
            "Profile file contains more than one hierarchical level named 'Level'."
        );
        assert_eq!(
            error("Entire sample\tB\tS1\tS2\np\tc\t1\t2\n"),
            "A hierarchical level of the profile file is named 'Entire sample', which is \
             STAMP's name for the whole sample. Please rename it."
        );
        // A sample may share a level's name.
        ProfileTree::read("A\tB\tA\tS2\np\tc\t1\t2\n").unwrap();
    }

    #[test]
    fn rejects_non_strict_hierarchies() {
        assert_eq!(
            error("A\tB\tS1\tS2\np1\tc\t1\t2\np2\tc\t1\t2\n"),
            "Line 3: Data does not form a strict hierarchy. Child c has multiple parents (e.g., p1, p2)."
        );
        assert_eq!(
            error("A\tB\tS1\tS2\nunclassified\tc\t1\t2\n"),
            "Line 2: Child c has an unclassified parent."
        );
    }

    #[test]
    fn recognises_unclassified_markers() {
        assert!(is_unclassified("Unclassified"));
        assert!(is_unclassified("g__unclassified"));
        assert!(!is_unclassified("Unclassified Firmicutes"));
        assert!(!is_unclassified("gg__unclassified"));
    }
}
