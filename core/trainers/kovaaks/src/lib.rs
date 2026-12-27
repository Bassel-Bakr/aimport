//! KovaaKs and its `.sce` scenarios.

pub(crate) mod body;
pub(crate) mod common;
pub(crate) mod crouch;
pub(crate) mod dash;
pub(crate) mod distance;
pub(crate) mod editing;
pub mod file;
pub(crate) mod flight;
pub(crate) mod map;
pub(crate) mod movement;
pub mod numbers;
pub(crate) mod path;
pub(crate) mod reaction;
pub(crate) mod read;
#[cfg(test)]
pub(crate) mod recorded;
pub(crate) mod score;
pub(crate) mod session;
pub(crate) mod spawn;
pub(crate) mod weapon;
pub(crate) mod write;
pub(crate) mod zone;

use std::error::Error;
use std::sync::Arc;

use crate::file::format::{Document, Line, Map, decode_text};
use crate::file::recordings;
use crate::file::recordings::Recording;
use crate::movement::recordings::{attach, possess, settle};
use crate::movement::takes;
use contracts::draft::{Draft, Order};
use contracts::problem::Problem;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Pattern};
use contracts::scene::Show;
use contracts::take::{Saved, Take};
use contracts::trainer::{FileName, FindFile, Playing, Search, Trainer};
use contracts::{Effort, NewScenario, Options, Part};
use physics::walls::Turning;
use simulation::scene;
use simulation::zones::actor::{Height, Manner};

pub use numbers::KOVAAKS;

/// Name of the folder with the own scenarios of the user.
const SCENARIOS: &str = "Scenarios";

/// Reads all numbers and tables about the game (docs/constants.md).
pub fn load() {
    KOVAAKS.load();
    file::header::load();
    file::kinds::load();
    file::templates::load();
    map::meshes::load();
    map::props::load();
}

/// The game KovaaKs.
pub struct Kovaaks;

impl Trainer for Kovaaks {
    /// Returns the name of the game.
    fn name(&self) -> &'static str {
        "KovaaKs"
    }

    /// Returns the short name.
    fn short_name(&self) -> &'static str {
        "Kov"
    }

    /// Returns the folder with the own scenarios of the user, and the one of the workshop.
    fn scenario_folders(&self) -> &'static [&'static str] {
        &[
            "common/FPSAimTrainer/FPSAimTrainer/Saved/SaveGames/Scenarios",
            "workshop/content/824270",
        ]
    }

    /// Returns the extension of scenario files.
    fn extension(&self) -> &'static str {
        "sce"
    }

    /// Returns the extension of files with recorded movement.
    fn part_extensions(&self) -> &'static [&'static str] {
        &[recordings::EXTENSION]
    }

    /// Returns the folder with the own scenarios of the user, which are next to their recordings.
    fn part_folders(&self) -> &'static [&'static str] {
        &[SCENARIOS]
    }

    /// Returns the folder above it.
    fn installed_folder(&self) -> Option<&'static str> {
        Some("common/FPSAimTrainer/FPSAimTrainer/Saved/SaveGames")
    }

    /// Returns the folder of the scenarios for their recordings, and those of the player for saved movement.
    fn folder_of(&self, extension: &str) -> Option<&'static str> {
        match extension {
            recordings::EXTENSION => Some(SCENARIOS),
            takes::RECORDING => Some("Playbacks"),
            takes::PROFILE => Some("Dodge"),
            _ => None,
        }
    }

    /// Parses the file and lists its oddities.
    fn check(&self, file: &[u8], extension: &str) -> Result<Vec<Problem>, Problem> {
        if extension.eq_ignore_ascii_case(recordings::EXTENSION) {
            return recordings::read(file).map(|_| Vec::new());
        }
        let (_, text) = decode_text(file)?;
        Document::parse(&text).map(|document| document.warnings())
    }

    /// Describes every line, with only a summary of the map, or every recording.
    fn describe(&self, file: &[u8], extension: &str) -> Result<String, Problem> {
        if extension.eq_ignore_ascii_case(recordings::EXTENSION) {
            let recordings = recordings::read(file)?;
            return Ok(recordings.iter().map(describe_recording).collect());
        }
        let (encoding, text) = decode_text(file)?;
        let document = Document::parse(&text)?;
        let mut lines = vec![format!("encoding: {encoding}"), "top".to_owned()];
        lines.extend(document.top.iter().filter_map(describe_line));
        for section in &document.sections {
            lines.push(format!("[{}]", section.name));
            lines.extend(section.lines.iter().filter_map(describe_line));
        }
        let kind = match document.map {
            Map::Json(_) => "JSON",
            Map::Reflex(_) => "Reflex",
        };
        let count = document.map.text().lines().count();
        lines.push(format!("[Map Data] {kind}, {count} lines\n"));
        Ok(lines.join("\n"))
    }

    /// Reads the settings, the profiles and the map, which are all in the file, and the recorded movement next
    /// to it. The name of the file only counts for that, or if it has none inside.
    fn read(
        &self,
        file: &[u8],
        name: &str,
        find_file: FindFile,
    ) -> Result<(Scenario, Report), Box<dyn Error>> {
        let (_, text) = decode_text(file)?;
        let mut document = Document::parse(&text)?;
        let lost = settle(&mut document, name, find_file);
        let (mut scenario, mut report) = read::read(&document, name)?;
        let lost = possess(&mut scenario, &document, name, find_file).or(lost);
        if let Some((file, reason)) = lost {
            report.add(&[file], None, &[reason]);
        }
        Ok((scenario, report))
    }

    /// Plays a scenario in which walls turn a bot around after they have stopped it, unless it repeats recorded
    /// movement.
    fn play<'a>(
        &'a self,
        file: &'a [u8],
        name: &'a str,
        find_file: FindFile<'a>,
        show: Show<'a>,
    ) -> Playing<'a> {
        let manner = |bot: &Bot, pattern: Option<&Pattern>| {
            let walls = pattern.and_then(|pattern| pattern.walls);
            Manner {
                turns: Turning::pair(walls, whole_speed(bot, pattern)),
                height: Height::Stopped,
                wings: None,
                legs: None,
                bursts: None,
                sweep: None,
                growth: None,
                acts: Arc::default(),
                glider: None,
                hops: None,
                is_raised: false,
            }
        };
        Box::pin(async move {
            let (mut scenario, _) = self.read(file, name, find_file)?;
            let (_, text) = decode_text(file)?;
            attach(&mut scenario, &Document::parse(&text)?, name, find_file);
            Ok(scene::perform(&scenario, show, manner).await)
        })
    }

    /// Returns the tags that the file has for a search.
    fn tags(&self, file: &[u8]) -> Vec<String> {
        decode_text(file).map_or_else(|_| Vec::new(), |(_, text)| editing::tags(&text))
    }

    /// Changes the lines of the file. Its recorded movement stays as it is.
    fn edit(
        &self,
        file: &[u8],
        name: &str,
        find_file: FindFile,
        order: Order,
    ) -> Result<Draft, Box<dyn Error>> {
        let (_, text) = decode_text(file)?;
        let recorded = FileName::new(name, recordings::EXTENSION);
        let recorded = recorded.and_then(|name| find_file(&name));
        let part = recorded.map(|content| Part {
            name: order.name.to_owned(),
            extension: recordings::EXTENSION,
            content,
        });
        let mut draft = editing::edit(&mut Document::parse(&text)?, order)?;
        draft.files.parts.extend(part);
        Ok(draft)
    }

    /// Saves a recording, and a movement profile that plays it.
    fn save(&self, take: &Take) -> Result<Saved, Box<dyn Error>> {
        Ok(takes::save(take))
    }

    /// Tells whether a bot can repeat its recorded movement.
    fn can_record(&self, scenario: &Scenario) -> bool {
        write::bots::can_record(scenario)
    }

    /// Returns the searches for the distances that the bots keep.
    fn searches(&self, scenario: &Scenario, effort: Effort) -> Vec<Search> {
        write::bots::searches(scenario, effort)
    }

    /// Writes one file with the settings, the profiles and the map, and one with recorded movement if a bot
    /// repeats some.
    fn write(
        &self,
        scenario: &Scenario,
        options: Options,
        report: &mut Report,
    ) -> Result<NewScenario, Box<dyn Error>> {
        let (document, recordings) = write::write(scenario, options, report);
        let has_some = !recordings.is_empty();
        let part = has_some.then(|| Part {
            name: scenario.name.value.clone(),
            extension: recordings::EXTENSION,
            content: recordings::write(&recordings),
        });
        Ok(NewScenario {
            content: document.to_string().into_bytes(),
            parts: Vec::from_iter(part),
        })
    }
}

/// Returns the speed of a bot in its own directions, which is split into two parts if they lead along a slope.
fn whole_speed(bot: &Bot, pattern: Option<&Pattern>) -> f64 {
    let movement = &bot.character.movement;
    let flight = movement
        .flight
        .filter(|_| pattern.is_some_and(|it| it.slope.is_some()));
    movement
        .speed
        .hypot(flight.map_or(0.0, |flight| flight.up_speed))
}

/// Describes a recording in one line.
fn describe_recording(recording: &Recording) -> String {
    let end = recording.steps.last().map_or(0.0, |step| step.time);
    let count = recording.steps.len();
    format!("{}: {count} steps in {end} s\n", recording.name)
}

/// Describes one line, or returns nothing if it is blank.
fn describe_line(line: &Line) -> Option<String> {
    match line {
        Line::Pair { key, value } => Some(format!("  {key} = {value:?}")),
        Line::Other(text) if text.trim().is_empty() => None,
        Line::Other(text) => Some(format!("  (no key) {text:?}")),
    }
}
