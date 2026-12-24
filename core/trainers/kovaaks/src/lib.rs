//! KovaaKs and its `.sce` scenarios.

use std::error::Error;

use crate::contracts::draft::{Draft, Order};
use crate::contracts::scene::Show;
use crate::contracts::trainer::{FindFile, Playing, Trainer};
use crate::contracts::{Effort, NewScenario};
use crate::model::Scenario;
use crate::model::profiles::{Bot, Pattern};
use crate::problem::Problem;
use crate::report::Report;
use crate::scene::{self};
use crate::walls::Turning;
use crate::zones::actor::{Height, Manner};
use format::{Document, Line, Map, decode_text};

mod aiming;
mod backfire;
mod boosts;
mod cooldowns;
mod crouching;
mod dashes;
mod drifts;
mod editing;
mod flights;
pub mod format;
mod fuses;
mod glides;
mod groups;
mod gunfire;
mod kinds;
mod map;
mod paths;
mod profiles;
mod reactions;
mod read;
#[cfg(test)]
mod recorded;
mod rise;
mod rules;
mod sprints;
mod steering;
mod tilts;
mod write;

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
        Ok(read::read(&Document::parse(&text)?, name)?)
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
        Ok(editing::edit(&mut Document::parse(&text)?, order)?)
    }

    /// Writes one file with the settings, the profiles and the map. There is nothing to search for.
    fn write(
        &self,
        scenario: &Scenario,
        _: Effort,
        report: &mut Report,
    ) -> Result<NewScenario, Box<dyn Error>> {
        Ok(NewScenario {
            content: write::write(scenario, report).to_string().into_bytes(),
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

/// Tests for rules that no conversion to another game shows.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::trainer::find_nothing;
    use crate::model::{Bots, Sourced};

    /// The file has the points for a game second, and the model has those for a
    /// real second.
    #[test]
    fn points_for_the_time_left_depend_on_the_time_scale() {
        let mut scenario = Scenario {
            time_limit: Sourced::unsourced(60.0),
            time_scale: Sourced::unsourced(0.8),
            character: Sourced::unsourced("Me".to_owned()),
            map: Sourced::unsourced("Box".to_owned()),
            ..Scenario::default()
        };
        scenario.points.per_second_left.value = 4.0;
        scenario.bots.value = Bots {
            count: 1,
            ..Bots::default()
        };
        scenario.bots.value.add("A", 1.0);
        let file = Kovaaks.write(&scenario, Effort::Quick, &mut Report::default());
        let new = file.expect("the scenario can be written");
        let text = String::from_utf8_lossy(&new.content);
        assert!(text.contains("\r\nScorePerTime=5.0\r\n"), "{text}");
        assert!(text.contains("\r\nTimelimit=48.0\r\n"), "{text}");
        let (found, _) = Kovaaks
            .read(&new.content, "File", &find_nothing)
            .expect("the file is valid");
        assert_eq!(found.points.per_second_left.value, 4.0);
        assert_eq!(found.time_limit.value, 60.0);
    }

    /// Reading and writing a file keeps how the speed of the player and of a bot
    /// depends on the direction.
    #[test]
    fn speeds_by_direction_are_kept() {
        let speeds = "MaxSpeed=600\nStrafeSpeedMult=0.9\nBackSpeedMult=0.7\nForwardSpeedBias=0.8";
        let text = format!(
            "PlayerProfile=Me\nAddedBots=A.bot\nMapName=Box.map\n\
             [Character Profile]\nName=Me\n{speeds}\n\
             [Bot Profile]\nName=A\nCharacterProfile=Me\nDodgeProfileNames=Dodge\n\
             [Dodge Profile]\nName=Dodge\nToggleForwardBack=true\n\
             [Map Data]\nreflex map version 8"
        );
        let read = |file: &[u8]| {
            let found = Kovaaks.read(file, "File", &find_nothing);
            found.expect("the file is valid")
        };
        let (scenario, mut report) = read(text.as_bytes());
        let new = Kovaaks.write(&scenario, Effort::Quick, &mut report);
        let new = new.expect("the scenario can be written").content;
        let text = String::from_utf8_lossy(&new);
        for line in speeds.lines() {
            assert_eq!(text.matches(&format!("\r\n{line}")).count(), 2, "{line}");
        }
        let movement = |scenario: &Scenario| {
            let player = scenario.player.as_ref().expect("the player is there");
            player.value.character.movement.clone()
        };
        assert_eq!(movement(&read(&new).0), movement(&scenario));
        let mut reasons = report.entries.iter().flat_map(|entry| &entry.reasons);
        assert!(!reasons.any(|reason| reason.contains("in every direction")));
    }
}
