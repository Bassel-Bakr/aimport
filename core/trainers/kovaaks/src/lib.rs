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
pub(crate) mod play;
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

use crate::file::format::{Document, Line, Map, decode_played, decode_text};
use crate::file::lengths;
use crate::file::recordings;
use crate::file::recordings::Recording;
use crate::movement::recordings::{beside, possess, settle};
use crate::movement::takes;
use crate::play::alone::alone;
use contracts::draft::{Draft, Order};
use contracts::problem::Problem;
use contracts::report::Report;
use contracts::scenario::Scenario;
use contracts::scene::Show;
use contracts::take::{Saved, Take};
use contracts::trainer::{Alone, FileName, FindFile, Playing, Search, Trainer};
use contracts::{Effort, NewScenario, Options, Part};

pub use map::prepared;
pub use numbers::KOVAAKS;
pub use play::{dresses, models};

/// Name of the folder with the own scenarios of the user.
const SCENARIOS: &str = "Scenarios";

/// Reads all numbers and tables about the game (docs/constants.md).
pub fn load() {
    KOVAAKS.load();
    file::header::load();
    file::kinds::load();
    file::templates::load();
    map::meshes::load();
    map::objects::load();
    map::props::load();
    map::shells::load();
    play::abilities::load();
    play::controller::load();
    play::dresses::load();
    play::poses::rules::load();
    play::skins::load();
    play::weapons::load();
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

    /// Enlarges the map and all settings that are lengths, speeds or accelerations.
    fn enlarged(&self, file: &[u8], factor: f64) -> Option<Vec<u8>> {
        lengths::enlarged(file, factor)
    }

    /// Gives the bots the size and the speed of `TargetSizeBaseMultiplier` and `TimeDilationBaseMultiplier` by their own settings.
    fn settled(&self, file: &[u8]) -> Option<(Vec<u8>, [f64; 2])> {
        play::adapting::settled(file)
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

    /// Plays a scenario by the rules of the game, which loads more than a conversion can use.
    fn play<'a>(
        &'a self,
        file: &'a [u8],
        name: &'a str,
        find_file: FindFile<'a>,
        show: Show<'a>,
    ) -> Playing<'a> {
        Box::pin(async move {
            let (text, rest) = decode_played(file)?;
            let document = Document::loaded(&text)?;
            let (scenario, ..) = read::look(&document, name);
            let recordings = match rest {
                Some(rest) => recordings::behind_text(rest),
                None => beside(name, find_file)?,
            };
            Ok(play::play(&scenario, &document, &recordings, show).await)
        })
    }

    /// Plays a scenario in which all others are left out.
    fn play_alone<'a>(
        &'a self,
        file: &'a [u8],
        name: &'a str,
        find_file: FindFile<'a>,
        who: Alone<'a>,
        show: Show<'a>,
    ) -> Option<Playing<'a>> {
        Some(Box::pin(async move {
            let (text, rest) = decode_played(file)?;
            let mut document = Document::loaded(&text)?;
            let (scenario, ..) = read::look(&document, name);
            let left = alone(&mut document, &scenario, who);
            left.ok_or("the scenario has no such bot")?;
            let (scenario, ..) = read::look(&document, name);
            let recordings = match rest {
                Some(rest) => recordings::behind_text(rest),
                None => beside(name, find_file)?,
            };
            Ok(play::play(&scenario, &document, &recordings, show).await)
        }))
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
