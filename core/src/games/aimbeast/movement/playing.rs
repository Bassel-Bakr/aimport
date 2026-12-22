//! Plays the bots of a scenario by the rules of the game (docs/app.md).

use std::collections::BTreeMap;

use super::walls::{HEIGHTS, Looking};
use crate::games::FindFile;
use crate::games::aimbeast::files::Files;
use crate::games::aimbeast::presets::BOT_RECORDS;
use crate::games::aimbeast::schema::BOT;
use crate::model::Scenario;
use crate::report::Report;
use crate::scene::{self, Scene, Show};
use crate::zones::actor::{Height, Looks, Manner};

/// How far a bot looks up and down that says nothing about it.
const USUAL_HEIGHT: f64 = 50.0;

/// Plays a scenario. The files of its bots tell how those turn around at floors and ceilings.
pub(in crate::games::aimbeast) fn play(
    scenario: &Scenario,
    find_file: FindFile,
    show: Show,
) -> Scene {
    let mut unused = Report::default();
    let mut files = Files::new(find_file, &mut unused);
    let bots = scenario.bots.value.kinds.iter();
    let bots = bots.filter_map(|kind| Some(&kind.profile.as_ref()?.value));
    let looks: BTreeMap<_, _> = bots
        .filter(|bot| bot.character.movement.flight.is_some())
        .map(|bot| {
            let name = bot.character.name.clone();
            let looks = looks(&mut files, &name);
            (name, looks)
        })
        .collect();
    scene::perform(scenario, show, |bot, pattern| Manner {
        turns: Looking::pair(pattern.and_then(|pattern| pattern.walls)),
        height: match looks.get(&bot.character.name).copied().flatten() {
            Some(looks) => Height::Turned(looks),
            None if pattern.is_none_or(|pattern| pattern.upward.is_none()) => Height::Kept,
            None => Height::Stopped,
        },
    })
}

/// Reads how a bot turns around at floors and ceilings, if it flies up and down by its own times.
fn looks(files: &mut Files, name: &str) -> Option<Looks> {
    let bot = files.load(&BOT, &BOT_RECORDS, name);
    let flies = bot.text("Fly System").eq_ignore_ascii_case("V2 (LMP)");
    let is_blind = bot.flag("DisableWallDetection?");
    let range = |key: &str| match bot.value(key) {
        _ if is_blind => 0.0,
        Some(_) => bot.number(key),
        None => USUAL_HEIGHT,
    };
    let [up, down] = HEIGHTS.map(range);
    flies.then(|| Looks {
        ranges: [down, up],
        braking: ["FlyDownDeceleration", "FlyUpDeceleration"].map(|key| bot.number(key)),
    })
}
