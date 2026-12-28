//! Reads a KovaaKs scenario into the neutral scenario, and reports every setting
//! and section that the neutral scenario has no place for.

pub(crate) mod abilities;
pub(crate) mod absent;
pub(crate) mod bots;
pub(crate) mod characters;
pub(crate) mod flights;
pub(crate) mod leftovers;
pub(crate) mod map;
pub(crate) mod player;
#[cfg(test)]
mod renewals;
pub(crate) mod strikes;

use crate::file::format::Document;
use crate::file::header;
use crate::file::names::split_extension;
use crate::file::profiles::Profiles;
use crate::flight::glides;
use crate::movement::tilts;
use crate::path::read as paths;
use crate::reaction::read as reactions;
use crate::read::bots::forget_steps;
use crate::score::read as scores;
use crate::session::read as sessions;
use crate::weapon::{backfire, hits};
use contracts::report::Report;
use contracts::scenario::{Scenario, Sourced};
use support::settings::{MissingKey, Settings};

/// Reads a scenario into the neutral scenario, and reports the settings and sections that
/// the neutral scenario has no place for.
pub(crate) fn read(document: &Document, file_name: &str) -> Result<(Scenario, Report), MissingKey> {
    let top = header::read(document);
    let scale = top.number("MapScale").unwrap_or(1.0);
    let layout = map::read(&document.map, scale, top.text("GameVersion"));
    let others = absent::leave_out(document, &layout);
    let document = others.as_ref().unwrap_or(document);
    let profiles = Profiles::new(&document.sections);
    let top = header::read(document);
    let mut scenario = scenario(&profiles, &top, file_name)?;
    if others.is_some() {
        scenario.bots = scenario.bots.caveat(absent::ABSENT);
    }
    let map = layout.convert(&top, &profiles, &scenario.bots.value);
    let paths = layout.paths(&top, &profiles, &scenario.bots.value);
    scenario.geometry = Some(map);
    paths::follow(&profiles, &paths, &mut scenario);
    flights::add(&profiles, &mut scenario);
    strikes::add(&profiles, &mut scenario);
    backfire::apply(&profiles, &mut scenario);
    glides::apply(&mut scenario);
    tilts::apply(&profiles, &mut scenario);
    forget_steps(&mut scenario);
    reactions::settle_followers(&mut scenario);
    let mut report = Report::default();
    top.account_for_all(&mut report);
    leftovers::report(&profiles, &scenario, &mut report);
    layout.account_for_all(&mut report);
    Ok((scenario, report))
}

/// Reads the settings that the neutral scenario has.
fn scenario(profiles: &Profiles, top: &Settings, file_name: &str) -> Result<Scenario, MissingKey> {
    let found = Some(top.text("Name")).filter(|name| !name.is_empty());
    let run = sessions::read(top);
    let forgives = hits::forgives_misses(profiles, top);
    Ok(Scenario {
        name: top.sourced(found.unwrap_or(file_name).to_owned(), &["Name"]),
        points: scores::points(top, hits::hit_damage(profiles, top)),
        losses: scores::losses(top, forgives),
        multipliers: scores::multipliers(top, forgives),
        character: name(top, "PlayerProfile", &[])?,
        player: Some(player::read(profiles, top)),
        map: name(top, "MapName", &["json", "map"])?,
        bots: bots::read(profiles, top)?,
        ..run
    })
}

/// Reads a name without its extension. It must not be empty.
fn name(
    top: &Settings,
    key: &'static str,
    extensions: &[&str],
) -> Result<Sourced<String>, MissingKey> {
    match split_extension(top.text(key), extensions).0 {
        "" => Err(MissingKey(key)),
        name => Ok(top.sourced(name.to_owned(), &[key])),
    }
}
