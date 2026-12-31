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
use crate::path::{read as paths, several};
use crate::play;
use crate::reaction::read as reactions;
use crate::read::bots::forget_steps;
use crate::score::read as scores;
use crate::session::read as sessions;
use crate::spawn::rests;
use crate::weapon::{backfire, hits};
use contracts::report::Report;
use contracts::scenario::{Scenario, Sourced};
use support::settings::{MissingKey, Settings};

/// Reads a scenario into the neutral scenario, and reports the settings and sections that
/// the neutral scenario has no place for.
pub(crate) fn read(document: &Document, file_name: &str) -> Result<(Scenario, Report), MissingKey> {
    let (scenario, report, missing) = look(document, file_name);
    missing.map_or(Ok((scenario, report)), Err)
}

/// Reads a scenario even if it lacks something that every conversion needs, and tells what that is. The game plays such a scenario too
/// (docs/porting-followup.md, C-107).
pub(crate) fn look(document: &Document, file_name: &str) -> (Scenario, Report, Option<MissingKey>) {
    let top = header::read(document);
    let version = top.text("GameVersion");
    let scale = top.number("MapScale").unwrap_or(1.0);
    let (layout, scale) = match scale {
        0.0 => (map::read_collapsed(&document.map, version), 1.0),
        scale => (map::read(&document.map, scale, version), scale),
    };
    let others = absent::leave_out(document, &layout);
    let document = others.as_ref().unwrap_or(document);
    let profiles = Profiles::new(&document.sections);
    let top = header::read(document);
    let (mut scenario, missing) = scenario(&profiles, &top, file_name);
    if others.is_some() {
        scenario.bots = scenario.bots.caveat(absent::ABSENT);
    }
    let map = layout.convert(&top, &profiles, &scenario.bots.value);
    let mut paths = layout.paths(&top, &profiles, &scenario.bots.value);
    scenario.geometry = Some(map);
    rests::settle(&mut scenario, || play::bodies(&layout, scale));
    several::divide(&profiles, &mut paths, &mut scenario);
    let lost = paths::lost(&profiles, &paths, &scenario);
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
    if lost > 0 {
        let source = format!("[Map Data] {lost} x SpawnPoint with a Path");
        report.add(&[source], None, &[paths::SEVERAL]);
    }
    (scenario, report, missing)
}

/// Reads the settings that the neutral scenario has, and tells what is missing for a conversion.
fn scenario(
    profiles: &Profiles,
    top: &Settings,
    file_name: &str,
) -> (Scenario, Option<MissingKey>) {
    let found = Some(top.text("Name")).filter(|name| !name.is_empty());
    let run = sessions::read(top);
    let forgives = hits::forgives_misses(profiles, top);
    let mut missing = None;
    let scenario = Scenario {
        name: top.sourced(found.unwrap_or(file_name).to_owned(), &["Name"]),
        points: scores::points(top, hits::hit_damage(profiles, top)),
        losses: scores::losses(top, forgives),
        multipliers: scores::multipliers(top, forgives),
        character: or_empty(name(top, "PlayerProfile", &[]), &mut missing),
        player: Some(player::read(profiles, top)),
        map: or_empty(name(top, "MapName", &["json", "map"]), &mut missing),
        bots: or_empty(bots::read(profiles, top), &mut missing),
        ..run
    };
    (scenario, missing)
}

/// Returns a value, or an empty one with a note of its setting, if no other one is missing already.
fn or_empty<T: Default>(
    found: Result<Sourced<T>, MissingKey>,
    missing: &mut Option<MissingKey>,
) -> Sourced<T> {
    found.unwrap_or_else(|key| {
        missing.get_or_insert(key);
        Sourced::unsourced(T::default())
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
