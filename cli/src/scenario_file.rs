//! Scenario files of either game, and their readable dumps.

use std::fs;
use std::path::Path;

use aimport_core::formats::Problem;
use aimport_core::formats::aimbeast::{
    Container, FString, Scenario, StructArray, Tag, TagValue, Value,
};
use aimport_core::formats::kovaaks::{self, Document, Encoding, Line, Map};

/// A scenario file that was read without errors.
pub enum ScenarioFile {
    /// A KovaaKs scenario and how its text was stored.
    Kovaaks(Encoding, Document),
    /// An Aimbeast scenario.
    Aimbeast(Scenario),
}

impl ScenarioFile {
    /// Reads a file in the format that its extension names.
    pub fn load(path: &Path) -> Result<Self, String> {
        let read = if has_extension(path, "sce") {
            read_kovaaks
        } else if has_extension(path, "scen") {
            read_aimbeast
        } else {
            return Err(format!("{}: not a .sce or .scen file", path.display()));
        };
        let file = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        read(&file).map_err(|problem| format!("{}: {problem}", path.display()))
    }

    /// Lists oddities that did not stop the file from being read.
    pub fn warnings(&self) -> Vec<Problem> {
        match self {
            Self::Kovaaks(_, document) => document.warnings(),
            Self::Aimbeast(_) => Vec::new(),
        }
    }

    /// Writes the oddities as one line each, with the file's path.
    pub fn warning_lines(&self, path: &Path) -> String {
        let path = path.display();
        let warnings = self.warnings();
        let lines = warnings
            .iter()
            .map(|warning| format!("warning: {path}: {warning}\n"));
        lines.collect()
    }

    /// Describes the whole content as readable text.
    pub fn dump(&self) -> String {
        let mut lines = match self {
            Self::Kovaaks(encoding, document) => dump_kovaaks(*encoding, document),
            Self::Aimbeast(scenario) => dump_aimbeast(scenario),
        };
        lines.push(String::new());
        lines.join("\n")
    }
}

/// Tells whether a path has an extension, in upper or lower case.
pub fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

/// Reads a `.sce` file.
fn read_kovaaks(file: &[u8]) -> Result<ScenarioFile, Problem> {
    let (encoding, text) = kovaaks::decode_text(file)?;
    Ok(ScenarioFile::Kovaaks(encoding, Document::parse(&text)?))
}

/// Reads a `.scen` file.
fn read_aimbeast(file: &[u8]) -> Result<ScenarioFile, Problem> {
    let container = Container::read(file)?;
    Scenario::decode(&container.payload).map(ScenarioFile::Aimbeast)
}

/// Describes a KovaaKs scenario, with only a summary of its map.
fn dump_kovaaks(encoding: Encoding, document: &Document) -> Vec<String> {
    let mut lines = vec![format!("encoding: {encoding}"), "top".to_owned()];
    lines.extend(document.top.iter().filter_map(dump_line));
    for section in &document.sections {
        lines.push(format!("[{}]", section.name));
        lines.extend(section.lines.iter().filter_map(dump_line));
    }
    let kind = match document.map {
        Map::Json(_) => "JSON",
        Map::Reflex(_) => "Reflex",
    };
    let count = document.map.text().lines().count();
    lines.push(format!("[Map Data] {kind}, {count} lines"));
    lines
}

/// Describes one `.sce` line, or returns nothing if it is blank.
fn dump_line(line: &Line) -> Option<String> {
    match line {
        Line::Pair { key, value } => Some(format!("  {key} = {value:?}")),
        Line::Other(text) if text.trim().is_empty() => None,
        Line::Other(text) => Some(format!("  (no key) {text:?}")),
    }
}

/// Describes an Aimbeast scenario.
fn dump_aimbeast(scenario: &Scenario) -> Vec<String> {
    let header = &scenario.header;
    let mut lines = vec![
        format!("class: {}", header.class_path),
        format!(
            "engine: {}.{}.{} changelist {} branch {} file version {}",
            header.major,
            header.minor,
            header.patch,
            header.changelist,
            header.branch,
            header.ue4_version
        ),
        format!(
            "unknown header numbers: {} {} {}",
            header.unknown_7, header.unknown_0, header.unknown_1
        ),
        format!("records: {}", scenario.records.len()),
    ];
    for record in &scenario.records {
        dump_value(&record.name, &record.value, &mut lines);
    }
    lines
}

/// Adds the description of one property to `lines`.
fn dump_value(name: &FString, value: &Value, lines: &mut Vec<String>) {
    let description = match value {
        Value::Bool(value) => format!("[Bool] = {value}"),
        Value::Int(value) => format!("[Int] = {value}"),
        Value::Float(value) => format!("[Float] = {value:?}"),
        Value::Str(value) => format!("[Str] = {:?}", value.to_string()),
        Value::Vector(axes) => format!("[Vector] = {axes:?}"),
        Value::Ints(values) => format!("[Ints] = {values:?}"),
        Value::Floats(values) => format!("[Floats] = {values:?}"),
        Value::Strs(values) => {
            let values: Vec<_> = values.iter().map(FString::to_string).collect();
            format!("[Strs] = {values:?}")
        }
        Value::Structs(array) => return dump_structs(name, array, 1, lines),
        Value::Raw(bytes) => format!("[Raw] = {bytes:02x?}"),
    };
    lines.push(format!("  {name} {description}"));
}

/// Adds the description of a list of structs to `lines`, indented by `depth`
/// steps.
fn dump_structs(name: &FString, array: &StructArray, depth: usize, lines: &mut Vec<String>) {
    let indent = "  ".repeat(depth);
    let count = array.elements.len();
    lines.push(format!(
        "{indent}{name} [Structs {}] = {count}",
        array.struct_name
    ));
    for (index, tags) in array.elements.iter().enumerate() {
        lines.push(format!("{indent}  #{index}"));
        for tag in tags {
            dump_tag(tag, depth + 2, lines);
        }
    }
}

/// Adds the description of one struct field to `lines`, indented by `depth`
/// steps.
fn dump_tag(tag: &Tag, depth: usize, lines: &mut Vec<String>) {
    let description = match &tag.value {
        TagValue::Str(value) => format!("[Str] = {:?}", value.to_string()),
        TagValue::Int(value) => format!("[Int] = {value}"),
        TagValue::Float(value) => format!("[Float] = {value:?}"),
        TagValue::Structs(array) => return dump_structs(&tag.name, array, depth, lines),
        TagValue::Opaque {
            type_name, body, ..
        } => format!("[{type_name}] = {body:02x?}"),
    };
    lines.push(format!("{}{} {description}", "  ".repeat(depth), tag.name));
}
