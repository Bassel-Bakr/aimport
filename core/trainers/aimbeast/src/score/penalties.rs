//! Takes points from the player when a bot dies by itself at the end of its life.

use crate::common::events::write::NewEvent;
use crate::score::factor::{chosen_factor, event_points};
use crate::score::systems::System;
use crate::score::write::is_race;
use contracts::scenario::profiles::{Bot, Character, Range, Touch};
use contracts::scenario::{Scenario, Sourced};

/// Names of the event that takes points away when the life time of a bot is over. A timer just before that is
/// too late if a frame is longer than the time between both, because its bot is already gone then
/// (docs/porting-followup.md, C-098).
const LATE: [&str; 2] = ["ON DESPAWN", "POINTS PENALTY"];

/// What takes points away when a bot hurts the player by its own death.
pub(crate) const BLAST: &str =
    "POINTS PENALTY event of each bot that dies by itself and hurts the player";

/// Returns the event that takes these points away when the life time of a bot ends, if it has one.
pub(crate) fn event(character: &Character, penalty: f64) -> Option<NewEvent> {
    (character.life().is_some() && penalty > 0.0).then_some(NewEvent {
        names: LATE,
        chance: 1.0,
        power: Some(Range::new(penalty, penalty)),
        interval: None,
    })
}

/// Returns the points that the player loses for each bot that hurts it when it dies by itself.
pub(crate) fn blasts(scenario: &Scenario) -> impl Iterator<Item = Sourced<f64>> {
    let kinds = scenario.bots.value.kinds.iter();
    let bots = kinds.filter_map(|kind| kind.profile.as_ref());
    let blasts = bots.map(|bot| blast(scenario, &bot.value));
    let lost = &scenario.losses.per_damage_taken;
    let blasts = blasts.filter(|points| *points > 0.0);
    blasts.map(|points| lost.clone().map(|_| points))
}

/// Returns the points that the player loses when a bot dies by itself. They are lost even if nothing
/// can kill the player.
fn blast(scenario: &Scenario, bot: &Bot) -> f64 {
    if bot.is_helper {
        0.0
    } else {
        scenario.losses.per_damage_taken.value * bot.blast
    }
}

/// Returns the points that a new bot takes away when it dies by itself. Nothing does in a race, which a
/// number of kills ends.
pub(crate) fn penalty(scenario: &Scenario, ends_by_kills: bool, bot: &Bot) -> f64 {
    let factor = factor(scenario);
    if is_race(scenario, ends_by_kills) {
        0.0
    } else {
        (blast(scenario, bot) * factor).round()
    }
}

/// Returns what happens when the player touches a bot, with the points of the new scenario. A touch is no kill, so in a race it gives the one point of a kill, or else no time that is left would count.
pub(crate) fn touch(scenario: &Scenario, ends_by_kills: bool, bot: &Bot) -> Option<Touch> {
    let is_race = is_race(scenario, ends_by_kills);
    bot.touch.map(|touch| Touch {
        points: if is_race {
            f64::from(!touch.ends)
        } else {
            (touch.points * factor(scenario)).round()
        },
        ..touch
    })
}

/// Returns by how much all points are multiplied.
fn factor(scenario: &Scenario) -> f64 {
    let events = event_points(scenario);
    let (factor, _) = chosen_factor(&events, System::new(scenario), &scenario.multipliers);
    factor
}
