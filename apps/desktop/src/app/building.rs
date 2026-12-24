//! Changes a copy of a scenario for the page (docs/builder.md).

use std::path::PathBuf;
use std::sync::{Arc, PoisonError};

use super::App;
use super::catalog::Found;
use super::server::Request;
use contracts::trainer::Trainer;
use desk::{Course, Fresh, Movement, Plan, Stretch};
use platform::install::{self, Outcome};
use platform::steam::Steam;

impl App {
    /// Puts a copy into the folders of its game, and its conversion into those of the other one if the page wants
    /// that too.
    pub(super) fn save(&self, request: &Request) -> Result<Outcome, String> {
        let plan = Plan::read(&request.content)?;
        let has_both = request.number("both") == Some(1.0);
        let new = self.with(request, |old| old.save(&plan, has_both))?;
        let mut files = Vec::new();
        let mut saved = Vec::new();
        for fresh in new {
            let (name, game) = (fresh.name.clone(), fresh.game);
            let places = places(&self.steam, fresh)?;
            saved.extend(places.first().map(|(path, _)| Found {
                path: path.clone(),
                name,
                game,
                is_shared: false,
            }));
            files.extend(places);
        }
        let outcome = install::install(&self.steam, files, request.number("replace") == Some(1.0))?;
        if outcome.is_done() {
            self.remember(saved);
        }
        Ok(outcome)
    }

    /// Saves the movement of a bot in memory.
    pub(super) fn movement(&self, request: &Request) -> Result<Movement, String> {
        let stretch = Stretch::read(|name| request.number(name))?;
        let plan = Plan::read_any(&request.content)?;
        self.with(request, |old| old.movement(plan.as_ref(), &stretch))
    }

    /// Returns a path that lets a bot repeat a stretch of its way.
    pub(super) fn path(&self, request: &Request) -> Result<Course, String> {
        let stretch = Stretch::read(|name| request.number(name))?;
        let plan = Plan::read_any(&request.content)?;
        self.with(request, |old| old.path(plan.as_ref(), &stretch))
    }

    /// Puts the movement of a bot into the folders of a game.
    pub(super) fn export(&self, request: &Request) -> Result<Outcome, String> {
        let movement = self.movement(request)?;
        let files = inside(&self.steam, movement.game, movement.places()?)?;
        install::install(&self.steam, files, request.number("replace") == Some(1.0))
    }

    /// Adds scenarios to the list, unless they are in it.
    fn remember(&self, new: Vec<Found>) {
        let all = self.scenarios.write();
        let mut all = all.unwrap_or_else(PoisonError::into_inner);
        for found in new {
            if !all.iter().any(|old| old.path == found.path) {
                all.push(Arc::new(found));
            }
        }
    }
}

/// Returns where the files of a new scenario belong, if its game is on this computer.
pub(super) fn places(steam: &Steam, fresh: Fresh) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let game = fresh.game;
    inside(steam, game, fresh.places()?)
}

/// Returns where files of a game belong on this computer, if the game is there.
fn inside(
    steam: &Steam,
    game: &dyn Trainer,
    places: Vec<(String, Vec<u8>)>,
) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    if !steam.has(game) {
        return Err(format!("{} is not installed", game.name()));
    }
    let library = steam.of(game);
    let places = places.into_iter();
    Ok(places
        .map(|(place, content)| (library.join(place), content))
        .collect())
}

#[cfg(test)]
mod tests;
