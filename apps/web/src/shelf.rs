//! The files that somebody has opened.

use contracts::choices::Choices;
use contracts::trainer::{FileName, FindFile, Trainer, extensions};
use convert::{TRAINERS, find};
use desk::{FindInstalled, Old};
use serde::Serialize;

/// A file that somebody has opened.
#[derive(Clone)]
struct Opened {
    /// Its name with the extension.
    name: String,
    /// Its content.
    content: Vec<u8>,
}

/// All files that somebody has opened. Their places in the list stay the same.
#[derive(Clone, Default)]
pub struct Shelf(Vec<Opened>);

/// A scenario in the list of the page.
#[derive(Debug, PartialEq, Serialize)]
pub struct Line {
    /// Its number.
    id: usize,
    /// Its name.
    name: String,
    /// Its game.
    game: &'static str,
    /// Whether it is from the workshop, which nobody knows here.
    is_shared: bool,
}

impl Shelf {
    /// Adds a file, unless it is damaged or no game has such files. It takes the place of one with the same name.
    pub fn open(&mut self, name: &str, content: &[u8]) -> Result<(), String> {
        let (_, extension) = split(name);
        let game = find(extension).ok_or_else(|| {
            let known = TRAINERS.iter().flat_map(|game| extensions(*game));
            let known: Vec<_> = known.map(|it| format!(".{it}")).collect();
            format!("{name}: only {} files can be opened", known.join(", "))
        })?;
        let check = game.check(content, extension);
        check.map_err(|problem| format!("{name}: {problem}"))?;
        let new = Opened {
            name: name.to_owned(),
            content: content.to_vec(),
        };
        let mut files = self.0.iter_mut();
        match files.find(|file| file.name.eq_ignore_ascii_case(name)) {
            Some(old) => *old = new,
            None => self.0.push(new),
        }
        Ok(())
    }

    /// Lists the scenarios by their names.
    pub fn lines(&self) -> Vec<Line> {
        let files = self.0.iter().enumerate();
        let lines = files.filter_map(|(id, file)| {
            let (name, game) = scenario(file)?;
            Some(Line {
                id,
                name: name.to_owned(),
                game: game.name(),
                is_shared: false,
            })
        });
        let mut lines: Vec<_> = lines.collect();
        lines.sort_by_cached_key(|line| line.name.to_lowercase());
        lines
    }

    /// Finds a file that a scenario names.
    pub fn find(&self, wanted: &FileName) -> Option<Vec<u8>> {
        let name = wanted.to_string();
        let mut files = self.0.iter();
        let file = files.find(|file| file.name.eq_ignore_ascii_case(&name))?;
        Some(file.content.clone())
    }

    /// Finds a file for a run. The game can look for it in a folder, but opened files have none.
    pub fn find_for_run(&self, wanted: &FileName) -> Option<Vec<u8>> {
        self.find(&wanted.alone())
    }

    /// Returns the scenario that has a number, with something that finds the other files, and with what somebody has chosen for
    /// its conversion.
    pub fn old<'a>(
        &'a self,
        id: Option<f64>,
        choices: Choices,
        find: FindFile<'a>,
        installed: FindInstalled<'a>,
    ) -> Result<Old<'a>, String> {
        let file = id.and_then(|id| self.0.get(id as usize));
        let found = file.and_then(|file| Some((file, scenario(file)?)));
        let (file, (name, game)) = found.ok_or("there is no such scenario")?;
        Ok(Old {
            game,
            name,
            content: &file.content,
            find,
            installed,
            choices,
        })
    }
}

/// Returns the name and the game of a file if it is a scenario.
fn scenario(file: &Opened) -> Option<(&str, &'static dyn Trainer)> {
    let (name, extension) = split(&file.name);
    let mut games = TRAINERS.iter().copied();
    let game = games.find(|game| game.extension().eq_ignore_ascii_case(extension))?;
    Some((name, game))
}

/// Splits the name of a file before its extension.
fn split(name: &str) -> (&str, &str) {
    name.rsplit_once('.').unwrap_or((name, ""))
}

#[cfg(test)]
mod tests;
