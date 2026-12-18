//! Aimbeast and its `.scen` scenarios.

use std::error::Error;

use super::Game;
use crate::model::Scenario;
use crate::problem::Problem;
use crate::report::Report;

use format::{Container, FString, StructArray, Tag, TagValue, Value};

pub mod format;
mod read;
mod write;

/// Seconds in an hour, which Aimbeast does not count in a time limit.
const HOUR: f64 = 3600.0;

/// Reason for a time limit with a fraction.
const WHOLE_SECONDS: &str = "Aimbeast only counts whole seconds";

/// Reason for a time limit of an hour or more.
const NO_HOURS: &str = "Aimbeast leaves whole hours out of a time limit, so its runs end too early";

/// Reason for points with a fraction.
const WHOLE_POINTS: &str =
    "Aimbeast rounds the points for each hit, kill and miss to whole numbers";

/// Reason for points that a miss takes away.
const NO_DEBT: &str = "Aimbeast never lets the score fall below zero";

/// The game Aimbeast.
pub struct Aimbeast;

impl Game for Aimbeast {
    /// Returns the name of the game.
    fn name(&self) -> &'static str {
        "Aimbeast"
    }

    /// Returns the extension of scenario files.
    fn extension(&self) -> &'static str {
        "scen"
    }

    /// Decodes the file, which has no oddities if that works.
    fn check(&self, file: &[u8]) -> Result<Vec<Problem>, Problem> {
        parse(file).map(|_| Vec::new())
    }

    /// Describes the header and every record.
    fn describe(&self, file: &[u8]) -> Result<String, Problem> {
        let scenario = parse(file)?;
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
            describe_value(&record.name, &record.value, &mut lines);
        }
        lines.push(String::new());
        Ok(lines.join("\n"))
    }

    /// Reads the settings. The file name is the scenario's name.
    fn read(&self, file: &[u8], name: &str) -> Result<(Scenario, Report), Box<dyn Error>> {
        Ok(read::read(&parse(file)?, name)?)
    }

    /// Writes a file with all settings.
    fn write(&self, scenario: &Scenario, report: &mut Report) -> Result<Vec<u8>, Box<dyn Error>> {
        let payload = write::write(scenario, report).encode()?;
        Ok(Container::from(payload).write()?)
    }
}

/// Reads the bytes of a file.
fn parse(file: &[u8]) -> Result<format::Scenario, Problem> {
    format::Scenario::decode(&Container::read(file)?.payload)
}

/// Adds the description of one property to `lines`.
fn describe_value(name: &FString, value: &Value, lines: &mut Vec<String>) {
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
        Value::Structs(array) => return describe_structs(name, array, 1, lines),
        Value::Raw(bytes) => format!("[Raw] = {bytes:02x?}"),
    };
    lines.push(format!("  {name} {description}"));
}

/// Adds the description of a list of structs to `lines`, indented by `depth`
/// steps.
fn describe_structs(name: &FString, array: &StructArray, depth: usize, lines: &mut Vec<String>) {
    let indent = "  ".repeat(depth);
    let count = array.elements.len();
    lines.push(format!(
        "{indent}{name} [Structs {}] = {count}",
        array.struct_name
    ));
    for (index, tags) in array.elements.iter().enumerate() {
        lines.push(format!("{indent}  #{index}"));
        for tag in tags {
            describe_tag(tag, depth + 2, lines);
        }
    }
}

/// Adds the description of one struct field to `lines`, indented by `depth`
/// steps.
fn describe_tag(tag: &Tag, depth: usize, lines: &mut Vec<String>) {
    let description = match &tag.value {
        TagValue::Str(value) => format!("[Str] = {:?}", value.to_string()),
        TagValue::Int(value) => format!("[Int] = {value}"),
        TagValue::Float(value) => format!("[Float] = {value:?}"),
        TagValue::Structs(array) => return describe_structs(&tag.name, array, depth, lines),
        TagValue::Opaque {
            type_name, body, ..
        } => format!("[{type_name}] = {body:02x?}"),
    };
    lines.push(format!("{}{} {description}", "  ".repeat(depth), tag.name));
}
