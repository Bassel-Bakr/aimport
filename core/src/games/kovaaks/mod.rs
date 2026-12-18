//! KovaaKs and its `.sce` scenarios.

use std::error::Error;

use super::Game;
use crate::model::Scenario;
use crate::problem::Problem;
use crate::report::Report;

use format::{Document, Encoding, Line, Map, decode_text};

pub mod format;
mod read;
mod write;

/// Time limit in seconds from which KovaaKs authors mean "no time limit".
const INFINITE_TIME: f64 = 100_000.0;

/// Reason for a time limit at another time scale.
const SCALED_TIME: &str =
    "KovaaKs may count scaled seconds, so the run may last too long or too short";

/// Reason for the challenge mode, which KovaaKs stores and other games may not.
const CHALLENGE: &str = "aimport treats every scenario as a challenge with a time limit";

/// The game KovaaKs.
pub struct Kovaaks;

impl Game for Kovaaks {
    /// Returns the name of the game.
    fn name(&self) -> &'static str {
        "KovaaKs"
    }

    /// Returns the extension of scenario files.
    fn extension(&self) -> &'static str {
        "sce"
    }

    /// Parses the file and lists its oddities.
    fn check(&self, file: &[u8]) -> Result<Vec<Problem>, Problem> {
        parse(file).map(|(_, document)| document.warnings())
    }

    /// Describes every line, with only a summary of the map.
    fn describe(&self, file: &[u8]) -> Result<String, Problem> {
        let (encoding, document) = parse(file)?;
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

    /// Reads the settings. The file name only counts if the file has no name.
    fn read(&self, file: &[u8], name: &str) -> Result<(Scenario, Report), Box<dyn Error>> {
        let (_, document) = parse(file)?;
        Ok(read::read(&document, name)?)
    }

    /// Writes a file with all settings, but no profiles and an empty map.
    fn write(&self, scenario: &Scenario, report: &mut Report) -> Result<Vec<u8>, Box<dyn Error>> {
        Ok(write::write(scenario, report).to_string().into_bytes())
    }
}

/// Reads the bytes of a file.
fn parse(file: &[u8]) -> Result<(Encoding, Document), Problem> {
    let (encoding, text) = decode_text(file)?;
    Ok((encoding, Document::parse(&text)?))
}

/// Describes one line, or returns nothing if it is blank.
fn describe_line(line: &Line) -> Option<String> {
    match line {
        Line::Pair { key, value } => Some(format!("  {key} = {value:?}")),
        Line::Other(text) if text.trim().is_empty() => None,
        Line::Other(text) => Some(format!("  (no key) {text:?}")),
    }
}
