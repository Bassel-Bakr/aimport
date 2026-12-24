//! Lets bots fly at the player, whatever their abilities do alone.

use crate::file::kinds::{ABILITIES, BOT, DASH, MELEE, WEAPON};
use crate::file::names::split_names;
use crate::file::profiles::Profiles;
use crate::flight::read as flights;
use crate::flight::read::{Journey, Means};
use crate::read::abilities::GUN_ABILITIES;
use crate::read::{abilities, characters};
use crate::weapon::gunfire;
use contracts::scenario::profiles::Bot;
use contracts::scenario::{Scenario, Sourced};

/// Lets the bots of a scenario fly that do so until they die. That depends on their distance from
/// the player, who must stay in one place.
pub(crate) fn add(profiles: &Profiles, scenario: &mut Scenario) {
    let player = scenario.player.as_ref();
    let player = player.map(|player| &player.value.character);
    let Some(player) = player.filter(|player| player.movement.speed == 0.0) else {
        return;
    };
    let map = scenario.geometry.as_ref().map(|map| &map.value);
    for kind in &mut scenario.bots.value.kinds {
        let distance = map.and_then(|map| map.distances(&kind.name));
        let (Some(distance), Some(bot)) = (distance, &kind.profile) else {
            continue;
        };
        let contact = bot.value.character.hitbox.radius + player.hitbox.radius;
        if let Some(flight) = flight(profiles, &kind.name, &bot.value, [distance.mean(), contact]) {
            kind.profile = kind.profile.take().map(|bot| fly(bot, flight));
        }
    }
}

/// Reads the flight of a bot from a distance to the player, whom it touches at another one.
fn flight(
    profiles: &Profiles,
    name: &str,
    bot: &Bot,
    distances: [f64; 2],
) -> Option<Sourced<Journey>> {
    let found = profiles.find(&BOT, name, &[]);
    let body = characters::find(
        profiles,
        found.value.text("CharacterProfile"),
        &found.sources,
    );
    let weapons = split_names(body.value.text("WeaponProfileNames"));
    let weapon = weapons.first().filter(|_| found.value.flag("UseWeapons"));
    let means = Means {
        moves: abilities::of_kind(profiles, &found, &body.value, &DASH, "abilmov"),
        guns: abilities::guns(profiles, &found, &body.value),
        weapon: weapon.map(|name| profiles.find(&WEAPON, name, &body.sources)),
    };
    let abilities = split_names(body.value.text("AbilityProfileNames")).len();
    let strikes = abilities::of_kind(profiles, &found, &body.value, &MELEE, "abilmelee");
    let is_whole = means.moves.len() + means.guns.len() + strikes.len() == abilities;
    let flight = flights::read(means, &found.value, &bot.character, distances);
    flight.filter(|_| is_whole)
}

/// Lets a bot fly at the player until it dies or stays there, instead of what its abilities do alone.
fn fly(bot: Sourced<Bot>, flight: Sourced<Journey>) -> Sourced<Bot> {
    let mut bot = bot.with(&flight);
    let Journey {
        approach,
        blast,
        shoots,
    } = flight.value;
    let is_done = |caveat| caveat == ABILITIES || caveat == GUN_ABILITIES;
    bot.caveats.retain(|caveat| !is_done(*caveat));
    gunfire::disarm(&mut bot, shoots);
    if !approach.stays() {
        bot.value.character.regeneration = -bot.value.character.health / approach.time();
    }
    bot.value.approach = Some(approach);
    bot.value.blast = blast;
    (bot.value.boost, bot.value.dash) = (None, None);
    bot
}
