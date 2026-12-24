//! Changes a copy of a scenario for the page (docs/builder.md).

use std::path::PathBuf;
use std::sync::{Arc, PoisonError};

use super::App;
use super::catalog::Found;
use super::server::Request;
use desk::{Fresh, Plan};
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
    if !steam.has(game) {
        return Err(format!("{} is not installed", game.name()));
    }
    let library = steam.of(game);
    let places = fresh.places()?.into_iter();
    Ok(places
        .map(|(place, content)| (library.join(place), content))
        .collect())
}

#[cfg(test)]
mod tests;
