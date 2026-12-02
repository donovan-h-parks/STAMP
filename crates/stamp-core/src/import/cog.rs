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
    let lines = text::lines(text);
    let header = lines
        .first()
        .ok_or_else(|| StampError::new("The IMG/M profile is empty."))?;

    let mut out = String::from("COG classes\tCOG category names\tCOG category codes\tCOGs");
    for sample in text::strip(header).split('\t').skip(2) {
        out.push('\t');
        out.push_str(sample);
    }
    out.push('\n');

    for (i, line) in lines.iter().enumerate().skip(1) {
        let line = text::strip(line);
        if line.is_empty() {
            continue;
        }
        let cells: Vec<&str> = line.split('\t').collect();
        if cells.len() < 3 {
            return Err(StampError::new(format!(
                "Line {} of the IMG/M profile does not have a COG id, an annotation and counts.",
                i + 1
            )));
        }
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
/// name.
fn leaf_name(id: &str, name: &str) -> String {
    let name = text::strip(name);
    if name.is_empty() {
        id.to_string()
    } else {
        format!("{id}: {name}")
    }
}

/// Whether `text` is an IMG/M function table: a header starting with the
/// columns `Func_id` and `Func_name`, then one count column per sample.
pub fn is_img_function_table(text: &str) -> bool {
    let Some(header) = text::lines(text)
        .into_iter()
        .find(|l| !text::strip(l).is_empty())
    else {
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
    let lines = text::lines(text);
    let rows: Vec<&str> = lines
        .iter()
        .skip(1)
        .map(|l| text::strip(l))
        .filter(|l| !l.is_empty())
        .collect();
    let all_cogs = !rows.is_empty() && rows.iter().all(|l| l.starts_with("COG"));
    if all_cogs {
        return append_categories(text, MultiCodeTreatment::AsFeature);
    }

    let header = lines
        .first()
        .ok_or_else(|| StampError::new("The IMG/M function table is empty."))?;
    let mut out = String::from("Functions");
    for sample in text::strip(header).split('\t').skip(2) {
        out.push('\t');
        out.push_str(sample);
    }
    out.push('\n');
    for (i, line) in lines.iter().enumerate().skip(1) {
        let line = text::strip(line);
        if line.is_empty() {
            continue;
        }
        let cells: Vec<&str> = line.split('\t').collect();
        if cells.len() < 3 {
            return Err(StampError::new(format!(
                "Line {} of the IMG/M function table does not have an id, a name and counts.",
                i + 1
            )));
        }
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
        let mut counts = vec!["0"; offset];
        for (i, count) in values {
            counts[*i] = count;
        }
        out.push_str(key);
        for count in counts {
            out.push('\t');
            out.push_str(count);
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
}
