//! mothur taxonomy, groups and (optional) names files.

use std::collections::{BTreeSet, HashMap};

use super::{fill_gaps, qualify_reused_names, Rows};
use crate::error::{Result, StampError};
use crate::text;

/// True if the text looks like a mothur taxonomy file: non-empty lines of
/// exactly two tab-separated columns where the second is a `;`-separated
/// lineage rather than a number. Checked over the first 20 non-empty lines.
pub fn looks_like_mothur_taxonomy(text: &str) -> bool {
    let mut checked = 0;
    for line in text::lines(text) {
        if text::strip(line).is_empty() {
            continue;
        }
        let mut cells = line.split('\t');
        let (Some(seq), Some(lineage), None) = (cells.next(), cells.next(), cells.next()) else {
            return false;
        };
        let seq = text::strip(seq);
        let lineage = text::strip(lineage);
        if seq.is_empty()
            || lineage.is_empty()
            || text::parse_float(lineage).is_some()
            || !lineage.contains(';')
        {
            return false;
        }
        if !lineage.split(';').any(|part| !text::strip(part).is_empty()) {
            return false;
        }
        checked += 1;
        if checked >= 20 {
            break;
        }
    }
    checked > 0
}

fn two_columns<'a>(line: &'a str, file: &str, number: usize) -> Result<(&'a str, &'a str)> {
    let mut cells = line.split('\t');
    match (cells.next(), cells.next()) {
        (Some(a), Some(b)) => Ok((text::strip(a), text::strip(b))),
        _ => Err(StampError::new(format!(
            "Line {number} of the {file} file does not have two tab-separated columns."
        ))),
    }
}

/// Build a STAMP profile from mothur output.
///
/// * `taxonomy`: sequence id and its `;`-separated classification;
/// * `groups`: sequence id and the sample it came from;
/// * `names`: optionally, a representative sequence id and the comma-separated
///   ids of all the sequences it stands for.
pub fn to_spf(taxonomy: &str, groups: &str, names: Option<&str>) -> Result<String> {
    let mut sample_of: HashMap<&str, &str> = HashMap::new();
    let mut samples: BTreeSet<&str> = BTreeSet::new();
    for (i, line) in text::lines(groups).into_iter().enumerate() {
        if text::strip(line).is_empty() {
            continue;
        }
        let (sequence, sample) = two_columns(line, "groups", i + 1)?;
        sample_of.insert(sequence, sample);
        samples.insert(sample);
    }
    let samples: Vec<&str> = samples.into_iter().collect();

    let mut represented: Option<HashMap<&str, Vec<&str>>> = None;
    if let Some(names) = names {
        let mut map = HashMap::new();
        for (i, line) in text::lines(names).into_iter().enumerate() {
            if text::strip(line).is_empty() {
                continue;
            }
            let (sequence, members) = two_columns(line, "names", i + 1)?;
            map.insert(sequence, members.split(',').map(text::strip).collect());
        }
        represented = Some(map);
    }

    let mut deepest_rank = 0;
    let mut profile: Rows<(Vec<String>, Vec<u64>)> = Rows::new();
    for (i, line) in text::lines(taxonomy).into_iter().enumerate() {
        if text::strip(line).is_empty() {
            continue;
        }
        let (sequence, lineage) = two_columns(line, "taxonomy", i + 1)?;

        let mut levels: Vec<String> = Vec::new();
        for taxon in lineage.split(';') {
            if text::strip(taxon).is_empty() {
                continue;
            }
            // Remove a trailing confidence score such as "(100)".
            let taxon = match (taxon.ends_with(')'), taxon.rfind('(')) {
                (true, Some(open)) => &taxon[..open],
                _ => taxon,
            };
            levels.push(taxon.to_string());
        }
        deepest_rank = deepest_rank.max(levels.len());
        // A rank left unclassified (or empty, `o__` in Greengenes'
        // taxonomy) above a named one is named after its parent,
        // `Gammaproteobacteria (no level 4)`: a profile cannot have a named
        // level under an unclassified one, nor `o__` under several parents.
        // Such ranks at the end are padded with `unclassified` below.
        let classification = fill_gaps(&levels);

        let members: Vec<&str> = match &represented {
            Some(map) => map
                .get(sequence)
                .ok_or_else(|| {
                    StampError::new(format!("Sequence '{sequence}' is not in the names file."))
                })?
                .clone(),
            None => vec![sequence],
        };

        let key = classification.join("$");
        let entry = profile.entry(&key, || (classification, vec![0; samples.len()]));
        for member in members {
            let sample = sample_of.get(member).ok_or_else(|| {
                StampError::new(format!("Sequence '{member}' is not in the groups file."))
            })?;
            let column = samples.binary_search(sample).expect("sample was collected");
            entry.1[column] += 1;
        }
    }

    if deepest_rank == 0 {
        return Err(StampError::new(
            "The taxonomy file does not contain any classifications.",
        ));
    }

    // SILVA, which mothur is often run with, reuses names under several
    // parents ("uncultured" in many families); such a name takes its
    // parent's, as `uncultured (Lachnospiraceae)`, so the profile loads.
    let mut classifications: Vec<Vec<String>> = profile
        .iter()
        .map(|(_, (classification, _))| classification.clone())
        .collect();
    qualify_reused_names(&mut classifications, deepest_rank);

    let mut out = String::new();
    let headings: Vec<String> = (1..=deepest_rank).map(|r| format!("Level {r}")).collect();
    out.push_str(&headings.join("\t"));
    for sample in &samples {
        out.push('\t');
        out.push_str(sample);
    }
    out.push('\n');
    for (classification, (_, (_, counts))) in classifications.iter().zip(profile.iter()) {
        let mut cells: Vec<String> = classification
            .iter()
            .map(|name| text::spf_name(name).into_owned())
            .collect();
        cells.resize(deepest_rank, "unclassified".to_string());
        cells.extend(counts.iter().map(u64::to_string));
        out.push_str(&cells.join("\t"));
        out.push('\n');
    }
    text::check_spf_levels(&out, deepest_rank)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAXONOMY: &str = "seq1\tBacteria(100);Firmicutes(98);Bacilli(90);\n\
        seq2\tBacteria(100);Firmicutes(95);\n\
        seq3\tBacteria(100);Firmicutes(98);Bacilli(91);\n";
    const GROUPS: &str = "seq1\tgut\nseq2\tsoil\nseq3\tsoil\nseq4\tgut\nseq5\tsoil\n";

    #[test]
    fn counts_sequences_per_sample() {
        assert_eq!(
            to_spf(TAXONOMY, GROUPS, None).unwrap(),
            "Level 1\tLevel 2\tLevel 3\tgut\tsoil\n\
             Bacteria\tFirmicutes\tBacilli\t1\t1\n\
             Bacteria\tFirmicutes\tunclassified\t0\t1\n"
        );
    }

    #[test]
    fn names_file_expands_representative_sequences() {
        let names = "seq1\tseq1,seq4\nseq2\tseq2\nseq3\tseq3, seq5\n";
        assert_eq!(
            to_spf(TAXONOMY, GROUPS, Some(names)).unwrap(),
            "Level 1\tLevel 2\tLevel 3\tgut\tsoil\n\
             Bacteria\tFirmicutes\tBacilli\t2\t2\n\
             Bacteria\tFirmicutes\tunclassified\t0\t1\n"
        );
    }

    /// A rank left unclassified, or empty as in Greengenes' taxonomy
    /// (`o__`), above a named rank is named after its parent; at the end of
    /// a lineage it is padded with `unclassified`, and rows that are then
    /// the same are merged. Before, the profile could not be loaded ("Child
    /// Enterobacteriaceae has an unclassified parent", "Child o__ has
    /// multiple parents").
    #[test]
    fn gaps_above_a_named_rank_are_named_after_their_parent() {
        let taxonomy = "s1\tBacteria(100);Proteobacteria(100);Gammaproteobacteria(100);\
                        unclassified;Enterobacteriaceae(90);\n\
                        s2\tk__Bacteria;p__Proteobacteria;c__Alphaproteobacteria;o__;f__Rhodobacteraceae;\n\
                        s3\tk__Bacteria;p__Proteobacteria;c__Betaproteobacteria;o__;f__;\n\
                        s4\tk__Bacteria;p__Proteobacteria;c__Betaproteobacteria;unclassified;unclassified;\n";
        let groups = "s1\tgut\ns2\tgut\ns3\tsoil\ns4\tsoil\n";
        let spf = to_spf(taxonomy, groups, None).unwrap();
        assert_eq!(
            spf,
            "Level 1\tLevel 2\tLevel 3\tLevel 4\tLevel 5\tgut\tsoil\n\
             Bacteria\tProteobacteria\tGammaproteobacteria\t\
             Gammaproteobacteria (no level 4)\tEnterobacteriaceae\t1\t0\n\
             k__Bacteria\tp__Proteobacteria\tc__Alphaproteobacteria\t\
             c__Alphaproteobacteria (no order)\tf__Rhodobacteraceae\t1\t0\n\
             k__Bacteria\tp__Proteobacteria\tc__Betaproteobacteria\tunclassified\tunclassified\t0\t2\n"
        );
        crate::ProfileTree::read(&spf).unwrap();
    }

    /// SILVA reuses names under several parents ("uncultured" in many
    /// families), which a profile cannot hold (issue #24): such a name takes
    /// its parent's. "unclassified" stays as it is, and the profile loads.
    #[test]
    fn names_with_several_parents_take_their_parents_name() {
        let taxonomy = "s1\tBacteria(100);Firmicutes(100);Clostridia(100);\
                        Lachnospiraceae(100);uncultured(99);\n\
            s2\tBacteria(100);Bacteroidetes(100);Bacteroidia(100);\
                Prevotellaceae(100);uncultured(97);\n\
            s3\tBacteria(100);Firmicutes(100);Clostridia(100);\
                Lachnospiraceae(100);Blautia(100);\n\
            s4\tBacteria(100);Firmicutes(100);unclassified;unclassified;unclassified;\n\
            s5\tBacteria(100);Bacteroidetes(100);unclassified;unclassified;unclassified;\n";
        let groups = "s1\tA\ns2\tA\ns3\tB\ns4\tB\ns5\tA\n";
        let spf = to_spf(taxonomy, groups, None).unwrap();
        assert_eq!(
            spf,
            "Level 1\tLevel 2\tLevel 3\tLevel 4\tLevel 5\tA\tB\n\
             Bacteria\tFirmicutes\tClostridia\tLachnospiraceae\tuncultured (Lachnospiraceae)\t1\t0\n\
             Bacteria\tBacteroidetes\tBacteroidia\tPrevotellaceae\tuncultured (Prevotellaceae)\t1\t0\n\
             Bacteria\tFirmicutes\tClostridia\tLachnospiraceae\tBlautia\t0\t1\n\
             Bacteria\tFirmicutes\tunclassified\tunclassified\tunclassified\t0\t1\n\
             Bacteria\tBacteroidetes\tunclassified\tunclassified\tunclassified\t1\t0\n"
        );
        let tree = crate::ProfileTree::read(&spf).unwrap();
        assert_eq!(tree.sample_names(), ["A", "B"]);
    }

    /// A name reused below a renamed one is told apart by the renamed parent.
    #[test]
    fn renaming_carries_down_the_ranks() {
        let taxonomy = "s1\tBacteria;Firmicutes;uncultured;uncultured;\n\
                        s2\tBacteria;Chloroflexi;uncultured;uncultured;\n";
        let spf = to_spf(taxonomy, "s1\tA\ns2\tB\n", None).unwrap();
        assert_eq!(
            spf,
            "Level 1\tLevel 2\tLevel 3\tLevel 4\tA\tB\n\
             Bacteria\tFirmicutes\tuncultured (Firmicutes)\tuncultured (uncultured (Firmicutes))\t1\t0\n\
             Bacteria\tChloroflexi\tuncultured (Chloroflexi)\tuncultured (uncultured (Chloroflexi))\t0\t1\n"
        );
        crate::ProfileTree::read(&spf).unwrap();
    }

    #[test]
    fn reports_missing_sequences() {
        let err = to_spf("seq9\tBacteria;\n", GROUPS, None).unwrap_err();
        assert_eq!(err.0, "Sequence 'seq9' is not in the groups file.");
        let err = to_spf(TAXONOMY, GROUPS, Some("seq1\tseq1\n")).unwrap_err();
        assert_eq!(err.0, "Sequence 'seq2' is not in the names file.");
    }

    #[test]
    fn detects_mothur_taxonomy_by_content() {
        assert!(looks_like_mothur_taxonomy(TAXONOMY));
        assert!(looks_like_mothur_taxonomy(
            "M0000001\tBacteria(100);Firmicutes(98);\n"
        ));
        assert!(!looks_like_mothur_taxonomy(""));
        assert!(!looks_like_mothur_taxonomy(GROUPS));
        assert!(!looks_like_mothur_taxonomy(
            "Level 1\tSample 1\nBacteria\t10\n"
        ));
        assert!(!looks_like_mothur_taxonomy(
            "Level 1\tLevel 2\tS1\nBacteria\tFirmicutes\t10\n"
        ));
    }
}
