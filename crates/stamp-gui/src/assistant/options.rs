//! What each plot option takes, and options given loosely read as STAMP
//! writes them.
//!
//! The plot settings are several hundred fields in dozens of structs, and
//! more are added all the time. Rather than a list kept by hand, which
//! would fall behind, what a field takes is found from the settings
//! themselves: a value is put in its place and the settings are read back
//! (`serde`), and whether that is accepted, or why not, says what the field
//! is. A text value that is refused with "unknown variant ..., expected one
//! of ..." is a choice with those values; one refused with "invalid type
//! ..., expected f64" a number; and so on. A new setting is therefore
//! described the day it is added, with nothing to keep up to date (a test
//! reads every setting of every plot, and fails if `serde` words its
//! messages differently one day).

use serde_json::{json, Map, Value};

use crate::plots::PlotSettings;

/// A step from a value of the settings to one inside it.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// A field of a struct, or an entry of a map.
    Field(String),
    /// What a choice that carries a value carries: `{"Cluster": ...}`.
    Variant(String),
    /// An item of a list that has one.
    Index(usize),
    /// An item of a list, whatever is in it now.
    Item,
}

/// What a value of the settings takes.
#[derive(Debug, Clone, PartialEq)]
pub struct Kind {
    pub shape: Shape,
    /// `null` is accepted too.
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Text,
    Number,
    Integer,
    Bool,
    Colour,
    /// One of a fixed list of values.
    Choice(Vec<Choice>),
    List(Box<Kind>),
    /// A list of exactly so many items.
    Tuple(usize, Box<Kind>),
    /// Named values of one kind.
    Map(Box<Kind>),
    /// An object with these fields (not listed where they are not needed).
    Struct(Vec<(String, Kind)>),
    /// Not recognised: what `serde` calls it.
    Other(String),
}

/// A value of a choice: its name alone, or its name with a value.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub name: String,
    pub carries: Option<Kind>,
}

/// The text put in a value's place to learn what it takes: no choice and
/// no file or field is called this.
const PROBE: &str = "\u{1}stamp probe";

/// How deep objects inside objects are described on one line.
const MAX_DEPTH: usize = 3;

/// The value at `path`, if there is one.
pub fn value_at<'a>(root: &'a Value, path: &[Step]) -> Option<&'a Value> {
    let mut at = root;
    for step in path {
        at = match step {
            Step::Field(key) | Step::Variant(key) => at.as_object()?.get(key)?,
            Step::Index(index) => at.as_array()?.get(*index)?,
            Step::Item => at.as_array()?.first()?,
        };
    }
    Some(at)
}

/// Put `value` at `path`, making the objects and lists on the way that are
/// not there.
pub fn set_at(root: &mut Value, path: &[Step], value: Value) {
    let mut at = root;
    for step in path {
        at = match step {
            Step::Field(key) => {
                if !at.is_object() {
                    *at = Value::Object(Map::new());
                }
                let Value::Object(map) = at else { return };
                map.entry(key.clone()).or_insert(Value::Null)
            }
            Step::Variant(key) => {
                let same = at
                    .as_object()
                    .is_some_and(|map| map.len() == 1 && map.contains_key(key));
                if !same {
                    *at = json!({ key.as_str(): null });
                }
                let Value::Object(map) = at else { return };
                let Some(inside) = map.get_mut(key) else {
                    return;
                };
                inside
            }
            Step::Index(index) => {
                let Some(item) = at.get_mut(*index) else {
                    return;
                };
                item
            }
            Step::Item => {
                *at = Value::Array(vec![Value::Null]);
                let Value::Array(items) = at else { return };
                &mut items[0]
            }
        };
    }
    *at = value;
}

/// The settings `root` with `value` at `path`, read as plot settings and
/// written again: what is kept, or why they are refused.
fn tried(root: &Value, path: &[Step], value: Value) -> Result<Value, String> {
    let mut changed = root.clone();
    set_at(&mut changed, path, value);
    let settings: PlotSettings = serde_json::from_value(changed).map_err(|e| e.to_string())?;
    serde_json::to_value(settings).map_err(|e| e.to_string())
}

/// Whether the settings `root` with `value` at `path` are plot settings,
/// and why not.
pub fn check(root: &Value, path: &[Step], value: &Value) -> Result<(), String> {
    tried(root, path, value.clone()).map(|_| ())
}

/// What the value at `path` of the settings `root` takes. `fields` asks
/// for the fields of an object that is not there now (one that is there is
/// described field by field instead).
pub fn kind_at(root: &Value, path: &[Step], fields: bool) -> Kind {
    kind_within(root, path, fields, 0)
}

fn kind_within(root: &Value, path: &[Step], fields: bool, depth: usize) -> Kind {
    let optional = tried(root, path, Value::Null).is_ok();
    let shape = match tried(root, path, Value::String(PROBE.to_string())) {
        Ok(_) => Shape::Text,
        Err(error) => shape_of_error(root, path, &error, fields, depth),
    };
    Kind { shape, optional }
}

/// The names between backticks in `text`.
fn backticked(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The shape of a value from why text was refused in its place.
fn shape_of_error(root: &Value, path: &[Step], error: &str, fields: bool, depth: usize) -> Shape {
    if error.starts_with("unknown variant") {
        // "unknown variant `x`, expected one of `A`, `B`" (or "expected `A`
        // or `B`", "expected `A`", "there are no variants").
        let names = error
            .split_once(", expected ")
            .map(|(_, expected)| backticked(expected))
            .unwrap_or_default();
        return Shape::Choice(choices(root, path, names, depth));
    }
    // "invalid type: string "...", expected f64"
    let Some((_, expected)) = error.rsplit_once(", expected ") else {
        return Shape::Other(error.to_string());
    };
    let deeper = depth < MAX_DEPTH;
    let item = |step: Step| {
        let mut inside = path.to_vec();
        inside.push(step);
        Box::new(kind_within(root, &inside, deeper, depth + 1))
    };
    if let Some(shape) = plain_shape(expected) {
        return shape;
    }
    match expected {
        "a sequence" => Shape::List(item(Step::Item)),
        "a map" => Shape::Map(item(Step::Field(PROBE.to_string()))),
        _ if expected.starts_with("struct ") => {
            // "struct variant" is a choice that carries an object.
            if fields && deeper {
                Shape::Struct(struct_fields(root, path, depth))
            } else {
                Shape::Struct(Vec::new())
            }
        }
        _ => match tuple_size(expected) {
            Some(size) => Shape::Tuple(size, tuple_item(root, path, size)),
            None => Shape::Other(expected.to_string()),
        },
    }
}

/// The shape `serde` names `expected`, for those that are a single value.
fn plain_shape(expected: &str) -> Option<Shape> {
    Some(match expected {
        "f64" | "f32" => Shape::Number,
        "u8" | "u16" | "u32" | "u64" | "usize" | "i8" | "i16" | "i32" | "i64" | "isize" => {
            Shape::Integer
        }
        "a boolean" => Shape::Bool,
        "struct Color" => Shape::Colour,
        _ => return None,
    })
}

/// The size in "a tuple of size 2" and "an array of length 2".
fn tuple_size(expected: &str) -> Option<usize> {
    expected
        .strip_prefix("a tuple of size ")
        .or_else(|| expected.strip_prefix("an array of length "))?
        .parse()
        .ok()
}

/// What the items of a list of exactly `size` items take (taken to be all
/// of a kind, as every such setting is: a range, a pair of limits).
fn tuple_item(root: &Value, path: &[Step], size: usize) -> Box<Kind> {
    let probes = Value::Array(vec![Value::String(PROBE.to_string()); size]);
    let shape = match tried(root, path, probes) {
        Ok(_) => Shape::Text,
        Err(error) => match error.rsplit_once(", expected ") {
            Some((_, expected)) => {
                plain_shape(expected).unwrap_or_else(|| Shape::Other(expected.to_string()))
            }
            None => Shape::Other(error),
        },
    };
    Box::new(Kind {
        shape,
        optional: false,
    })
}

/// The values of a choice named `names` (`serde` names the other
/// spellings it reads too, which are left out: a value that comes back
/// under another name).
fn choices(root: &Value, path: &[Step], names: Vec<String>, depth: usize) -> Vec<Choice> {
    let mut found: Vec<Choice> = Vec::new();
    for name in names {
        match tried(root, path, Value::String(name.clone())) {
            Ok(kept) => {
                let same = value_at(&kept, path).and_then(Value::as_str) == Some(name.as_str());
                if same {
                    found.push(Choice {
                        name,
                        carries: None,
                    });
                }
            }
            // It carries a value.
            Err(_) => {
                let mut inside = path.to_vec();
                inside.push(Step::Variant(name.clone()));
                let carries = kind_within(root, &inside, depth < MAX_DEPTH, depth + 1);
                found.push(Choice {
                    name,
                    carries: Some(carries),
                });
            }
        }
    }
    found
}

/// The fields of the object at `path`, which is not there now: those it
/// has when given none, if its fields have defaults (as the options of the
/// plots do), or else those `serde` asks for one after another.
fn struct_fields(root: &Value, path: &[Step], depth: usize) -> Vec<(String, Kind)> {
    let kept = match tried(root, path, json!({})) {
        Ok(kept) => kept,
        Err(_) => return required_fields(root, path),
    };
    let Some(Value::Object(map)) = value_at(&kept, path) else {
        return Vec::new();
    };
    map.iter()
        .map(|(key, value)| {
            let mut inside = path.to_vec();
            inside.push(Step::Field(key.clone()));
            let kind = match value {
                // Numbers and switches say what they are.
                Value::Bool(_) => Kind {
                    shape: Shape::Bool,
                    optional: false,
                },
                Value::Number(number) => Kind {
                    shape: number_shape(number),
                    optional: false,
                },
                _ => kind_within(&kept, &inside, false, depth + 1),
            };
            (key.clone(), kind)
        })
        .collect()
}

/// The most fields asked for one after another.
const MAX_REQUIRED_FIELDS: usize = 16;

/// The fields of an object whose fields must all be given: `serde` names
/// the first one missing, and, given text for it, says what it takes
/// instead (or goes on to the next, if it takes text). Numbers, switches
/// and text only; none if a field is anything else.
fn required_fields(root: &Value, path: &[Step]) -> Vec<(String, Kind)> {
    let mut given = Map::new();
    let mut fields = Vec::new();
    for _ in 0..MAX_REQUIRED_FIELDS {
        let error = match tried(root, path, Value::Object(given.clone())) {
            Ok(_) => return fields,
            Err(error) => error,
        };
        let Some(name) = error
            .strip_prefix("missing field `")
            .and_then(|rest| rest.split('`').next())
        else {
            return Vec::new();
        };
        let mut with_text = given.clone();
        with_text.insert(name.to_string(), Value::String(PROBE.to_string()));
        let (shape, value) = match tried(root, path, Value::Object(with_text)) {
            Ok(_) => (Shape::Text, json!("")),
            Err(error) if error.starts_with("missing field") => (Shape::Text, json!("")),
            Err(error) => match error
                .rsplit_once(", expected ")
                .map(|(_, e)| plain_shape(e))
            {
                Some(Some(Shape::Number)) => (Shape::Number, json!(0.0)),
                Some(Some(Shape::Integer)) => (Shape::Integer, json!(0)),
                Some(Some(Shape::Bool)) => (Shape::Bool, json!(false)),
                _ => return Vec::new(),
            },
        };
        given.insert(name.to_string(), value);
        fields.push((
            name.to_string(),
            Kind {
                shape,
                optional: false,
            },
        ));
    }
    Vec::new()
}

fn number_shape(number: &serde_json::Number) -> Shape {
    if number.is_f64() {
        Shape::Number
    } else {
        Shape::Integer
    }
}

impl Kind {
    /// On one line, as a model is told: `"Box", "Violin" or "Swarm"`.
    pub fn text(&self) -> String {
        let shape = self.shape.text();
        if self.optional {
            format!("{shape}, or null")
        } else {
            shape
        }
    }
}

impl Shape {
    fn text(&self) -> String {
        match self {
            Shape::Text => "text".to_string(),
            Shape::Number => "a number".to_string(),
            Shape::Integer => "a whole number".to_string(),
            Shape::Bool => "true or false".to_string(),
            Shape::Colour => "a colour".to_string(),
            Shape::Choice(choices) => {
                let names: Vec<String> = choices.iter().map(Choice::text).collect();
                match names.split_last() {
                    Some((last, rest)) if !rest.is_empty() => {
                        format!("{} or {last}", rest.join(", "))
                    }
                    _ => names.join(""),
                }
            }
            Shape::List(item) => format!("a list of: {}", item.text()),
            Shape::Tuple(size, item) => {
                format!("[{}]", vec![item.shape.short(); *size].join(", "))
            }
            Shape::Map(item) => format!("an object of names, each with: {}", item.text()),
            Shape::Struct(fields) if fields.is_empty() => "an object".to_string(),
            Shape::Struct(fields) => {
                let fields: Vec<String> = fields
                    .iter()
                    .map(|(name, kind)| format!("\"{name}\": {}", kind.short()))
                    .collect();
                format!("{{{}}}", fields.join(", "))
            }
            Shape::Other(what) => what.clone(),
        }
    }

    /// Inside another description: no article.
    fn short(&self) -> String {
        match self {
            Shape::Number => "number".to_string(),
            Shape::Integer => "whole number".to_string(),
            Shape::Bool => "true/false".to_string(),
            Shape::Colour => "colour".to_string(),
            Shape::Choice(choices) => choices
                .iter()
                .map(Choice::text)
                .collect::<Vec<_>>()
                .join(" | "),
            other => other.text(),
        }
    }
}

impl Kind {
    fn short(&self) -> String {
        let shape = self.shape.short();
        if self.optional {
            format!("{shape} | null")
        } else {
            shape
        }
    }
}

impl Choice {
    fn text(&self) -> String {
        match &self.carries {
            None => format!("\"{}\"", self.name),
            Some(kind) => format!("{{\"{}\": {}}}", self.name, kind.short()),
        }
    }
}

/// True for a colour as the settings write it: `{"r", "g", "b", "a"}`.
fn is_colour(map: &Map<String, Value>) -> bool {
    map.len() == 4
        && ["r", "g", "b", "a"]
            .iter()
            .all(|channel| map.get(*channel).is_some_and(Value::is_u64))
}

/// The settings with every solid colour written `"#rrggbb"`, as a model
/// is shown them (and may give them back).
pub fn with_hex_colours(value: &Value) -> Value {
    match value {
        Value::Object(map) if is_colour(map) => {
            let channel = |name: &str| map.get(name).and_then(Value::as_u64).unwrap_or(0);
            if channel("a") == 255 {
                Value::String(format!(
                    "#{:02x}{:02x}{:02x}",
                    channel("r"),
                    channel("g"),
                    channel("b")
                ))
            } else {
                value.clone()
            }
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, value)| (key.clone(), with_hex_colours(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(with_hex_colours).collect()),
        other => other.clone(),
    }
}

/// What the options under the top-level `fields` of the settings take, one
/// (path, description) for each that is worth saying: a choice, a value
/// that may be `null`, a list. Numbers, switches, colours and free text
/// that say what they are by their value are left out.
pub fn described(settings: &PlotSettings, fields: &[&str]) -> Vec<(String, String)> {
    let Ok(root) = serde_json::to_value(settings) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    for field in fields {
        let path = vec![Step::Field((*field).to_string())];
        if let Some(value) = value_at(&root, &path) {
            describe_value(&root, &path, value, field, &mut lines);
        }
    }
    lines
}

fn describe_value(
    root: &Value,
    path: &[Step],
    value: &Value,
    name: &str,
    lines: &mut Vec<(String, String)>,
) {
    let inside = |step: Step| {
        let mut inside = path.to_vec();
        inside.push(step);
        inside
    };
    // Numbers and switches say what they are; whether they may be null is
    // all there is to learn.
    let known = match value {
        Value::Bool(_) => Some(Shape::Bool),
        Value::Number(number) => Some(number_shape(number)),
        _ => None,
    };
    if let Some(shape) = known {
        if tried(root, path, Value::Null).is_ok() {
            let kind = Kind {
                shape,
                optional: true,
            };
            lines.push((name.to_string(), kind.text()));
        }
        return;
    }
    let kind = kind_at(root, path, value.is_null());
    match (&kind.shape, value) {
        // An object that is there: field by field.
        (Shape::Struct(_), Value::Object(map)) => {
            for (key, value) in map {
                describe_value(
                    root,
                    &inside(Step::Field(key.clone())),
                    value,
                    &format!("{name}.{key}"),
                    lines,
                );
            }
        }
        // A list of objects: the fields of the first.
        (Shape::List(item), Value::Array(items))
            if matches!(item.shape, Shape::Struct(_))
                && items.first().is_some_and(Value::is_object) =>
        {
            if let Some(Value::Object(map)) = items.first() {
                for (key, value) in map {
                    let path = {
                        let mut path = inside(Step::Index(0));
                        path.push(Step::Field(key.clone()));
                        path
                    };
                    describe_value(root, &path, value, &format!("{name}[].{key}"), lines);
                }
            }
        }
        (Shape::Text | Shape::Colour, _) if !kind.optional => {}
        (Shape::Other(_), _) => {}
        _ => lines.push((name.to_string(), kind.text())),
    }
}

/// Letters and digits only, in lower case: how names are compared.
pub fn simplified(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}

/// The choice meant by `wanted`: the one of that name ignoring case,
/// spaces and punctuation ("upper right"), or else the one whose name
/// `wanted` starts with, as the window's wording does ("Above plot",
/// "Upper right in plot", "violins"), the longest if several do.
fn choice_meant<'a>(wanted: &str, choices: &'a [Choice]) -> Option<&'a Choice> {
    let wanted = simplified(wanted);
    if wanted.is_empty() {
        return None;
    }
    choices
        .iter()
        .find(|choice| simplified(&choice.name) == wanted)
        .or_else(|| {
            choices
                .iter()
                .filter(|choice| wanted.starts_with(&simplified(&choice.name)))
                .max_by_key(|choice| choice.name.len())
        })
}

/// A value given for the setting at `path`, as the settings write it: the
/// name of a choice however it is spelt, a colour by `#rrggbb` or name, a
/// number in quotes. Anything else is returned as it is. `colour` reads a
/// colour; `notes` is told of each value read as another.
fn as_written(
    root: &Value,
    path: &[Step],
    name: &str,
    value: &Value,
    colour: &dyn Fn(&str) -> Option<Value>,
    notes: &mut Vec<String>,
) -> Value {
    match value {
        Value::String(text) => {
            if check(root, path, value).is_ok() {
                return value.clone();
            }
            let kind = kind_at(root, path, false);
            match &kind.shape {
                Shape::Choice(choices) => match choice_meant(text, choices) {
                    Some(choice) if choice.carries.is_none() => {
                        notes.push(format!("{name}: \"{text}\" read as \"{}\".", choice.name));
                        Value::String(choice.name.clone())
                    }
                    _ => value.clone(),
                },
                Shape::Colour => colour(text).unwrap_or_else(|| value.clone()),
                Shape::Number => text
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .and_then(serde_json::Number::from_f64)
                    .map_or_else(|| value.clone(), Value::Number),
                _ => value.clone(),
            }
        }
        // A choice that carries a value: its name and what it carries, each
        // however spelt.
        Value::Object(map) if map.len() == 1 && check(root, path, value).is_err() => {
            let Shape::Choice(choices) = kind_at(root, path, false).shape else {
                return value.clone();
            };
            let Some((key, carried)) = map.iter().next() else {
                return value.clone();
            };
            match choice_meant(key, &choices) {
                Some(choice) if choice.carries.is_some() => {
                    let mut inside = path.to_vec();
                    inside.push(Step::Variant(choice.name.clone()));
                    let carried = as_written(root, &inside, name, carried, colour, notes);
                    json!({ choice.name.as_str(): carried })
                }
                _ => value.clone(),
            }
        }
        // A list replaces the list that was there: its items one by one,
        // each read as an item of that list.
        Value::Array(items) if items.iter().any(Value::is_string) => {
            let mut inside = path.to_vec();
            inside.push(Step::Item);
            Value::Array(
                items
                    .iter()
                    .map(|item| match item {
                        Value::String(_) => as_written(root, &inside, name, item, colour, notes),
                        other => other.clone(),
                    })
                    .collect(),
            )
        }
        other => other.clone(),
    }
}

/// Merge `patch` into the settings `root` at `path`: objects are merged
/// field by field and other values replaced (RFC 7386), except that a
/// choice that carries a value (`{"Cluster": "Ward"}`) replaces the one
/// that was there rather than being merged into it. Values are read with
/// [`as_written`]. A value the settings do not take is refused with its
/// path and what is taken there, and so is a field they do not have
/// (which `serde` would drop without a word).
pub fn merge_into(
    root: &mut Value,
    path: &mut Vec<Step>,
    name: &str,
    patch: &Value,
    colour: &dyn Fn(&str) -> Option<Value>,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    const NO_OPTION: &str = "get_plot_options gives the options";
    if let (Some(Value::Object(current)), Value::Object(fields)) = (value_at(root, path), patch) {
        let shape = if is_colour(current) {
            Shape::Colour
        } else {
            kind_at(root, path, false).shape
        };
        // The fields of an object are those it has; a map takes any name.
        let has_fields = !matches!(shape, Shape::Map(_));
        if !matches!(shape, Shape::Choice(_)) {
            for (key, value) in fields {
                let inside = if name.is_empty() {
                    key.clone()
                } else {
                    format!("{name}.{key}")
                };
                if has_fields && !current_has(root, path, key) {
                    return Err(format!("Plots have no option {inside}; {NO_OPTION}."));
                }
                path.push(Step::Field(key.clone()));
                let merged = merge_into(root, path, &inside, value, colour, notes);
                path.pop();
                merged?;
            }
            return Ok(());
        }
    }
    let value = as_written(root, path, name, patch, colour, notes);
    match tried(root, path, value.clone()) {
        Ok(kept) => {
            // A field the settings dropped is one they do not have.
            if let Some(missing) = dropped(&value, value_at(&kept, path), name.to_string()) {
                return Err(format!("Plots have no option {missing}; {NO_OPTION}."));
            }
        }
        Err(error) => {
            // Say what it does take, in place of serde's wording.
            let kind = kind_at(root, path, true);
            let takes = match kind.shape {
                Shape::Other(_) => error,
                _ => format!("it takes {}", kind.text()),
            };
            return Err(format!("{name} cannot be {value}: {takes}."));
        }
    }
    set_at(root, path, value);
    Ok(())
}

fn current_has(root: &Value, path: &[Step], key: &str) -> bool {
    value_at(root, path)
        .and_then(Value::as_object)
        .is_some_and(|map| map.contains_key(key))
}

/// The first field of `given` (as a dotted path) that is not in `kept`,
/// what the settings made of it.
fn dropped(given: &Value, kept: Option<&Value>, prefix: String) -> Option<String> {
    match (given, kept) {
        (Value::Object(given), Some(Value::Object(kept))) => {
            given.iter().find_map(|(key, value)| {
                let path = format!("{prefix}.{key}");
                match kept.get(key) {
                    None => Some(path),
                    inner => dropped(value, inner, path),
                }
            })
        }
        (Value::Array(given), Some(Value::Array(kept))) => given
            .iter()
            .zip(kept)
            .find_map(|(value, kept)| dropped(value, Some(kept), format!("{prefix}[]"))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> Value {
        serde_json::to_value(PlotSettings::default()).unwrap()
    }

    fn path(names: &[&str]) -> Vec<Step> {
        names
            .iter()
            .map(|name| Step::Field((*name).to_string()))
            .collect()
    }

    #[test]
    fn a_choice_lists_its_values_once_each() {
        let kind = kind_at(&root(), &path(&["box_plot", "style"]), false);
        assert_eq!(kind.text(), "\"Box\", \"Violin\" or \"Swarm\"");
        // The legend positions read their earlier names too, which are not
        // listed beside the names they have now.
        let legend = kind_at(&root(), &path(&["error_bar", "legend"]), false).text();
        assert!(legend.contains("\"Above\"") && legend.contains("\"UpperRight\""));
        assert!(!legend.contains("UpperCenter"), "{legend}");
    }

    #[test]
    fn values_that_may_be_null_say_what_else_they_take() {
        let lines = described(&PlotSettings::default(), &["box_plot"]);
        let of = |name: &str| {
            lines
                .iter()
                .find(|(path, _)| path == name)
                .map(|(_, text)| text.as_str())
        };
        assert_eq!(
            of("box_plot.style"),
            Some("\"Box\", \"Violin\" or \"Swarm\"")
        );
        assert_eq!(of("box_plot.label_angle"), Some("a number, or null"));
        // Switches and plain numbers are not listed.
        assert_eq!(of("box_plot.notches"), None);
        // A choice that carries a value, and an object not there now.
        let lines = described(&PlotSettings::default(), &["heatmap", "map"]);
        let of = |name: &str| {
            lines
                .iter()
                .find(|(path, _)| path == name)
                .map(|(_, text)| text.as_str())
                .unwrap_or_default()
        };
        assert!(
            of("heatmap.column_order").contains("{\"Cluster\": \"Average\" | "),
            "{}",
            of("heatmap.column_order")
        );
        assert!(
            of("map.extent").contains("{\"Custom\": {\""),
            "{}",
            of("map.extent")
        );
    }

    #[test]
    fn every_setting_is_recognised() {
        // Each value of the default settings is of a kind this module
        // knows: were serde to word its messages differently, choices and
        // types would stop being listed without anything else failing.
        fn visit(root: &Value, path: &mut Vec<Step>, value: &Value, name: String) {
            match value {
                Value::Bool(_) | Value::Number(_) => {}
                Value::Object(map) if is_colour(map) => {
                    assert_eq!(kind_at(root, path, false).shape, Shape::Colour, "{name}");
                }
                _ => {
                    let kind = kind_at(root, path, true);
                    assert!(
                        !contains_other(&kind.shape),
                        "{name} is not recognised: {kind:?}"
                    );
                    if let (Shape::Struct(_) | Shape::Map(_), Value::Object(map)) =
                        (&kind.shape, value)
                    {
                        for (key, value) in map {
                            path.push(Step::Field(key.clone()));
                            visit(root, path, value, format!("{name}.{key}"));
                            path.pop();
                        }
                    }
                }
            }
        }
        fn contains_other(shape: &Shape) -> bool {
            match shape {
                Shape::Other(_) => true,
                Shape::List(item) | Shape::Tuple(_, item) | Shape::Map(item) => {
                    contains_other(&item.shape)
                }
                Shape::Choice(choices) => choices
                    .iter()
                    .filter_map(|choice| choice.carries.as_ref())
                    .any(|kind| contains_other(&kind.shape)),
                Shape::Struct(fields) => fields.iter().any(|(_, kind)| contains_other(&kind.shape)),
                _ => false,
            }
        }
        let root = root();
        let Value::Object(map) = &root else {
            panic!("the settings are an object")
        };
        for (key, value) in map {
            let mut path = path(&[key]);
            visit(&root, &mut path, value, key.clone());
        }
    }

    #[test]
    fn colours_are_shown_as_hex() {
        let shown = with_hex_colours(&json!({
            "a": {"r": 255, "g": 0, "b": 16, "a": 255},
            "b": [{"r": 1, "g": 2, "b": 3, "a": 128}],
        }));
        assert_eq!(shown["a"], json!("#ff0010"));
        assert_eq!(shown["b"][0]["a"], json!(128));
    }
}
