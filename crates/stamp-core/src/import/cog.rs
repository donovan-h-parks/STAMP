//! IMG/M function tables (`Func_id`, `Func_name`, then one count column per
//! sample): COG tables get the COG functional categories added as upper
//! levels; tables of other functions are read as one level.

use std::collections::HashMap;

use super::{check_unique, NamedText, Rows};
use crate::error::{Result, StampError};
use crate::text;

/// What to do with a COG that belongs to several functional categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiCodeTreatment {
    /// Keep the combined code (for example `KT`) as a category of its own.
    AsFeature,
    /// Add the COG's counts to each of its categories.
    AssignToEachCode,
}

const COG_CODES: &str = include_str!("../../data/cog_codes.tsv");
const COG_FUNCTIONS: &str = include_str!("../../data/cog_functions.txt");

/// Functional category code -> (class, category name).
fn functions() -> HashMap<&'static str, (&'static str, &'static str)> {
    let mut map = HashMap::new();
    let mut class = "";
    for line in COG_FUNCTIONS.lines() {
        let line = text::strip(line);
        if line.is_empty() {
            continue;
        }
        match line.split_once(':') {
            Some((code, name)) => {
                map.insert(code, (class, name));
            }
            None => class = line,
        }
    }
    map
}

/// COG identifier -> functional category code(s).
fn codes() -> HashMap<&'static str, &'static str> {
    COG_CODES
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .collect()
}

/// Separates the names of a multi-category COG's categories.
const NAME_SEPARATOR: &str = "; ";

/// The class given to a multi-category COG whose categories are in different
/// classes.
pub const MULTIPLE_CLASSES: &str = "Multiple classes";

/// The class and category name of a functional category code. A code of
/// several letters (a COG in several categories) gets the names of its
/// categories joined, and their class if they share one.
fn class_and_name(
    functions: &HashMap<&'static str, (&'static str, &'static str)>,
    code: &str,
) -> (String, String) {
    if let Some(&(class, name)) = functions.get(code) {
        return (class.to_string(), name.to_string());
    }
    let mut classes: Vec<&str> = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    for (start, ch) in code.char_indices() {
        match functions.get(&code[start..start + ch.len_utf8()]) {
            Some(&(class, name)) => {
                if !classes.contains(&class) {
                    classes.push(class);
                }
                names.push(name);
            }
            // A letter outside the 25 categories: keep the code as it is.
            None => return (code.to_string(), code.to_string()),
        }
    }
    let class = match classes.as_slice() {
        [one] => one.to_string(),
        _ => MULTIPLE_CLASSES.to_string(),
    };
    (class, names.join(NAME_SEPARATOR))
}

/// Turn an IMG/M COG profile (COG id, COG annotation, one count column per
/// sample) into a STAMP profile with the COG classes and categories as the
/// upper hierarchical levels.
///
/// Each COG is one feature named by its identifier and annotation
/// (`COG0061: Predicted sugar kinase`), since many COGs share an annotation
/// and an annotation can belong to several categories. With
/// [`MultiCodeTreatment::AssignToEachCode`] a COG in several categories is
/// written once per category, the second and later copies with STAMP's
/// ` - #1`, ` - #2` suffix: the COG is then counted once among all COGs of a
/// sample and once in each of its categories.
pub fn append_categories(text: &str, treatment: MultiCodeTreatment) -> Result<String> {
    let functions = functions();
    let codes = codes();
    let table = read_table(text, "IMG/M profile")?;

    let mut out = String::from("COG classes\tCOG category names\tCOG category codes\tCOGs");
    for sample in &table.samples {
        out.push('\t');
        out.push_str(sample);
    }
    out.push('\n');

    for cells in &table.rows {
        let (cog_id, annotation, counts) = (cells[0], cells[1], cells[2..].join("\t"));
        let code = *codes
            .get(cog_id)
            .ok_or_else(|| StampError::new(format!("Unknown COG identifier '{cog_id}'.")))?;
        let feature = leaf_name(cog_id, annotation);

        let mut write = |category_code: &str, copy: usize| {
            let (class, name) = class_and_name(&functions, category_code);
            let leaf = match copy {
                0 => feature.clone(),
                n => format!("{feature} - #{n}"),
            };
            out.push_str(&[&class, &name, category_code, &leaf, &counts].join("\t"));
            out.push('\n');
        };
        match treatment {
            MultiCodeTreatment::AsFeature => write(code, 0),
            MultiCodeTreatment::AssignToEachCode => {
                for (copy, (start, ch)) in code.char_indices().enumerate() {
                    write(&code[start..start + ch.len_utf8()], copy);
                }
            }
        }
    }
    Ok(out)
}

/// The feature name of a function: its identifier and, if it has one, its
/// name. An identifier alone that reads as a number gets the prefix `ID`
/// ([`text::spf_name`]), or the profile would take it for a count.
fn leaf_name(id: &str, name: &str) -> String {
    let name = text::strip(name);
    if name.is_empty() {
        text::spf_name(id).into_owned()
    } else {
        format!("{id}: {name}")
    }
}

/// An IMG/M function table: the sample names of its header, and its rows,
/// each an id, a name and one count per sample.
struct Table<'a> {
    samples: Vec<&'a str>,
    rows: Vec<Vec<&'a str>>,
}

/// Whether a line holds nothing but white space.
fn is_blank(line: &str) -> bool {
    text::strip(line).is_empty()
}

/// Read an IMG/M function table (`what` names it in messages). The header
/// is the first line that is not blank. Empty cells at the end of the
/// header, and of a row after its counts, are left out, so a table whose
/// lines all end in a tab reads as if they did not; any other row must
/// have an id, a name and one count for each sample.
fn read_table<'a>(text: &'a str, what: &str) -> Result<Table<'a>> {
    let lines = text::lines(text);
    let Some(header_at) = lines.iter().position(|l| !is_blank(l)) else {
        return Err(StampError::new(format!("The {what} is empty.")));
    };
    let mut header = text::cells(lines[header_at]);
    while header.last().is_some_and(|c| c.is_empty()) {
        header.pop();
    }
    if header.len() < 3 {
        return Err(StampError::new(format!(
            "The header of the {what} names no samples: it should have an id column, a \
             name column and one column of counts for each sample."
        )));
    }
    let samples = header.split_off(2);
    let mut rows = Vec::new();
    for (i, line) in lines.iter().enumerate().skip(header_at + 1) {
        if is_blank(line) {
            continue;
        }
        let mut cells = text::cells(line);
        while cells.len() > samples.len() + 2 && cells.last().is_some_and(|c| c.is_empty()) {
            cells.pop();
        }
        if cells.len() < 3 {
            return Err(StampError::new(format!(
                "Line {} of the {what} does not have an id, a name and counts.",
                i + 1
            )));
        }
        let counts = cells.len() - 2;
        if counts != samples.len() {
            let plural = |n: usize, word: &str| {
                if n == 1 {
                    format!("{n} {word}")
                } else {
                    format!("{n} {word}s")
                }
            };
            return Err(StampError::new(format!(
                "Line {} of the {what} has {}, but its header names {}.",
                i + 1,
                plural(counts, "count"),
                plural(samples.len(), "sample"),
            )));
        }
        rows.push(cells);
    }
    Ok(Table { samples, rows })
}

/// Whether `text` is an IMG/M function table: a header starting with the
/// columns `Func_id` and `Func_name`, then one count column per sample.
pub fn is_img_function_table(text: &str) -> bool {
    let Some(header) = text::lines(text).into_iter().find(|l| !is_blank(l)) else {
        return false;
    };
    let mut cells = text::strip(header).split('\t');
    cells.next().map(text::strip) == Some("Func_id")
        && cells.next().map(text::strip) == Some("Func_name")
        && cells.next().is_some()
}

/// Turn an IMG/M function table into a STAMP profile. A table of COGs gets the
/// COG classes and categories as upper levels (a COG in several categories
/// keeps them together, as with [`MultiCodeTreatment::AsFeature`]); any other
/// table (Pfam, KO, EC, TIGRFAM and so on) has one level of features named
/// `id: name`.
pub fn img_function_table_to_spf(text: &str) -> Result<String> {
    let table = read_table(text, "IMG/M function table")?;
    let all_cogs =
        !table.rows.is_empty() && table.rows.iter().all(|cells| cells[0].starts_with("COG"));
    if all_cogs {
        return append_categories(text, MultiCodeTreatment::AsFeature);
    }

    let mut out = String::from("Functions");
    for sample in &table.samples {
        out.push('\t');
        out.push_str(sample);
    }
    out.push('\n');
    for cells in &table.rows {
        out.push_str(&leaf_name(cells[0], cells[1]));
        for count in &cells[2..] {
            out.push('\t');
            out.push_str(count);
        }
        out.push('\n');
    }
    Ok(out)
}

/// Combine IMG/M function tables, one or several (each holding one or more
/// samples), into the text of a STAMP profile. The tables must all be of COGs
/// or all of other functions.
pub fn img_function_tables_to_spf(files: &[NamedText<'_>]) -> Result<String> {
    let mut levels: Option<Vec<String>> = None;
    let mut samples: Vec<Vec<String>> = Vec::new();
    let mut rows: Rows<Vec<(usize, String)>> = Rows::new();
    let mut offset = 0;
    for file in files {
        let spf = img_function_table_to_spf(file.text)
            .map_err(|e| StampError::new(format!("{}: {}", file.name, e.message())))?;
        let mut lines = spf.lines();
        let header: Vec<&str> = lines.next().unwrap_or_default().split('\t').collect();
        let depth = if header.first() == Some(&"COG classes") {
            4
        } else {
            1
        };
        let these: Vec<String> = header[depth..].iter().map(|s| s.to_string()).collect();
        let names: Vec<String> = header[..depth].iter().map(|s| s.to_string()).collect();
        match &levels {
            Some(first) if *first != names => {
                return Err(StampError::new(
                    "The files mix COG tables with tables of other functions; load one kind \
                     at a time.",
                ))
            }
            _ => levels = Some(names),
        }
        for line in lines {
            let cells: Vec<&str> = line.split('\t').collect();
            let row = rows.entry(&cells[..depth].join("\t"), Vec::new);
            for (i, count) in cells[depth..].iter().enumerate() {
                row.push((offset + i, count.to_string()));
            }
        }
        offset += these.len();
        samples.push(these);
    }
    check_unique(samples.iter().map(Vec::as_slice))?;
    let Some(levels) = levels else {
        return Err(StampError::new("No IMG/M function tables were given."));
    };

    let mut out = levels.join("\t");
    for sample in samples.iter().flatten() {
        out.push('\t');
        out.push_str(sample);
    }
    out.push('\n');
    for (key, values) in rows.iter() {
        // A function listed twice in a file has its counts added up, as a
        // STAMP profile's repeated rows are.
        let mut counts: Vec<Option<std::borrow::Cow<'_, str>>> = vec![None; offset];
        for (i, count) in values {
            let slot = counts.get_mut(*i).ok_or_else(|| {
                StampError::new(format!(
                    "The row '{key}' has more counts than the files have samples."
                ))
            })?;
            *slot = Some(match slot.take() {
                None => count.as_str().into(),
                Some(earlier) => {
                    let number = |text: &str| {
                        text::parse_float(text).ok_or_else(|| {
                            StampError::new(format!(
                                "The row '{key}' is listed more than once, and its counts \
                                 cannot be added up: '{text}' is not a number."
                            ))
                        })
                    };
                    text::format_float(number(&earlier)? + number(count)?).into()
                }
            });
        }
        let counts = counts.into_iter().map(|c| c.unwrap_or("0".into()));
        out.push_str(key);
        for count in counts {
            out.push('\t');
            out.push_str(&count);
        }
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_tables_are_complete() {
        assert_eq!(codes().len(), 4873);
        assert_eq!(codes()["COG0001"], "H");
        let functions = functions();
        assert_eq!(functions.len(), 25);
        assert_eq!(
            functions["J"],
            (
                "Information storage and processing",
                "Translation, ribosomal structure and biogenesis"
            )
        );
    }

    #[test]
    fn unknown_cogs_are_reported() {
        let err = append_categories(
            "id\tname\tS1\tS2\nCOG9999\tx\t1\t2\n",
            MultiCodeTreatment::AsFeature,
        );
        assert_eq!(err.unwrap_err().0, "Unknown COG identifier 'COG9999'.");
    }

    #[test]
    fn multi_category_cogs_get_joined_names() {
        let functions = functions();
        assert_eq!(
            class_and_name(&functions, "KT"),
            (
                MULTIPLE_CLASSES.to_string(),
                "Transcription; Signal transduction mechanisms".to_string()
            )
        );
        assert_eq!(
            class_and_name(&functions, "EH"),
            (
                "Metabolism".to_string(),
                "Amino acid transport and metabolism; Coenzyme transport and metabolism"
                    .to_string()
            )
        );
        // Codes in another order are another category.
        assert_ne!(
            class_and_name(&functions, "TK").1,
            class_and_name(&functions, "KT").1
        );
    }

    #[test]
    fn img_function_tables_are_recognised() {
        assert!(is_img_function_table(
            "Func_id\tFunc_name\tS1\nCOG0001\tx\t1\n"
        ));
        assert!(!is_img_function_table("Func_id\tFunc_name\n"));
        assert!(!is_img_function_table("id\tname\tS1\n"));
    }

    #[test]
    fn other_img_function_tables_have_one_level() {
        let spf = img_function_table_to_spf(
            "Func_id\tFunc_name\tS1\tS2\npfam00001\t7tm_1\t3\t4\nKO:K00001\t\t1\t0\n",
        )
        .unwrap();
        assert_eq!(
            spf,
            "Functions\tS1\tS2\npfam00001: 7tm_1\t3\t4\nKO:K00001\t1\t0\n"
        );
    }

    #[test]
    fn img_function_tables_are_combined() {
        let a = "Func_id\tFunc_name\tS1\nCOG0001\tx\t5\nCOG0002\ty\t1\n";
        let b = "Func_id\tFunc_name\tS2\nCOG0002\ty\t2\nCOG0059\tz\t3\n";
        let named = |name, text| NamedText { name, text };
        let spf = img_function_tables_to_spf(&[named("a", a), named("b", b)]).unwrap();
        let eh = "Amino acid transport and metabolism; Coenzyme transport and metabolism";
        assert_eq!(
            spf,
            format!(
                "COG classes\tCOG category names\tCOG category codes\tCOGs\tS1\tS2\n\
                 Metabolism\tCoenzyme transport and metabolism\tH\tCOG0001: x\t5\t0\n\
                 Metabolism\tAmino acid transport and metabolism\tE\tCOG0002: y\t1\t2\n\
                 Metabolism\t{eh}\tEH\tCOG0059: z\t0\t3\n"
            )
        );
        let other = "Func_id\tFunc_name\tS3\npfam00001\tx\t1\n";
        let mixed = img_function_tables_to_spf(&[named("a", a), named("c", other)]);
        assert!(mixed.unwrap_err().0.contains("mix COG tables"));
        let twice = img_function_tables_to_spf(&[named("a", a), named("a2", a)]);
        assert!(twice.unwrap_err().0.contains("'S1'"));
    }

    fn named<'a>(name: &'a str, text: &'a str) -> NamedText<'a> {
        NamedText { name, text }
    }

    #[test]
    fn a_blank_line_before_the_header_is_passed_over() {
        // The header was taken from the first line, blank here, which gave
        // no samples, and adding the tables up panicked.
        for text in [
            "\nFunc_id\tFunc_name\tS1\tS2\nCOG0001\tx\t5\t7\n",
            "  \t\r\nFunc_id\tFunc_name\tS1\tS2\npfam00001\tx\t5\t7\n",
        ] {
            assert!(is_img_function_table(text));
            let spf = img_function_tables_to_spf(&[named("a", text)]).unwrap();
            assert!(spf.lines().next().unwrap().ends_with("\tS1\tS2"), "{spf}");
            assert!(spf.lines().nth(1).unwrap().ends_with("\t5\t7"), "{spf}");
        }
    }

    #[test]
    fn lines_ending_in_a_tab_load() {
        let cogs = "Func_id\tFunc_name\tS1\tS2\t\nCOG0001\tx\t5\t7\t\nCOG0002\ty\t1\t2\t\n";
        let others = "Func_id\tFunc_name\tS1\tS2\t\npfam00001\tx\t5\t7\t\n";
        for text in [cogs, others] {
            let expected = img_function_table_to_spf(&text.replace("\t\n", "\n")).unwrap();
            assert_eq!(img_function_table_to_spf(text).unwrap(), expected);
            assert_eq!(
                img_function_tables_to_spf(&[named("a", text)]).unwrap(),
                expected
            );
        }
        // A header ending in a tab, rows that do not.
        let header_only = "Func_id\tFunc_name\tS1\tS2\t\npfam00001\tx\t5\t7\n";
        assert!(img_function_table_to_spf(header_only).is_ok());
        let with_categories = append_categories(cogs, MultiCodeTreatment::AsFeature).unwrap();
        assert!(with_categories.ends_with("\tS1\tS2\nMetabolism\tCoenzyme transport and metabolism\tH\tCOG0001: x\t5\t7\nMetabolism\tAmino acid transport and metabolism\tE\tCOG0002: y\t1\t2\n"), "{with_categories}");
    }

    #[test]
    fn a_count_without_a_sample_is_an_error() {
        // The header's trailing empty column was dropped but the row's
        // value kept: adding the tables up indexed past the samples.
        for text in [
            "Func_id\tFunc_name\tS1\t\nCOG0001\tx\t5\t7\n",
            "Func_id\tFunc_name\tS1\npfam00001\tx\t5\t7\n",
            "Func_id\tFunc_name\tS1\n\npfam00001\tx\t5\t\npfam00002\tx\t5\t7\t\t\n",
        ] {
            let err = img_function_table_to_spf(text).unwrap_err().0;
            assert!(
                err.contains("has 2 counts, but its header names 1 sample"),
                "{err}"
            );
            let err = img_function_tables_to_spf(&[named("a", text)])
                .unwrap_err()
                .0;
            assert!(err.starts_with("a: Line "), "{err}");
        }
        let err = img_function_table_to_spf("Func_id\tFunc_name\tS1\n\npfam1\tx\t5\t7\n")
            .unwrap_err()
            .0;
        assert!(err.starts_with("Line 3 of"), "{err}");
        // Too few counts as well: they were taken as zeros.
        let err = img_function_table_to_spf("Func_id\tFunc_name\tS1\tS2\npfam1\tx\t5\n")
            .unwrap_err()
            .0;
        assert!(err.contains("Line 2") && err.contains("1 count,"), "{err}");
        // A header with no samples.
        let err = append_categories("Func_id\tFunc_name\t\n", MultiCodeTreatment::AsFeature)
            .unwrap_err()
            .0;
        assert!(err.contains("names no samples"), "{err}");
        assert!(append_categories("\n \n", MultiCodeTreatment::AsFeature)
            .unwrap_err()
            .0
            .contains("empty"));
    }

    #[test]
    fn a_function_listed_twice_has_its_counts_added_up() {
        // The second row's counts replaced the first's.
        let a = "Func_id\tFunc_name\tS1\tS2\npfam00001\tx\t5\t1\npfam00002\ty\t2\t2\n\
                 pfam00001\tx\t3\t0.5\n";
        let b = "Func_id\tFunc_name\tS3\npfam00001\tx\t4\n";
        let spf = img_function_tables_to_spf(&[named("a", a), named("b", b)]).unwrap();
        assert_eq!(
            spf,
            "Functions\tS1\tS2\tS3\npfam00001: x\t8.0\t1.5\t4\npfam00002: y\t2\t2\t0\n"
        );
        let cogs = "Func_id\tFunc_name\tS1\nCOG0001\tx\t5\nCOG0001\tx\t2\n";
        let spf = img_function_tables_to_spf(&[named("a", cogs)]).unwrap();
        assert!(spf.ends_with("\tCOG0001: x\t7.0\n"), "{spf}");
        let error = img_function_tables_to_spf(&[named(
            "a",
            "Func_id\tFunc_name\tS1\npfam1\tx\t5\npfam1\tx\tmany\n",
        )])
        .unwrap_err();
        assert_eq!(
            error.0,
            "The row 'pfam1: x' is listed more than once, and its counts cannot be added \
             up: 'many' is not a number."
        );
    }

    #[test]
    fn a_numeric_id_without_a_name_is_not_taken_for_a_count() {
        // The row `12345\t5\t1` read back with no hierarchy level, and the
        // profile was refused for having no column of feature names.
        let text = "Func_id\tFunc_name\tS1\tS2\n12345\t\t5\t1\npfam00001\tx\t3\t4\n";
        let spf = img_function_tables_to_spf(&[named("a", text)]).unwrap();
        assert_eq!(
            spf,
            "Functions\tS1\tS2\nID12345\t5\t1\npfam00001: x\t3\t4\n"
        );
        let tree = crate::ProfileTree::read(&spf).unwrap();
        assert_eq!(tree.sample_names(), ["S1", "S2"]);
        // An id with a name is not a number either way.
        let named_id = "Func_id\tFunc_name\tS1\tS2\n12345\tx\t5\t1\n";
        assert!(img_function_table_to_spf(named_id)
            .unwrap()
            .contains("\n12345: x\t5\t1\n"));
    }

    #[test]
    fn an_extra_column_does_not_move_into_the_next_file() {
        // The 9 of file a was put under file b's sample S2.
        let a = "Func_id\tFunc_name\tS1\nCOG0001\tx\t5\t9\n";
        let b = "Func_id\tFunc_name\tS2\nCOG0001\tx\t3\n";
        let err = img_function_tables_to_spf(&[named("a", a), named("b", b)])
            .unwrap_err()
            .0;
        assert!(err.starts_with("a: Line 2 of the IMG/M"), "{err}");
    }
}
