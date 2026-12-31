//! Aimbeast, its `.scen` scenarios, and the bots, characters, weapons, movement
//! profiles and maps that they need.

pub(crate) mod body;
pub(crate) mod common;
pub(crate) mod crouch;
pub(crate) mod dash;
pub(crate) mod distance;
pub(crate) mod editing;
pub mod file;
pub(crate) mod flight;
pub(crate) mod jump;
pub(crate) mod map;
pub(crate) mod movement;
pub mod numbers;
pub(crate) mod path;
pub(crate) mod play;
pub(crate) mod reaction;
pub(crate) mod read;
#[cfg(test)]
pub(crate) mod recorded;
pub(crate) mod score;
pub(crate) mod session;
pub(crate) mod spawn;
pub(crate) mod wall;
pub(crate) mod weapon;
pub(crate) mod write;
pub(crate) mod zone;

use std::error::Error;

use crate::editing::edit;
use crate::file::files::{Purpose, parse};
use crate::file::format::{FString, StructArray, Tag, TagValue, Value};
use crate::file::schema::{CLASSES, Class, SCENARIO};
use crate::movement::takes;
use crate::play::trails;
use crate::write::bots::searches;
use contracts::draft::{Draft, Order};
use contracts::problem::{Location, Problem};
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scene::Show;
use contracts::take::{Saved, Take};
use contracts::trainer::{Figure, FindFile, Playing, Search, Trainer};
use contracts::{Effort, NewScenario, Options};

pub use numbers::AIMBEAST;

/// Reads all numbers and tables about the game (docs/constants.md).
pub fn load() {
    AIMBEAST.load();
    common::meshes::load();
    distance::search::load();
    file::presets::load();
    flight::wings::load();
    map::grounds::load();
    play::legs::load();
    play::bursts::load();
    play::gaits::load();
    reaction::tuning::load();
    read::load();
}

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

    /// Returns the body of all players, which no setting changes.
    fn body(&self) -> Option<Figure> {
        let bodies = &AIMBEAST.common_bodies;
        Some(Figure {
            height: 2.0 * bodies.half_player,
            eyes: bodies.half_player + bodies.eye_height,
            radius: bodies.player_radius,
        })
    }

    /// Returns the folder that has the files that come with the game.
    fn installed_folder(&self) -> Option<&'static str> {
        Some("common/Aimbeast/Aimbeast/Trainer")
    }

    /// Only takes files from the folder of such a scenario (`Load Scenario Data From Folder` in `Aimbeast_Functions_Lib`).
    fn keeps_shared_apart(&self) -> bool {
        true
    }

    /// Reads the settings, and the files of the bots, the player, the weapon and
    /// the map. The file name is the scenario's name.
    fn read(
        &self,
        file: &[u8],
        name: &str,
        find_file: FindFile,
    ) -> Result<(Scenario, Report), Box<dyn Error>> {
        let file = parse(file, &SCENARIO)?;
        let (mut scenario, report) = read::read(&file, name, find_file, Purpose::Conversion)?;
        if trails::are_needed(&scenario) {
            let (played, _) = read::read(&file, name, find_file, Purpose::Trial)?;
            trails::settle(&mut scenario, &played, find_file);
        }
        Ok((scenario, report))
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
            let file = parse(file, &SCENARIO)?;
            let purpose = match &show {
                Show::Watch(wish) if wish.is_plain => Purpose::Trial,
                _ => Purpose::Play,
            };
            if let Show::Play { .. } = &show {
                read::settled(&file, purpose, |settings| {
                    play::needs::check(&file, settings, find_file)
                })?;
            }
            let (scenario, _) = read::read(&file, name, find_file, purpose)?;
            let customs = read::settled(&file, purpose, |settings| {
                (
                    play::customs::customs(&file, settings),
                    play::gates::rule(settings),
                )
            });
            Ok(play::play(&scenario, customs, (find_file, purpose), show).await)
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

    /// Saves a recording, which a bot names as its movement profile.
    fn save(&self, take: &Take) -> Result<Saved, Box<dyn Error>> {
        takes::save(take)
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
        options: Options,
        report: &mut Report,
    ) -> Result<NewScenario, Box<dyn Error>> {
        write::write(scenario, options, report)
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
        TagValue::Rotator(angles) => format!("[Rotator] = {angles:?}"),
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
