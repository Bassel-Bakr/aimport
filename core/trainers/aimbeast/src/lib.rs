//! Aimbeast, its `.scen` scenarios, and the bots, characters, weapons, movement
//! profiles and maps that they need.

pub(crate) mod body;
pub(crate) mod common;
pub(crate) mod crouch;
pub(crate) mod dash;
pub(crate) mod distance;
pub(crate) mod editing;
pub(crate) mod file;
pub(crate) mod flight;
pub(crate) mod jump;
pub(crate) mod map;
pub(crate) mod movement;
pub(crate) mod path;
pub(crate) mod play;
pub(crate) mod reaction;
pub(crate) mod read;
#[cfg(test)]
pub(crate) mod recorded;
pub(crate) mod score;
pub(crate) mod spawn;
pub(crate) mod wall;
pub(crate) mod weapon;
pub(crate) mod write;
pub(crate) mod zone;

use crate::editing::edit;
use crate::file::format::Container;
use crate::file::format::FString;
use crate::file::format::SaveObject;
use crate::file::format::StructArray;
use crate::file::format::Tag;
use crate::file::format::TagValue;
use crate::file::format::Value;
use crate::file::schema::CLASSES;
use crate::file::schema::Class;
use crate::file::schema::SCENARIO;
use crate::write::bots::searches;
use contracts::Effort;
use contracts::NewScenario;
use contracts::draft::Draft;
use contracts::draft::Order;
use contracts::model::Scenario;
use contracts::problem::Location;
use contracts::problem::Problem;
use contracts::report::Report;
use contracts::scene::Show;
use contracts::trainer::FindFile;
use contracts::trainer::Playing;
use contracts::trainer::Search;
use contracts::trainer::Trainer;
use std::error::Error;

/// Seconds in an hour, which Aimbeast does not count in a time limit.
pub(crate) const HOUR: f64 = 3600.0;

/// Reason for a time limit with a fraction.
pub(crate) const WHOLE_SECONDS: &str = "Aimbeast only counts whole seconds";

/// Reason for a time limit of an hour or more.
pub(crate) const NO_HOURS: &str =
    "Aimbeast leaves whole hours out of a time limit, so its runs end too early";

/// Reason for points with a fraction.
pub(crate) const WHOLE_POINTS: &str =
    "Aimbeast rounds the points for each hit, kill and miss to whole numbers";

/// Reason for points that a miss takes away.
pub(crate) const NO_DEBT: &str = "Aimbeast never lets the score fall below zero";

/// The game Aimbeast.
pub struct Aimbeast;

impl Trainer for Aimbeast {
    /// Returns the name of the game.
    fn name(&self) -> &'static str {
        "Aimbeast"
    }

    /// Returns the short name.
    fn short_name(&self) -> &'static str {
        "Beast"
    }

    /// Returns the folder with the own scenarios of the user, and the one of the workshop.
    fn scenario_folders(&self) -> &'static [&'static str] {
        &[
            "common/Aimbeast/Aimbeast/Trainer/Scenarios",
            "workshop/content/1100990",
        ]
    }

    /// Returns the folder for each kind of file.
    fn folder_of(&self, extension: &str) -> Option<&'static str> {
        match extension {
            "bot" => Some("Bots"),
            "lmp" => Some("Bots/LMP"),
            "tds" => Some("Bots/TDS"),
            "char" => Some("Characters"),
            "map" => Some("Maps"),
            "weap" => Some("Weapons"),
            _ => None,
        }
    }

    /// Returns the extension of scenario files.
    fn extension(&self) -> &'static str {
        SCENARIO.extension
    }

    /// Returns the extensions of bots, characters, weapons, movement profiles
    /// and maps.
    fn part_extensions(&self) -> &'static [&'static str] {
        &["bot", "char", "weap", "lmp", "tds", "map"]
    }

    /// Decodes the file, which has no oddities if that works.
    fn check(&self, file: &[u8], extension: &str) -> Result<Vec<Problem>, Problem> {
        parse(file, find_class(extension)?).map(|_| Vec::new())
    }

    /// Describes the header and every record.
    fn describe(&self, file: &[u8], extension: &str) -> Result<String, Problem> {
        let object = parse(file, find_class(extension)?)?;
        let header = &object.header;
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
            format!("records: {}", object.records.len()),
        ];
        for record in &object.records {
            describe_value(&record.name, &record.value, &mut lines);
        }
        lines.push(String::new());
        Ok(lines.join("\n"))
    }

    /// Returns the folders of bots, movement profiles, characters, maps and
    /// weapons.
    fn part_folders(&self) -> &'static [&'static str] {
        &[
            "Bots",
            "Bots/LMP",
            "Bots/TDS",
            "Characters",
            "Maps",
            "Weapons",
        ]
    }

    /// Returns the folder that has the files that come with the game.
    fn installed_folder(&self) -> Option<&'static str> {
        Some("common/Aimbeast/Aimbeast/Trainer")
    }

    /// Reads the settings, and the files of the bots, the player, the weapon and
    /// the map. The file name is the scenario's name.
    fn read(
        &self,
        file: &[u8],
        name: &str,
        find_file: FindFile,
    ) -> Result<(Scenario, Report), Box<dyn Error>> {
        Ok(read::read(&parse(file, &SCENARIO)?, name, find_file)?)
    }

    /// Plays a scenario in which bots turn around at walls that are close to them.
    fn play<'a>(
        &'a self,
        file: &'a [u8],
        name: &'a str,
        find_file: FindFile<'a>,
        show: Show<'a>,
    ) -> Playing<'a> {
        Box::pin(async move {
            let (scenario, _) = self.read(file, name, find_file)?;
            Ok(play::play(&scenario, find_file, show).await)
        })
    }

    /// Changes the records of the file and of the ones that it names, which all get new names.
    fn edit(
        &self,
        file: &[u8],
        name: &str,
        find_file: FindFile,
        order: Order,
    ) -> Result<Draft, Box<dyn Error>> {
        edit(parse(file, &SCENARIO)?, name, find_file, order)
    }

    /// Returns the searches for settings of jetpacks.
    fn searches(&self, scenario: &Scenario, effort: Effort) -> Vec<Search> {
        searches(scenario, effort)
    }

    /// Writes a file with all settings, and files for the player, the weapon and
    /// the bots.
    fn write(
        &self,
        scenario: &Scenario,
        effort: Effort,
        report: &mut Report,
    ) -> Result<NewScenario, Box<dyn Error>> {
        write::write(scenario, effort, report)
    }
}

/// Finds the class of the files with an extension, in any case.
fn find_class(extension: &str) -> Result<&'static Class, Problem> {
    let mut classes = CLASSES.into_iter();
    let class = classes.find(|class| class.extension.eq_ignore_ascii_case(extension));
    class.ok_or_else(|| {
        let message = format!("Aimbeast has no .{extension} files");
        Problem::new(Location::FileOffset(0), message)
    })
}

/// Reads the bytes of a file, which must be of the given class.
pub(crate) fn parse(file: &[u8], class: &Class) -> Result<SaveObject, Problem> {
    SaveObject::decode(&Container::read(file)?.payload, class)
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
        describe_tags(tags, depth + 2, lines);
    }
}

/// Adds the description of struct fields to `lines`, indented by `depth` steps.
fn describe_tags(tags: &[Tag], depth: usize, lines: &mut Vec<String>) {
    for tag in tags {
        describe_tag(tag, depth, lines);
    }
}

/// Adds the description of one struct field to `lines`, indented by `depth`
/// steps.
fn describe_tag(tag: &Tag, depth: usize, lines: &mut Vec<String>) {
    let description = match &tag.value {
        TagValue::Bool(value) => format!("[Bool] = {value}"),
        TagValue::Str(value) => format!("[Str] = {:?}", value.to_string()),
        TagValue::Int(value) => format!("[Int] = {value}"),
        TagValue::Float(value) => format!("[Float] = {value:?}"),
        TagValue::Point(axes) => format!("[Vector2D] = {axes:?}"),
        TagValue::Vector(axes) => format!("[Vector] = {axes:?}"),
        TagValue::Quat(axes) => format!("[Quat] = {axes:?}"),
        TagValue::Transform(tags) => {
            lines.push(format!("{}{} [Transform]", "  ".repeat(depth), tag.name));
            return describe_tags(tags, depth + 1, lines);
        }
        TagValue::Structs(array) => return describe_structs(&tag.name, array, depth, lines),
        TagValue::Opaque {
            type_name, body, ..
        } => format!("[{type_name}] = {body:02x?}"),
    };
    lines.push(format!("{}{} {description}", "  ".repeat(depth), tag.name));
}
