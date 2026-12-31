//! Plays the bots of a scenario by the rules of the game (docs/app.md).

pub(crate) mod abilities;
pub(crate) mod adapting;
pub(crate) mod alone;
pub(crate) mod controller;
pub mod dresses;
pub mod models;
pub(crate) mod plain;
pub(crate) mod poses;
pub(crate) mod roles;
pub(crate) mod skins;
#[cfg(test)]
mod tests;
pub(crate) mod weapons;
mod worth;

use crate::KOVAAKS;
use crate::common::installed;
use crate::file::format::Document;
use crate::file::header;
use crate::file::profiles::Profiles;
use crate::file::recordings::Recording;
use crate::map::read::Layout;
use crate::read::map;
use contracts::scenario::Scenario;
use contracts::scene::{Scene, Show};
use physics::obstacles::Obstacles;
use roles::{Crew, Ground};
use simulation::arena::show;
use simulation::scene;
use support::settings::Settings;

/// Returns the scale of the map, which is 0 if the scenario does not say it (0x140d214d0 and 0x141183980).
fn scale(top: &Settings) -> f64 {
    let own = top.get("MapScale").and_then(|_| top.number("MapScale"));
    own.unwrap_or_default()
}

/// Returns what stops characters in a map with a scale, as in a run without the files of the installed game. Unlike the solids of the neutral scenario, blocks are hollow, so nothing pushes a body
/// that is wholly in one.
pub(crate) fn bodies(layout: &Layout, scale: f64) -> Obstacles {
    installed::without(|| Ground::new(layout, scale).into_bodies())
}

/// Plays a scenario by the rules of the game. The document says how, and the neutral scenario how it looks.
pub(crate) async fn play(
    scenario: &Scenario,
    document: &Document<'_>,
    recordings: &[Recording],
    show: Show<'_>,
) -> Scene {
    let is_plain = matches!(&show, Show::Watch(wish) if wish.is_plain);
    installed::within(is_plain, run(scenario, document, recordings, show)).await
}

/// Plays it with what may count for it.
async fn run(
    scenario: &Scenario,
    document: &Document<'_>,
    recordings: &[Recording],
    show: Show<'_>,
) -> Scene {
    let document = &plain::plain(document);
    let top = header::plain(&document.top);
    let version = top.text("GameVersion");
    let ground = match scale(&top) {
        0.0 => Ground::new(&map::read_collapsed(&document.map, version), 1.0),
        scale => Ground::new(&map::read(&document.map, scale, version), scale),
    };
    let profiles = Profiles::new(&document.sections);
    let mut crew = Crew::read(&top, &profiles, recordings);
    crew.number(&scenario.bots.value.kinds);
    crew.beat = scene::beat(&show, KOVAAKS.play.beat);
    let slots = ground.slots(&crew, &profiles);
    let mut scene = show::perform(scenario, show, ground.stage(&crew, &slots)).await;
    if !scene.unplayed.is_empty() {
        scene.unplayed.extend(crew.troubles());
    }
    scene.unplayed.extend(crew.plain_shapes());
    scene.unplayed.extend(ground.troubles().iter().cloned());
    scene
}
