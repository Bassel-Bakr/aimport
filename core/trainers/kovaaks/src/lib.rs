//! KovaaKs and its `.sce` scenarios.

pub(crate) mod body;
pub(crate) mod common;
pub(crate) mod crouch;
pub(crate) mod dash;
pub(crate) mod editing;
pub(crate) mod file;
pub(crate) mod flight;
pub(crate) mod map;
pub(crate) mod movement;
pub(crate) mod path;
pub(crate) mod reaction;
pub(crate) mod read;
#[cfg(test)]
pub(crate) mod recorded;
pub(crate) mod score;
pub(crate) mod spawn;
#[cfg(test)]
mod tests;
pub(crate) mod weapon;
pub(crate) mod write;
pub(crate) mod zone;

use std::error::Error;

use crate::file::format::Document;
use crate::file::format::Line;
use crate::file::format::Map;
use crate::file::format::decode_text;
use contracts::Effort;
use contracts::NewScenario;
use contracts::draft::Draft;
use contracts::draft::Order;
use contracts::model::Scenario;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Pattern;
use contracts::problem::Problem;
use contracts::report::Report;
use contracts::scene::Show;
use contracts::trainer::FindFile;
use contracts::trainer::Playing;
use contracts::trainer::Trainer;
use physics::walls::Turning;
use simulation::scene as scene;
use simulation::zones::actor::Height;
use simulation::zones::actor::Manner;

/// Time limit in game seconds from which KovaaKs authors mean "no time limit".
const INFINITE_TIME: f64 = 100_000.0;

/// Seconds between two steps of the health that a character gains or loses by itself.
const HEALTH_STEP: f64 = 0.1;

/// Steepest slope in degrees that anybody walks up (docs/porting-followup.md, C-083).
const STEEPEST_SLOPE: f64 = 44.765;

/// Distance at which nearly all real weapons start to lose damage, which is
/// farther than any map is wide.
const OUT_OF_REACH: f64 = 100_000.0;

/// Reason for the challenge mode, which KovaaKs stores and other games may not.
const CHALLENGE: &str = "AimPort treats every scenario as a challenge with a time limit";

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

    /// Parses the file and lists its oddities.
    fn check(&self, file: &[u8], _: &str) -> Result<Vec<Problem>, Problem> {
        let (_, text) = decode_text(file)?;
        Document::parse(&text).map(|document| document.warnings())
    }

    /// Describes every line, with only a summary of the map.
    fn describe(&self, file: &[u8], _: &str) -> Result<String, Problem> {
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

    /// Reads the settings, the profiles and the map, which are all in the file. Its
    /// name only counts if it has none inside.
    fn read(
        &self,
        file: &[u8],
        name: &str,
        _: FindFile,
    ) -> Result<(Scenario, Report), Box<dyn Error>> {
        let (_, text) = decode_text(file)?;
        Ok(crate::read::read(&Document::parse(&text)?, name)?)
    }

    /// Plays a scenario in which walls turn a bot around after they have stopped it.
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
                sweep: None,
                growth: None,
            }
        };
        Box::pin(async move {
            let (scenario, _) = self.read(file, name, find_file)?;
            Ok(scene::perform(&scenario, show, manner).await)
        })
    }

    /// Changes the lines of the file.
    fn edit(
        &self,
        file: &[u8],
        _: &str,
        _: FindFile,
        order: Order,
    ) -> Result<Draft, Box<dyn Error>> {
        let (_, text) = decode_text(file)?;
        Ok(crate::editing::edit(&mut Document::parse(&text)?, order)?)
    }

    /// Writes one file with the settings, the profiles and the map. There is nothing to search for.
    fn write(
        &self,
        scenario: &Scenario,
        _: Effort,
        report: &mut Report,
    ) -> Result<NewScenario, Box<dyn Error>> {
        Ok(NewScenario {
            content: crate::write::write(scenario, report)
                .to_string()
                .into_bytes(),
            parts: Vec::new(),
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

/// Describes one line, or returns nothing if it is blank.
fn describe_line(line: &Line) -> Option<String> {
    match line {
        Line::Pair { key, value } => Some(format!("  {key} = {value:?}")),
        Line::Other(text) if text.trim().is_empty() => None,
        Line::Other(text) => Some(format!("  (no key) {text:?}")),
    }
}
