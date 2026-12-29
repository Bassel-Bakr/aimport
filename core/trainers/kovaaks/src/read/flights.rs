//! Lets bots fly at the player, whatever their abilities do alone.

use crate::KOVAAKS;
use crate::file::kinds::{ABILITIES, BOT, DASH, MELEE, WEAPON};
use crate::file::names::split_names;
use crate::file::profiles::Profiles;
use crate::flight::read as flights;
use crate::flight::read::{Journey, Line, Means};
use crate::read::abilities::{GUN_ABILITIES, MELEE_HITS};
use crate::read::{abilities, characters};
use crate::weapon::gunfire;
use contracts::scenario::map::{Effect, Map};
use contracts::scenario::profiles::{Bot, Character};
use contracts::scenario::{Scenario, Sourced};
use geometry::space::Point;

/// Reason for hits on the player before the end of a flight.
const EARLY: &str = "its hits on the player only count when it dies";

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
        let body = &bot.value.character;
        let line = Line {
            start: distance.mean(),
            contact: body.hitbox.radius + player.hitbox.radius,
            grave: map.and_then(|map| grave(map, &kind.name, body)),
        };
        if let Some(flight) = flight(profiles, &kind.name, &bot.value, line) {
            kind.profile = kind.profile.take().map(|bot| fly(bot, flight));
        }
    }
}

/// Returns the longest distance from the player at which a bot with this body gets into a zone that kills it on
/// its way from the middle of a place where it appears.
fn grave(map: &Map, name: &str, body: &Character) -> Option<f64> {
    if !map.zones.iter().any(|zone| kills(&zone.effect)) {
        return None;
    }
    let player = map.player_spawns.first()?.position;
    let graves = map.areas(name).iter().filter_map(|area| {
        let way = area.position - player;
        let steps = (way.length() / KOVAAKS.read_flights.pace) as u32;
        let mut distances = (0..steps)
            .rev()
            .map(|step| f64::from(step) * KOVAAKS.read_flights.pace);
        distances.find(|distance| is_deadly(map, player + way.unit() * *distance, body))
    });
    graves.reduce(f64::max)
}

/// Tells whether what a zone does kills whoever is in it.
fn kills(effect: &Effect) -> bool {
    matches!(effect, Effect::Hurt(harm) if harm.damage.is_infinite())
}

/// Tells whether a zone kills a body with its middle at a place, or moves it to one where another zone does.
fn is_deadly(map: &Map, place: Point, body: &Character) -> bool {
    let touched = |place| {
        let half = body.hitbox.height / 2.0;
        let zones = map.zones.iter();
        zones.filter(move |zone| zone.side(place, body.hitbox.radius, half).is_some())
    };
    touched(place).any(|zone| match zone.effect {
        Effect::Move(passage) if passage.delay == 0.0 => {
            let rise = Point::new(0.0, 0.0, passage.rise * body.hitbox.height);
            touched(passage.place + rise).any(|zone| kills(&zone.effect))
        }
        effect => kills(&effect),
    })
}

/// Reads the flight of a bot along a line to the player.
fn flight(profiles: &Profiles, name: &str, bot: &Bot, line: Line) -> Option<Sourced<Journey>> {
    let found = profiles.find(&BOT, name, &[]);
    let body = characters::find(
        profiles,
        found.value.text("CharacterProfile"),
        &found.sources,
    );
    let weapons = split_names(body.value.text("WeaponProfileNames"));
    let weapon = weapons.first().filter(|_| found.value.flag("UseWeapons"));
    let strikes = abilities::of_kind(profiles, &found, &body.value, &MELEE, "abilmelee");
    let means = Means {
        moves: abilities::of_kind(profiles, &found, &body.value, &DASH, "abilmov"),
        guns: abilities::guns(profiles, &found, &body.value),
        weapon: weapon.map(|name| profiles.find(&WEAPON, name, &body.sources)),
        strikes,
    };
    let abilities = split_names(body.value.text("AbilityProfileNames")).len();
    let is_whole = means.moves.len() + means.guns.len() + means.strikes.len() == abilities;
    let flight = flights::read(means, &found.value, &bot.character, line);
    flight.filter(|_| is_whole)
}

/// Lets a bot fly at the player until it dies or stays there, instead of what its abilities do alone.
fn fly(bot: Sourced<Bot>, flight: Sourced<Journey>) -> Sourced<Bot> {
    let mut bot = bot.with(&flight);
    let Journey {
        approach,
        blast,
        shoots,
        strikes,
    } = flight.value;
    let has_hit = strikes && !approach.stays();
    let is_done =
        |caveat| caveat == ABILITIES || caveat == GUN_ABILITIES || caveat == MELEE_HITS && has_hit;
    bot.caveats.extend(has_hit.then_some(EARLY));
    bot.caveats.retain(|caveat| !is_done(*caveat));
    gunfire::disarm(&mut bot, shoots);
    if !approach.stays() {
        bot.value.character.regeneration = -bot.value.character.health / approach.time();
        bot.value.blast = blast;
    }
    bot.value.approach = Some(approach);
    (bot.value.boost, bot.value.dash) = (None, None);
    bot
}
