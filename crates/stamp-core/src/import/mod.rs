//! Converters from other tools' output to STAMP profile files (`.spf`).
//!
//! Every converter takes file contents and returns the text of a STAMP
//! profile, which can be saved or passed straight to
//! [`ProfileTree::read`](crate::ProfileTree::read). Rows are written in order
//! of first appearance in the input.

pub mod biom;
pub mod cog;
pub mod humann;
pub mod kraken;
pub mod lineage;
pub mod metaphlan;
pub mod mothur;
pub mod motus;
pub mod picrust2;
pub mod profiler;
pub mod sandpiper;
pub mod singlem;

use crate::text;

/// The profilers whose output STAMP reads, as a list for messages.
pub const PROFILERS: &str =
    "SingleM, Sandpiper, mOTUs, MetaPhlAn, Kraken, Bracken, HUMAnN or PICRUSt2";

/// The contents of an input file together with its file name, for converters
/// that derive sample names from file names.
#[derive(Debug, Clone, Copy)]
pub struct NamedText<'a> {
    pub name: &'a str,
    pub text: &'a str,
}

/// Extensions removed from a file name to make a sample name.
const EXTENSIONS: [&str; 19] = [
    "txt", "tsv", "tab", "csv", "report", "kreport", "kreport2", "k2report", "kraken", "kraken2",
    "bracken", "breport", "motus", "mpa", "profile", "out", "relab", "json", "gz",
];

/// Endings of file names that profilers add to the sample name.
const SUFFIXES: [&str; 13] = [
    "_profile",
    "_metaphlan",
    "_metaphlan4",
    "_motus",
    "_kraken",
    "_kraken2",
    "_report",
    "_kreport",
    "_genefamilies",
    "_pathabundance",
    "_pathcoverage",
    "_bracken",
    ".kraken2",
];

/// The sample name of a file that holds one sample and does not name it:
/// the file name without its directory, its extensions (`.tsv`,
/// `.kreport`, ...) and a profiler's usual suffix (`_profile`,
/// `_bracken_species`, `_genefamilies`, ...). `gut1_bracken_species.kreport`
/// becomes `gut1`.
pub fn sample_name_of(file_name: &str) -> String {
    let base = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    let mut name = base;
    while let Some((stem, extension)) = name.rsplit_once('.') {
        if stem.is_empty() || !EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()) {
            break;
        }
        name = stem;
    }
    // Bracken names its report `<input>_bracken_<level>`.
    if let Some(i) = name.rfind("_bracken_") {
        if !name[i + 9..].contains(['_', '.']) {
            name = &name[..i];
        }
    }
    for suffix in SUFFIXES {
        if let Some(stem) = name.strip_suffix(suffix) {
            if !stem.is_empty() {
                name = stem;
                break;
            }
        }
    }
    if name.is_empty() {
        base.to_string()
    } else {
        name.to_string()
    }
}

/// The complete lines at the start of a file, which may have been cut
/// anywhere: without a last line that may be incomplete.
pub(crate) fn complete_lines(start: &str) -> Vec<&str> {
    let start = start.strip_prefix('\u{feff}').unwrap_or(start);
    let mut lines = text::lines(start);
    if !start.ends_with(['\n', '\r']) && lines.len() > 1 {
        lines.pop();
    }
    lines
}

/// An error if a sample name is used twice, within a file or across files
/// (each slice holding the samples of one file).
pub(crate) fn check_unique<'a>(files: impl Iterator<Item = &'a [String]>) -> crate::Result<()> {
    let mut seen = std::collections::HashSet::new();
    for samples in files {
        for sample in samples {
            if !seen.insert(sample.as_str()) {
                return Err(crate::StampError::new(format!(
                    "Sample '{sample}' is in more than one file, or twice in one file."
                )));
            }
        }
    }
    Ok(())
}

/// Give every name that has more than one parent at its rank the name of its
/// parent, `name (parent)`, rank by rank from the top, so that the lineages
/// form the strict hierarchy a profile needs. Many taxonomies reuse a name
/// under several parents (SILVA's "uncultured" genera, a GTDB genus placed
/// in two families by different releases). `unclassified`, which a profile
/// may have under any parent, is left as it is.
pub(crate) fn qualify_reused_names(lineages: &mut [Vec<String>], ranks: usize) {
    use std::collections::{HashMap, HashSet};
    for rank in 1..ranks {
        let mut parents: HashMap<&str, HashSet<&str>> = HashMap::new();
        for lineage in lineages.iter() {
            if let (Some(parent), Some(name)) = (lineage.get(rank - 1), lineage.get(rank)) {
                if !crate::profile_tree::is_unclassified(name) {
                    parents.entry(name).or_default().insert(parent);
                }
            }
        }
        let reused: HashSet<String> = parents
            .into_iter()
            .filter(|(_, parents)| parents.len() > 1)
            .map(|(name, _)| name.to_string())
            .collect();
        if reused.is_empty() {
            continue;
        }
        for lineage in lineages.iter_mut() {
            if lineage.get(rank).is_some_and(|name| reused.contains(name)) {
                lineage[rank] = format!("{} ({})", lineage[rank], lineage[rank - 1]);
            }
        }
    }
}

/// The prefix of a rank-prefixed name without its `__` (`o` for `o__`
/// and `o__Bacillales`, `D_3` for SILVA's `D_3__`), if it has one.
fn prefix_of(level: &str) -> Option<&str> {
    let (prefix, _) = level.split_once("__")?;
    (!prefix.is_empty()
        && prefix.len() <= 4
        && prefix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_'))
    .then_some(prefix)
}

/// True if a level of a lineage names nothing: empty, a bare rank prefix
/// such as `o__` (Greengenes' empty ranks, as QIIME 1 writes them), or
/// unclassified.
pub(crate) fn is_gap(level: &str) -> bool {
    let level = level.trim();
    level.is_empty()
        || crate::profile_tree::is_unclassified(level)
        || prefix_of(level).is_some_and(|prefix| level.len() == prefix.len() + 2)
}

/// The name of the rank at `index` (from 0) of a lineage whose level there
/// is `level`: the rank its Greengenes-style prefix stands for (`order` for
/// `o__`), or `level <index + 1>`.
fn rank_name(level: &str, index: usize) -> String {
    let rank = match prefix_of(level.trim()) {
        Some("k") => "kingdom",
        Some("d") => "domain",
        Some("p") => "phylum",
        Some("c") => "class",
        Some("o") => "order",
        Some("f") => "family",
        Some("g") => "genus",
        Some("s") => "species",
        _ => return format!("level {}", index + 1),
    };
    rank.to_string()
}

/// A lineage of positional levels (the first the top rank) with its gaps
/// ([`is_gap`]) taken out: gaps after the last named level are dropped,
/// for the caller to pad, and a gap above a named level is named after the
/// named level above it, `<parent> (no <rank>)` (`c__Gammaproteobacteria (no
/// order)`), `Root` standing for the parent of the top rank, so that a
/// profile does not have the same empty name under several parents or a
/// named level under an unclassified one.
pub(crate) fn fill_gaps(levels: &[String]) -> Vec<String> {
    let Some(last) = levels.iter().rposition(|level| !is_gap(level)) else {
        return Vec::new();
    };
    let mut parent = "Root";
    let mut lineage = Vec::with_capacity(last + 1);
    for (index, level) in levels[..=last].iter().enumerate() {
        if is_gap(level) {
            lineage.push(format!("{parent} (no {})", rank_name(level, index)));
        } else {
            parent = level.trim();
            lineage.push(parent.to_string());
        }
    }
    lineage
}

/// Rows of an output profile, keyed and kept in order of first appearance.
pub(crate) struct Rows<V> {
    order: Vec<String>,
    rows: std::collections::HashMap<String, V>,
}

impl<V> Rows<V> {
    pub(crate) fn new() -> Self {
        Rows {
            order: Vec::new(),
            rows: std::collections::HashMap::new(),
        }
    }

    pub(crate) fn entry(&mut self, key: &str, create: impl FnOnce() -> V) -> &mut V {
        if !self.rows.contains_key(key) {
            self.order.push(key.to_string());
            self.rows.insert(key.to_string(), create());
        }
        self.rows.get_mut(key).expect("row was just inserted")
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.order.iter().map(|k| (k.as_str(), &self.rows[k]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_names_of_profiles() {
        assert_eq!(sample_name_of("runs/gut1_bracken_species.kreport"), "gut1");
        assert_eq!(sample_name_of("gut1.kraken2.report.txt"), "gut1");
        assert_eq!(sample_name_of("C:\\x\\S2_profile.txt"), "S2");
        assert_eq!(sample_name_of("S3_genefamilies.tsv"), "S3");
        assert_eq!(sample_name_of("marine0.1.tsv"), "marine0.1");
        assert_eq!(sample_name_of("a.motus.relab"), "a");
        assert_eq!(sample_name_of("S3_genefamilies.tsv.gz"), "S3");
        assert_eq!(sample_name_of("gut1.k2report.gz"), "gut1");
        assert_eq!(sample_name_of(".tsv"), ".tsv");
        assert_eq!(sample_name_of("_profile.txt"), "_profile");
    }

    #[test]
    fn gaps_are_named_after_the_level_above() {
        let lineage = |levels: &[&str]| -> Vec<String> {
            fill_gaps(&levels.iter().map(|s| s.to_string()).collect::<Vec<_>>())
        };
        assert!(is_gap("o__") && is_gap(" ") && is_gap("D_3__") && is_gap("g__unclassified"));
        assert!(!is_gap("o__Bacillales") && !is_gap("Unassigned") && !is_gap("a b__"));
        assert_eq!(
            lineage(&["k__Bacteria", "p__", "c__", "o__X", "f__", "g__"]),
            [
                "k__Bacteria",
                "k__Bacteria (no phylum)",
                "k__Bacteria (no class)",
                "o__X"
            ]
        );
        assert_eq!(
            lineage(&["", "Firmicutes", "unclassified", "D_3__", "Bacillaceae"]),
            [
                "Root (no level 1)",
                "Firmicutes",
                "Firmicutes (no level 3)",
                "Firmicutes (no level 4)",
                "Bacillaceae"
            ]
        );
        assert!(lineage(&["unclassified", "o__"]).is_empty());
    }

    #[test]
    fn incomplete_last_lines_are_dropped() {
        assert_eq!(complete_lines("a\nb\nc"), ["a", "b"]);
        assert_eq!(complete_lines("a\nb\n"), ["a", "b"]);
        assert_eq!(complete_lines("\u{feff}a"), ["a"]);
    }
}
